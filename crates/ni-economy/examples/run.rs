use ni_core::{engine::{Engine, Idle}, prelude::*};
use std::{sync::Arc, time::Instant};

fn arg(a: &[String], k: &str) -> Option<String> { a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned() }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let years: i32 = arg(&a, "--years").and_then(|v| v.parse().ok()).unwrap_or(5);
    let show: Vec<String> = arg(&a, "--show").unwrap_or("USA,CHN,DEU,POL,FRA,GBR,RUS,UKR,TUR,IND,BRA,JPN,SAU,NOR,NGA,ARG,GRC,VNM".into()).split(',').map(str::to_string).collect();
    let step: i32 = arg(&a, "--step").and_then(|v| v.parse().ok()).unwrap_or(12);
    let data = Arc::new(GameData::load(&GameData::locate()).expect("dane"));
    let t = Instant::now();
    let mut e = Engine::new(data.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 7, "pl");
    e.paranoid = true;
    println!("start {:.2} s, firmy {}, zakłady {}, gangi {}", t.elapsed().as_secs_f64(), e.world.countries.iter().map(|c| c.firms.len()).sum::<usize>(), e.world.countries.iter().map(|c| c.econ.plants.len()).sum::<usize>(), e.world.gangs.len());
    let base = e.world.countries.iter().map(|c| (c.econ.m.clone(), c.econ.x.gdp0)).collect::<Vec<_>>();
    table(&e, &show, &base);
    let mut laws: Vec<(i32, String, LawOp)> = vec![];
    for (i, k) in a.iter().enumerate() {
        if k != "--law" { continue; }
        let (when, who, op) = (a[i + 1].parse().expect("miesiąc"), a[i + 2].clone(), serde_json::from_str(&a[i + 3]).expect("ustawa"));
        laws.push((when, who, op));
    }
    let cut = arg(&a, "--cut-gas").map(|m| m.parse::<i32>().expect("miesiąc"));
    for m in 0..years * 12 {
        for (_, who, op) in laws.iter().filter(|l| l.0 == m) {
            let c = data.find_country(who).expect("kraj");
            let cause = e.world.cause(Some(c), "cause.law", ni_core::args! {}, false);
            ni_core::laws::enact(&mut e.world, &data, c, std::slice::from_ref(op), cause);
            let date = e.world.date;
            e.world.country_mut(c).politics.laws.push(Law { title: "próba".into(), ops: vec![op.clone()], date, cause, previous: vec![], decree: true, repealed: false });
        }
        if cut == Some(m) { let n = &mut e.world.network; let r = n.regions; let loc = e.world.region_loc.clone(); for ed in n.edges.iter_mut().filter(|x| x.mode == Mode::PipelineGas && x.a < r && x.b < r) { let (p, q) = (loc[ed.a as usize].0, loc[ed.b as usize].0); let iso = |c: CountryId| data.countries[c.i()].iso3.as_str(); if ["DEU", "POL"].contains(&iso(p)) != ["DEU", "POL"].contains(&iso(q)) { ed.closed = true; } } }
        let t = Instant::now();
        e.step_month(&[]);
        if (m + 1) % step == 0 { println!("--- {}-{:02}, miesiąc liczony {:.0} ms", e.world.date.year(), e.world.date.month(), t.elapsed().as_secs_f64() * 1e3); table(&e, &show, &base); }
    }
    if a.iter().any(|x| x == "--errors") { errors(&e, &data, &base); }
    if a.iter().any(|x| x == "--events") { let mut n = std::collections::BTreeMap::<String, usize>::new(); for v in &e.world.events { *n.entry(v.key.clone()).or_default() += 1; } println!("zdarzenia {n:?}"); for v in e.world.events.iter().rev().take(30) { println!("{}-{} {} {}", v.date.year(), v.date.month(), v.key, serde_json::to_string(&v.args).unwrap_or_default()); } }
    if let Some(iso) = arg(&a, "--detail") { detail(&e, &data, &iso); }
    println!("impakty {}, przyczyny {}, zdarzenia {}, krypto {:?}", e.world.impacts.len(), e.world.causes.len(), e.world.events.len(), e.world.crypto.iter().map(|c| format!("{} {:.0} ({:.2})", c.code, c.price, c.trust)).collect::<Vec<_>>());
}

fn table(e: &Engine, show: &[String], base: &[(Macro, f64)]) {
    println!("{:4} {:>9} {:>6} {:>6} {:>5} {:>6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6}", "", "PKB mld", "realny", "wzrost", "infl", "bezrob", "eksp%", "imp%", "doch%", "wyd%", "dług%", "kurs", "stopa", "oblig", "kred", "fund", "giełda", "płaca", "Gini", "rez%", "firmy");
    let row = |name: &str, c: &Country, b: &(Macro, f64)| {
        let m = &c.econ.m;
        let p = |v: f64| 100.0 * v / m.gdp;
        println!("{:4} {:9.0} {:6.2} {:6.1} {:5.1} {:6.1} {:6.1} {:6.1} {:6.1} {:5.1} {:5.0} {:5.2} {:5.1} {:5.1} {:5.2} {:5.2} {:5.0} {:5.2} {:5.2} {:5.0} {:6}", name, m.gdp / 1e3 / m.fx, m.gdp_real / b.0.gdp_real, m.growth * 100.0, m.inflation * 100.0, m.unemployment * 100.0, p(m.exports), p(m.imports), p(m.revenue), p(m.spending), p(m.debt), m.fx, m.policy_rate * 100.0, m.bond_yield * 100.0, c.econ.x.credit, c.econ.x.funding, m.stock_index, m.wage / b.0.wage / m.cpi, m.gini, p(m.reserves * m.fx), c.firms.iter().filter(|f| !f.bankrupt).count());
    };
    for (c, b) in e.world.countries.iter().zip(base) { if show.contains(&c.iso3) { row(&c.iso3, c, b); } }
    let w: f64 = e.world.countries.iter().map(|c| c.econ.m.gdp_real).sum::<f64>() / base.iter().map(|b| b.0.gdp_real).sum::<f64>();
    let mut infl: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.inflation).collect();
    infl.sort_by(f64::total_cmp);
    let mut u: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.unemployment).collect();
    u.sort_by(f64::total_cmp);
    let mut worst: Vec<&Country> = e.world.countries.iter().collect();
    worst.sort_by(|a, b| b.econ.m.cpi.total_cmp(&a.econ.m.cpi));
    println!("najwyższe ceny: {}", worst.iter().take(8).map(|c| { let (m, x) = (&c.econ.m, &c.econ.x); format!("{} cpi {:.3e} infl {:.2} dług/pkb {:.2} saldo {:.3} finans {:.2} druk {:.3} real {:.2} fx {:.2e}", c.iso3, m.cpi, m.inflation, m.debt / m.gdp, (m.revenue - m.spending) / m.gdp, x.funding, x.bonds.central / m.gdp, m.gdp_real / x.gdp0, m.fx) }).collect::<Vec<_>>().join("\n  "));
    let mut low: Vec<&Country> = e.world.countries.iter().collect();
    low.sort_by(|a, b| (a.econ.m.gdp_real / a.econ.x.gdp0).total_cmp(&(b.econ.m.gdp_real / b.econ.x.gdp0)));
    println!("największe spadki: {}", low.iter().take(14).map(|c| format!("{} {:.2}", c.iso3, c.econ.m.gdp_real / c.econ.x.gdp0)).collect::<Vec<_>>().join(", "));
    println!("świat: realnie {:.3}, inflacja 5% {:.3} mediana {:.3} 95% {:.3}, bezrobocie mediana {:.3} 95% {:.3}", w, infl[9], infl[98], infl[187], u[98], u[187]);
}

fn errors(e: &Engine, d: &GameData, base: &[(Macro, f64)]) {
    println!("odchylenia od danych (kraje Full)");
    let mut sums = [0.0; 5];
    let mut n = 0.0;
    for ((c, b), f) in e.world.countries.iter().zip(base).zip(&d.countries) {
        if !c.full() { continue; }
        let m = &c.econ.m;
        let v = [m.gdp_real / b.0.gdp_real - 1.0, m.inflation - f.ind("inflation"), m.unemployment - f.ind("unemployment"), m.exports / m.gdp - f.ind("exports_gdp"), m.imports / m.gdp - f.ind("imports_gdp")];
        for k in 0..5 { sums[k] += v[k].abs(); }
        n += 1.0;
        println!("{} pkb {:+.1}% infl {:+.1} bezr {:+.1} eksp {:+.1} imp {:+.1}", c.iso3, v[0] * 100.0, v[1] * 100.0, v[2] * 100.0, v[3] * 100.0, v[4] * 100.0);
    }
    println!("średnio {:?}", sums.map(|v| (v / n * 1000.0).round() / 10.0));
}

fn detail(e: &Engine, d: &GameData, iso: &str) {
    let c = e.world.country(d.find_country(iso).expect("kraj"));
    let x = &c.econ.x;
    println!("towary {iso}: cena, cena krajowa, import, udział importu, popyt, eksport, pokrycie, wypłata, pula/popyt");
    for g in 0..d.goods.len() { println!("{:22} {:6.2} {:6.2} {:6.2} {:5.2} {:9.1} {:9.1} {:5.2} {:5.2} {:6.1} zapas {:5.1}", d.goods[g].id, c.econ.price[g], x.pd[g], x.landed[g], x.mu[g], x.dem[g], x.dem_ex[g], x.fill[g], x.payout[g], x.pool[g] / (x.dem[g] + x.dem_ex[g]).max(1e-9) / c.econ.price[g], c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() / (x.dem[g] + x.dem_ex[g]).max(1e-9)); }
    println!("branże: produkcja względem startu, marża, marża startowa, koszt");
    for i in 0..d.industries.len() { let (k, u): (f64, f64) = c.econ.plants.iter().filter(|p| p.industry.i() == i).fold((0.0, 0.0), |a, p| (a.0 + p.capacity, a.1 + p.capacity * p.utilization)); println!("{:22} {:9.1} {:6.2} {:6.2} {:6.2} {:6.2} wyk {:5.2} know {:5.2} infeed {:5.2}", d.industries[i].id, x.output[i], x.output[i] / x.output0[i].max(1e-9), x.margin[i], x.margin0[i], x.cost[i], u / k.max(1e-12), x.knowhow[i], x.infeed[i]); }
    for i in c.econ.x.budget.revenue.iter() { println!("+ {} {:.2}% PKB", i.key, i.year / c.econ.m.gdp * 100.0); }
    for i in c.econ.x.budget.spending.iter() { println!("- {} {:.2}% PKB", i.key, i.year / c.econ.m.gdp * 100.0); }
    for k in ["gdp", "inflation", "fx", "unemployment"] { println!("{k}: {:?}", c.explain.sum(k, 12).iter().take(6).map(|p| format!("{} {:.4}", p.key, p.value)).collect::<Vec<_>>()); }
    println!("tfp {:.3} płace {:?} oczekiwana inflacja {:.3} u_nat {:.3} saldo dealera {:.4} kapitał {:.4} aktywa zagr. {:.3} portfele {:.3}", x.tfp_trend, x.wage, x.expected, x.u_natural, c.econ.ledger.balance(c.econ.fx_dealer) / c.econ.m.gdp, x.capital_in * 12.0 / c.econ.m.gdp, x.foreign_assets * c.econ.m.fx / c.econ.m.gdp, c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum::<f64>() / c.econ.m.gdp);
}
