use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn game(iso: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), 1, "en");
    let c = data().find_country(iso).expect("country");
    for x in [ni_server::game::control(&data(), c, &Controller::Player { player: 0 }), ni_server::game::council(c), ni_server::game::usual(c)] { e.execute(x).expect("start"); }
    (e, c)
}
fn inbox(e: &Engine, c: CountryId, lang: &str) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).expect("inbox") }
fn proposals(v: &Value) -> Vec<Value> { v["calls"].as_array().unwrap().iter().filter(|x| !x["proposal"].is_null()).cloned().collect() }

fn sound(e: &Engine, c: CountryId) -> usize {
    for lang in ["en", "pl"] {
        let v = inbox(e, c, lang);
        let all = proposals(&v);
        for x in &all {
            let yes = &x["replies"][0];
            println!("{} | {} | {} | {} | {} | {} | {}", x["who"]["name"], x["proposal"]["field"], x["title"], x["text"], x["now"], x["why"], json!([x["stakes"], x["effects"], yes["preview"]["cost"], yes["preview"]["effects"]]));
            assert!(!x["now"].as_array().unwrap().is_empty() && !x["stakes"].as_array().unwrap().is_empty(), "{x}");
            assert!(yes["blocked"].is_null(), "an order the game refuses: {x}");
            for s in ["now", "stakes", "why"].iter().flat_map(|k| x[*k].as_array().unwrap()).chain([&x["title"]]) { let s = s.as_str().unwrap(); assert!(!s.is_empty() && !s.contains('{') && !s.contains("cabinet."), "{s}"); }
        }
        println!("calm: {:?}", v["calm"].as_array().unwrap().iter().map(|x| x["name"].clone()).collect::<Vec<_>>());
        for x in v["calm"].as_array().unwrap() { assert!(all.iter().all(|y| y["proposal"]["field"] != x["field"]), "{x}"); }
    }
    proposals(&inbox(e, c, "en")).len()
}

#[test]
fn ministers_bring_orders_the_game_accepts_from_the_first_day() {
    let (mut e, c) = game("POL");
    assert!(sound(&e, c) > 0, "the first turn holds no decision");
    let all = proposals(&inbox(&e, c, "en"));
    let changed = all.iter().find(|x| x["proposal"]["figure"]["policy"].is_string()).unwrap_or(&all[0]);
    let id = changed["proposal"]["matter"].clone();
    let f = &changed["proposal"]["figure"];
    let mut order = json!({"matter": id, "accept": true});
    if let (Some(a), Some(b)) = (f["value"].as_f64(), f["now"].as_f64()) { order["figure"] = json!(0.5 * (a + b)); }
    e.execute(Command::new(c, Source::Player, "cabinet.answer", order)).expect("approved");
    let b = &e.world.country(c).politics.cabinet;
    assert!(b.matters.iter().any(|m| json!(m.id) == id && m.state == ReferralState::Approved) && b.deeds.iter().any(|d| d.by == "leader"));
    if let Some(x) = all.iter().find(|x| x["proposal"]["matter"] != id) {
        e.execute(Command::new(c, Source::Player, "cabinet.answer", json!({"matter": x["proposal"]["matter"], "accept": false}))).expect("refused");
        assert!(!e.world.country(c).politics.cabinet.strain.is_empty());
    }
    let before = e.world.country(c).politics.cabinet.deeds.len();
    e.step_month(&[]);
    assert_eq!(e.world.country(c).politics.cabinet.deeds.len(), before, "nothing that waits for an answer is done before its date");
    sound(&e, c);
}

#[test]
fn a_state_with_other_troubles_gets_proposals_of_its_own() {
    let (mut e, c) = game("BRA");
    assert!(sound(&e, c) > 0, "the first turn holds no decision");
    e.step_month(&[]);
    sound(&e, c);
}
