use ni_core::prelude::*;
use ni_society::*;
use std::sync::Arc;

fn start(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(&GameData::locate(), year).unwrap()) }
fn fed(w: &mut World) { for c in &mut w.countries { c.politics.capital = 100.0; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } } }
fn engine(d: &Arc<GameData>, seed: u64) -> Engine {
    let mut e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    e.world.plagues.calm = true;
    fed(&mut e.world);
    e
}
fn months(e: &mut Engine, n: u32, f: impl Fn(&mut World)) { for _ in 0..n { fed(&mut e.world); f(&mut e.world); e.step_month(&[]); } }
fn id(d: &GameData, k: &str) -> CountryId { d.find_country(k).unwrap() }
fn urban(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.townspeople()).sum::<f64>() / c.population() }
fn slums(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.slums() * r.pop.total()).sum::<f64>() / c.population() }
fn farmers(c: &Country) -> f64 { c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() / c.regions.iter().flat_map(|r| &r.groups[..7]).map(|g| g.size).sum::<f64>() }
fn worker(c: &Country) -> f64 { c.regions.iter().map(|r| r.groups[0].approval * r.groups[0].size).sum::<f64>() / c.regions.iter().map(|r| r.groups[0].size).sum::<f64>() }

#[test]
fn towns_since_2000_grow_as_they_did() {
    let d = start(2000);
    let book = ni_core::model::towns::town_book(&d);
    let mut e = engine(&d, 1);
    let first: Vec<f64> = e.world.countries.iter().map(urban).collect();
    for c in &e.world.countries { if let Some(x) = book.of(&c.iso3, 2000) { assert!((urban(c) - x[0]).abs() < 0.03, "{}: {:.3} against {:.3}", c.iso3, urban(c), x[0]); } }
    months(&mut e, 22 * 12, |_| {});
    let (mut miss, mut still, mut n) = (0.0, 0.0, 0.0);
    for (c, was) in e.world.countries.iter().zip(&first) {
        let Some(x) = book.of(&c.iso3, 2022).filter(|_| c.alive()) else { continue };
        miss += (urban(c) - x[0]).powi(2);
        still += (was - x[0]).powi(2);
        n += 1.0;
        if ["CHN", "IND", "NGA", "POL", "BRA", "ETH"].contains(&c.iso3.as_str()) { println!("{}: {:.2} in 2000, {:.2} in 2022, the record says {:.2}; farmers {:.2}", c.iso3, was, urban(c), x[0], farmers(c)); }
    }
    let (miss, still) = ((miss / n).sqrt(), (still / n).sqrt());
    println!("towns miss the record of 2022 by {miss:.3}; if nothing had moved they would by {still:.3}");
    assert!(miss < 0.075 && miss < 0.75 * still);
}

#[test]
fn people_who_move_are_young_and_leave_the_fields() {
    let d = start(2000);
    let mut e = engine(&d, 2);
    let k = id(&d, "CHN");
    let look = |w: &World| { let c = w.country(k); (urban(c), farmers(c), c.population()) };
    let before = look(&e.world);
    months(&mut e, 120, |_| {});
    let after = look(&e.world);
    let c = e.world.country(k);
    let band = |i: usize| c.regions.iter().map(|r| r.pop.ages[i].iter().sum::<f64>() * r.pop.town[i]).sum::<f64>() / c.regions.iter().map(|r| r.pop.ages[i].iter().sum::<f64>()).sum::<f64>();
    println!("China in ten years: towns {:.2} to {:.2}, farmers {:.2} to {:.2}; towns hold {:.2} of those aged 25 to 29 and {:.2} of those above 70", before.0, after.0, before.1, after.1, band(5), band(14));
    assert!(after.0 > before.0 + 0.05 && after.1 < before.1 - 0.03 && band(5) > band(14) + 0.1);
    for r in e.world.countries.iter().flat_map(|c| &c.regions) { assert!(r.pop.town.len() == AGE_BANDS && r.pop.town.iter().chain([&r.pop.slum]).all(|x| (0.0..=1.0).contains(x)), "{:?}", r.pop.town); }
}

#[test]
fn dear_homes_keep_people_in_the_country_and_send_newcomers_to_slums() {
    let d = start(2014);
    let k = id(&d, "NGA");
    for seed in [3, 4] {
        let run = |strain: f64| {
            let mut e = engine(&d, seed);
            months(&mut e, 2, |_| {});
            months(&mut e, 72, |w| for r in &mut w.country_mut(k).regions { r.econ.home.strain = strain; });
            let c = e.world.country(k);
            [slums(c) / urban(c), c.society.towns.moved]
        };
        let (plain, placebo, dear) = (run(0.0), run(0.01), run(0.8));
        println!("Nigeria after six years, slums among townspeople and moves a year: {plain:?}, a placebo {placebo:?}, dear homes {dear:?}");
        for (i, (name, sign)) in [("slums", 1.0), ("moves", -1.0)].into_iter().enumerate() {
            let (real, noise) = (dear[i] - plain[i], (placebo[i] - plain[i]).abs());
            assert!(sign * real > 0.0 && real.abs() >= 3.0 * noise, "seed {seed}, {name}: {real} against {noise} under a placebo");
        }
    }
}

#[test]
fn slums_bring_disease_crime_and_anger() {
    let d = start(2014);
    let k = id(&d, "BRA");
    for seed in [3, 4] {
        let run = |more: f64| {
            let mut e = engine(&d, seed);
            months(&mut e, 2, |_| {});
            let was: Vec<f64> = e.world.country(k).regions.iter().map(|r| r.pop.slum).collect();
            months(&mut e, 48, |w| for (r, s) in w.country_mut(k).regions.iter_mut().zip(&was) { r.pop.slum = (s + more).clamp(0.0, 1.0); });
            let c = e.world.country(k);
            [c.society.ills.body.toll.iter().map(|r| r[4]).sum::<f64>(), c.society.crime, c.society.drivers["why.slums"], worker(c)]
        };
        let (plain, placebo, full) = (run(0.0), run(0.005), run(0.3));
        println!("Brazil after four years, infections, crime, support for slums, approval of workers: {plain:?}, a placebo {placebo:?}, slums {full:?}");
        for (i, (name, sign)) in [("infections", 1.0), ("crime", 1.0), ("support", -1.0), ("approval", -1.0)].into_iter().enumerate() {
            let (real, noise) = (full[i] - plain[i], (placebo[i] - plain[i]).abs());
            assert!(sign * real > 0.0 && real.abs() >= 3.0 * noise, "seed {seed}, {name}: {real} against {noise} under a placebo");
        }
    }
}

#[test]
fn an_old_save_receives_towns() {
    let d = start(2027);
    let mut e = engine(&d, 4);
    for c in &mut e.world.countries { c.society.towns = Default::default(); for r in &mut c.regions { r.pop.town.clear(); r.pop.slum = 0.0; r.pop.gap = None; } }
    months(&mut e, 2, |_| {});
    let c = e.world.country(id(&d, "POL"));
    println!("Poland has {:.2} of its people in towns", urban(c));
    assert!((urban(c) - 0.60).abs() < 0.03 && c.society.towns.since.is_some());
}

#[test]
fn every_rule_of_towns_has_a_mark() {
    let v = start(2027).extra("society/towns_rules.json").unwrap();
    let marks: Vec<String> = v["sources"].as_object().unwrap().values().flat_map(|x| x.as_object().unwrap().keys().flat_map(|k| k.split(',').map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>()).collect();
    for k in v.as_object().unwrap().keys().filter(|k| *k != "sources") { assert_eq!(marks.iter().filter(|m| *m == k).count(), 1, "{k} has no mark or more than one"); }
    for m in &marks { assert!(v.get(m).is_some(), "{m} is marked but does not exist"); }
}
