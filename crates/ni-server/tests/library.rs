use ni_core::prelude::*;
use ni_server::scenario::{self, Kind, Scenario, run, shelf};
use std::{path::Path, sync::Arc, time::Instant};

fn data() -> Arc<GameData> { Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap()) }
fn tell(e: &Engine, of: Option<CountryId>) -> String {
    let price = |g: &str| e.data.find_good(g).and_then(|g| e.world.trade.world_price.get(g.i())).copied().unwrap_or(0.0);
    let led = of.map(|c| { let m = &e.world.country(c).econ.m; format!("; {}: growth {:.1}%, inflation {:.1}%, unemployment {:.1}%, approval {:.0}%, born abroad {:.1}%, unrest {:.2}", e.data.countries[c.i()].iso3, m.growth * 100.0, m.inflation * 100.0, m.unemployment * 100.0, e.world.country(c).politics.approval * 100.0, e.world.country(c).society.foreign_born * 100.0, e.world.country(c).regions.iter().map(|r| r.unrest).sum::<f64>() / e.world.country(c).regions.len() as f64) }).unwrap_or_default();
    let s = run::snapshot(e);
    format!("states {}, wars {}, people {:.0} M, economy {:.1} T, democracies {}, crowns {}, warheads {}, occupied {}, warming {:.2}, straits closed {}, oil {:.2}, grain {:.2}{led}", s["states"], s["wars"], s["population"].as_f64().unwrap() / 1e3, s["gdp"].as_f64().unwrap() / 1e6, s["democracies"], s["crowns"], s["warheads"], s["occupied"], s["warming"].as_f64().unwrap(), e.world.warfare.gates.len(), price("crude_oil"), price("cereals"))
}
fn live(d: Arc<GameData>, s: &Scenario) -> Result<(), String> {
    let t = Instant::now();
    let (mut e, r, mut run) = run::prepare(d, s, 11, "en")?;
    println!("{}: {} ({:.1} s)", s.id, tell(&e, run.lead), t.elapsed().as_secs_f64());
    for v in &r.steps { if let Some(x) = &v.error { println!("{}: step {}: {x}", s.id, v.index + 1); } for x in &v.warnings { println!("{}: step {} warns: {x}", s.id, v.index + 1); } }
    if let Some(x) = scenario::first_trouble(&r) { return Err(x); }
    e.paranoid = true;
    if let Some(c) = run.lead { e.world.country_mut(c).controller = Controller::Player { player: 1 }; }
    for m in 1..=std::env::var("NI_MONTHS").ok().and_then(|x| x.parse().ok()).unwrap_or(12) {
        let from = e.world.events.last().map_or(0, |x| x.id);
        e.step_month(&[]);
        if std::env::var("NI_TRACE").is_ok() { for n in e.world.events.iter().filter(|n| n.id > from && ["peace", "capitulation", "war_joined"].contains(&n.key.as_str())) { println!("{}: month {m}: {} {} {:?}", s.id, n.key, serde_json::json!(n.args), n.countries.iter().map(|c| e.data.countries.get(c.i()).map_or("?", |c| c.iso3.as_str())).collect::<Vec<_>>()); } }
        for x in scenario::tick(&mut e, &mut run) {
            println!("{}: month {m}: {}", s.id, x["steps"].as_array().into_iter().flatten().map(|s| s["error"].as_str().unwrap_or("done").to_string()).collect::<Vec<_>>().join(", "));
            if let Some(x) = x["steps"].as_array().into_iter().flatten().find_map(|s| s["error"].as_str()) { return Err(format!("month {m}: {x}")); }
        }
        if std::env::var("NI_TRACE").is_ok() { println!("{}: month {m}: {}, trust {:.2}, fighting {}", s.id, tell(&e, run.lead), run.lead.map_or(0.0, |c| e.world.country(c).society.trust), e.world.wars.iter().filter(|x| x.until.is_none()).map(|x| format!("{}v{} {:.1}/{:.1}", x.attackers.len(), x.defenders.len(), x.exhaustion[0], x.exhaustion[1])).collect::<Vec<_>>().join(" ")); }
        e.check()?;
        e.world.borders()?;
    }
    println!("{}: at the end: {}, moments left {} ({:.0} s)", s.id, tell(&e, run.lead), run.waiting.len(), t.elapsed().as_secs_f64());
    Ok(())
}
fn shelf_part(n: usize) {
    let d = data();
    let only = std::env::var("NI_STORY").ok();
    if n == 0 && only.as_deref().is_some_and(|k| k.contains("plain")) { for c in ["JPN", "POL"] { live(d.clone(), &Scenario { id: format!("plain {c}"), start: d.start, country: Some(c.into()), ..Default::default() }).unwrap(); } }
    let bad: Vec<String> = shelf::library(&d).iter().filter(|s| s.kind == Kind::Scenario).enumerate().filter(|(i, s)| match &only { Some(k) => n == 0 && k.split(',').any(|x| x == s.id), None => i % 3 == n }).filter_map(|(_, s)| live(d.clone(), s).err().map(|e| { println!("  FAILED {e}"); format!("{}: {e}", s.id) })).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_year_of_the_first_third_of_the_library_is_sound() { shelf_part(0); }
#[test]
fn a_year_of_the_second_third_of_the_library_is_sound() { shelf_part(1); }
#[test]
fn a_year_of_the_last_third_of_the_library_is_sound() { shelf_part(2); }
