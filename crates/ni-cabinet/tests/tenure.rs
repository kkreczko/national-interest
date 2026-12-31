use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game(seed: u64, k: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn pol(e: &Engine, c: CountryId) -> &Politics { &e.world.country(c).politics }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn news(e: &Engine, c: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == format!("politics.{key}") && x.countries.contains(&c)).count() }
fn log(e: &Engine, c: CountryId) -> String { let p = pol(e, c); format!("{:?} forming {:?} next {:?} {:?} | {}", p.government.coalition, p.forming, p.next_election, p.tenure, e.world.events.iter().filter(|x| x.key.starts_with("politics.") && x.countries.contains(&c)).map(|x| format!("{}-{} {} {:?}", x.date.month(), x.date.year(), x.key, x.args.get("reason"))).collect::<Vec<_>>().join("; ")) }
fn asked(e: &Engine, c: CountryId, kind: &str) -> Option<Petition> { pol(e, c).audience.open().find(|p| p.kind == kind).cloned() }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn answer(e: &mut Engine, c: CountryId, n: u32, reply: &str) { e.world.country_mut(c).politics.capital = 100.0; act(e, c, "cabinet.decide", json!({"call": format!("ask:{n}"), "reply": reply})).unwrap_or_else(|x| panic!("{reply}: {x}")); }
fn view(e: &Engine, c: CountryId) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "politics.tenure", &json!({})).expect("tenure") }
fn words(e: &Engine, c: CountryId, n: u32) {
    for lang in ["en", "pl"] {
        let v = e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).unwrap();
        let x = v["calls"].as_array().unwrap().iter().find(|x| x["id"] == format!("ask:{n}")).unwrap_or_else(|| panic!("not in the inbox: {v}"));
        let mut all: Vec<&str> = ["title", "text", "lapse"].iter().map(|k| x[*k].as_str().unwrap()).collect();
        all.extend(x["why"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()));
        all.extend(x["replies"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()));
        for s in all { assert!(!s.is_empty() && !s.contains('{') && !s.contains('#') && !["call.", "reply.", "lapse.", "why.", "motion.", "politics."].iter().any(|k| s.contains(k)), "{lang}: {s}"); }
        assert!((2..=4).contains(&x["replies"].as_array().unwrap().len()) && !x["why"].as_array().unwrap().is_empty(), "{x}");
    }
}
fn cabinet(e: &mut Engine, c: CountryId, shares: &[f64], set: &[u8]) {
    let p = &mut e.world.country_mut(c).politics;
    let total = p.seats_total as f64;
    for (i, q) in p.parties.iter_mut().enumerate() { let s = shares.get(i).copied().unwrap_or(0.0); q.seats = (s * total).round() as u32; q.polls = s; q.vote = s; q.taint = 0.0; }
    p.government.coalition = set.to_vec();
    p.portfolio.retain(|x| set.contains(&x.1));
    p.pledges.clear();
    p.tenure.books.clear();
    if p.tenure.bench.is_none() { p.tenure.mine = Some(set[0]); }
    for q in &mut p.parties { q.relation = 0.0; }
    for i in set { p.parties[*i as usize].relation = 0.7; }
}
fn mood(e: &mut Engine, c: CountryId, x: f64) { let co = e.world.country_mut(c); for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { g.approval = x; } co.politics.approval = x; }
fn far(e: &mut Engine, c: CountryId, i: u8, x: f64) { e.world.country_mut(c).politics.parties[i as usize].views = [x; 4]; }

#[test]
fn a_partner_near_the_line_stays_and_a_betrayed_one_leaves() {
    let run = |sore: f64| {
        let (mut e, c) = game(3, "EST");
        cabinet(&mut e, c, &[0.4, 0.2, 0.4], &[0, 1]);
        let line = pol(&e, c).parties[0].views.map(|x| x + if x > 0.0 { -0.35 } else { 0.35 });
        e.world.country_mut(c).politics.parties[1].views = line;
        e.world.country_mut(c).politics.next_election = Some(e.world.date.plus(40));
        e.world.country_mut(c).politics.tenure.books.insert(1, PartnerBook { sore, ..Default::default() });
        months(&mut e, 3);
        println!("{}", log(&e, c));
        (pol(&e, c).governing(1), news(&e, c, "coalition_exit"))
    };
    assert_eq!(run(0.0), (true, 0));
    assert_eq!(run(2.0), (false, 1));
}

#[test]
fn a_compromise_is_written_down_and_can_be_kept_or_broken() {
    let run = |keep: bool| {
        let (mut e, c) = game(4, "POL");
        let i = pol(&e, c).government.coalition[1];
        for _ in 0..14 {
            e.world.country_mut(c).politics.parties[i as usize].relation = 0.0;
            if asked(&e, c, "coalition").is_some_and(|p| p.by == EntityRef::Party(c, i)) { break; }
            e.world.country_mut(c).politics.audience.list.retain(|p| p.kind != "coalition");
            e.step_month(&[]);
        }
        let x = e.world.country(c).politics.audience.open().find(|p| p.kind == "coalition" && p.by == EntityRef::Party(c, i)).cloned().unwrap_or_else(|| panic!("{}", log(&e, c)));
        words(&e, c, x.id);
        answer(&mut e, c, x.id, "part");
        let made = pol(&e, c).pledges.iter().find(|p| p.to == Some(i)).cloned().unwrap_or_else(|| panic!("{x:?} {}", log(&e, c)));
        assert!(made.kept.is_none() && made.due > e.world.date);
        for q in &mut e.world.country_mut(c).politics.parties { q.relation = q.relation.max(0.6); }
        let now = e.world.date;
        let held = LawOp::SetPolicy { policy: "vat".into(), value: e.world.country(c).enacted(&data(), data().policy("vat")) };
        let y = e.world.country_mut(c).politics.pledges.iter_mut().find(|p| p.to == Some(i)).unwrap();
        if keep { y.what = PledgeKind::Law { ops: vec![held] }; } else { y.due = now; }
        e.step_month(&[]);
        (news(&e, c, "pledge_kept_partner"), news(&e, c, "pledge_broken"))
    };
    assert_eq!(run(true), (1, 0));
    assert_eq!(run(false), (0, 1));
}

fn minority(iso: &str) -> (Engine, CountryId) {
    let (mut e, c) = game(5, iso);
    cabinet(&mut e, c, &[0.3, 0.35, 0.35], &[0]);
    far(&mut e, c, 0, -0.7);
    far(&mut e, c, 1, 0.5);
    far(&mut e, c, 2, 0.5);
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    for i in 1..3 { p.parties[i].relation = -0.7; p.parties[i].outcast = false; }
    p.next_election = Some(now.plus(40));
    p.government.since = now.plus(-12);
    p.anchors.remove("fallen");
    mood(&mut e, c, 0.3);
    (e, c)
}

#[test]
fn a_player_loses_power_in_the_chamber_and_can_take_it_back_from_opposition() {
    let (mut e, c) = minority("NOR");
    e.step_month(&[]);
    let x = asked(&e, c, "motion").expect("a motion is announced");
    words(&e, c, x.id);
    assert!(news(&e, c, "motion_tabled") == 1 && x.args["votes"].as_u64() >= x.args["needed"].as_u64());
    months(&mut e, 3);
    assert!(news(&e, c, "motion_carried") == 1, "{:?}", pol(&e, c).tenure.counts);
    for _ in 0..5 { if asked(&e, c, "lost").is_some() { break; } e.step_month(&[]); }
    assert!(!pol(&e, c).governing(0), "{:?} {:?}", pol(&e, c).government.coalition, pol(&e, c).forming);
    let y = asked(&e, c, "lost").unwrap_or_else(|| panic!("{}", log(&e, c)));
    words(&e, c, y.id);
    answer(&mut e, c, y.id, "yes");
    assert!(!e.world.country(c).played() && e.world.country(c).human());
    assert!(act(&mut e, c, "politics.address", json!({"topic": "reform"})).unwrap_err().contains("opposition"));
    assert_eq!(view(&e, c)["bench"]["id"], 0);
    let l = pol(&e, c).government.coalition[0];
    cabinet(&mut e, c, &[0.45, 0.2, 0.35], &[l]);
    far(&mut e, c, 0, 0.4);
    let now = e.world.date;
    { let p = &mut e.world.country_mut(c).politics; for q in &mut p.parties { q.relation = -0.7; } p.government.since = now.plus(-12); p.tenure.quiet = None; p.tenure.motion = None; p.tenure.voice = 100.0; p.forming = None; p.next_election = Some(now.plus(30)); }
    mood(&mut e, c, 0.3);
    let third = (1..3u8).find(|i| *i != l).unwrap();
    e.world.country_mut(c).politics.parties[third as usize].core = [0.4; 4];
    act(&mut e, c, "politics.accord", json!({"party": format!("party:{}:{third}", c.0)})).expect("talks");
    act(&mut e, c, "politics.motion", json!({})).expect("a motion from the opposition");
    months(&mut e, 3);
    assert_eq!(news(&e, c, "government_fall"), 2, "{}", log(&e, c));
    for _ in 0..12 { e.step_month(&[]); if e.world.country(c).played() { break; } }
    assert!(e.world.country(c).played() && government(&e, c) == 0 && news(&e, c, "back_in_power") == 1, "{:?} forming {:?}", pol(&e, c).government.coalition, pol(&e, c).forming);
}
fn government(e: &Engine, c: CountryId) -> u8 { pol(e, c).government.coalition[0] }

#[test]
fn a_party_outside_offers_the_missing_majority() {
    let (mut e, c) = game(8, "NOR");
    cabinet(&mut e, c, &[0.4, 0.2, 0.4], &[0]);
    far(&mut e, c, 2, 0.9);
    let near = pol(&e, c).parties[0].views.map(|x| x + if x > 0.0 { -0.3 } else { 0.3 });
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    p.parties[1].views = near;
    p.parties[1].relation = 0.5;
    p.parties[1].outcast = false;
    p.next_election = Some(now.plus(40));
    mood(&mut e, c, 0.55);
    e.step_month(&[]);
    let x = asked(&e, c, "enter").unwrap_or_else(|| panic!("{}", log(&e, c)));
    words(&e, c, x.id);
    answer(&mut e, c, x.id, "yes");
    assert!(pol(&e, c).governing(1) && news(&e, c, "coalition_join") == 1);
}

#[test]
fn a_constructive_motion_needs_a_successor() {
    let run = |united: bool| {
        let (mut e, c) = minority("DEU");
        if !united { far(&mut e, c, 1, 1.0); far(&mut e, c, 2, -1.0); let p = &mut e.world.country_mut(c).politics; p.parties[1].outcast = true; }
        months(&mut e, 1);
        for q in &mut e.world.country_mut(c).politics.parties[1..3] { q.relation = -0.7; }
        months(&mut e, 3);
        (news(&e, c, "motion_carried"), government(&e, c), pol(&e, c).forming.is_some())
    };
    let (n, lead, gap) = run(true);
    assert!(n == 1 && lead != 0 && !gap, "the successor takes over at once: {n} {lead} {gap}");
    assert_eq!(run(false).0, 0);
}

#[test]
fn a_government_without_a_budget_cannot_raise_spending() {
    let (mut e, c) = minority("POL");
    e.world.country_mut(c).politics.tenure.rolled = true;
    let up = e.world.country(c).policy(data().policy("spend_health")) + 0.01;
    let bill = |e: &mut Engine, v: f64| { e.world.country_mut(c).politics.capital = 100.0; act(e, c, "politics.bill", json!({"title": "Health", "ops": [LawOp::SetPolicy { policy: "spend_health".into(), value: v }]})) };
    assert!(bill(&mut e, up).unwrap_err().contains("budget"));
    assert!(bill(&mut e, up - 0.02).is_ok());
}

#[test]
fn a_defeated_budget_brings_the_government_down_where_the_rules_say_so() {
    let run = |iso: &str| {
        let (mut e, c) = minority(iso);
        let now = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        p.tenure.budget = Some(now);
        p.tenure.quiet = Some(now.plus(12));
        months(&mut e, 4);
        (news(&e, c, "budget_defeated"), pol(&e, c).past.iter().any(|g| g.fall.as_deref() == Some("budget")) || pol(&e, c).anchors.get("fall") == Some(&5.0), pol(&e, c).tenure.rolled)
    };
    let (a, fell, _) = run("SWE");
    assert!(a == 1 && fell, "{a} {fell}");
    let (b, fell, rolled) = run("POL");
    assert!(b >= 1 && !fell && rolled, "{b} {fell} {rolled}");
}

#[test]
fn constitutions_differ_on_early_elections() {
    let run = |iso: &str| { let (mut e, c) = game(6, iso); let now = e.world.date; let p = &mut e.world.country_mut(c).politics; p.next_election = Some(now.plus(30)); p.elections.clear(); p.capital = 100.0; act(&mut e, c, "politics.early_election", json!({})) };
    assert!(run("GBR").is_ok());
    assert!(run("NOR").unwrap_err().contains("does not allow"));
    assert!(run("DEU").unwrap_err().contains("lost its confidence"));
    assert!(run("POL").unwrap_err().contains("dissolve itself"));
}

#[test]
fn one_party_with_a_majority_is_safe_in_the_chamber() {
    let (mut e, c) = game(7, "GBR");
    cabinet(&mut e, c, &[0.55, 0.25, 0.2], &[0]);
    mood(&mut e, c, 0.2);
    let v = view(&e, c);
    assert_eq!((v["type"].as_str(), v["count"]["falls"].as_bool()), (Some("single_majority"), Some(false)));
    months(&mut e, 6);
    assert_eq!(news(&e, c, "motion_carried"), 0);
}

fn alone(seed: u64) -> (Engine, CountryId) {
    let (mut e, c) = game(seed, "SWE");
    cabinet(&mut e, c, &[0.4, 0.25, 0.35], &[0]);
    e.world.country_mut(c).politics.parties[0].views = [0.0; 4];
    far(&mut e, c, 1, 0.34);
    far(&mut e, c, 2, -0.9);
    e.world.country_mut(c).politics.next_election = Some(e.world.date.plus(44));
    let since = e.world.date.plus(-1);
    e.world.country_mut(c).politics.forming = Some(since);
    e.step_month(&[]);
    (e, c)
}

#[test]
fn a_cabinet_without_a_majority_buys_votes_from_outside_with_promises() {
    let (e, c) = alone(5);
    println!("{}", log(&e, c));
    let p = pol(&e, c);
    assert_eq!(p.government.coalition, vec![0]);
    let b = p.tenure.backers.get(&1).expect("no support from outside");
    let open = p.pledges.iter().filter(|x| x.to == Some(1)).count();
    assert!(b.price >= 1 && open == b.price as usize, "{} promises for a price of {}", open, b.price);
    assert_eq!(news(&e, c, "support_agreed"), 1);
    let v = view(&e, c);
    let x = v["count"]["voters"].as_array().unwrap().iter().find(|x| x["party"]["id"] == 1).unwrap().clone();
    assert!(x["side"].as_i64().unwrap() > 0 && x["backing"]["price"] == b.price, "{x}");
}

#[test]
fn broken_promises_end_the_support_and_kept_ones_do_not() {
    let run = |sore: f64| {
        let (mut e, c) = alone(5);
        assert!(pol(&e, c).tenure.backers.contains_key(&1), "{}", log(&e, c));
        for _ in 0..4 {
            let p = &mut e.world.country_mut(c).politics;
            p.tenure.books.insert(1, PartnerBook { sore, ..Default::default() });
            for x in p.pledges.iter_mut().filter(|x| x.to == Some(1)) { x.due = Date::new(2100, 1); }
            e.step_month(&[]);
        }
        println!("{}", log(&e, c));
        (pol(&e, c).tenure.backers.contains_key(&1), news(&e, c, "support_withdrawn"))
    };
    assert_eq!(run(0.0), (true, 0));
    assert_eq!(run(2.0), (false, 1));
}

#[test]
fn an_accord_decides_between_two_cabinets_the_partner_would_accept() {
    let run = |accord: f64, rival: bool| {
        let (mut e, c) = game(9, "NOR");
        cabinet(&mut e, c, &[0.45, 0.2, 0.35], &[1]);
        e.world.country_mut(c).politics.tenure.mine = Some(0);
        act(&mut e, c, "politics.opposition", json!({"on": true})).expect("out of power");
        assert_eq!(pol(&e, c).tenure.bench, Some(0));
        let now = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        for (i, v) in [0.2, 0.49, 0.47].into_iter().enumerate() { p.parties[i].views = [v; 4]; }
        for q in &mut p.parties { q.relation = 0.0; q.outcast = false; q.taint = 0.0; }
        p.parties[1].banned = !rival;
        p.next_election = Some(now.plus(30));
        p.tenure.accords.clear();
        if accord > 0.0 { p.tenure.accords.insert(2, accord); }
        p.forming = Some(now);
        for _ in 0..4 {
            if let Some(x) = asked(&e, c, "join") { answer(&mut e, c, x.id, "yes"); }
            e.step_month(&[]);
            if pol(&e, c).forming.is_none() { break; }
        }
        (pol(&e, c).government.coalition.clone(), log(&e, c))
    };
    let (closer, text) = run(0.0, true);
    assert!(closer.contains(&2) && closer.contains(&1) && !closer.contains(&0), "without an accord the closer views win: {text}");
    let (open, text) = run(0.0, false);
    assert!(open.contains(&0) && open.contains(&2), "the third party would sit with the player anyway: {text}");
    let (kept, text) = run(0.5, true);
    assert!(kept.contains(&0) && kept.contains(&2), "the accord decides: {text}");
}

#[test]
fn a_cabinet_takes_only_the_votes_it_needs_and_from_those_whose_voters_are_near() {
    let run = |near: usize, away: usize| {
        let mut e = ni_server::new_engine(data(), 5, "en");
        let c = id("SWE");
        e.step_month(&[]);
        let shares = [0.4, 0.13, 0.28, 0.13, 0.06];
        cabinet(&mut e, c, &shares, &[0]);
        for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { for (i, x) in g.party_support.iter_mut().enumerate() { *x = shares.get(i).copied().unwrap_or(0.0); } }
        for i in 0..5 { far(&mut e, c, i, [0.0, 0.25, 0.25, -0.25, 0.4][i as usize]); }
        let now = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        for q in &mut p.parties { (q.core, q.outcast) = (q.views, false); }
        p.parties[near].core = [0.0; 4];
        p.parties[away].core = [0.7; 4];
        (p.forming, p.government.since, p.next_election) = (None, now.plus(-3), Some(now.plus(40)));
        for _ in 0..3 { if pol(&e, c).tenure.backers.is_empty() { e.step_month(&[]); } }
        println!("{}", log(&e, c));
        (pol(&e, c).tenure.backers.keys().copied().collect::<Vec<u8>>(), e, c)
    };
    let (list, mut e, c) = run(1, 3);
    assert_eq!(list, vec![1], "one party makes the majority and the main rival is not asked");
    e.world.country_mut(c).politics.parties[1].core = [-0.34; 4];
    e.step_month(&[]);
    assert!(pol(&e, c).parties[1].drivers.get("why.party.backing").is_some_and(|x| *x < 0.0), "its voters do not mind: {:?}", pol(&e, c).parties[1].drivers);
    assert_eq!(run(3, 1).0, vec![3], "a party whose voters are far leaves the place to another");
}

fn talks(e: &mut Engine, c: CountryId, views: [f64; 5], outcast: &[usize]) {
    let shares = [0.3, 0.3, 0.15, 0.12, 0.13];
    cabinet(e, c, &shares, &[0]);
    for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { for (i, x) in g.party_support.iter_mut().enumerate() { *x = shares.get(i).copied().unwrap_or(0.0); } }
    for (i, v) in views.into_iter().enumerate() { far(e, c, i as u8, v); }
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    for q in &mut p.parties { (q.core, q.outcast) = (q.views, false); }
    for i in outcast { p.parties[*i].outcast = true; }
    (p.next_election, p.forming) = (Some(now.plus(44)), Some(now));
    p.anchors.remove("fallen");
}

#[test]
fn every_month_of_talks_is_told_with_those_who_refuse_and_why() {
    let (mut e, c) = game(5, "POL");
    talks(&mut e, c, [-0.9, 0.9, 0.9, 0.9, 0.9], &[1, 4]);
    for i in [2, 3] { e.world.country_mut(c).politics.parties[i].relation = -1.0; }
    months(&mut e, 4);
    println!("{}", log(&e, c));
    let told: Vec<Event> = e.world.events.iter().filter(|x| x.key == "politics.talks" && x.countries.contains(&c)).cloned().collect();
    assert!(told.len() >= 2 && news(&e, c, "talks_failed") == 1, "{}", told.len());
    for x in &told {
        assert_eq!(x.args["party"], json!(EntityRef::Party(c, 0)));
        let refused = x.args["refused"].as_array().expect("somebody refused");
        assert!(refused.iter().all(|r| r["party"] != x.args["party"] && r["why"] != json!("")), "{refused:?}");
        for lang in ["pl", "en"] {
            let text = e.world.render(&data(), lang, "event.politics.talks.body", &x.args);
            let name = e.world.name(&data(), serde_json::from_value(refused[0]["party"].clone()).unwrap(), lang);
            assert!(text.contains(&format!("{name} (")) && !text.contains(['{', '#', '[']) && !text.contains("why."), "{text}");
        }
    }
}

#[test]
fn partners_agree_by_their_own_price_and_two_ends_do_not_sit_together() {
    let run = |outgoing: u8, third: f64, shunned: &[usize]| {
        let (mut e, c) = game(5, "POL");
        talks(&mut e, c, [0.0, 0.9, third, -0.3, 0.9], shunned);
        let p = &mut e.world.country_mut(c).politics;
        p.government.coalition = vec![outgoing];
        p.parties[2].relation = -0.7;
        for _ in 0..3 { if pol(&e, c).forming.is_some() { e.step_month(&[]); } }
        println!("{}", log(&e, c));
        let p = pol(&e, c);
        (p.forming.is_none(), p.government.coalition.clone(), p.pledges.iter().filter(|x| x.to == Some(2)).count(), news(&e, c, "partner_terms"))
    };
    let (formed, set, laws, told) = run(0, 0.44, &[1, 4]);
    assert!(formed && set == vec![0, 2, 3], "{set:?}");
    assert!(laws > 0 && told > 0, "a partner with old wrongs asks for laws: {laws} {told}");
    let (formed, set, fewer, _) = run(1, 0.44, &[1, 4]);
    assert!(formed && set == vec![0, 2, 3], "{set:?}");
    assert!(fewer < laws, "bad blood with the cabinet that leaves is no debt of the next one: {fewer} {laws}");
    let (_, _, more, _) = run(1, 0.9, &[1, 4]);
    assert!(more > fewer, "the price grows with the distance to the partners: {more} {fewer}");
    let (_, set, ..) = run(1, 0.9, &[]);
    assert!(!(set.contains(&2) && set.contains(&3)), "parties from both ends sit together: {set:?}");
}

#[test]
fn a_state_with_the_enemy_on_its_soil_votes_only_after_the_war() {
    let run = |iso: &str, over: bool| {
        let mut e = ni_server::new_engine(data(), 5, "en");
        let c = id(iso);
        let (due, foe) = (e.world.date.plus(4), id("RUS"));
        if iso != "UKR" { let i = e.world.wars.iter().position(|x| x.until.is_none() && x.defenders.contains(&id("UKR"))).expect("war"); e.world.wars[i].defenders.push(c); e.world.country_mut(c).regions[0].occupied_by = Some(foe); }
        let start = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        if iso != "UKR" { p.emergency = Some(start); }
        assert!(p.emergency.is_some(), "{iso} starts under a law of emergency");
        p.next_election = Some(due);
        if let Some(x) = p.presidency.as_mut() { x.next = due; }
        for _ in 0..3 { e.step_month(&[]); }
        if over { let now = e.world.date; for x in e.world.wars.iter_mut().filter(|x| x.defenders.contains(&c)) { x.until = Some(now); } }
        for _ in 0..if over { 9 } else { 4 } { e.step_month(&[]); }
        let p = pol(&e, c);
        (p.elections.iter().any(|x| x.date > start), p.emergency.is_some())
    };
    assert_eq!(run("UKR", false), (false, true));
    assert_eq!(run("UKR", true), (true, false));
    assert!(run("USA", false).0, "the constitution of the United States knows no delay of a vote");
}

fn table(e: &Engine, c: CountryId, params: Value) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "politics.talks", &params).expect("talks") }
fn after_a_vote(seed: u64, views: [f64; 5], bench: bool) -> (Engine, CountryId) {
    let (mut e, c) = game(seed, "POL");
    talks(&mut e, c, views, &[1, 4]);
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    p.forming = Some(now.plus(-1));
    p.tenure.mine = Some(0);
    if bench { (p.tenure.bench, p.government.coalition) = (Some(0), vec![1]); }
    (e, c)
}
fn promised(e: &Engine, c: CountryId) -> Vec<(Option<u8>, String)> { pol(e, c).pledges.iter().filter(|x| x.to.is_some()).map(|x| (x.to, format!("{:?}", x.what))).collect() }

#[test]
fn a_player_with_the_task_forms_the_cabinet_a_played_party_would_and_none_that_a_partner_refuses() {
    for bench in [false, true] {
        let near = [0.0, 0.9, 0.3, -0.3, 0.9];
        let (mut silent, c) = after_a_vote(5, near, bench);
        silent.step_month(&[]);
        let (mut e, _) = after_a_vote(5, near, bench);
        let v = table(&e, c, json!({}));
        assert_eq!((v["phase"].as_str(), v["role"].as_str()), (Some("open"), Some("task")), "{v}");
        assert!(ni_cabinet::inbox::stops(&e.world, &e.ctx(), c).iter().any(|x| x.starts_with("task:")), "the game does not wait for the player");
        let best = v["advice"].clone();
        let all = table(&e, c, json!({"parties": [0, 1, 2, 3]}));
        assert!(!all["verdict"]["agreed"].as_bool().unwrap() && !all["verdict"]["refused"].as_array().unwrap().is_empty(), "{}", all["verdict"]);
        let before = e.world.country(c).politics.government.since;
        act(&mut e, c, "politics.form_cabinet", json!({"parties": [0, 1, 2, 3]})).expect("asked");
        assert!(pol(&e, c).forming.is_some() && pol(&e, c).government.since == before, "a cabinet that a partner refused was formed");
        act(&mut e, c, "politics.form_cabinet", best).expect("formed");
        assert!(pol(&e, c).forming.is_none() && pol(&e, c).tenure.bench.is_none());
        let (mut now, _) = after_a_vote(5, near, bench);
        let d = data();
        ni_politics::government::negotiate(&mut now.world, &Ctx { data: &d, seed: 5, tick: 0, systems: &[] }, c);
        assert_eq!(pol(&e, c).government.coalition, pol(&now, c).government.coalition, "{}", log(&e, c));
        assert_eq!(promised(&e, c), promised(&now, c));
        assert_eq!(pol(&e, c).tenure.backers.len(), pol(&now, c).tenure.backers.len());
        e.step_month(&[]);
        assert_eq!(pol(&e, c).government.coalition, pol(&silent, c).government.coalition, "{}", log(&e, c));
    }
}

#[test]
fn a_partner_is_not_had_for_fewer_laws_than_it_asks() {
    let (mut e, c) = after_a_vote(5, [0.0, 0.9, 0.44, -0.3, 0.9], false);
    let p = &mut e.world.country_mut(c).politics;
    p.parties[2].relation = -0.7;
    p.forming = p.forming.map(|d| d.plus(-1));
    let v = table(&e, c, json!({}));
    let best = v["advice"].clone();
    let laws = best["laws"].as_array().unwrap().clone();
    assert!(!laws.is_empty(), "nobody asks for a law: {v}");
    act(&mut e, c, "politics.form_cabinet", json!({"parties": best["parties"], "laws": laws[1..]})).expect("asked");
    let bid = pol(&e, c).tenure.bid.clone().expect("no answer kept");
    assert!(pol(&e, c).forming.is_some() && bid.refused.iter().any(|x| x.why == "price"), "{bid:?}");
    assert!(act(&mut e, c, "politics.form_cabinet", json!({"parties": best["parties"], "laws": [{"party": 2, "ops": []}]})).is_err());
    act(&mut e, c, "politics.form_cabinet", best.clone()).expect("formed");
    assert!(pol(&e, c).forming.is_none() && promised(&e, c).len() == laws.len(), "{}", log(&e, c));
}

#[test]
fn a_silent_player_changes_nothing_and_one_who_talks_is_waited_for() {
    let near = [0.0, 0.9, 0.3, -0.3, 0.9];
    let run = |human: bool, ask: Option<Value>| {
        let (mut e, c) = after_a_vote(6, near, false);
        if !human { e.world.country_mut(c).controller = Controller::Algorithm; }
        if let Some(x) = ask { act(&mut e, c, "politics.form_cabinet", x).expect("asked"); }
        e.step_month(&[]);
        (pol(&e, c).forming.is_none(), pol(&e, c).government.coalition.clone(), promised(&e, c).len(), news(&e, c, "talks"))
    };
    let (played, silent) = (run(false, None), run(true, None));
    assert!(played.0 && played.1.len() > 1, "{played:?}");
    assert_eq!((played.0, &played.1, played.2), (silent.0, &silent.1, silent.2));
    let waited = run(true, Some(json!({"parties": [0, 1, 2, 3]})));
    assert!(!waited.0 && waited.3 == 1, "the month was played for a player who was talking: {waited:?}");
}

#[test]
fn a_task_given_back_goes_to_others_and_an_invitation_can_be_refused() {
    let (mut e, c) = after_a_vote(7, [0.0, 0.2, 0.3, 0.25, 0.2], false);
    for q in &mut e.world.country_mut(c).politics.parties { q.outcast = false; }
    act(&mut e, c, "politics.return_task", json!({})).expect("returned");
    assert_eq!(news(&e, c, "task_returned"), 1);
    assert!(act(&mut e, c, "politics.form_cabinet", json!({"parties": [2, 3]})).is_err());
    for _ in 0..4 { if pol(&e, c).forming.is_some() { e.step_month(&[]); } }
    assert!(!pol(&e, c).governing(0) && pol(&e, c).forming.is_none(), "{}", log(&e, c));
    let run = |on: Option<bool>| {
        let (mut e, c) = after_a_vote(8, [0.0, 0.0, 0.1, 0.9, 0.9], false);
        let p = &mut e.world.country_mut(c).politics;
        for q in &mut p.parties { q.outcast = false; }
        p.parties[1].seats += 10;
        p.parties[0].seats -= 10;
        let v = table(&e, c, json!({}));
        assert_eq!(v["role"], "invited", "{v}");
        assert!(act(&mut e, c, "politics.form_cabinet", json!({"parties": [1]})).is_err());
        if let Some(on) = on { act(&mut e, c, "politics.join_cabinet", json!({"on": on})).expect("answered"); }
        e.step_month(&[]);
        pol(&e, c).governing(0) && pol(&e, c).forming.is_none()
    };
    assert!(run(None) && run(Some(true)) && !run(Some(false)));
}

#[test]
fn a_vote_gives_the_largest_party_of_a_player_the_task() {
    let (mut e, c) = game(5, "POL");
    e.world.country_mut(c).politics.next_election = Some(e.world.date);
    e.step_month(&[]);
    let own = pol(&e, c).tenure.mine;
    let first = (0..pol(&e, c).parties.len() as u8).max_by_key(|i| (pol(&e, c).parties[*i as usize].seats, std::cmp::Reverse(*i)));
    println!("{}", log(&e, c));
    assert!(pol(&e, c).forming.is_some());
    assert_eq!(news(&e, c, "task_given"), usize::from(own == first));
    for lang in ["pl", "en"] {
        let v = e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).unwrap();
        for x in v["calls"].as_array().unwrap().iter().filter(|x| x["id"].as_str().unwrap().starts_with("task:")) {
            let all = format!("{} {} {} {} {}", x["title"], x["text"], x["lapse"], x["why"], x["replies"]);
            assert!(!["{n}", "{party}", "call.", "lapse.", "\"reply.", "#"].iter().any(|k| all.contains(k)), "{lang}: {all}");
        }
    }
}

#[test]
fn a_player_chooses_the_laws_promised_to_a_supporter_outside() {
    let (mut e, c) = game(5, "SWE");
    cabinet(&mut e, c, &[0.4, 0.25, 0.35], &[0]);
    e.world.country_mut(c).politics.parties[0].views = [0.0; 4];
    far(&mut e, c, 1, 0.34);
    far(&mut e, c, 2, -0.9);
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    (p.next_election, p.forming, p.tenure.mine) = (Some(now.plus(44)), Some(now.plus(-1)), Some(0));
    let v = table(&e, c, json!({"parties": [0]}));
    let x = v["verdict"]["help"][0].clone();
    let (i, price) = (x["party"]["id"].clone(), x["price"].as_u64().expect("no support from outside") as usize);
    let of = |f: &dyn Fn(&Value) -> bool| x["laws"].as_array().unwrap().iter().filter(|l| f(l)).map(|l| json!({"party": i, "ops": l["ops"]})).collect::<Vec<_>>();
    let usual = of(&|l| l["usual"] == true);
    let other: Vec<Value> = of(&|l| l["open"] == true).into_iter().rev().take(price).collect();
    assert!(price >= 1 && x["choice"] == true && usual.len() == price && other != usual, "nothing to choose from: {x}");
    let few = table(&e, c, json!({"parties": [0], "laws": [{"party": i, "ops": usual[0]["ops"]}]}))["verdict"].clone();
    assert_eq!(few["agreed"], price == 1, "{few}");
    let none = table(&e, c, json!({"parties": [0], "laws": [{"party": i}]}))["verdict"].clone();
    assert!(none["agreed"] == false && none["refused"][0]["party"]["id"] == i, "a promise taken back was made all the same: {none}");
    act(&mut e, c, "politics.form_cabinet", json!({"parties": [0], "laws": other})).expect("formed");
    let p = pol(&e, c);
    assert!(p.forming.is_none() && p.tenure.backers.len() == 1, "{}", log(&e, c));
    let given: Vec<Value> = p.pledges.iter().filter(|x| x.to.is_some()).map(|x| serde_json::to_value(&x.what).unwrap()).collect();
    assert_eq!(given.len(), price, "{given:?}");
    for l in &other { assert!(given.iter().any(|g| g.to_string().contains(&l["ops"].to_string())), "{l} is not among {given:?}"); }
}
