use ni_core::prelude::*;
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn engine() -> Engine { ni_server::new_engine(data(), 5, "en") }
fn threat(w: &World, from: &str, to: &str, demand: &str) -> Threat { serde_json::from_value(json!({"id": 9000, "from": id(from), "to": id(to), "demand": demand, "action": "sanctions", "params": {}, "made": w.date, "deadline": w.date, "nuclear": false, "believed": 0.0, "resolved": false})).unwrap() }
fn told<'a>(e: &'a Engine, key: &str) -> Vec<&'a Event> { e.world.events.iter().filter(|x| x.key == key).collect() }

#[test]
fn how_wide_sanctions_are_follows_from_what_they_cost_and_do() {
    let mut e = engine();
    for _ in 0..2 { e.step_month(&[]); }
    let d = data();
    let f = menace::Field::new(&e.world, &d);
    for (a, b) in [("CHN", "JPN"), ("CHN", "VNM"), ("CHN", "PHL"), ("USA", "VEN"), ("MEX", "USA"), ("VNM", "CHN"), ("USA", "CHN")] {
        let (me, x) = (id(a), id(b));
        let list: Vec<String> = embargo::bites(&e.world, &d, me, x).iter().map(|z| format!("{} ours {:.4} harm {:.3} part {:.2}", z.scope, z.ours, z.harm, z.part)).collect();
        println!("{a} on {b}: {:?}; {}", embargo::choose(&e.world, &e.ctx(), &f, &threat(&e.world, a, b, "yield_dispute")), list.join(", "));
    }
    let scope = |a: &str, b: &str| embargo::choose(&e.world, &e.ctx(), &f, &threat(&e.world, a, b, "yield_dispute")).0;
    assert_eq!(scope("USA", "VEN"), "everything", "a trade that is next to nothing to the sender is stopped whole");
    assert_ne!(scope("MEX", "USA"), "everything", "a state that lives off a trade does not stop all of it");
}

#[test]
fn sanctions_end_when_their_cause_does_and_the_news_gives_both_reasons() {
    let mut e = engine();
    e.step_month(&[]);
    let d = data();
    let (me, by) = (id("FIN"), id("BRA"));
    let cause = e.world.cause(None, "cause.people.info_exposed", args! {}, false);
    let date = e.world.date;
    e.world.info.unmasked.push(Unmasked { by, against: me, date, weight: 0.8, hands: 0.8, story: 1, cause });
    e.execute(Command::new(me, Source::Algorithm, "nations.sanction", json!({"country": "BRA", "scope": "technology"}))).unwrap();
    assert!(matches!(e.world.diplomacy.sanctions.iter().find(|s| s.by == me).unwrap().grounds, Grounds::Exposed));
    assert_eq!(told(&e, "sanctions").last().unwrap().args["why"], "#sanction.why.exposed");
    let on = |e: &Engine| power::embargoed(&e.world, me, by);
    let month = |e: &mut Engine| { e.step_month(&[]); e.world.info.unmasked.retain(|u| u.by != by || u.story == 1); };
    for _ in 0..designs::rules(&d).months - 1 { month(&mut e); }
    assert!(on(&e) > 0, "the grievance still lasts");
    for _ in 0..3 { month(&mut e); }
    assert_eq!(on(&e), 0);
    let last = told(&e, "sanctions_lifted").into_iter().find(|x| x.countries.first() == Some(&me)).unwrap();
    assert_eq!(last.args["why"], "#sanction.end.over");
    for k in ["why.demand", "why.exposed", "why.war", "why.own", "end.over", "end.price", "end.own"] { assert!(d.has_text(&format!("sanction.{k}")), "{k}"); }
}

#[test]
fn sanctions_of_a_player_stay_until_the_player_lifts_them() {
    let mut e = engine();
    e.step_month(&[]);
    let (me, on) = (id("POL"), id("BRA"));
    e.world.country_mut(me).controller = Controller::Player { player: 0 };
    e.execute(Command::new(me, Source::Player, "nations.sanction", json!({"country": "BRA", "scope": "energy"}))).unwrap();
    for _ in 0..4 { e.step_month(&[]); }
    assert!(power::embargoed(&e.world, me, on) > 0 && e.world.diplomacy.sanctions.iter().any(|s| s.by == me));
    e.execute(Command::new(me, Source::Player, "nations.lift_sanctions", json!({"country": "BRA"}))).unwrap();
    e.step_month(&[]);
    assert!(power::embargoed(&e.world, me, on) == 0 && e.world.diplomacy.sanctions.iter().all(|s| s.by != me));
}
