use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn game(seed: u64, k: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = data().find_country(k).expect("country");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn pol(e: &Engine, c: CountryId) -> &Politics { &e.world.country(c).politics }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn change(e: &mut Engine, c: CountryId, set: &[u8], reason: &str) { let d = data(); ni_politics::government::change(&mut e.world, &Ctx { data: &d, seed: 1, tick: 0, systems: &[] }, c, set.to_vec(), None, reason, None); }
fn ministers(e: &Engine, c: CountryId) -> Vec<(Office, Option<u8>)> { Office::CABINET.iter().filter_map(|o| pol(e, c).holder(*o).map(|x| (*o, e.world.person(x).party))).collect() }

#[test]
fn ministers_of_a_party_that_lost_power_leave_with_it() {
    let (mut e, c) = game(5, "POL");
    let old = pol(&e, c).government.coalition.clone();
    let mut other: Vec<u8> = (0..pol(&e, c).parties.len() as u8).filter(|i| !old.contains(i) && pol(&e, c).parties[*i as usize].seats > 0).collect();
    other.sort_by_key(|i| std::cmp::Reverse(pol(&e, c).parties[*i as usize].seats));
    assert!(ministers(&e, c).iter().any(|x| x.1.is_some_and(|i| old.contains(&i))));
    change(&mut e, c, &other[..2], "election");
    let now = ministers(&e, c);
    assert!(now.len() == Office::CABINET.len() && now.iter().all(|x| x.1.is_none_or(|i| other[..2].contains(&i))), "{now:?}, governing {:?}", &other[..2]);
    let gone = other[1];
    e.world.country_mut(c).politics.capital = 100.0;
    act(&mut e, c, "politics.coalition", json!({"party": format!("party:{}:{gone}", c.0), "join": false})).expect("out of the cabinet");
    let now = ministers(&e, c);
    assert!(now.iter().all(|x| x.1 != Some(gone)), "{now:?}, {gone} was put out");
}
fn see(e: &Engine, c: CountryId, method: &str, params: Value) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, method, &params).unwrap_or_else(|x| panic!("{method}: {x}")) }
fn seats(e: &mut Engine, c: CountryId, shares: &[(u8, f64)]) {
    let co = e.world.country_mut(c);
    let share = |i: usize| shares.iter().find(|x| x.0 as usize == i).map_or(0.0, |x| x.1);
    for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { for (i, x) in g.party_support.iter_mut().enumerate() { *x = share(i); } }
    let p = &mut co.politics;
    let total = p.seats_total as f64;
    for (i, q) in p.parties.iter_mut().enumerate() { let s = share(i); (q.seats, q.polls, q.vote, q.relation, q.outcast, q.taint) = ((s * total).round() as u32, s, s, 0.0, false, 0.0); }
}
fn rivals(e: &Engine, c: CountryId) -> (u8, u8) {
    let p = pol(e, c);
    let l = p.government.coalition[0];
    let mut v: Vec<u8> = (0..p.parties.len() as u8).filter(|i| p.parties[*i as usize].seats > 0).collect();
    let near = |i: u8| view_distance(&p.parties[l as usize].views, &p.parties[i as usize].views);
    v.sort_by(|a, b| near(*b).total_cmp(&near(*a)));
    (l, v[0])
}
fn clean(v: &Value) {
    match v {
        Value::String(s) => assert!(!["{", "#why", "why.", "call.", "reply.", "lapse.", "politics."].iter().any(|k| s.contains(k)), "{s}"),
        Value::Array(l) => l.iter().for_each(clean),
        Value::Object(m) => m.iter().filter(|x| !matches!(x.0.as_str(), "ref" | "ops" | "action" | "id" | "params")).for_each(|x| clean(x.1)),
        _ => {}
    }
}

#[test]
fn a_player_whose_government_loses_an_election_leads_the_next_one_with_every_order_open() {
    let (mut e, c) = game(5, "POL");
    let (old, new) = rivals(&e, c);
    let before: Vec<String> = e.actions().map(|x| x.id.clone()).collect();
    let now = e.world.date;
    e.world.country_mut(c).politics.next_election = Some(now.plus(1));
    for _ in 0..12 {
        if pol(&e, c).government.coalition[0] != new { seats(&mut e, c, &[(new, 0.6), (old, 0.4)]); }
        e.step_month(&[]);
        if pol(&e, c).government.coalition[0] == new && pol(&e, c).forming.is_none() { break; }
    }
    let p = pol(&e, c);
    assert!(p.government.coalition[0] == new && !p.governing(old), "{:?} forming {:?}, {:?}", p.government.coalition, p.forming, p.parties.iter().map(|q| q.seats).collect::<Vec<_>>());
    assert!(e.world.country(c).played());
    let call = ni_cabinet::inbox::open(&e.world, &e.ctx(), c).into_iter().find(|x| x.call.id.starts_with("mandate:")).expect("nobody tells the player of the change").call;
    assert!(ni_cabinet::inbox::stops(&e.world, &e.ctx(), c).contains(&call.id), "the turn goes on without the news");
    for lang in ["pl", "en"] {
        let v = see(&e, c, "politics.mandate", json!({"lang": lang}));
        clean(&v);
        assert!(v["passed"] == true && v["parties"][0]["party"]["id"] == new && v["parties"][0]["lead"] == true && !v["before"]["fall"].as_str().unwrap().is_empty(), "{v}");
        assert!(v["out"].as_array().unwrap().iter().any(|x| x["party"]["id"] == old && x["side"] == -1), "{}", v["out"]);
        assert!(!v["voters"].as_array().unwrap().is_empty() && v["voters"][0]["count"]["yes"].is_u64(), "{}", v["voters"]);
        let v = see(&e, c, "cabinet.inbox", json!({"lang": lang}));
        clean(v["calls"].as_array().unwrap().iter().find(|x| x["id"] == call.id).unwrap());
    }
    act(&mut e, c, "cabinet.decide", json!({"call": call.id, "reply": "take"})).expect("answered");
    assert!(!ni_cabinet::inbox::open(&e.world, &e.ctx(), c).iter().any(|x| x.call.id == call.id));
    assert_eq!(before, e.actions().map(|x| x.id.clone()).collect::<Vec<_>>());
    e.world.country_mut(c).politics.capital = 100.0;
    act(&mut e, c, "politics.address", json!({"topic": "reform"})).expect("a word to the nation");
    act(&mut e, c, "politics.dismiss", json!({"office": "finance"})).expect("a minister dismissed");
    let wish = see(&e, c, "politics.wishes", json!({"party": new}))[0]["ops"].clone();
    act(&mut e, c, "politics.bill", json!({"title": "", "ops": wish})).expect("a bill of the new programme");
}

#[test]
fn a_bill_of_the_old_programme_meets_the_new_chamber() {
    let (mut e, c) = game(5, "POL");
    let (old, new) = rivals(&e, c);
    seats(&mut e, c, &[(old, 0.6), (new, 0.4)]);
    e.world.country_mut(c).politics.government.coalition = vec![old];
    let list = see(&e, c, "politics.wishes", json!({"party": old}));
    let ops = list.as_array().unwrap().iter().map(|x| &x["ops"]).find(|o| { let o: Vec<ni_core::laws::LawOp> = serde_json::from_value((*o).clone()).unwrap(); ni_politics::ideology(&e.world, &data(), c, &o, &pol(&e, c).parties[new as usize].views, Some(new)) < 0.0 }).expect("the two programmes agree on everything").clone();
    let count = |e: &Engine| see(e, c, "politics.forecast", json!({"ops": ops}))["forecast"].clone();
    let first = count(&e);
    seats(&mut e, c, &[(old, 0.4), (new, 0.6)]);
    change(&mut e, c, &[new], "election");
    let after = count(&e);
    println!("the same bill: {} of {} votes under the old government, {} under the new", first["yes"], first["needed"], after["yes"]);
    assert!(first["yes"].as_u64() >= first["needed"].as_u64() && after["yes"].as_u64() < after["needed"].as_u64(), "{first} {after}");
    e.world.country_mut(c).politics.capital = 100.0;
    act(&mut e, c, "politics.bill", json!({"title": "old", "ops": ops})).expect("the bill can still be sent");
    let b = pol(&e, c).bills.last().unwrap().id;
    assert_eq!(see(&e, c, "politics.bill", json!({"bill": b}))["forecast"]["yes"], after["yes"], "the count shown before the bill was sent is not the count of the bill");
}

#[test]
fn what_a_partner_will_do_is_told_before_the_deed() {
    let (mut e, c) = game(5, "POL");
    let (old, _) = rivals(&e, c);
    let partner = (0..pol(&e, c).parties.len() as u8).find(|i| *i != old && pol(&e, c).parties[*i as usize].seats > 0).unwrap();
    seats(&mut e, c, &[(old, 0.4), (partner, 0.35)]);
    change(&mut e, c, &[old, partner], "election");
    let now = e.world.date;
    let ops: Vec<ni_core::laws::LawOp> = serde_json::from_value(see(&e, c, "politics.wishes", json!({"party": partner}))[0]["ops"].clone()).unwrap();
    e.world.country_mut(c).politics.pledges = vec![Pledge { to: Some(partner), who: None, what: PledgeKind::Law { ops: ops.clone() }, made: now, due: now.plus(9), kept: None }];
    let d = data();
    let pull = |e: &Engine| ni_politics::tenure::case(&e.world, &d, c, partner, ni_politics::tenure::rival(pol(e, c), &ni_politics::tenure::book(&d).w).map(|x| x.1).as_deref()).value;
    let said = see(&e, c, "politics.mandate", json!({}))["parties"].as_array().unwrap().iter().find(|x| x["party"]["id"] == partner).unwrap().clone();
    assert!((said["pull"].as_f64().unwrap() - pull(&e)).abs() < 1e-9 && said["broken_pull"].as_f64() > said["pull"].as_f64(), "{said}");
    e.world.country_mut(c).politics.pledges[0].due = now;
    ni_politics::government::pledges(&mut e.world, &Ctx { data: &d, seed: 1, tick: 0, systems: &[] }, c);
    assert_eq!(pol(&e, c).pledges[0].kept, Some(false));
    assert!((said["broken_pull"].as_f64().unwrap() - pull(&e)).abs() < 1e-9, "told {}, came {}", said["broken_pull"], pull(&e));
    e.world.country_mut(c).politics.pledges[0].kept = None;
    let felt = |e: &Engine, ops: &Value| see(e, c, "politics.forecast", json!({"ops": ops}))["felt"].as_array().unwrap().iter().find(|x| x["party"]["id"] == partner).unwrap().clone();
    let kept = felt(&e, &json!(ops));
    assert!(kept["after"].as_f64() < kept["now"].as_f64() && !kept["keeps"].as_array().unwrap().is_empty(), "{kept}");
}
