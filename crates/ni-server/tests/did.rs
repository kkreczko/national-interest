use ni_core::prelude::*;
use ni_server::{game::Shared, guide::{did, past::{Past, WITH, WITHOUT}}, lab, views::handle};
use std::{collections::BTreeMap, path::Path, sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};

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
    while s.pending.load(Ordering::SeqCst) > 0 || s.running.load(Ordering::SeqCst) { assert!(began.elapsed() < Duration::from_secs(300), "the turn does not end"); std::thread::sleep(Duration::from_millis(20)); }
}
fn law(s: &Arc<Shared>, title: &str) -> Option<(u32, i32)> { s.with(|g| Ok(g.engine.world.country(g.engine.data.find_country("POL").unwrap()).politics.laws.iter().find(|l| l.title == title).map(|l| (l.cause.0, l.date.0)))).unwrap() }
fn job(s: &Arc<Shared>, id: u32, months: Option<u32>) -> Result<did::Job, String> { s.with_idle(|g| { let c = g.engine.data.find_country("POL").unwrap(); did::job(s, g, c, &json!(id), months, Some(2)) }) }
fn row<'a>(x: &'a did::Did, topic: &str) -> &'a did::Row { x.rows.iter().find(|r| r.topic == topic).unwrap_or_else(|| panic!("no row {topic}")) }

#[test]
fn the_width_of_a_range_is_that_of_student() {
    for (sure, dof, t) in [(0.95, 1, 12.706), (0.95, 2, 4.303), (0.95, 3, 3.182), (0.95, 4, 2.776), (0.95, 10, 2.228), (0.99, 4, 4.604), (0.99, 5, 4.032)] { let x = did::student(sure, dof); assert!((x - t).abs() < 1e-3, "{sure} {dof}: {x} against {t}"); }
}

#[test]
fn a_change_of_chance_is_not_taken_for_the_work_of_a_law() {
    let d = data();
    let run = |branch: usize, seed: u64, v: f64, same: f64| lab::Run { branch, seed, series: BTreeMap::from([("POL".to_string(), BTreeMap::from([("line.vat".to_string(), vec![v, v, v]), ("card.crime".to_string(), vec![same, same, same])]))]), events: vec![], refused: vec![], decisions: vec![], seconds: 0.0 };
    let runs = (0..5u64).flat_map(|n| { let stir = [0.02, -0.03, 0.01, -0.02, 0.015][n as usize]; [run(WITHOUT, n, 0.08, 1.0), run(WITH, n, 0.09 + stir / 100.0, 1.0 + stir)] }).collect();
    let r = lab::Report { plan: lab::Plan::default(), start: 0, months: 2, runs, cancelled: false };
    let topics = ["budget.vat".to_string(), "crime".to_string()];
    let rows = did::rows(&d, "POL", &r, &topics, &topics[..1]);
    let of = |t: &str| rows.iter().find(|x| x.topic == t).unwrap();
    assert!(of("budget.vat").real && (of("budget.vat").value - 0.01).abs() < 1e-4, "{rows:?}");
    assert!(!of("crime").real && of("crime").wide > of("crime").value.abs(), "{rows:?}");
}

#[test]
fn a_bill_is_taken_out_of_parliament_and_the_copy_with_it_is_the_game() {
    let s = game("did-bill");
    turn(&s);
    ask(&s, "action.execute", json!({"action": "politics.bill", "params": {"title": "Cheaper food", "ops": [{"op": "set_policy", "policy": "vat_food", "value": 0.0}]}}));
    let mut waited = 0;
    while law(&s, "Cheaper food").is_none() { assert!(waited < 8, "the bill did not pass"); turn(&s); waited += 1; }
    let (id, _) = law(&s, "Cheaper food").unwrap();
    ask(&s, "action.execute", json!({"action": "politics.address", "params": {"topic": "reform"}}));
    for _ in 0..2 { turn(&s); }
    let before = s.with(|g| Ok(g.engine.fingerprint())).unwrap();
    assert!(job(&s, id, Some(12)).is_err());
    let (r, x) = did::measure(s.data.clone(), job(&s, id, None).unwrap(), &|| true, &|_, _, _| {}).unwrap();
    let x = x.unwrap();
    println!("{} months, {:.0} s, same {}, orders {}, lost {}", x.months, x.seconds, x.same, x.orders, x.lost);
    for r in x.rows.iter().filter(|r| r.own) { println!("{} {:+.5} +- {:.5} {}", r.topic, r.value, r.wide, r.real); }
    assert!(x.same, "the copy with the law is not the game");
    assert!(x.orders > 0);
    let rate = |b: usize| r.runs.iter().filter(|x| x.branch == b).map(|x| *x.series["POL"]["policy.vat_food"].last().unwrap()).collect::<Vec<_>>();
    let (passed, was) = s.with(|g| Ok(g.engine.world.country(g.engine.data.find_country("POL").unwrap()).politics.laws.iter().find(|l| l.cause.0 == id).map(|l| (l.ops.clone(), l.previous.clone())).unwrap())).unwrap();
    let set = |v: &[LawOp]| v.iter().find_map(|o| match o { LawOp::SetPolicy { policy, value } if policy == "vat_food" => Some(*value), _ => None }).unwrap();
    assert!(set(&passed) < set(&was));
    assert!(rate(WITH).iter().all(|v| *v == set(&passed)) && rate(WITHOUT).iter().all(|v| *v == set(&was)), "{:?} {:?}, passed {passed:?}, before {was:?}", rate(WITH), rate(WITHOUT));
    assert!(row(&x, "budget.vat").value < 0.0 && row(&x, "budget.vat").own);
    assert_eq!(before, s.with(|g| Ok(g.engine.fingerprint())).unwrap(), "the game itself changed");
}

#[test]
fn a_decree_is_measured_in_the_background_and_kept_with_the_game() {
    let s = game("did-decree");
    turn(&s);
    s.with_idle(|g| { let c = g.engine.data.find_country("POL").unwrap(); g.engine.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}))).map(|_| ()) }).unwrap();
    let (id, _) = law(&s, "A higher VAT").unwrap();
    assert!(ask(&s, "guide.did", json!({"law": id}))["cannot"].is_string());
    turn(&s);
    let offer = ask(&s, "guide.did", json!({"law": id}));
    assert_eq!((offer["age"].as_u64(), offer["choices"][0]["whole"].as_bool(), offer["cannot"].is_null()), (Some(1), Some(true), true), "{offer}");
    for x in std::fs::read_dir(&s.saves).unwrap().flatten().filter(|x| x.file_name().to_string_lossy().starts_with("auto-")) { let _ = std::fs::remove_file(x.path()); }
    ask(&s, "guide.measure", json!({"law": id}));
    let began = Instant::now();
    while ask(&s, "lab.status", json!({}))["running"] == true { assert!(began.elapsed() < Duration::from_secs(600), "the measurement does not end"); std::thread::sleep(Duration::from_millis(200)); }
    let done = ask(&s, "lab.status", json!({}));
    assert!(done["error"].is_null(), "{done}");
    let x = ask(&s, "guide.did", json!({"law": id, "lang": "pl"}));
    let line = x["did"]["rows"].as_array().unwrap().iter().find(|r| r["topic"] == "budget.vat").unwrap();
    println!("{:.0} s {line}", began.elapsed().as_secs_f64());
    assert!(x["did"]["same"] == true && line["real"] == true && line["value"].as_f64().unwrap() > 0.0 && line["money"][0].as_f64().unwrap() > 0.0, "{x}");
    let told = ask(&s, "guide.turn", json!({}));
    println!("{}", told["orders"]);
}

#[test]
fn a_past_that_cannot_be_rebuilt_is_said_to_be_lost() {
    let s = game("did-lost");
    turn(&s);
    s.with_idle(|g| { let c = g.engine.data.find_country("POL").unwrap(); g.engine.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}))).map(|_| ()) }).unwrap();
    turn(&s);
    let (id, _) = law(&s, "A higher VAT").unwrap();
    let mut j = job(&s, id, None).unwrap();
    j.origin.saves.clear();
    j.origin.whole = false;
    assert!(Past::rebuild(&s.data, j.origin, &|| true, &|_| {}).is_err());
    let mut j = job(&s, id, None).unwrap();
    j.origin.law.cause = CauseId(u32::MAX);
    assert!(Past::rebuild(&s.data, j.origin, &|| true, &|_| {}).is_err());
}
