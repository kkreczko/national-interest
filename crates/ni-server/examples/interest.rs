use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[v.len() / 2] } }
fn quantile(mut v: Vec<f64>, q: f64) -> f64 { v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * q) as usize] } }

fn main() {
    let arg = |i: usize, d: u64| std::env::args().nth(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (seed, years, only) = (arg(1, 1), arg(2, 10), arg(3, 0));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut spent = [0.0; 2];
    for (i, off) in [true, false].into_iter().enumerate() {
        if only == 1 && off { continue; }
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        e.world.interest.off = off;
        println!("personal interest {}", if off { "off" } else { "on" });
        let mut order: Vec<CountryId> = e.world.countries.iter().filter(|c| c.full()).map(|c| c.id).collect();
        order.sort_by(|a, b| data.countries[b.i()].ind("corruption").total_cmp(&data.countries[a.i()].ind("corruption")));
        let third = order.len() / 3;
        let zone = |c: CountryId| order.iter().position(|x| *x == c).map_or(3, |n| if n < third { 0 } else if n < order.len() - third { 1 } else { 2 });
        for _ in 0..years {
            for _ in 0..12 { e.step_month(&[]); }
            let w = &e.world;
            let of = |f: &dyn Fn(&Country) -> f64| median(w.countries.iter().filter(|c| c.full() && c.alive()).map(f).collect()) * 100.0;
            let alive: Vec<&Person> = w.people.iter().filter(|p| p.active()).collect();
            let unit = |p: &Person| ni_people::make::income_unit(w, p.country).max(1e-12);
            let rich = |q: f64| quantile(alive.iter().map(|p| p.wealth / unit(p)).collect(), q);
            let low = alive.iter().map(|p| p.wealth).fold(f64::MAX, f64::min);
            println!("{} approval {:5.1} stability {:5.1} trust {:5.1} capital {:5.1} | people {} wealth in incomes median {:.1} p90 {:.0} p99 {:.0} max {:.0} least {:.2} | deals {} probes {} offers {}", w.date.year(), of(&|c| c.politics.approval), of(&|c| c.politics.stability), of(&|c| c.society.trust), median(w.countries.iter().filter(|c| c.full()).map(|c| c.politics.capital).collect()), alive.len(), rich(0.5), rich(0.9), rich(0.99), rich(1.0), low, w.interest.deals.len(), w.interest.probes.len(), w.interest.offers.len());
        }
        let w = &e.world;
        let unit = |p: &Person| ni_people::make::income_unit(w, p.country).max(1e-12);
        spent[i] = e.spent().iter().filter(|x| x.0.contains("people")).map(|x| x.1).sum::<f64>() / years as f64;
        println!("people {:.0} ms a year", spent[i]);
        let mut seen = BTreeMap::<String, [usize; 4]>::new();
        for x in w.events.iter().filter(|x| x.key.starts_with("people.interest") || x.key == "people.scandal") { let z = x.countries.first().map_or(3, |c| zone(*c)); seen.entry(x.key.clone()).or_default()[z] += 1; }
        println!("events per state per year: clean third, middle, corrupt third");
        for (k, v) in &seen { let n = |z: usize, m: usize| v[z] as f64 / m as f64 / years as f64; println!("  {k:36} {:.3} {:.3} {:.3}", n(0, third), n(1, order.len() - 2 * third), n(2, third)); }
        let mut kinds = BTreeMap::<String, ([usize; 4], f64)>::new();
        for d in &w.interest.deals { let k = kinds.entry(d.what.clone()).or_default(); k.0[zone(d.country)] += 1; k.1 += d.amount / unit(w.person(d.taker)); }
        println!("deals on record: clean, middle, corrupt, average size in incomes");
        for (k, (n, s)) in &kinds { println!("  {k:12} {:5} {:5} {:5} {:9.1}", n[0], n[1], n[2], s / n.iter().sum::<usize>().max(1) as f64); }
        for (z, name) in ["clean", "middle", "corrupt"].iter().enumerate() {
            let boss: Vec<PersonId> = order.iter().filter(|c| zone(**c) == z).filter_map(|c| ni_people::interest::leader(w, *c)).collect();
            let f = |g: &dyn Fn(&Person) -> f64| median(boss.iter().map(|p| g(w.person(*p))).collect());
            println!("{name}: leaders' median wealth {:.0} incomes, hidden share {:.2}, dirty share {:.2}, lawlessness {:.2}, strength {:.2}, kickback {:.3}", f(&|p| p.wealth / unit(p)), f(&|p| p.fortune.hidden() / p.wealth.max(1e-9)), f(&|p| p.fortune.dirty() / p.wealth.max(1e-9)), median(order.iter().filter(|c| zone(**c) == z).map(|c| ni_people::interest::lawless(w, &data, *c)).collect()), median(order.iter().filter(|c| zone(**c) == z).map(|c| ni_people::interest::strength(w, &data, *c)).collect()), median(order.iter().filter(|c| zone(**c) == z).filter_map(|c| w.interest.land(*c)).map(|l| l.kickback).collect()));
        }
        let mut goods = BTreeMap::<String, usize>::new();
        for p in &w.people { for g in &p.fortune.goods { *goods.entry(g.id.clone()).or_default() += 1; } }
        println!("purchases {goods:?}");
        for x in w.events.iter().filter(|x| x.key.starts_with("people.interest_fate")).rev().take(8) { println!("  {:?} {}", x.date, w.render(&data, "en", &format!("event.{}.body", x.key), &x.args)); }
    }
    println!("cost of personal interest {:.0} ms a year", spent[1] - spent[0]);
}
