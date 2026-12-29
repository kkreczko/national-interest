use ni_core::prelude::*;
use ni_server::{annals, game::{Game, Meta}, tally::{self, Peak, Tally}};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone() }
fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tally-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
fn me(c: CountryId) -> EntityRef { EntityRef::Country(c) }
fn none() -> BTreeMap<String, f64> { BTreeMap::new() }
fn quiet(d: &Arc<GameData>) -> Engine {
    let (systems, _) = ni_server::chosen(&["economy".to_string()]).unwrap();
    Engine::new(d.clone(), systems, Box::new(Idle), 3, "en")
}
fn meta(c: CountryId, born: u64) -> Meta { serde_json::from_value(json!({"born": born, "name": "trial", "mode": "play", "lang": "en", "players": [{"id": 0, "name": "me", "country": c, "turn_months": 1, "ready": false, "online": true, "interrupt": 60.0}]})).unwrap() }
fn reign(d: &Arc<GameData>, iso: &str, born: u64) -> Game {
    let mut e = quiet(d);
    let c = d.find_country(iso).unwrap();
    e.world.country_mut(c).controller = Controller::Player { player: 0 };
    let t = Tally::begin(&e, Some(c));
    Game { engine: e, meta: Meta { tally: Some(t), ..meta(c, born) } }
}
fn take(g: &mut Game, extra: &BTreeMap<String, f64>) {
    let (mut t, c) = (g.meta.tally.take().unwrap(), g.meta.players[0].country);
    t.absorb(&g.engine, c, extra, Some(1_000));
    g.meta.tally = Some(t);
}
fn count(g: &Game, k: &str) -> f64 { g.meta.tally.as_ref().unwrap().get(k) }

#[test]
fn events_and_orders_are_counted_once_and_ministers_apart() {
    let d = data();
    let mut g = reign(&d, "POL", 1);
    let (c, x) = (d.find_country("POL").unwrap(), d.find_country("DEU").unwrap());
    g.meta.tally.as_mut().unwrap().party = Some(0);
    let w = &mut g.engine.world;
    let home = || args! {"country" => me(c)};
    for k in ["politics.bill_government", "politics.law_passed", "politics.veto_overridden", "politics.law_vetoed", "politics.veto_accepted", "politics.decree", "politics.decree", "politics.court_struck", "crisis.plane.start", "crisis.plane.end.calm", "climate.start.flood"] { w.emit(Event::new(k, 1.0).country(c).args(home())); }
    let (cause, date) = (w.cause(None, "cause.law", args! {}, false), w.date);
    w.country_mut(c).politics.laws.push(Law { title: "Aid".into(), ops: vec![], date, cause, previous: vec![], decree: true, repealed: false });
    w.emit(Event::new("politics.court_struck", 1.0).country(c).cause(cause).args(home()));
    w.emit(Event::new("politics.decree", 1.0).country(x).args(args! {"country" => me(x)}));
    w.emit(Event::new("politics.election", 1.0).country(c).args(args! {"country" => me(c), "winner" => EntityRef::Party(c, 0)}));
    w.emit(Event::new("politics.election", 1.0).country(c).args(args! {"country" => me(c), "winner" => EntityRef::Party(c, 1)}));
    w.emit(Event::new("ultimatum", 1.0).country(c).country(x).args(args! {"from" => me(c), "to" => me(x)}));
    w.emit(Event::new("ultimatum", 1.0).country(x).country(c).args(args! {"from" => me(x), "to" => me(c)}));
    w.emit(Event::new("treaty_broken", 1.0).country(x).country(c).args(args! {"a" => me(x), "b" => me(c)}));
    let date = w.date;
    let b = &mut w.country_mut(c).politics.cabinet;
    let id = b.next;
    for (n, by) in ["holder", "leader"].into_iter().enumerate() { b.deeds.push(serde_json::from_value(json!({"id": id + n as u32, "date": date, "field": "law", "who": null, "action": "politics.decree", "params": {}, "key": "", "args": {}, "value": {}, "cost": Cost::default(), "by": by})).unwrap()); }
    b.next += 2;
    let order = |a: &str, p: Value| (date, Command::new(c, Source::Player, a, p));
    g.engine.log.extend([order("politics.decree", json!({"text": "No smoking in schools."})), order("politics.decree", json!({"text": " "})), order("cabinet.decide", json!({})), order("people.take_offer", json!({})), (date, Command::new(c, Source::Editor, "god.cure", json!({})))]);
    take(&mut g, &[("time".to_string(), 7200.0)].into());
    let expected = [("bills", 1.0), ("bills_passed", 2.0), ("vetoes_overridden", 1.0), ("bills_vetoed", 2.0), ("decrees", 2.0), ("laws_struck", 1.0), ("decrees_struck", 1.0), ("crises", 1.0), ("disasters", 1.0), ("elections_won", 1.0), ("elections_lost", 1.0), ("ultimatums_sent", 1.0), ("ultimatums_received", 1.0), ("treaties_betrayed", 1.0), ("treaties_broken", 0.0), ("own_words", 1.0), ("decided", 2.0), ("bribes_taken", 1.0), ("interventions", 1.0), ("time", 7200.0)];
    for _ in 0..2 {
        for (k, n) in expected { assert_eq!(count(&g, k), n, "{k}"); }
        take(&mut g, &none());
    }
    let row = |k: &str| tally::view(&g, &none())["sections"].as_array().unwrap().iter().flat_map(|s| s["rows"].as_array().unwrap().clone()).find(|r| r["id"] == k).unwrap();
    assert_eq!((row("decrees")["by_hand"].as_f64(), row("decrees")["by_ministers"].as_f64()), (Some(1.0), Some(1.0)));
    assert_eq!(row("time")["value"], 2.0);
    let card = ni_server::cards::card(&g, Viewer { country: Some(c), omniscient: false }, &json!({"topic": "tally.decrees"})).unwrap();
    assert_eq!((card["value"]["now"].as_f64(), card["parts"].as_array().unwrap().len()), (Some(2.0), 2));
    let back: Meta = serde_json::from_value(json!(g.meta)).unwrap();
    assert_eq!(json!(back.tally), json!(g.meta.tally));
}

#[test]
fn a_war_is_counted_with_its_dead_and_its_end() {
    let d = data();
    let mut g = reign(&d, "POL", 1);
    let (c, x) = (d.find_country("POL").unwrap(), d.find_country("DEU").unwrap());
    for (terms, winner, key) in [("capitulation", c, "wars_won"), ("cession", x, "wars_lost"), ("white", c, "wars_settled")] {
        let w = &mut g.engine.world;
        let (since, cause) = (w.date, w.cause(Some(c), "cause.war", args! {}, false));
        w.wars.push(War { name: String::new(), attackers: vec![c], defenders: vec![x], since, until: None, goal: "conquest".into(), targets: vec![], score: 0.0, exhaustion: [0.0; 2], losses: [0.0; 2], civilian: 0.0, cause, front: vec![], outcome: None, ask: None });
        w.emit(Event::new("war_declared", 1.0).country(c).country(x).args(args! {"from" => me(c), "to" => me(x)}));
        let n = g.engine.world.wars.len() - 1;
        g.engine.world.wars[n].losses = [1500.0, 2500.0];
        take(&mut g, &none());
        let w = &mut g.engine.world;
        w.wars[n].until = Some(w.date);
        w.wars[n].outcome = Some(terms.into());
        let cause = w.cause(Some(winner), "cause.peace", args! {"a" => me(c), "b" => me(x)}, false);
        w.emit(Event::new("peace", 1.0).country(c).country(x).cause(cause).args(args! {"a" => me(c), "b" => me(x), "terms" => format!("#peace.{terms}")}));
        take(&mut g, &none());
        assert_eq!(count(&g, key), 1.0, "{key}");
    }
    assert_eq!((count(&g, "wars_begun"), count(&g, "dead_ours"), count(&g, "dead_theirs")), (3.0, 4500.0, 7500.0));
}

#[test]
fn months_give_records_and_a_line_of_bounded_length() {
    let d = data();
    let mut g = reign(&d, "POL", 1);
    let c = d.find_country("POL").unwrap();
    for (a, y) in [(0.40, 0.02), (0.62, -0.03), (0.21, 0.01), (0.33, 0.02)] {
        let w = &mut g.engine.world;
        let h = &mut w.country_mut(c).history;
        h.get_mut("approval").unwrap().push(a);
        h.get_mut("growth").unwrap().push(y);
        w.date = w.date.plus(1);
    }
    take(&mut g, &none());
    let t = g.meta.tally.clone().unwrap();
    let start = g.engine.world.settings.start;
    let near = |k: &str, value: f64, months: i32| { let p: Peak = t.peaks[k]; assert!((p.value - value).abs() < 1e-6 && p.date == start.plus(months), "{k} {p:?}"); };
    near("highest_approval", 0.62, 2);
    near("lowest_approval", 0.21, 3);
    near("deepest_slump", -0.03, 2);
    near("longest_boom", 2.0, 4);
    near("longest_rule", 4.0, 4);
    assert_eq!((t.get("ruled"), tally::series(&g, &t)["lines"]["approval"].as_array().unwrap().len()), (4.0, 5));
    let long = tally::packed(start, &[("approval", vec![0.5; 1500])]);
    assert_eq!((long["version"].as_u64(), long["step"].as_u64(), long["lines"]["approval"].as_array().unwrap().len()), (Some(1), Some(3), 500));
}

#[test]
fn two_games_add_up_and_a_branch_replaces_its_own_entry() {
    let (d, at) = (data(), dir("two"));
    let (mut a, mut b) = (reign(&d, "POL", 1), reign(&d, "DEU", 2));
    for (g, n) in [(&mut a, 3), (&mut b, 5)] {
        let c = g.meta.players[0].country.unwrap();
        for _ in 0..n {
            g.engine.world.emit(Event::new("politics.decree", 1.0).country(c).args(args! {"country" => me(c)}));
            for k in ["approval", "growth"] { g.engine.world.country_mut(c).history.get_mut(k).unwrap().push(0.1 * n as f32); }
        }
        take(g, &none());
        annals::keep(&at, g, 1.0).unwrap();
    }
    let value = |x: &Value, k: &str| x["sections"].as_array().unwrap().iter().flat_map(|s| s["rows"].as_array().unwrap().clone()).find(|r| r["id"] == k).unwrap()["value"].as_f64().unwrap();
    let all = annals::view(&annals::read(&at), &d, "pl");
    assert_eq!((value(&all, "decrees"), value(&all, "led"), value(&all, "states"), value(&all, "turns")), (8.0, 2.0, 2.0, 2.0));
    let rule = |x: &Value| x["records"].as_array().unwrap().iter().find(|r| r["id"] == "longest_rule").unwrap().clone();
    assert_eq!((rule(&all)["value"].as_f64(), rule(&all)["game"].clone()), (Some(5.0), json!(annals::key(&b))));
    let mut branch = reign(&d, "DEU", 2);
    for k in ["approval", "growth"] { let c = branch.meta.players[0].country.unwrap(); branch.engine.world.country_mut(c).history.get_mut(k).unwrap().push(0.2); }
    take(&mut branch, &none());
    annals::keep(&at, &branch, 1.0).unwrap();
    let all = annals::view(&annals::read(&at), &d, "en");
    assert_eq!((value(&all, "decrees"), value(&all, "led"), value(&all, "turns"), all["games"].as_array().unwrap().len()), (3.0, 2.0, 3.0, 2));
    assert_eq!(rule(&all)["game"], json!(annals::key(&a)));
    std::fs::remove_dir_all(&at).ok();
}

#[test]
fn a_damaged_or_foreign_file_is_set_aside_and_a_new_one_begins() {
    let at = dir("damaged");
    std::fs::create_dir_all(&at).unwrap();
    for raw in ["{\"version\": 1, \"games\": {", "{\"version\": 99}"] {
        std::fs::write(at.join("record.json"), raw).unwrap();
        annals::change(&at, |x| x.turns += 1.0).unwrap();
        let x = annals::read(&at);
        assert_eq!(x.turns, 1.0);
        assert_eq!(std::fs::read_to_string(at.join(x.aside.unwrap())).unwrap(), raw);
    }
    std::fs::remove_dir_all(&at).ok();
}
