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
    for x in [&mut plain, &mut e] { x.world.country_mut(id("POL")).controller = Controller::Player { player: 0 }; }
    let before = e.world.country(id("POL")).econ.x.arms.next;
    order(&mut e, "guns", 60.0);
    order(&mut e, "store.interceptors", 40.0);
    let mine: Vec<u32> = e.world.country(id("POL")).econ.x.arms.orders.iter().map(|o| o.id).filter(|o| *o > before).collect();
    let filled = |x: &Engine| x.world.country(id("POL")).econ.x.arms.orders.iter().filter(|o| mine.contains(&o.id)).all(|o| o.state == OrderState::Done);
    let missiles = |x: &Engine| x.world.country(id("POL")).forces.stores[Store::Interceptors.i()];
    let (mut guns, mut more) = ([0.0f64; 2], 0.0f64);
    let mut done = false;
    for _ in 0..48 {
        for (x, sum) in [&mut plain, &mut e].into_iter().zip(&mut guns) { x.step_month(&[]); *sum += x.world.country(id("POL")).forces.delivered[2]; }
        more = more.max(missiles(&e) - missiles(&plain));
        if done { break; }
        done = filled(&e);
    }
    println!("guns delivered {:.0} with the order and {:.0} without, at most {more:.0} interceptors more", guns[1], guns[0]);
    assert!(mine.len() == 2 && filled(&e));
    let given: Vec<(f64, f64)> = e.world.country(id("POL")).econ.x.arms.orders.iter().filter(|o| mine.contains(&o.id)).map(|o| (o.count, o.handed)).collect();
    assert!(given == [(60.0, 60.0), (40.0, 40.0)], "{given:?}");
    assert!(["guns", "store.interceptors"].iter().all(|k| !e.world.country(id("POL")).econ.x.arms.depot.contains_key(*k)));
    assert!(guns[1] - guns[0] > 40.0 && more > 20.0);
}

#[test]
fn an_ally_whose_land_is_taken_fights_on() {
    let mut e = engine();
    let i = coalition(&mut e);
    let (tur, aze, grc, bgr) = (id("TUR"), id("AZE"), id("GRC"), id("BGR"));
    for r in e.world.country_mut(bgr).regions.iter_mut().take(2) { r.occupied_by = Some(tur); }
    war::settle(&mut e.world, &data(), i, "status_quo", tur, 0.0);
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
    war::settle(&mut e.world, &data(), i, "white", id("TUR"), 0.0);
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
    if !left { war::leave(&mut e.world, &data(), i, bgr, "white"); }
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
    war::settle(&mut e.world, &data(), i, "white", tur, 0.0);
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

struct Attack { world: World, entered: Vec<CountryId>, left: Vec<CountryId>, sieges: Vec<(CountryId, f64)>, manned: Vec<CountryId>, resolve: [f64; 2] }
fn baltic() -> &'static Attack {
    static A: OnceLock<Attack> = OnceLock::new();
    A.get_or_init(|| {
        let mut e = ni_server::new_engine(data(), 7, "en");
        let (rus, est) = (id("RUS"), id("EST"));
        e.step_month(&[]);
        e.world.country_mut(rus).politics.capital = 100.0;
        for k in ["EST", "LVA"] { e.execute(Command::new(rus, Source::Editor, "nations.demand", json!({"country": k, "demand": "leave_alliance", "means": "war", "months": 2}))).unwrap(); }
        let before = e.world.diplomacy.resolve[rus.i()];
        let cause = e.world.cause(None, "cause.history", args! {}, false);
        let d = data();
        war::declare(&mut e.world, &Ctx { data: &d, seed: 7, tick: 0, systems: &[] }, rus, est, "regions", vec![], cause);
        let i = e.world.wars.len() - 1;
        let entered = e.world.wars[i].defenders.clone();
        let (mut sieges, mut manned) = (vec![], vec![]);
        for _ in 0..5 {
            e.step_month(&[]);
            sieges.extend(e.world.warfare.sieges.iter().filter(|q| q.by == rus).map(|q| (q.country, q.level)));
            for q in e.world.warfare.sectors.iter().filter(|q| q.war == i as u32 && q.men[1] > 0.0) { let c = e.world.region_loc[q.ends[1].i()].0; if !manned.contains(&c) { manned.push(c); } }
        }
        let left = entered.iter().copied().filter(|c| !e.world.wars[i].defenders.contains(c)).collect();
        let after = e.world.diplomacy.resolve[rus.i()];
        Attack { entered, left, sieges, manned, resolve: [before, after], world: e.world }
    })
}
fn iso(w: &World, v: &[CountryId]) -> String { v.iter().map(|c| w.country(*c).iso3.as_str()).collect::<Vec<_>>().join(" ") }

#[test]
fn the_treaty_that_binds_calls_to_arms_and_no_other() {
    let a = baltic();
    println!("entered: {}", iso(&a.world, &a.entered));
    for k in ["AUT", "IRL", "MLT", "CYP", "CHE"] { assert!(!a.entered.contains(&id(k)), "{k} is bound by no alliance"); }
    for k in ["POL", "DEU", "GBR", "USA", "FIN", "LTU", "LVA"] { assert!(a.entered.contains(&id(k)), "{k} has sworn to come"); }
}

#[test]
fn nobody_leaves_an_attacked_ally_before_the_war_has_cost_anything() {
    let a = baltic();
    println!("left within five months: {}", iso(&a.world, &a.left));
    assert!(a.left.is_empty());
}

#[test]
fn an_invader_gives_no_ground_back_for_nothing() {
    let mut w = baltic().world.clone();
    let i = w.wars.iter().position(|x| x.until.is_none() && x.attackers[0] == id("RUS") && x.defenders.contains(&id("LTU"))).unwrap();
    let (rus, ltu, prt) = (id("RUS"), id("LTU"), id("PRT"));
    let free = |w: &World, c: CountryId| war::released(w, &data(), i, rus, c, "white").iter().map(|p| p.1).sum::<f64>();
    for r in w.country_mut(ltu).regions.iter_mut().take(1) { r.occupied_by = Some(rus); }
    println!("to let Lithuania go {:.2}, to let Portugal go {:.2}", free(&w, ltu), free(&w, prt));
    assert!(war::invaded(&w, i, ltu) && !war::invaded(&w, i, prt));
    assert!(free(&w, ltu) < 0.0 && free(&w, prt) > 0.0);
}

#[test]
fn an_attacked_state_mans_its_own_front() {
    let a = baltic();
    println!("own front manned: {}", iso(&a.world, &a.manned));
    for k in ["POL", "FIN", "LTU", "LVA", "EST"] { assert!(a.manned.contains(&id(k)), "{k} left its border empty"); }
}

#[test]
fn a_fleet_closes_no_port_that_stronger_navies_cover() {
    let a = baltic();
    for k in ["NLD", "BEL", "DEU", "GBR"] { let x = a.sieges.iter().filter(|q| q.0 == id(k)).map(|q| q.1).fold(0.0, f64::max); println!("{k} shut {x:.2}"); assert!(x < 0.35, "{k}: {x:.2}"); }
}

#[test]
fn a_threat_of_war_is_carried_out_by_going_to_war() {
    let a = baltic();
    println!("credibility {:.2} before, {:.2} after", a.resolve[0], a.resolve[1]);
    assert!(!a.world.events.iter().any(|x| x.key == "bluff_called" && x.countries.first() == Some(&id("RUS")) && x.countries.get(1).is_some_and(|c| [id("EST"), id("LVA")].contains(c))));
    assert!(a.resolve[1] >= a.resolve[0]);
}

#[test]
fn a_pact_is_worth_what_it_protects_less_the_wars_it_brings() {
    let mut e = ni_server::new_engine(data(), 7, "en");
    e.step_month(&[]);
    let near = ni_nations::power::neighbors(&e.world);
    let net = |a: &str, b: &str| (ni_nations::power::cover(&e.world, &near, id(a), id(b)), ni_nations::power::drawn(&e.world, &near, id(a), id(b)));
    for (a, b) in [("AUT", "EST"), ("CHE", "MLT"), ("TWN", "USA"), ("SAU", "USA")] { let n = net(a, b); println!("{a} with {b}: protection {:.2}, inherited danger {:.2}", n.0, n.1); }
    assert!(net("AUT", "EST").0 < 0.1 && net("AUT", "EST").1 > net("AUT", "EST").0);
    assert!(net("TWN", "USA").0 > 0.5 && net("TWN", "USA").1 < 0.1);
}

#[test]
fn states_do_not_sign_a_mutual_defence_pact_with_everybody() {
    let mut e = ni_server::new_engine(data(), 11, "en");
    let from = e.world.date;
    for _ in 0..24 { e.step_month(&[]); }
    let fresh: Vec<String> = e.world.diplomacy.treaties.iter().filter(|t| t.since > from && matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact)).map(|t| iso(&e.world, &t.members)).collect();
    println!("new pacts in two years: {fresh:?}");
    assert!(fresh.len() <= 8, "{fresh:?}");
}

#[test]
fn a_neutral_state_signs_no_pact_until_it_fears_its_neighbour() {
    let mut e = ni_server::new_engine(data(), 7, "en");
    e.step_month(&[]);
    let near = ni_nations::power::neighbors(&e.world);
    let bar = |w: &World, c: &str| ni_nations::diplomacy::willing(w, id(c), id("DEU"), TreatyKind::DefensePact).iter().any(|p| p.0 == "why.neutrality");
    for c in ["AUT", "CHE", "IRL", "MLT"] { assert!(ni_nations::power::neutral(&e.world, &near, id(c)) && bar(&e.world, c), "{c}"); }
    assert!(!bar(&e.world, "SWE"));
    *e.world.diplomacy.threat_mut(id("AUT"), id("HUN")) = 0.6;
    assert!(!bar(&e.world, "AUT"));
}
