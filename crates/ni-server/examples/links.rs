use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

const CASES: [(&str, &str); 18] = [
    ("basic_income", "Pay every adult a basic income of a quarter of the average wage."),
    ("cannabis", "Legalise cannabis."),
    ("amnesty", "Release all prisoners in a general amnesty."),
    ("drugs", "Decriminalise all drugs."),
    ("prohibition", "Ban alcohol."),
    ("harsh_sentences", "Much harsher sentences for all crimes."),
    ("police", "Double spending on the police and the courts."),
    ("death_penalty", "Restore the death penalty."),
    ("short_week", "A working week of 32 hours."),
    ("no_minimum_wage", "Abolish the minimum wage."),
    ("private_health", "Privatise health care."),
    ("open_borders", "Open the borders to all immigrants."),
    ("conscription", "Compulsory military service for everyone."),
    ("wealth_tax", "A wealth tax of 3% a year."),
    ("rent_freeze", "Freeze rents."),
    ("no_social_media", "Ban social media."),
    ("child_benefit", "Triple the child benefit."),
    ("retire_early", "Lower the retirement age to 55."),
];
type Leaves = ni_server::probe::Figures;

fn run(data: &Arc<GameData>, seed: u64, states: &[CountryId], months: i32, text: Option<&str>) -> (Vec<Leaves>, String) {
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    let mut read = String::new();
    if let Some(t) = text {
        for (i, c) in states.iter().enumerate() {
            let r = ni_server::programme::enact(&mut e, *c, t);
            if i == 0 { read = match r { Ok((points, later)) => format!("{} | later {}", serde_json::to_string(&points).unwrap_or_default(), later.len()), Err(x) => format!("NOT READ: {x}") }; }
        }
    }
    for _ in 0..months { e.step_month(&[]); }
    (states.iter().map(|c| ni_server::probe::figures(&e, *c)).collect(), read)
}

fn median(v: &mut [f64]) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let months: i32 = a.first().and_then(|x| x.parse().ok()).unwrap_or(60);
    let seeds: Vec<u64> = a.get(1).map_or(vec![1, 2], |x| x.split(',').filter_map(|s| s.parse().ok()).collect());
    let isos: Vec<&str> = a.get(2).map_or(vec!["POL", "USA", "DEU", "BRA", "JPN", "TUR"], |x| x.split(',').collect());
    let only: Option<Vec<&str>> = a.get(3).map(|x| x.split(',').collect());
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let states: Vec<CountryId> = isos.iter().map(|k| data.find_country(k).expect("country")).collect();
    let t = std::time::Instant::now();
    let base: Vec<Vec<Leaves>> = seeds.iter().map(|s| run(&data, *s, &states, months, None).0).collect();
    println!("baseline: {} seeds, {} states, {} months, {} figures per state, {:.0} s", seeds.len(), states.len(), months, base[0][0].len(), t.elapsed().as_secs_f64());
    if only.as_ref().is_some_and(|o| o.contains(&"names")) { for (k, v) in &base[0][0] { if !k.contains("region:") && !k.contains("firm:") && !k.contains("politics.parties") { println!("{k} = {v:.5}"); } } return; }
    let mut chaos: BTreeMap<String, f64> = BTreeMap::new();
    let cases: Vec<(&str, &str)> = std::iter::once(("placebo", "Declare a new national holiday.")).chain(CASES).collect();
    for (id, text) in cases {
        if id != "placebo" && only.as_ref().is_some_and(|o| !o.contains(&id)) { continue; }
        let mut pairs: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
        let mut read = String::new();
        for (j, s) in seeds.iter().enumerate() {
            let (got, r) = run(&data, *s, &states, months, Some(text));
            if j == 0 { read = r; }
            for (i, l) in got.iter().enumerate() { for (k, v) in l { if let Some(b) = base[j][i].get(k) { pairs.entry(k.clone()).or_default().push((*b, *v)); } } }
        }
        let rel = ni_server::probe::change;
        if id == "placebo" {
            for (k, v) in &pairs { let mut d: Vec<f64> = v.iter().map(|(b, x)| rel(*b, *x).abs()).collect(); chaos.insert(k.clone(), median(&mut d)); }
            let mut all: Vec<f64> = chaos.values().copied().collect();
            let n = all.len();
            all.sort_by(f64::total_cmp);
            println!("placebo ({text}) read as: {}", read.chars().take(300).collect::<String>());
            println!("butterfly noise over {n} figures: median {:.2}%, 75th {:.2}%, 90th {:.2}%, 99th {:.2}%", all[n / 2] * 100.0, all[n * 3 / 4] * 100.0, all[n * 9 / 10] * 100.0, all[n * 99 / 100] * 100.0);
            continue;
        }
        println!("\n== {id}: {text}");
        println!("read as: {}", read.chars().take(700).collect::<String>());
        let mut rows: Vec<(f64, String)> = vec![];
        let mut by_view: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (k, v) in &pairs {
            let n = v.len();
            let mut d: Vec<f64> = v.iter().map(|(b, x)| rel(*b, *x)).collect();
            let up = d.iter().filter(|x| **x > 0.0).count();
            let agree = up.max(n - up) as f64 / n as f64;
            let m = median(&mut d);
            let noise = chaos.get(k).copied().unwrap_or(0.0);
            let mut b: Vec<f64> = v.iter().map(|x| x.0).collect();
            let mut x: Vec<f64> = v.iter().map(|x| x.1).collect();
            let line = format!("{:+8.2}%  agree {:3.0}%  noise {:5.2}%  {:>12.4} -> {:<12.4} {k}", m * 100.0, agree * 100.0, noise * 100.0, median(&mut b), median(&mut x));
            let view = k.split('.').take(2).collect::<Vec<_>>().join(".");
            let real = agree >= 0.8 && m.abs() > 0.002 && m.abs() > 3.0 * noise && n * 3 >= seeds.len() * states.len() * 2;
            if k.starts_with("core.") { println!("  {} {line}", if real { "*" } else { " " }); continue; }
            let e = by_view.entry(view).or_insert((0, 0));
            e.1 += 1;
            if real { e.0 += 1; if !k.contains("region:") && !k.contains("firm:") { rows.push((m.abs() / (noise + 0.002), line)); } }
        }
        println!("  moved beyond the noise, by view: {}", by_view.iter().map(|(k, (a, b))| format!("{k} {a}/{b}")).collect::<Vec<_>>().join(", "));
        rows.sort_by(|x, y| y.0.total_cmp(&x.0));
        for (_, line) in rows.iter().take(70) { println!("    {line}"); }
        println!("  ({} named figures moved, {:.0} s so far)", rows.len(), t.elapsed().as_secs_f64());
    }
}
