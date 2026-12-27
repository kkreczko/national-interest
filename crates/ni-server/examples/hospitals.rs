use ni_core::prelude::*;
use ni_server::new_engine;
use std::sync::Arc;

fn row(e: &Engine, iso: &str) -> String {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let (h, b) = (&c.society.hospitals, &c.society.ills.body);
    let n = c.population().max(1e-9);
    let k = 1e5 / n;
    let worst = c.regions.iter().map(|r| r.ward.load).fold(0.0, f64::max);
    let care = h.served.iter().zip(&b.dead).map(|(a, d)| a * d).sum::<f64>() / b.dead.iter().sum::<f64>().max(1e-9);
    format!("{:7} {iso} d {:.2} n {:.2} beds {:.2} need {:.2} load {:.2}/{worst:.2} care {care:.2} lost {:5.0} wait {:4.1} queue {:4.1}% min {:3.0} drugs {:.2} vac {:.2} work {:.2} left {:.3} came {:.3} pay {:.2}/{:.2} strain {:.2} strikes {} priv {:.2} health {:.2} life {:.1}", format!("{}-{:02}", e.world.date.year(), e.world.date.month()), h.pool[0] / n, h.pool[1] / n, c.regions.iter().map(|r| r.ward.beds).sum::<f64>() / n,
        c.regions.iter().map(|r| r.ward.need * r.pop.total()).sum::<f64>() / n, h.load, h.lost() * k, h.wait, h.queue / n * 100.0, h.minutes, h.drugs, h.vacant(0), h.work, h.left[0] / h.pool[0].max(1e-9), h.came[0] / h.pool[0].max(1e-9), h.pay, h.hope, h.strain, h.strikes, h.private, b.now[5], b.life)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, seed, years) = (a.first().and_then(|x| x.parse().ok()).unwrap_or(2014), a.get(1).and_then(|x| x.parse().ok()).unwrap_or(1u64), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1));
    let list: Vec<&str> = a.get(3).map_or(vec!["POL", "ROU", "GBR", "DEU", "ITA", "USA", "CHN", "IND", "NGA", "UKR"], |x| x.split(',').filter(|k| !k.is_empty()).collect());
    let joins: Vec<&str> = a.get(4).map_or(vec![], |x| x.split(',').filter(|k| !k.is_empty()).collect());
    let mut e = new_engine(Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()), seed, "en");
    for iso in joins { let c = e.data.find_country(iso).unwrap(); e.world.country_mut(c).blocs.push("EU".into()); }
    if let Some(on) = a.get(5).filter(|x| x.len() == 3) {
        for _ in 0..3 { e.step_month(&[]); }
        let (g, to) = (e.data.find_good("pharmaceuticals").unwrap().i(), e.data.find_country(on).unwrap());
        let (since, cause) = (e.world.date, e.world.cause(None, "cause.law", args! {}, false));
        let show = |e: &Engine| { let x = &e.world.country(to).econ; println!("{on}: price {:.3} start {:.3} demand {:.4} filled {:.3} import share {:.3} imports {:.4} orders {:.4} output {:.4} exports {:.4} medicines {:.2} embargoes {}", x.price[g], x.x.price0[g], x.x.dem[g], x.x.fill[g], x.x.mu[g], x.x.import_qty[g], x.x.order[g], x.supply[g], x.x.ex_out[g], e.world.country(to).society.hospitals.drugs, e.world.countries.iter().filter(|c| c.measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { good: Some(g), country, .. } if g == "pharmaceuticals" && country == on))).count()); };
        show(&e);
        let shut = |e: &mut Engine| for c in e.world.countries.iter_mut().filter(|c| c.id != to) { c.measures.retain(|m| m.cause != cause); c.measures.push(Measure { op: LawOp::Embargo { country: on.clone(), good: Some("pharmaceuticals".into()), on: true }, since, until: None, cause }); };
        for _ in 0..12 { shut(&mut e); e.step_month(&[]); show(&e); }
        return;
    }
    let mut spent = 0.0;
    for y in 0..=years {
        for _ in 0..if y == 0 { 2 } else { 12 } { let t = std::time::Instant::now(); e.step_month(&[]); spent += t.elapsed().as_secs_f64(); }
        for iso in &list { println!("{}", row(&e, iso)); }
    }
    println!("{spent:.1} s, society {:?}", e.spent().get("society month"));
    if years == 0 || a.len() > 5 {
        let mut all: Vec<(f64, f64, f64, f64)> = e.world.countries.iter().filter(|c| c.full() && c.society.hospitals.ready).map(|c| { let n = c.population(); (c.econ.m.gdp / c.econ.m.fx / n * 1000.0, n, c.society.hospitals.lost() / n * 1e5, c.society.hospitals.wait) }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for part in all.chunks(all.len().div_ceil(5)) { let n: f64 = part.iter().map(|x| x.1).sum(); println!("income to {:7.0} USD: {:5.0} avoidable deaths per 100k, {:.1} weeks", part.last().unwrap().0, part.iter().map(|x| x.1 * x.2).sum::<f64>() / n, part.iter().map(|x| x.1 * x.3).sum::<f64>() / n); }
    }
}
