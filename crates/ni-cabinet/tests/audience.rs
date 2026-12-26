use ni_cabinet::inbox;
use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game(seed: u64, k: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    (e, c)
}
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn asked(e: &Engine, c: CountryId, kind: &str) -> Option<Petition> { e.world.country(c).politics.audience.open().find(|p| p.kind == kind).cloned() }
fn need(e: &Engine, c: CountryId, kind: &str) -> Petition { asked(e, c, kind).unwrap_or_else(|| panic!("no {kind}: {:?}", e.world.country(c).politics.audience.list.iter().map(|p| &p.kind).collect::<Vec<_>>())) }
fn closed(e: &Engine, c: CountryId, n: u32) -> Petition { e.world.country(c).politics.audience.list.iter().find(|p| p.id == n).cloned().expect("petition") }
fn decide(e: &mut Engine, c: CountryId, n: u32, reply: &str) -> Outcome {
    e.world.country_mut(c).politics.capital = 100.0;
    e.execute(Command::new(c, Source::Player, "cabinet.decide", json!({"call": format!("ask:{n}"), "reply": reply}))).unwrap_or_else(|x| panic!("{reply}: {x}"))
}
fn call(e: &Engine, c: CountryId, n: u32) -> Option<inbox::Item> { inbox::open(&e.world, &e.ctx(), c).into_iter().find(|x| x.call.id == format!("ask:{n}")) }
fn words(e: &Engine, c: CountryId, n: u32) {
    for lang in ["en", "pl"] {
        let v = e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).unwrap();
        let x = v["calls"].as_array().unwrap().iter().find(|x| x["id"] == format!("ask:{n}")).expect("in the inbox");
        let mut all: Vec<&str> = ["title", "text", "lapse"].iter().map(|k| x[*k].as_str().unwrap()).collect();
        all.extend(x["why"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()));
        all.extend(x["replies"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()));
        for s in all { assert!(!s.is_empty() && !s.contains('{') && !s.contains('#') && !["call.", "reply.", "lapse.", "secret.", "office.", "why."].iter().any(|k| s.contains(k)), "{lang}: {s}"); }
        assert!((2..=4).contains(&x["replies"].as_array().unwrap().len()) && !x["why"].as_array().unwrap().is_empty(), "{x}");
    }
}

fn partner(e: &mut Engine, c: CountryId, relation: f64) -> u8 {
    let p = &mut e.world.country_mut(c).politics;
    let lead = p.government.coalition[0];
    let i = (0..p.parties.len() as u8).filter(|i| *i != lead && p.parties[*i as usize].seats > 0 && p.parties[*i as usize].dissolved.is_none()).max_by_key(|i| p.parties[*i as usize].seats).expect("a partner");
    if !p.government.coalition.contains(&i) { p.government.coalition.push(i); }
    for k in p.government.coalition.clone() { p.parties[k as usize].relation = 0.7; }
    p.parties[i as usize].relation = relation;
    i
}
fn sour(e: &mut Engine, c: CountryId) -> PersonId {
    let l = e.world.country(c).politics.leader();
    let h = e.world.country(c).politics.offices.iter().filter(|o| o.1 != l && Office::CABINET.contains(&o.0)).map(|o| o.1).next().expect("a minister");
    let date = e.world.date;
    for _ in 0..6 { for about in [EntityRef::Person(l), EntityRef::Country(c)] { e.world.person_mut(h).memories.push(Memory::new(date, about, -0.9, "memory.overruled")); } }
    let x = e.world.person_mut(h);
    x.opinion.insert(EntityRef::Person(l), -1.0);
    x.opinion.insert(EntityRef::Country(c), -1.0);
    (x.traits.courage, x.traits.ambition, x.traits.loyalty) = (0.9, 0.9, 0.1);
    h
}
fn story(e: &mut Engine, c: CountryId) -> (PersonId, usize) {
    let l = e.world.country(c).politics.leader();
    let m = e.world.country(c).media.iter().position(|m| m.journalists.iter().any(|j| e.world.person(*j).active())).expect("a newsroom");
    let j = e.world.country(c).media[m].journalists.iter().copied().find(|j| e.world.person(*j).active()).unwrap();
    let n = e.world.person(l).secrets.len();
    e.world.person_mut(l).secrets.push(Secret { key: "bribe_taken".into(), args: args! {}, severity: 0.7, known_by: vec![], public: false, fake: false });
    let since = e.world.date;
    e.world.country_mut(c).media[m].inquiries = vec![Inquiry { journalist: j, about: EntityRef::Person(l), secret: Some(n as u16), op: None, evidence: 0.75, source: None, since, killed: false }];
    (l, n)
}
fn anger(e: &mut Engine, c: CountryId) { for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.radicalism = 0.4; g.shock = -0.5; g.approval = 0.1; } e.world.country_mut(c).society.strikes = 0.5; }

#[test]
fn a_partner_asks_only_when_there_is_a_reason() {
    let (mut e, c) = game(1, "POL");
    months(&mut e, 1);
    let i = partner(&mut e, c, 0.7);
    months(&mut e, 1);
    assert!(!e.world.country(c).politics.audience.waits("coalition", Some(EntityRef::Party(c, i))), "a content partner makes no demands");
    let i = partner(&mut e, c, 0.0);
    months(&mut e, 1);
    let p = need(&e, c, "coalition");
    words(&e, c, p.id);
    let before = (e.world.country(c).politics.parties[i as usize].relation, e.world.country(c).politics.bills.len(), e.world.country(c).politics.pledges.len());
    decide(&mut e, c, p.id, "yes");
    let q = &e.world.country(c).politics;
    assert!(q.parties[i as usize].relation > before.0 && q.bills.len() == before.1 + 1 && q.pledges.len() == before.2 + 1);
    assert_eq!((closed(&e, c, p.id).answer.as_deref(), call(&e, c, p.id).is_none()), (Some("yes"), true));
}

#[test]
fn silence_costs_more_than_a_refusal() {
    let run = |how: Option<&str>| {
        let (mut e, c) = game(1, "POL");
        months(&mut e, 1);
        let i = partner(&mut e, c, 0.0);
        months(&mut e, 1);
        let p = need(&e, c, "coalition");
        if let Some(h) = how { decide(&mut e, c, p.id, h); }
        while asked(&e, c, "coalition").is_some() { months(&mut e, 1); }
        (e.world.country(c).politics.parties[i as usize].relation, closed(&e, c, p.id).answer)
    };
    let (quiet, answer) = run(None);
    assert_eq!(answer.as_deref(), Some(SILENCE));
    assert!(quiet < run(Some("yes")).0);
}

#[test]
fn a_minister_who_threatens_to_go_goes_unless_talked_round() {
    for (how, stays) in [(Some("part"), true), (None, false)] {
        let (mut e, c) = game(2, "POL");
        months(&mut e, 1);
        let h = sour(&mut e, c);
        months(&mut e, 1);
        let p = need(&e, c, "resign");
        assert_eq!(p.who, Some(h));
        words(&e, c, p.id);
        if let Some(k) = how {
            let odds = e.preview(&Command::new(c, Source::Player, "politics.hear", json!({"petition": p.id, "reply": k}))).unwrap().success.unwrap();
            assert!((0.05..=0.95).contains(&odds), "{odds}");
            decide(&mut e, c, p.id, k);
            let there = e.world.country(c).politics.offices.iter().any(|o| o.1 == h);
            assert_eq!(there, !e.world.events.iter().any(|x| x.key == "politics.minister_left" && x.countries.contains(&c)));
        }
        else { let left = p.due.months_since(e.world.date) + 1; months(&mut e, left); assert_eq!(e.world.country(c).politics.offices.iter().any(|o| o.1 == h), stays); assert_eq!(closed(&e, c, p.id).answer.as_deref(), Some(SILENCE)); }
    }
}

#[test]
fn the_congress_decides_and_the_course_follows() {
    let (mut e, c) = game(3, "POL");
    months(&mut e, 1);
    let l = e.world.country(c).politics.government.coalition[0] as usize;
    e.world.country_mut(c).politics.parties[l].rift = 0.8;
    months(&mut e, 1);
    let p = need(&e, c, "congress");
    words(&e, c, p.id);
    let head = e.world.person(p.who.unwrap()).views;
    let gap = |e: &Engine| view_distance(&e.world.country(c).politics.parties[l].views, &head);
    let (far, rift) = (gap(&e), e.world.country(c).politics.parties[l].rift);
    let seen = e.preview(&Command::new(c, Source::Player, "politics.hear", json!({"petition": p.id, "reply": "no"}))).unwrap();
    assert!(seen.success.is_some_and(|x| x > 0.02 && x < 1.0), "{:?}", seen.success);
    decide(&mut e, c, p.id, "yes");
    assert!(gap(&e) < far && e.world.country(c).politics.parties[l].rift < rift);
}

#[test]
fn strikers_send_a_delegation_and_the_bill_carries_their_demand() {
    let (mut e, c) = game(4, "FRA");
    months(&mut e, 1);
    anger(&mut e, c);
    months(&mut e, 1);
    let p = need(&e, c, "strike");
    words(&e, c, p.id);
    let (strikes, bills) = (e.world.country(c).society.strikes, e.world.country(c).politics.bills.len());
    decide(&mut e, c, p.id, "part");
    let co = e.world.country(c);
    assert!(co.society.strikes < strikes && co.politics.bills.len() == bills + 1);
    let full = match (&co.politics.bills.last().unwrap().ops[0], &p.ops[0]) { (LawOp::SetPolicy { value: a, .. }, LawOp::SetPolicy { value: b, .. }) => a < b, _ => false };
    assert!(full, "half of the demand");
}

#[test]
fn a_journalist_asks_before_the_story_is_printed() {
    for how in ["yes", "no", "hold"] {
        let (mut e, c) = game(5, "DEU");
        months(&mut e, 1);
        let (l, n) = story(&mut e, c);
        months(&mut e, 1);
        let p = need(&e, c, "press");
        words(&e, c, p.id);
        let was = e.world.person(l).secrets[n].severity;
        decide(&mut e, c, p.id, how);
        let now = e.world.person(l).secrets[n].severity;
        let dead = e.world.country(c).media.iter().flat_map(|m| &m.inquiries).any(|q| q.about == EntityRef::Person(l) && q.killed);
        match how { "yes" => assert!(now < was), "no" => assert!(now > was), _ => assert!(dead || now > was) }
        if how == "yes" { months(&mut e, 3); assert!(e.world.person(l).secrets[n].public, "the admitted story is printed"); }
    }
}

#[test]
fn other_states_answer_by_the_same_rules() {
    let mut e = ni_server::new_engine(data(), 6, "en");
    let c = id("ESP");
    months(&mut e, 1);
    partner(&mut e, c, 0.0);
    sour(&mut e, c);
    anger(&mut e, c);
    months(&mut e, 4);
    let done: Vec<(String, Option<String>)> = e.world.country(c).politics.audience.list.iter().filter(|p| p.closed.is_some()).map(|p| (p.kind.clone(), p.answer.clone())).collect();
    for k in ["coalition", "resign", "strike"] { assert!(done.iter().any(|x| x.0 == k), "{k}: {done:?}"); }
    assert!(done.iter().any(|x| x.1.as_deref().is_some_and(|a| a != SILENCE)), "{done:?}");
}

#[test]
fn a_class_left_to_the_chamber_never_touches_what_the_leader_fixed() {
    for fixed in [false, true] {
        let (mut e, c) = game(1, "POL");
        months(&mut e, 1);
        e.world.country_mut(c).politics.capital = 100.0;
        e.execute(Command::new(c, Source::Player, "cabinet.leave", json!({"class": "coalition", "on": true}))).unwrap();
        partner(&mut e, c, 0.0);
        months(&mut e, 1);
        let p = need(&e, c, "coalition");
        let lever = ni_cabinet::levers::of(&e.world, &data(), c, "politics.hear", &json!({"petition": p.id, "reply": "yes"})).remove(0);
        if fixed { let since = e.world.date; e.world.country_mut(c).politics.cabinet.pins.push(Pin { lever, since, action: "politics.bill".into(), params: Value::Null, bill: None }); }
        assert!(call(&e, c, p.id).unwrap().handled);
        e.world.country_mut(c).politics.capital = 100.0;
        months(&mut e, 1);
        let x = closed(&e, c, p.id);
        assert!(x.answer.is_some() && x.answer.as_deref() != Some(SILENCE), "{:?}", x.answer);
        if fixed { assert_ne!(x.answer.as_deref(), Some("yes")); }
        assert!(e.world.country(c).politics.cabinet.deeds.iter().any(|d| d.action == "politics.hear"));
    }
}

#[test]
fn a_minister_asks_for_money_when_a_reform_drags_on() {
    let (mut e, c) = game(7, "POL");
    months(&mut e, 1);
    let at = |e: &Engine, k: &str| e.world.country(c).policy(data().policy(k));
    let ops = vec![LawOp::SetPolicy { policy: "public_health".into(), value: if at(&e, "public_health") > 0.5 { 0.1 } else { 0.9 } }, LawOp::SetPolicy { policy: "engineering_focus".into(), value: if at(&e, "engineering_focus") > 0.5 { 0.05 } else { 0.95 } }];
    let p = &mut e.world.country_mut(c).politics;
    let regime = std::mem::replace(&mut p.regime, Regime::Autocracy);
    p.capital = 100.0;
    e.execute(Command::new(c, Source::Player, "politics.decree", json!({"title": "Trial", "ops": ops}))).expect("decree");
    e.world.country_mut(c).politics.regime = regime;
    for h in e.world.country(c).politics.offices.clone() { let t = &mut e.world.person_mut(h.1).traits; (t.competence, t.ambition, t.courage) = (0.9, 0.9, 0.9); }
    for _ in 0..8 { if asked(&e, c, "money").is_some() { break; } months(&mut e, 1); }
    let p = asked(&e, c, "money").unwrap_or_else(|| panic!("{:?}", e.world.country(c).politics.delivery.list.iter().map(|r| (r.done, r.weight, r.speed, r.cost, r.extra)).collect::<Vec<_>>()));
    words(&e, c, p.id);
    let extra = |e: &Engine| e.world.country(c).politics.delivery.list.iter().find(|r| r.law.0 == p.number).map_or(0.0, |r| r.extra);
    let was = extra(&e);
    decide(&mut e, c, p.id, "yes");
    assert!(extra(&e) > was, "the money goes to the rollout");
}

#[test]
fn a_general_asks_for_exercises_against_a_real_danger() {
    let (mut e, c) = game(7, "POL");
    for h in e.world.country(c).politics.offices.clone() { e.world.person_mut(h.1).traits.aggression = 0.7; }
    months(&mut e, 3);
    let p = need(&e, c, "guard");
    assert_eq!(p.about, Some(EntityRef::Country(id("RUS"))));
    words(&e, c, p.id);
    let n = e.world.events.iter().filter(|x| x.key == "exercise" && x.countries.contains(&c)).count();
    decide(&mut e, c, p.id, "yes");
    assert_eq!(e.world.events.iter().filter(|x| x.key == "exercise" && x.countries.contains(&c)).count(), n + 1);
}

#[test]
fn a_general_asks_for_leave_only_where_the_leader_holds_him_back() {
    let (mut e, c) = game(8, "UKR");
    months(&mut e, 1);
    let ours: Vec<(u32, usize)> = e.world.warfare.sectors.iter().filter_map(|q| { let x = &e.world.wars[q.war as usize]; (x.until.is_none()).then(|| (0..2).find(|s| (if *s == 0 { &x.attackers } else { &x.defenders })[0] == c).map(|s| (q.id, s))).flatten() }).collect();
    assert!(!ours.is_empty() && asked(&e, c, "front").is_none(), "nobody is held back yet");
    for (n, s) in &ours { let q = e.world.warfare.sectors.iter_mut().find(|q| q.id == *n).unwrap(); q.manual[*s] = true; q.posture[*s] = Posture::Hold; }
    for u in &mut e.world.country_mut(id("RUS")).forces.units { u.men *= 0.1; u.org *= 0.2; }
    if let Some(h) = e.world.country(c).politics.holder(Office::ArmyChief) { let t = &mut e.world.person_mut(h).traits; (t.aggression, t.courage) = (0.9, 0.9); }
    for _ in 0..3 { if asked(&e, c, "front").is_some() { break; } months(&mut e, 1); }
    let p = need(&e, c, "front");
    words(&e, c, p.id);
    decide(&mut e, c, p.id, "yes");
    let q = e.world.warfare.sector(p.number).unwrap();
    let s = ours.iter().find(|x| x.0 == p.number).unwrap().1;
    assert_eq!((q.posture[s], q.manual[s]), (Posture::Attack, true));
}

#[test]
#[ignore]
fn frequencies() {
    let years = std::env::var("NI_YEARS").ok().and_then(|x| x.parse().ok()).unwrap_or(5);
    let mut e = ni_server::new_engine(data(), 11, "en");
    let mut seen: std::collections::BTreeMap<(String, String), u32> = Default::default();
    months(&mut e, 12 * years);
    let full: Vec<&Country> = e.world.countries.iter().filter(|c| c.full()).collect();
    let free = full.iter().filter(|c| c.politics.regime.democratic()).count();
    for p in full.iter().flat_map(|c| &c.politics.audience.list) { *seen.entry((p.kind.clone(), p.answer.clone().unwrap_or(if p.closed.is_some() { "void" } else { "open" }.into()))).or_default() += 1; }
    println!("{} full states, {free} democratic, {years} years", full.len());
    for k in ["coalition", "money", "resign", "congress", "strike", "guard", "front", "press"] {
        let n: u32 = seen.iter().filter(|x| x.0.0 == k).map(|x| x.1).sum();
        println!("{k:10} {n:5}  {:.2} a state a year  {:?}", n as f64 / full.len() as f64 / years as f64, seen.iter().filter(|x| x.0.0 == k).map(|x| (x.0.1.as_str(), *x.1)).collect::<Vec<_>>());
    }
    let mut rifts: Vec<f64> = full.iter().filter_map(|c| c.politics.government.coalition.first().map(|l| c.politics.parties[*l as usize].rift)).collect();
    let mut strikes: Vec<f64> = full.iter().map(|c| c.society.strikes).collect();
    for v in [&mut rifts, &mut strikes] { v.sort_by(f64::total_cmp); println!("{:?}", v.iter().step_by(6).map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>()); }
    for r in full.iter().flat_map(|c| &c.politics.delivery.list).filter(|r| r.done < 0.9).take(40) { println!("done {:.2} weight {:.2} work {:.1} speed {:.2} ceiling {:.2} cost {:.4} extra {:.4} age {} steps {}", r.done, r.weight, r.work, r.speed, r.ceiling, r.cost, r.extra, e.world.date.months_since(r.since), r.steps.len()); }
    let mut most: Vec<(usize, &str)> = full.iter().map(|c| (c.politics.audience.list.len(), c.iso3.as_str())).collect();
    most.sort();
    println!("{most:?}");
    for k in ["politics.coalition_exit", "politics.minister_left", "politics.government_fall", "politics.party_split", "politics.motion_lost", "politics.motion_beaten", "politics.motion_taken", "politics.motion_settled", "strike_wave"] { println!("{k} {}", e.world.events.iter().filter(|x| x.key == k).count()); }
}
