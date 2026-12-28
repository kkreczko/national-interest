use ni_core::prelude::*;
use std::sync::Arc;

fn run(d: &Arc<GameData>, seed: u64, laws: &[(&str, &[&str])]) -> Engine {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, texts) in laws { for text in *texts {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    } }
    for _ in 0..24 { e.step_month(&[]); }
    e
}

#[test]
fn a_law_on_speed_and_cameras_saves_lives_on_the_roads() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let strict: &[&str] = &["Tighten the speed limits.", "Strengthen road checks and speed cameras."];
    for seed in [1, 2] {
        let base = run(&d, seed, &[]);
        let with = run(&d, seed, &[("POL", strict), ("ROU", strict), ("USA", strict), ("KOR", &["Declare a new national holiday."])]);
        let shift = |k: &str| { let c = d.find_country(k).unwrap(); with.world.country(c).society.roads.rate / base.world.country(c).society.roads.rate - 1.0 };
        for k in ["POL", "ROU", "USA", "KOR"] { println!("seed {seed} {k}: road deaths {:+.1}%", 100.0 * shift(k)); }
        for k in ["POL", "ROU", "USA"] { assert!(shift(k) < -3.0 * shift("KOR").abs().max(0.01), "{k}"); }
    }
}
