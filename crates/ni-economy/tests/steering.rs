use ni_core::prelude::*;
use ni_economy::{Economy, fiscal};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn started() -> Engine {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    let save = S.get_or_init(|| { let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en"); e.step_month(&[]); e.save().unwrap() });
    Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), save).unwrap()
}
fn aim(c: &Country) -> f64 {
    let r = fiscal::steering(&data());
    let f = &c.econ.x.fiscal;
    r.rest(r.slopes(&c.iso3, &f.group), f.level, c.econ.m.debt / c.econ.m.gdp, 0.0)
}

#[test]
fn every_state_of_every_start_has_a_group_and_a_level() {
    let d = data();
    let r = fiscal::steering(&d);
    assert_eq!(r.groups.len(), 5);
    assert!(r.groups.values().chain(r.states.values().map(|h| &h.slopes)).all(|s| s[0] > 0.0 && s[0] < 1.0));
    for c in started().world.countries.iter().filter(|c| c.alive()) {
        let f = &c.econ.x.fiscal;
        assert_eq!(f.group, fiscal::group(c), "{}", c.iso3);
        if let Some(h) = r.states.get(&c.iso3) { assert_eq!(h.group, f.group, "{}", c.iso3); }
        if let Some(l) = r.level(&c.iso3, d.start) { assert_eq!(f.level, l, "{}", c.iso3); }
    }
}

#[test]
fn a_debt_asks_for_a_better_balance_and_a_slump_for_a_worse_one() {
    let r = fiscal::steering(&data());
    for (g, s) in &r.groups {
        assert!(r.rest(*s, 0.0, 1.0, 0.0) > r.rest(*s, 0.0, 0.5, 0.0), "{g}");
        assert!(r.rest(*s, 0.0, 0.5, 0.05) < r.rest(*s, 0.0, 0.5, 0.0), "{g}");
        assert_eq!(r.rest(*s, 0.0, 0.5, 0.5), r.rest(*s, 0.0, 0.5, r.reach[1]), "{g}");
    }
}

#[test]
fn a_change_of_group_moves_the_slopes_and_not_the_aim_of_that_day() {
    let id = data().find_country("POL").unwrap();
    let mut e = started();
    let before = aim(e.world.country(id));
    e.world.country_mut(id).blocs.retain(|b| b != "EU");
    e.step_month(&[]);
    let c = e.world.country(id);
    assert_eq!(c.econ.x.fiscal.group, "free");
    assert!((aim(c) - before).abs() < 0.003, "{} {before}", aim(c));
}

#[test]
fn a_government_returns_to_its_own_balance_and_one_that_nobody_lends_to_does_not_loosen() {
    let id = data().find_country("POL").unwrap();
    let step = |level: f64, funding: f64| {
        let mut e = started();
        let x = &mut e.world.country_mut(id).econ.x;
        (x.fiscal.level, x.funding) = (x.fiscal.level + level, funding);
        let before = x.fiscal.cut;
        e.step_month(&[]);
        e.world.country(id).econ.x.fiscal.cut - before
    };
    let (usual, loose, shut) = (step(0.0, 1.0), step(-0.1, 1.0), step(-0.1, 0.8));
    println!("cut in a month: {usual}, with a level ten points lower {loose}, with that level and no lenders {shut}");
    assert!(usual > 0.0 && loose < 0.0 && shut >= 0.0);
}
