use ni_core::prelude::*;
use ni_nations::{warn, *};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine() -> Engine { Engine::new(data(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 5, "pl") }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn coup(e: &mut Engine, c: CountryId, pillar: u8) {
    let since = e.world.date;
    e.world.country_mut(c).politics.plot = Some(serde_json::from_value(json!({"since": since, "strength": 0.9, "exposure": 0.0, "pillar": pillar, "members": [], "foreign": null})).unwrap());
}
fn look(e: &mut Engine) { let d = data(); warn::month(&mut e.world, &Ctx { data: &d, seed: 5, tick: 0, systems: &[] }); }
fn of(e: &Engine, by: CountryId, about: CountryId, kind: Peal) -> Omen { e.world.diplomacy.warnings.iter().find(|x| x.by == by && x.about == about && x.kind == kind).unwrap().clone() }
fn watch(e: &mut Engine, by: CountryId, c: CountryId, known: f32) { let s = &mut e.world.country_mut(by).services; if !s.focus.contains(&c) { s.focus.push(c); } s.intel[c.i()] = known; }

#[test]
fn a_service_sees_a_plot_as_soon_as_its_access_lets_it() {
    let mut e = engine();
    let (good, poor, c) = (id("USA"), id("PRT"), id("RUS"));
    watch(&mut e, good, c, 0.8);
    watch(&mut e, poor, c, 0.05);
    coup(&mut e, c, 0);
    look(&mut e);
    let (a, b) = (of(&e, good, c, Peal::Coup), of(&e, poor, c, Peal::Coup));
    assert!(a.level > b.level && a.sure > b.sure, "{a:?} {b:?}");
    for _ in 0..3 { look(&mut e); }
    assert!(of(&e, good, c, Peal::Coup).band >= 2);
    assert!(e.world.events.iter().any(|x| x.key == "nations.warning_coup" && x.visible_to(good) && !x.visible_to(c)));
}

#[test]
fn a_lost_access_leaves_an_old_reading_that_is_trusted_less() {
    let mut e = engine();
    let (me, c) = (id("USA"), id("RUS"));
    watch(&mut e, me, c, 0.8);
    look(&mut e);
    let before = of(&e, me, c, Peal::Coup);
    watch(&mut e, me, c, 0.0);
    coup(&mut e, c, 0);
    e.world.date = e.world.date.plus(1);
    look(&mut e);
    let after = of(&e, me, c, Peal::Coup);
    assert!((after.level - before.level).abs() < 0.05, "it does not see the plot: {before:?} {after:?}");
    assert!(after.sure < before.sure && after.fresh == before.fresh);
}

#[test]
fn a_government_is_not_told_of_a_plot_of_its_own_services() {
    let mut e = engine();
    let c = id("RUS");
    (e.world.country_mut(c).services.counter, e.world.country_mut(c).services.loyalty) = (0.5, 0.7);
    coup(&mut e, c, 1);
    for _ in 0..6 { look(&mut e); }
    assert_eq!(of(&e, c, c, Peal::Coup).band, 0);
    coup(&mut e, c, 0);
    for _ in 0..12 { look(&mut e); }
    assert!(of(&e, c, c, Peal::Coup).band > 0);
}

#[test]
fn a_turned_source_calms_and_a_bluff_frightens() {
    let (mut plain, mut fed, mut scared) = (engine(), engine(), engine());
    let (me, c) = (id("USA"), id("RUS"));
    for e in [&mut plain, &mut fed, &mut scared] { watch(e, me, c, 0.3); coup(e, c, 0); }
    let date = fed.world.date;
    let order = |turned: Option<CountryId>| -> Operation { serde_json::from_value(json!({"id": 0, "kind": "source", "actor": me, "target": EntityRef::Country(c), "params": {"place": "staff"}, "insiders": [], "status": "Running", "started": date, "progress": 1.0, "budget": 0.0, "cause": 0, "detected_by": [], "leak": null, "case": {"hold": {"depth": 0.9, "since": date, "monthly": 0.0, "turned": turned}, "due": null, "noticed": null, "asks": false}})).unwrap() };
    fed.world.ops.push(order(Some(c)));
    plain.world.ops.push(order(None));
    for _ in 0..3 { look(&mut plain); look(&mut fed); }
    let (a, b) = (of(&plain, me, c, Peal::Coup), of(&fed, me, c, Peal::Coup));
    assert!(b.level < a.level && (b.sure - a.sure).abs() < 1e-9, "{a:?} {b:?}");
    look(&mut scared);
    let calm = of(&scared, me, c, Peal::Attack).level;
    scared.world.country_mut(me).services.findings.push(Finding { date, about: EntityRef::Country(c), key: "finding.people.metric".into(), args: args! {"id" => "military", "value" => 1.0}, confidence: 0.9, truth: false });
    look(&mut scared);
    assert!(of(&scared, me, c, Peal::Attack).level > calm);
}

#[test]
fn every_text_of_a_warning_is_there() {
    for k in ["attack", "coup", "unrest", "coup_home", "unrest_home"] { for t in [format!("warning.{k}"), format!("event.nations.warning_{k}.title"), format!("event.nations.warning_{k}.body")] { assert!(data().has_text(&t), "{t}"); } }
    for b in 0..4 { assert!(data().has_text(&format!("warning.band.{b}"))); }
    assert!(data().has_text("option.mobilize_warned"));
}

#[test]
fn a_model_is_told_what_the_services_expect_and_where_they_have_few_people() {
    let mut e = engine();
    let (me, c) = (id("USA"), id("RUS"));
    watch(&mut e, me, c, 0.9);
    coup(&mut e, c, 0);
    for _ in 0..3 { look(&mut e); }
    let b = briefing(&e.world, &e.ctx(), me);
    let first = &b["what_our_services_expect"][0];
    assert!(first["what_they_say"].as_str().is_some_and(|x| !x.is_empty()) && first["how_sure_0_to_1"].as_f64().is_some_and(|x| x > 0.5), "{first}");
    let weak = b["our_services"]["states_where_our_station_is_not_full"].as_array().unwrap();
    assert!(weak.iter().any(|x| x["embassy_open"] == json!(false)), "the embassy in Iran is closed: {weak:?}");
}

#[test]
fn states_start_without_the_embassies_they_do_not_have() {
    let e = engine();
    for (a, b, cut) in [("USA", "IRN", true), ("ISR", "SAU", true), ("SAU", "IRN", false), ("ISR", "ARE", false), ("POL", "DEU", false)] { assert_eq!(pacts::broken(&e.world, id(a), id(b)), cut, "{a} {b}"); }
    let old = Arc::new(GameData::load_start(&GameData::locate(), 2014).unwrap());
    let e = Engine::new(old.clone(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 5, "pl");
    for (a, b, cut) in [("USA", "CUB", true), ("SAU", "IRN", false), ("ISR", "ARE", true)] { assert_eq!(pacts::broken(&e.world, old.find_country(a).unwrap(), old.find_country(b).unwrap()), cut, "{a} {b} in 2014"); }
}

#[test]
fn a_war_that_goes_on_is_not_a_danger_of_attack() {
    let mut e = engine();
    look(&mut e);
    let (a, c) = (id("UKR"), id("RUS"));
    assert!(at_war(&e.world, a, c));
    assert!(!e.world.diplomacy.warnings.iter().any(|x| x.by == a && x.about == c && x.kind == Peal::Attack));
}
