use ni_core::prelude::*;
use std::{sync::Arc, time::Instant};

const FIGURES: [&str; 14] = ["growth", "inflation", "unemployment", "balance", "balance_gdp", "debt", "debt_gdp", "bond_yield", "approval", "stability", "fx", "wage", "polls", "trade.balance"];

fn busy() -> f64 { let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default(); let v: Vec<f64> = s.rsplit(')').next().unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect(); (v.get(10).unwrap_or(&0.0) + v.get(11).unwrap_or(&0.0)) * 10.0 }
fn weigh(at: &str, v: &Value, out: &mut std::collections::BTreeMap<String, usize>) { for (k, x) in v.as_object().into_iter().flatten() { *out.entry(format!("{at}{k}")).or_default() += x.to_string().len(); } }

fn main() {
    let get = |k: &str, d: usize| std::env::args().skip_while(|a| a != &format!("--{k}")).nth(1).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (months, seed) = (get("months", 36), get("seed", 5) as u64);
    let iso = std::env::args().skip_while(|a| a != "--country").nth(1).unwrap_or("POL".into());
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let me = data.find_country(&iso).expect("country");
    for off in [false, true] {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        e.execute(ni_server::game::control(&data, me, &Controller::Player { player: 0 })).expect("control");
        for c in &mut e.world.countries { c.why.off = off; }
        e.step_month(&[]);
        let (t, b) = (Instant::now(), busy());
        let mut odd: Vec<(f64, String)> = vec![];
        let mut left: Vec<Vec<f64>> = vec![vec![]; FIGURES.len()];
        for _ in 1..months {
            e.step_month(&[]);
            for c in e.world.countries.iter().filter(|c| c.alive()) { for f in ["approval", "stability", "polls"] { if let Some(x) = c.why.change(f, 1) { odd.push((x.rest().abs(), format!("{f} {} {}-{} rest {:+.4} of {:.4} -> {:.4}", c.iso3, e.world.date.year(), e.world.date.month(), x.rest(), x.from, x.to))); } } }
            for (n, f) in FIGURES.iter().enumerate() { if let Some(x) = e.world.country(me).why.change(f, 1) { left[n].push(x.rest().abs() / x.moved().max(1e-12)); } }
        }
        let raw = e.raw().expect("save");
        println!("kept {}: {:.0} ms a month, {:.0} ms of processor, save {} kB raw, {} kB packed", !off, t.elapsed().as_secs_f64() * 1000.0 / (months - 1) as f64, (busy() - b) / (months - 1) as f64, raw.len() >> 10, Engine::pack(&raw).expect("pack").len() >> 10);
        if off { continue; }
        odd.sort_by(|a, b| b.0.total_cmp(&a.0));
        for f in ["approval", "stability", "polls"] { for x in odd.iter().filter(|x| x.1.starts_with(f)).take(12) { println!("largest left: {}", x.1); } }
        let mut sizes = Default::default();
        for c in &e.world.countries { let v = json!(c.why); weigh("", &v, &mut sizes); weigh("book.", &v["book"], &mut sizes); weigh("trail.", &v["trails"], &mut sizes); }
        let mut sizes: Vec<_> = sizes.into_iter().collect();
        sizes.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("sizes as text: {}", sizes.iter().take(24).map(|x| format!("{} {} kB", x.0, x.1 >> 10)).collect::<Vec<_>>().join(", "));
        let c = e.world.country(me);
        for (n, f) in FIGURES.iter().enumerate() {
            let v = &mut left[n];
            v.sort_by(f64::total_cmp);
            println!("{f}: not explained, median month {:.1}%, worst {:.1}%", v.get(v.len() / 2).unwrap_or(&f64::NAN) * 100.0, v.last().unwrap_or(&f64::NAN) * 100.0);
            for m in [1, 12] { if let Some(x) = c.why.change(f, m) { println!("  {m} months {:.5} -> {:.5}: {}", x.from, x.to, x.steps.iter().take(9).map(|s| format!("{} {:+.5}{}", s.key.trim_start_matches("why."), s.value, if s.cause.is_some() { "*" } else { "" })).collect::<Vec<_>>().join(", ")); } }
        }
        for f in ["growth:use", "inflation:source", "inflation.energy", "inflation.food", "good.electricity", "good.natural_gas", "good.processed_food", "supply.natural_gas", "approval:group", "spread", "policy_rate", "trade.in.energy_raw"] {
            if let Some(x) = c.why.change(f, 12) { println!("{f} 12 months {:.5} -> {:.5}: {}", x.from, x.to, x.steps.iter().take(12).map(|s| format!("{} {:+.5}{}", s.key.trim_start_matches("why."), s.value, if s.cause.is_some() { "*" } else { "" })).collect::<Vec<_>>().join(", ")); }
        }
        let mut worst: Vec<(f64, String)> = vec![];
        for c in e.world.countries.iter().filter(|c| c.alive()) { for f in FIGURES { if let Some(x) = c.why.change(f, 12) { worst.push((x.rest().abs() / x.moved().max(1e-12), format!("{} {f}", c.iso3))); } } }
        for f in FIGURES { let mut v: Vec<f64> = worst.iter().filter(|x| x.1.ends_with(&format!(" {f}"))).map(|x| x.0).collect(); v.sort_by(f64::total_cmp); if !v.is_empty() { println!("all states, a year, {f}: median {:.1}%, ninth decile {:.1}%", v[v.len() / 2] * 100.0, v[v.len() * 9 / 10] * 100.0); } }
    }
}
