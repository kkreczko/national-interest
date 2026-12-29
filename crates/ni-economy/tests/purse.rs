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
