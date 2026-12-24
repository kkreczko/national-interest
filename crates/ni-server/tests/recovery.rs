use ni_core::prelude::*;
use ni_server::game::Shared;
use std::{path::Path, sync::Arc, time::{Duration, Instant}};

#[test]
fn a_crashed_turn_returns_to_the_last_autosave() {
    let dir = std::env::temp_dir().join(format!("ni-recovery-{}", std::process::id()));
    let data = Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap());
    let s = Shared::new(data, dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "breakdown", "turn_months": 1})).unwrap();
    let start = s.with(|g| Ok(g.engine.world.date)).unwrap();
    let wait = |s: &Shared| { let t = Instant::now(); while s.busy() { assert!(t.elapsed() < Duration::from_secs(120), "the turn did not finish"); std::thread::sleep(Duration::from_millis(20)); } };
    s.with_idle(|g| { g.engine.world.people.clear(); Ok(()) }).unwrap();
    s.end_turn(0).unwrap();
    wait(&s);
    s.with(|g| { assert_eq!(g.engine.world.date, start); assert!(!g.engine.world.people.is_empty()); Ok(()) }).unwrap();
    s.end_turn(0).unwrap();
    wait(&s);
    s.with(|g| { assert!(g.engine.world.date > start); Ok(()) }).unwrap();
    std::fs::remove_dir_all(&dir).ok();
}
