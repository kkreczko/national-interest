use ni_core::prelude::*;
use std::sync::Arc;

fn row(e: &Engine, iso: &str) -> (String, [f64; 4]) {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let (h, b, n) = (&c.society.hospitals, &c.society.ills.body, c.population());
    let i = &c.institutions.list["health"];
    let sizes: Vec<f64> = (0..10).map(|g| c.regions.iter().map(|r| r.groups[g].size).sum()).collect();
    let mean = |v: &[f64; 10]| v.iter().zip(&sizes).map(|(a, s)| a * s).sum::<f64>() / sizes.iter().sum::<f64>();
    let without: [f64; 10] = std::array::from_fn(|g| (1.0 - h.covered[g]) * (1.0 - h.pays[g]));
    let sum = [b.life, b.dead.iter().sum::<f64>() / n * 1000.0, h.lost() / n * 1e5, mean(&without)];
    (format!("{iso} {:?}/{:?}/{:?} covered {:.2} [{}] pays {:.2} neither {:.3} quality {:.2} care {:.2} life {:.2} deaths {:.2} avoidable {:.0} private {:.2} spend {:.3} balance {:+.3} wait {:.1} unrest {:.2} insured [{}] state [{}] price {:.0} claims {:.4} pocket {:.4} bill {:.4} reserve {:.1} unpaid {:.2}", i.now.provider, i.now.funding, i.now.access, mean(&h.covered), h.covered.map(|x| format!("{x:.2}")).join(" "), mean(&h.pays), sum[3], i.quality, b.now[5], sum[0], sum[1], sum[2], h.private, c.policies[e.data.policy("spend_health").i()], (c.econ.m.revenue - c.econ.m.spending) / c.econ.m.gdp, h.wait, c.regions.iter().map(|r| r.unrest).fold(0.0, f64::max), c.society.insurers.holds.map(|x| format!("{x:.2}")).join(" "), c.society.insurers.state.map(|x| format!("{x:.2}")).join(" "), c.society.insurers.price, c.society.insurers.claims / c.econ.m.gdp, c.society.insurers.pocket, c.society.insurers.bill, c.society.insurers.months(), c.society.insurers.unpaid), sum)
}

fn figures(e: &Engine, iso: &str) -> Vec<(String, f64)> {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let (h, b, n, x) = (&c.society.hospitals, &c.society.ills.body, c.population(), &c.society.insurers);
    let sizes: Vec<f64> = (0..10).map(|g| c.regions.iter().map(|r| r.groups[g].size).sum()).collect();
    let mean = |v: &[f64; 10]| v.iter().zip(&sizes).map(|(a, s)| a * s).sum::<f64>() / sizes.iter().sum::<f64>();
    let mut out: Vec<(String, f64)> = [("life", b.life), ("deaths/1000", b.dead.iter().sum::<f64>() / n * 1000.0), ("avoidable/100k", h.lost() / n * 1e5), ("covered", mean(&h.covered)), ("pays", mean(&h.pays)), ("insured", mean(&x.holds)), ("quality", c.institutions.list["health"].quality), ("care", b.now[5]), ("doctors/1000", h.pool[0] / n), ("nurses/1000", h.pool[1] / n), ("pay", h.pay), ("strike", h.strike), ("load", h.load), ("wait", h.wait), ("drugs", h.drugs), ("gdp a head", c.econ.m.gdp / c.econ.m.fx / n), ("claims/gdp", x.claims / c.econ.m.gdp), ("pocket/gdp", x.pocket / c.econ.m.gdp), ("epidemic deaths", c.society.response.dead), ("epidemic cases", c.society.response.cases), ("damage", c.regions.iter().map(|r| r.damage * r.pop.total()).sum::<f64>() / n), ("unrest", c.regions.iter().map(|r| r.unrest).fold(0.0, f64::max))].map(|(k, v)| (k.to_string(), v)).to_vec();
    out.extend(CAUSES.iter().zip(&b.dead).map(|(k, v)| (format!("dead {k}/100k"), v / n * 1e5)));
    out.extend(b.now.iter().enumerate().map(|(k, v)| (format!("exposure {k}"), *v)));
    out.extend(e.data.policies.iter().zip(&c.policies).map(|(p, v)| (format!("policy {}", p.id), *v)));
    out
}
fn yardstick(e: &Engine, iso: &str, share: f64, hazard: f64, from: usize, to: usize) -> f64 {
    let f = &e.world.country(e.data.find_country(iso).unwrap()).society.folk;
    let boys = f.sons / (100.0 + f.sons);
    let life = |k: f64| { let one = |s: usize| life_table(&std::array::from_fn(|a| f.now[s][a] * if (from..to).contains(&a) { k } else { 1.0 })); boys * one(0) + (1.0 - boys) * one(1) };
    life(1.0 + share * (hazard - 1.0)) - life(1.0)
}
fn diary(worlds: &mut [(&str, Engine)], iso: &str, all: &[&str], months: i32) {
    let me = worlds[0].1.data.find_country(iso).unwrap();
    for m in 0..=months {
        for k in all {
            let (base, law) = (row(&worlds[0].1, k).1, row(&worlds[2].1, k).1);
            let open = |w: &Engine| { let c = w.world.country(w.data.find_country(k).unwrap()); let sizes: Vec<f64> = (0..10).map(|g| c.regions.iter().map(|r| r.groups[g].size).sum()).collect(); (0..10).map(|g| sizes[g] * (1.0 - c.society.hospitals.covered[g])).sum::<f64>() / sizes.iter().sum::<f64>() };
            let share = open(&worlds[2].1) - open(&worlds[0].1);
            println!("Y\t{m}\t{k}\tuninsured {share:.4}\tneither {:.4}\tgame {:+.4}\tworking ages {:+.4}\tall adults {:+.4}\tupper end {:+.4}", law[3] - base[3], law[0] - base[0], yardstick(&worlds[0].1, k, share, 1.4, 5, 14), yardstick(&worlds[0].1, k, share, 1.4, 5, LIFE_AGES), yardstick(&worlds[0].1, k, share, 1.84, 5, 14));
        }
        let rows: Vec<_> = worlds.iter().map(|(_, e)| figures(e, iso)).collect();
        for (i, (key, base)) in rows[0].iter().enumerate() {
            let law = rows[2][i].1;
            let far = (law - base).abs() > 1e-3 * base.abs().max(law.abs());
            if !key.starts_with("policy") || far { println!("F\t{m}\t{key}\t{base:.6}\t{:.6}\t{law:.6}", rows[1][i].1); }
        }
        let c = |k: usize| worlds[k].1.world.country(me);
        println!("I\t{m}\t{:?}\t{:?}\t{}\t{}", c(0).institutions.list["health"].now, c(2).institutions.list["health"].now, c(0).measures.len(), c(2).measures.len());
        let news: Vec<Vec<String>> = worlds.iter_mut().map(|(_, e)| { let next = e.world.events.iter().map(|x| x.id).max().unwrap_or(0); e.step_month(&[]); e.world.events.iter().filter(|x| x.id > next && x.countries.contains(&me)).map(|x| format!("{} {}", x.key, serde_json::to_string(&x.args).unwrap())).collect() }).collect();
        for (k, name) in [(0, "untouched"), (2, "law")] { for x in &news[k] { if !news[2 - k].contains(x) { println!("E\t{}\t{name}\t{x}", m + 1); } } }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, seed, years): (i32, u64, i32) = (a[0].parse().unwrap(), a[1].parse().unwrap(), a[2].parse().unwrap());
    let list: Vec<&str> = a[3].split(',').collect();
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut worlds: Vec<(&str, Engine)> = [("base", ""), ("placebo", "Increase lobbying transparency."), ("law", a.get(4).map_or("", |x| x.as_str()))].into_iter().filter(|x| x.0 == "base" || a.len() > 4).map(|(k, text)| {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if !text.is_empty() { for iso in &list { let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap(); if k == "law" { println!("{iso}: {}", serde_json::to_string(&points).unwrap()); } } }
        (k, e)
    }).collect();
    if let Some(iso) = a.get(5) { return diary(&mut worlds, iso, &list, years * 12); }
    for m in 0..=years * 12 {
        if [0, 6, 12].contains(&m) || m % 12 == 0 { for iso in &list {
            let base = row(&worlds[0].1, iso).1;
            for (k, e) in &worlds { let (text, v) = row(e, iso); println!("month {m:3} {k:8} life {:+.2} deaths {:+.1}% avoidable {:+.1}% | {text}", v[0] - base[0], 100.0 * (v[1] / base[1] - 1.0), 100.0 * (v[2] / base[2].max(1e-9) - 1.0)); }
        } }
        for (_, e) in &mut worlds { e.step_month(&[]); }
    }
}
