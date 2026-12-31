use ni_core::prelude::*;
mod held;
use ni_server::probe::{change, pick, Figures};
use std::{collections::BTreeMap, sync::Arc};

const KEYS: [&str; 9] = ["society.hospitals.wait", "society.hospitals.avoidable_per_100k", "society.hospitals.staff[doctors].per_1000", "society.hospitals.staff[doctors].left", "society.hospitals.medicines", "society.hospitals.load", "society.hospitals.pay", "society.health.body.life", "core.balance_to_gdp"];
type Worlds = BTreeMap<String, Figures>;

fn run(seed: u64, months: i32, at: &[&str], each: impl FnMut(&mut Engine, i32), laws: &[(&str, &str)]) -> Worlds {
    let e = run_whole(seed, months, each, laws);
    let keys = KEYS.map(String::from);
    at.iter().map(|k| (k.to_string(), pick(&e, e.data.find_country(k).unwrap(), &keys))).collect()
}
fn run_whole(seed: u64, months: i32, mut each: impl FnMut(&mut Engine, i32), laws: &[(&str, &str)]) -> Engine {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, text) in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    }
    for m in 0..months { each(&mut e, m); e.step_month(&[]); }
    e
}
fn shift(a: &Worlds, b: &Worlds, at: &str, key: &str) -> f64 { change(a[at][key], b[at][key]) }
const LOST: &str = "society.hospitals.avoidable_per_100k";
const DOCTORS: &str = "society.hospitals.staff[doctors].per_1000";

#[test]
fn better_pay_in_the_public_service_keeps_doctors() {
    const AT: [&str; 4] = ["POL", "BGR", "MEX", "ROU"];
    type World = (Vec<Worlds>, held::Watch);
    let left = "society.hospitals.staff[doctors].left";
    let pay = "society.hospitals.pay";
    let world = |seed: u64, text: Option<&'static str>| -> World {
        let (mut months, mut watch, mut phased) = (vec![], None::<held::Watch>, BTreeMap::new());
        let keys = KEYS.map(String::from);
        let laws: Vec<(&str, &str)> = text.map_or(vec![], |t| AT.map(|k| (k, t)).to_vec());
        let mut note = |e: &Engine| months.push(AT.iter().map(|k| (k.to_string(), pick(e, e.data.find_country(k).unwrap(), &keys))).collect::<Worlds>());
        let last = run_whole(seed, 60, |e, m| {
            if m == 0 { held::play(e, &AT, &["policy:public_wages", "action:state.freeze_pay", "action:society.health_care"]); watch = Some(held::Watch::new(e, &AT, &["public_wages"], None)); }
            else { watch.as_mut().unwrap().look(e, m, &phased); note(e); }
            phased = watch.as_ref().unwrap().phased(e);
        }, &laws);
        let mut watch = watch.unwrap();
        watch.look(&last, 60, &phased);
        note(&last);
        (months, watch)
    };
    let all = |seeds: &[u64]| -> Vec<[World; 3]> { std::thread::scope(|s| {
        let world = &world;
        let runs: Vec<_> = seeds.iter().map(|&seed| s.spawn(move || [world(seed, None), world(seed, Some("Increase lobbying transparency.")), world(seed, Some("Raise public sector pay by 40%."))])).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    }) };
    let clean = |arms: &Vec<[World; 3]>, i: usize, k: &str| { let first = arms[i].iter().zip(["untouched", "placebo", "law"]).min_by_key(|(w, _)| w.1.clean(k, 60)).unwrap(); (first.0.1.clean(k, 60), first.0.1.broken.get(k).map_or(String::new(), |b| format!("{} world, {}", first.1, b.1))) };
    let mut seeds = vec![4, 5, 6];
    let mut arms = all(&seeds);
    let mut found = held::choose(&AT, &seeds, 12, |i, k| clean(&arms, i, k));
    for extra in [7, 8] { if found.1 { arms.extend(all(&[extra])); seeds.push(extra); found = held::choose(&AT, &seeds, 12, |i, k| clean(&arms, i, k)); } }
    let mut faults: Vec<String> = vec![];
    let mut measured = 0;
    for k in AT {
        let pairs = &found.0[k];
        if pairs.len() < 3 { println!("{k}: cannot be measured this way, {} clean seeds of {}", pairs.len(), seeds.len()); continue; }
        measured += 1;
        let moved = |key: &str| {
            let v: Vec<(f64, f64)> = pairs.iter().map(|&(i, month)| { let at = |w: usize| &arms[i][w].0[month as usize - 1]; (shift(at(1), at(2), k, key), shift(at(0), at(1), k, key)) }).collect();
            (v.iter().map(|x| x.0).sum::<f64>() / 3.0, v.iter().map(|x| x.1.abs()).sum::<f64>() / 3.0, v)
        };
        for key in [left, DOCTORS, pay] {
            let (law, placebo, each) = moved(key);
            println!("{k} {key}: {:+.2}% (placebo {:.2}%) from {}", 100.0 * law, 100.0 * placebo, each.iter().zip(pairs).map(|(x, p)| format!("seed {} month {}: {:+.2}% ({:+.2}%)", seeds[p.0], p.1, 100.0 * x.0, 100.0 * x.1)).collect::<Vec<_>>().join(", "));
        }
        let (leaving, doctors) = (moved(left), moved(DOCTORS));
        if leaving.0 >= -3.0 * leaving.1.max(0.03) { faults.push(format!("{k}: as many leave as before")); }
        if doctors.0 <= 3.0 * doctors.1.max(0.001) { faults.push(format!("{k}: doctors")); }
    }
    assert!(measured > 0, "no state could be measured");
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn a_blockade_of_medicines_renewed_for_nine_months_thins_the_pharmacies() {
    let at = ["POL", "MEX", "KOR"];
    for seed in [1, 2] {
        let shut = |on: &'static [&'static str]| { let mut kept = None; move |e: &mut Engine, _: i32| {
            e.step(&[]);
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
