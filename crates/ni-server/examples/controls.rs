use ni_core::prelude::*;
use std::sync::Arc;

const NAMES: [&str; 14] = ["dollar", "reserves", "months", "prices", "shares", "output", "inflow", "carry", "foreign", "investment", "rate", "yield", "assets", "street"];

fn play(d: &Arc<GameData>, seed: u64, states: &[String], arm: &str, months: usize) -> Vec<Vec<[f64; 14]>> {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if std::env::var("NI_SCARE").is_ok() {
        for s in states { let x = &mut e.world.country_mut(d.find_country(s).unwrap()).econ.x; x.panic = 0.8; x.trust_bank = 0.4; x.cur.credibility *= 0.4; x.spread += 0.08; x.expected += 0.06; }
    }
    if let Some((k, v)) = arm.split_once('=') {
        for s in states {
            let c = d.find_country(s).unwrap();
            let now = e.world.country(c).policies[d.policy(k).i()];
            let to: f64 = if let Some(x) = v.strip_prefix('+') { now + x.parse::<f64>().unwrap() } else { v.parse().unwrap() };
            let ops = vec![LawOp::SetPolicy { policy: k.into(), value: to }];
            let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
            ni_core::laws::enact(&mut e.world, d, c, &ops, cause);
            let date = e.world.date;
            e.world.country_mut(c).politics.laws.push(Law { title: "trial".into(), ops, date, cause, previous: vec![], decree: true, repealed: false });
        }
    }
    let mut rows = vec![];
    for _ in 0..months {
        e.step_month(&[]);
        rows.push(states.iter().map(|s| {
            let c = e.world.country(d.find_country(s).unwrap());
            let (m, x) = (&c.econ.m, &c.econ.x);
            let held: f64 = c.market.list.iter().map(|l| l.foreign() * l.last).sum::<f64>() / m.gdp;
            [m.fx.ln(), m.reserves.max(1e-9).ln(), ni_economy::money::months_of_imports(c), m.cpi.ln(), c.market.index.max(1e-9).ln(), m.gdp_real.ln(), x.capital_in / m.gdp * 12.0, x.cur.carry, held, x.final_year.iter().map(|v| v[2]).sum::<f64>().max(1e-9).ln() - m.cpi.ln(), m.policy_rate, m.bond_yield, x.foreign_assets * m.fx / m.gdp, x.cur.street]
        }).collect());
    }
    rows
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let start = std::env::var("NI_START").ok().and_then(|v| v.parse().ok()).unwrap_or(2027);
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let seeds: Vec<u64> = a[0].split(',').map(|x| x.parse().unwrap()).collect();
    let months: usize = a[1].parse().unwrap();
    let states: Vec<String> = a[2].split(',').map(String::from).collect();
    for seed in seeds {
        let runs: Vec<_> = std::thread::scope(|s| a[3..].iter().map(|arm| { let (d, states) = (&d, &states); s.spawn(move || play(d, seed, states, arm, months)) }).collect::<Vec<_>>().into_iter().map(|x| x.join().unwrap()).collect());
        for (arm, run) in a[3..].iter().zip(&runs).skip(1) {
            for (n, s) in states.iter().enumerate() {
                for m in [1, 3, 6, 12, 24, 36, 48].into_iter().filter(|m| *m <= months) {
                    println!("{seed} {arm} {s} {m:2} {}", NAMES.iter().enumerate().map(|(k, x)| format!("{x} {:+.1}", if k == 2 { run[m - 1][n][k] - runs[0][m - 1][n][k] } else { (run[m - 1][n][k] - runs[0][m - 1][n][k]) * 100.0 })).collect::<Vec<_>>().join(" "));
                }
            }
        }
    }
}
