use ni_core::prelude::*;
use ni_economy::{Economy, fiscal::deficits};
use std::sync::Arc;

#[test]
fn a_state_fades_towards_its_own_record_only_where_it_has_one() {
    let d = GameData::load(&GameData::locate()).unwrap();
    let rules = deficits(&d);
    let (own, past) = rules.of("CHN", 2027);
    assert!(std::ptr::eq(own, &rules.own) && (past - 0.0225).abs() < 0.001, "{past}");
    assert!(std::ptr::eq(rules.of("CHN", 2000).0, &rules.pooled) && rules.of("CHN", 2000).1 == 0.0);
    assert!(std::ptr::eq(rules.of("PSE", 2027).0, &rules.pooled), "a state without a figure of its own takes the pooled level");
    assert!(rules.of("KWT", 2027).1 >= -0.2);
}

#[test]
fn the_record_of_deficits_is_the_one_of_the_starts() {
    let d = GameData::load(&GameData::locate()).unwrap();
    for start in ["2000", "2008", "2014", "2022"] {
        let text = std::fs::read_to_string(GameData::locate().join(format!("scenarios/{start}/countries.json"))).unwrap();
        let states: serde_json::Value = serde_json::from_str(&text).unwrap();
        for (iso, years) in &deficits(&d).record {
            let Some(kept) = years.get(start) else { continue };
            let i = &states[iso]["ind"];
            let now = i["gov_exp_gdp"].as_f64().unwrap() - i["gov_rev_gdp"].as_f64().unwrap();
            assert!((now - kept).abs() < 1e-4, "{iso} {start}: {kept} kept, {now} in the start; run tools/fit_deficits.py");
        }
    }
}

#[test]
fn the_first_deficit_is_not_a_preference_for_ever() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let id = d.find_country("CHN").unwrap();
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    e.step_month(&[]);
    let see = |e: &Engine| e.world.country(id).econ.x.fiscal.clone();
    let first = see(&e);
    let rest = first.rest.unwrap();
    assert!(rest < first.habit - 0.02 && rest > 0.0, "{} towards {rest}", first.habit);
    for _ in 0..12 { e.step_month(&[]); }
    let later = see(&e);
    let left = (later.habit - rest) / (first.habit - rest);
    assert!(later.rest == first.rest && (left - (-1.0 / deficits(&d).own.years).exp()).abs() < 0.01, "{left}");
}

#[test]
fn debt_weighs_on_the_allowed_deficit_when_work_is_scarce_too() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let id = d.find_country("POL").unwrap();
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    e.step_month(&[]);
    let save = e.save().unwrap();
    let limit = |goal: f64| {
        let mut e = Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &save).unwrap();
        let x = &mut e.world.country_mut(id).econ.x;
        x.debt_ref = goal;
        x.own.idle[0] += 0.09;
        e.step_month(&[]);
        let c = e.world.country(id);
        (c.econ.x.fiscal.limit, c.econ.m.debt / c.econ.m.gdp, c.econ.m.unemployment + ni_economy::own::slack(&c.econ.x) - c.econ.x.u_natural, c.econ.x.expected.clamp(0.0, 0.06) + c.econ.x.tfp_trend.clamp(0.0, 0.07))
    };
    let (near, far) = (limit(0.8), limit(0.5));
    assert!(near.2 > 0.05 && far.2 > 0.05, "work is not scarce: {}", near.2);
    let pulled = |x: (f64, f64, f64, f64), goal: f64| { let r = deficits(&d); (r.pull * (goal - x.1)).clamp(-r.pull_most[0], r.pull_most[1]) };
    let least = 0.8 * (pulled(near, 0.8) - pulled(far, 0.5));
    assert!(near.0 - far.0 > least && least > 0.005, "{} {} least {least}", near.0, far.0);
}
