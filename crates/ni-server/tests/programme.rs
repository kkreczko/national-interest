use ni_core::prelude::*;
use ni_server::{game::Shared, programme};
use std::{path::Path, sync::Arc, time::{Duration, Instant}};

fn data() -> Arc<GameData> { Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap()) }

#[test]
fn every_programme_has_texts_in_both_languages() {
    let d = data();
    let all = programme::catalogue(&d);
    assert_eq!(all.len(), 5);
    for p in &all {
        let id = p["id"].as_str().unwrap();
        assert!(d.has_text(&format!("programme.{id}")) && d.has_text(&format!("programme.{id}.desc")), "missing texts for {id}");
        assert!(d.find_country(p["country"].as_str().unwrap()).is_some());
        for x in p["points"].as_array().unwrap() { assert!(!x["text"].as_str().unwrap().is_empty() && !x["en"].as_str().unwrap().is_empty()); }
    }
}

#[test]
fn a_programme_is_decreed_on_day_one_and_follows_up_after_a_refusal() {
    let d = data();
    let pol = d.find_country("POL").unwrap();
    for p in programme::catalogue(&d) {
        let id = p["id"].as_str().unwrap();
        let mut e = ni_server::new_engine(d.clone(), 3, "en");
        let laws = e.world.country(pol).politics.laws.len();
        let mut run = programme::start(&mut e, &d, id, pol, true).unwrap();
        let points = p["points"].as_array().unwrap().len();
        assert_eq!(run.report.len(), points, "{id}");
        let acted = run.report.iter().filter(|x| x["done"].as_array().is_some_and(|v| v.iter().any(|y| y["error"].is_null()))).count();
        println!("{id}: {acted} of {points} points acted on, {} laws, {} waiting for an answer", e.world.country(pol).politics.laws.len() - laws, run.later.len());
        assert!(acted * 3 >= points * 2, "{id}: only {acted} of {points} points did anything");
        assert!(e.world.country(pol).politics.laws.len() > laws, "{id}");
        if id == "mem" {
            assert!(!run.later.is_empty());
            for _ in 0..programme::PATIENCE { e.step_month(&[]); programme::tick(&mut e, &mut run); }
            assert!(run.later.is_empty() && !run.after.is_empty(), "the ultimatum was never followed up");
            println!("mem after the refusal: {:?}", run.after);
        }
    }
}

#[test]
fn a_new_game_with_a_programme_keeps_it_in_the_save() {
    let dir = std::env::temp_dir().join(format!("ni-programme-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    assert!(s.new_game(&json!({"mode": "observer", "programme": "none", "seed": 5})).is_err());
    assert!(s.new_game(&json!({"mode": "observer", "programme": "korwin", "start": 2008, "seed": 5})).is_err());
    let st = s.new_game(&json!({"mode": "play", "programme": "razem", "seed": 5, "name": "plain", "turn_months": 1})).unwrap();
    assert_eq!(st["meta"]["programme"]["enacted"], false);
    assert!(st["meta"]["players"][0]["country"].is_number());
    let st = s.new_game(&json!({"mode": "observer", "programme": "korwin", "seed": 5, "name": "watch", "turn_months": 1})).unwrap();
    assert_eq!(st["meta"]["programme"]["enacted"], true);
    assert!(st["meta"]["programme"]["report"].as_array().is_some_and(|v| v.len() == 12));
    s.end_turn(0).unwrap();
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(120), "the turn never finished"); std::thread::sleep(Duration::from_millis(20)); }
    s.with(|g| { assert_eq!(g.meta.programme.as_ref().map(|r| r.id.as_str()), Some("korwin")); s.save(g, "kept") }).unwrap();
    let st = s.load("kept").unwrap();
    assert_eq!(st["meta"]["programme"]["id"], "korwin");
    std::fs::remove_dir_all(&dir).ok();
}
