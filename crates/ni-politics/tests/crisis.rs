use ni_core::prelude::*;
use ni_people::PeopleSystem;
use ni_politics::{PoliticsSystem, crisis::{CrisisSystem, book, play}};
use std::{collections::BTreeSet, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone() }
fn systems() -> Vec<Box<dyn System>> { vec![Box::new(PoliticsSystem), Box::new(PeopleSystem), Box::new(CrisisSystem)] }
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), systems(), Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn play_as(e: &mut Engine, c: CountryId) { let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; w.services.points = 100.0; }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.world.country_mut(c).politics.capital = 100.0; e.world.country_mut(c).services.points = 100.0; e.execute(Command::new(c, Source::Player, action, params.clone())).unwrap_or_else(|x| panic!("{action} {params}: {x}")) }
fn choose(e: &mut Engine, c: CountryId, option: &str) -> Outcome { act(e, c, "crisis.choose", json!({"option": option})) }
fn open(e: &Engine, c: CountryId) -> Option<&Crisis> { e.world.country(c).politics.crisis.open.as_ref() }
fn stop(e: &mut Engine, c: CountryId) { let b = &mut e.world.country_mut(c).politics.crisis; b.open = None; }
fn launch(e: &mut Engine, c: CountryId, kind: &str, foe: Option<CountryId>) {
    stop(e, c);
    let sys = systems();
    let d = data();
    let ctx = Ctx { data: &d, seed: e.world.seed, tick: 7, systems: &sys };
    play::begin(&mut e.world, &ctx, c, book::get(&d, kind).unwrap(), play::Spark { foe, stake: 0.6, ..Default::default() });
}
fn view(e: &Engine, c: CountryId) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "crisis.current", &json!({})).unwrap() }

#[test]
fn a_border_crisis_needs_a_quarrel() {
    let run = |hate: bool| {
        let mut e = engine(3);
        let c = id("POL");
        play_as(&mut e, c);
        for k in 0..8 {
            let near: Vec<CountryId> = ["BLR", "RUS", "UKR", "DEU", "CZE", "SVK", "LTU"].iter().map(|x| id(x)).collect();
            for x in near { let was = e.world.diplomacy.score(c, x); e.world.diplomacy.add_score(c, x, if hate && x == id("BLR") { -95.0 } else { 40.0 } - was); *e.world.diplomacy.threat_mut(c, x) = if hate && x == id("BLR") { 0.9 } else { 0.0 }; }
            if hate { e.world.country_mut(id("BLR")).military.mobilization = 1; }
            e.step_month(&[]);
            if open(&e, c).is_some_and(|x| x.kind == "border") { let x = open(&e, c).unwrap(); assert_eq!(x.foe, Some(id("BLR"))); assert!(x.region.is_some()); return Some(k); }
            stop(&mut e, c);
        }
        None
    };
    assert_eq!(run(false), None, "no hostility, no incident");
    assert!(run(true).is_some(), "a hostile, mobilised neighbour is a recipe for shooting");
}

#[test]
fn plots_become_a_played_night_for_the_player_only() {
    let run = |player: bool| {
        let mut e = engine(4);
        e.step_month(&[]);
        let c = id("TUR");
        if player { play_as(&mut e, c); }
        stop(&mut e, c);
        let since = e.world.date;
        e.world.country_mut(c).politics.plot = Some(Plot { since, strength: 1.6, exposure: 0.0, pillar: 0, members: vec![], foreign: None });
        e.step_month(&[]);
        (e, c)
    };
    let (ai, c) = run(false);
    assert!(open(&ai, c).is_none() && ai.world.country(c).politics.plot.is_none(), "the AI settles a coup at once");
    let (mut e, c) = run(true);
    assert_eq!(open(&e, c).map(|x| x.kind.clone()).as_deref(), Some("coup"));
    let start = e.world.events.iter().find(|x| x.key == "crisis.coup.start").expect("dispatch");
    assert!(start.importance >= 62.0, "a crisis interrupts the end of turn");
    let leader = e.world.country(c).politics.government.leader_name.clone();
    e.world.country_mut(c).politics.crisis.open.as_mut().unwrap().gauges.insert("edge".into(), 1.0);
    for x in ["phone", "amnesty"] { if open(&e, c).is_some_and(|q| book::get(&data(), &q.kind).unwrap().phase(&q.phase).unwrap().options.iter().any(|o| o.id == x)) { choose(&mut e, c, x); } }
    if open(&e, c).is_some() { act(&mut e, c, "crisis.delegate", json!({})); }
    let b = &e.world.country(c).politics.crisis;
    let end = b.past.last().unwrap().ending.clone();
    assert!(b.open.is_none());
    assert_eq!(end == "fallen", e.world.country(c).politics.government.leader_name != leader, "{end}: a lost coup changes who rules, a defeated one does not");
}

#[test]
fn every_crisis_can_end_in_different_ways_and_leaves_marks() {
    let d = data();
    let mut e = engine(5);
    e.step_month(&[]);
    let (c, foe) = (id("POL"), id("RUS"));
    let start = e.save().unwrap();
    for s in book::all(&d) {
        let mut ends = BTreeSet::new();
        let mut changed = 0;
        for path in 0..14u64 {
            let mut e = Engine::load(d.clone(), systems(), Box::new(Idle), &start).unwrap();
            e.world.seed = 100 + path;
            play_as(&mut e, c);
            let f = s.cast.values().any(|x| x == "foe").then_some(foe);
            launch(&mut e, c, &s.id, f);
            let before = (e.world.country(c).politics.legitimacy, e.world.diplomacy.score(c, foe), e.world.people.iter().map(|p| p.memories.len()).sum::<usize>());
            let mut rng = Rng::derive(path, 1, "test", 1);
            for _ in 0..25 {
                let Some(o) = open(&e, c) else { break };
                let _ = o;
                let v = view(&e, c);
                let free: Vec<String> = v["open"]["options"].as_array().unwrap().iter().filter(|x| x["blocked"].is_null()).map(|x| x["id"].as_str().unwrap().to_string()).collect();
                if free.is_empty() || path == 13 { act(&mut e, c, "crisis.wait", json!({"hours": 72.0})); } else { let i = rng.below(free.len()); choose(&mut e, c, &free[i]); }
            }
            assert!(open(&e, c).is_none(), "{} never ends", s.id);
            let p = &e.world.country(c).politics;
            let last = p.crisis.past.last().unwrap();
            ends.insert(last.ending.clone());
            assert!(e.world.events.iter().any(|x| x.key == format!("crisis.{}.end.{}", s.id, last.ending)));
            assert!(e.world.people.iter().map(|p| p.memories.len()).sum::<usize>() > before.2, "{}: the people involved remember", s.id);
            if (p.legitimacy - before.0).abs() > 1e-4 || (e.world.diplomacy.score(c, foe) - before.1).abs() > 0.5 || e.world.impacts.len() > 0 { changed += 1; }
            let v = view(&e, c);
            assert!(v["open"].is_null() && v["last"]["ending"]["text"].as_str().is_some_and(|t| t.len() > 20 && !t.contains('{')), "{}: {}", s.id, v["last"]["ending"]);
            assert!(!v.to_string().contains("crisis.") && !v.to_string().contains("event."), "{}: missing text", s.id);
            e.check().unwrap();
        }
        println!("{}: {ends:?}", s.id);
        assert!(ends.len() >= 3, "{}: {ends:?}", s.id);
        assert!(changed >= 10, "{}: {changed}", s.id);
    }
}

#[test]
fn talk_bluff_and_waiting_move_the_clock_and_the_gauges() {
    let mut e = engine(6);
    e.step_month(&[]);
    let (c, foe) = (id("POL"), id("RUS"));
    play_as(&mut e, c);
    launch(&mut e, c, "border", Some(foe));
    let v = view(&e, c);
    let o = &v["open"];
    assert!(o["advice"].as_array().unwrap().len() >= 2 && o["advice"][0]["text"].as_str().unwrap().len() > 10);
    assert!(o["options"].as_array().unwrap().len() >= 3);
    let g = |e: &Engine, k: &str| open(e, c).unwrap().gauges[k];
    let (h, trust) = (open(&e, c).unwrap().hour, g(&e, "trust"));
    let out = act(&mut e, c, "crisis.talk", json!({"role": "foe_chief", "topic": "offer"}));
    assert!(out.data["reply"].as_str().unwrap().len() > 5, "a canned answer without a language model");
    assert!(g(&e, "trust") > trust && open(&e, c).unwrap().hour > h);
    let chief = open(&e, c).unwrap().cast["foe_chief"];
    assert!(e.world.person(chief).memories.iter().any(|m| m.key == "memory.crisis_talk"));
    assert!(e.execute(Command::new(c, Source::Player, "crisis.talk", json!({"role": "foe_chief", "topic": "offer"}))).is_err());
    let edge = g(&e, "edge");
    act(&mut e, c, "crisis.bluff", json!({}));
    assert!((g(&e, "edge") - edge).abs() > 0.05);
    act(&mut e, c, "crisis.channel", json!({}));
    assert!(open(&e, c).unwrap().channel);
    let n = open(&e, c).unwrap().feed.len();
    act(&mut e, c, "crisis.wait", json!({"hours": 6.0}));
    assert!(open(&e, c).is_none_or(|x| x.feed.len() > n), "dispatches keep coming in");
}

#[test]
fn a_poorly_informed_staff_sees_wide_odds() {
    let mut e = engine(7);
    e.step_month(&[]);
    let c = id("POL");
    play_as(&mut e, c);
    launch(&mut e, c, "hostages", None);
    let mut width = |x: f64| { e.world.country_mut(c).politics.crisis.open.as_mut().unwrap().gauges.insert("intel".into(), x); let v = view(&e, c); let o = &v["open"]["options"][0]; o["high"].as_f64().unwrap() - o["low"].as_f64().unwrap() };
    assert!(width(0.1) > width(0.95) + 0.15);
}

#[test]
fn saving_in_the_middle_changes_nothing() {
    let run = |save: bool| {
        let mut e = engine(8);
        e.step_month(&[]);
        let c = id("FRA");
        play_as(&mut e, c);
        launch(&mut e, c, "strike", None);
        choose(&mut e, c, "table");
        if save { let s = e.save().unwrap(); e = Engine::load(data(), systems(), Box::new(Idle), &s).unwrap(); assert!(open(&e, c).is_some()); }
        act(&mut e, c, "crisis.wait", json!({"hours": 10.0}));
        choose(&mut e, c, "accord");
        for _ in 0..3 { e.step_month(&[]); }
        assert!(open(&e, c).is_none_or(|x| x.since == e.world.date.plus(-1)), "the end of turn closes the crisis");
        e.fingerprint()
    };
    assert_eq!(run(true), run(false));
    assert_eq!(run(false), run(false));
}

#[test]
fn the_world_settles_its_own_crises() {
    let mut e = engine(9);
    for _ in 0..24 { e.step_month(&[]); assert!(e.world.countries.iter().all(|c| c.politics.crisis.open.is_none())); }
    let mut n: std::collections::BTreeMap<String, usize> = Default::default();
    for p in e.world.countries.iter().flat_map(|c| &c.politics.crisis.past) { *n.entry(format!("{}/{}", p.kind, p.ending)).or_default() += 1; }
    println!("{n:?}");
    assert!(n.values().sum::<usize>() > 0 && e.world.events.iter().any(|x| x.key.starts_with("crisis.") && x.key.contains(".end.")));
}

#[test]
fn outsiders_are_named_after_the_country() {
    let mut e = engine(9);
    e.step_month(&[]);
    for (iso, culture) in [("GBR", "english"), ("POL", "polish")] {
        let given = data().extra(&format!("people/names/{culture}.json")).expect("names");
        let last: Vec<String> = given["last"].as_array().unwrap().iter().filter_map(Value::as_str).map(|x| x.split('|').next().unwrap().split('/').next().unwrap().to_string()).collect();
        let c = id(iso);
        play_as(&mut e, c);
        let mut seen = 0;
        for s in book::all(&data()) {
            launch(&mut e, c, &s.id, Some(id("RUS")));
            for (role, name) in open(&e, c).into_iter().flat_map(|o| o.made.clone()) {
                if name.starts_with('#') { continue; }
                assert!(last.iter().any(|l| name.ends_with(l.as_str())), "{iso} {} {role}: {name}", s.id);
                seen += 1;
            }
        }
        assert!(seen > 0, "{iso}: nobody was invented");
    }
}
