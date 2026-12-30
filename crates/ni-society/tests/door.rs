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
fn worry(e: &Engine, c: CountryId) -> f64 { e.world.country(c).society.issues.iter().find(|x| x.0 == "issue.migration").map_or(0.0, |x| x.1) }

#[test]
fn worry_about_newcomers_follows_arrivals_and_fades_when_nobody_comes() {
    let me = id("CAN");
    let run = |open: f64| {
        let mut e = engine(7);
        let p = data().policy("immigration");
        for _ in 0..12 { e.step_month(&[]); }
        let before = worry(&e, me);
        e.world.country_mut(me).policies[p.i()] = open;
        for _ in 0..24 { e.step_month(&[]); }
        let soon = worry(&e, me);
        for _ in 0..120 { e.step_month(&[]); }
        (before, soon, worry(&e, me), e.world.country(me).society.migration / e.world.country(me).population(), e.world.country(me).society.foreign_born)
    };
    let (wide, shut) = (run(1.0), run(0.0));
    println!("share of worries before, after two years, after twelve, arrivals, born abroad: open {wide:?}, shut {shut:?}");
    assert!(wide.1 > wide.0 && shut.1 < shut.0);
    assert!(shut.2 < 0.6 * shut.0, "the worry stays although nobody comes: {shut:?}");
    assert!(wide.2 > shut.2);
}

#[test]
fn people_missing_from_work_show_where_the_working_ages_shrink_and_not_where_they_grow() {
    let mut e = engine(8);
    let unset = e.world.countries.iter().filter(|c| c.econ.x.u_natural == 0.0).count();
    println!("without the economy {unset} of {} states have no natural level of unemployment; each is given the one it has", e.world.countries.len());
    for c in &mut e.world.countries { c.econ.x.u_natural = c.econ.m.unemployment; }
    for _ in 0..72 { e.step_month(&[]); }
    let look = |k: &str| { let x = e.world.country(id(k)).society.folk.door; (x.missing, x.case) };
    let (old, young) = (["DEU", "JPN", "KOR", "ITA"].map(look), ["NGA", "PAK", "ETH", "COD"].map(look));
    println!("missing workers and the case for opening: old {old:?}, young {young:?}");
    assert!(old.iter().all(|x| x.0 > 0.01 && x.1 > 0.0), "{old:?}");
    assert!(young.iter().all(|x| x.0 == 0.0 && x.1 == 0.0), "{young:?}");
}
