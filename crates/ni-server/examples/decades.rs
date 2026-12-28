use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn prune(v: serde_json::Value, deep: usize) -> serde_json::Value {
    use serde_json::Value::*;
    match v {
        Array(a) if a.len() > 16 && !a.iter().all(|x| x.get("key").is_some()) => Null,
        Array(a) => Array(a.into_iter().map(|x| prune(x, deep + 1)).collect()),
        Object(o) if deep > 6 || o.len() > 600 => { let _ = o; Null }
        Object(o) => Object(o.into_iter().filter(|(k, _)| k != "plants").map(|(k, x)| (k, prune(x, deep + 1))).filter(|(_, x)| !x.is_null()).collect()),
        x => x,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), ni_core::genesis::START_YEAR).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let n = data.countries.len();
    let size: Vec<f64> = data.countries.iter().map(|c| c.ind("gdp_musd")).collect();
    let group: Vec<usize> = data.countries.iter().map(|c| { let p = c.ind("gdp_pc_ppp"); [6e3, 18e3, 35e3].iter().filter(|x| p > **x).count() }).collect();
    let real0: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.gdp_real).collect();
    let head0: Vec<f64> = e.world.countries.iter().map(|c| c.population()).collect();
    for month in 1..=years * 12 {
        e.step_month(&[]);
        for c in e.world.countries.iter().take(n).filter(|c| c.iso3 == "CHN") {
            let whole = serde_json::to_value(c).map(|v| prune(v, 0)).unwrap_or(serde_json::Value::Null);
            let parts = serde_json::json!({ "m": serde_json::to_value(&c.econ.m).ok(), "x": serde_json::to_value(&c.econ.x).ok().map(|v| prune(v, 0)), "people": c.population(), "policies": data.policies.iter().zip(&c.policies).map(|(p, v)| (p.id.clone(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>() });
            println!("T {}", serde_json::json!({ "month": month, "whole": whole, "parts": parts }));
        }
        if month % 12 != 0 { continue; }
        let w = &e.world;
        for g in 0..5 {
            let mut sums: BTreeMap<String, f64> = BTreeMap::new();
            let (mut whole, mut force) = (0.0, 0.0);
            for c in w.countries.iter().take(n).filter(|c| c.alive() && (g == 4 || group[c.id.i()] == g)) {
                let (i, m, x) = (c.id.i(), &c.econ.m, &c.econ.x);
                let s = size[i];
                whole += s;
                force += x.labor_force;
                let mut add = |k: &str, v: f64| if v.is_finite() { *sums.entry(k.to_string()).or_default() += v; };
                add("real", s * m.gdp_real / real0[i].max(1e-12));
                add("people", s * c.population() / head0[i].max(1e-12));
                add("idle", x.labor_force * m.unemployment);
                add("tfp", s * if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 });
                add("price", s * m.inflation.min(1.0));
                add("rate", s * m.policy_rate.min(1.0));
                add("debt", s * m.debt / m.gdp.max(1e-9));
                let used: f64 = x.final_year.iter().map(|v| v[2]).sum::<f64>() / x.final_year.len().max(1) as f64 * 12.0;
                add("use.invest", s * used / m.gdp.max(1e-9));
                add("confidence", s * m.business_confidence);
                for (sign, list) in [("s", &x.budget.spending), ("r", &x.budget.revenue)] { for b in list { add(&format!("{sign}.{}", b.key), s * b.year / m.gdp.max(1e-9)); } }
                for (p, v) in data.policies.iter().zip(&c.policies) { if p.id.starts_with("spend_") || p.id == "public_wages" { add(&format!("p.{}", p.id), s * v); } }
            }
            let line: Vec<String> = sums.iter().map(|(k, v)| format!("\"{k}\":{:.5}", if k == "idle" { v / force.max(1e-9) } else { v / whole.max(1e-9) })).collect();
            println!("Y {{\"year\":{},\"group\":{g},{}}}", month / 12, line.join(","));
        }
        for c in w.countries.iter().take(n) { println!("C {} {} {:.4} {:.4} {}", month / 12, c.iso3, c.econ.m.gdp_real / real0[c.id.i()].max(1e-12), c.econ.m.unemployment, c.alive()); }
    }
}
