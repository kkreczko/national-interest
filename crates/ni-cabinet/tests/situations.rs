use ni_core::prelude::*;
use std::{collections::BTreeSet, sync::{Arc, OnceLock}};

mod staged;
use staged::all;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game(rein: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), 1, "pl");
    let c = id("POL");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn cards(e: &Engine, c: CountryId, lang: &str) -> Vec<Value> { e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).expect("inbox")["calls"].as_array().unwrap().iter().filter(|k| k["situation"] == json!(true)).cloned().collect() }
fn card(e: &Engine, c: CountryId, start: &str) -> Option<Value> { cards(e, c, "en").into_iter().find(|k| k["id"].as_str().unwrap().starts_with(start)) }
fn reply<'a>(k: &'a Value, id: &str) -> &'a Value { k["replies"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("no {id} in {k}")) }
fn decide(e: &mut Engine, c: CountryId, k: &Value, id: &str) { e.execute(Command::new(c, Source::Player, "cabinet.decide", json!({"call": k["id"], "reply": id}))).unwrap_or_else(|x| panic!("{}: {x}", k["id"])); }

#[test]
fn every_situation_shows_two_to_four_answers_with_their_figures_and_a_quiet_one() {
    let (mut e, c) = game("mine");
    all(&mut e, c);
    staged::inquiries(&mut e, c);
    staged::plague(&mut e, c);
    for lang in ["pl", "en"] {
        let list = cards(&e, c, lang);
        for k in &list {
            println!("\n{} [{}] {} | {}\n  {}\n  {}\n  now {}\n  stakes {}\n  why {}\n  brief {} lapse {} see {}", k["id"], k["class_name"], k["who"]["name"], k["from"], k["title"], k["text"], k["now"], k["stakes"], k["why"], k["brief"], k["lapse"], k["see"]);
            let replies = k["replies"].as_array().unwrap();
            for r in replies { println!("    {} {} {} blocked {}", r["id"], r["name"], r["says"], r["blocked"]); }
            assert!((2..=4).contains(&replies.len()), "{} has {} answers", k["id"], replies.len());
            assert_eq!(replies.iter().filter(|r| r["action"] == "").count(), 1, "{}", k["id"]);
            let said = |v: &Value, out: &mut Vec<String>| match v { Value::String(s) => out.push(s.clone()), Value::Array(a) => out.extend(a.iter().filter_map(|s| s.as_str().map(String::from))), _ => {} };
            let mut words = vec![];
            for f in ["title", "text", "lapse", "now", "stakes", "why", "class_name"] { said(&k[f], &mut words); }
            for f in ["now", "hangs"] { said(&k["brief"][f], &mut words); }
            for r in replies { assert!(!r["says"].as_array().unwrap().is_empty(), "{} {} says nothing", k["id"], r["id"]); said(&r["name"], &mut words); said(&r["says"], &mut words); }
            for s in words { assert!(!s.is_empty() && !s.contains('{') && !s.contains('#') && !["call.", "reply.", "lapse.", "option.", "secret.", "why."].iter().any(|x| s.contains(x)), "{lang} {}: {s}", k["id"]); }
        }
        let kinds: BTreeSet<&str> = list.iter().map(|k| k["id"].as_str().unwrap().split(':').next().unwrap()).collect();
        for k in ["disaster", "aid", "toll", "evacuate", "rebuild", "protest", "refugees", "bank", "firm", "shortage", "currency", "scandal", "rebels", "border", "testify", "verdict", "epidemic"] { assert!(kinds.contains(k), "no {k} among {kinds:?}"); }
    }
}

fn unrest(e: &Engine, c: CountryId) -> f64 { e.world.country(c).regions[1].unrest }

#[test]
fn an_answer_does_what_its_card_says() {
    let (mut e, c) = game("mine");
    staged::heat(&mut e, c, 0.5);
    let k = card(&e, c, "protest:").expect("a protest");
    let r = reply(&k, "dialogue");
    assert_eq!(r["says"][0], "Unrest: 50% → 28% at once.");
    decide(&mut e, c, &k, "dialogue");
    assert!((unrest(&e, c) - 0.275).abs() < 1e-9, "{}", unrest(&e, c));
    assert!(card(&e, c, "protest:").is_none(), "an answered matter stays on the desk");

    all(&mut e, c);
    let k = card(&e, c, "disaster:").expect("a disaster");
    let n: u32 = k["id"].as_str().unwrap().trim_start_matches("disaster:").parse().unwrap();
    let (gdp, before) = (e.world.country(c).econ.m.gdp, e.world.climate.disasters.iter().find(|g| g.id == n).unwrap().stock);
    let budget = reply(&k, "money")["params"]["budget"].as_f64().unwrap();
    decide(&mut e, c, &k, "money");
    let now = e.world.climate.disasters.iter().find(|g| g.id == n).unwrap().stock;
    assert!((now - before - budget * gdp).abs() / (budget * gdp) < 0.02, "{before} {now} {}", budget * gdp);

    let k = card(&e, c, "aid:").expect("offers of help");
    let before = e.world.climate.disasters.iter().find(|g| g.id == n).unwrap().stock;
    decide(&mut e, c, &k, "all");
    let g = e.world.climate.disasters.iter().find(|g| g.id == n).unwrap();
    assert!(g.offers.iter().all(|x| x.accepted == Some(true)), "one button did not take every offer");
    assert!(g.stock > before);
}

#[test]
fn silence_leaves_a_field_held_by_the_player_alone_and_lets_a_minister_act_in_his_own() {
    for (rein, acts) in [("mine", false), ("ask", true)] {
        let (mut e, c) = game(rein);
        staged::heat(&mut e, c, 0.5);
        let id = card(&e, c, "protest:").expect("a protest")["id"].as_str().unwrap().to_string();
        let lapse = card(&e, c, "protest:").unwrap()["lapse"].as_str().unwrap().to_string();
        assert_eq!(lapse.contains("minister will answer"), acts, "{rein}: {lapse}");
        let mut answered = false;
        for _ in 0..5 {
            let r = e.world.country(c).regions[1].id;
            let was = e.world.causes.len();
            staged::heat(&mut e, c, 0.5);
            e.step_month(&[]);
            answered |= e.world.causes[was..].iter().any(|x| x.actor == Some(c) && x.key.starts_with("cause.calm_") && x.args.values().any(|v| *v == json!(EntityRef::Region(r))));
        }
        assert!(e.world.country(c).politics.cabinet.settled.iter().any(|s| s.call == id), "{rein}: nothing settled it");
        assert_eq!(answered, acts, "{rein}");
    }
}

#[test]
fn a_quiet_answer_is_remembered_until_the_situation_is_over() {
    let (mut e, c) = game("mine");
    staged::heat(&mut e, c, 0.5);
    let k = card(&e, c, "protest:").expect("a protest");
    decide(&mut e, c, &k, "none");
    assert_eq!(unrest(&e, c), 0.5);
    staged::heat(&mut e, c, 0.5);
    e.step_month(&[]);
    staged::heat(&mut e, c, 0.5);
    assert!(card(&e, c, "protest:").is_none(), "the same protest asks again");
    staged::heat(&mut e, c, 0.0);
    e.step_month(&[]);
    staged::heat(&mut e, c, 0.5);
    assert!(card(&e, c, "protest:").is_some(), "a new protest does not ask");
}

#[test]
fn a_minister_does_not_propose_what_a_situation_already_asks() {
    let (mut e, c) = game("ask");
    all(&mut e, c);
    let orders: BTreeSet<String> = cards(&e, c, "en").iter().flat_map(|k| k["replies"].as_array().unwrap().iter().flat_map(|r| r["orders"].as_array().unwrap().clone()).collect::<Vec<_>>()).map(|o| o["action"].as_str().unwrap().to_string()).collect();
    e.step_month(&[]);
    let again: Vec<String> = e.world.country(c).politics.cabinet.open().filter(|m| m.kind == "option" && ["climate.relief", "climate.answer", "society.calm", "economy.rescue_bank"].contains(&m.action.as_str())).map(|m| m.action.clone()).collect();
    assert!(orders.contains("climate.answer") && again.is_empty(), "{again:?}");
}

#[test]
fn arms_research_is_brought_by_the_minister_of_defence_with_the_reason_that_chose_it() {
    let d = data();
    let of = |a: &str, p: Value| ni_cabinet::fields::of(&d, a, &p);
    assert_eq!(of("tech.strategy", json!({"strategy": "military"})), Some("defence"));
    assert_eq!(of("tech.strategy", json!({"strategy": "digital"})), Some("education"));
    let mut e = ni_server::new_engine(data(), 1, "pl");
    let c = id("POL");
    for x in [ni_server::game::control(&data(), c, &Controller::Player { player: 0 }), ni_server::game::council(c), ni_server::game::usual(c)] { e.execute(x).expect("start"); }
    for _ in 0..3 { e.step_month(&[]); }
    let holder = |f: &str| e.world.country(c).politics.holder(ni_core::model::holder_of(f).unwrap());
    for m in e.world.country(c).politics.cabinet.open() { println!("open {} {:?} {:?}", m.action, m.field, m.who); }
    let ctx = e.ctx();
    let mut w = e.world.clone();
    let tech = ctx.systems.iter().find(|s| s.id() == "tech").unwrap();
    let research: Vec<Candidate> = (0..12).flat_map(|k| { w.date = e.world.date.plus(k); tech.candidates(&w, &ctx, c) }).filter(|o| ["tech.strategy", "tech.program"].contains(&o.action.as_str())).collect();
    for o in &research {
        let why = o.args["because"].as_str().expect("a reason");
        println!("{} {} {why} {:?}", o.action, o.params, of(&o.action, o.params.clone()));
        for lang in ["pl", "en"] { assert!(d.has_text(&format!("cabinet.says.for.{why}")) && !d.text(lang, &format!("cabinet.says.for.{why}.brief")).contains("cabinet."), "{why}"); }
    }
    assert!(!research.is_empty(), "no proposal on research");
    for m in e.world.country(c).politics.cabinet.open().filter(|m| m.action.starts_with("tech.")) { assert_eq!(m.who, holder(of(&m.action, m.params.clone()).unwrap()), "{}", m.action); }
}
