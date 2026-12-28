#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (year, seed, months, whole): (i32, u64, i32, bool) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap(), a[4] == "whole");
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).expect("data"));
    let mut e = if whole { ni_server::new_engine(d.clone(), seed, "en") } else { Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), seed, "en") };
    let groups: BTreeMap<String, Vec<CountryId>> = std::fs::read_to_string(&a[5]).unwrap().lines().filter_map(|l| { let (g, v) = l.split_once(' ')?; Some((g.to_string(), v.split(',').filter_map(|k| d.find_country(k)).filter(|i| e.world.country(*i).population() > 1000.0).collect())) }).collect();
    let mut start: BTreeMap<(String, usize), f64> = BTreeMap::new();
    for m in 0..=months {
        if m > 0 { e.step_month(&[]); }
        if m % 12 != 0 { continue; }
        for (g, ids) in &groups {
            let rows: Vec<[f64; 9]> = ids.iter().enumerate().filter(|(_, i)| e.world.country(**i).alive()).map(|(n, i)| {
                let c = e.world.country(*i);
                let (x, q) = (&c.econ.x, &c.econ.m);
                let pc = q.gdp_real / c.population();
                let first = *start.entry((g.clone(), n)).or_insert(pc);
                let y = q.gdp.max(1e-9);
                [100.0 * q.unemployment, 100.0 * (q.unemployment - x.u_natural), pc / first, 100.0 * q.debt / y, 100.0 * (q.revenue - q.spending) / y, 100.0 * q.inflation, 100.0 * q.policy_rate, 100.0 * x.neutral, c.population()]
            }).collect();
            let med = |k: usize| { let mut v: Vec<f64> = rows.iter().map(|r| r[k]).filter(|v| v.is_finite()).collect(); v.sort_by(|a, b| a.total_cmp(b)); v.get(v.len() / 2).copied().unwrap_or(0.0) };
            println!("{} {g} n {} u {:.1} slack {:.1} (over 5: {}) pc {:.3} debt {:.0} balance {:.1} infl {:.1} rate {:.1} neutral {:.1} above40 {}", year + m / 12, rows.len(), med(0), med(1), rows.iter().filter(|r| r[1] > 5.0).count(), med(2), med(3), med(4), med(5), med(6), med(7), rows.iter().filter(|r| r[5] > 40.0).count());
        }
    }
}
