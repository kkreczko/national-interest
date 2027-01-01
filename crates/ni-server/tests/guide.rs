use ni_core::prelude::*;
use ni_server::{game::Shared, guide::{trial, turn::Rules}, views::handle};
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

fn raise_vat(s: &Arc<Shared>) {
    s.with_idle(|g| { let c = g.engine.data.find_country("POL").unwrap(); g.engine.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}))).map(|_| ()) }).unwrap();
}
fn ni_core_matter(s: &Arc<Shared>) -> String { s.with(|g| Ok(g.engine.data.book.of("declaration").next().unwrap().id.clone())).unwrap() }

#[test]
fn an_order_says_before_it_is_sent_what_the_budget_gains() {
    let s = game("offer");
    let offer = ask(&s, "guide.offer", json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}));
    let y = &offer["yield"];
    assert!(offer["touches"] == true && y["own"] == true && y["clear"] == true && y["low"].as_f64().unwrap() > 0.0 && y["high"].as_f64() > y["low"].as_f64(), "{offer}");
    assert_eq!(ask(&s, "guide.offer", json!({"action": "politics.address", "params": {"topic": "economy"}}))["touches"], false);
    for a in &trial::Rules::of(&s.data).weighed { assert!(s.data.has_text(&format!("action.{a}")), "{a}"); assert!(ask(&s, "guide.offer", json!({"action": a, "params": {}}))["touches"] == true, "{a}"); }
    let mixed = ask(&s, "guide.offer", json!({"ops": [{"op": "export_ban", "good": "steel", "on": true}, {"op": "declaration", "matter": ni_core_matter(&s), "on": true}]}));
    assert_eq!((mixed["yield"]["clear"].as_bool(), mixed["yield"]["unknown"].as_array().map(Vec::len), mixed["yield"]["quiet"].as_array().map(Vec::len)), (Some(false), Some(1), Some(1)), "{mixed}");
    assert!(handle(&s, 0, "guide.try", &json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}], "years": 2})).is_err());
    raise_vat(&s);
    turn(&s);
    let law = s.with(|g| Ok(g.engine.world.country(g.engine.data.find_country("POL").unwrap()).politics.laws.iter().find(|l| l.title == "A higher VAT").unwrap().cause.0)).unwrap();
    let undone = ask(&s, "guide.offer", json!({"action": "politics.repeal", "params": {"law": law}}));
    assert!(undone["touches"] == true && undone["yield"]["high"].as_f64().unwrap() < 0.0, "{undone}");
}

#[test]
#[ignore = "calculates nine worlds for a year"]
fn an_order_is_tried_beside_worlds_without_it() {
    let s = game("trial");
    let r = ask(&s, "guide.try", json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.265}], "years": 1}));
    let began = Instant::now();
    while ask(&s, "lab.status", json!({}))["running"] == true { assert!(began.elapsed() < Duration::from_secs(1800), "the trial does not end"); std::thread::sleep(Duration::from_secs(1)); }
    let name = ask(&s, "lab.status", json!({}))["result"].as_str().unwrap_or(r["name"].as_str().unwrap()).to_string();
    let x = ask(&s, "guide.tried", json!({"name": name}));
    println!("{:.0} s, {}", began.elapsed().as_secs_f64(), serde_json::to_string_pretty(&x).unwrap());
    assert_eq!((x["months"].as_i64(), x["refused"].is_null()), (Some(12), true), "{x}");
    let balance = x["rows"].as_array().unwrap().iter().find(|r| r["topic"] == "balance_gdp").unwrap();
    assert!(balance["real"] == true && balance["value"].as_f64().unwrap() > 0.0, "{balance}");
}

#[test]
fn the_budget_forecast_is_our_own_where_measured_and_wide_where_not() {
    let s = game("yields");
    let d = s.data.clone();
    s.with(|g| {
        let w = &g.engine.world;
        let (mut own, mut wide) = (0, 0);
        for c in w.countries.iter().filter(|c| c.alive()) {
            let vat = c.policy(d.policy("vat"));
            let y = ni_politics::yields::expected(c, &d, &[LawOp::SetPolicy { policy: "vat".into(), value: vat + 0.01 }]);
            assert!(y.low <= y.high && y.low.is_finite() && y.high.is_finite(), "{} {y:?}", c.iso3);
            if y.own { own += 1; } else { wide += 1; }
            assert_eq!(y.own, c.full(), "{}", c.iso3);
        }
        println!("{own} states measured, {wide} by the others");
        Ok(())
    }).unwrap();
}
