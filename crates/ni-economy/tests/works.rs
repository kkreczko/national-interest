use ni_core::prelude::*;
use ni_economy::{Economy, act, works};
use serde_json::json;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn started() -> Engine {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    let save = S.get_or_init(|| { let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en"); e.step_month(&[]); e.save().unwrap() });
    Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), save).unwrap()
}
fn planned(e: &Engine, id: CountryId, key: &str) -> f64 { e.world.country(id).econ.x.gov_keys.iter().filter(|k| key.is_empty() || k.0 == key).map(|k| k.1).sum() }
fn after(action: &str, params: Option<serde_json::Value>) -> (Engine, CountryId) {
    let id = data().find_country("POL").unwrap();
    let mut e = started();
    if let Some(p) = params { e.execute(Command::new(id, Source::Player, action, p)).unwrap(); }
    for _ in 0..3 { e.step_month(&[]); }
    (e, id)
}

#[test]
fn every_kind_of_building_but_a_factory_has_a_line_that_holds_it() {
    let r = works::rules(&data());
    for k in act::KINDS { assert_eq!(r.lines.get(k).is_some_and(|l| works::LINES.contains(&l.as_str())), k != "factory", "{k}"); }
    assert!(r.research.values().all(|v| (0.0..1.0).contains(v)));
}

#[test]
fn a_road_is_built_from_the_money_for_new_roads() {
    let (plain, id) = after("", None);
    let (e, _) = after("economy.project", Some(json!({"kind": "road", "count": 4})));
    let road = planned(&e, id, "projects");
    assert!(road > 1e-5, "{road}");
    let less = planned(&plain, id, "infrastructure") - planned(&e, id, "infrastructure");
    assert!((less / road - 1.0).abs() < 0.03, "{less} {road}");
    assert!((planned(&e, id, "") - planned(&plain, id, "")).abs() < 0.03 * road, "{} {}", planned(&e, id, ""), planned(&plain, id, ""));
    let built = |e: &Engine| e.world.country(id).econ.x.upkeep.built;
    assert!(built(&e) < built(&plain), "the same road was built twice");
}

#[test]
fn only_what_the_line_cannot_hold_is_new_spending() {
    let (plain, id) = after("", None);
    let (e, _) = after("economy.project", Some(json!({"kind": "hospital", "count": 60, "size": 2000})));
    let n = &e.world.country(id).econ.x.named;
    assert!(n.works[2] > n.taken[2] && n.taken[2] > 0.0 && n.room[2].abs() < 1e-12, "{n:?}");
    let more = planned(&e, id, "") - planned(&plain, id, "");
    assert!((more / (n.works[2] - n.taken[2]) - 1.0).abs() < 0.05, "{more} {n:?}");
}

#[test]
fn ordered_arms_are_bought_from_the_defence_budget() {
    let (plain, id) = after("", None);
    let (e, _) = after("economy.arms_order", Some(json!({"class": "tanks", "count": 60, "seller": "KOR"})));
    let (a, b) = (e.world.country(id).econ.x.named.arms, plain.world.country(id).econ.x.named.arms);
    assert!(a > b + 1e-5, "{a} {b}");
    assert!((planned(&e, id, "military") - planned(&plain, id, "military")).abs() < 0.05 * (a - b), "{} {}", planned(&e, id, "military"), planned(&plain, id, "military"));
    assert_eq!(planned(&e, id, "projects"), 0.0);
}
