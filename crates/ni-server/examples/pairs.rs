use ni_core::prelude::*;
use ni_economy::{customs::{Customs, customs}, stat::Stat, trade};
use std::sync::Arc;

const SHOWN: [&str; 5] = ["POL", "DEU", "JPN", "BRA", "IND"];
const LARGEST: usize = 20;
const PARTNERS: usize = 8;
const ABSENT: f64 = 0.1;
const LEAST: f64 = 1.0;
const FAINT: f64 = 0.1;

struct Sum { pair: Vec<f64>, good: Vec<Vec<f64>>, gas: [Vec<f64>; 2], months: f64 }

fn seen(st: &Stat, d: &GameData, w: &World, book: &Customs, sum: &mut Sum) {
    let n = w.countries.len();
    sum.months += 1.0;
    for c in &w.countries {
        for g in (0..st.ng).filter(|g| book.goods[*g].is_some() && *g != st.id.electricity) {
            for ((from, _), q) in w.trade.shares[c.id.i()][g].iter().zip(&w.trade.plan[c.id.i()][g]) {
                let (k, seller) = (c.id.i() * n + from.i(), &w.country(*from).econ);
                let q = f64::from(*q) * if sum.months > 1.0 { seller.x.ex_fill[g] } else { 1.0 };
                if q <= 0.0 { continue; }
                let worth = q * seller.x.pd[g] / seller.m.fx;
                sum.pair[k] += worth;
                sum.good[book.goods[g].as_ref().unwrap().group][k] += worth;
                if g == st.id.gas {
                    let (heat, ship) = (q * WEEKS_PER_YEAR * ni_economy::calib::gwh_gas(d) / 1e3, trade::way(st, w, *from, c.id, g).lng);
                    sum.gas[0][k] += heat * (1.0 - ship);
                    sum.gas[1][k] += heat * ship;
                }
            }
        }
    }
}

fn off(a: &[f64], b: &[f64]) -> f64 {
    let (x, y): (f64, f64) = (a.iter().sum::<f64>().max(1e-12), b.iter().sum::<f64>().max(1e-12));
    0.5 * a.iter().zip(b).map(|(p, q)| (p / x - q / y).abs()).sum::<f64>()
}

fn main() {
    let a: Vec<i32> = std::env::args().skip(1).take(3).filter_map(|x| x.parse().ok()).collect();
    let (start, seed, years) = (a[0], a[1], a[2]);
    let asked: Vec<String> = std::env::args().skip(4).collect();
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let (st, book, n) = (Stat::new(&d), customs(&d), d.countries.len());
    let mut e = ni_server::new_engine(d.clone(), seed as u64, "en");
    let fresh = || Sum { pair: vec![0.0; n * n], good: vec![vec![0.0; n * n]; st.ng], gas: [vec![0.0; n * n], vec![0.0; n * n]], months: 0.0 };
    let mut record = fresh();
    for (g, flow) in book.goods.iter().enumerate().filter_map(|(g, f)| Some((g, f.as_ref()?))).filter(|(g, f)| f.group == *g && *g != st.id.electricity) {
        for c in 0..n {
            let all: f64 = flow.from[c].iter().map(|v| v.1).sum();
            for (from, q) in &flow.from[c] { record.good[g][c * n + from] += flow.bought[c] * q / all; }
        }
    }
    for way in 0..2 { for c in 0..n { for (from, q) in &book.gas[way][c] { record.gas[way][c * n + from] += q; } } }
    let heat: Vec<f64> = (0..n * n).map(|k| record.gas[0][k] + record.gas[1][k]).collect();
    let price = record.good[st.id.gas].iter().sum::<f64>() / heat.iter().sum::<f64>();
    record.good[st.id.gas] = heat.iter().map(|q| q * price).collect();
    for g in 0..st.ng { for k in 0..n * n { record.pair[k] += record.good[g][k]; } }
    let name = |c: usize| d.countries[c].iso3.as_str();
    let show = |now: &Sum, when: &str| {
        let (x, y): (f64, f64) = (now.pair.iter().sum(), record.pair.iter().sum());
        let strange: f64 = now.pair.iter().zip(&record.pair).filter(|(p, q)| **q / y < ABSENT * **p / x).map(|(p, _)| p / x).sum();
        let goods: f64 = (0..st.ng).map(|g| now.good[g].iter().sum::<f64>() / x * off(&now.good[g], &record.good[g])).sum();
        println!("{start} seed {seed} {when}: {:.3} of trade in goods on another pair than on record, {goods:.3} good by good, {strange:.3} on pairs with under {ABSENT} of their part on record", off(&now.pair, &record.pair));
        let mut order: Vec<usize> = (0..n * n).collect();
        order.sort_by(|a, b| record.pair[*b].total_cmp(&record.pair[*a]));
        println!("  largest on record, seller>buyer record% game%: {}", order.iter().take(LARGEST).map(|k| format!("{}>{} {:.2} {:.2}", name(k % n), name(k / n), 100.0 * record.pair[*k] / y, 100.0 * now.pair[*k] / x)).collect::<Vec<_>>().join(", "));
        order.sort_by(|a, b| now.pair[*b].total_cmp(&now.pair[*a]));
        println!("  largest in the game: {}", order.iter().take(LARGEST).map(|k| format!("{}>{} {:.2} {:.2}", name(k % n), name(k / n), 100.0 * record.pair[*k] / y, 100.0 * now.pair[*k] / x)).collect::<Vec<_>>().join(", "));
        let worst = {
            let mut v: Vec<(f64, usize)> = (0..st.ng).map(|g| (now.good[g].iter().sum::<f64>() / x * off(&now.good[g], &record.good[g]), g)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v
        };
        println!("  goods that carry it: {}", worst.iter().take(PARTNERS).map(|(v, g)| format!("{} {:.4} ({:.2} of its own)", d.goods[*g].id, v, off(&now.good[*g], &record.good[*g]))).collect::<Vec<_>>().join(", "));
        for (from, to) in asked.iter().filter_map(|p| p.split_once('>')) {
            let k = d.find_country(to).unwrap().i() * n + d.find_country(from).unwrap().i();
            let mut v: Vec<(f64, f64, usize)> = (0..d.goods.len()).map(|g| (100.0 * record.good[g][k] / y, 100.0 * now.good[g][k] / x, g)).collect();
            v.sort_by(|a, b| (b.0 - b.1).abs().total_cmp(&(a.0 - a.1).abs()));
            println!("  {from}>{to} by good, record% game%: {}", v.iter().take(LARGEST).map(|x| format!("{} {:.3} {:.3}", d.goods[x.2].id, x.0, x.1)).collect::<Vec<_>>().join(", "));
        }
        for g in asked.iter().filter(|p| !p.contains('>')).map(|g| d.good(g).i()) {
            let (p, q) = (&now.good[g], &record.good[g]);
            let (s, t): (f64, f64) = (p.iter().sum(), q.iter().sum());
            println!("  {}: {:.2}% of the trade on record, {:.2}% in the game", d.goods[g].id, 100.0 * t / y, 100.0 * s / x);
            for (side, at) in [("buyers", &(|c: usize, k: usize| c * n + k) as &dyn Fn(usize, usize) -> usize), ("sellers", &|c: usize, k: usize| k * n + c)] {
                let part = |v: &[f64], c: usize| (0..n).map(|k| v[at(c, k)]).sum::<f64>();
                let mut v: Vec<(f64, f64, usize)> = (0..n).map(|c| (100.0 * part(q, c) / t, 100.0 * part(p, c) / s, c)).collect();
                v.sort_by(|a, b| b.0.max(b.1).total_cmp(&a.0.max(a.1)));
                println!("    {side}, record% game%: {}", v.iter().take(LARGEST).map(|x| format!("{} {:.1} {:.1}", name(x.2), x.0, x.1)).collect::<Vec<_>>().join(", "));
            }
        }
        for iso in SHOWN {
            let c = d.find_country(iso).unwrap().i();
            for (side, at) in [("buys from", &(|k: usize| c * n + k) as &dyn Fn(usize) -> usize), ("sells to", &|k: usize| k * n + c)] {
                let row = |v: &[f64]| (0..n).map(|k| v[at(k)]).collect::<Vec<f64>>();
                let (p, q) = (row(&now.pair), row(&record.pair));
                let (s, t): (f64, f64) = (p.iter().sum(), q.iter().sum());
                let mut v: Vec<usize> = (0..n).collect();
                v.sort_by(|a, b| (q[*b] / t).max(p[*b] / s).total_cmp(&(q[*a] / t).max(p[*a] / s)));
                println!("  {iso} {side}, {:.3} astray, record% game%: {}", off(&p, &q), v.iter().take(PARTNERS).map(|k| format!("{} {:.1} {:.1}", name(*k), 100.0 * q[*k] / t, 100.0 * p[*k] / s)).collect::<Vec<_>>().join(", "));
            }
            let sellers = |way: usize| {
                let mut v: Vec<(f64, f64, usize)> = (0..n).map(|k| (record.gas[way][c * n + k], now.gas[way][c * n + k] / now.months, k)).filter(|x| x.0.max(x.1) >= FAINT).collect();
                v.sort_by(|a, b| b.0.max(b.1).total_cmp(&a.0.max(a.1)));
                format!("record {:.0} game {:.0}: {}", v.iter().map(|x| x.0).sum::<f64>(), v.iter().map(|x| x.1).sum::<f64>(), v.iter().map(|x| format!("{} {:.1} {:.1}", name(x.2), x.0, x.1)).collect::<Vec<_>>().join(", "))
            };
            println!("    gas TWh a year, by pipe {}; by ship {}", sellers(0), sellers(1));
        }
    };
    let map = ni_economy::gas::ways(&d);
    for (way, by, other) in [(0, "pipe", "ship"), (1, "ship", "pipe")] {
        let mut odd: Vec<(f64, usize, usize, &str)> = (0..n * n).map(|k| (record.gas[way][k], k % n, k / n)).filter(|x| x.0 >= LEAST).filter_map(|(q, from, to)| {
            let (piped, shipped) = (map.piped(from, to), map.shipped(from, to));
            if way == 0 && piped || way == 1 && shipped { None } else { Some((q, from, to, if piped || shipped { other } else { "no way" })) }
        }).collect();
        odd.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{start} gas by {by} on record that the map does not carry so, seller>buyer TWh, how the game takes it: {}", odd.iter().map(|x| format!("{}>{} {:.1} {}", name(x.1), name(x.2), x.0, x.3)).collect::<Vec<_>>().join(", "));
    }
    let mut first = fresh();
    seen(&st, &d, &e.world, book, &mut first);
    show(&first, "first day");
    for year in 1..=years {
        let mut now = fresh();
        for _ in 0..12 { e.step_month(&[]); seen(&st, &d, &e.world, book, &mut now); }
        show(&now, &format!("year {year}"));
    }
}
