mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;
use std::collections::HashSet;

fn adult_staff(e: &Engine, c: CountryId, n: usize) -> Vec<PersonId> { e.world.people.iter().filter(|p| p.country == c && p.active() && p.office.is_none() && matches!(p.roles[0], Role::Officer | Role::Spy)).take(n).map(|p| p.id).collect() }
fn soul(e: &mut Engine, p: PersonId, loyal: bool) {
    let c = e.world.person(p).country;
    let date = e.world.date;
    let views = attitude::gov(&e.world, c, ni_people::rules::rules(&e.data)).views;
    e.world.ties.retain(|t| !(t.from == E::Person(p) && matches!(t.kind, TieKind::Leverage | TieKind::Owes | TieKind::Agent)));
    let x = e.world.person_mut(p);
    x.health = 1.0;
    x.born = date.year() - 40;
    x.memories.clear();
    if loyal {
        x.traits = Traits { ambition: 0.4, courage: 0.6, greed: 0.2, integrity: 0.5, loyalty: 0.92, cunning: 0.5, empathy: 0.5, aggression: 0.3, competence: 0.6 };
        x.views = views;
        x.memories.push(Memory::new(date, E::Country(c), 0.6, "memory.rewarded"));
    } else {
        x.traits = Traits { ambition: 0.6, courage: 0.7, greed: 0.4, integrity: 0.6, loyalty: 0.15, cunning: 0.5, empathy: 0.5, aggression: 0.4, competence: 0.6 };
        x.memories.push(Memory::new(date, E::Country(c), -0.9, "memory.dismissed"));
    }
    attitude::refresh(&mut e.world, p, ni_people::rules::rules(&e.data));
}
fn plan(e: &mut Engine, c: CountryId, who: &[PersonId], versions: bool) -> usize {
    let ins: Vec<E> = who.iter().map(|p| E::Person(*p)).collect();
    let out = e.execute(cmd(c, "people.plan", json!({"title": "Closing the mines", "text": "The mines will be gone by spring.", "gravity": 0.5, "insiders": ins, "versions": versions}))).unwrap();
    out.data["op"].as_u64().unwrap() as usize
}
fn deaf(e: &mut Engine) { for c in &mut e.world.countries { c.services.foreign = 0.0; c.services.cyber = 0.0; } }

#[test]
fn single_insider_leak_has_a_certain_source() {
    let mut e = engine(1);
    let c = id("POL");
    rich(&mut e, c);
    let p = adult_staff(&e, c, 1)[0];
    soul(&mut e, p, false);
    let op = plan(&mut e, c, &[p], false);
    for _ in 0..18 { if e.world.ops[op].published.is_some() { break; } deaf(&mut e); e.step_month(&[]); }
    assert!(e.world.ops[op].published.is_some(), "a person with a grievance and access to the press should talk");
    assert!(matches!(leak::source(&e.world, op), leak::Source::Certain(x) if x == p));
    let v = e.query(me(c), "people.operations", &json!({})).unwrap();
    let mine = v.as_array().unwrap().iter().find(|o| o["op"] == json!(op)).unwrap();
    assert_eq!(mine["source"]["kind"], "certain");
    assert!(mine["source"]["text"].as_str().unwrap().contains(&e.world.person(p).called(&e.world.settings.lang)));
    assert!(mine["leaker"].is_null(), "the player does not see engine data, only the conclusion");
    assert!(mine["printed"]["outlet"].is_string() && mine["printed"]["journalist"].is_string() && mine["version_out"] == 0, "{}", mine["printed"]);
    let mut other = mine["insiders"][0]["press"].as_array().unwrap().iter().map(|t| t["journalist"].as_str().unwrap().to_string());
    assert!(other.all(|j| e.world.ties.of(E::Person(p)).any(|t| attitude::tie_known(t, me(c)) && json!(t.to) == json!(j))), "only ties that the services know are drawn");
    assert!(e.world.events.iter().any(|x| x.key == "people.leak_source_certain" && x.visible_to(c) && !x.visible_to(id("DEU"))));
    let leaked = e.world.events.iter().find(|x| x.key == "people.plan_leaked").unwrap();
    assert!(leaked.visibility == Visibility::Public && leaked.args["text"] == "The mines will be gone by spring.");
}

#[test]
fn loyal_insiders_keep_the_secret_for_a_decade() {
    let mut e = engine(2);
    let c = id("FRA");
    rich(&mut e, c);
    let who = adult_staff(&e, c, 4);
    for p in &who { soul(&mut e, *p, true); }
    let op = plan(&mut e, c, &who, false);
    for _ in 0..120 { deaf(&mut e); for p in &who { e.world.person_mut(*p).health = 1.0; } e.step_month(&[]); }
    assert!(e.world.ops[op].leak.is_none() && e.world.ops[op].published.is_none());
}

#[test]
fn different_versions_identify_the_leaker_among_many() {
    let mut e = engine(3);
    let c = id("DEU");
    rich(&mut e, c);
    let who = adult_staff(&e, c, 5);
    for (i, p) in who.iter().enumerate() { soul(&mut e, *p, i != 3); }
    let same = plan(&mut e, c, &who, false);
    let split = plan(&mut e, c, &who, true);
    let texts: std::collections::BTreeSet<_> = e.world.ops[split].versions.iter().collect();
    assert_eq!(texts.len(), 5);
    for _ in 0..18 { deaf(&mut e); e.step_month(&[]); }
    assert!(matches!(leak::source(&e.world, same), leak::Source::Suspects(v) if v.len() == 5), "without the trap a list of suspects remains");
    assert!(matches!(leak::source(&e.world, split), leak::Source::Certain(p) if p == who[3]));
}

#[test]
fn foreign_interception_does_not_blame_insiders() {
    let mut e = engine(4);
    let (c, rival) = (id("POL"), id("RUS"));
    rich(&mut e, c);
    let who = adult_staff(&e, c, 1);
    soul(&mut e, who[0], true);
    e.world.country_mut(c).services.counter = 0.0;
    let s = &mut e.world.country_mut(rival).services;
    (s.foreign, s.cyber, s.focus) = (1.0, 1.0, vec![c]);
    s.intel[c.i()] = 1.0;
    e.world.diplomacy.add_score(c, rival, -100.0);
    let mut hit = None;
    for _ in 0..12 {
        let op = plan(&mut e, c, &who, false);
        for _ in 0..5 { e.step_month(&[]); }
        if e.world.ops[op].intercepted.is_some() { hit = Some(op); break; }
    }
    let op = hit.expect("strong hostile intelligence intercepts something in the end");
    assert!(matches!(leak::source(&e.world, op), leak::Source::Interception(_)));
    assert!(e.world.ops[op].leak.is_none());
}

fn target(e: &mut Engine, c: CountryId, courage: f64) -> (PersonId, usize) {
    let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.roles.contains(&Role::Mp) && p.party.is_some_and(|i| !e.world.country(c).politics.governing(i))).unwrap().id;
    let x = e.world.person_mut(p);
    x.traits = Traits { courage, integrity: 0.5, aggression: 0.4, loyalty: 0.5, cunning: 0.4, greed: 0.4, ambition: 0.5, empathy: 0.5, competence: 0.5 };
    x.secrets = vec![Secret { key: "fatal_crash".into(), args: args! {}, severity: 0.85, known_by: vec![E::Country(c)], public: false, fake: false }];
    (p, 0)
}

#[test]
fn blackmail_breaks_the_fearful_and_backfires_on_the_brave() {
    let mut e = engine(5);
    let c = id("ITA");
    rich(&mut e, c);
    let (p, n) = target(&mut e, c, 0.2);
    let before = e.world.person(p).opinion_of(E::Country(c));
    let q = e.preview(&cmd(c, "people.blackmail", json!({"person": E::Person(p), "secret": n, "demand": "support"}))).unwrap();
    assert!(q.success.unwrap() > 0.5);
    let out = e.execute(cmd(c, "people.blackmail", json!({"person": E::Person(p), "secret": n, "demand": "support"}))).unwrap();
    assert_eq!(out.data["succeeded"], true);
    assert!(e.world.person(p).opinion_of(E::Country(c)) > before, "behaviour shifts in our favour");
    assert!(attitude::feeling(&e.world, p, ni_people::rules::rules(&data())) < before, "but hatred grows inside");

    let mut e = engine(5);
    rich(&mut e, c);
    let (p, n) = target(&mut e, c, 0.98);
    let out = e.execute(cmd(c, "people.blackmail", json!({"person": E::Person(p), "secret": n, "demand": "support"}))).unwrap();
    assert_eq!(out.data["succeeded"], false);
    assert!(e.world.person(p).secrets[n].public);
    let ev = e.world.events.iter().find(|x| x.key == "people.blackmail_defied").unwrap();
    assert!(ev.countries.contains(&c) && ev.visibility == Visibility::Public);
    let op = out.data["op"].as_u64().unwrap() as usize;
    for _ in 0..8 { e.step_month(&[]); }
    assert!(matches!(leak::source(&e.world, op), leak::Source::Victim(x) if x == p));
    assert!(e.world.country(c).services.pressure.scandal > 0.0);
}

#[test]
fn audits_on_a_big_firm_turn_its_dependent_mp() {
    let mut e = engine(6);
    let c = id("POL");
    let (p, firm) = e.world.ties.list.iter().find_map(|t| match (t.from, t.to) { (E::Person(p), E::Firm(f)) if e.world.person(p).country == c && t.strength > 0.3 && t.hidden && t.kind == TieKind::Funds && e.world.person(p).roles.contains(&Role::Mp) && e.world.person(p).opinion_of(E::Country(c)) < 0.7 => Some((p, f)), _ => None }).expect("some deputy lives off the company's money");
    let others: Vec<PersonId> = e.world.people.iter().filter(|x| x.country == c && x.active() && x.roles[0] == Role::Mp && x.id != p && !e.world.ties.of(E::Person(x.id)).any(|t| t.to == E::Firm(firm) || t.to == E::Person(p))).map(|x| x.id).collect();
    let mood = |e: &Engine| [e.world.person(p).opinion_of(E::Country(c)), others.iter().map(|x| e.world.person(*x).opinion_of(E::Country(c))).sum::<f64>() / others.len() as f64];
    let before = mood(&e);
    let cause = e.world.cause(Some(c), "cause.people.focus", args! {"country" => E::Country(c)}, false);
    for _ in 0..4 { e.world.impact(E::Firm(firm), -0.7, -100.0, cause); e.step_month(&[]); }
    let after = mood(&e);
    assert!(after[0] < before[0] - 0.12, "dependent deputy: {before:?} -> {after:?}");
    assert!(before[1] - after[1] < (before[0] - after[0]) * 0.5, "independent one hardly reacts: {before:?} -> {after:?}");
    assert!(vote_inclination(&e.world, p, 0.3, ni_people::rules::rules(&data())) < 0.3 * 0.8);
    let god = Viewer { country: None, omniscient: true };
    let r = reasons(&e.world, god, p, ni_people::rules::rules(&data()));
    let why = r.iter().find(|r| r.key == "reason.impact_via_bad" && r.cause == Some(cause)).expect("the reason points to the path through the company");
    assert_eq!(why.args["via"], json!(E::Firm(firm)));
    let seen = reasons(&e.world, me(c), p, ni_people::rules::rules(&data()));
    assert!(!seen.iter().any(|r| r.cause == Some(cause)), "the tie is hidden, so the player does not know the reason");
    assert!(seen.iter().any(|r| !r.known && r.key == "reason.unknown_bad"));
    let i = e.world.ties.list.iter().position(|t| t.from == E::Person(p) && t.to == E::Firm(firm)).unwrap();
    e.world.ties.list[i].known_to.push(c);
    assert!(reasons(&e.world, me(c), p, ni_people::rules::rules(&data())).iter().any(|r| r.cause == Some(cause)), "once the tie is uncovered the reason is clear");
}

#[test]
fn exposed_operation_abroad_is_a_scandal_at_home_only_when_the_victim_is_a_friend() {
    let mut e = engine(7);
    let c = id("POL");
    rich(&mut e, c);
    let sum = |w: &World| w.people.iter().filter(|p| p.country == c).flat_map(|p| &p.memories).filter(|m| m.key == "memory.scandal" && m.about == E::Country(c)).map(|m| m.weight).sum::<f64>();
    let run = |e: &mut Engine, there: &str, score: f64, times: usize| {
        let t = id(there);
        let now = e.world.diplomacy.score(c, t);
        e.world.diplomacy.add_score(c, t, score - now);
        let mut w = e.world.clone();
        let mut out = vec![];
        for _ in 0..times {
            let op = e.execute(cmd(c, "people.cyberattack", json!({"country": E::Country(t), "sector": "government"}))).unwrap().data["op"].as_u64().unwrap() as usize;
            w.ops = e.world.ops.clone();
            let before = sum(&w);
            ops::expose(&mut w, &e.ctx(), op, "leak");
            out.push(sum(&w) - before);
            e.world.ops[op].status = OpStatus::Aborted;
        }
        out
    };
    let foe = run(&mut e, "RUS", -90.0, 1);
    let friend = run(&mut e, "CZE", 60.0, 6);
    assert!(foe[0].abs() < 1e-9, "{foe:?}");
    assert!(friend[0] < -1.0 && friend[5] > friend[0] * 0.6, "{friend:?}");
}

#[test]
fn old_small_grudges_fade_and_heavy_ones_stay() {
    let mut e = engine(7);
    let p = PersonId(0);
    let date = e.world.date;
    let c = E::Country(e.world.person(p).country);
    e.world.person_mut(p).memories = vec![Memory::new(date, c, -0.2, "memory.reprimanded"), Memory::new(date, c, -0.9, "memory.relative_killed")];
    let m = &e.world.person(p).memories;
    assert!(attitude::strength(&m[0], date.plus(96), ni_people::rules::rules(&data())).abs() < 0.05);
    assert!(attitude::strength(&m[1], date.plus(360), ni_people::rules::rules(&data())).abs() > 0.85);
}

#[test]
fn stolen_crypto_changes_hands_without_creating_coins() {
    let mut e = engine(8);
    let (c, victim) = (id("PRK"), id("USA"));
    rich(&mut e, c);
    let s = &mut e.world.country_mut(c).services;
    s.cyber = 1.0;
    let sum = |e: &Engine| e.world.crypto[0].holdings.iter().map(|h| h.1).sum::<f64>();
    let of = |e: &Engine, x| e.world.crypto[0].holdings.iter().filter(|h| h.0 == E::Country(x)).map(|h| h.1).sum::<f64>();
    let (all, mine, theirs) = (sum(&e), of(&e, c), of(&e, victim));
    for _ in 0..6 {
        e.execute(cmd(c, "people.steal_crypto", json!({"holder": E::Country(victim), "budget": 50.0}))).unwrap();
        for _ in 0..4 { e.step_month(&[]); }
        if of(&e, victim) < theirs { break; }
    }
    assert!(of(&e, victim) < theirs && of(&e, c) > mine);
    assert!((sum(&e) - all).abs() < 1e-6);
    assert!(e.world.events.iter().any(|x| x.key == "people.crypto_theft"));
}

#[test]
fn same_seed_gives_same_people_and_save_does_not_matter() {
    let run = |seed: u64, save: bool| {
        let mut e = engine(seed);
        let c = id("GBR");
        rich(&mut e, c);
        for i in 0..8 {
            if i == 2 { let p = adult_staff(&e, c, 3); plan(&mut e, c, &p, true); }
            e.step_month(&[]);
            if save && i == 4 { e = Engine::load(data(), systems(), Box::new(Idle), &e.save().unwrap()).unwrap(); }
        }
        e.fingerprint()
    };
    assert_eq!(run(9, false), run(9, true));
    assert_ne!(run(9, false), run(10, false));
}

#[test]
fn society_is_complete_and_fictional() {
    let e = engine(11);
    let d = data();
    let denied: Vec<String> = serde_json::from_value(d.extra("people/cultures.json").unwrap()["denied"].clone()).unwrap();
    let w = &e.world;
    for c in &w.countries {
        let p: Vec<&Person> = w.people.iter().filter(|p| p.country == c.id).collect();
        let iso = &d.countries[c.id.i()].iso3;
        if !c.full() { assert!((4..=8).contains(&p.len()), "{iso}: {}", p.len()); continue; }
        assert!((80..=230).contains(&p.len()), "{iso}: {}", p.len());
        let has = |r: Role| p.iter().any(|x| x.roles.contains(&r));
        for r in [Role::Officer, Role::Spy, Role::Ceo, Role::Journalist, Role::Judge, Role::Activist, Role::Scientist, Role::Criminal] { assert!(has(r), "{iso}: missing {r:?}"); }
        for a in 0..7 { assert!(ops::agency_head(w, c.id, a).is_some(), "{iso}: agency {a}"); }
        assert!(c.media.len() >= 3 && c.media.iter().all(|m| !m.journalists.is_empty() && !m.name.contains('{')), "{iso}: media");
        assert!(w.people.get(c.politics.leader().i()).is_some_and(|x| x.country == c.id), "{iso}: leader");
        assert!(c.politics.parties.iter().all(|q| q.leader.is_some_and(|l| w.person(l).name() == q.leader_name)), "{iso}: party leaders");
        assert!(c.firms.iter().take(4).all(|f| f.ceo.is_some()), "{iso}: chief executives");
    }
    for p in &w.people { for l in ["pl", "en"] { assert!(!denied.contains(&p.called(l)), "{} is a real person", p.called(l)); } }
    let hidden = w.ties.list.iter().filter(|t| t.hidden).count() as f64 / w.ties.list.len() as f64;
    assert!((0.05..0.5).contains(&hidden), "hidden {hidden}");
    assert!(w.ties.list.iter().any(|t| t.kind == TieKind::Agent));
}

#[test]
fn children_and_sexual_violence_are_off_limits() {
    let mut e = engine(12);
    let c = id("RUS");
    rich(&mut e, c);
    let (p, i) = e.world.people.iter().find_map(|p| (p.country == c && p.active() && p.office.is_none()).then(|| p.family.iter().position(|r| !r.adult)).flatten().map(|i| (p.id, i))).unwrap();
    for a in ["kidnap", "assassinate", "threaten", "intimidate"] { assert!(e.execute(cmd(c, &format!("people.{a}"), json!({"person": E::Person(p), "relative": i, "text": "spalimy dom", "against": "relative"}))).is_err(), "{a}"); }
    let say = |t: &str| cmd(c, "people.threaten", json!({"person": E::Person(p), "text": t, "against": "person"}));
    assert!(e.preview(&say("Coś się stanie twoim dzieciom")).is_err());
    assert!(e.preview(&say("Zgwałcimy cię")).is_err());
    assert!(e.preview(&say("Jeden palec dziennie, aż zaczniesz mówić. Dom też spłonie, gwałtownie.")).is_ok());
}

#[test]
fn conversation_without_a_model_and_with_one() {
    let mut e = engine(13);
    let c = id("POL");
    rich(&mut e, c);
    let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.roles.contains(&Role::Mp) && p.opinion_of(E::Country(c)) > 0.4 && e.world.country(c).politics.leader() != p.id).unwrap().id;
    let who = json!(E::Person(p));
    let out = e.execute(cmd(c, "people.talk", json!({"person": who, "text": "Potrzebuję poparcia w tej sprawie."}))).unwrap();
    assert!(out.data["reply"].as_str().unwrap().len() > 5);
    assert_eq!(out.data["pending"], 1);
    let talk = out.data["talk"].as_u64().unwrap();
    let before = e.world.person(p).opinion_of(E::Country(c));
    assert!(!e.world.person(p).memories.iter().any(|m| m.key == "memory.deal"), "an agreement alone does not work yet");
    e.execute(cmd(c, "people.confirm", json!({"talk": talk, "index": 0}))).unwrap();
    assert!(e.world.person(p).opinion_of(E::Country(c)) >= before);
    assert!(e.world.person(p).memories.iter().any(|m| m.key == "memory.deal"));
    assert!(e.world.talks[talk as usize].pending.is_empty());

    let pending = json!([{"action": "people.deal", "summary": "Zachowa milczenie", "params": {"demand": "silence"}}, {"action": "engine.win", "summary": "x", "params": {}}, {"action": "people.confirm", "summary": "x", "params": {"talk": 0, "index": 0}}, {"action": "editor.set", "summary": "x", "params": {}}]);
    let out = e.execute(cmd(c, "people.talk", json!({"person": who, "text": "To zostaje między nami.", "reply": "Jak grób.", "attitude": 9.0, "pending": pending}))).unwrap();
    assert_eq!((out.data["reply"].as_str().unwrap(), out.data["pending"].as_u64().unwrap()), ("Jak grób.", 1));
    let m: f64 = e.world.person(p).memories.iter().filter(|m| m.key == "memory.talk").map(|m| m.weight).sum();
    assert!(m <= 0.1501, "the effect of a talk is limited: {m}");
    let v = e.query(me(c), "people.conversation", &json!({"person": who})).unwrap();
    assert_eq!(v["lines"].as_array().unwrap().len(), 4);
    assert_eq!(v["pending"][0]["summary"], "Zachowa milczenie");
    e.execute(cmd(c, "people.close_talk", json!({"talk": talk}))).unwrap();
    let ctx = e.ctx();
    let pe = persona(&e.world, &ctx, me(c), p);
    assert!(pe["name"].is_string() && pe["views"].is_object() && pe["why"].is_array());
    assert!(talk_actions(&e.world, &ctx, c, p, &[]).as_array().unwrap().iter().all(|a| a["action"].is_string() && a["description"].is_string() && a["params"].is_object()));
}

#[test]
fn planted_data_distorts_foreign_estimates() {
    let mut e = engine(14);
    let (c, spy) = (id("PRK"), id("KOR"));
    e.world.country_mut(c).military.nukes = 40;
    e.world.country_mut(c).military.nuke_reliability = 0.2;
    e.world.country_mut(spy).services.intel[c.i()] = 0.9;
    let honest = estimate(&e.world, spy, c, "nuke_reliability", ni_people::rules::rules(&data())).unwrap();
    assert!(honest.low <= 0.35 && honest.value < 0.5, "{honest:?}");
    e.world.country_mut(spy).services.intel[c.i()] = 0.1;
    let blind = estimate(&e.world, spy, c, "nuke_reliability", ni_people::rules::rules(&data())).unwrap();
    assert!(blind.high - blind.low > honest.high - honest.low && blind.confidence < honest.confidence);
    e.world.country_mut(spy).services.intel[c.i()] = 0.6;
    let unsure = estimate(&e.world, spy, c, "nuke_reliability", ni_people::rules::rules(&data())).unwrap();
    let args = args! {"metric" => "#metric.nuke_reliability", "id" => "nuke_reliability", "value" => 1.0};
    intel::finding(&mut e.world, spy, E::Country(c), "finding.people.metric", args, 0.9, false, ni_people::rules::rules(&data()));
    assert!(estimate(&e.world, spy, c, "nuke_reliability", ni_people::rules::rules(&data())).unwrap().value > unsure.value + 0.1);
}

#[test]
fn courts_free_prisoners_held_without_evidence() {
    let mut e = engine(15);
    let hold = |e: &mut Engine, iso: &str| {
        let c = id(iso);
        rich(e, c);
        let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.roles[0] == Role::Scientist).unwrap().id;
        e.world.person_mut(p).secrets.clear();
        e.execute(cmd(c, "people.arrest", json!({"person": E::Person(p)}))).unwrap();
        p
    };
    let (free, bad) = (hold(&mut e, "NOR"), hold(&mut e, "RUS"));
    for _ in 0..4 { e.step_month(&[]); }
    assert_eq!(e.world.person(free).status, LifeStatus::Active);
    assert_eq!(e.world.person(bad).status, LifeStatus::Arrested);
}

#[test]
fn laws_split_people_by_their_views() {
    let mut e = engine(16);
    let c = id("ESP");
    let d = data();
    let cause = e.world.cause(Some(c), "cause.people.plan", args! {"title" => "x"}, false);
    let ops = vec![LawOp::SetPolicy { policy: "press_freedom".into(), value: 0.0 }, LawOp::SetPolicy { policy: "surveillance".into(), value: 1.0 }];
    let previous = ni_core::laws::enact(&mut e.world, &d, c, &ops, cause);
    let date = e.world.date;
    e.world.country_mut(c).politics.laws.push(Law { title: "x".into(), ops, date, cause, previous, decree: false, repealed: false });
    let ps: Vec<(f64, f64, PersonId)> = e.world.people.iter().filter(|p| p.country == c && p.active() && p.office.is_none()).map(|p| (p.views[2], p.opinion_of(E::Country(c)), p.id)).collect();
    e.step_month(&[]);
    let shift = |f: &dyn Fn(f64) -> bool| { let v: Vec<f64> = ps.iter().filter(|x| f(x.0)).map(|x| e.world.person(x.2).opinion_of(E::Country(c)) - x.1).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
    let (free, hard) = (shift(&|v| v < -0.3), shift(&|v| v > 0.3));
    assert!(free < hard - 0.1, "libertarians {free}, supporters of a firm hand {hard}");
}

#[test]
fn law_exposure_names_media_agencies_and_gangs() {
    let e = engine(17);
    let c = id("DEU");
    let ctx = e.ctx();
    let x = ctx.exposure(&e.world, c, &[LawOp::SetPolicy { policy: "press_freedom".into(), value: 0.1 }, LawOp::SetPolicy { policy: "organized_crime_focus".into(), value: 1.0 }]);
    assert!(x.iter().any(|x| matches!(x.target, E::Media(..)) && x.magnitude < -0.2));
    assert!(x.iter().any(|x| matches!(x.target, E::Gang(_)) && x.magnitude < 0.0));
    assert!(x.iter().all(|x| data().has_text(&x.key)));
}

#[test]
fn state_candidates_are_executable() {
    let mut e = engine(18);
    let mut seen = std::collections::BTreeSet::new();
    let ids: Vec<CountryId> = e.world.country_ids().collect();
    for (a, b) in [("RUS", "UKR"), ("PRK", "KOR"), ("IRN", "ISR"), ("CHN", "USA")] { e.world.diplomacy.add_score(id(a), id(b), -90.0); }
    quarrel(&mut e.world);
    let mut failed = vec![];
    for c in ids {
        rich(&mut e, c);
        for k in e.candidates(c) {
            assert!(data().has_text(&k.key), "{}", k.key);
            if e.preview(&cmd(c, &k.action, k.params.clone())).is_err() { failed.push((c, k.action.clone(), e.preview(&cmd(c, &k.action, k.params.clone())).unwrap_err())); }
            seen.insert(k.action);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    assert!(seen.len() >= 6, "{seen:?}");
}

#[test]
fn angry_people_act_and_the_plot_reaches_shared_state() {
    let mut e = engine(19);
    let c = id("TUR");
    let date = e.world.date;
    for p in e.world.people.iter_mut().filter(|p| p.country == c && p.office != Some(Office::HeadOfGovernment)) {
        p.memories.push(Memory::new(date, E::Country(c), -0.95, "memory.relative_killed"));
        p.traits.loyalty *= 0.3;
        p.traits.ambition = 0.9;
        p.traits.courage = 0.9;
        p.traits.integrity = 0.8;
    }
    e.world.country_mut(c).politics.legitimacy = 0.2;
    for _ in 0..8 { e.step_month(&[]); }
    let pr = &e.world.country(c).services.pressure;
    assert!(pr.conspiracy > 0.05 && !pr.conspirators.is_empty(), "{pr:?}");
    assert!(pr.strike > 0.01 && pr.protest > 0.05 && pr.capital_flight > 0.0, "{pr:?}");
    let keys: std::collections::BTreeSet<&str> = e.world.events.iter().filter(|x| x.countries.contains(&c)).map(|x| x.key.as_str()).collect();
    assert!(keys.iter().filter(|k| k.starts_with("people.act_") || k.starts_with("people.resigned")).count() >= 3, "{keys:?}");
    let calm = &e.world.country(id("NOR")).services.pressure;
    assert!(calm.conspirators.is_empty() && calm.strike < pr.strike);
}

#[test]
fn those_who_can_win_an_election_do_not_plot() {
    let mut e = engine(19);
    let c = id("DEU");
    let fair = data().policy("election_fairness");
    for free in [true, false] {
        let date = e.world.date;
        for p in e.world.people.iter_mut().filter(|p| p.country == c && p.office != Some(Office::HeadOfGovernment)) {
            p.memories.push(Memory::new(date, E::Country(c), -0.55, "memory.law_bad"));
            (p.traits.loyalty, p.traits.ambition, p.traits.courage) = (0.3, 0.9, 0.9);
        }
        if !free { e.world.country_mut(c).policies[fair.i()] = 0.1; }
        for _ in 0..8 { e.step_month(&[]); }
        let civil = |p: &PersonId| { let p = e.world.person(*p); p.party.is_some() && !matches!(p.roles[0], Role::Officer | Role::Spy) };
        let n = e.world.country(c).services.pressure.conspirators.iter().filter(|p| civil(p)).count();
        assert_eq!(n == 0, free, "{n} politicians in the plot");
    }
}

#[test]
fn a_full_vetting_fills_the_file_and_finds_what_is_hidden() {
    let mut e = engine(6);
    let c = id("ITA");
    rich(&mut e, c);
    let (p, n) = target(&mut e, c, 0.5);
    e.world.person_mut(p).secrets[n].known_by.clear();
    let before = e.world.country(c).services.dossiers.get(&p).copied().unwrap_or(0.0);
    e.execute(cmd(c, "people.vet", json!({"person": E::Person(p)}))).unwrap();
    for _ in 0..5 { e.step_month(&[]); }
    let after = e.world.country(c).services.dossiers.get(&p).copied().unwrap_or(0.0);
    println!("file {before:.2} -> {after:.2}, secret known: {}", e.world.person(p).secrets[n].known_by.contains(&E::Country(c)));
    assert!(after > 0.95 && after > before, "{before} {after}");
    assert!(e.world.person(p).secrets[n].known_by.contains(&E::Country(c)));
}

#[test]
fn a_staged_suicide_is_reported_as_one_and_doubted_when_there_was_no_reason() {
    let mut done = 0;
    for seed in 6..14 {
        let mut e = engine(seed);
        let c = id("ITA");
        rich(&mut e, c);
        let (p, _) = target(&mut e, c, 0.5);
        e.world.person_mut(p).stress = 0.1;
        let friend = adult_staff(&e, c, 1)[0];
        e.world.person_mut(friend).traits.cunning = 0.9;
        e.world.ties.add(Tie { from: E::Person(friend), to: E::Person(p), kind: TieKind::Friend, strength: 0.8, hidden: false, known_to: vec![], since: e.world.date });
        if e.execute(cmd(c, "people.assassinate", json!({"person": E::Person(p), "method": "suicide"}))).is_err() { continue; }
        for _ in 0..5 { e.step_month(&[]); }
        if e.world.person(p).status != LifeStatus::Dead { continue; }
        done += 1;
        let ev = e.world.events.iter().find(|x| x.key == "people.died_suddenly" && x.entities.contains(&E::Person(p))).expect("a sudden death is reported");
        assert_eq!(ev.args.get("method").and_then(|v| v.as_str()), Some("#method.suicide"));
        assert!(e.world.person(friend).memories.iter().any(|m| m.key == "memory.suspects_state"), "a shrewd friend does not believe it");
    }
    println!("carried out in {done} of 8 worlds");
    assert!(done > 0);
}

#[test]
fn a_cyberattack_puts_power_lines_out_for_hours() {
    let mut e = engine(7);
    let (a, c) = (id("RUS"), id("POL"));
    let ids: Vec<u16> = e.world.country(c).regions.iter().map(|r| r.id.0).collect();
    let before: Vec<f64> = e.world.network.edges.iter().map(|x| x.damage).collect();
    let loss = |seed: &str| {
        let mut w = e.world.clone();
        let cause = w.cause(None, "cause.people.op", args! {}, false);
        ops::cyberattack(&mut w, &e.ctx(), a, c, "power", 0.0, &mut e.ctx().rng(seed, 0), cause);
        w.network.edges.iter().zip(&before).map(|(x, b)| (x.damage - b) / (1.0 - b).max(1e-9)).collect::<Vec<f64>>()
    };
    let (one, two) = (loss("one"), loss("two"));
    assert_eq!(one, two);
    let hit: Vec<(usize, f64)> = one.iter().copied().enumerate().filter(|x| x.1 > 0.0).collect();
    assert!(!hit.is_empty() && hit.len() <= 3, "{hit:?}");
    for (i, x) in hit {
        let edge = &e.world.network.edges[i];
        assert!(edge.mode == Mode::Power && (ids.contains(&edge.a) || ids.contains(&edge.b)));
        assert!((x - 3.0 / 730.5).abs() < 1e-9, "{x}");
    }
}

#[test]
fn a_secret_comes_out_through_those_ready_to_talk() {
    let mut e = engine(7);
    let c = id("POL");
    let p = adult_staff(&e, c, 3);
    let (x, friend, foe) = (p[0], p[1], p[2]);
    let date = e.world.date;
    for (q, loyalty, opinion) in [(friend, 0.95, 0.9), (foe, 0.05, -0.9)] {
        let y = e.world.person_mut(q);
        y.traits.loyalty = loyalty;
        y.fear = 0.0;
        y.memories = vec![Memory::new(date, E::Person(x), opinion, "memory.rewarded")];
    }
    let secret = |key: &str, severity: f64, by: Vec<E>| Secret { key: key.into(), args: args! {"year" => 2020}, severity, known_by: by, public: false, fake: false };
    e.world.person_mut(x).secrets = vec![secret("covered_crime", 0.9, vec![E::Person(friend)]), secret("affair", 0.2, vec![E::Person(foe)])];
    let rs = ni_people::rules::rules(&e.data);
    let found = |w: &World, seed: u64| {
        let mut w = w.clone();
        assert!(intel::dig(&mut w, c, x, &mut e.ctx().rng("dig", seed), rs));
        w.person(x).secrets.iter().position(|s| s.known_by.contains(&E::Country(c))).unwrap()
    };
    for seed in 0..12 { assert_eq!(found(&e.world, seed), 1); }
    let mut alone = e.world.clone();
    for s in &mut alone.person_mut(x).secrets { s.known_by.clear(); }
    let seen: Vec<usize> = (0..40).map(|s| found(&alone, s)).collect();
    assert!(seen.contains(&0) && seen.contains(&1), "{seen:?}");
}

#[test]
fn a_published_operation_gives_the_victim_a_grievance_and_a_domestic_one_does_not() {
    let mut e = engine(23);
    let (c, t) = (id("TUR"), id("GRC"));
    rich(&mut e, c);
    let abroad = e.execute(cmd(c, "people.cyberattack", json!({"country": E::Country(t), "sector": "government"}))).unwrap().data["op"].as_u64().unwrap() as usize;
    let who = adult_staff(&e, c, 1);
    let home = plan(&mut e, c, &who, false);
    let mut w = e.world.clone();
    for i in [abroad, home] { ops::expose(&mut w, &e.ctx(), i, "leak"); }
    let list: Vec<_> = w.info.unmasked.iter().filter(|u| u.by == c).map(|u| (u.against, u.weight)).collect();
    assert_eq!(list, vec![(t, 0.45)]);
}

#[test]
fn what_services_can_see_of_a_state_hangs_on_its_capital() {
    let mut e = engine(1);
    let rs = ni_people::rules::rules(&e.data);
    let (can, usa, mex, rus) = (id("CAN"), id("USA"), id("MEX"), id("RUS"));
    let see = |e: &Engine, b: CountryId| make::closeness(&e.world, can, b, rs);
    assert!(e.world.country(usa).regions[0].id != e.world.country(usa).capital);
    assert!(make::closeness(&e.world, mex, usa, rs) > make::closeness(&e.world, mex, rus, rs) + 0.05);
    let before = (see(&e, usa), see(&e, rus));
    for c in [usa, rus] { e.world.country_mut(c).regions.reverse(); }
    assert_eq!(before, (see(&e, usa), see(&e, rus)));
}

#[test]
fn people_of_a_nation_bear_names_of_that_nation() {
    let e = engine(5);
    let d = data();
    let map = d.extra("people/cultures.json").unwrap();
    let nations = map["nations"].as_object().unwrap();
    let forms = |v: &Value| -> Vec<String> { v.as_array().unwrap().iter().flat_map(|x| { let x = x.as_str().unwrap(); ["pl", "en"].map(|l| spelled(x, l).to_string()) }).flat_map(|x| x.split('/').map(String::from).collect::<Vec<_>>()).collect() };
    let mut held = 0;
    let mut odd = vec![];
    let mut real: Vec<String> = vec![];
    for c in &e.world.countries {
        let Some(mix) = nations.get(&c.iso3) else { continue };
        let pools: Vec<(HashSet<String>, HashSet<String>)> = mix.as_object().unwrap().keys().map(|k| {
            let v = d.extra(&format!("people/names/nations/{k}.json")).unwrap();
            ([forms(&v["male"]), forms(&v["female"])].concat().into_iter().collect(), forms(&v["last"]).into_iter().collect())
        }).collect();
        let denied: HashSet<String> = mix.as_object().unwrap().keys().flat_map(|k| serde_json::from_value::<Vec<String>>(d.extra(&format!("people/names/nations/{k}.json")).unwrap()["denied"].clone()).unwrap()).collect();
        if c.iso3 == "PSE" { assert!(denied.contains("Yasser Arafat"), "the read set lacks a former head of state"); }
        let written = d.extra(&format!("politics/{}.json", c.iso3)).map_or(String::new(), |v| v.to_string());
        for p in e.world.people.iter().filter(|p| p.country == c.id) {
            if written.contains(&p.called("en")) || written.contains(&p.name()) { continue; }
            held += 1;
            let named: Vec<String> = ["pl", "en"].map(|l| p.called(l)).into_iter().chain(p.family.iter().flat_map(|r| ["pl", "en"].map(|l| spelled(&r.name, l).to_string()))).collect();
            real.extend(named.into_iter().filter(|x| denied.contains(x)).map(|x| format!("{} {x}", c.iso3)));
            if !["pl", "en"].iter().all(|l| pools.iter().any(|(first, last)| first.contains(spelled(&p.first, l)) && last.contains(spelled(&p.last, l)))) { odd.push(format!("{} {}", c.iso3, p.called("en"))); }
        }
    }
    println!("{held} people of {} nations", nations.len());
    assert!(real.is_empty(), "{} bear the name of a real person: {:?}", real.len(), &real[..real.len().min(40)]);
    assert!(held > 1000 && odd.is_empty(), "{} of {held}: {:?}", odd.len(), &odd[..odd.len().min(40)]);
    let shared = |a: &str, b: &str| { let of = |k: &str| -> HashSet<String> { forms(&d.extra(&format!("people/names/nations/{k}.json")).unwrap()["last"]).into_iter().collect() }; let (a, b) = (of(a), of(b)); a.intersection(&b).count() as f64 / a.len() as f64 };
    for (a, b) in [("IDN", "MMR"), ("IDN", "PHL"), ("AFG", "BTN"), ("COD", "ZAF"), ("HTI", "TTO")] { assert!(shared(a, b) < 0.25, "{a} and {b} share {:.2} of their surnames", shared(a, b)); }
}

fn runs(e: &mut Engine, p: PersonId, by: CountryId) { make::tie_between(&mut e.world, E::Person(p), E::Country(by), TieKind::Agent, 0.7, true, vec![by]); }

#[test]
fn no_head_of_state_or_of_government_is_an_agent_and_one_who_rises_is_held_by_his_file() {
    for seed in 1..5 {
        let e = engine(seed);
        let agents: Vec<PersonId> = e.world.ties.list.iter().filter(|t| t.kind == TieKind::Agent).filter_map(|t| if let E::Person(p) = t.from { Some(p) } else { None }).collect();
        assert!(agents.len() > 20 && agents.iter().all(|p| !intel::leads(&e.world, *p)));
    }
    let mut e = engine(1);
    let (pol, rus) = (id("POL"), id("RUS"));
    let head = e.world.country(pol).politics.leader();
    rich(&mut e, rus);
    assert!(e.preview(&cmd(rus, "people.recruit", json!({"person": E::Person(head), "budget": 1.0}))).is_err());
    let p = adult_staff(&e, pol, 1)[0];
    runs(&mut e, p, rus);
    e.world.country_mut(pol).politics.government.leader = p;
    e.world.country_mut(pol).services.counter = 1.0;
    e.step_month(&[]);
    let tie = |k: TieKind| e.world.ties.of(E::Person(p)).any(|t| t.kind == k && t.to == E::Country(rus));
    assert!(!tie(TieKind::Agent) && tie(TieKind::Leverage));
    assert!(e.world.person(p).secrets.iter().any(|s| s.key == "foreign_contacts" && !s.public && s.known_by.contains(&E::Country(rus))));
    assert!(!e.world.events.iter().any(|x| x.key == "people.spy_found" && x.args["who"] == json!(E::Person(p))));
    assert!(e.world.events.iter().any(|x| x.key == "people.agent_risen" && x.visible_to(rus) && !x.visible_to(pol)));
    for k in ["event.people.agent_risen.title", "event.people.agent_risen.body", "why.ai.people.spy"] { assert!(data().has_text(k), "{k}"); }
}

#[test]
fn a_proven_spy_is_evidence_in_court_and_the_government_weighs_his_arrest() {
    let mut e = engine(1);
    let (pol, rus) = (id("POL"), id("RUS"));
    let p = adult_staff(&e, pol, 1)[0];
    e.world.person_mut(p).secrets.clear();
    runs(&mut e, p, rus);
    let rs = ni_people::rules::rules(&e.data);
    let weighs = |e: &Engine| e.candidates(pol).iter().any(|c| c.key == "why.ai.people.spy" && c.params["person"] == json!(E::Person(p)));
    assert!(ops::evidence(&e.world, pol, p, rs) == 0.0 && !weighs(&e));
    for _ in 0..240 {
        e.world.country_mut(pol).services.counter = 1.0;
        e.step_month(&[]);
        if intel::spies(&e.world, pol).any(|x| x.0 == p) { break; }
        assert!(e.world.person(p).active());
    }
    assert!(ops::evidence(&e.world, pol, p, rs) > 0.5 && weighs(&e));
}
