mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

fn led(e: &mut Engine, c: CountryId) { e.world.country_mut(c).controller = Controller::Player { player: 0 }; rich(e, c); }
fn politician(e: &Engine, c: CountryId) -> PersonId { e.world.people.iter().filter(|p| p.country == c && p.active() && p.office.is_none() && p.party.is_some() && e.world.country(c).politics.leader() != p.id).max_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id }
fn hidden(e: &mut Engine, p: PersonId, key: &str, severity: f64) -> usize {
    e.world.person_mut(p).secrets.push(Secret { key: key.into(), args: args! {"year" => 2020}, severity, known_by: vec![], public: false, fake: false });
    e.world.person(p).secrets.len() - 1
}
fn file(e: &Engine, c: CountryId, p: PersonId) -> Value { e.query(me(c), "people.files", &json!({"about": E::Person(p)})).unwrap().as_array().unwrap().first().cloned().unwrap_or_default() }

#[test]
fn what_an_operation_finds_stays_in_a_file_after_it_ends() {
    let mut e = engine(1);
    let c = id("POL");
    led(&mut e, c);
    let p = politician(&e, c);
    e.world.person_mut(p).secrets.clear();
    e.world.ties.cut(E::Person(p), |t| t.hidden);
    let firm = e.world.country(c).firms[0].id;
    e.world.ties.add(Tie { from: E::Person(p), to: E::Firm(firm), kind: TieKind::Owes, strength: 0.6, since: e.world.date, hidden: true, known_to: vec![] });
    assert!(file(&e, c, p).is_null(), "nothing is known yet");
    let op = e.execute(cmd(c, "people.surveil", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    for _ in 0..4 { e.step_month(&[]); }
    assert_eq!(e.world.ops[op].status, OpStatus::Succeeded);
    let f = file(&e, c, p);
    let leaf = f["leaves"].as_array().unwrap().iter().find(|l| l["key"] == "tie").unwrap().clone();
    assert_eq!((leaf["op"].as_u64(), leaf["names"][0]["id"].clone()), (Some(op as u64), json!(E::Firm(firm))), "{f}");
    assert_eq!(leaf["breach"].as_f64().unwrap() > 0.0, oversight::breach(&e.world.ops[op]) > 0.0);
    assert!(f["strength"].as_f64().unwrap() > 0.0 && !f["knows"].as_array().unwrap().is_empty());
    e.world.country_mut(c).services.findings.clear();
    e.world.country_mut(c).services.watched.clear();
    for _ in 0..2 { e.step_month(&[]); }
    assert!(file(&e, c, p)["leaves"].as_array().unwrap().iter().any(|l| l["key"] == "tie"), "the file outlives the operation and the finding");
}

#[test]
fn a_save_without_files_shows_what_its_services_know() {
    let mut e = engine(2);
    let c = id("DEU");
    rich(&mut e, c);
    let p = politician(&e, c);
    let n = hidden(&mut e, p, "bribe_taken", 0.7);
    let op = e.execute(cmd(c, "people.gather", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    e.world.ops[op].status = OpStatus::Succeeded;
    e.world.person_mut(p).secrets[n].known_by.push(E::Country(c));
    assert!(e.world.country(c).services.files.is_empty());
    led(&mut e, c);
    let f = file(&e, c, p);
    let leaf = f["leaves"].as_array().unwrap().iter().find(|l| l["text"] == e.data.text("pl", "secret.bribe_taken")).unwrap().clone();
    assert_eq!(leaf["op"].as_u64(), Some(op as u64));
    assert!(e.query(me(c), "people.files", &json!({})).unwrap().as_array().unwrap().iter().any(|x| x["id"] == json!(E::Person(p))));
    assert!(e.query(me(id("FRA")), "people.files", &json!({"country": E::Country(c)})).unwrap().as_array().unwrap().iter().all(|x| x["leaves"].as_array().unwrap().iter().all(|l| l["op"].as_u64() != Some(op as u64))), "another state sees only its own");
}

fn known(e: &mut Engine, c: CountryId, p: PersonId, key: &str, severity: f64) -> usize {
    e.world.person_mut(p).secrets.clear();
    let n = hidden(e, p, key, severity);
    e.world.person_mut(p).secrets[n].known_by.push(E::Country(c));
    n
}
fn gathered(e: &mut Engine, c: CountryId, p: PersonId, breach: f64) -> usize {
    let op = e.execute(cmd(c, "people.gather", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    e.world.ops[op].status = OpStatus::Succeeded;
    e.world.ops[op].progress = 1.0;
    e.world.ops[op].params["outside"] = json!(breach);
    op
}
fn courts(e: &mut Engine, c: CountryId, free: f64) { let i = e.data.policy("judicial_independence"); e.world.country_mut(c).policies[i.i()] = free; }
fn give(c: CountryId, p: PersonId, more: Value) -> Command { let mut v = more; v["file"] = json!(E::Person(p)); cmd(c, "people.give_file", v) }
fn tried(free: f64, severity: f64, breach: f64) -> (Engine, usize, usize, PersonId) {
    let mut e = engine(5);
    let c = id("POL");
    led(&mut e, c);
    courts(&mut e, c, free);
    let p = politician(&e, c);
    known(&mut e, c, p, "covered_crime", severity);
    let op = gathered(&mut e, c, p, breach);
    let out = e.execute(give(c, p, json!({"way": "court"}))).unwrap();
    assert_eq!(out.key, "result.people.files_court");
    let i = e.world.interest.probes.iter().position(|q| json!(q.id) == out.data["probe"]).unwrap();
    e.world.interest.probes[i].stage = ProbeStage::Charged;
    e.world.interest.probes[i].evidence = 1.0;
    let months = interest::risk::trial_months(&e.world, c, rules::rules(&data())).round() as i32;
    e.world.interest.probes[i].moved = e.world.date.plus(-months);
    (e, i, op, p)
}

#[test]
fn a_court_throws_out_what_was_got_by_a_graver_wrong_than_the_deed() {
    for (free, severity, breach, stands) in [(0.95, 0.5, 0.8, false), (0.95, 0.8, 0.5, true), (0.95, 0.5, 0.0, true)] {
        let (mut e, i, op, p) = tried(free, severity, breach);
        let before = e.world.interest.probes.len();
        let d = data();
        let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
        let shown = files::hear(&mut e.world, &ctx, i);
        let q = &e.world.interest.probes[i];
        assert_eq!(q.papers[0].out, !stands, "{free} {severity} {breach}");
        assert_eq!(shown > 0.0, stands);
        assert_eq!(e.world.ops[op].published.is_some(), !stands, "what is thrown out comes out with the operation behind it");
        if stands { assert_eq!(q.evidence, 1.0); continue; }
        assert!(q.evidence < 1.0);
        assert!(e.world.events.iter().any(|x| x.key == "people.files_thrown" && x.visibility == Visibility::Public));
        assert!(e.world.interest.probes.len() > before, "the one who gave the order faces a case of his own");
        assert!(e.world.interest.probes.iter().all(|q| q.papers.is_empty() || q.who == p));
    }
}

#[test]
fn a_court_that_serves_the_ruler_takes_what_it_is_given() {
    let mut e = engine(6);
    let c = id("RUS");
    led(&mut e, c);
    courts(&mut e, c, 0.05);
    let p = politician(&e, c);
    known(&mut e, c, p, "covered_crime", 0.3);
    let outside = oversight::outside(&e.world, &e.data, c, "gather", false, E::Person(p));
    assert!(files::stands(0.3, outside), "where no court has to be asked no law is broken: {outside}");
    let v = e.preview(&give(c, p, json!({"way": "court"}))).unwrap();
    assert!((v.effects["files_proof"] - v.effects["files_kept"]).abs() < 1e-9 && !v.warnings.iter().any(|w| w.contains("thrown")));
}

#[test]
fn a_leak_ends_in_a_scandal_and_hides_its_hand_until_somebody_talks() {
    let mut e = engine(7);
    let c = id("POL");
    led(&mut e, c);
    let p = politician(&e, c);
    let n = known(&mut e, c, p, "bribe_taken", 0.7);
    let (m, _) = e.world.country(c).media.iter().enumerate().max_by(|a, b| a.1.independence.total_cmp(&b.1.independence)).unwrap();
    let v = e.preview(&give(c, p, json!({"way": "leak", "to": E::Media(c, m as u8)}))).unwrap();
    assert!(v.effects["files_scandal"] > 0.0 && v.warnings.contains(&"warn.people.files_traced".to_string()));
    let op = e.execute(give(c, p, json!({"way": "leak", "to": E::Media(c, m as u8)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    assert!(oversight::breach(&e.world.ops[op]) > 0.0, "to leak a file is against the law where there are courts");
    assert!(!e.world.ops[op].insiders.is_empty());
    for x in e.world.ops[op].insiders.clone() { let y = e.world.person_mut(x.person); y.traits.loyalty = 1.0; y.traits.integrity = 0.2; y.traits.greed = 0.2; y.traits.courage = 0.4; y.memories.clear(); }
    for _ in 0..4 { if e.world.person(p).secrets[n].public { break; } e.step_month(&[]); }
    assert!(e.world.person(p).secrets[n].public, "the newsroom prints it");
    assert!(e.world.events.iter().any(|x| x.key == "people.scandal" && x.entities.contains(&E::Person(p))));
    assert!(e.world.ops[op].published.is_none(), "nobody has talked yet");
    let d = data();
    let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
    ops::expose(&mut e.world, &ctx, op, "leak");
    assert!(e.world.interest.probes.iter().any(|q| q.country == c && q.who != p), "and when somebody does, the services answer for it");
}

#[test]
fn a_forgery_leads_back_to_the_one_who_leaked_it() {
    let mut e = engine(8);
    let c = id("POL");
    led(&mut e, c);
    let p = politician(&e, c);
    let n = known(&mut e, c, p, "bribe_taken", 0.7);
    let s = &mut e.world.person_mut(p).secrets[n];
    s.fake = true;
    s.args.insert("quality".into(), json!(0.1));
    let op = e.execute(give(c, p, json!({"way": "leak"}))).unwrap().data["op"].as_u64().unwrap() as usize;
    assert_eq!(files::behind(&e.world, p, n), Some(op));
    let d = data();
    let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
    press::forged(&mut e.world, &ctx, p, n, Some(op));
    assert!(e.world.ops[op].published.is_some());
}

#[test]
fn a_party_leader_remembers_the_gift_and_uses_it_by_his_own_lights() {
    for bold in [true, false] {
        let mut e = engine(9);
        let c = id("POL");
        led(&mut e, c);
        let p = politician(&e, c);
        let n = known(&mut e, c, p, "bribe_taken", 0.7);
        let boss = e.world.country(c).politics.leader();
        let (i, l) = (0..e.world.country(c).politics.parties.len()).find_map(|i| e.world.country(c).politics.parties[i].leader.filter(|l| *l != boss && *l != p && e.world.person(*l).active() && e.world.person(p).party != Some(i as u8)).map(|l| (i, l))).unwrap();
        let before = e.world.country(c).politics.parties[i].relation;
        let t = &mut e.world.person_mut(l).traits;
        (t.ambition, t.integrity) = if bold { (1.0, 0.0) } else { (0.0, 1.0) };
        let op = gathered(&mut e, c, p, if bold { 0.0 } else { 0.9 });
        let out = e.execute(give(c, p, json!({"way": "party", "to": E::Party(c, i as u8)}))).unwrap();
        assert!(e.world.person(p).secrets[n].known_by.contains(&E::Person(l)));
        assert!(e.world.person(l).memories.iter().any(|m| m.key == "memory.files_given"));
        assert!(e.world.country(c).politics.parties[i].relation > before);
        let inquiry = e.world.countries.iter().flat_map(|x| &x.media).flat_map(|m| &m.inquiries).any(|q| q.about == E::Person(p) && q.secret == Some(n as u16) && q.source == Some(l));
        assert_eq!((inquiry, out.key == "result.people.files_party_used"), (bold, bold), "{op}");
    }
}

#[test]
fn a_state_pays_for_a_file_by_what_it_is_worth_to_it() {
    let mut e = engine(10);
    let (c, t) = (id("POL"), id("DEU"));
    led(&mut e, c);
    let theirs = politician(&e, t);
    let n = known(&mut e, c, theirs, "sold_secrets", 0.8);
    let before = e.world.diplomacy.score(c, t);
    let v = e.preview(&give(c, theirs, json!({"way": "state", "to": E::Country(t)}))).unwrap();
    e.execute(give(c, theirs, json!({"way": "state", "to": E::Country(t)}))).unwrap();
    assert!(e.world.person(theirs).secrets[n].known_by.contains(&E::Country(t)));
    let gain = e.world.diplomacy.score(c, t) - before;
    assert!(gain > 0.0 && (gain - v.effects["files_relations"]).abs() < 1e-6, "{gain}");
    assert!(e.world.ops.iter().rev().find(|o| o.kind == "hand_over").unwrap().insiders.iter().all(|x| x.person != theirs));
    let third = e.world.people.iter().filter(|p| p.country == c && p.active() && e.world.country(c).politics.leader() != p.id).min_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id;
    for x in e.world.people.iter_mut().filter(|p| p.country != t) { x.secrets.iter_mut().for_each(|s| s.known_by.retain(|k| *k != E::Country(t))); }
    for o in &mut e.world.ops { o.detected_by.retain(|x| *x != t); }
    for y in e.world.ties.list.iter_mut() { y.known_to.retain(|x| *x != t); }
    e.world.person_mut(third).influence = 0.05;
    let m = known(&mut e, t, third, "foreign_contacts", 0.5);
    for (score, comes) in [(-100.0, false), (80.0, true)] {
        let n = hidden(&mut e, theirs, "embezzlement", 0.9);
        e.world.person_mut(theirs).secrets[n].known_by.push(E::Country(c));
        let now = e.world.diplomacy.score(c, t);
        e.world.diplomacy.add_score(c, t, score - now);
        let out = e.execute(give(c, theirs, json!({"way": "state", "to": E::Country(t), "ask": "file"}))).unwrap();
        assert_eq!(out.data["back"].is_string(), comes, "{score} {out:?}");
        assert_eq!(e.world.person(third).secrets[m].known_by.contains(&E::Country(c)), comes);
    }
    let f = file(&e, c, third);
    assert!(f["leaves"].as_array().unwrap().iter().any(|l| l["how"].as_str().unwrap().contains(&e.data.countries[t.i()].name_pl)), "{f}");
}

#[test]
fn a_person_shown_his_file_yields_or_speaks() {
    let mut e = engine(11);
    let c = id("POL");
    led(&mut e, c);
    let p = politician(&e, c);
    known(&mut e, c, p, "bribe_taken", 0.9);
    for (courage, yields) in [(0.0, true), (1.0, false)] {
        let t = &mut e.world.person_mut(p).traits;
        (t.courage, t.integrity, t.aggression) = (courage, courage, courage);
        let out = e.execute(give(c, p, json!({"way": "person", "demand": "support"}))).unwrap();
        assert_eq!(out.data["succeeded"], json!(yields));
    }
    assert!(e.world.person(p).secrets[0].public, "a brave man tells it himself");
    assert_eq!(e.world.country(c).services.files[&E::Person(p)].given.len(), 2);
}

fn minister(e: &mut Engine, c: CountryId, not: PersonId) -> PersonId {
    let boss = e.world.country(c).politics.leader();
    if let Some(x) = e.world.country(c).politics.holder(Office::Justice).filter(|x| *x != not && e.world.person(*x).active()) { return x; }
    let x = e.world.people.iter().find(|p| p.country == c && p.active() && p.office.is_none() && p.id != not && p.id != boss).unwrap().id;
    e.world.person_mut(x).office = Some(Office::Justice);
    e.world.country_mut(c).politics.offices.push((Office::Justice, x));
    x
}
fn said(e: &mut Engine, c: CountryId, to: PersonId, text: &str, laid: Value) -> (String, Value) {
    let out = e.execute(cmd(c, "people.talk", json!({"person": E::Person(to), "text": text, "laid": laid}))).unwrap();
    let v = e.query(me(c), "people.conversation", &json!({"person": E::Person(to)})).unwrap();
    (out.data["reply"].as_str().unwrap().to_string(), v)
}

#[test]
fn the_minister_of_justice_takes_a_file_in_a_talk_and_opens_the_case() {
    let mut e = engine(12);
    let c = id("POL");
    led(&mut e, c);
    courts(&mut e, c, 0.9);
    let p = politician(&e, c);
    known(&mut e, c, p, "bribe_taken", 0.8);
    gathered(&mut e, c, p, 0.0);
    let j = minister(&mut e, c, p);
    let (r, v) = said(&mut e, c, j, "Mamy coś na posła. Co można zrobić z aktami?", json!([]));
    assert!(v["pending"].as_array().unwrap().is_empty() && !r.is_empty(), "he asks for the file: {r}");
    let file = format!("file:{}", E::Person(p));
    assert!(v["table"].as_array().unwrap().iter().any(|x| x["id"] == json!(file)), "and what he asks for can be laid on the table");
    let (r, v) = said(&mut e, c, j, "Proszę, oto one.", json!([file]));
    assert!(r.contains(&e.world.person(p).called("pl")), "{r}");
    assert_eq!(v["lines"][2]["laid"][0]["id"], json!(file));
    assert_eq!(v["pending"][0]["action"], "people.give_file");
    assert!(e.world.person(p).secrets[0].known_by.contains(&E::Person(j)));
    assert!(!e.world.interest.probes.iter().any(|q| q.who == p), "nothing is opened before the player agrees");
    e.execute(cmd(c, "people.confirm", json!({"talk": v["talk"], "index": 0}))).unwrap();
    assert!(e.world.interest.probes.iter().any(|q| q.who == p && q.papers.len() == 1));
    let (_, v) = said(&mut e, c, j, "Proszę użyć tych akt, te akta są ważne.", json!([]));
    assert!(v["pending"].as_array().unwrap().iter().any(|x| x["params"]["file"] == json!(E::Person(p))), "the file laid before is the one meant");
}

#[test]
fn each_listener_does_with_a_file_what_he_can() {
    let mut e = engine(13);
    let (c, t) = (id("POL"), id("DEU"));
    led(&mut e, c);
    let p = politician(&e, c);
    known(&mut e, c, p, "bribe_taken", 0.8);
    gathered(&mut e, c, p, 0.0);
    let file = json!([format!("file:{}", E::Person(p))]);
    let press = e.world.people.iter().find(|x| x.country == c && x.active() && matches!(x.roles[0], Role::Journalist) && matches!(x.employer, Some(E::Media(..)))).unwrap().id;
    let abroad = e.world.country(t).politics.leader();
    for (who, way) in [(press, "leak"), (abroad, "state"), (p, "person")] {
        let (r, v) = said(&mut e, c, who, "Proszę to przeczytać.", file.clone());
        assert_eq!(v["pending"][0]["params"]["way"], way, "{r}");
        assert!(!r.contains('{') && !r.contains("talk."), "{r}");
    }
    assert!(e.world.person(p).opinion_of(E::Country(c)) < 0.5);
    let plain = e.world.people.iter().find(|x| x.country == c && x.active() && x.party.is_none() && x.office.is_none() && matches!(x.roles[0], Role::UnionLeader | Role::Judge | Role::Officer)).unwrap().id;
    let (_, v) = said(&mut e, c, plain, "Proszę to przeczytać.", file);
    assert!(v["pending"].as_array().unwrap().is_empty(), "who can do nothing with it gives advice");
    assert!(e.execute(cmd(c, "people.talk", json!({"person": E::Person(plain), "text": "A to?", "laid": ["file:person:999999"]}))).is_err());
}

#[test]
fn a_warning_laid_before_an_ally_makes_his_services_surer() {
    let mut e = engine(14);
    let (c, t, foe) = (id("POL"), id("LTU"), id("BLR"));
    led(&mut e, c);
    e.world.diplomacy.add_score(c, t, 80.0);
    let now = e.world.date;
    e.world.diplomacy.warnings.retain(|x| !(x.about == foe && (x.by == c || x.by == t)));
    e.world.diplomacy.warnings.push(Omen { by: c, about: foe, on: t, kind: Peal::Attack, level: 0.8, sure: 0.9, fresh: now, band: 3, since: now });
    let boss = e.world.country(t).politics.leader();
    let before = e.world.diplomacy.score(c, t);
    let laid = json!([format!("warning:{}:attack", E::Country(foe))]);
    said(&mut e, c, boss, "Proszę to przeczytać.", laid.clone());
    let o = e.world.diplomacy.warnings.iter().find(|x| x.by == t && x.about == foe).unwrap().clone();
    assert!(o.sure > 0.5 && o.level > 0.7, "{o:?}");
    assert!(e.world.diplomacy.score(c, t) > before || before >= 100.0);
    let (r, _) = said(&mut e, c, boss, "Jeszcze raz to samo.", laid);
    let again = e.world.diplomacy.warnings.iter().filter(|x| x.by == t && x.about == foe).count();
    assert_eq!(again, 1, "{r}");
}

#[test]
fn services_start_with_leads_on_few_and_an_operation_firms_them() {
    let d = data();
    let e = engine(18);
    let rate = |k: &str| { let (n, all) = e.world.people.iter().filter(|p| p.roles[0] == Role::Mp).fold((0, 0), |(n, all), p| (n + usize::from(p.secrets.iter().any(|s| s.key == k)), all + 1)); f64::from(n as u32) / f64::from(all.max(1)) };
    assert!(rate("fatal_crash") < 0.01 && rate("gang_links") < 0.02 && rate("affair") > rate("bribe_taken"), "{} {} {} {}", rate("fatal_crash"), rate("gang_links"), rate("affair"), rate("bribe_taken"));
    let rs = ni_people::rules::rules(&d);
    for c in e.world.country_ids().filter(|c| e.world.country(*c).full()) {
        let held = e.world.people.iter().filter(|p| p.country == c && p.secrets.iter().any(|s| s.known_by.contains(&E::Country(c)))).count() as f64;
        assert!(held <= (ni_people::crew::share(&e.world, &d, c) * rs.make.watch_years * 12.0 / 2.0).round(), "{c:?} {held}");
    }
    let mut w = e.world.clone();
    let (c, p) = w.people.iter().find_map(|p| p.secrets.iter().any(|s| s.known_by == [E::Country(p.country)]).then_some((p.country, p.id))).expect("some service knows something");
    let sure = |w: &World| ni_people::files::folder(w, &d, c, E::Person(p)).leaves.iter().filter(|l| l.key == "secret").map(|l| l.sure).fold(0.0, f64::max);
    let before = sure(&w);
    let mut rng = Rng::new(1);
    assert!(ni_people::intel::dig(&mut w, c, p, &mut rng, rs));
    assert!(before < rs.intel.sure[1] && sure(&w) > before, "{before} {}", sure(&w));
}
