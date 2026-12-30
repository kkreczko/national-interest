use ni_core::prelude::*;
use ni_society::*;
use serde_json::json;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; c.tech.level.insert("biotech".into(), 2019.0); for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e.world.plagues.calm = true;
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn wave(seed: u64, level: f64, masks: f64) -> (f64, f64) {
    let mut e = engine(seed);
    plague::unleash(&mut e.world, &data(), "influenza", data().find_region("FRA-IDF").unwrap()).unwrap();
    let (mut all, mut top) = (0.0, 0.0f64);
    for _ in 0..24 {
        let q = &mut e.world.country_mut(id("FRA")).society.response;
        (q.schools, q.masks) = (level, masks);
        e.step_month(&[]);
        let q = &e.world.country(id("FRA")).society.response;
        all += q.cases;
        top = top.max(q.cases);
    }
    (all, top)
}

#[test]
fn closed_schools_slow_a_flu_as_much_as_the_french_record_says() {
    let mut mean = 0.0;
    for seed in [1, 2, 3] {
        let (open, same, shut) = (wave(seed, 0.0, 0.0), wave(seed, 0.0, 0.001), wave(seed, 1.0, 0.0));
        println!("seed {seed}: cases {:.0} k, closed schools {:+.1}% cases, {:+.1}% at the peak; placebo {:+.2}%", open.0, 100.0 * (shut.0 / open.0 - 1.0), 100.0 * (shut.1 / open.1 - 1.0), 100.0 * (same.0 / open.0 - 1.0));
        assert!(shut.0 < open.0 && (shut.0 / open.0 - 1.0).abs() > 3.0 * (same.0 / open.0 - 1.0).abs());
        mean += (1.0 - shut.0 / open.0) / 3.0;
    }
    println!("mean {:.1}%", 100.0 * mean);
    assert!((0.13..=0.17).contains(&mean));
}

#[test]
fn lessons_lost_stay_with_the_year_groups_and_lower_what_they_make() {
    let run = |shut: bool| {
        let mut e = engine(4);
        plague::unleash(&mut e.world, &data(), "coronavirus", data().find_region("POL-MZ").unwrap()).unwrap();
        e.world.country_mut(id("POL")).policies[data().policy("decentralization").i()] = 0.0;
        for _ in 0..3 { e.step_month(&[]); }
        let before = e.world.country(id("POL")).society.folk.clone();
        let mut home = 0.0f64;
        let mut months = 0;
        while months < 10 {
            e.world.plagues.list[0].known = Some(e.world.date);
            e.world.country_mut(id("POL")).society.response.schools = if shut { 1.0 } else { 0.0 };
            if schools::session(e.world.date, 52.0, school_rules(&data())) > 0.0 { months += 1; }
            e.step_month(&[]);
            home = home.max(e.world.country(id("POL")).society.response.home);
        }
        let after = e.world.country(id("POL")).society.folk.clone();
        (before, after, home)
    };
    let (_, open, none) = run(false);
    let (before, shut, home) = run(true);
    let lost = shut.pupils_missed(school_rules(&data())) - open.pupils_missed(school_rules(&data()));
    println!("pupils lost {lost:.2} of a school year against {:.2}; {:.1}% of workers at home", open.pupils_missed(school_rules(&data())), 100.0 * home);
    assert!((0.6..0.95).contains(&lost) && none == 0.0 && (0.03..0.16).contains(&home));
    assert!((shut.adults_missed(school_rules(&data())) - before.adults_missed(school_rules(&data()))).abs() < 0.05);
    let mut later = shut.clone();
    let mut other = open.clone();
    for _ in 0..12 { for f in [&mut later, &mut other] { f.turn(); let n = f.men[1]; f.men[0] = n; f.women[0] = n; } }
    let cost = later.taught_output(&data()) / other.taught_output(&data()) - 1.0;
    println!("twelve years later output per worker {:+.2}%", 100.0 * cost);
    assert!((-0.03..-0.003).contains(&cost));
}

#[test]
fn a_region_can_close_and_open_on_its_own() {
    let mut e = engine(5);
    let me = id("POL");
    let ask = |e: &mut Engine, v: Value| e.execute(Command::new(me, Source::Player, "society.health_policy", v));
    assert!(ask(&mut e, json!({"schools": 1.0})).unwrap_err().contains("no epidemic"));
    let i = plague::unleash(&mut e.world, &data(), "coronavirus", data().find_region("POL-MZ").unwrap()).unwrap();
    e.world.plagues.list[i].known = Some(e.world.date);
    let (here, there) = (data().find_region("POL-MZ").unwrap(), e.world.country(me).regions.iter().map(|r| r.id).find(|r| *r != data().find_region("POL-MZ").unwrap()).unwrap());
    ask(&mut e, json!({"schools": 1.0, "region": "POL-MZ"})).unwrap();
    let q = &e.world.country(me).society.response;
    assert!(q.schools_in(here) == 1.0 && q.schools_in(there) == 0.0);
    assert!(ask(&mut e, json!({"schools": 1.0, "masks": 1.0, "region": "POL-MZ"})).is_err());
    assert!(ask(&mut e, json!({"schools": 1.0, "region": "DEU-BY"})).is_err());
    ask(&mut e, json!({"schools": 1.0})).unwrap();
    ask(&mut e, json!({"schools": 0.0, "region": "POL-MZ"})).unwrap();
    let q = &e.world.country(me).society.response;
    assert!(q.schools_in(here) == 0.0 && q.schools_in(there) == 1.0);
    let copy: Response = serde_json::from_str(&serde_json::to_string(q).unwrap()).unwrap();
    assert_eq!(copy.schools_in(here), 0.0);
}

#[test]
fn the_closures_of_the_pandemic_are_lost_lessons_at_the_start() {
    let mut e = engine(6);
    e.step_month(&[]);
    let lost = |k: &str| { let f = &e.world.country(id(k)).society.folk; f.missed.iter().copied().fold(0.0, f64::max) };
    let list = ["AUS", "BEL", "BRA", "COL", "DNK", "DEU", "ITA", "MEX", "NLD", "ZAF", "ESP", "SWE", "CHE", "GBR", "USA"];
    let mean = list.iter().map(|k| lost(k)).sum::<f64>() / list.len() as f64;
    println!("mean loss of the hardest hit year group in 15 states {mean:.2}, SWE {:.2}, BRA {:.2}", lost("SWE"), lost("BRA"));
    assert!((0.25..0.45).contains(&mean) && lost("BRA") > lost("SWE"));
    assert!((e.world.country(id("POL")).society.folk.taught_output(&data()) - 1.0).abs() < 1e-4);
}
