use ni_core::prelude::*;
use ni_server::{lab, scenario::shelf};
use std::{cell::Cell, path::Path, sync::Arc};

fn data(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), year).unwrap()) }

#[test]
fn the_island_is_a_whole_state_in_every_start() {
    for (year, seats, known) in [(2000, 225, 29), (2008, 113, 23), (2014, 113, 22), (2022, 113, 14), (2027, 113, 12)] {
        let d = data(year);
        let mut e = ni_server::new_engine(d.clone(), 5, "en");
        let (me, china) = (d.find_country("TWN").unwrap(), d.find_country("CHN").unwrap());
        let c = e.world.country(me);
        assert!(c.full() && c.regions.len() == 6, "{year}");
        assert_eq!(c.politics.parties.iter().map(|p| p.seats).sum::<u32>(), seats, "{year}");
        assert!(c.politics.holder(Office::HeadOfState).is_some() && c.politics.holder(Office::HeadOfGovernment).is_some(), "{year}");
        assert!(c.econ.m.gdp > 0.0 && c.forces.units.iter().any(|u| u.men > 0.0), "{year}");
        assert!(!c.market.list.is_empty() && c.market.list.iter().any(|l| c.firms[l.firm as usize].name == "Yushan Foundries"), "{year}: the exchange lists the foundry");
        let chip = d.industry("advanced_chip_ind");
        let made = |f: Option<FirmId>| c.econ.plants.iter().filter(|p| p.industry == chip && (f.is_none() || p.owner == f)).map(|p| p.capacity).sum::<f64>();
        let first = c.firms.iter().find(|f| f.name == "Yushan Foundries").unwrap();
        let share = made(Some(first.id)) / made(None);
        let want = d.extra("economy/leaders.json").unwrap()["TWN"][0]["share"][year.to_string()].as_f64().unwrap();
        assert!((share - want).abs() < 0.06, "{year}: the leading foundry makes {share:.2}, not {want}");
        assert!(c.regions.iter().filter(|r| c.econ.plants.iter().any(|p| p.owner == Some(first.id) && c.regions[p.region as usize].id == r.id)).count() >= 3, "{year}");
        let mut before = known_by(&e.world, me);
        assert_eq!(before.len(), known + 1, "{year}");
        assert_eq!(e.world.territory.claims.iter().filter(|k| k.by == china && c.regions.iter().any(|r| r.id == k.region)).count(), 6, "{year}");
        for _ in 0..12 { e.step_month(&[]); }
        let after = known_by(&e.world, me);
        before.retain(|x| !after.contains(x));
        assert!(before.len() <= 2 && after.len() <= known + 3, "{year}: {} recognised the island at once, {} withdrew", after.len(), before.len());
        e.check().unwrap();
    }
}
fn known_by(w: &World, c: CountryId) -> Vec<CountryId> { w.territory.statehood(c).unwrap().recognised.clone() }

#[test]
fn a_family_runs_against_the_undisturbed_world() {
    let d = data(2027);
    let f = shelf::families(&d).into_iter().find(|f| f.id == "taiwan").unwrap();
    assert!(lab::family(&d, "nothing", None, "en").is_err());
    assert!(lab::family(&d, "taiwan", Some(&[]), "en").is_err());
    let (mut plan, stories) = lab::family(&d, "taiwan", Some(&["foundries_destroyed".to_string(), "strait_blockaded".to_string()]), "en").unwrap();
    (plan.years, plan.runs) = (1, 1);
    let told = Cell::new(0);
    let done = lab::compare(d.clone(), &stories, &plan, "en", || true, |_, _, _| told.set(told.get() + 1)).unwrap();
    assert!(told.get() > 0 && done.runs.iter().all(|x| x.refused.is_empty()));
    let r = lab::summary(&done);
    for k in ["output", "trade_real", "inflation", "unemployment", "stock", "made.chip_ind", "made.advanced_chip_ind", "made.chip_tools_ind", "made.electronics_ind", "made.car_ind", "made.machinery_ind", "made.arms_ind", "price.semiconductors", "price.advanced_chips", "price.chip_equipment"] {
        assert!(r["table"]["world"][k][2]["average"].as_f64().is_some_and(f64::is_finite), "{k}");
    }
    for c in &f.countries { assert!(r["table"][c]["gdp_real"].is_array(), "{c}"); }
    assert!(r["table"]["exchanges"].as_object().unwrap().len() > 30 && r["table"]["currencies"]["TWN"].is_array());
    assert!(plan.branches[1].placebo && r["table"]["TWN"]["made.chip_ind"][2]["effect"]["average"]["real"] == false, "one repetition proves nothing");
    let made = |kind: &str, i: usize| r["table"]["TWN"][format!("made.{kind}")][i]["average"].as_f64().unwrap();
    let gone = plan.branches.iter().position(|b| b.scenario.as_deref() == Some("foundries_destroyed")).unwrap();
    let shut = plan.branches.iter().position(|b| b.scenario.as_deref() == Some("strait_blockaded")).unwrap();
    for kind in ["chip_ind", "advanced_chip_ind"] { assert!(made(kind, gone) < 0.35 * made(kind, 0), "without its plants the island cannot go on making {kind}: {} against {}", made(kind, gone), made(kind, 0)); }
    assert!(made("advanced_chip_ind", shut) < 0.5 * made("advanced_chip_ind", 0), "a blockaded island goes on making chips: {} against {}", made("advanced_chip_ind", shut), made("advanced_chip_ind", 0));
}

#[test]
fn only_what_exceeds_the_placebo_counts_as_an_effect() {
    let branch = |placebo| lab::Branch { placebo, ..Default::default() };
    let plan = lab::Plan { years: 1, runs: 3, branches: vec![branch(false), branch(true), branch(false), branch(false), branch(false)], ..Default::default() };
    let run = |b: usize, seed: u64, v: f64| lab::Run { branch: b, seed, series: [("world".to_string(), [("output".to_string(), vec![100.0, v, v])].into_iter().collect())].into_iter().collect(), events: vec![], refused: vec![], decisions: vec![], seconds: 0.0 };
    let runs = [(1, 100.0), (2, 110.0), (3, 95.0)].into_iter().flat_map(|(seed, base)| {
        let odd = if seed == 2 { -1.0 } else { 1.0 };
        [(0, base), (1, base * (1.0 + 0.01 * odd)), (2, base * 0.9), (3, base * (1.0 + 0.1 * odd)), (4, base * 1.02)].into_iter().map(move |(b, v)| (b, seed, v))
    }).map(|(b, seed, v)| run(b, seed, v)).collect();
    let r = lab::summary(&lab::Report { plan, start: 0, months: 2, runs, cancelled: false });
    let real = |b: usize| r["table"]["world"]["output"][b]["effect"]["average"]["real"].as_bool().unwrap();
    assert_eq!([0, 1, 2, 3, 4].map(real), [false, false, true, false, false]);
    let of = |b: usize, k: &str| r["table"]["world"]["output"][b]["effect"]["average"][k].as_f64().unwrap();
    assert!((of(2, "value") + 0.1).abs() < 1e-9);
    let mean = 305.0 / 3.0;
    let spread = ([100.0, 110.0, 95.0].iter().map(|x: &f64| (x - mean).powi(2)).sum::<f64>() / 2.0).sqrt() / mean;
    assert!((of(2, "chance") - spread).abs() < 1e-9 && (of(2, "noise") - 0.01).abs() < 1e-9, "replays differ by {}, the placebo moves {}", of(2, "chance"), of(2, "noise"));
}
