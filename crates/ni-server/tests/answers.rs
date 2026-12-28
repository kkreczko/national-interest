use ni_core::prelude::*;
use ni_nations::{barter, demands, guard, menace, reprisal};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { ni_server::new_engine(data(), seed, "en") }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn tariff(e: &mut Engine, by: &str, on: Option<&str>, good: Option<&str>, rate: f64) {
    let cause = e.world.cause(Some(id(by)), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &data(), id(by), &[LawOp::Tariff { country: on.map(String::from), good: good.map(String::from), rate }], cause);
}
fn act(k: &str, action: &str, p: Value) -> Command { Command::new(id(k), Source::Editor, action, p) }

#[test]
fn a_threat_knows_how_far_it_has_to_come_and_what_it_is_about() {
    let mut e = engine(1);
    let fear = |e: &Engine, a: &str, b: &str| e.world.diplomacy.threat(id(a), id(b));
    assert!(fear(&e, "FIN", "RUS") > 0.4 && fear(&e, "EST", "RUS") > fear(&e, "FIN", "RUS"));
    for far in ["MLT", "IRL", "CHE"] { assert!(fear(&e, far, "RUS") < 0.4 * fear(&e, "FIN", "RUS"), "{far} {}", fear(&e, far, "RUS")); }
    assert_eq!(fear(&e, "PRT", "ESP"), 0.0);
    let d = data();
    let of = |e: &Engine, a: &str, b: &str| menace::Field::new(&e.world, &d).menace(&e.world, &d, id(a), id(b));
    let r = e.world.diplomacy.rel_mut(id("URY"), id("BRA"));
    r.score = -40.0;
    let calm = of(&e, "URY", "BRA");
    e.world.conflict.disputes.push(Quarrel { by: id("BRA"), holder: id("URY"), kind: "land".into(), weight: 0.8, ..Default::default() });
    let claimed = of(&e, "URY", "BRA");
    assert!(claimed.claim > 0.0 && claimed.total > 1.2 * calm.total, "{calm:?} {claimed:?}");
    let m = &mut e.world.country_mut(id("BRA")).military;
    m.personnel *= 0.02;
    m.equipment *= 0.02;
    assert!(of(&e, "URY", "BRA").total < 0.8 * claimed.total);
}

#[test]
fn nobody_sends_an_ultimatum_without_something_to_gain() {
    let mut e = engine(2);
    months(&mut e, 2);
    let d = data();
    let mut seen = 0;
    for m in 0..8 {
        for a in e.world.country_ids().collect::<Vec<_>>() {
            for o in e.candidates(a).into_iter().filter(|o| o.key.starts_with("option.demand_")) {
                let to = d.find_country(o.params["country"].as_str().unwrap()).unwrap();
                let f = menace::Field::new(&e.world, &d);
                let s = demands::stake(&e.world, &d, &f, a, to, o.params["demand"].as_str().unwrap(), &o.params);
                assert!(!s.is_empty(), "{m} {:?}", o.params);
                assert!(demands::why(&s).iter().all(|w| d.has_text(&w.0)) && d.has_text(&o.key), "{:?}", o.key);
                seen += 1;
            }
        }
        e.step_month(&[]);
    }
    let russia = id("RUS");
    let far: Vec<CountryId> = ["MLT", "IRL", "CHE", "AUT"].map(id).to_vec();
    assert!(!e.world.diplomacy.threats.iter().any(|t| t.from == russia && far.contains(&t.to)));
    println!("{seen} demands were considered, {} sent", e.world.diplomacy.threats.len());
}

#[test]
fn a_heavy_tariff_is_answered_and_a_light_one_is_not() {
    let run = |rate: f64| { let mut e = engine(3); months(&mut e, 2); let before = e.world.diplomacy.score(id("USA"), id("CHN")); if rate > 0.0 { tariff(&mut e, "USA", Some("CHN"), None, rate); } months(&mut e, 8); let after = e.world.diplomacy.score(id("USA"), id("CHN")); (e, after - before) };
    let (calm, still) = run(0.0);
    let (hard, fell) = run(0.6);
    assert!(calm.world.diplomacy.grudges.iter().all(|g| !(g.by == id("USA") && g.on == id("CHN"))));
    let g = hard.world.diplomacy.grudges.iter().find(|g| g.by == id("USA") && g.on == id("CHN")).expect("a grudge");
    assert!(["duties", "controls"].contains(&g.answer.as_str()), "{g:?}");
    assert!(fell < still - 8.0, "{fell} against {still}");
    let back = hard.world.country(id("CHN")).measures.iter().filter(|m| matches!(&m.op, LawOp::Tariff { country: Some(c), good: Some(_), .. } | LawOp::Embargo { country: c, good: Some(_), on: true } if c == "USA")).count();
    assert!(back > 0);
    let e = hard.world.events.iter().find(|x| x.key == "trade_answer" && x.countries[0] == id("CHN")).expect("news of the answer");
    let text = hard.world.render(&data(), "pl", "event.trade_answer.body", &e.args);
    assert!(!text.contains('{') && !text.contains('#'), "{text}");
}

#[test]
fn a_customs_union_answers_as_one() {
    let mut e = engine(4);
    months(&mut e, 2);
    tariff(&mut e, "USA", None, Some("steel"), 0.25);
    months(&mut e, 1);
    let us = reprisal::team(&e.world, id("DEU"));
    assert!(us.len() > 20 && us.contains(&id("POL")));
    let voice = reprisal::voice(&e.world, &us);
    assert_eq!(voice, id("DEU"));
    assert!(e.candidates(id("POL")).iter().all(|o| o.action != "nations.trade_answer"));
    let plan = reprisal::plan(&e.world, &data(), &us, id("USA"), "duties");
    let hit: f64 = e.world.diplomacy.grudges.iter().filter(|g| us.contains(&g.on) && g.by == id("USA")).map(|g| g.hit).sum();
    assert!(!plan.ops.is_empty() && plan.hit < 4.0 * hit, "{} against {hit}", plan.hit);
    e.execute(act("DEU", "nations.trade_answer", json!({"country": "USA", "way": "duties"}))).unwrap();
    for c in ["DEU", "POL", "FRA", "MLT"] { assert!(e.world.country(id(c)).measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: Some(x), .. } if x == "USA")), "{c}"); }
    assert!(e.execute(act("DEU", "nations.trade_answer", json!({"country": "USA", "way": "duties"}))).is_err());
}

#[test]
fn a_trade_war_can_end_in_a_deal() {
    let mut e = engine(5);
    months(&mut e, 2);
    tariff(&mut e, "USA", Some("CHN"), None, 0.4);
    months(&mut e, 1);
    let early = reprisal::truce(&e.world, &data(), id("USA"), id("CHN")).iter().map(|x| x.1).sum::<f64>();
    if e.world.diplomacy.grudges.iter().any(|g| g.on == id("CHN") && g.answer.is_empty()) { e.execute(act("CHN", "nations.trade_answer", json!({"country": "USA", "way": "duties"}))).unwrap(); }
    e.step_month(&[]);
    assert!(e.world.diplomacy.grudges.iter().any(|g| g.by == id("CHN") && g.on == id("USA") && g.reply));
    let hurt = reprisal::truce(&e.world, &data(), id("USA"), id("CHN")).iter().map(|x| x.1).sum::<f64>();
    assert!(hurt > early, "{hurt} {early}");
    let ctx = Ctx { data: &data(), seed: 5, tick: 0, systems: &[] };
    reprisal::settle(&mut e.world, &ctx, id("USA"), id("CHN"));
    assert!(e.world.diplomacy.grudges.iter().filter(|g| [g.by, g.on].contains(&id("USA")) && [g.by, g.on].contains(&id("CHN"))).all(|g| g.until.is_some()));
    assert!(!e.world.country(id("USA")).measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: Some(x), .. } if x == "CHN")));
}

#[test]
fn a_player_hit_by_a_tariff_is_asked_what_to_do() {
    let mut e = engine(6);
    e.world.country_mut(id("CAN")).controller = Controller::Player { player: 1 };
    months(&mut e, 2);
    tariff(&mut e, "USA", Some("CAN"), None, 0.25);
    months(&mut e, 1);
    assert!(barter::sale(&e.world, id("USA"), id("CAN"), 0) >= 0.0);
    let c = e.ctx().calls(&e.world, id("CAN")).into_iter().find(|c| c.id.starts_with("trade:")).expect("a call");
    assert!(c.replies.len() >= 3 && !c.why.is_empty());
    for l in ["pl", "en"] {
        for t in std::iter::once(e.world.render(&data(), l, &c.key, &c.args)).chain(c.why.iter().map(|w| e.world.render(&data(), l, &w.0, &w.1))) { assert!(!t.contains('{') && !t.contains('#') && !t.starts_with("call."), "{t}"); }
    }
    months(&mut e, 1);
    assert!(e.world.diplomacy.grudges.iter().any(|g| g.on == id("CAN") && g.answer.is_empty()), "nobody answers for the player");
}

#[test]
fn a_neighbour_that_arms_is_answered_and_a_distant_state_is_not() {
    let run = |k: f64| { let mut e = engine(7); months(&mut e, 2); if k != 1.0 { e.execute(act("IND", "god.army", json!({"target": "IND", "factor": k}))).unwrap(); } months(&mut e, 3); e };
    let (calm, armed) = (run(1.0), run(3.0));
    let want = |e: &Engine, c: &str| { let g = &e.world.diplomacy.guards[id(c).i()]; g.want / g.usual };
    assert!(want(&armed, "PAK") > want(&calm, "PAK") + 0.01, "{} {}", want(&armed, "PAK"), want(&calm, "PAK"));
    for far in ["BRA", "NOR", "ZAF"] { assert!((want(&armed, far) - want(&calm, far)).abs() < 0.01, "{far}"); }
    assert!(guard::chance(&armed.world, guard::rules(&data()), id("PAK")) < 0.5);
}
