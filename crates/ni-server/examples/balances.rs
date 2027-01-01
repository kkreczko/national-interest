use ni_core::{ledger::Purse, prelude::*};
use std::{collections::BTreeMap, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, months): (u64, usize) = (args[1].parse().expect("seed"), args[2].parse().expect("months"));
    let start = std::env::var("NI_START").ok().and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let watch: Vec<CountryId> = args[3].split(',').filter_map(|k| data.find_country(k)).collect();
    for id in &watch {
        let c = e.world.country(*id);
        let (x, t, via) = (&c.econ.x.bonds, c.econ.x.bonds.total().max(1e-9), c.econ.x.books.via);
        println!("{} start debt {:.1} held by banks {:.3} central {:.3} funds {:.3} homes {:.3} abroad {:.3}", c.iso3, 100.0 * t / c.econ.m.gdp, x.bank / t, x.central / t, x.domestic * via / t, x.domestic * (1.0 - via) / t, x.foreign / t);
    }
    let mut worst: BTreeMap<&str, (f64, String)> = BTreeMap::new();
    let mut world: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for month in 1..=months {
        e.step_month(&[]);
        let all: f64 = e.world.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum();
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let (b, y) = (&c.econ.x.books, c.econ.m.gdp.max(1e-9));
            let (p, m) = (b.balance, c.econ.x.owing.month);
            let given = -(b.coupon.total());
            for (k, v) in [("rest", b.rest), ("four balances", p.sum()), ("parts of the private sector", p.homes + p.firms + p.banks - p.private), ("state against its budget", if month > 1 { p.state + m.deficit + m.assumed - m.relief + m.rest } else { 0.0 }), ("interest", given + c.econ.x.budget.spending.iter().filter(|i| i.key.starts_with("bond_in")).map(|i| i.month).sum::<f64>())] {
                let w = worst.entry(k).or_default();
                if (v / y).abs() > w.0 { *w = ((v / y).abs(), format!("{} month {month}", c.iso3)); }
            }
            for f in Flow::ALL { let v = c.econ.ledger.side_last(*f, Purse::Abroad) / c.econ.m.fx / all * 100.0; let w = world.entry(f.name()).or_default(); w.0 += v; w.1 += v.abs(); }
        }
        if month % 12 != 0 { continue; }
        for id in &watch {
            let c = e.world.country(*id);
            let (b, x, y) = (&c.econ.x.books, &c.econ.x.bonds, c.econ.m.gdp.max(1e-9));
            let s = b.past.iter().fold(Sides::default(), |s, p| s.with(p, 100.0 / y));
            let paid = b.paid.iter().fold([0.0; 4], |a, p| [a[0] + p.bank, a[1] + p.central, a[2] + p.foreign, a[3] + p.domestic]).map(|v| 100.0 * v / y);
            println!("{} {month:>3} state {:6.2} central {:6.2} private {:6.2} (homes {:6.2} firms {:6.2} banks {:6.2}) abroad {:6.2} | debt: banks {:5.1} central {:5.1} abroad {:5.1} home {:5.1} | interest: banks {:4.2} central {:4.2} abroad {:4.2} home {:4.2} | growth {:5.2} prices {:5.2} work {:5.2}", c.iso3, s.state, s.central, s.private, s.homes, s.firms, s.banks, s.abroad, 100.0 * x.bank / y, 100.0 * x.central / y, 100.0 * x.foreign / y, 100.0 * x.domestic / y, paid[0], paid[1], paid[2], paid[3], 100.0 * c.econ.m.growth, 100.0 * c.econ.m.inflation, 100.0 * c.econ.m.unemployment);
        }
    }
    for (k, v) in &worst { println!("largest gap of a month, {k}: {:e} of yearly output, {}", v.0, v.1); }
    let years = months as f64 / 12.0;
    for (k, v) in &world { if v.1 > 0.0 { println!("through the currency market, {k}: {:+.3}% of the world's output a year does not meet its other side, of {:.3}% moved", v.0 / years, v.1 / years); } }
}
