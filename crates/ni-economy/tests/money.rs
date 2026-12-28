use ni_core::prelude::*;
use ni_economy::{money, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| { let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en"); months(&mut e, 3); e.save().unwrap() }) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn econ<'a>(e: &'a Engine, k: &str) -> &'a Econ { &e.world.country(id(k)).econ }
fn mid(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

#[test]
fn no_bound_keeps_a_worthless_currency_strong() {
    let mut e = engine();
    let k = 400.0;
    for s in ["NGA", "PAK"] {
        money::rescale(&mut e.world, id(s), 1.0 / k);
        let c = &mut e.world.country_mut(id(s)).econ;
        c.m.fx /= k;
        c.x.ext_value /= k;
    }
    let dear = |e: &Engine, s: &str| (econ(e, s).m.cpi / econ(e, s).m.fx).ln();
    let before: Vec<f64> = ["NGA", "PAK"].iter().map(|s| dear(&e, s)).collect();
    months(&mut e, 12);
    for (s, b) in ["NGA", "PAK"].iter().zip(before) {
        println!("{s}: prices abroad {:.2} times the usual, a year later {:.2}", b.exp(), dear(&e, s).exp());
        assert!(b - dear(&e, s) > 3.2, "{s}");
    }
}

#[test]
fn a_closed_door_keeps_reserves_in_a_panic_and_opens_a_street_market() {
    let states = ["POL", "BRA", "MEX", "KOR", "TUR"];
    let play = |to: Option<f64>| {
        let mut e = engine();
        let k = data().policy("capital_controls").i();
        for s in states {
            let c = e.world.country_mut(id(s));
            let x = &mut c.econ.x;
            x.panic = 0.8;
            x.trust_bank = 0.4;
            x.cur.credibility *= 0.4;
            x.spread += 0.08;
            x.expected += 0.06;
            if let Some(v) = to { c.policies[k] = if v < 0.0 { c.policies[k] - v } else { v }; }
        }
        months(&mut e, 3);
        let near: Vec<[f64; 3]> = states.iter().map(|s| { let q = econ(&e, s); [q.m.reserves.ln(), q.m.fx.ln(), q.x.cur.street] }).collect();
        months(&mut e, 9);
        (near, states.map(|s| econ(&e, s).x.cur.shy))
    };
    let (free, shut, tiny) = (play(None), play(Some(1.0)), play(Some(-0.001)));
    let gap = |a: &Vec<[f64; 3]>, k: usize| mid(a.iter().zip(&free.0).map(|(a, b)| a[k] - b[k]).collect());
    println!("three months of controls: reserves {:+.4}, dollar {:+.4}, street {:+.3}; placebo {:+.6} {:+.6}; wary {:?}", gap(&shut.0, 0), gap(&shut.0, 1), gap(&shut.0, 2), gap(&tiny.0, 0), gap(&tiny.0, 1), shut.1);
    assert!(gap(&shut.0, 0) > 3.0 * gap(&tiny.0, 0).abs() && gap(&shut.0, 0) > 0.0);
    assert!(gap(&shut.0, 1) < -3.0 * gap(&tiny.0, 1).abs() && gap(&shut.0, 1) < 0.0);
    assert!(gap(&shut.0, 2) > 0.05);
    assert!(shut.1.iter().all(|v| *v > 0.1));
}

#[test]
fn a_central_bank_rebuilds_reserves_it_has_lost() {
    let states = ["POL", "BRA", "MEX", "IDN", "PHL", "KEN"];
    let play = |usual: bool| {
        let mut e = engine();
        for s in states {
            let c = &mut e.world.country_mut(id(s)).econ;
            if !usual { c.x.cur.cover0 = 0.0; }
            c.m.reserves *= 0.5;
            c.x.cur.assets.iter_mut().for_each(|v| *v *= 0.5);
        }
        let from: Vec<f64> = states.iter().map(|s| econ(&e, s).m.reserves.ln()).collect();
        months(&mut e, 24);
        states.iter().zip(from).map(|(s, b)| econ(&e, s).m.reserves.ln() - b).collect::<Vec<_>>()
    };
    let (keen, idle) = (play(true), play(false));
    println!("half the reserves lost, two years later: {keen:.2?}, without a goal {idle:.2?}");
    let gain = mid(keen.iter().zip(&idle).map(|(a, b)| a - b).collect());
    assert!(gain > 0.1 && gain < 0.6, "{gain}");
}

#[test]
fn a_parent_is_at_least_as_large_as_the_company_it_owns() {
    let e = engine();
    let d = data();
    let worth: Vec<f64> = d.industries.iter().map(|i| i.outputs.iter().map(|o| o.1).sum()).collect();
    let size = |f: FirmId| { let c = e.world.country(f.country()); c.econ.plants.iter().filter(|p| p.owner.is_some_and(|o| c.firms[o.idx()].id == f)).map(|p| p.capacity * worth[p.industry.i()]).sum::<f64>() };
    let (mut owned, mut wrong) = (0, 0);
    for c in &e.world.countries {
        for f in c.firms.iter().filter(|f| f.ownership == Ownership::Foreign) {
            for o in &f.owners { if let EntityRef::Firm(p) = o.0 { owned += 1; if size(p) < 0.8 * size(f.id) { wrong += 1; } } }
        }
    }
    println!("{owned} companies with a parent abroad, {wrong} larger than the parent");
    assert!(owned > 200 && wrong == 0);
}

#[test]
fn reserves_shut_out_of_every_currency_stay_in_gold() {
    let mut e = engine();
    let who = id("IRN");
    let c = e.world.country_mut(who);
    c.econ.x.cur.blocked = [true, true, true, false, false];
    c.politics.capital = 100.0;
    let free = c.econ.m.reserves;
    c.econ.x.cur.assets = [0.0, 0.0, 0.0, free, 0.0];
    e.execute(Command::new(who, Source::Player, "economy.reserve_mix", serde_json::json!({"asset": "gold", "share": 0.6}))).unwrap();
    println!("{:?}", econ(&e, "IRN").x.cur.assets);
    assert!(econ(&e, "IRN").x.cur.assets[4] == 0.0 && econ(&e, "IRN").x.cur.assets[3] > 0.99 * free);
}
