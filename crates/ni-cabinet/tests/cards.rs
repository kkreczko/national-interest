use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

mod staged;
use staged::full;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game() -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), 1, "pl");
    let c = id("POL");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn cards(e: &Engine, c: CountryId, lang: &str) -> Vec<Value> { e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).expect("inbox")["calls"].as_array().unwrap().clone() }
#[test]
fn every_card_says_who_what_why_now_what_hangs_on_it_and_by_when() {
    let (mut e, c) = game();
    full(&mut e, c);
    for lang in ["pl", "en"] {
        let all = cards(&e, c, lang);
        for k in &all {
            println!("\n{} [{}] {} | {}\n  {}\n  text   {}", k["id"].as_str().unwrap(), lang, k["who"]["name"], k["from"], k["title"], k["text"]);
            for f in ["now", "stakes", "why", "details", "effects", "see"] { println!("  {f:7}{}", k[f]); }
            let id = k["id"].as_str().unwrap();
            assert!(!k["title"].as_str().unwrap().is_empty() && !k["now"].as_array().unwrap().is_empty() && !k["stakes"].as_array().unwrap().is_empty(), "{id} leaves something unsaid: {k}");
            for s in [&k["title"], &k["text"], &k["lapse"]].into_iter().chain(["now", "stakes", "why", "details"].iter().flat_map(|f| k[*f].as_array().unwrap())) { let s = s.as_str().unwrap(); assert!(!s.contains('{') && !s.contains('#') && !["call.", "why.", "law.op", "law.gist", "office."].iter().any(|x| s.contains(x)), "{lang} {id}: {s}"); }
            for f in ["now", "hangs"] { let s = k["brief"][f].as_str().unwrap_or_default(); assert!(!s.is_empty() && !s.contains('{') && !s.contains('#') && !s.contains("call.") && !s.contains(".brief"), "{lang} {id} {f}: {}", k["brief"]); }
            let plain = data().text(lang, &format!("call.class.{}.title", k["class"].as_str().unwrap())).to_string();
            assert_ne!(k["title"].as_str().unwrap(), plain, "{id} names only its kind");
        }
        for kind in ["coalition", "strike", "congress", "minister", "general", "foreign", "threat", "offer"] { assert!(all.iter().any(|k| k["class"] == kind), "no {kind}"); }
    }
}

#[test]
fn a_card_gives_one_figure_for_one_thing() {
    let (mut e, c) = game();
    full(&mut e, c);
    let ctx = e.ctx();
    let all = ctx.calls(&e.world, c);
    let k = all.iter().find(|k| k.class == "coalition").expect("the partner's demand");
    let of = |list: &[(String, Args)], key: &str, a: &str| list.iter().find(|x| x.0 == key).unwrap_or_else(|| panic!("no {key}")).1[a].as_f64().unwrap();
    assert_eq!(of(&k.why, "call.why.sour", "n"), of(&k.stakes, "call.stake.partner_sours", "old"));
}
