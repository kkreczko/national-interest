use ni_core::prelude::*;
use ni_server::scenario::{self, Kind, Scenario, run, shelf};
use std::{path::Path, sync::Arc, time::Instant};

fn data() -> Arc<GameData> { Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap()) }
fn tell(e: &Engine) -> String {
    let s = run::snapshot(e);
    format!("states {}, wars {}, people {:.0} M, economy {:.1} T, democracies {}, crowns {}, warheads {}, occupied {}, warming {:.2}", s["states"], s["wars"], s["population"].as_f64().unwrap() / 1e3, s["gdp"].as_f64().unwrap() / 1e6, s["democracies"], s["crowns"], s["warheads"], s["occupied"], s["warming"].as_f64().unwrap())
}
fn live(d: Arc<GameData>, s: &Scenario) -> Result<(), String> {
    let t = Instant::now();
    let (mut e, r, mut run) = run::prepare(d, s, 11, "en")?;
    println!("{}: {}\n  before {:?} in {:.1} s", s.id, tell(&e), r.before["states"], t.elapsed().as_secs_f64());
    for v in &r.steps { if let Some(x) = &v.error { println!("  step {}: {x}", v.index + 1); } for x in &v.warnings { println!("  step {} warns: {x}", v.index + 1); } }
    if let Some(x) = scenario::first_trouble(&r) { return Err(x); }
    e.paranoid = true;
    for m in 1..=12 {
        e.step_month(&[]);
        for x in scenario::tick(&mut e, &mut run) { println!("  month {m}: {}", x["steps"].as_array().into_iter().flatten().map(|s| s["error"].as_str().unwrap_or("done").to_string()).collect::<Vec<_>>().join(", ")); }
        e.check()?;
        e.world.borders()?;
    }
    println!("  a year later: {} ({:.0} s)", tell(&e), t.elapsed().as_secs_f64());
    Ok(())
}
fn shelf_part(n: usize) {
    let d = data();
    let only = std::env::var("NI_STORY").ok();
    let bad: Vec<String> = shelf::library(&d).iter().filter(|s| s.kind == Kind::Scenario).enumerate().filter(|(i, s)| match &only { Some(k) => n == 0 && k.split(',').any(|x| x == s.id), None => i % 3 == n }).filter_map(|(_, s)| live(d.clone(), s).err().map(|e| { println!("  FAILED {e}"); format!("{}: {e}", s.id) })).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_year_of_the_first_third_of_the_library_is_sound() { shelf_part(0); }
#[test]
fn a_year_of_the_second_third_of_the_library_is_sound() { shelf_part(1); }
#[test]
fn a_year_of_the_last_third_of_the_library_is_sound() { shelf_part(2); }
