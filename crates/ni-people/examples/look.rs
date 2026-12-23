#[path = "../tests/common/mod.rs"]
mod common;
use common::*;
use ni_core::prelude::*;
use std::time::Instant;

fn main() {
    let t = Instant::now();
    let mut e = engine(7);
    let arg: Vec<String> = std::env::args().collect();
    let c = id(arg.get(1).map_or("POL", |s| s));
    let months: usize = arg.get(2).and_then(|s| s.parse().ok()).unwrap_or(24);
    println!("start {:?} osób {} powiązań {}", t.elapsed(), e.world.people.len(), e.world.ties.list.len());
    let mut each = vec![];
    let mut worst = 0.0f64;
    let mut total = 0.0;
    e.paranoid = false;
    for _ in 0..months {
        let ctx = Ctx { data: &data(), seed: e.world.seed, tick: e.tick(), systems: &[] };
        let mut w = e.world.clone();
        let t = Instant::now();
        ni_people::PeopleSystem.month(&mut w, &ctx);
        let x = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(x);
        total += x;
        each.push(x.round());
        e.step_month(&[]);
    }
    println!("miesiąc średnio {:.1} ms, najgorzej {:.1} ms", total / months as f64, worst);
    println!("{each:?}");
    let w = &e.world;
    let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
    for x in &w.events { *kinds.entry(&x.key).or_default() += 1; }
    println!("{kinds:#?}");
    let mut op: Vec<f64> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.opinion_of(EntityRef::Country(c))).collect();
    op.sort_by(f64::total_cmp);
    println!("nastawienie: {:.2} {:.2} {:.2} {:.2} {:.2}", op[0], op[op.len() / 4], op[op.len() / 2], op[op.len() * 3 / 4], op[op.len() - 1]);
    println!("nacisk {:?}", w.country(c).services.pressure);
    for (m, p) in [("list", json!({"country": EntityRef::Country(c), "limit": 12})), ("media", json!({}))] {
        println!("{m}: {}", serde_json::to_string_pretty(&e.query(me(c), &format!("people.{m}"), &p).unwrap()).unwrap().chars().take(5000).collect::<String>());
    }
    for d in [w.date.plus(-1), w.date.plus(-2)] {
        let v = ni_people::newspaper(w, &e.ctx(), me(c), d, arg.get(3).map_or("pl", |s| s));
        for a in v["articles"].as_array().unwrap() { println!("[{} | {} | {}]\n{}\n{}\n", a["section"].as_str().unwrap(), a["outlet"].as_str().unwrap(), a["slant"].as_str().unwrap(), a["title"].as_str().unwrap(), a["body"].as_str().unwrap()); }
    }
    let boss = w.people.iter().filter(|p| p.country == c && p.active()).min_by(|a, b| a.opinion_of(EntityRef::Country(c)).total_cmp(&b.opinion_of(EntityRef::Country(c)))).unwrap();
    println!("{}", serde_json::to_string_pretty(&ni_people::persona(w, &e.ctx(), me(c), boss.id)).unwrap());
}
