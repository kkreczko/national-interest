use ni_core::prelude::*;
use ni_server::{new_engine, programme::enact};
use std::sync::Arc;

const TREAT: [&str; 8] = ["POL", "BRA", "NGA", "ZAF", "GEO", "IND", "ITA", "USA"];

fn show(e: &Engine, arm: &str, seed: u64, iso: &str) {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let r = upkeep_rules(&e.data);
    let (m, x) = (&c.econ.m, &c.econ.x);
    let u = &x.upkeep;
    let n = c.population().max(1e-9);
    let mean = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(|z| f(z) * z.pop.total()).sum::<f64>() / n;
    let year: Vec<&Breakdown> = u.list.iter().filter(|b| e.world.date.months_since(b.date) < 12).collect();
    let gdp = m.gdp_real / u.unit;
    let mut list: Vec<(String, f64)> = [
        ("gdp_real", m.gdp_real), ("inflation", m.inflation), ("debt", m.debt / m.gdp), ("approval", c.politics.approval), ("eff", mean(&|z| z.econ.eff)), ("transport", mean(&|z| z.econ.transport)), ("power", mean(&|z| z.econ.power)),
        ("freight", x.logistics / x.logistics0), ("dark", c.darkness(r)), ("breakdowns", year.len() as f64), ("dead", year.iter().map(|b| b.dead).sum()), ("backlog", c.backlog(r) / gdp), ("backlog_usd", c.backlog(r)), ("paid_usd", u.paid),
        ("timely_usd", u.timely), ("late_usd", u.late), ("users_usd", x.dem[ni_economy::stat::Stat::new(&e.data).id.freight] * c.econ.price[e.data.good("freight").i()] / m.cpi / u.unit * c.haulage(r) * 12.0), ("money_usd", u.money), ("bill", u.bill / gdp), ("bought", u.bought / gdp), ("fresh", u.fresh), ("infra", c.policies[e.data.policy("spend_infrastructure").i()]), ("share", c.policies[e.data.policy("upkeep_share").i()]), ("funding", ni_economy::fiscal::paid(x)),
        ("unemployment", m.unemployment), ("power_price", c.econ.price[e.data.good("electricity").i()] / m.cpi), ("freight_price", c.econ.price[e.data.good("freight").i()] / m.cpi), ("urgent", u.urgent / gdp),
    ].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    for (k, name) in WORKS.iter().enumerate() { let a = c.asset(k); list.push((format!("cond_{name}"), a.condition())); list.push((format!("stock_{name}"), a.stock / gdp)); }
    for (k, v) in list { println!("{arm},{seed},{},{},{iso},{k},{v:.6}", e.world.date.year(), e.world.date.month()); }
}

fn wire(e: &Engine, seed: u64, iso: &str) {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let r = upkeep_rules(&e.data);
    let u = &c.econ.x.upkeep;
    let n = c.population().max(1e-9);
    let mean = |f: &dyn Fn(usize, &Region) -> f64| c.regions.iter().enumerate().map(|(i, z)| f(i, z) * z.pop.total()).sum::<f64>() / n;
    let whole = |z: &Region| { let mut a = z.econ.assets[GRID]; a.broken = 0.0; u.wired(&a, r) };
    let hurt = |z: &Region| (1.0 - 0.7 * z.damage) / (1.0 - 0.7 * z.econ.damage0);
    let reach = |i: usize| ni_economy::havoc::wired(&c.econ.x, i);
    println!("grid,{seed},{},{:02},{iso},condition {:.3},worn {:.4},broken {:.4},built {:.4},damage {:.4},war {:.4},all {:.4},lost by the record {:.4},money/bill {:.2},regions held by others {}", e.world.date.year(), e.world.date.month(), c.asset(GRID).condition(), 1.0 - mean(&|_, z| whole(z)), mean(&|_, z| z.econ.assets[GRID].broken), mean(&|_, z| z.econ.power / u.wired(&z.econ.assets[GRID], r)) - 1.0, 1.0 - mean(&|_, z| hurt(z)), 1.0 - mean(&|i, _| reach(i)), 1.0 - mean(&|i, z| (z.econ.power * hurt(z) * reach(i)).min(1.0)), u.loss(&c.asset(GRID), r), u.bought / u.bill.max(1e-12), c.regions.iter().filter(|z| z.occupied_by.is_some()).count());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (arm, seed, years, start) = (a.first().map_or("none", |x| x.as_str()), a.get(1).and_then(|x| x.parse().ok()).unwrap_or(1u64), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1), a.get(3).and_then(|x| x.parse().ok()).unwrap_or(2027));
    let watch: Vec<String> = a.get(4).map_or(TREAT.iter().map(|x| x.to_string()).collect(), |x| x.split(',').map(String::from).collect());
    let mut e = new_engine(Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()), seed, "en");
    let (infra, share) = (e.data.policy("spend_infrastructure").i(), e.data.policy("upkeep_share").i());
    let ids: Vec<CountryId> = TREAT.iter().map(|x| e.data.find_country(x).unwrap()).collect();
    let was: Vec<[f64; 2]> = ids.iter().map(|c| { let p = &e.world.country(*c).policies; [p[infra], p[share]] }).collect();
    for iso in &watch { show(&e, arm, seed, iso); }
    for _ in 0..3 { e.step_month(&[]); }
    if arm == "placebo" { for c in &ids { if let Err(x) = enact(&mut e, *c, "Increase lobbying transparency.") { eprintln!("{x}"); } } }
    let first: Vec<([f64; 2], f64, f64)> = e.world.countries.iter().map(|c| ([c.policies[infra], c.policies[share]], c.econ.m.gdp_real, c.econ.x.upkeep.money)).collect();
    let clock = std::time::Instant::now();
    for m in 0..years * 12 {
        if arm == "frozen" { for (c, ([i, s], ..)) in e.world.countries.iter_mut().zip(&first) { c.policies[infra] = *i; c.policies[share] = *s; } }
        else if arm != "free" && arm != "grid" {
            for (c, [i, s]) in ids.iter().zip(&was) {
                let k = match arm { "half" => 0.5, "none" | "placebo" => 1.0, "zero" => 0.0, "more" => 1.5, _ => 1.0 };
                let all = if arm == "zero" { 0.0 } else { i * (1.0 - s + s * k) };
                let p = &mut e.world.country_mut(*c).policies;
                p[infra] = all;
                p[share] = if all > 0.0 { i * s * k / all } else { *s };
            }
        }
        e.step_month(&[]);
        if arm == "grid" { if m % 3 == 2 { for iso in &watch { wire(&e, seed, iso); } } continue; }
        if m % 12 == 11 { for iso in &watch { show(&e, arm, seed, iso); } }
    }
    let r = upkeep_rules(&e.data);
    if matches!(arm, "free" | "frozen" | "grid") {
        for (c, (p0, y0, money0)) in e.world.countries.iter().zip(&first).filter(|(c, _)| c.alive()) {
            let u = &c.econ.x.upkeep;
            let v: Vec<String> = (0..5).map(|k| format!("{:.4},{:.4},{:.3}", c.asset(k).start, c.asset(k).condition(), u.strain(k, c.asset(k).stock, r))).collect();
            let gdp = c.econ.m.gdp_real / u.unit;
            println!("end,{arm},{seed},{},{},{:.5},{:.5},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}", c.iso3, v.join(","), p0[0], c.policies[infra], p0[1], c.policies[share], c.econ.m.gdp_real / y0, u.money / money0.max(1e-12), u.bought / u.bill.max(1e-12), c.backlog(r) / gdp, u.late / (u.timely + u.late).max(1e-12), u.fresh);
        }
    }
    eprintln!("{arm} {seed}: {:.0} s", clock.elapsed().as_secs_f64());
}
