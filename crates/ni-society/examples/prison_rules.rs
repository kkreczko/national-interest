use ni_core::prelude::*;
use ni_society::*;
use std::{fs, os::unix::fs::symlink, path::{Path, PathBuf}, sync::Arc};

const NAMES: [&str; 9] = ["Italy, 36% freed: crime, month 1", "the same, month 12", "Italy: inmates after 3 years against the calm world", "Poland, all freed: crime, month 1", "the same, month 12", "Brazil, sentencing +0.2: inmates, year 5", "the same, crime, year 5", "the same, cost, year 5", "calm world: occupancy, year 5, mean"];

fn engine(d: &Arc<GameData>, seed: u64) -> Engine {
    let mut e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } }
    e.world.plagues.calm = true;
    e
}
fn measure(d: &Arc<GameData>, seed: u64) -> ([f64; 9], [f64; 3]) {
    let id = |k: &str| d.find_country(k).expect("country");
    let run = |treated: bool| {
        let mut e = engine(d, seed);
        for _ in 0..3 { e.step_month(&[]); }
        if treated {
            for (k, share) in [("ITA", 0.36), ("POL", 1.0)] { let cause = e.world.cause(None, "cause.amnesty", args! {}, false); ni_core::laws::amnesty(&mut e.world, d, id(k), "all", share, 0, cause); }
            let i = d.policy("sentencing").i();
            let c = e.world.country_mut(id("BRA"));
            c.policies[i] = (c.policies[i] + 0.2).min(1.0);
        }
        let mut path = vec![];
        for _ in 0..60 { e.step_month(&[]); path.push(["ITA", "POL", "BRA"].map(|k| { let s = &e.world.country(id(k)).society; [s.crime, s.prisons.total(), prison::cost(&s.prisons, prison_rules(d))] })); }
        let alive: Vec<&Country> = e.world.countries.iter().filter(|c| c.alive() && c.population() > 1000.0).collect();
        let n = alive.len() as f64;
        (path, alive.iter().map(|c| c.society.prisons.crowd()).sum::<f64>() / n, alive.iter().map(|c| c.society.prisons.riots as f64).sum::<f64>(), alive.iter().map(|c| c.society.prisons.total()).sum::<f64>() / n, alive.iter().map(|c| c.society.prisons.held[4]).sum::<f64>() / n)
    };
    let (a, b) = (run(false), run(true));
    let g = |c: usize, m: usize, q: usize| 100.0 * (b.0[m][c][q] / a.0[m][c][q] - 1.0);
    ([g(0, 0, 0), g(0, 11, 0), 100.0 + g(0, 35, 1), g(1, 0, 0), g(1, 11, 0), g(2, 59, 1), g(2, 59, 0), g(2, 59, 2), 100.0 * a.1], [a.2, a.3, a.4])
}
fn root(from: &Path, at: &Path, rules: &Value) -> PathBuf {
    let _ = fs::remove_dir_all(at);
    fs::create_dir_all(at.join("society")).expect("directory");
    let link = |a: &Path, b: &Path, skip: &str| for x in fs::read_dir(a).expect("data").flatten() { if x.file_name() != skip { symlink(x.path(), b.join(x.file_name())).expect("link"); } };
    link(from, at, "society");
    link(&from.join("society"), &at.join("society"), "prison_rules.json");
    fs::write(at.join("society/prison_rules.json"), rules.to_string()).expect("rules");
    at.to_path_buf()
}
fn bent(key: &str, v: &Value, k: f64) -> Value {
    let one = |i: usize, x: f64| match key {
        "political_power" => json!(if k > 1.0 { 3 } else { 1 }),
        "failing_below" | "close_below" | "strain_start" => json!((x * k).min(0.98)),
        "broke" if i == 0 => json!((x * k).min(0.98)),
        "solved_powers" | "solved_honesty" | "political_unrest" if i == 0 => json!(x),
        "usual" if i > 0 => json!(x),
        "crime_bound" | "again_bound" | "solved_service_bound" | "riot_crowd" => json!(x.powf(k)),
        _ if key.starts_with("ratio_") => json!(x.powf(k)),
        _ => json!(x * k),
    };
    match v { Value::Array(a) => a.iter().enumerate().map(|(i, x)| one(i, x.as_f64().unwrap_or(0.0))).collect(), x => one(0, x.as_f64().unwrap_or(0.0)) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a.first().and_then(|x| x.parse().ok()).unwrap_or(1);
    let (part, parts): (usize, usize) = (a.get(1).and_then(|x| x.parse().ok()).unwrap_or(0), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1));
    let from = GameData::locate().canonicalize().expect("data");
    let rules: Value = serde_json::from_str(&fs::read_to_string(from.join("society/prison_rules.json")).expect("rules")).expect("rules");
    let at = std::env::temp_dir().join(format!("prison-rules-{}", std::process::id()));
    let count = std::cell::Cell::new(0);
    let of = |r: &Value| {
        count.set(count.get() + 1);
        let home = root(&from, &at.join(count.get().to_string()), r);
        let out = measure(&Arc::new(GameData::load(&home).expect("data")), seed);
        let _ = fs::remove_dir_all(&home);
        out
    };
    let base = of(&rules);
    for (n, v) in NAMES.iter().zip(base.0) { println!("base {n}: {v:.2}"); }
    println!("base calm world: riots in 5 years {:.0}, inmates per 100k {:.1}, held for politics {:.2}", base.1[0], base.1[1], base.1[2]);
    let idle = ["pardon_", "fear_", "glad", "offer_", "views_", "size", "agenda", "news_", "named_share", "budget_cap", "place_price", "riot_trust", "riot_unrest", "labour", "unfit_bound", "broke"];
    let mut keys: Vec<(String, &str)> = vec![];
    for mark in ["fitted", "estimate"] { for k in rules["sources"][mark].as_object().expect("marks").keys() { for k in k.split(',') { let k = k.trim(); if !idle.iter().any(|x| k.starts_with(x)) { keys.push((k.to_string(), mark)); } } } }
    for (key, mark) in keys.iter().skip(part).step_by(parts) {
        for k in [2.0 / 3.0, 4.0 / 3.0] {
            let mut r = rules.clone();
            r[key] = bent(key, &rules[key], k);
            let now = of(&r);
            let shift: Vec<String> = base.0.iter().zip(now.0).map(|(a, b)| format!("{:+.1}", b - a)).collect();
            println!("{mark} {key} x{k:.2}: {} | riots {:.0} inmates {:+.1}% political {:.2}", shift.join(" "), now.1[0], 100.0 * (now.1[1] / base.1[1] - 1.0), now.1[2]);
        }
    }
    let _ = fs::remove_dir_all(&at);
}
