use ni_core::prelude::*;
use ni_server::{game::Shared, guide::turn::Rules, views::handle};
use std::{path::Path, sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};

fn data() -> Arc<GameData> { Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap()) }
fn game(name: &str) -> Arc<Shared> {
    let dir = std::env::temp_dir().join(format!("ni-{name}-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    s
}
fn ask(s: &Arc<Shared>, m: &str, p: Value) -> Value { handle(s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}")) }
fn turn(s: &Arc<Shared>) {
    ask(s, "game.end_turn", json!({}));
    let began = Instant::now();
    while s.pending.load(Ordering::SeqCst) > 0 || s.running.load(Ordering::SeqCst) { assert!(began.elapsed() < Duration::from_secs(120), "the turn does not end"); std::thread::sleep(Duration::from_millis(20)); }
}

#[test]
fn the_rules_of_the_page_name_events_figures_and_pages_that_exist() {
    let d = data();
    let r = Rules::of(&d);
    let mut bad: Vec<String> = r.bodies.iter().flat_map(|b| &b.events).chain(&r.states).filter(|k| !d.has_text(&format!("event.{k}.title"))).map(|k| format!("no event {k}")).collect();
    bad.extend(r.bodies.iter().map(|b| b.id.as_str()).chain(["neighbours", "abroad"]).filter(|k| !d.has_text(&format!("guide.body.{k}"))).map(|k| format!("no name of {k}")));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_page_of_a_turn_tells_what_moved_who_decided_and_what_an_order_did() {
    let s = game("guide");
    let before = ask(&s, "guide.turn", json!({}));
    assert_eq!((before["months"].as_u64(), before["orders"].as_array().map(Vec::len)), (Some(0), Some(0)));
    assert!(before["waits"].as_array().is_some_and(|x| x.iter().all(|w| w["title"].is_string() || w["kind"] == "election")), "{}", before["waits"]);
    ask(&s, "action.execute", json!({"action": "politics.bill", "params": {"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.24}]}}));
    turn(&s);
    let x = ask(&s, "guide.turn", json!({}));
    assert_eq!(x["months"], 1);
    let list = x["figures"]["list"].as_array().unwrap();
    assert!(!list.is_empty() && list.iter().all(|f| f["times"].as_f64().unwrap() >= 1.0 && f["from"] != f["to"]), "{list:?}");
    let o = &x["orders"][0];
    assert_eq!((o["action"].as_str(), o["state"].as_str(), o["fresh"].as_bool()), (Some("politics.bill"), Some("debate"), Some(true)), "{o}");
    assert!(x["waits"].as_array().unwrap().iter().any(|w| w["kind"] == "bill" && w["title"] == "A higher VAT"), "{}", x["waits"]);
    println!("{}", serde_json::to_string_pretty(&x).unwrap());
    for _ in 0..4 { turn(&s); }
    println!("{}", serde_json::to_string_pretty(&ask(&s, "guide.turn", json!({"lang": "pl"}))).unwrap());
}
