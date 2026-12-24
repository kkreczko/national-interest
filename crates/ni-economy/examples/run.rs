use ni_core::{engine::{Engine, Idle}, prelude::*};
use std::{sync::Arc, time::Instant};

fn arg(a: &[String], k: &str) -> Option<String> { a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned() }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let years: i32 = arg(&a, "--years").and_then(|v| v.parse().ok()).unwrap_or(5);
    let show: Vec<String> = arg(&a, "--show").unwrap_or("USA,CHN,DEU,POL,FRA,GBR,RUS,UKR,TUR,IND,BRA,JPN,SAU,NOR,NGA,ARG,GRC,VNM".into()).split(',').map(str::to_string).collect();
    let step: i32 = arg(&a, "--step").and_then(|v| v.parse().ok()).unwrap_or(12);
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let t = Instant::now();
    let mut e = Engine::new(data.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 7, "pl");
    e.paranoid = true;
    println!("start {:.2} s, firms {}, plants {}, gangs {}", t.elapsed().as_secs_f64(), e.world.countries.iter().map(|c| c.firms.len()).sum::<usize>(), e.world.countries.iter().map(|c| c.econ.plants.len()).sum::<usize>(), e.world.gangs.len());
    let purse = arg(&a, "--budget").and_then(|k| data.find_country(&k));
    let base = e.world.countries.iter().map(|c| (c.econ.m.clone(), c.econ.x.gdp0)).collect::<Vec<_>>();
    let first: Vec<Vec<f64>> = e.world.countries.iter().map(|c| { let x = &c.econ.x; x.output.iter().copied().chain(x.dem.iter().copied()).chain(c.econ.price.iter().copied()).collect() }).collect();
    table(&e, &show, &base);
    let mut laws: Vec<(i32, String, LawOp)> = vec![];
    for (i, k) in a.iter().enumerate() {
        if k != "--law" { continue; }
        let (when, who, op) = (a[i + 1].parse().expect("month"), a[i + 2].clone(), serde_json::from_str(&a[i + 3]).expect("law"));
        laws.push((when, who, op));
    }
    let cut = arg(&a, "--cut-gas").map(|m| m.parse::<i32>().expect("month"));
    let mut path: Vec<Vec<(f64, f64, f64, f64)>> = vec![];
    for m in 0..years * 12 {
        if let Some(c) = purse && m % step == 0 { items(&e, c, m); }
        for (_, who, op) in laws.iter().filter(|l| l.0 == m) {
            let c = data.find_country(who).expect("country");
            let cause = e.world.cause(Some(c), "cause.law", ni_core::args! {}, false);
            ni_core::laws::enact(&mut e.world, &data, c, std::slice::from_ref(op), cause);
            let date = e.world.date;
            e.world.country_mut(c).politics.laws.push(Law { title: "attempt".into(), ops: vec![op.clone()], date, cause, previous: vec![], decree: true, repealed: false });
        }
        if cut == Some(m) { let n = &mut e.world.network; let r = n.regions; let loc = e.world.region_loc.clone(); for ed in n.edges.iter_mut().filter(|x| x.mode == Mode::PipelineGas && x.a < r && x.b < r) { let (p, q) = (loc[ed.a as usize].0, loc[ed.b as usize].0); let iso = |c: CountryId| data.countries[c.i()].iso3.as_str(); if ["DEU", "POL"].contains(&iso(p)) != ["DEU", "POL"].contains(&iso(q)) { ed.closed = true; } } }
        let t = Instant::now();
        e.step_month(&[]);
        if m % 12 == 11 { path.push(e.world.countries.iter().map(|c| (c.econ.m.growth, c.econ.m.inflation, c.econ.m.unemployment, c.econ.m.gdp_real)).collect::<Vec<_>>()); }
        if (m + 1) % step == 0 { println!("--- {}-{:02}, month computed in {:.0} ms", e.world.date.year(), e.world.date.month(), t.elapsed().as_secs_f64() * 1e3); table(&e, &show, &base); }
    }
    for span in [(1usize, 6usize), (6, 12), (12, 20)] {
        if path.len() < span.1 { continue; }
        let ids: Vec<usize> = e.world.countries.iter().filter(|c| c.tier == Tier::Full).map(|c| c.id.i()).collect();
        let mut sd: Vec<(f64, usize)> = ids.iter().map(|i| { let v: Vec<f64> = path[span.0..span.1].iter().map(|r| r[*i].0).collect(); let a = v.iter().sum::<f64>() / v.len() as f64; ((v.iter().map(|q| (q - a).powi(2)).sum::<f64>() / v.len() as f64).sqrt(), *i) }).collect();
        sd.sort_by(|a, b| a.0.total_cmp(&b.0));
        let last = &path[span.1 - 1];
        let med = |f: &dyn Fn(usize) -> f64| { let mut v: Vec<f64> = ids.iter().map(|i| f(*i)).collect(); v.sort_by(f64::total_cmp); (v[v.len() / 10], v[v.len() / 2], v[v.len() * 9 / 10]) };
        let (g, u, i) = (med(&|i| last[i].3 / base[i].0.gdp_real), med(&|i| last[i].2), med(&|i| last[i].1));
        println!("TOTAL {}-{} swings {:.3}/{:.3} real {:.2}/{:.2}/{:.2} u {:.3}/{:.3}/{:.3} infl {:.3}/{:.3}/{:.3} worst {}", span.0, span.1, sd[sd.len() / 2].0, sd[sd.len() * 9 / 10].0, g.0, g.1, g.2, u.0, u.1, u.2, i.0, i.1, i.2, sd.iter().rev().take(5).map(|v| format!("{} {:.2}", e.world.countries[v.1].iso3, v.0)).collect::<Vec<_>>().join(" "));
    }
    if let Some(iso) = arg(&a, "--basket") { basket(&e, &data, &iso, &first); }
    if a.iter().any(|x| x == "--errors") { errors(&e, &data, &base); }
    if a.iter().any(|x| x == "--events") { let mut n = std::collections::BTreeMap::<String, usize>::new(); for v in &e.world.events { *n.entry(v.key.clone()).or_default() += 1; } println!("events {n:?}"); for v in e.world.events.iter().rev().take(30) { println!("{}-{} {} {}", v.date.year(), v.date.month(), v.key, serde_json::to_string(&v.args).unwrap_or_default()); } }
    if let Some(iso) = arg(&a, "--detail") { detail(&e, &data, &iso); }
    println!("impacts {}, causes {}, events {}, crypto {:?}", e.world.impacts.len(), e.world.causes.len(), e.world.events.len(), e.world.crypto.iter().map(|c| format!("{} {:.0} ({:.2})", c.code, c.price, c.trust)).collect::<Vec<_>>());
}

fn table(e: &Engine, show: &[String], base: &[(Macro, f64)]) {
    println!("{:4} {:>9} {:>6} {:>6} {:>5} {:>6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6}", "", "GDP bn", "real", "growth", "infl", "unempl", "exp%", "imp%", "rev%", "wyd%", "debt%", "fx", "rate", "bonds", "kred", "fund", "stocks", "wage", "Gini", "rez%", "firms");
    let row = |name: &str, c: &Country, b: &(Macro, f64)| {
        let m = &c.econ.m;
        let p = |v: f64| 100.0 * v / m.gdp;
        println!("{:4} {:9.0} {:6.2} {:6.1} {:5.1} {:6.1} {:6.1} {:6.1} {:6.1} {:5.1} {:5.0} {:5.2} {:5.1} {:5.1} {:5.2} {:5.2} {:5.0} {:5.2} {:5.2} {:5.0} {:6}", name, m.gdp / 1e3 / m.fx, m.gdp_real / b.0.gdp_real, m.growth * 100.0, m.inflation * 100.0, m.unemployment * 100.0, p(m.exports), p(m.imports), p(m.revenue), p(m.spending), p(m.debt), m.fx, m.policy_rate * 100.0, m.bond_yield * 100.0, c.econ.x.credit, c.econ.x.funding, m.stock_index, m.wage / b.0.wage / m.cpi, m.gini, p(m.reserves * m.fx), c.firms.iter().filter(|f| !f.bankrupt).count());
    };
    for (c, b) in e.world.countries.iter().zip(base) { if show.contains(&c.iso3) { row(&c.iso3, c, b); } }
    let w: f64 = e.world.countries.iter().map(|c| c.econ.m.gdp_real).sum::<f64>() / base.iter().map(|b| b.0.gdp_real).sum::<f64>();
    let mut infl: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.inflation).collect();
    infl.sort_by(f64::total_cmp);
    let d = &e.data;
    let mut v: Vec<(f64, String)> = (0..d.goods.len()).filter_map(|g| {
        let f = |h: &dyn Fn(&Country) -> f64| e.world.countries.iter().map(h).sum::<f64>();
        let dem0 = f(&|c| c.econ.x.dem0[g] * c.econ.x.price0[g]);
        if dem0 < 1.0 { return None; }
        let dem = f(&|c| c.econ.x.dem[g] * c.econ.x.price0[g]);
        let made = f(&|c| c.econ.x.book.made.get(g).copied().unwrap_or(0.0) * c.econ.x.price0[g]) / 4.0;
        let fill = f(&|c| c.econ.x.fill[g] * c.econ.x.dem[g] * c.econ.x.price0[g]) / dem.max(1e-9);
        let real = f(&|c| c.econ.x.dem[g] * c.econ.x.price0[g] * (c.econ.price[g] / c.econ.x.price0[g] / c.econ.m.cpi)) / dem.max(1e-9);
        Some((real, format!("{} {:.2} demand {:.2} prod {:.2} cover {:.2}", d.goods[g].id, real, dem / dem0, made / dem0, fill)))
    }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("expensive goods: {}", v.iter().take(12).map(|x| x.1.clone()).collect::<Vec<_>>().join(" | "));
    for (_, t) in v.iter().take(3) {
        let g = d.good(t.split(' ').next().unwrap_or_default()).i();
        let mut c: Vec<&Country> = e.world.countries.iter().collect();
        c.sort_by(|a, b| (b.econ.x.dem[g] * b.econ.x.price0[g] / b.econ.m.fx).total_cmp(&(a.econ.x.dem[g] * a.econ.x.price0[g] / a.econ.m.fx)));
        for c in c.into_iter().take(7) {
            let x = &c.econ.x;
            let real = c.econ.price[g] / x.price0[g] / c.econ.m.cpi;
            let made: Vec<String> = d.industries.iter().enumerate().filter(|(i, n)| n.outputs.iter().any(|o| o.0.i() == g) && x.output[*i] > 0.0).map(|(i, n)| {
                let (mut cap, mut run) = (0.0, 0.0);
                for p in c.econ.plants.iter().filter(|p| p.industry.i() == i) { cap += p.capacity; run += p.capacity * p.utilization; }
                let o = n.outputs.iter().position(|o| o.0.i() == g).unwrap_or(0);
                format!("{} capac {:.2} used {:.2}/{:.2} input {:.2} margin {:.2}/{:.2} mix {:.2}/{:.2}", n.id, cap * x.run0[i] / x.output0[i].max(1e-9), run / cap.max(1e-9), x.run0[i], x.infeed[i], x.margin[i], x.margin0[i], x.mix[i][o], x.mix0[i][o])
            }).collect();
            println!("      {} {} price {:.2} pd {:.2} import {:.2} demand {:.2} exp {:.2} cover {:.2} mu {:.2}/{:.2} {}", d.goods[g].id, c.iso3, real, x.pd[g] / c.econ.m.cpi, x.landed[g] / x.landed0[g].max(1e-9) / c.econ.m.cpi, x.dem[g] / x.dem0[g].max(1e-12), x.dem_ex[g] / x.dem0[g].max(1e-12), x.fill[g], x.mu[g], x.mu0[g], made.join("; "));
        }
    }
    println!("cheap goods: {}", v.iter().rev().take(6).map(|x| x.1.clone()).collect::<Vec<_>>().join(" | "));
    let mut u: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.unemployment).collect();
    u.sort_by(f64::total_cmp);
    let mut worst: Vec<&Country> = e.world.countries.iter().collect();
    worst.sort_by(|a, b| b.econ.m.cpi.total_cmp(&a.econ.m.cpi));
    println!("highest prices: {}", worst.iter().take(8).map(|c| { let (m, x) = (&c.econ.m, &c.econ.x); format!("{} cpi {:.3e} infl {:.2} debt/gdp {:.2} balance {:.3} financ {:.2} printing {:.3} real {:.2} fx {:.2e}", c.iso3, m.cpi, m.inflation, m.debt / m.gdp, (m.revenue - m.spending) / m.gdp, x.funding, x.bonds.central / m.gdp, m.gdp_real / x.gdp0, m.fx) }).collect::<Vec<_>>().join("\n  "));
    let mut low: Vec<&Country> = e.world.countries.iter().collect();
    low.sort_by(|a, b| (a.econ.m.gdp_real / a.econ.x.gdp0).total_cmp(&(b.econ.m.gdp_real / b.econ.x.gdp0)));
    println!("largest falls: {}", low.iter().take(14).map(|c| format!("{} {:.2}", c.iso3, c.econ.m.gdp_real / c.econ.x.gdp0)).collect::<Vec<_>>().join(", "));
    println!("world: in real terms {:.3}, inflation 5% {:.3} median {:.3} 95% {:.3}, unemployment median {:.3} 95% {:.3}", w, infl[9], infl[98], infl[187], u[98], u[187]);
}

fn errors(e: &Engine, d: &GameData, base: &[(Macro, f64)]) {
    println!("deviations from data (Full countries)");
    let mut sums = [0.0; 5];
    let mut n = 0.0;
    for ((c, b), f) in e.world.countries.iter().zip(base).zip(&d.countries) {
        if !c.full() { continue; }
        let m = &c.econ.m;
        let v = [m.gdp_real / b.0.gdp_real - 1.0, m.inflation - f.ind("inflation"), m.unemployment - f.ind("unemployment"), m.exports / m.gdp - f.ind("exports_gdp"), m.imports / m.gdp - f.ind("imports_gdp")];
        for k in 0..5 { sums[k] += v[k].abs(); }
        n += 1.0;
        println!("{} gdp {:+.1}% infl {:+.1} unempl {:+.1} exp {:+.1} imp {:+.1}", c.iso3, v[0] * 100.0, v[1] * 100.0, v[2] * 100.0, v[3] * 100.0, v[4] * 100.0);
    }
    println!("on average {:?}", sums.map(|v| (v / n * 1000.0).round() / 10.0));
}

fn detail(e: &Engine, d: &GameData, iso: &str) {
    let c = e.world.country(d.find_country(iso).expect("country"));
    let x = &c.econ.x;
    println!("goods {iso}: price, domestic price, import, import share, demand, export, cover, payout, pool/demand");
    for g in 0..d.goods.len() { println!("{:22} {:6.2} {:6.2} {:6.2} {:5.2} {:9.1} {:9.1} {:5.2} {:5.2} {:6.1} stock {:5.1}", d.goods[g].id, c.econ.price[g], x.pd[g], x.landed[g], x.mu[g], x.dem[g], x.dem_ex[g], x.fill[g], x.payout[g], x.pool[g] / (x.dem[g] + x.dem_ex[g]).max(1e-9) / c.econ.price[g], c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() / (x.dem[g] + x.dem_ex[g]).max(1e-9)); }
    println!("industries: output against the start, margin, starting margin, cost");
    for i in 0..d.industries.len() { let (k, u): (f64, f64) = c.econ.plants.iter().filter(|p| p.industry.i() == i).fold((0.0, 0.0), |a, p| (a.0 + p.capacity, a.1 + p.capacity * p.utilization)); println!("{:22} {:9.1} {:6.2} {:6.2} {:6.2} {:6.2} wyk {:5.2} know {:5.2} infeed {:5.2}", d.industries[i].id, x.output[i], x.output[i] / x.output0[i].max(1e-9), x.margin[i], x.margin0[i], x.cost[i], u / k.max(1e-12), x.knowhow[i], x.infeed[i]); }
    for i in c.econ.x.budget.revenue.iter() { println!("+ {} {:.2}% of GDP", i.key, i.year / c.econ.m.gdp * 100.0); }
    for i in c.econ.x.budget.spending.iter() { println!("- {} {:.2}% of GDP", i.key, i.year / c.econ.m.gdp * 100.0); }
    for k in ["gdp", "inflation", "fx", "unemployment"] { println!("{k}: {:?}", c.explain.sum(k, 12).iter().take(6).map(|p| format!("{} {:.4}", p.key, p.value)).collect::<Vec<_>>()); }
    println!("tfp {:.3} wages {:?} expected inflation {:.3} u_nat {:.3} dealer balance {:.4} capital {:.4} foreign assets {:.3} wallets {:.3}", x.tfp_trend, x.wage, x.expected, x.u_natural, c.econ.ledger.balance(c.econ.fx_dealer) / c.econ.m.gdp, x.capital_in * 12.0 / c.econ.m.gdp, x.foreign_assets * c.econ.m.fx / c.econ.m.gdp, c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum::<f64>() / c.econ.m.gdp);
}

fn items(e: &Engine, c: CountryId, month: i32) {
    let c = e.world.country(c);
    let (m, x) = (&c.econ.m, &c.econ.x);
    let line = |v: &[BudgetItem]| v.iter().filter(|i| i.year > 0.001 * m.gdp).map(|i| format!("{} {:.1}", i.key, i.year / m.gdp * 100.0)).collect::<Vec<_>>().join(", ");
    println!("month {month} GDP {:.0} prices {:.3} unemployment {:.1} revenue {:.1}: {}\n   spending {:.1}: {}\n   yield {:.2} average {:.2} expected inflation {:.2} debt {:.1} cuts {:.1}", m.gdp, m.cpi, m.unemployment * 100.0, m.revenue / m.gdp * 100.0, line(&x.budget.revenue), m.spending / m.gdp * 100.0, line(&x.budget.spending), m.bond_yield * 100.0, x.avg_yield * 100.0, x.expected * 100.0, m.debt / m.gdp * 100.0, x.fiscal.cut * 100.0);
}

fn basket(e: &Engine, d: &GameData, who: &str, first: &[Vec<f64>]) {
    for iso in who.split(',') {
        let c = e.world.country(d.find_country(iso).expect("country"));
        let x = &c.econ.x;
        let (ni, ng, old) = (d.industries.len(), d.goods.len(), &first[c.id.i()]);
        let all: f64 = (0..d.goods.len()).map(|g| (x.gamma[g] + x.beta[g]) * x.cpi_base[g]).sum::<f64>().max(1e-9);
        let mut v: Vec<(f64, String)> = (0..d.goods.len()).map(|g| {
            let rise = c.econ.price[g] / old[ni + ng + g].max(1e-12);
            let part = (x.gamma[g] + x.beta[g]) * x.cpi_base[g] / all * (rise - 1.0);
            (part, format!("{} {:+.2} (price {:.3} domestic {:.3} import {:.3} demand {:.2} cover {:.2})", d.goods[g].id, part * 100.0, rise, x.pd[g], x.landed[g] / x.landed0[g].max(1e-12), x.dem[g] / old[ni + g].max(1e-12), x.fill[g]))
        }).collect();
        v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        println!("BASKET {iso} cpi {:.3} wages {:.3?} plan {:.3} total {:.2}: {}", c.econ.m.cpi, x.wage, x.tfp_index, v.iter().map(|q| q.0).sum::<f64>() * 100.0, v.iter().take(16).map(|q| q.1.clone()).collect::<Vec<_>>().join("; "));
        let mut b: Vec<(f64, String)> = d.industries.iter().enumerate().filter(|(i, _)| x.output0[*i] > 0.0).map(|(i, n)| {
            let (mut cap, mut run) = (0.0, 0.0);
            for p in c.econ.plants.iter().filter(|p| p.industry.i() == i) { cap += p.capacity; run += p.capacity * p.utilization; }
            let g = n.outputs[0].0.i();
            (x.output0[i] * x.va_base[i], format!("{} prod {:.2} used {:.2}/{:.2} margin {:.2}/{:.2} cost {:.3} input {:.2} price {:.3}", n.id, x.output[i] / old[i].max(1e-12), run / cap.max(1e-12), x.run0[i], x.margin[i], x.margin0[i], x.cost[i], x.infeed[i], x.pd[g]))
        }).collect();
        b.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("INDUSTRIES {iso} {}", b.iter().take(26).map(|q| q.1.clone()).collect::<Vec<_>>().join("; "));
    }
}
