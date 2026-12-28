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
fn better_pay_in_the_public_service_keeps_doctors() {
    let at = ["POL", "BGR", "MEX", "ROU"];
    let left = "society.hospitals.staff[doctors].left";
    let seeds = [1, 2, 3];
    let arms: Vec<[Worlds; 3]> = std::thread::scope(|s| {
        let runs = seeds.map(|seed| s.spawn(move || {
            let law = |text: &'static str| run(seed, 60, &at, |_, _| {}, &at.map(|k| (k, text)));
            [run(seed, 60, &at, |_, _| {}, &[]), law("Increase lobbying transparency."), law("Raise public sector pay by 40%.")]
        }));
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let pay = "society.hospitals.pay";
    for (seed, [base, same, with]) in seeds.iter().zip(&arms) {
        for k in at {
            let both = |key: &str| format!("{:+.2}% (placebo {:+.2}%)", 100.0 * shift(same, with, k, key), 100.0 * shift(base, same, k, key));
            println!("seed {seed} {k}: {:.0} leave a year; doctors {}, leaving {}, waiting {}, avoidable deaths {}, pay {}", base[k][left], both(DOCTORS), both(left), both(WAIT), both(LOST), both(pay));
        }
    }
    let found = |k: &str, key: &str| { let n = arms.len() as f64; (arms.iter().map(|[_, same, with]| shift(same, with, k, key)).sum::<f64>() / n, arms.iter().map(|[base, same, _]| shift(base, same, k, key).abs()).sum::<f64>() / n) };
    for k in at { let (d, l, p) = (found(k, DOCTORS), found(k, left), found(k, pay)); println!("{k}, mean of the seeds: doctors {:+.2}% (placebo {:.2}%), leaving {:+.2}% (placebo {:.2}%), pay {:+.2}% (placebo {:.2}%)", 100.0 * d.0, 100.0 * d.1, 100.0 * l.0, 100.0 * l.1, 100.0 * p.0, 100.0 * p.1); }
    for k in ["POL", "BGR", "MEX"] { let doctors = found(k, DOCTORS); assert!(doctors.0 > 3.0 * doctors.1.max(0.001), "{k}: doctors"); }
    for k in ["POL", "MEX"] { let leaving = found(k, left); assert!(leaving.0 < -3.0 * leaving.1.max(0.03), "{k}: as many leave as before"); }
    for k in ["BGR", "ROU"] {
        println!("{k}: the government changes pay on its own, so leaving is not held to three times the placebo, only to its direction in every seed");
        for (seed, [_, same, with]) in seeds.iter().zip(&arms) { assert!(shift(same, with, k, left) < 0.0, "seed {seed} {k}: better pay did not keep doctors"); }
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
