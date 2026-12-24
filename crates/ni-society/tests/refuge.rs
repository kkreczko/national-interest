use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn wreck(e: &mut Engine, k: &str, hit: f64) {
    let n = e.world.country(id(k)).regions.len();
    for (i, r) in e.world.country_mut(id(k)).regions.iter_mut().enumerate() {
        if n > 2 && i % 3 == 0 { r.damage = 0.0; continue; }
        r.damage = hit;
        r.unrest = (r.unrest + 0.3 * hit).min(1.0);
    }
}
fn hosts(e: &Engine, k: &str) -> Vec<(String, f64)> {
    let from = id(k);
    let mut v: Vec<(String, f64)> = e.world.countries.iter().filter_map(|c| c.society.refuge.hosted.iter().find(|x| x.0 == from).map(|x| (c.iso3.clone(), x.1))).filter(|x| x.1 > 1e-4).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}
fn got(e: &Engine, host: &str, from: &str) -> f64 {
    e.world.country(id(host)).society.refuge.hosted.iter().find(|x| x.0 == id(from)).map_or(0.0, |x| x.1)
}

#[test]
fn a_war_pushes_people_out_in_step_with_the_fighting() {
    let run = |hit: f64| {
        let mut e = engine(31);
        for _ in 0..18 { wreck(&mut e, "POL", hit); months(&mut e, 1); }
        let c = e.world.country(id("POL"));
        (c.society.refuge.abroad(), c.society.refuge.displaced, hosts(&e, "POL"))
    };
    let (small, _, _) = run(0.3);
    let (big, inside, who) = run(0.8);
    println!("moderate damage {small:.0}k, heavy damage {big:.0}k, displaced at home {inside:.0}k\nhosts: {:?}", &who[..who.len().min(6)]);
    assert!(big > small * 1.8 && small > 0.0, "{small} {big}");
    assert!(inside > 0.0 && big > 300.0, "{inside} {big}");
    let names: Vec<&str> = who.iter().map(|x| x.0.as_str()).collect();
    assert!(names[..4].iter().any(|k| ["DEU", "CZE", "SVK", "UKR", "BLR", "LTU", "AUT", "HUN"].contains(k)), "{names:?}");
}

#[test]
fn a_closed_border_bends_the_stream_to_the_others() {
    let run = |shut: bool| {
        let mut e = engine(32);
        for _ in 0..14 {
            if shut { e.world.country_mut(id("DEU")).society.refuge.closed = 0.9; }
            wreck(&mut e, "POL", 0.5);
            months(&mut e, 1);
        }
        (got(&e, "DEU", "POL"), e.world.country(id("POL")).society.refuge.abroad())
    };
    let (open_pl, open_all) = run(false);
    let (shut_pl, shut_all) = run(true);
    println!("open border: DEU {open_pl:.0}k of {open_all:.0}k; closed: DEU {shut_pl:.0}k of {shut_all:.0}k");
    assert!(shut_pl < open_pl * 0.4, "{shut_pl} {open_pl}");
    assert!(shut_all > open_all * 0.75, "closing one border does not stop the flight: {shut_all} {open_all}");
}

#[test]
fn after_the_peace_part_of_them_go_home() {
    let mut e = engine(33);
    for _ in 0..12 { wreck(&mut e, "POL", 0.55); months(&mut e, 1); }
    let fled = e.world.country(id("POL")).society.refuge.abroad();
    for r in &mut e.world.country_mut(id("POL")).regions { r.damage = 0.0; r.unrest = 0.1; }
    months(&mut e, 24);
    let c = e.world.country(id("POL"));
    let (left, back) = (c.society.refuge.abroad(), c.society.refuge.back_y);
    println!("{fled:.0}k fled, after two years of peace {left:.0}k are still abroad, {back:.0}k returned in the last year");
    assert!(fled > 0.0 && left < fled * 0.8 && left > 0.0, "{fled} {left}");
    assert!(back > 0.0);
}

#[test]
fn hosting_costs_money_strains_the_country_and_can_be_steered() {
    let mut e = engine(34);
    for _ in 0..16 { wreck(&mut e, "POL", 0.7); months(&mut e, 1); }
    let pl = e.world.country(id("DEU"));
    println!("Germany: guests {:.0}k, strain {:.2}, cost {:.1}", pl.society.refuge.guests(), pl.society.refuge.strain, pl.society.refuge.cost);
    assert!(pl.society.refuge.guests() > 0.0 && pl.society.refuge.strain > 0.0);
    let before = e.world.country(id("DEU")).society.refuge.strain;
    e.execute(Command::new(id("DEU"), Source::Player, "society.refugees", json!({"method": "camps", "budget": 0.004}))).unwrap();
    months(&mut e, 10);
    let after = e.world.country(id("DEU"));
    println!("after support: strain {:.2} (was {before:.2}), housing {:.2}, cost {:.1}", after.society.refuge.strain, after.society.refuge.camps, after.society.refuge.cost);
    assert!(after.society.refuge.camps > 0.5 && after.society.refuge.cost > 0.0);
    let d = data();
    for k in ["refuge.flight", "refuge.wave", "refuge.strain", "refuge.return", "refuge.policy_close", "refuge.policy_open", "refuge.policy_camps"] {
        for lang in ["pl", "en"] {
            assert!(!d.text(lang, &format!("event.{k}.title")).is_empty() && !d.text(lang, &format!("event.{k}.body")).is_empty(), "{k} {lang}");
        }
    }
    for k in ["action.society.refugees", "choice.refugees.method.close", "option.refuge_close", "why.refugees", "warn.border_shut"] {
        for lang in ["pl", "en"] { assert!(!d.text(lang, k).is_empty(), "{k} {lang}"); }
    }
}

#[test]
fn flight_survives_a_save_and_a_quiet_world_stays_put() {
    let mut e = engine(35);
    for _ in 0..8 { wreck(&mut e, "POL", 0.5); months(&mut e, 1); }
    let text = serde_json::to_string(&e.world).unwrap();
    let back: World = serde_json::from_str(&text).unwrap();
    let a = e.world.country(id("POL")).society.refuge.abroad();
    let b = back.country(id("POL")).society.refuge.abroad();
    assert!((a - b).abs() < 1e-9, "{a} {b}");
    let mut q = engine(36);
    months(&mut q, 36);
    let worst = q.world.countries.iter().map(|c| c.society.refuge.abroad() / c.population().max(1e-9)).fold(0.0, f64::max);
    let moved: f64 = q.world.countries.iter().map(|c| c.society.refuge.abroad()).sum();
    let mut guests: Vec<(String, f64)> = q.world.countries.iter().map(|c| (c.iso3.clone(), c.society.refuge.guests() / c.population().max(1e-9))).collect();
    guests.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("quiet world: {moved:.0}k refugees in total, worst sender {:.2}% of its people, biggest hosts {:?}", worst * 100.0, &guests[..4]);
    assert!(worst < 0.03, "{worst}");
    assert!(guests[0].1 < 0.02, "{:?}", &guests[..3]);
}

#[test]
fn a_small_neighbour_is_never_buried_under_a_great_exodus() {
    let mut e = engine(35);
    let before = e.world.country(id("BGD")).population();
    let mut worst: f64 = 0.0;
    for _ in 0..180 {
        wreck(&mut e, "BGD", 0.9);
        months(&mut e, 1);
        for c in &e.world.countries {
            let people = c.population();
            if people > 1e-6 { worst = worst.max(c.society.refuge.guests() / people); }
            assert!(c.regions.iter().flat_map(|r| r.pop.ages.iter().flatten()).all(|x| x.is_finite() && *x >= 0.0), "{} has a broken age band", c.iso3);
        }
    }
    let c = e.world.country(id("BGD"));
    let (abroad, left) = (c.society.refuge.abroad(), c.population());
    let who = hosts(&e, "BGD");
    println!("of {before:.0}k: abroad {abroad:.0}k, at home {left:.0}k, largest share of guests in any host {worst:.3}\nhosts: {:?}", &who[..who.len().min(8)]);
    assert!(worst < 0.215, "{worst}");
    assert!(abroad > 0.03 * before && abroad < 0.4 * before, "{abroad} {before}");
    let btn = got(&e, "BTN", "BGD");
    assert!(btn < 0.22 * e.world.country(id("BTN")).population(), "{btn}");
    for _ in 0..120 { months(&mut e, 1); }
    assert!(e.world.countries.iter().all(|c| c.regions.iter().flat_map(|r| r.pop.ages.iter().flatten()).all(|x| x.is_finite() && *x >= 0.0)));
    let later = e.world.country(id("BGD")).society.refuge.abroad();
    println!("ten quiet years later: abroad {later:.0}k");
    assert!(later < abroad * 0.6, "{later} {abroad}");
}
