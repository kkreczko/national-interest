use ni_core::prelude::*;
use ni_nations::{barter, demands, diplomacy, guard, menace, power, protect, reprisal};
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
fn a_war_won_over_a_demand_brings_what_was_demanded() {
    let run = |terms: &str| {
        let mut e = engine(8);
        months(&mut e, 1);
        let c = e.world.country_mut(id("IRN"));
        c.forces.arsenal.material = 0.6;
        ni_military::nuclear::publish(c);
        e.world.orgs.safeguards[id("IRN").i()].access = ni_core::model::orgs::Entry::Barred;
        e.execute(act("USA", "nations.demand", json!({"country": "IRN", "demand": "end_atom", "means": "war", "months": 3}))).unwrap();
        let t = e.world.diplomacy.threats.last().unwrap().id;
        e.execute(act("USA", "nations.follow_through", json!({"threat": t, "act": true}))).unwrap();
        let i = e.world.wars.iter().position(|x| x.until.is_none() && x.attackers[0] == id("USA") && x.defenders[0] == id("IRN")).expect("a war");
        assert_eq!(e.world.wars[i].ask.as_ref().expect("the demand is kept").demand, "end_atom");
        ni_nations::war::settle(&mut e.world, i, terms, id("USA"), 0.0);
        e
    };
    let (kept, met) = (run("white"), run("demand"));
    let left = |e: &Engine| e.world.country(id("IRN")).forces.arsenal.material;
    assert!(left(&kept) > 0.5 && left(&met) == 0.0, "{} {}", left(&kept), left(&met));
    let news = met.world.events.iter().find(|x| x.key == "war_demand_met").expect("news of the peace");
    for l in ["pl", "en"] { for part in ["title", "body"] { let t = met.world.render(&data(), l, &format!("event.war_demand_met.{part}"), &news.args); assert!(!t.contains('{') && !t.contains('#'), "{t}"); } }
    assert!(kept.world.events.iter().all(|x| x.key != "war_demand_met"));
}

#[test]
fn a_war_out_of_a_threat_costs_as_much_as_a_war_declared() {
    let mut e = engine(8);
    e.world.country_mut(id("USA")).controller = Controller::Player { player: 1 };
    months(&mut e, 1);
    let price = |e: &Engine, action: &str, p: Value| e.preview(&act("USA", action, p)).expect("a preview").cost.capital;
    let war = price(&e, "nations.war", json!({"country": "VEN", "goal": "punish"}));
    e.execute(act("USA", "nations.demand", json!({"country": "VEN", "demand": "yield_dispute", "means": "war", "months": 3}))).unwrap();
    let t = e.world.diplomacy.threats.last().unwrap().id;
    let threat = price(&e, "nations.follow_through", json!({"threat": t, "act": true}));
    assert!(war > 20.0 && (threat - war).abs() < 1e-9, "{war} {threat}");
    let mood = |e: &Engine| e.world.country_ids().filter(|x| *x != id("USA") && *x != id("VEN")).map(|x| e.world.diplomacy.score(id("USA"), x)).sum::<f64>();
    let before = mood(&e);
    e.execute(act("USA", "nations.follow_through", json!({"threat": t, "act": true}))).unwrap();
    assert!(mood(&e) < before - 1.0, "other states judge the war: {before} {}", mood(&e));
}

#[test]
fn a_dispute_ends_when_the_other_side_gives_way() {
    let mut e = engine(8);
    months(&mut e, 1);
    let open = |e: &Engine, x: &str| ni_nations::demands::dispute(&e.world, id("CHN"), id(x));
    assert!(open(&e, "PHL") > 0.0 && open(&e, "BRA") == 0.0);
    assert!(e.execute(act("CHN", "nations.demand", json!({"country": "BRA", "demand": "yield_dispute", "means": "sanctions", "months": 3}))).is_err());
    e.execute(act("CHN", "nations.demand", json!({"country": "PHL", "demand": "yield_dispute", "means": "sanctions", "months": 3}))).unwrap();
    let i = e.world.diplomacy.threats.len() - 1;
    ni_nations::diplomacy::comply(&mut e.world, &data(), i);
    assert_eq!(open(&e, "PHL"), 0.0);
    assert!(open(&e, "JPN") > 0.0, "the other disputes stay");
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

#[test]
fn a_sender_reads_the_price_of_a_demand_within_its_stated_error_and_not_the_truth() {
    use demands::{Face, next, price_seen, weigh, yielding};
    let mut e = engine(2);
    months(&mut e, 2);
    let (w, d) = (&e.world, data());
    let field = menace::Field::new(w, &d);
    let mut rows = vec![];
    for from in w.country_ids() {
        for to in w.country_ids().filter(|x| *x != from && w.country(*x).alive() && (w.diplomacy.score(from, *x) < -20.0 || demands::quarrel(w, &d, from, *x) > 0.0)) {
            let Some(best) = weigh(w, &d, &field, from, to).into_iter().max_by(|a, b| a.ask.worth.total_cmp(&b.ask.worth)) else { continue };
            let (q, p) = (best.ask.demand, best.ask.extra);
            let fear = next(w, &d, &field, from, to, q, &p).map_or(0.0, |x| x.fear);
            let seen = price_seen(w, &d, &field, from, to, q, &p, fear, &Face::now(w, from, to));
            let truth = yielding(w, &d, &field, from, to, q, &p);
            rows.push((seen.value - truth, seen.high - seen.value, truth, fear, seen.confidence, best.press));
        }
    }
    let n = rows.len() as f64;
    let mean = |f: &dyn Fn(&(f64, f64, f64, f64, f64, f64)) -> f64| rows.iter().map(f).sum::<f64>() / n;
    let (off, stated) = (mean(&|r| r.0.abs()), mean(&|r| r.1));
    println!("{n} targets of demands: price {:.3}, of which fear of the next demand {:.3}, press {:.3}, off by {off:.3}, stated error {stated:.3}, bias {:.3}, intelligence {:.3}", mean(&|r| r.2), mean(&|r| r.3), mean(&|r| r.5), mean(&|r| r.0), mean(&|r| r.4));
    let mut known: Vec<f64> = rows.iter().map(|r| r.4).collect();
    known.sort_by(f64::total_cmp);
    println!("intelligence by quarters {:.2} {:.2} {:.2}, most {:.2}", known[known.len() / 4], known[known.len() / 2], known[known.len() * 3 / 4], known[known.len() - 1]);
    assert!(mean(&|r| r.4) > 0.05, "the governments have no intelligence on each other");
    let within = mean(&|r| f64::from(u8::from(r.0.abs() <= r.1)));
    println!("within the stated error {within:.3}");
    assert!(n > 100.0 && off <= stated && within < 0.95, "off by {off:.3}, stated {stated:.3}, within {within:.3}");
    assert!(mean(&|r| f64::from(u8::from(r.0.abs() < 1e-9))) < 0.01, "prices are read exactly");
    assert!(mean(&|r| f64::from(u8::from(r.0 > 0.0))) > 0.05 && mean(&|r| f64::from(u8::from(r.0 < 0.0))) > 0.05, "every government errs on the same side");
}

#[test]
fn the_fear_of_an_answer_is_a_price_of_a_threat_and_not_a_bar_to_it() {
    let mut e = engine(1);
    months(&mut e, 2);
    let d = data();
    let field = menace::Field::new(&e.world, &d);
    let (mut weighed, mut feared, mut weak) = (0, 0, 0);
    for me in e.world.country_ids().filter(|c| power::wars_of(&e.world, *c).next().is_none()) {
        for x in e.world.country_ids().filter(|x| *x != me && (e.world.diplomacy.score(me, *x) < -20.0 || demands::quarrel(&e.world, &d, me, *x) > 0.0)) {
            let list = demands::weigh(&e.world, &d, &field, me, x);
            if list.is_empty() { continue; }
            assert!(list.iter().any(|z| z.ask.means == "war"), "{} never weighs force against {}", e.world.country(me).iso3, e.world.country(x).iso3);
            weighed += 1;
            feared += usize::from(ni_military::nuclear::fear(&e.world, me, x) > 0.3);
            weak += usize::from(field.power(me) < field.power(x));
        }
    }
    println!("{weighed} pairs weigh force, {feared} of them under a nuclear answer, {weak} against a stronger state");
    assert!(weighed > 100 && feared > 20 && weak > 20);
    let (india, pakistan) = (id("IND"), id("PAK"));
    let worth = |e: &Engine| demands::war_worth(&e.world, &d, &menace::Field::new(&e.world, &d), india, pakistan, 0.3, 0.0);
    let armed = worth(&e);
    e.world.country_mut(pakistan).military.nukes = 0;
    e.world.country_mut(pakistan).forces.arsenal = Default::default();
    let bare = worth(&e);
    println!("a war of India on Pakistan is worth {armed:.3} against its bombs and {bare:.3} without them");
    assert!(armed < bare - 0.1);
}

#[test]
fn members_of_a_union_answer_each_other_for_themselves_and_can_seek_a_truce() {
    let mut e = engine(8);
    months(&mut e, 2);
    let d = data();
    for (by, on) in [("DEU", "FRA"), ("BEL", "POL")] {
        let ops = [LawOp::Tariff { country: Some(on.into()), good: None, rate: 0.3 }];
        let cause = e.world.cause(Some(id(by)), "cause.law", args! {}, false);
        ni_core::laws::enact(&mut e.world, &d, id(by), &ops, cause);
    }
    let voice = reprisal::voice(&e.world, &reprisal::team(&e.world, id("POL")));
    assert!(voice != id("POL") && voice != id("BEL"));
    e.world.country_mut(id("FRA")).controller = Controller::Player { player: 1 };
    e.world.country_mut(id("POL")).controller = Controller::Player { player: 2 };
    e.step_month(&[]);
    let hurt = |e: &Engine, by: &str, on: &str| reprisal::open(&e.world, id(by), id(on)).next().is_some();
    assert!(hurt(&e, "DEU", "FRA") && hurt(&e, "BEL", "POL"));
    let calls = e.ctx().calls(&e.world, id("POL"));
    let call = calls.iter().find(|c| c.id.starts_with("trade:")).expect("Poland is not asked");
    assert!(call.replies.iter().any(|r| r.id == "duties") && call.replies.iter().any(|r| r.id == "talks"));
    let on = |e: &Engine, by: CountryId, on: &str| e.world.country(by).measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: Some(x), .. } | LawOp::Embargo { country: x, on: true, .. } if x == on));
    e.execute(act("FRA", "nations.trade_answer", json!({"country": "DEU", "way": "duties"}))).unwrap();
    let laid: Vec<String> = e.world.country_ids().filter(|c| on(&e, *c, "DEU")).map(|c| e.world.country(c).iso3.clone()).collect();
    assert!(laid.contains(&"FRA".to_string()) && !laid.contains(&"DEU".to_string()) && !laid.contains(&"POL".to_string()), "{laid:?}");
    assert!(e.world.events.iter().any(|x| x.key == "trade_answer" && x.countries.first() == Some(&id("FRA"))));
    assert!(e.candidates(id("POL")).iter().any(|o| o.action == "nations.trade_talks" && o.params["country"] == "BEL"), "Poland has no way to a truce with Belgium");
    e.execute(act("POL", "nations.trade_answer", json!({"country": "BEL", "way": "duties"}))).unwrap();
    e.step_month(&[]);
    assert!(hurt(&e, "POL", "BEL"));
    match e.world.diplomacy.offers.iter().find(|o| matches!(o.what, OfferKind::Truce) && o.from == id("BEL") && o.to == id("POL")).map(|o| o.id) {
        Some(offer) => e.execute(act("POL", "nations.reply", json!({"offer": offer, "accept": true}))).unwrap(),
        None => e.execute(act("POL", "nations.trade_talks", json!({"country": "BEL"}))).unwrap(),
    };
    assert!(!hurt(&e, "BEL", "POL") && !hurt(&e, "POL", "BEL") && hurt(&e, "DEU", "FRA"), "the talks of two members reach the quarrel of two others");
}

#[test]
fn a_state_that_knows_who_backs_its_rebels_can_ask_him_to_stop() {
    let mut e = engine(9);
    months(&mut e, 1);
    let d = data();
    let (congo, rwanda) = (id("COD"), id("RWA"));
    let asked = json!({"third": "COD"});
    let row = |e: &Engine| e.world.conflict.disputes.iter().any(|q| q.by == congo && q.holder == rwanda && q.kind == "backing");
    let stake = |e: &Engine| demands::stake(&e.world, &d, &menace::Field::new(&e.world, &d), congo, rwanda, "stop_support", &asked);
    assert!(!row(&e) && demands::patron(&e.world, congo, rwanda), "what is known from the start needs no fresh affair");
    let known = stake(&e);
    println!("Congo has at stake in the backing of its rebels {known:?}");
    assert!(known.iter().any(|x| x.0 == "why.demand.rebels" && x.1 == "security" && x.2 > 0.0));
    let price = diplomacy::object_cost(&e.world, &d, congo, rwanda, "stop_support", &asked);
    for m in &mut e.world.conflict.movements { for b in m.backing.iter_mut().filter(|b| b.country == rwanda) { b.known.clear(); } }
    assert!(!demands::patron(&e.world, congo, rwanda) && stake(&e).is_empty(), "a hidden patron is not asked");
    assert_eq!(price, diplomacy::object_cost(&e.world, &d, congo, rwanda, "stop_support", &asked));
}

#[test]
fn a_protector_is_expected_by_what_it_would_gain_and_by_what_it_did() {
    use ni_core::model::nations::Did;
    let mut e = engine(1);
    months(&mut e, 2);
    let d = data();
    let (usa, china, taiwan, japan) = (id("USA"), id("CHN"), id("TWN"), id("JPN"));
    let see = |e: &Engine, friend: CountryId| {
        let (w, f) = (&e.world, menace::Field::new(&e.world, &d));
        let parts = protect::grounds(w, &d, &f, usa, friend, china);
        let h = protect::expected(w, &d, &f, china, friend, china).into_iter().find(|h| h.who == usa).map_or(0.0, |h| h.sure);
        println!("{}: worth {:?} to the United States, China expects them with {h:.2}; {parts:.3?}", w.country(friend).iso3, protect::worth(w, &d, &f, usa, friend, china));
        (protect::worth(w, &d, &f, usa, friend, china).unwrap(), h)
    };
    let (bare, ally) = (see(&e, taiwan), see(&e, japan));
    protect::note(&mut e.world, usa, japan, Did::Stayed);
    let shy = see(&e, japan);
    e.world.diplomacy.deeds.clear();
    protect::note(&mut e.world, usa, japan, Did::Fought);
    let bold = see(&e, japan);
    assert!(shy.1 < ally.1 && ally.1 < bold.1 && shy.0 == ally.0);
    diplomacy::sign(&mut e.world, usa, taiwan, TreatyKind::DefensePact, false, None);
    e.world.diplomacy.deeds.clear();
    let pact = see(&e, taiwan);
    assert!(pact.0 > bare.0 && pact.1 >= bare.1);
}

#[test]
fn an_empty_threat_is_believed_less_by_those_who_know_the_sender() {
    let mut e = engine(1);
    months(&mut e, 2);
    let d = data();
    let (morocco, algeria) = (id("MAR"), id("DZA"));
    let see = |e: &mut Engine, known: f32, gain: f64| {
        e.world.country_mut(morocco).services.intel[algeria.i()] = known;
        let f = menace::Field::new(&e.world, &d);
        demands::credence(&e.world, &d, &f, algeria, morocco, "war", gain, &demands::Face { shown: Some(0.0), ..demands::Face::now(&e.world, algeria, morocco) }, 1.0)
    };
    let word = e.world.diplomacy.resolve[algeria.i()];
    let (empty, meant) = ([0.0, 0.5, 0.9].map(|k| see(&mut e, k, 0.0)), [0.0, 0.5, 0.9].map(|k| see(&mut e, k, 5.0)));
    println!("Morocco, knowing nothing, half and nearly all about Algeria: believes a war for nothing {empty:.2?}, a war for a great prize {meant:.2?}; the word stands at {word:.2}");
    assert!(empty[2] < empty[1] && empty[1] < word && empty[2] < 0.1);
    assert!(meant[2] >= meant[1] && meant[1] > word && meant[2] > 0.9);
    let price = |e: &Engine| demands::humbled(&e.world, &d, morocco);
    let calm = price(&e);
    *e.world.country_mut(morocco).ai.goals.entry("survival".into()).or_insert(0.4) += 0.5;
    assert!(price(&e) > calm + 0.05);
}

#[test]
fn a_region_is_as_dear_to_give_up_as_the_output_it_makes() {
    let mut e = engine(1);
    months(&mut e, 2);
    let d = data();
    let (china, taiwan) = (id("CHN"), id("TWN"));
    let f = menace::Field::new(&e.world, &d);
    let see = |region: &str| { let p = json!({"region": region}); (demands::object_lost(&e.world, &d, china, taiwan, "cede_region", &p), demands::gain(&e.world, &d, &f, china, taiwan, "cede_region", &p)) };
    let (capital, islands) = (see("TWN-TPE"), see("TWN-ISL"));
    println!("Taipei costs Taiwan {:.3} and gives China {:.3}; Penghu and Kinmen {:.3} and {:.3}", capital.0, capital.1, islands.0, islands.1);
    assert!(capital.0 > islands.0 && capital.1 > islands.1);
}

#[test]
fn a_state_counts_what_a_refusal_would_cost_it() {
    use demands::{beaten, blow, object_lost, refusing};
    let mut e = engine(1);
    months(&mut e, 2);
    let d = data();
    let (thailand, cambodia, china) = (id("THA"), id("KHM"), id("CHN"));
    let see = |e: &Engine, means: &str| { let f = menace::Field::new(&e.world, &d); refusing(&e.world, &d, &f, thailand, cambodia, means, "yield_dispute", &json!({})) };
    let lose = |e: &Engine| beaten(&e.world, &d, &menace::Field::new(&e.world, &d), cambodia, thailand);
    let (alone, odds) = (see(&e, "war"), lose(&e));
    let object = object_lost(&e.world, &d, thailand, cambodia, "yield_dispute", &json!({}));
    let [rest, part] = blow(&e.world, &d, &menace::Field::new(&e.world, &d), thailand, cambodia, "war");
    assert!(object > 0.0 && (alone - rest - part * object).abs() < 1e-9 && (part - odds).abs() < 1e-9);
    let kept = e.world.country(cambodia).military.clone();
    let m = &mut e.world.country_mut(cambodia).military;
    m.equipment *= 30.0;
    m.personnel *= 30.0;
    let (strong, held) = (see(&e, "war"), lose(&e));
    e.world.country_mut(cambodia).military = kept;
    let will = |e: &Engine| { let f = menace::Field::new(&e.world, &d); let g = demands::gain(&e.world, &d, &f, thailand, cambodia, "yield_dispute", &json!({})); diplomacy::belief(&e.world, &d, &f, thailand, cambodia, "war", g, &demands::Face::now(&e.world, thailand, cambodia)).sure("war") };
    let bare = will(&e);
    diplomacy::sign(&mut e.world, china, cambodia, TreatyKind::DefensePact, false, None);
    let (guarded, helped, roofed) = (see(&e, "war"), lose(&e), will(&e));
    println!("Cambodia refuses Thailand: war costs it {alone:.3} (loses with {odds:.2}), thirty times stronger {strong:.3} ({held:.2}), with a pact with China {guarded:.3} ({helped:.2}); belief {bare:.3}, under the Chinese bomb {roofed:.3}");
    assert!(strong < alone - 0.05 && held < odds - 0.05 && guarded < alone && helped < odds && roofed < bare);
    let f = menace::Field::new(&e.world, &d);
    let embargo = |on: &str| blow(&e.world, &d, &f, id("USA"), id(on), "sanctions")[0];
    let share = |on: &str| power::trade_share(&e.world, id(on), id("USA"));
    println!("an American embargo costs Mexico {:.3} (share {:.2}) and Kazakhstan {:.3} (share {:.2})", embargo("MEX"), share("MEX"), embargo("KAZ"), share("KAZ"));
    assert!(share("MEX") > 2.0 * share("KAZ") && embargo("MEX") > 1.5 * embargo("KAZ"));
    let ties = blow(&e.world, &d, &f, china, cambodia, "end_aid")[0];
    let none = blow(&e.world, &d, &f, id("NZL"), cambodia, "end_aid")[0];
    println!("the end of the pact with China costs Cambodia {ties:.3}, broken ties with a state without a pact {none:.3}");
    assert!(ties > 0.01 && none < 1e-9);
}
