use ni_core::prelude::*;
use ni_server::game::Shared;
use std::{path::Path, sync::Arc, time::{Duration, Instant}};

#[test]
fn a_turn_is_read_only_at_whole_months() {
    let dir = std::env::temp_dir().join(format!("ni-turn-{}", std::process::id()));
    let data = Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap());
    let s = Shared::new(data, dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "reading", "turn_months": 1})).unwrap();
    let (mut alone, asked) = s.with(|g| { let t = Instant::now(); let e = g.engine.fork(); Ok((e, t.elapsed())) }).unwrap();
    println!("a copy of the world took {asked:?}");
    s.end_turn(0).unwrap();
    let began = Instant::now();
    let (mut reads, mut partway) = (0, 0);
    while s.busy() {
        assert!(began.elapsed() < Duration::from_secs(120), "the turn did not finish");
        s.with(|g| { reads += 1; partway += i32::from(!g.engine.at_rest()); Ok(()) }).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("{reads} reads in {:?}", began.elapsed());
    assert!(reads > 0);
    assert_eq!(partway, 0, "a reader saw a month half counted");
    let first = alone.world.date;
    alone.step_month(&[]);
    s.with(|g| {
        assert_eq!(g.engine.world.date, first.plus(1));
        for (a, b) in g.engine.world.countries.iter().zip(&alone.world.countries) { assert_eq!((a.econ.m.gdp, a.politics.approval, a.population()), (b.econ.m.gdp, b.politics.approval, b.population()), "{}", a.iso3); }
        Ok(())
    }).unwrap();
    std::fs::remove_dir_all(&dir).ok();
}
