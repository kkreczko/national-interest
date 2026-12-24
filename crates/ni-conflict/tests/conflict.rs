use ni_conflict::{ConflictSystem, border, ends, facts, fight, onset};
use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn systems() -> Vec<Box<dyn System>> { vec![Box::new(ni_nations::NationsSystem), Box::new(ni_military::MilitarySystem), Box::new(ConflictSystem)] }
fn world(seed: u64) -> Engine { Engine::new(data(), systems(), Box::new(Idle), seed, "en") }
fn id(w: &World, iso: &str) -> CountryId { w.countries.iter().find(|c| c.iso3 == iso).unwrap().id }

#[test]
fn the_world_starts_with_the_conflicts_of_its_year() {
    let e = world(1);
    let w = &e.world;
    let live = w.conflict.movements.iter().filter(|m| m.alive()).count();
    assert!((30..90).contains(&live), "{live} movements at the start");
    for m in w.conflict.movements.iter().filter(|m| m.alive()) {
        assert!(!m.bases.is_empty() && m.bases.iter().all(|b| w.owner(b.region) == m.home), "{} has no ground", m.name);
        assert!(m.leader.is_some_and(|p| w.person(p).active()), "{} has no leader", m.name);
        assert!(m.name.contains('|') || !m.name.is_empty());
    }
}

#[test]
fn weak_and_divided_states_are_more_at_risk_than_strong_ones() {
    let e = world(1);
    let near = facts::neighbours(&e.world);
    let f = facts::learn(&e.world, &e.data, &near);
    let b = ni_conflict::book::book(&e.data);
    let risk = |iso: &str| onset::terms(&f[id(&e.world, iso).i()], b.odds(0)).iter().map(|x| x.1).sum::<f64>();
    for (weak, strong) in [("COD", "DEU"), ("MMR", "JPN"), ("ETH", "POL"), ("NGA", "CAN")] { assert!(risk(weak) > risk(strong) + 1.0, "{weak} {} against {strong} {}", risk(weak), risk(strong)); }
}

#[test]
fn an_accord_needs_a_government_that_offers_something() {
    let e = world(1);
    let w = &e.world;
    let mut better = 0;
    let mut all = 0;
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.band == Band::Separatist && m.phase.armed()) {
        all += 1;
        if ends::willing(w, m, "autonomy") > ends::willing(w, m, "ceasefire") - 0.5 && ends::willing(w, m, "independence") > ends::willing(w, m, "autonomy") { better += 1; }
    }
    assert!(all > 0 && better == all, "{better} of {all}");
}

#[test]
fn help_from_abroad_strengthens_and_an_end_of_it_shows() {
    let run = |help: bool| {
        let mut e = world(3);
        let i = e.world.conflict.movements.iter().position(|m| m.alive() && m.band != Band::Cartel && m.phase.armed() && m.backing.iter().all(|b| b.state)).unwrap();
        let home = e.world.conflict.movements[i].home;
        let backer = e.world.country_ids().find(|c| *c != home && e.world.country(*c).iso3 == "RUS").unwrap();
        if help { e.world.conflict.movements[i].backing.push(Backing { country: backer, money: 60.0, arms: 60.0, training: true, since: e.world.date, ..Default::default() }); }
        let key = e.world.conflict.movements[i].id;
        for _ in 0..18 { e.step_month(&[]); }
        let m = e.world.conflict.get(key).unwrap();
        (m.fighters, m.arms, m.held)
    };
    let (with, without) = (run(true), run(false));
    assert!(with.1 > without.1 && with.0 >= without.0 * 0.98, "{with:?} against {without:?}");
}

#[test]
fn a_border_incident_costs_lives_and_opens_a_crisis() {
    let mut e = world(1);
    let i = e.world.conflict.disputes.iter().position(|q| q.kind == "land" && e.world.country(q.by).alive()).unwrap();
    let (a, b) = (e.world.conflict.disputes[i].by, e.world.conflict.disputes[i].holder);
    let score = e.world.diplomacy.score(a, b);
    let mut rng = Rng::derive(1, 0, "test", 0);
    border::incident(&mut e.world, i, 3.0, None, &mut rng);
    let q = &e.world.conflict.disputes[i];
    assert!(q.clashes == 1 && q.dead >= 1.0 && q.crisis.is_some(), "{q:?}");
    assert!(e.world.diplomacy.score(a, b) < score);
}

#[test]
fn the_same_seed_gives_the_same_wars() {
    let run = || { let mut e = world(5); for _ in 0..12 { e.step_month(&[]); } serde_json::to_string(&e.world.conflict).unwrap() };
    assert_eq!(run(), run());
    let _ = fight::WAR;
}

fn act(e: &mut Engine, who: CountryId, action: &str, p: Value) -> Result<Outcome, String> {
    e.world.country_mut(who).politics.capital = 100.0;
    e.world.country_mut(who).services.points = 40.0;
    e.execute(Command::new(who, Source::Editor, &format!("conflict.{action}"), p))
}

#[test]
fn every_key_has_text_in_both_languages() {
    let d = data();
    let mut bad = vec![];
    let mut need = |k: String| for l in ["pl", "en"] { if !d.texts()[l].contains_key(&k) { bad.push(format!("{l} {k}")); } };
    for a in ConflictSystem.actions() { need(format!("action.{}", a.id)); need(format!("action.{}.desc", a.id)); need(format!("result.{}", a.id)); need(format!("cause.conflict.act.{}", a.id.trim_start_matches("conflict."))); }
    for b in Band::ALL { need(format!("conflict.band.{}", b.id())); }
    for c in Course::ALL { need(format!("conflict.phase.{}", c.id())); }
    for x in End::ALL { need(format!("conflict.end.{}", x.id())); }
    for t in ends::TERMS { need(format!("conflict.terms.{t}")); }
    for f in ["act", "ends", "fight", "abroad", "border", "mind", "onset", "facts", "start"] {
        let s = std::fs::read_to_string(format!("{}/src/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for k in s.split('"').skip(1).step_by(2) {
            if ["why.conflict.", "warn.conflict.", "cause.conflict."].iter().any(|p| k.starts_with(p)) && !k.ends_with('.') && !k.contains('{') { need(k.into()); }
            if s.contains(&format!("Event::new(\"{k}\"")) || s.contains(&format!("&m, \"{k}\"")) || s.contains(&format!("tell(\"{k}\"")) { need(format!("event.{k}.title")); need(format!("event.{k}.body")); }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_tools_of_a_government_do_what_they_say() {
    let mut e = world(2);
    let pak = id(&e.world, "PAK");
    act(&mut e, pak, "strategy", json!({"approach": "force", "effort": 0.5})).unwrap();
    assert_eq!(e.world.conflict.stances[&pak].approach, Strategy::Force);
    act(&mut e, pak, "militia", json!({"level": 0.4})).unwrap();
    act(&mut e, pak, "amnesty", json!({"months": 12})).unwrap();
    act(&mut e, pak, "hire", json!({"men": 1000})).unwrap();
    for _ in 0..12 { e.step_month(&[]); }
    let own = |b: Band| e.world.conflict.movements.iter().find(|m| m.alive() && m.home == pak && m.band == b && m.foe.is_none());
    assert!(own(Band::Militia).unwrap().fighters > 1000.0 && own(Band::Mercenary).is_some());
    let rebel = e.world.conflict.of(pak).find(|m| m.band == Band::Separatist).unwrap().id;
    let ind = id(&e.world, "IND");
    e.world.country_mut(ind).services.intel[pak.i()] = 0.9;
    act(&mut e, ind, "back", json!({"movement": rebel, "money": 20, "arms": 20, "training": true, "haven": true})).unwrap();
    assert!(e.world.conflict.get(rebel).unwrap().backing.iter().any(|b| b.country == ind && !b.state));
    assert!(act(&mut e, ind, "offer", json!({"movement": rebel, "terms": "ceasefire"})).is_err());
    act(&mut e, ind, "cut", json!({"movement": rebel})).unwrap();
    assert!(!e.world.conflict.get(rebel).unwrap().backing.iter().any(|b| b.country == ind));
    act(&mut e, ind, "clash", json!({"country": "PAK", "scale": "strike"})).unwrap();
    assert!(e.world.conflict.disputes.iter().any(|q| q.clashes > 0 && q.crisis.is_some()));
}

#[test]
fn a_movement_that_holds_its_land_can_become_a_state() {
    let mut e = world(4);
    let i = (0..e.world.conflict.movements.len()).find(|i| { let m = &e.world.conflict.movements[*i]; let c = e.world.country(m.home); m.alive() && m.band == Band::Separatist && m.phase.armed() && m.bases.len() < c.regions.len() && m.bases.iter().all(|b| b.region != c.capital) }).unwrap();
    let (key, home, places) = { let m = &e.world.conflict.movements[i]; (m.id, m.home, m.bases.iter().map(|b| b.region).collect::<Vec<_>>()) };
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    ends::agree(&mut e.world, i, "independence", cause);
    for _ in 0..3 { e.step_month(&[]); }
    let owner = e.world.owner(places[0]);
    assert_ne!(owner, home);
    assert_eq!(e.world.conflict.get(key).unwrap().country, Some(owner));
    e.check().unwrap();
}

#[test]
fn a_saved_world_keeps_its_wars() {
    let mut e = world(6);
    for _ in 0..3 { e.step_month(&[]); }
    let bytes = e.save().unwrap();
    let back = Engine::load(data(), systems(), Box::new(Idle), &bytes).unwrap();
    assert_eq!(serde_json::to_string(&e.world.conflict).unwrap(), serde_json::to_string(&back.world.conflict).unwrap());
}
