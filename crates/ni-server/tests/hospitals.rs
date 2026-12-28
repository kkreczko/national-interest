use ni_core::prelude::*;
use ni_server::probe::{change, pick, Figures};
use std::{collections::BTreeMap, sync::Arc};

const KEYS: [&str; 9] = ["society.hospitals.wait", "society.hospitals.avoidable_per_100k", "society.hospitals.staff[doctors].per_1000", "society.hospitals.staff[doctors].left", "society.hospitals.medicines", "society.hospitals.load", "society.hospitals.pay", "society.health.body.life", "core.balance_to_gdp"];
type Worlds = BTreeMap<String, Figures>;

fn run(seed: u64, months: i32, at: &[&str], mut each: impl FnMut(&mut Engine, i32), laws: &[(&str, &str)]) -> Worlds {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, text) in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    }
    for m in 0..months { each(&mut e, m); e.step_month(&[]); }
    let keys = KEYS.map(String::from);
    at.iter().map(|k| (k.to_string(), pick(&e, d.find_country(k).unwrap(), &keys))).collect()
}
fn shift(a: &Worlds, b: &Worlds, at: &str, key: &str) -> f64 { change(a[at][key], b[at][key]) }
const WAIT: &str = "society.hospitals.wait";
const LOST: &str = "society.hospitals.avoidable_per_100k";
const DOCTORS: &str = "society.hospitals.staff[doctors].per_1000";

#[test]
fn better_pay_keeps_doctors_where_they_leave_and_moves_little_where_nobody_does() {
    let at = ["POL", "ROU", "BGR", "MEX", "KOR"];
    let left = "society.hospitals.staff[doctors].left";
    for seed in [1, 2] {
        let base = run(seed, 60, &at, |_, _| {}, &[]);
        let raise = "Raise the pay of doctors and nurses by 40%.";
        let with = run(seed, 60, &at, |_, _| {}, &[("POL", raise), ("ROU", raise), ("BGR", raise), ("MEX", raise), ("KOR", "Declare a new national holiday.")]);
        for k in at { println!("seed {seed} {k}: {:.0} leave a year; doctors {:+.2}%, leaving {:+.1}%, waiting {:+.1}%, avoidable deaths {:+.1}%, pay {:+.1}%", base[k][left], 100.0 * shift(&base, &with, k, DOCTORS), 100.0 * shift(&base, &with, k, left), 100.0 * shift(&base, &with, k, WAIT), 100.0 * shift(&base, &with, k, LOST), 100.0 * shift(&base, &with, k, "society.hospitals.pay")); }
        for k in &at[..3] {
            assert!(shift(&base, &with, k, DOCTORS) > 3.0 * shift(&base, &with, "KOR", DOCTORS).abs().max(0.001), "{k}: doctors");
            assert!(shift(&base, &with, k, left) < -0.1, "{k}: as many leave as before");
        }
        assert!(shift(&base, &with, "MEX", DOCTORS).abs() < 0.005, "MEX: pay moved doctors although hardly any leave");
    }
}

#[test]
fn a_blockade_of_medicines_renewed_for_nine_months_thins_the_pharmacies() {
    let at = ["POL", "MEX", "KOR"];
    for seed in [1, 2] {
        let shut = |on: &'static [&'static str]| { let mut kept = None; move |e: &mut Engine, _: i32| {
            let since = e.world.date;
            let cause = *kept.get_or_insert_with(|| e.world.cause(None, "cause.law", args! {}, false));
            for c in &mut e.world.countries { c.measures.retain(|m| m.cause != cause); }
            for k in on { let to = e.data.find_country(k).unwrap(); for c in e.world.countries.iter_mut().filter(|c| c.id != to) { c.measures.push(Measure { op: LawOp::Embargo { country: k.to_string(), good: Some("pharmaceuticals".into()), on: true }, since, until: None, cause }); } }
        } };
        let base = run(seed, 9, &at, |_, _| {}, &[]);
        let with = run(seed, 9, &at, shut(&["POL", "MEX"]), &[]);
        for k in at { println!("seed {seed} {k}: medicines {:.2} to {:.2}, avoidable deaths {:+.1}%", base[k]["society.hospitals.medicines"], with[k]["society.hospitals.medicines"], 100.0 * shift(&base, &with, k, LOST)); }
        for k in &at[..2] {
            assert!(with[*k]["society.hospitals.medicines"] < base[*k]["society.hospitals.medicines"] - 0.05, "{k}: the pharmacies stayed full");
            assert!(shift(&base, &with, k, LOST) > 3.0 * shift(&base, &with, "KOR", LOST).abs().max(0.005), "{k}: nobody died of it");
        }
    }
}

#[test]
fn a_war_fills_the_beds() {
    let e = |start| { let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()); let mut e = ni_server::new_engine(d, 1, "en"); for _ in 0..6 { e.step_month(&[]); } e };
    let now = e(2027);
    let of = |k: &str| { let c = now.world.country(now.data.find_country(k).unwrap()); let hurt: f64 = c.regions.iter().map(|r| r.ward.inside[0]).sum::<f64>() / c.population(); let worst = c.regions.iter().map(|r| r.ward.load).fold(0.0, f64::max); (hurt, worst, c.society.hospitals.load / c.society.hospitals.at("load")) };
    for k in ["UKR", "RUS", "POL", "ESP"] { let x = of(k); println!("{k}: {:.4} wounded in hospital per 1000 people, fullest region {:.2}, load against the start {:.3}", x.0, x.1, x.2); }
    assert!(of("UKR").0 > 10.0 * of("POL").0.max(1e-4) && of("UKR").1 > 1.0 && of("ESP").0 < 1e-4);
}

#[test]
fn an_epidemic_already_met_does_not_swamp_the_hospitals() {
    let d = Arc::new(GameData::load_start(&GameData::locate(), 2022).unwrap());
    let mut e = ni_server::new_engine(d, 1, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for k in ["GBR", "DEU", "ITA", "USA"] { let load = e.world.country(e.data.find_country(k).unwrap()).society.hospitals.load; println!("{k}: load {load:.2} early in 2022"); assert!((0.8..1.1).contains(&load), "{k}: {load}"); }
}

#[test]
fn every_text_of_the_hospitals_exists_in_both_languages() {
    let d = GameData::load(&GameData::locate()).unwrap();
    for k in ["full", "strike", "flight", "drugs", "wait"] { for part in ["title", "body"] { assert!(d.has_text(&format!("event.hospital.{k}.{part}")), "{k}"); } }
    for k in ["hospital_load", "hospital_wait", "avoidable_deaths", "medical_staff", "medicine_supply", "rescue_minutes", "private_care"] { assert!(d.has_text(&format!("concept.{k}")) && d.has_text(&format!("concept.{k}.about")), "{k}"); }
    assert!(d.has_text("option.build_hospital"));
}
