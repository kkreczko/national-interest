use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{path::Path, sync::Arc, time::{Duration, Instant}};

#[test]
fn a_played_game_writes_itself_and_a_save_carries_its_own_time() {
    let at = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tally-played-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    let data = Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap());
    let s = Shared::new(data, at.join("saves"), at.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}"));
    let turn = |played: f64| { ask("game.end_turn", json!({"played": played})); let t = Instant::now(); while s.busy() { assert!(t.elapsed() < Duration::from_secs(170), "the turn did not finish"); std::thread::sleep(Duration::from_millis(20)); } };
    let value = |x: &Value, k: &str| x["sections"].as_array().unwrap().iter().flat_map(|q| q["rows"].as_array().unwrap().clone()).find(|r| r["id"] == k).unwrap()["value"].as_f64().unwrap();
    ask("game.new", json!({"mode": "play", "country": "POL", "seed": 9, "lang": "en", "turn_months": 1}));
    assert!(ask("game.status", json!({}))["meta"].get("tally").is_none());
    turn(1800.0);
    ask("game.save", json!({"name": "one", "played": 1800.0}));
    let own = ask("record.game", json!({}));
    assert_eq!((value(&own, "time"), value(&own, "turns"), value(&own, "ruled")), (1.0, 1.0, 1.0));
    turn(3600.0);
    ask("game.load", json!({"file": "one"}));
    let own = ask("record.game", json!({}));
    assert_eq!((value(&own, "time"), value(&own, "turns")), (1.0, 1.0));
    let all = ask("record.all", json!({"lang": "pl"}));
    assert_eq!((value(&all, "time"), value(&all, "turns"), value(&all, "led"), all["games"][0]["months"].as_f64()), (2.0, 2.0, 1.0, Some(2.0)));
    std::fs::remove_dir_all(&at).ok();
}
