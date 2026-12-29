use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

struct Books { issued: f64, loans: f64, bank: f64, central: f64, usd: f64, fx: f64, gdp: f64, printed: f64, equity: f64, pay: f64 }

fn books(c: &Country) -> Books {
    let (e, b) = (&c.econ, &c.econ.x.bonds);
    Books { issued: e.ledger.issued(), loans: e.loans, bank: b.bank, central: b.central, usd: e.m.reserves, fx: e.m.fx, gdp: e.m.gdp, printed: e.x.printed, equity: e.ledger.balance(e.bank) + e.ledger.balance(e.central_bank), pay: e.x.reserve_pay }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, months): (u64, usize) = (args[1].parse().expect("seed"), args[2].parse().expect("months"));
    let start = std::env::var("NI_START").ok().and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let watch: Vec<CountryId> = args[3].split(',').filter_map(|k| data.find_country(k)).collect();
    let mut last: Vec<Books> = e.world.countries.iter().map(books).collect();
    for c in &watch {
        let b = &last[c.i()];
        println!("start {} issued {:.1} loans {:.1} bonds {:.1} reserves {:.1} gap {:.1} equity {:.1} of output", data.countries[c.i()].iso3, 100.0 * b.issued / b.gdp, 100.0 * b.loans / b.gdp, 100.0 * (b.bank + b.central) / b.gdp, 100.0 * b.usd * b.fx / b.gdp, 100.0 * (b.issued - b.loans - b.bank - b.central - b.usd * b.fx) / b.gdp, 100.0 * b.equity / b.gdp);
    }
    let mut sums: BTreeMap<usize, [f64; 4]> = BTreeMap::new();
    for month in 1..=months {
        e.step_month(&[]);
        for (i, c) in e.world.countries.iter().enumerate() {
            let (a, b) = (books(c), last.get(i));
            let Some(b) = b else { last.push(a); continue };
            let y = a.gdp.max(1e-9);
            let bought = (a.usd - b.usd) * 0.5 * (a.fx + b.fx);
            let gap = a.issued - b.issued - (a.loans - b.loans) - (a.bank + a.central - b.bank - b.central) - bought;
            let s = sums.entry(i).or_default();
            for (s, v) in s.iter_mut().zip([gap, gap.abs(), a.pay, gap - a.pay]) { *s += v / y; }
            if watch.contains(&c.id) && (month <= 6 || month % 12 == 0) {
                println!("{} {month:>3} gap {:8.4} pay {:8.4} rest {:8.4} | issued {:8.4} loans {:8.4} bank {:8.4} central {:8.4} reserves {:8.4} printed {:8.4} default {} regime {:?}", c.iso3, 100.0 * gap / y, 100.0 * a.pay / y, 100.0 * (gap - a.pay) / y, 100.0 * (a.issued - b.issued) / y, 100.0 * (a.loans - b.loans) / y, 100.0 * (a.bank - b.bank) / y, 100.0 * (a.central - b.central) / y, 100.0 * bought / y, 100.0 * (a.printed - b.printed) / y, c.econ.x.default_months, c.econ.x.cur.regime);
            }
            last[i] = a;
        }
    }
    let mut v: Vec<(usize, [f64; 4])> = sums.into_iter().filter(|(i, _)| e.world.countries[*i].alive()).collect();
    v.sort_by(|a, b| b.1[3].abs().total_cmp(&a.1[3].abs()));
    println!("all {} states after {months} months, percent of output: gap, sum of monthly gaps, pay on reserves, gap without it", v.len());
    for (i, s) in v.iter().take(25).chain(v.iter().rev().take(5)) { println!("  {} {:8.3} {:8.3} {:8.3} {:8.3}", e.world.countries[*i].iso3, 100.0 * s[0], 100.0 * s[1], 100.0 * s[2], 100.0 * s[3]); }
}
