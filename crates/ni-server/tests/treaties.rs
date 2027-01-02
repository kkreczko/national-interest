use ni_core::prelude::*;
use ni_nations::deals;
use std::{path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn free(e: &Engine) -> bool { e.world.diplomacy.treaty(id("USA"), id("TWN"), TreatyKind::FreeTrade) }
fn told(e: &Engine, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key && x.countries.contains(&id("TWN")) && x.countries.contains(&id("USA"))).count() }
fn set(e: &mut Engine, k: &str, policy: &str, v: f64) { let p = data().policy(policy); e.world.country_mut(id(k)).policies[p.i()] = v; }
fn agree(e: &mut Engine) { deals::open(&mut e.world, &data(), id("USA"), id("TWN"), TreatyKind::FreeTrade, false); }

#[test]
fn a_trade_treaty_needs_talks_and_the_assent_of_both_legislatures() {
    let (us, tw) = (id("USA"), id("TWN"));
    let mut e = ni_server::new_engine(data(), 3, "en");
    let ask = |e: &Engine| e.preview(&Command::new(us, Source::Editor, "nations.treaty", json!({"country": "TWN", "kind": "free_trade"})));
    assert!(ask(&e).unwrap().warnings.contains(&"warn.ratified".to_string()));
    agree(&mut e);
    let work = deals::between(&e.world, us, tw).unwrap().work;
    assert!(!free(&e) && work > 3.0, "{work}");
    assert!(ask(&e).unwrap_err().contains("already under way"));
    let near = { let k = &deals::rules(&data()).chapters; for p in k { let v = e.world.country(us).policy(data().policy(p)); set(&mut e, "TWN", p, v); } deals::months(&e.world, &data(), us, tw) };
    assert_eq!(near, 0.0, "states of the same rules have nothing to settle");

    e.world.diplomacy.rel_mut(us, tw).score = 80.0;
    e.world.diplomacy.talks[0].work = 2.0;
    e.step_month(&[]);
    assert!(deals::between(&e.world, us, tw).unwrap().agreed.is_none() && !free(&e));
    let mut assented = 0;
    for _ in 0..8 {
        e.step_month(&[]);
        if let Some(t) = deals::between(&e.world, us, tw) { assert!(!free(&e)); assented = assented.max(t.assent.iter().filter(|x| **x).count()); }
        if free(&e) { break; }
    }
    assert!(free(&e) && told(&e, "treaty_agreed") == 1 && told(&e, "treaty_in_force") == 1);
    for c in [us, tw] { assert!(e.world.country(c).politics.laws.iter().any(|l| l.ops.iter().any(|o| matches!(o, LawOp::Ratify { .. }))), "{}", e.world.country(c).iso3); }
}

#[test]
fn a_legislature_that_refuses_keeps_the_treaty_on_paper_until_a_new_government() {
    let (us, tw) = (id("USA"), id("TWN"));
    let mut e = ni_server::new_engine(data(), 3, "en");
    agree(&mut e);
    e.world.diplomacy.rel_mut(us, tw).score = 80.0;
    e.world.diplomacy.talks[0].work = 1.0;
    e.world.country_mut(tw).controller = Controller::Player { player: 0 };
    let against = |e: &mut Engine| { let p = &mut e.world.country_mut(tw).politics; p.government.coalition.truncate(1); let head = p.government.coalition.first().copied(); for (i, q) in p.parties.iter_mut().enumerate() { if Some(i as u8) != head { q.relation = -1.0; q.cohesion = 1.0; q.views[3] = 1.0; } else { q.seats = 0; } } let seats: u32 = p.parties.iter().map(|q| q.seats).sum(); p.seats_total = seats; };
    for _ in 0..6 { against(&mut e); e.step_month(&[]); if deals::between(&e.world, us, tw).is_some_and(|t| t.refused.is_some()) { break; } }
    assert_eq!(deals::between(&e.world, us, tw).unwrap().refused.unwrap().0, tw);
    assert!(!free(&e) && told(&e, "treaty_refused") == 1);
    let again = |e: &Engine| e.preview(&Command::new(us, Source::Editor, "nations.treaty", json!({"country": "TWN", "kind": "free_trade"})));
    assert!(again(&e).unwrap_err().contains("only a new government"));
    assert!(e.preview(&Command::new(us, Source::Player, "nations.leave_talks", json!({"country": "TWN"}))).unwrap_err().contains("has refused this treaty"));
    e.step_month(&[]);
    assert!(again(&e).is_err());
    let later = e.world.date.plus(1);
    e.world.country_mut(tw).politics.government.since = later;
    e.step_month(&[]);
    assert!(deals::between(&e.world, us, tw).is_none() && !free(&e));
}

#[test]
fn the_regions_whose_plants_lose_weigh_on_the_vote() {
    let us = id("USA");
    let mut e = ni_server::new_engine(data(), 3, "en");
    let felt = |e: &Engine| -> f64 { e.ctx().exposure(&e.world, us, &[LawOp::Ratify { country: "CHN".into() }]).iter().filter(|x| matches!(x.target, EntityRef::Region(_))).map(|x| x.magnitude.min(0.0)).sum() };
    set(&mut e, "USA", "tariff_general", 0.0);
    let calm = felt(&e);
    set(&mut e, "USA", "tariff_general", 0.5);
    let shielded = felt(&e);
    assert!(shielded < calm - 0.01, "{shielded} {calm}: a region loses the duty that shields its plants");
}

#[test]
fn a_treaty_is_found_by_its_pair_as_soon_as_the_list_changes() {
    let mut w = ni_server::new_engine(data(), 3, "en").world;
    let slow = |w: &World, a: CountryId, b: CountryId, k: TreatyKind| a != b && w.diplomacy.treaties.iter().any(|t| t.kind == k && t.members.contains(&a) && t.members.contains(&b));
    let same = |w: &World| for a in w.country_ids() { for b in w.country_ids() { for k in [TreatyKind::Alliance, TreatyKind::DefensePact, TreatyKind::FreeTrade, TreatyKind::CustomsUnion] { assert_eq!(w.diplomacy.treaty(a, b, k), slow(w, a, b, k)); } } };
    same(&w);
    let (us, tw) = (id("USA"), id("TWN"));
    let since = w.date;
    w.diplomacy.treaties.push(Treaty { kind: TreatyKind::FreeTrade, members: vec![us, tw], since, until: None, name: None, secret: false, pays: None, scope: None });
    assert!(w.diplomacy.treaty(us, tw, TreatyKind::FreeTrade));
    for t in &mut w.diplomacy.treaties { t.members.retain(|m| *m != tw); }
    assert!(!w.diplomacy.treaty(us, tw, TreatyKind::FreeTrade));
    same(&w);
}

#[test]
fn the_talks_of_a_state_are_shown_and_can_be_left() {
    let (us, tw) = (id("USA"), id("TWN"));
    let mut e = ni_server::new_engine(data(), 3, "en");
    let ask = |e: &Engine, c: CountryId, q: &str| e.query(Viewer { country: Some(c), omniscient: false }, q, &json!({"country": c})).expect("view");
    let leave = Command::new(us, Source::Player, "nations.leave_talks", json!({"country": "TWN"}));
    assert!(e.preview(&leave).unwrap_err().contains("no talks"));
    agree(&mut e);
    let v = ask(&e, us, "nations.deals");
    let t = &v["talks"][0];
    let gaps: Vec<f64> = t["chapters"].as_array().unwrap().iter().map(|x| x["gap"].as_f64().unwrap()).collect();
    assert!(t["with"] == json!(tw) && t["work"].as_f64().unwrap() > 3.0 && gaps.windows(2).all(|x| x[0] >= x[1]) && gaps[0] > 0.0, "{t}");
    let votes = ask(&e, us, "politics.ratifying");
    for (i, c) in [us, tw].into_iter().enumerate() { let s = &votes[0]["sides"][i]; assert!(s["country"] == json!(c) && s["forecast"]["needed"].as_f64().unwrap() > 0.0 && s["bill"].is_null(), "{s}"); }
    assert_eq!(ask(&e, id("CAN"), "nations.deals")["world"].as_array().unwrap().len(), 1);
    e.world.diplomacy.talks[0].secret = true;
    assert!(ask(&e, id("CAN"), "nations.deals")["world"].as_array().unwrap().is_empty(), "secret talks were seen by a third state");
    e.world.diplomacy.talks[0].secret = false;
    let poland = ask(&e, id("POL"), "nations.deals");
    assert!(poland["union"].is_object() && !poland["force"].as_array().unwrap().is_empty() && poland["talks"].as_array().unwrap().is_empty());
    e.execute(leave).expect("left");
    assert!(deals::between(&e.world, us, tw).is_none() && told(&e, "treaty_talks_ended") == 1 && !free(&e));
}
