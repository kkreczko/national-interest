use ni_core::prelude::*;
use std::sync::Arc;

const NAMES: [&str; 20] = ["real", "cpi", "jobless", "rate", "expected", "dear", "consumed", "public", "invested", "exports", "imports", "stores", "fx", "yield", "credit", "loans", "busy", "plan", "wage", "deposits"];

fn row(e: &Engine, id: CountryId) -> [f64; 20] {
    let c = e.world.country(id);
    let (m, x) = (&c.econ.m, &c.econ.x);
    let used = x.final_year.last().copied().unwrap_or_default();
    let last = |v: &Vec<f64>| v.last().copied().unwrap_or(0.0);
    let sum = |f: &dyn Fn(usize) -> f64| (0..x.price0.len()).map(f).sum::<f64>();
    let held: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum();
    let store = sum(&|g| c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() * x.price0[g]);
    let busy = x.output0.iter().zip(&x.busy).fold((0.0, 0.0), |a, (p, b)| (a.0 + p * b, a.1 + p));
    [last(&x.gdp_real_months), x.cpi_now, m.unemployment, m.policy_rate, x.expected, ni_economy::state::fisher(m.loan_rate, x.expected) - x.hh_rate, used[0] / m.cpi, used[1] / m.cpi, used[2] / m.cpi, m.exports / m.cpi, m.imports / m.cpi, store, m.fx, m.bond_yield, x.credit, c.econ.loans / m.cpi, busy.0 / busy.1.max(1e-9), x.plan_gdp / m.cpi, m.wage / m.cpi, held / m.cpi]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let months: usize = arg("--months").and_then(|v| v.parse().ok()).unwrap_or(120);
    let from: usize = arg("--from").and_then(|v| v.parse().ok()).unwrap_or(6);
    let size: f64 = arg("--size").and_then(|v| v.parse().ok()).unwrap_or(0.01);
    let seed: u64 = arg("--seed").and_then(|v| v.parse().ok()).unwrap_or(7);
    let kind = arg("--shock").unwrap_or_default();
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let who: Vec<CountryId> = arg("--states").unwrap_or("USA,DEU,POL,JPN,AUS,BRA".into()).split(',').filter_map(|k| data.find_country(k)).collect();
    let build = || ni_server::new_engine(data.clone(), seed, "en");
    let mut calm = build();
    let mut quiet = vec![];
    println!("run,state,month,{}", NAMES.join(","));
    let say = |run: &str, id: CountryId, m: usize, v: &[f64; 20]| println!("{run},{},{m},{}", data.countries[id.i()].iso3, v.iter().map(|v| format!("{v:.6}")).collect::<Vec<_>>().join(","));
    for m in 0..months {
        calm.step_month(&[]);
        let v: Vec<[f64; 20]> = who.iter().map(|c| row(&calm, *c)).collect();
        for (c, v) in who.iter().zip(&v) { say("calm", *c, m, v); }
        quiet.push(v);
    }
    if kind.is_empty() { return; }
    for (n, id) in who.iter().enumerate() {
        let mut e = build();
        for m in 0..months {
            if kind == "rate" {
                let x = &mut e.world.country_mut(*id).econ.x.cur;
                if (from..from + 12).contains(&m) { x.forced = Some(quiet[m][n][3] + size); x.forced_left = 2; } else if m == from + 12 { x.forced = None; }
            }
            if kind == "gift" && m == from {
                let c = e.world.country_mut(*id);
                let y = c.econ.m.gdp;
                let heads: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| g.size).sum();
                let (regions, l) = (&c.regions, &mut c.econ.ledger);
                for g in regions.iter().flat_map(|r| r.groups.iter()) { l.issue(g.acc, size * y * g.size / heads, Flow::Other); }
            }
            e.step_month(&[]);
            say("shock", *id, m, &row(&e, *id));
        }
    }
}
