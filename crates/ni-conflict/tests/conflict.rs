use ni_conflict::{ConflictSystem, border, ends, facts, god, onset, rules::rules};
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
        assert!(!m.name.is_empty() && w.conflict.movements.iter().filter(|x| x.name == m.name).count() == 1, "{} is not a name of its own", m.name);
        assert!(!m.name.split('|').any(|x| x.rsplit(' ').next().is_some_and(|k| k.parse::<u32>().is_ok())), "{} ends with a serial number", m.name);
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
fn a_war_next_door_counts_only_when_it_changes() {
    let mut e = world(1);
    let (mex, usa) = (id(&e.world, "MEX"), id(&e.world, "USA"));
    let near = facts::neighbours(&e.world);
    let term = |e: &Engine, c: CountryId| facts::learn(&e.world, &e.data, &near)[c.i()].shocks.iter().find(|x| x.0 == "why.conflict.neighbour").unwrap().1;
    let why = |e: &Engine| e.query(Viewer { country: Some(usa), omniscient: false }, "conflict.country", &json!({})).unwrap()["risk"]["why"].to_string();
    assert!(e.world.conflict.intensity(mex) > 25.0, "no fighting in Mexico");
    for c in e.world.country_ids() { assert!(term(&e, c).abs() < 1e-9, "{} starts with {}", e.world.country(c).iso3, term(&e, c)); }
    let armed = |e: &mut Engine, k: f64| for m in e.world.conflict.movements.iter_mut().filter(|m| m.home == mex && m.phase.armed()) { m.recent = m.recent.map(|v| v * k); };
    armed(&mut e, 5.0);
    assert!(term(&e, usa) > 0.05 && why(&e).contains("war next door"), "{} {}", term(&e, usa), why(&e));
    armed(&mut e, 0.02);
    assert!(term(&e, usa) < -0.05 && why(&e).contains("calmer next door than at the start") && !why(&e).contains("war next door"), "{} {}", term(&e, usa), why(&e));
}

#[test]
fn an_accord_needs_a_government_that_offers_something() {
    let e = world(1);
    let w = &e.world;
    let mut better = 0;
    let mut all = 0;
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.band == Band::Separatist && m.phase.armed()) {
        all += 1;
        if ends::willing(rules(&e.data), w, m, "autonomy") > ends::willing(rules(&e.data), w, m, "ceasefire") - 0.5 && ends::willing(rules(&e.data), w, m, "independence") > ends::willing(rules(&e.data), w, m, "autonomy") { better += 1; }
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
    border::incident(rules(&data()), &mut e.world, home_rules(&data()), i, 3.0, None, &mut rng);
    let q = &e.world.conflict.disputes[i];
    assert!(q.clashes == 1 && q.dead >= 1.0 && q.crisis.is_some(), "{q:?}");
    assert!(e.world.diplomacy.score(a, b) < score);
}

#[test]
fn the_same_seed_gives_the_same_wars() {
    let run = || { let mut e = world(5); for _ in 0..12 { e.step_month(&[]); } serde_json::to_string(&e.world.conflict).unwrap() };
    assert_eq!(run(), run());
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
    for a in ConflictSystem.actions(&data()) { need(format!("action.{}", a.id)); need(format!("action.{}.desc", a.id)); need(format!("result.{}", a.id)); need(format!("cause.conflict.act.{}", a.id.trim_start_matches("conflict."))); }
    for b in Band::ALL { need(format!("conflict.band.{}", b.id())); }
    for c in Course::ALL { need(format!("conflict.phase.{}", c.id())); }
    for x in End::ALL { need(format!("conflict.end.{}", x.id())); }
    for t in ends::TERMS { need(format!("conflict.terms.{t}")); }
    for f in ["act", "ends", "fight", "abroad", "border", "mind", "onset", "facts", "start", "view"] {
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
    ends::agree(rules(&data()), &mut e.world, i, "independence", cause);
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

#[test]
fn an_observer_can_raise_support_and_end_a_movement() {
    let (d, sys) = (data(), systems());
    let mut e = world(4);
    let (pl, ru, us) = (id(&e.world, "POL"), id(&e.world, "RUS"), id(&e.world, "USA"));
    let r = e.world.country(pl).regions.iter().find(|r| r.id != e.world.country(pl).capital).unwrap().id;
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    let ctx = |e: &Engine| Ctx { data: &d, seed: 4, tick: e.tick(), systems: &sys };
    let c = ctx(&e);
    let m = god::raise(&mut e.world, &c, Band::Insurgency, &[r], 4000.0, Some(ru), cause).unwrap();
    assert!(god::raise(&mut e.world, &c, Band::Mercenary, &[r], 4000.0, None, cause).is_err());
    assert!(god::support(&mut e.world, &c, m, pl, god::Help::State { men: 100.0 }, cause).is_err());
    god::support(&mut e.world, &c, m, us, god::Help::State { men: 3000.0 }, cause).unwrap();
    assert_eq!(e.world.conflict.get(m).unwrap().backing.len(), 2);
    for _ in 0..6 { e.step_month(&[]); }
    let x = e.world.conflict.get(m).unwrap();
    assert!(x.alive() && x.fighters > 1500.0 && x.killed() > 0.0, "{} fighters, {} dead", x.fighters, x.killed());
    god::support(&mut e.world, &c, m, ru, god::Help::Nothing, cause).unwrap();
    assert!(e.world.conflict.get(m).unwrap().backing.iter().all(|b| b.country != ru));
    let c = ctx(&e);
    god::stop(&mut e.world, &c, m, "defeat", cause).unwrap();
    assert!(!e.world.conflict.get(m).unwrap().alive());
    assert!(god::stop(&mut e.world, &c, m, "defeat", cause).is_err());
    for (iso, months, outcome) in [("ITA", 12, "victory"), ("ESP", 3, "power_sharing"), ("CAN", 3, "ceasefire")] {
        let c = ctx(&e);
        let state = id(&e.world, iso);
        let m = god::civil_war(&mut e.world, &c, state, 0.3, None, cause).unwrap();
        for _ in 0..months { e.step_month(&[]); }
        let x = e.world.conflict.get(m).unwrap();
        assert!(x.held > 0.1 && x.phase.armed(), "{iso}: {:?} holds {}, {} dead", x.phase, x.held, x.killed());
        let c = ctx(&e);
        assert!(god::pacify(&mut e.world, &c, state, outcome, cause) >= 1);
        assert!(!e.world.conflict.get(m).unwrap().phase.armed(), "{iso} still fights after {outcome}");
        e.step_month(&[]);
    }
}

#[test]
fn a_war_begun_and_ended_by_hand_stays_ended() {
    let (d, sys) = (data(), systems());
    let mut e = Engine::new(data(), systems(), Box::new(ni_nations::Strategist), 5, "en");
    let (a, b) = (id(&e.world, "AZE"), id(&e.world, "ARM"));
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    let c = Ctx { data: &d, seed: 5, tick: e.tick(), systems: &sys };
    ni_nations::war::declare(&mut e.world, &c, a, b, "punish", vec![], cause);
    let open = |e: &Engine| e.world.wars.iter().filter(|x| x.until.is_none() && x.attackers.contains(&a) && x.defenders.contains(&b)).count();
    assert_eq!(open(&e), 1);
    e.step_month(&[]);
    let i = e.world.wars.iter().rposition(|x| x.attackers.contains(&a) && x.defenders.contains(&b)).unwrap();
    ni_nations::god::end(&mut e.world, &d, i, "status_quo", a);
    assert_eq!(open(&e), 0);
    for _ in 0..18 { e.step_month(&[]); }
    assert_eq!(open(&e), 0, "the war began again");
}

#[test]
fn a_conflict_that_only_died_down_comes_back_more_often_than_a_lost_one() {
    let back = |end: End| {
        let mut e = world(21);
        let today = e.world.date;
        let ids: Vec<u32> = e.world.conflict.movements.iter_mut().filter(|m| m.alive() && m.band.rebel() && m.opened.is_some()).map(|m| { (m.phase, m.end, m.ended, m.peak) = (Course::Over, Some(end), Some(today), 3000.0); m.id }).collect();
        for _ in 0..60 { e.step_month(&[]); }
        let n = ids.iter().filter(|i| e.world.conflict.get(**i).is_some_and(|m| m.founded < m.since && m.since > today)).count();
        n as f64 / ids.len() as f64
    };
    let (faded, beaten) = (back(End::Fading), back(End::Defeat));
    println!("back within five years: {faded:.2} after dying down, {beaten:.2} after a defeat");
    assert!((0.3..0.9).contains(&faded) && beaten < 0.35 && faded > 1.5 * beaten);
}

#[test]
fn rebels_who_fall_in_battle_are_beaten_and_those_who_go_home_fade() {
    let last = |beaten: f64| {
        let mut e = world(22);
        let i = e.world.conflict.movements.iter().position(|m| m.alive() && m.band.rebel() && m.opened.is_some() && m.home == id(&e.world, "NGA")).unwrap();
        let m = &mut e.world.conflict.movements[i];
        (m.fighters, m.beaten, m.held, m.odds) = (30.0, beaten, 0.0, 9.0);
        let k = m.id;
        e.step_month(&[]);
        e.world.conflict.get(k).unwrap().end
    };
    assert_eq!((last(0.8), last(0.05)), (Some(End::Defeat), Some(End::Fading)));
}

#[test]
fn a_movement_begins_only_where_its_cause_lives() {
    let d = data();
    let e = world(4);
    let w = &e.world;
    let f = facts::learn(w, &d, &facts::neighbours(w));
    let seats = |iso: &str, k: usize| { let c = id(w, iso); onset::paces(w, &d, &f[c.i()], c, k).into_iter().filter(|x| x.1 > 0.0).map(|x| d.regions[x.0.i()].id.clone()).collect::<Vec<_>>() };
    assert_eq!(seats("ESP", 1), ["ESP-CT", "ESP-GA", "ESP-PV"]);
    for iso in ["AUT", "SWE", "JPN"] { assert!(seats(iso, 0).is_empty(), "{iso}: {:?}", seats(iso, 0)); }
    assert!(seats("AUT", 1).is_empty() && seats("SWE", 1).is_empty());
    for (iso, k) in [("MMR", 0), ("IRN", 0), ("NGA", 1), ("MKD", 1), ("CHN", 1)] { assert!(!seats(iso, k).is_empty(), "{iso}"); }
}

#[test]
fn troops_come_to_a_government_that_loses_ground_and_asks() {
    let (d, sys) = (data(), systems());
    let mut e = world(3);
    let (host, near, far) = (id(&e.world, "MLI"), id(&e.world, "DZA"), id(&e.world, "KOR"));
    let i = e.world.conflict.movements.iter().position(|m| m.alive() && m.against() == host && m.band.rebel() && m.phase.armed()).unwrap();
    for a in [near, far] { for (x, y) in [(a, host), (host, a)] { e.world.diplomacy.add_score(x, y, 200.0); } }
    for x in [near, far] { let c = e.world.country_mut(x); (c.econ.x.funding, c.econ.m.debt) = (1.0, 0.0); }
    let mut offers = |odds: f64, who: CountryId| {
        let m = &mut e.world.conflict.movements[i];
        (m.odds, m.held) = (odds, 0.2);
        let key = m.id;
        let x = Ctx { data: &d, seed: 3, tick: e.tick(), systems: &sys };
        let list = ConflictSystem.candidates(&e.world, &x, who);
        list.iter().any(|c| c.key == "option.conflict.intervene" && c.params["movement"] == json!(key))
    };
    println!("neighbour to a losing host {}, to a winning one {}; a distant friend with no stake {}", offers(0.4, near), offers(3.0, near), offers(0.4, far));
    assert!(offers(0.4, near) && !offers(3.0, near) && !offers(0.4, far));
}
