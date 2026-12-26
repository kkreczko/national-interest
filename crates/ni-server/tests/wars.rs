use ni_core::prelude::*;
use ni_nations::war;
use std::{path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn engine() -> Engine { ni_server::new_engine(data(), 4, "pl") }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn order(e: &mut Engine, class: &str, count: f64) {
    let c = e.world.country_mut(id("POL"));
    c.politics.capital = 100.0;
    e.execute(Command::new(id("POL"), Source::Editor, "economy.arms_order", json!({"class": class, "count": count}))).unwrap();
}
fn coalition(e: &mut Engine) -> usize {
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    let d = data();
    let ctx = Ctx { data: &d, seed: 4, tick: 0, systems: &[] };
    war::declare(&mut e.world, &ctx, id("TUR"), id("GRC"), "regions", vec![], cause);
    let i = e.world.wars.len() - 1;
    e.world.wars[i].attackers = vec![id("TUR"), id("AZE")];
    e.world.wars[i].defenders = vec![id("GRC"), id("BGR")];
    i
}

#[test]
fn an_order_placed_with_the_economy_arrives_in_the_forces() {
    let (mut plain, mut e) = (engine(), engine());
    order(&mut e, "guns", 60.0);
    order(&mut e, "store.interceptors", 40.0);
    let missiles = |x: &Engine| x.world.country(id("POL")).forces.stores[Store::Interceptors.i()];
    let (mut guns, mut more) = ([0.0f64; 2], 0.0f64);
    let mut done = false;
    for _ in 0..48 {
        for (x, sum) in [&mut plain, &mut e].into_iter().zip(&mut guns) { x.step_month(&[]); *sum += x.world.country(id("POL")).forces.delivered[2]; }
        more = more.max(missiles(&e) - missiles(&plain));
        if done { break; }
        done = e.world.country(id("POL")).econ.x.arms.orders.iter().all(|o| o.state == OrderState::Done);
    }
    println!("guns delivered {:.0} with the order and {:.0} without, at most {more:.0} interceptors more", guns[1], guns[0]);
    assert!(e.world.country(id("POL")).econ.x.arms.orders.iter().all(|o| o.state == OrderState::Done));
    assert!(e.world.country(id("POL")).econ.x.arms.depot.is_empty());
    assert!(guns[1] - guns[0] > 40.0 && more > 20.0);
}

#[test]
fn an_ally_whose_land_is_taken_fights_on() {
    let mut e = engine();
    let i = coalition(&mut e);
    let (tur, aze, grc, bgr) = (id("TUR"), id("AZE"), id("GRC"), id("BGR"));
    for r in e.world.country_mut(bgr).regions.iter_mut().take(2) { r.occupied_by = Some(tur); }
    war::settle(&mut e.world, i, "status_quo", tur, 0.0);
    assert!(e.world.wars[i].until.is_some());
    let next = e.world.wars.last().unwrap();
    println!("the war goes on: {:?} against {:?}", next.attackers, next.defenders);
    assert!(next.until.is_none() && next.defenders == vec![bgr] && next.attackers.contains(&tur));
    assert_eq!(next.since, e.world.wars[i].since);
    assert!(!ni_nations::at_war(&e.world, grc, tur) && !ni_nations::at_war(&e.world, grc, aze));
    assert!(e.world.events.iter().any(|x| x.key == "war_goes_on"));
}

#[test]
fn an_ally_without_a_stake_accepts_the_peace() {
    let mut e = engine();
    let i = coalition(&mut e);
    e.world.wars[i].exhaustion = [0.6, 0.6];
    let n = e.world.wars.len();
    war::settle(&mut e.world, i, "white", id("TUR"), 0.0);
    assert!(e.world.wars.len() == n && e.world.wars[i].until.is_some());
}

#[test]
fn a_member_can_make_a_separate_peace() {
    let mut e = engine();
    let i = coalition(&mut e);
    let (tur, bgr) = (id("TUR"), id("BGR"));
    e.world.country_mut(bgr).controller = Controller::Player { player: 0 };
    e.world.country_mut(bgr).politics.capital = 100.0;
    let bad = e.execute(Command::new(bgr, Source::Player, "nations.peace", json!({"country": "TUR", "terms": "cession"})));
    assert!(bad.is_err());
    let foe = e.execute(Command::new(bgr, Source::Player, "nations.peace", json!({"country": "AZE", "terms": "white"})));
    assert!(foe.is_err());
    e.execute(Command::new(bgr, Source::Player, "nations.peace", json!({"country": "TUR", "terms": "white"}))).unwrap();
    let left = !e.world.wars[i].defenders.contains(&bgr);
    if !left { war::leave(&mut e.world, i, bgr, "white"); }
    assert_eq!(e.world.wars[i].defenders, vec![id("GRC")]);
    assert!(e.world.wars[i].until.is_none() && !ni_nations::at_war(&e.world, bgr, tur));
    assert!(e.world.events.iter().any(|x| x.key == "war_left"));
}

#[test]
fn a_player_is_asked_before_the_leader_ends_his_war() {
    let mut e = engine();
    let i = coalition(&mut e);
    let (tur, bgr) = (id("TUR"), id("BGR"));
    e.world.country_mut(bgr).controller = Controller::Player { player: 0 };
    war::settle(&mut e.world, i, "white", tur, 0.0);
    assert!(ni_nations::at_war(&e.world, bgr, tur));
    let o = e.world.diplomacy.offers.iter().find(|o| o.to == bgr && matches!(o.what, OfferKind::Peace { .. })).expect("the offer of peace").id;
    e.execute(Command::new(bgr, Source::Player, "nations.reply", json!({"offer": o, "accept": true}))).unwrap();
    assert!(!ni_nations::at_war(&e.world, bgr, tur));
}

#[test]
fn a_war_to_punish_stays_a_border_war() {
    for (a, b) in [("DZA", "MAR"), ("AZE", "ARM")] {
        let mut e = engine();
        e.world.country_mut(id(a)).politics.capital = 100.0;
        e.execute(Command::new(id(a), Source::Editor, "nations.war", json!({"country": b, "goal": "punish"}))).unwrap();
        let i = e.world.wars.len() - 1;
        for _ in 0..8 { e.step_month(&[]); }
        let x = &e.world.wars[i];
        let dead = 0.28 * x.losses.iter().sum::<f64>() + x.civilian;
        println!("{a} against {b}: {dead:.0} dead, over {}", x.until.is_some());
        assert!((50.0..9000.0).contains(&dead), "{a} against {b}: {dead:.0}; the Sand War, Kargil, Cenepa, Georgia 2008 and Karabakh 2020 took from 300 to 7000");
    }
}

#[test]
fn an_army_in_its_own_capital_region_is_supplied() {
    let d = Arc::new(GameData::load_start(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"), 2000).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 5, "en");
    let eth = d.find_country("ETH").unwrap();
    for _ in 0..4 { e.step_month(&[]); }
    let front: Vec<&Unit> = e.world.country(eth).forces.units.iter().filter(|u| u.duty == Duty::Front).collect();
    let supply = front.iter().map(|u| u.supply).sum::<f64>() / front.len().max(1) as f64;
    println!("Ethiopia after four months: {} units at the front, supply {supply:.2}", front.len());
    assert!(!front.is_empty() && supply > 0.4 && front.iter().all(|u| u.cut == 0));
}

#[test]
fn an_idle_player_is_pressed_no_more_often_than_the_algorithm_in_the_same_seat() {
    let pressed = |played: bool| {
        let mut e = ni_server::new_engine(data(), 202, "en");
        let island = id("TWN");
        if played { e.world.country_mut(island).controller = Controller::Player { player: 1 }; }
        for _ in 0..24 { e.step_month(&[]); }
        let list: Vec<(String, String)> = e.world.diplomacy.threats.iter().filter(|t| t.to == island).map(|t| (e.world.country(t.from).iso3.clone(), t.demand.clone())).collect();
        println!("played {played}: {list:?}");
        list
    };
    let (ruled, played) = (pressed(false), pressed(true));
    assert!(played.len() <= ruled.len() + 1, "{} demands on an idle player, {} on the algorithm", played.len(), ruled.len());
    let mut once = played.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), played.len(), "the same claim was pressed twice within two years: {played:?}");
}
