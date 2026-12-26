use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

fn main() {
    let months: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(24);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    e.paranoid = true;
    let t = Instant::now();
    let (mut bans, mut worst) = (0, (9.0, String::new()));
    let (mut month, mut think, mut whole) = (0.0, 0.0, 0.0);
    for _ in 0..months {
        let t = Instant::now();
        e.step_month(&[]);
        whole += t.elapsed().as_secs_f64();
        let mut w = e.world.clone();
        let ctx = Ctx { data: &data, seed, tick: w.date.0 as u64 * 4 + 4, systems: &[] };
        let t = Instant::now();
        for c in w.country_ids() { bans += ni_climate::ClimateSystem.candidates(&w, &ctx, c).iter().filter(|x| x.key == "option.climate.food_ban").count(); }
        think += t.elapsed().as_secs_f64();
        for c in w.countries.iter().filter(|c| c.full()) { let x = ni_climate::harvest(&w, ni_climate::stat(&data), c.id); if x < worst.0 { worst = (x, c.iso3.clone()); } }
        let t = Instant::now();
        ni_climate::ClimateSystem.month(&mut w, &ctx);
        month += t.elapsed().as_secs_f64();
    }
    println!("{months} months in {:?}, per year: total {:.2} s, climate {:.3} s, AI candidates (all countries every month) {:.3} s", t.elapsed(), whole * 12.0 / months as f64, month * 12.0 / months as f64, think * 12.0 / months as f64);
    let w = &e.world;
    let mut n: BTreeMap<&str, usize> = BTreeMap::new();
    for c in w.causes.iter().filter(|c| c.key.starts_with("cause.climate")) { *n.entry(&c.key).or_default() += 1; }
    println!("{n:#?}");
    let mut n: BTreeMap<&str, usize> = BTreeMap::new();
    for x in w.events.iter().filter(|c| c.key.starts_with("climate")) { *n.entry(&x.key).or_default() += 1; }
    println!("{n:#?}");
    let c = &w.climate;
    println!("thefts {} discovered {} lies {} exposed {} offers {}/{}", c.disasters.iter().filter(|g| g.thief.is_some()).count(), c.disasters.iter().filter(|g| g.thief.is_some_and(|t| w.person(t.0).secrets[t.1 as usize].public)).count(), c.disasters.iter().filter(|g| g.op.is_some()).count(), c.disasters.iter().filter(|g| g.revealed).count(), c.disasters.iter().flat_map(|g| &g.offers).filter(|o| o.accepted == Some(true)).count(), c.disasters.iter().map(|g| g.offers.len()).sum::<usize>());
    for g in w.climate.disasters.iter().filter(|g| g.kind == ni_core::model::climate::DisasterKind::Earthquake && data.countries[g.country.i()].iso3 == "PHL") { println!("PHL {} {:?} {:.3} {:.1} {:?}", g.id, g.started, g.peak, g.dead, g.sites.iter().map(|s| s.region).collect::<Vec<_>>()); }
    let mut t: Vec<f64> = w.country_ids().filter_map(|c| ni_climate::money::handler(w, &data, c, w.country(c).capital)).map(|x| x.1).collect();
    t.sort_by(f64::total_cmp);
    println!("temptation {:?}", (1..10).map(|k| (t[t.len() * k / 10] * 100.0).round() / 100.0).collect::<Vec<_>>());
    let paid = c.disasters.iter().filter(|g| g.spent + g.foreign > 0.0);
    println!("disasters with spending {}, with theft {}", paid.clone().count(), paid.filter(|g| g.thief.is_some()).count());
    println!("grain export bans {}", w.countries.iter().flat_map(|c| &c.measures).filter(|m| matches!(&m.op, LawOp::ExportBan { good, on: true } if good == "cereals")).count());
    for k in ["PHL", "IND", "USA", "POL", "BGD"] {
        let (mut n, mut all, mut one) = (0, 0, String::new());
        for m in 0..months as i32 {
            let Ok(x) = e.query(Viewer { country: None, omniscient: true }, "people.newspaper", &json!({"country": k, "date": w.settings.start.0 + m})) else { continue };
            for a in x["articles"].as_array().unwrap() { all += 1; if a["event"].as_u64().is_some_and(|i| w.events.iter().any(|e| e.id as u64 == i && e.key.starts_with("climate."))) { n += 1; one = a["title"].to_string(); } }
        }
        println!("{k}: articles about disasters {n} of {all}; {one}");
    }
    println!("export ban proposals {bans}, worst harvest {worst:?}");
    println!("emissions {:.1} warming {:.2} fuels {:?} now {:?}", c.emissions, c.warming, c.fuel0, ni_climate::weather::fuels(w, &data));
    let grades: Vec<f64> = c.disasters.iter().filter(|g| g.dead > 50.0).map(|g| (g.grade * 100.0).round() / 100.0).collect();
    println!("ratings {grades:?}");
    for x in w.events.iter().filter(|x| x.key.starts_with("climate") && x.importance > 34.0).rev().take(30) { println!("{} {:4.0} {} | {}", x.date.0 - w.settings.start.0, x.importance, w.render(&data, "pl", &format!("event.{}.title", x.key), &x.args), w.render(&data, "pl", &format!("event.{}.body", x.key), &x.args)); }
}
