use ni_core::prelude::*;
use ni_economy::{calib::gwh_gas, stat::Stat, trade::way};
use std::{collections::BTreeMap, sync::Arc};

const EUROPE: [&str; 12] = ["DEU", "FRA", "ITA", "ESP", "NLD", "BEL", "POL", "GBR", "AUT", "CZE", "HUN", "SVK"];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, years): (i32, usize) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let seeds: Vec<u64> = a[2].split(',').map(|s| s.parse().unwrap()).collect();
    let shown: Vec<&str> = a.get(3).map_or(vec!["POL"], |s| s.split(',').collect());
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let st = Stat::new(&d);
    let g = d.good("natural_gas").i();
    println!("one unit of gas {:.3} GWh, tonnes a unit {:.1}", gwh_gas(&d), st.tonnes[g]);
    for seed in seeds {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        for year in 0..=years {
            let mut ship: BTreeMap<(u16, u16), f64> = BTreeMap::new();
            let mut pipe: BTreeMap<(u16, u16), f64> = BTreeMap::new();
            let months = if year == 0 { 1 } else { 12 };
            for _ in 0..months {
                if year > 0 { e.step_month(&[]); }
                let w = &e.world;
                for c in &w.countries {
                    for ((from, _), q) in w.trade.shares[c.id.i()][g].iter().zip(&w.trade.plan[c.id.i()][g]) {
                        let q = f64::from(*q) * w.country(*from).econ.x.ex_fill[g] * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3 / f64::from(months);
                        if q <= 0.0 { continue; }
                        let y = way(&st, w, *from, c.id, g);
                        *ship.entry((from.0, c.id.0)).or_default() += q * y.lng;
                        *pipe.entry((from.0, c.id.0)).or_default() += q * (1.0 - y.lng);
                    }
                }
            }
            let w = &e.world;
            let name = |i: u16| w.countries[i as usize].iso3.as_str();
            let sum = |m: &BTreeMap<(u16, u16), f64>, k: fn(&(u16, u16)) -> u16| { let mut v: BTreeMap<u16, f64> = BTreeMap::new(); for (p, q) in m { *v.entry(k(p)).or_default() += q; } let mut v: Vec<_> = v.into_iter().filter(|x| x.1 > 0.5).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); v };
            let list = |v: Vec<(u16, f64)>| v.iter().map(|(i, q)| format!("{} {q:.0}", name(*i))).collect::<Vec<_>>().join(" ");
            println!("seed {seed} year {year}: liquefied gas {:.0} TWh, by pipe {:.0}", ship.values().sum::<f64>(), pipe.values().sum::<f64>());
            println!("  sellers of liquefied gas: {}", list(sum(&ship, |k| k.0)));
            println!("  buyers of liquefied gas: {}", list(sum(&ship, |k| k.1)));
            println!("  sellers by pipe: {}", list(sum(&pipe, |k| k.0)));
            for iso in &shown {
                let me = d.find_country(iso).unwrap();
                let c = w.country(me);
                let from = |m: &BTreeMap<(u16, u16), f64>| { let mut v: Vec<(u16, f64)> = m.iter().filter(|x| x.0.1 == me.0 && *x.1 > 0.05).map(|x| (x.0.0, *x.1)).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.iter().map(|(i, q)| format!("{} {q:.1}", name(*i))).collect::<Vec<_>>().join(" ") };
                println!("  {iso} burns {:.0} TWh, room to land {:.0}, wanted by ship {:.0} | by ship: {} | by pipe: {}", c.econ.x.dem[g] * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3, c.econ.x.lng_in * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3, c.econ.x.lng_need[0] * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3, from(&ship), from(&pipe));
            }
            let real = |c: &Country| c.econ.price[g] / c.econ.x.price0[g] / c.econ.m.cpi;
            let mean = |f: &dyn Fn(&Country) -> f64, of: &[&str]| { let v: Vec<(f64, f64)> = of.iter().map(|k| w.country(d.find_country(k).unwrap())).map(|c| (c.econ.x.dem[g], f(c))).collect(); v.iter().map(|x| x.0 * x.1).sum::<f64>() / v.iter().map(|x| x.0).sum::<f64>() };
            println!("  Europe: real price of gas {:.3} of the start, filled {:.3}; {}", mean(&real, &EUROPE), mean(&|c| c.econ.x.fill[g], &EUROPE), EUROPE.iter().map(|k| { let c = w.country(d.find_country(k).unwrap()); format!("{k} {:.2}/{:.2}", real(c), c.econ.x.fill[g]) }).collect::<Vec<_>>().join(" "));
            let mut thirsty: Vec<(f64, &str)> = w.countries.iter().filter(|c| c.alive() && c.econ.x.dem[g] * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3 > 5.0 && c.econ.x.fill[g] < 0.97).map(|c| (c.econ.x.fill[g], c.iso3.as_str())).collect();
            thirsty.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("  short of gas: {}", thirsty.iter().map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>().join(" "));
        }
    }
}
