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

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, seed, years): (i32, u64, i32) = (a[0].parse().unwrap(), a[1].parse().unwrap(), a[2].parse().unwrap());
    let list: Vec<&str> = a[3].split(',').collect();
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut worlds: Vec<(&str, Engine)> = [("base", ""), ("placebo", "Declare a new national holiday."), ("law", a.get(4).map_or("", |x| x.as_str()))].into_iter().filter(|x| x.0 == "base" || a.len() > 4).map(|(k, text)| {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if !text.is_empty() { for iso in &list { let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap(); if k == "law" { println!("{iso}: {}", serde_json::to_string(&points).unwrap()); } } }
        (k, e)
    }).collect();
    for m in 0..=years * 12 {
        if [0, 6, 12].contains(&m) || m % 12 == 0 { for iso in &list {
            let base = row(&worlds[0].1, iso).1;
            for (k, e) in &worlds { let (text, v) = row(e, iso); println!("month {m:3} {k:8} life {:+.2} deaths {:+.1}% avoidable {:+.1}% | {text}", v[0] - base[0], 100.0 * (v[1] / base[1] - 1.0), 100.0 * (v[2] / base[2].max(1e-9) - 1.0)); }
        } }
        for (_, e) in &mut worlds { e.step_month(&[]); }
    }
}
