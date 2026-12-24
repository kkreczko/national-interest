use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e.world.plagues.calm = true;
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn parties(e: &mut Engine, c: &str) {
    let sets: [(&str, &str, Views); 3] = [("Lewica", "Left", [-0.6, -0.3, -0.2, -0.1]), ("Centrum", "Centre", [0.1, 0.0, 0.0, 0.0]), ("Prawica", "Right", [0.4, 0.6, 0.5, 0.6])];
    let p = &mut e.world.country_mut(id(c)).politics;
    p.parties = sets.iter().map(|(pl, en, views)| Party { name_pl: (*pl).into(), name_en: (*en).into(), short: (*pl).into(), color: "#888888".into(), views: *views, polls: 0.3, ..Default::default() }).collect();
}

#[test]
fn historic_starts_give_every_cohort_a_past() {
    for y in [2000, 2008, 2014, 2022, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), y).unwrap());
        let e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), 1, "pl");
        for c in &e.world.countries {
            let g = &c.society.generations;
            assert!(g.ready && g.list.len() >= 5, "{}", c.iso3);
            for x in &g.list { assert!(x.marks.iter().all(|m| m.year <= y), "{} {}", c.iso3, x.born); }
        }
        let show = |k: &str| {
            let c = e.world.country(d.find_country(k).unwrap());
            c.society.generations.list.iter().rev().take(3).map(|g| format!("{} [{}]", g.born, g.marks.iter().map(|m| m.pl.clone()).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>()
        };
        println!("{y} POL {:?}\n{y} DEU {:?}", show("POL"), show("DEU"));
    }
}

#[test]
fn hyperinflation_and_war_cohorts_vote_differently_than_their_neighbours() {
    let e = engine(21);
    let look = |k: &str, born: i32| {
        let c = e.world.country(id(k));
        let g = c.society.generations.list.iter().find(|g| born >= g.born && born < g.born + ni_society::cohorts::SPAN).unwrap();
        (g.views, g.trust, g.protest, g.marks.iter().map(|m| (m.kind.id(), m.weight)).collect::<Vec<_>>())
    };
    let (old, young) = (look("ARG", 1962), look("ARG", 1998));
    println!("Argentyna rocznik 1962 {old:?}\nrocznik 1998 {young:?}");
    assert!(old.3.iter().any(|x| x.0 == "hyperinflation" || x.0 == "repression"));
    assert!(old.1 < young.1 - 0.02 || old.0[0] > young.0[0] + 0.05);
    let mut e = e;
    parties(&mut e, "DEU");
    let q = e.query(Viewer { country: Some(id("DEU")), omniscient: true }, "society.generations", &json!({"country": "DEU"})).unwrap();
    let list = q["cohorts"].as_array().unwrap();
    let votes = |i: usize| list[i]["votes"][0]["name"].as_str().unwrap_or("").to_string();
    println!("Niemcy: {} roczników, najstarszy głosuje na {}, najmłodszy na {}", list.len(), votes(0), votes(list.len() - 1));
    assert!(list.iter().any(|x| !x["marks"].as_array().unwrap().is_empty()));
    let far = list.iter().filter(|x| x["votes"][0]["share"].as_f64().unwrap_or(0.0) > 0.0).count();
    assert!(far > 3);
}

#[test]
fn a_lived_shock_shows_up_in_the_cohort_and_in_relations_years_later() {
    let mut e = engine(22);
    let born = e.world.date.year() - 20;
    let before = {
        let c = e.world.country(id("POL"));
        let g = c.society.generations.list.iter().find(|g| born >= g.born && born < g.born + ni_society::cohorts::SPAN).unwrap();
        (g.weight[MarkKind::Hyperinflation.i()], g.views[0], c.society.trust)
    };
    for _ in 0..60 {
        let c = e.world.country_mut(id("POL"));
        c.econ.m.inflation = 0.45;
        c.econ.m.unemployment = 0.2;
        months(&mut e, 1);
    }
    let c = e.world.country(id("POL"));
    let g = c.society.generations.list.iter().find(|g| born >= g.born && born < g.born + ni_society::cohorts::SPAN).unwrap();
    println!("rocznik {born}: hiperinflacja {:.2} (było {:.2}), poglądy {:?}, znaki {:?}", g.weight[MarkKind::Hyperinflation.i()], before.0, g.views, g.marks.iter().map(|m| m.kind.id()).collect::<Vec<_>>());
    assert!(g.weight[MarkKind::Hyperinflation.i()] > before.0 + 0.15);
    assert!(g.views[0] > before.1 + 0.02 && c.society.trust < before.2);
    assert!(c.society.generations.live.iter().any(|x| x.1 == MarkKind::Hyperinflation));
}

#[test]
fn quiet_decades_do_not_drift_the_generations() {
    let mut e = engine(23);
    let before: Vec<Vec<f64>> = e.world.countries.iter().map(|c| c.society.generations.base.clone()).collect();
    months(&mut e, 240);
    let mut worst = (0.0, String::new());
    for (c, b) in e.world.countries.iter().zip(before) {
        let now = &c.society.generations.base;
        for (x, y) in now.iter().zip(&b) { if (x - y).abs() > worst.0 { worst = ((x - y).abs(), c.iso3.clone()); } }
        assert!(c.society.generations.list.len() < 12, "{} {}", c.iso3, c.society.generations.list.len());
    }
    println!("największy dryf podstawy pokoleniowej w 20 lat {worst:?}");
    let pol = e.world.country(id("POL"));
    println!("POL roczniki: {:?}", pol.society.generations.list.iter().map(|g| (g.born, (g.size * 1000.0).round())).collect::<Vec<_>>());
    assert!(worst.0 < 0.2);
}
