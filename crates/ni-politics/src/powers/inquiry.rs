use crate::{actions::warn, government, parliament, powers::panels, succession};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use EntityRef as E;

#[derive(serde::Deserialize)]
struct Rules { minority: BTreeMap<String, f64>, motion: f64, quiet: f64, months: [i32; 2] }
fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| serde_json::from_value(d.extra("politics/inquiries.json").expect("missing data/politics/inquiries.json")).expect("data/politics/inquiries.json"))
}

pub const IDS: [&str; 6] = ["inquiry_open", "inquiry_conduct", "inquiry_bargain", "inquiry_fall", "inquiry_testify", "inquiry_answer"];
const REPLIES: [&str; 3] = ["truth", "lie", "refuse"];
const SIZE: u32 = 11;
const START: f64 = 0.35;
const LINE: f64 = 0.45;
const REST: f64 = 9.0;
const PRICE: f64 = 6.0;
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("politics.")) }
pub fn defs() -> Vec<ActionDef> {
    let id = || param("inquiry", ParamKind::Number { min: 0.0, max: 1e9, unit: "index".into() });
    let who = || param("person", ParamKind::Entity { kinds: vec!["person".into()] });
    let choice = |v: Vec<&str>| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let act = |k: &str, p: Vec<ParamDef>| action(&format!("politics.{k}"), "power", false, p);
    vec![
        act("inquiry_open", vec![who()]),
        act("inquiry_conduct", vec![id(), param("way", choice(Conduct::ALL.iter().map(|x| x.id()).collect()))]),
        act("inquiry_bargain", vec![id(), who()]),
        act("inquiry_fall", vec![id()]),
        act("inquiry_testify", vec![id(), param("reply", choice(REPLIES.to_vec()))]),
        act("inquiry_answer", vec![id(), param("accept", ParamKind::Bool)]),
    ]
}

struct Affair { c: CountryId, kind: &'static str, subject: PersonId, gravity: f64, truth: f64, event: Option<u32>, cause: Option<CauseId>, desk: Option<u8> }

fn in_power(w: &World, c: CountryId, x: PersonId) -> bool {
    let (q, p) = (w.person(x), &w.country(c).politics);
    q.office.is_some_and(|o| o != Office::OppositionLeader && o != Office::Speaker) || succession::chief(w, c) == Some(x) || q.party.is_some_and(|i| p.governing(i))
}
const CORRUPTION: &str = "corruption";
const PAID: [&str; 5] = ["bribe_taken", "embezzlement", "kickbacks", "slush_fund", "insider_trading"];
fn bought(x: &Person) -> bool { x.secrets.iter().any(|s| s.public && PAID.contains(&s.key.as_str())) }
fn body(w: &World, c: CountryId, x: PersonId) -> Option<u8> { w.country(c).bureaus.affairs.iter().rev().find(|a| a.who == x).map(|a| a.desk) }
fn guilt(x: &Person) -> f64 { x.secrets.iter().filter(|s| !s.fake).map(|s| s.severity).fold(0.05, f64::max).min(1.0) }
fn blunder(w: &World, x: PersonId, o: Office) -> f64 { (1.15 - w.person(x).ability(o)).clamp(0.1, 0.95) }

const FAILURES: [(&[&str], &str, &[Office], f64); 6] = [
    (&["climate.probe_neglect", "climate.start.accident", "climate.start.mine"], "disaster", &[Office::Interior], 0.1),
    (&["plague.hidden_exposed", "plague.lab_exposed", "plague.toll_blamed", "climate.epidemic_grows"], "health", &[Office::Health], 0.0),
    (&["bank_crisis", "default", "inflation_crisis", "hyperinflation", "peg_broken", "fund_broken", "housing_crash", "bank_theft"], "bank", &[Office::Finance, Office::Economy], 0.0),
    (&["shortage"], "supply", &[Office::Energy, Office::Economy], 0.0),
    (&["tech.overrun", "tech.accident"], "waste", &[Office::Education, Office::Finance], 0.05),
    (&["politics.crackdown", "conflict.massacre_state"], "force", &[Office::Interior, Office::Defense], 0.0),
];
fn legacy(w: &World, c: CountryId) -> Option<PersonId> {
    let p = &w.country(c).politics;
    let ruled = |x: &Person| Office::CABINET.iter().chain(&[Office::HeadOfGovernment, Office::HeadOfState]).map(|o| x.months_in_post(*o)).fold(0.0, f64::max) > 6.0;
    w.people.iter().filter(|x| x.country == c && x.active() && x.office.is_none() && x.party.is_some_and(|i| !p.governing(i)) && ruled(x)).max_by(|a, b| guilt(a).total_cmp(&guilt(b)).then(b.id.cmp(&a.id))).map(|x| x.id)
}
fn affairs(w: &World, last: Date) -> Vec<Affair> {
    let mut out: BTreeMap<CountryId, Affair> = BTreeMap::new();
    let mut add = |a: Affair| { if out.get(&a.c).is_none_or(|b| b.gravity < a.gravity) { out.insert(a.c, a); } };
    let holder = |c: CountryId, o: Office| government::valid(w, c, w.country(c).politics.holder(o));
    for e in w.events.iter().rev().skip_while(|e| e.date > last).take_while(|e| e.date == last) {
        let Some(c) = e.countries.first().copied().filter(|c| w.country(*c).alive()) else { continue };
        let named = e.entities.iter().find_map(|x| if let E::Person(p) = x { Some(*p) } else { None }).filter(|p| w.person(*p).country == c && w.person(*p).active());
        let g = (e.importance / 100.0).clamp(0.0, 1.0);
        let made = |kind, subject: Option<PersonId>, gravity: f64, truth: f64| subject.map(|subject| Affair { c, kind, subject, gravity, truth, event: Some(e.id), cause: e.cause, desk: None });
        let a = match e.key.as_str() {
            "people.scandal" => named.filter(|x| w.person(*x).office.is_some() || w.person(*x).party.is_some() && w.person(*x).influence > 0.4).and_then(|x| made(if bought(w.person(x)) { CORRUPTION } else { "scandal" }, Some(x), g + 0.1 * f64::from(u8::from(in_power(w, c, x))), guilt(w.person(x)))),
            "politics.audit_theft" | "politics.rollout_exposed" | "climate.probe_found" => named.and_then(|x| made("theft", Some(x), g, 0.8)),
            "climate.cover_up" => made("disaster", holder(c, Office::Interior), g + 0.1, 0.8),
            "state.affair" => named.and_then(|x| made(CORRUPTION, Some(x), g + 0.1 * f64::from(u8::from(in_power(w, c, x))), guilt(w.person(x)))).map(|a| Affair { desk: body(w, c, a.subject), ..a }),
            "people.interest_charged" => named.and_then(|x| made("corruption", Some(x), g + 0.1, guilt(w.person(x)))),
            k => FAILURES.iter().find(|f| f.0.contains(&k)).and_then(|f| { let (o, x) = f.2.iter().find_map(|o| holder(c, *o).map(|x| (*o, x)))?; made(f.1, Some(x), g + f.3, blunder(w, x, o)) }),
        };
        if let Some(a) = a { add(a); }
    }
    for x in w.wars.iter().filter(|x| x.until == Some(last)) {
        let lost = matches!(x.outcome.as_deref(), Some("cession" | "puppet" | "capitulation"));
        let (side, n) = if x.score < 0.0 { (&x.attackers, 0) } else { (&x.defenders, 1) };
        let c = if lost { side[0] } else { x.attackers[0] };
        let toll = x.losses[if lost { n } else { 0 }] / (w.country(c).population() * 1000.0).max(1.0);
        let g = if lost { 0.75 } else { (0.25 + 40.0 * toll).min(0.6) };
        if !w.country(c).alive() { continue; }
        if let Some(who) = holder(c, Office::Defense).or(holder(c, Office::ArmyChief)) { add(Affair { c, kind: "war", subject: who, gravity: g, truth: blunder(w, who, Office::Defense), event: None, cause: Some(x.cause), desk: None }); }
    }
    for o in w.ops.iter().filter(|o| o.published == Some(last) && w.country(o.actor).alive()) {
        if let Some(x) = holder(o.actor, Office::IntelligenceChief) { add(Affair { c: o.actor, kind: "services", subject: x, gravity: 0.5, truth: 0.75, event: None, cause: Some(o.cause), desk: None }); }
    }
    for c in w.country_ids().filter(|c| w.country(*c).full() && w.country(*c).politics.regime.democratic() && w.country(*c).politics.government.since == last) {
        if let Some(x) = legacy(w, c) { let g = guilt(w.person(x)); add(Affair { c, kind: "legacy", subject: x, gravity: 0.3 + 0.5 * g, truth: g, event: None, cause: None, desk: None }); }
    }
    out.into_values().collect()
}

pub fn wish(w: &World, c: CountryId, i: u8, subject: PersonId, gravity: f64) -> f64 {
    let p = &w.country(c).politics;
    let q = &p.parties[i as usize];
    let (own, ruling) = (w.person(subject).party == Some(i), in_power(w, c, subject));
    if own { return 0.45 * gravity - 0.6; }
    match (ruling, p.governing(i)) {
        (true, true) => 0.45 * gravity - 0.35 - 0.4 * q.relation,
        (true, false) => 0.1 + 0.6 * gravity - 0.35 * q.relation,
        (false, true) => 0.05 + 0.5 * gravity,
        (false, false) => 0.45 * gravity - 0.1,
    }
}
fn ballot(w: &World, c: CountryId, subject: PersonId, gravity: f64) -> (Vec<u8>, u32, u32) {
    let p = &w.country(c).politics;
    let yes: Vec<u8> = (0..p.parties.len() as u8).filter(|i| p.parties[*i as usize].seats > 0 && !p.parties[*i as usize].banned && wish(w, c, *i, subject, gravity) > 0.2).collect();
    let n = yes.iter().map(|i| p.parties[*i as usize].seats).sum();
    (yes, n, p.parties.iter().filter(|q| !q.banned).map(|q| q.seats).sum::<u32>().max(1))
}
fn needed(data: &GameData, co: &Country, all: u32) -> (u32, bool) { match rules(data).minority.get(&co.iso3) { Some(k) => ((all as f64 * k).ceil() as u32, true), None => (all / 2 + 1, false) } }
fn busy(p: &Politics, x: PersonId, now: Date) -> bool { let q = &p.powers.commissions; q.iter().filter(|i| i.open()).count() >= 2 || q.iter().any(|i| i.subject == x && (i.open() || now.months_since(i.opened) < 24)) }

fn witnesses(w: &World, c: CountryId, x: PersonId, kind: &str, forum: Forum) -> Vec<PersonId> {
    let q = w.person(x);
    let mut v: Vec<PersonId> = q.secrets.iter().filter(|s| s.severity > 0.3).flat_map(|s| s.known_by.iter()).filter_map(|e| if let E::Person(p) = e { Some(*p) } else { None }).collect();
    let mut near: Vec<(f64, PersonId)> = w.ties.of(E::Person(x)).map(|t| (t.strength, t.to)).chain(w.ties.dependents(E::Person(x)).map(|t| (t.strength, t.from))).filter_map(|(s, e)| if let E::Person(p) = e { Some((s, p)) } else { None }).collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    v.extend(near.into_iter().map(|x| x.1).take(3));
    let p = &w.country(c).politics;
    let desks: &[Office] = match kind { "war" => &[Office::ArmyChief, Office::Defense, Office::Foreign, Office::IntelligenceChief], "bank" => &[Office::CentralBankGovernor, Office::Finance, Office::Economy], "disaster" => &[Office::Interior, Office::Health, Office::Energy], _ => &[Office::Justice, Office::Interior, Office::IntelligenceChief] };
    v.extend(desks.iter().filter_map(|o| p.holder(*o)));
    if forum == Forum::Parliament && in_power(w, c, x) { v.extend(succession::chief(w, c)); }
    v.push(x);
    let mut seen = BTreeSet::new();
    v.retain(|p| w.people.get(p.i()).is_some_and(|q| q.country == c && q.active()) && seen.insert(*p));
    v.truncate(10);
    if !v.contains(&x) { v.push(x); }
    v
}

#[allow(clippy::too_many_arguments)]
fn set_up(w: &mut World, ctx: &Ctx, a: &Affair, forum: Forum, by: Option<u8>, minority: bool, votes: (u32, u32), rng: &mut Rng) -> u32 {
    let (c, now) = (a.c, w.date);
    let r = rules(ctx.data);
    let queue = witnesses(w, c, a.subject, a.kind, forum);
    let p = &w.country(c).politics;
    let (seats, members) = if forum == Forum::Parliament {
        let s = panels::split(p, if p.seats_total < 80 { 7 } else { SIZE });
        let m: Vec<PersonId> = panels::pick(w, ctx.data, c, &s, Office::Justice, &[a.subject].into_iter().collect()).into_iter().filter(|x| *x != a.subject).collect();
        (s, m)
    } else { (vec![], [Office::IntelligenceChief, Office::Justice, Office::Interior, Office::HeadOfGovernment].iter().filter_map(|o| government::valid(w, c, p.holder(*o))).filter(|x| *x != a.subject && succession::chief(w, c) != Some(*x)).collect()) };
    let p = &w.country(c).politics;
    let head = if minority { let mut v = seats.clone(); v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.get((p.powers.next_commission % 2) as usize).or(v.first()).map(|x| x.0) } else { by };
    let chair = members.iter().copied().find(|x| w.person(*x).party == head).or(members.first().copied());
    let id = p.powers.next_commission;
    let long = if forum == Forum::Parliament { rng.range(r.months[0] as f64, r.months[1] as f64) as i32 } else { 3 + rng.range(0.0, 4.0) as i32 };
    let made = Commission { id, kind: a.kind.into(), forum, phase: Sitting::Hearings, subject: a.subject, cause: a.cause, event: a.event, by, minority, votes, chair, members, seats, opened: now, due: now.plus(long), ended: None, gravity: a.gravity, truth: a.truth, proof: START, smear: 0.0, queue, hearings: vec![], conduct: Conduct::Cooperate, chosen: false, ways: vec![], bought: vec![], finding: None, tally: (0, 0), demand: None, obeyed: None, desk: a.desk, found: vec![] };
    let usual = usual(w, c, &made);
    let q = &mut w.country_mut(c).politics.powers;
    q.next_commission += 1;
    q.commissions.push(Commission { conduct: usual, ..made });
    if q.commissions.len() > 24 { if let Some(i) = q.commissions.iter().position(|x| !x.open()) { q.commissions.remove(i); } }
    let k = government::weight(w.country(c));
    let who = E::Person(a.subject);
    let args = args! {"country" => E::Country(c), "who" => who, "matter" => format!("#inquiry.{}", a.kind), "yes" => votes.0, "no" => votes.1};
    let mut e = Event::new(match forum { Forum::Parliament => "politics.inquiry_opened", Forum::Party => "politics.inquiry_party", Forum::Service => "politics.inquiry_service" }, (30.0 + 35.0 * a.gravity) * k).country(c).entity(who).args(args);
    if let Some(i) = by { e = e.entity(E::Party(c, i)); }
    if let Some(x) = a.cause { e = e.cause(x); }
    w.emit(if forum == Forum::Parliament { e } else { e.secret(vec![c]) });
    id
}
fn usual(w: &World, c: CountryId, q: &Commission) -> Conduct {
    if q.forum != Forum::Parliament || !in_power(w, c, q.subject) { return Conduct::Cooperate; }
    let Some(b) = succession::chief(w, c).map(|x| w.person(x)) else { return Conduct::Cooperate };
    let t = &b.traits;
    if t.integrity > 0.6 || q.truth < 0.25 { Conduct::Cooperate } else if t.cunning > 0.6 && t.integrity < 0.35 { Conduct::Withhold } else if t.aggression > 0.7 && t.integrity < 0.45 { Conduct::Discredit } else if t.integrity < 0.5 { Conduct::Stall } else { Conduct::Cooperate }
}

fn propose(w: &mut World, ctx: &Ctx, a: &Affair) {
    let (c, now) = (a.c, w.date);
    let co = w.country(c);
    let p = &co.politics;
    if !co.full() || p.forming.is_some() || busy(p, a.subject, now) { return; }
    let mut rng = ctx.rng("politics.inquiry", c.0 as u64);
    let r = rules(ctx.data);
    if !p.regime.democratic() {
        let Some(boss) = succession::chief(w, c).filter(|b| *b != a.subject) else { return };
        let b = w.person(boss);
        let want = 0.6 * a.gravity - 0.6 * b.opinion_of(E::Person(a.subject)) + 0.2 * b.traits.cunning - 0.35;
        if w.person(a.subject).office.is_some() && rng.chance(r.quiet * want.max(0.0)) { set_up(w, ctx, a, if p.regime == Regime::OneParty { Forum::Party } else { Forum::Service }, None, false, (0, 0), &mut rng); }
        return;
    }
    if p.seats_total == 0 || !p.powers.panels.iter().any(|x| x.chair.is_some()) { return; }
    if p.anchors.get(&format!("inquiry/{}", a.kind)).is_some_and(|d| (now.0 as f64) < d + REST) { return; }
    let press = co.policy(ctx.data.policy("press_freedom"));
    if !rng.chance(r.motion * a.gravity * (0.35 + 0.65 * press)) { return; }
    let (yes, n, all) = ballot(w, c, a.subject, a.gravity);
    let Some(by) = yes.iter().copied().max_by(|x, y| p.parties[*x as usize].seats.cmp(&p.parties[*y as usize].seats).then(y.cmp(x))) else { return };
    let (need, minority) = needed(ctx.data, co, all);
    if n >= need { set_up(w, ctx, a, Forum::Parliament, Some(by), minority, (n, all - n), &mut rng); return; }
    let k = government::weight(co);
    let who = E::Person(a.subject);
    let p = &mut w.country_mut(c).politics;
    p.anchors.insert(format!("inquiry/{}", a.kind), now.0 as f64);
    if a.gravity > 0.5 { p.legitimacy = (p.legitimacy - 0.004).max(0.0); }
    w.emit(Event::new("politics.inquiry_refused", (16.0 + 22.0 * a.gravity) * k).country(c).entity(who).entity(E::Party(c, by)).args(args! {"country" => E::Country(c), "who" => who, "party" => E::Party(c, by), "matter" => format!("#inquiry.{}", a.kind), "yes" => n, "needed" => need}));
}

fn purge(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let Some(boss) = succession::chief(w, c) else { return };
    let b = w.person(boss);
    let pick = co.politics.offices.iter().map(|x| x.1).filter(|x| *x != boss && !busy(&co.politics, *x, w.date) && government::valid(w, c, Some(*x)).is_some()).map(|x| (0.5 * guilt(w.person(x)) - 0.6 * b.opinion_of(E::Person(x)) + 0.25 * b.traits.cunning - 0.2, x)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    let Some((want, x)) = pick.filter(|x| x.0 > 0.0) else { return };
    let mut rng = ctx.rng("politics.purge", c.0 as u64);
    if !rng.chance(rules(ctx.data).quiet * want / 6.0) { return; }
    let forum = if co.politics.regime == Regime::OneParty { Forum::Party } else { Forum::Service };
    let g = guilt(w.person(x));
    set_up(w, ctx, &Affair { c, kind: if g > 0.4 { "corruption" } else { "loyalty" }, subject: x, gravity: 0.3 + 0.5 * g, truth: g, event: None, cause: None, desk: None }, forum, None, false, (0, 0), &mut rng);
}

fn candour(w: &World, x: PersonId, q: &Commission) -> Reply {
    let p = w.person(x);
    let t = &p.traits;
    let friend = if x == q.subject { 0.9 } else { p.opinion_of(E::Person(q.subject)) + if p.party.is_some() && p.party == w.person(q.subject).party { 0.3 * t.loyalty } else { 0.0 } };
    let tell = 0.5 * t.integrity + 0.25 * t.courage - 0.45 * friend * q.truth.max(0.2) - 0.35 * p.fear + 0.25 * f64::from(u8::from(q.forum != Forum::Parliament));
    if tell > 0.12 { Reply::Told } else if t.cunning > 0.45 && t.integrity < 0.55 { Reply::Lied } else { Reply::Refused }
}
fn sharp(w: &World, q: &Commission) -> f64 { q.chair.filter(|y| w.person(*y).active()).map_or(0.3, |y| 0.6 * w.person(y).skill(Skill::Law) + 0.4 * w.person(y).skill(Skill::Expertise)) }
fn slip(w: &World, q: &Commission, x: PersonId) -> f64 { 0.15 + 0.6 * sharp(w, q) * (1.0 - 0.7 * w.person(x).traits.cunning) }
fn aware(w: &World, q: &Commission, x: PersonId) -> bool { x == q.subject || w.person(q.subject).secrets.iter().any(|s| s.known_by.contains(&E::Person(x))) }
fn weight(w: &World, q: &Commission, x: PersonId, reply: Reply, caught: bool) -> (f64, f64) {
    let friend = x == q.subject || w.person(x).opinion_of(E::Person(q.subject)) > -0.1;
    let knows = if aware(w, q, x) { 1.0 } else { 0.55 };
    let (signal, pull) = match reply {
        Reply::Told => (q.truth, 0.3 * knows),
        Reply::Lied if caught => ((q.truth + 0.25).min(1.0), 0.25),
        Reply::Lied => (if friend { 0.25 * q.truth } else { (q.truth + 0.4).min(1.0) }, 0.2 * knows),
        _ => (0.6, 0.08),
    };
    (signal, pull * (0.6 + 0.8 * sharp(w, q)))
}
fn hear(w: &mut World, ctx: &Ctx, c: CountryId, n: usize, x: PersonId, reply: Reply, rng: &mut Rng) {
    let q = w.country(c).politics.powers.commissions[n].clone();
    let p = w.person(x);
    let caught = reply == Reply::Lied && rng.chance(slip(w, &q, x));
    let (signal, pull) = weight(w, &q, x, reply, caught);
    let (now, k, infl) = (w.date, government::weight(w.country(c)), p.influence);
    let q = &mut w.country_mut(c).politics.powers.commissions[n];
    q.proof += pull * (signal - q.proof);
    q.hearings.retain(|h| !(h.person == x && h.reply == Reply::Called));
    q.hearings.push(Hearing { person: x, date: now, reply, caught });
    let (subject, forum) = (q.subject, q.forum);
    if forum != Forum::Parliament { return; }
    let key = if caught { "politics.inquiry_lie" } else if reply == Reply::Told && x != subject && pull * q.truth > 0.1 { "politics.inquiry_told" } else if matches!(reply, Reply::Refused | Reply::Absent) && infl > 0.45 { "politics.inquiry_silent" } else { return };
    if caught { w.person_mut(x).influence *= 0.9; let cause = w.cause(None, "cause.politics.inquiry", args! {"who" => E::Person(subject)}, false); if let Some(i) = w.person(x).party { w.impact(E::Party(c, i), -0.15 * infl, 0.0, cause); } }
    let _ = ctx;
    w.emit(Event::new(key, (18.0 + 30.0 * infl) * k).country(c).entity(E::Person(x)).entity(E::Person(subject)).args(args! {"country" => E::Country(c), "who" => E::Person(x), "subject" => E::Person(subject)}));
}

fn seat_view(w: &World, c: CountryId, q: &Commission, party: Option<u8>, m: Option<&Person>) -> f64 {
    let p = &w.country(c).politics;
    let subject = w.person(q.subject);
    let ruling = in_power(w, c, q.subject);
    let gov = party.is_some_and(|i| p.governing(i));
    let warm = party.and_then(|i| p.parties.get(i as usize)).map_or(0.0, |z| z.relation);
    let side = if party.is_some() && party == subject.party { -0.26 } else { match (ruling, gov) { (true, true) => -0.14 - 0.1 * warm, (true, false) => 0.08 - 0.05 * warm, (false, true) => 0.1, _ => 0.0 } };
    let own = m.map_or(0.0, |x| -0.12 * x.opinion_of(E::Person(q.subject)) - if q.bought.contains(&x.id) { 0.5 } else { 0.0 });
    q.proof - LINE - 0.4 * q.smear + side * m.map_or(1.0, |x| 0.5 + 0.8 * x.traits.loyalty - 0.4 * x.traits.integrity) + own
}
fn verdict(w: &World, c: CountryId, q: &Commission) -> (Ruling, u32, u32) {
    let mut v: Vec<f64> = vec![];
    if q.forum == Forum::Parliament {
        for (i, n) in &q.seats {
            let own: Vec<&Person> = q.members.iter().map(|x| w.person(*x)).filter(|x| x.active() && x.party == Some(*i)).take(*n as usize).collect();
            v.extend(own.iter().map(|x| seat_view(w, c, q, Some(*i), Some(x))));
            for _ in own.len()..*n as usize { v.push(seat_view(w, c, q, Some(*i), None)); }
        }
    } else {
        let hate = succession::chief(w, c).map_or(0.0, |b| -w.person(b).opinion_of(E::Person(q.subject)));
        v.push(0.5 * (q.proof - LINE) + 0.5 * hate);
    }
    if v.is_empty() { return (Ruling::Clears, 0, 0); }
    v.sort_by(f64::total_cmp);
    let mid = v[(v.len() - 1) / 2];
    let yes = v.iter().filter(|x| **x > 0.0).count() as u32;
    let crime = matches!(q.kind.as_str(), "corruption" | "theft" | "scandal") || q.kind == "legacy" && q.truth > 0.5;
    let f = if mid <= 0.0 { Ruling::Clears } else if mid <= 0.1 { Ruling::Blames } else if succession::chief(w, c) == Some(q.subject) { Ruling::Remove } else if mid > 0.24 && crime { Ruling::Prosecute } else { Ruling::Dismiss };
    (f, yes, v.len() as u32 - yes)
}

fn report(w: &mut World, ctx: &Ctx, c: CountryId, n: usize) {
    let now = w.date;
    let q = w.country(c).politics.powers.commissions[n].clone();
    let (f, yes, no) = verdict(w, c, &q);
    let (x, home, k) = (q.subject, E::Country(c), government::weight(w.country(c)));
    let who = E::Person(x);
    let open = q.forum == Forum::Parliament;
    let ruling = in_power(w, c, x);
    let office = w.person(x).office.is_some();
    { let q = &mut w.country_mut(c).politics.powers.commissions[n]; q.phase = Sitting::Reported; q.ended = Some(now); q.finding = Some(f); q.tally = (yes, no); if open && office && matches!(f, Ruling::Dismiss | Ruling::Prosecute) { q.demand = Some(now.plus(2)); } }
    let cause = w.cause(None, "cause.politics.inquiry", args! {"who" => who}, !open);
    let base = args! {"country" => home, "who" => who, "matter" => format!("#inquiry.{}", q.kind), "finding" => format!("#finding.inquiry.{}", f.id()), "yes" => yes, "no" => no};
    let e = Event::new("politics.inquiry_report", (32.0 + 30.0 * q.gravity + if f >= Ruling::Dismiss { 10.0 } else { 0.0 }) * k).country(c).entity(who).cause(cause).args(base);
    w.emit(if open { e } else { e.secret(vec![c]) });
    if !open {
        match f { Ruling::Prosecute => arrest(w, c, x, cause), Ruling::Dismiss | Ruling::Remove => dismiss(w, c, x, cause), _ => {} }
        return;
    }
    if f == Ruling::Clears {
        let z = w.person_mut(x);
        z.influence = (z.influence + 0.03).min(1.0);
        if q.proof > LINE + 0.1 && ruling { let co = w.country_mut(c); co.politics.legitimacy = (co.politics.legitimacy - 0.006).max(0.0); co.explain.add("legitimacy", "why.legitimacy.whitewash", -0.006, Some(cause)); w.emit(Event::new("politics.inquiry_whitewash", 34.0 * k).country(c).entity(who).cause(cause).args(args! {"country" => home, "who" => who})); }
        else if let Some(i) = q.by { w.impact(E::Party(c, i), -0.06, 0.0, cause); }
        return;
    }
    let weight = 0.1 + 0.12 * f as u8 as f64;
    w.person_mut(x).influence *= 1.0 - 0.6 * weight;
    if let Some(i) = w.person(x).party { w.impact(E::Party(c, i), -weight * (0.5 + 0.5 * q.gravity), 0.0, cause); }
    if ruling { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = (pr.scandal + 0.25 * weight).min(1.0); }
    if f == Ruling::Prosecute { charge(w, c, x, 0.35 + 0.4 * q.proof); }
    if f == Ruling::Remove { remove(w, ctx, c, cause); }
    if let Some(i) = q.by.filter(|_| f >= Ruling::Dismiss) { reform_after(w, ctx, c, i, &q.kind, who); }
}
fn charge(w: &mut World, c: CountryId, who: PersonId, evidence: f64) {
    if let Some(p) = w.interest.probes.iter_mut().find(|p| p.who == who && p.stage.open()) { p.evidence = p.evidence.max(evidence); return; }
    let (id, now) = (w.interest.id(), w.date);
    w.interest.probes.push(Probe { id, country: c, who, by: "inquiry".into(), since: now, evidence, stage: ProbeStage::Inquiry, moved: now, taken: 0.0, judge: None, papers: vec![] });
}
fn arrest(w: &mut World, c: CountryId, x: PersonId, cause: CauseId) {
    dismiss(w, c, x, cause);
    let now = w.date;
    let q = w.person_mut(x);
    q.status = LifeStatus::Arrested;
    q.memories.push(Memory { cause: Some(cause), ..Memory::new(now, E::Country(c), -0.8, "memory.arrested") });
}
fn remove(w: &mut World, ctx: &Ctx, c: CountryId, cause: CauseId) {
    let p = &w.country(c).politics;
    if p.regime == Regime::Presidential { *w.country_mut(c).politics.anchors.entry("impeachment".into()).or_insert(0.0) += 0.5; return; }
    if !p.regime.needs_majority() || p.forming.is_some() { return; }
    let r = crate::tenure::rules(ctx.data, w.country(c));
    let other = crate::tenure::rival(p, &crate::tenure::book(ctx.data).w).map(|x| x.1);
    let t = crate::tenure::tally(w, ctx.data, c, MotionKind::Censure, other.as_deref());
    if r.motion == "none" || p.tenure.motion.is_some() || !t.falls || crate::tenure::constructive(r) && other.is_none() { return; }
    let by = crate::tenure::movers(p, &t);
    crate::tenure::lay(w, ctx, c, MotionKind::Censure, by, other, &t);
    let _ = cause;
}
fn reform_after(w: &mut World, ctx: &Ctx, c: CountryId, by: u8, kind: &str, who: E) {
    let policy = if kind == "bank" { "bank_capital" } else if matches!(kind, "corruption" | "theft" | "scandal") { "anticorruption" } else { return };
    let Some(i) = ctx.data.find_policy(policy) else { return };
    let co = w.country(c);
    let d = &ctx.data.policies[i.i()];
    let (now, span) = (co.enacted(ctx.data, i), crate::laws::span(d));
    let value = (now + 0.12 * span).min(d.max);
    if value - now < 0.03 * span || co.politics.bills.iter().any(|b| b.stage == BillStage::Debate && b.ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy: p, .. } if p == policy))) { return; }
    let ops = vec![LawOp::SetPolicy { policy: policy.into(), value }];
    let lang = w.settings.lang.clone();
    let title = ctx.data.text(&lang, &format!("inquiry.law.{policy}")).to_string();
    parliament::introduce(w, ctx.data, c, title, String::new(), ops, vec![], E::Party(c, by), 0.2, false);
    let _ = who;
}
fn dismiss(w: &mut World, c: CountryId, x: PersonId, cause: CauseId) {
    let Some(o) = w.person(x).office else { return };
    let k = government::weight(w.country(c));
    w.person_mut(x).office = None;
    w.country_mut(c).politics.offices.retain(|z| z.0 != o);
    w.impact(E::Person(x), -0.4, 0.0, cause);
    w.emit(Event::new("politics.inquiry_dismissed", 38.0 * k).country(c).entity(E::Person(x)).cause(cause).args(args! {"country" => E::Country(c), "who" => E::Person(x), "office" => format!("#office.{}", o.id())}));
    government::staff_except(w, c, x);
}
fn defied(w: &mut World, c: CountryId, n: usize) {
    let x = w.country(c).politics.powers.commissions[n].subject;
    let k = government::weight(w.country(c));
    let cause = w.cause(Some(c), "cause.politics.inquiry", args! {"who" => E::Person(x)}, false);
    let co = w.country_mut(c);
    let hit = defiance(co);
    co.politics.legitimacy = (co.politics.legitimacy - hit).max(0.0);
    co.explain.add("legitimacy", "why.legitimacy.inquiry_defied", -hit, Some(cause));
    co.services.pressure.scandal = (co.services.pressure.scandal + 0.08).min(1.0);
    let lead = government::lead(&co.politics);
    for i in 0..co.politics.parties.len() { let gov = co.politics.governing(i as u8); let q = &mut co.politics.parties[i]; if lead != Some(i as u8) { q.relation = (q.relation - if gov { 0.06 } else { 0.03 }).max(-1.0); } }
    w.emit(Event::new("politics.inquiry_defied", 40.0 * k).country(c).entity(E::Person(x)).cause(cause).args(args! {"country" => E::Country(c), "who" => E::Person(x)}));
}
fn yields(w: &World, c: CountryId, q: &Commission) -> bool {
    let co = w.country(c);
    let Some(b) = succession::chief(w, c).map(|x| w.person(x)) else { return true };
    0.35 * b.traits.integrity + 0.5 * (0.5 - co.politics.approval) + 0.3 * (q.proof - 0.5) - 0.35 * b.opinion_of(E::Person(q.subject)) > 0.22
}
fn own_hand(w: &World, c: CountryId) -> bool { w.country(c).played() }
fn own_choice(w: &World, c: CountryId) -> bool { w.country(c).steered("justice") }

fn sit(w: &mut World, ctx: &Ctx, c: CountryId, n: usize) {
    let now = w.date;
    let q = w.country(c).politics.powers.commissions[n].clone();
    let mut rng = ctx.rng("politics.hearing", (c.0 as u64) << 32 | q.id as u64);
    let open = q.forum == Forum::Parliament;
    let set = |w: &mut World, f: &dyn Fn(&mut Commission)| f(&mut w.country_mut(c).politics.powers.commissions[n]);
    let p = &w.country(c).politics;
    if !matches!(w.person(q.subject).status, LifeStatus::Active | LifeStatus::Retired) || open && (!p.regime.democratic() || p.elections.last().is_some_and(|e| e.date > q.opened)) {
        set(w, &|q| { q.phase = Sitting::Dissolved; q.ended = Some(now); q.queue.clear(); });
        if open { let k = government::weight(w.country(c)); let who = E::Person(q.subject); w.emit(Event::new("politics.inquiry_dissolved", 20.0 * k).country(c).entity(who).args(args! {"country" => E::Country(c), "who" => who})); }
        return;
    }
    let ruling = in_power(w, c, q.subject);
    if ruling && !q.chosen { let u = usual(w, c, &q); set(w, &|q| q.conduct = u); }
    let way = w.country(c).politics.powers.commissions[n].conduct;
    let press = w.country(c).policy(ctx.data.policy("press_freedom"));
    let k = government::weight(w.country(c));
    if ruling && open {
        match way {
            Conduct::Cooperate => set(w, &|q| q.proof += 0.05 * (q.truth - q.proof)),
            Conduct::Discredit => set(w, &|q| q.smear = (q.smear + 0.04).min(0.4)),
            _ => {}
        }
        if way != Conduct::Cooperate && rng.chance(0.08 + 0.2 * press) {
            let cause = w.cause(None, "cause.politics.inquiry", args! {"who" => E::Person(q.subject)}, false);
            let co = w.country_mut(c);
            co.politics.legitimacy = (co.politics.legitimacy - 0.004).max(0.0);
            co.explain.add("legitimacy", "why.legitimacy.inquiry_obstructed", -0.004, Some(cause));
            for i in 0..co.politics.parties.len() { if !co.politics.governing(i as u8) { let q = &mut co.politics.parties[i]; q.relation = (q.relation - 0.03).max(-1.0); } }
            set(w, &|q| { q.proof += 0.05 * (0.8 - q.proof); q.ways.push((now, way)); q.smear *= 0.7; });
            w.emit(Event::new("politics.inquiry_obstructed", 32.0 * k).country(c).entity(E::Person(q.subject)).cause(cause).args(args! {"country" => E::Country(c), "who" => E::Person(q.subject), "way" => format!("#conduct.{}", way.id())}));
        }
    }
    let chief = succession::chief(w, c);
    for h in q.hearings.iter().filter(|h| h.reply == Reply::Called) { let r = if own_choice(w, c) { candour(w, h.person, &q) } else { Reply::Absent }; hear(w, ctx, c, n, h.person, r, &mut rng); }
    let calls = if way == Conduct::Stall && rng.chance(0.5) { 0 } else { 1 };
    for _ in 0..calls {
        let Some(x) = w.country(c).politics.powers.commissions[n].queue.first().copied() else { break };
        set(w, &|q| { q.queue.remove(0); });
        if !w.person(x).active() { continue; }
        if open && Some(x) == chief && w.country(c).played() {
            set(w, &|q| q.hearings.push(Hearing { person: x, date: now, reply: Reply::Called, caught: false }));
            w.emit(Event::new("politics.inquiry_called", 62.0).country(c).entity(E::Person(x)).args(args! {"country" => E::Country(c), "who" => E::Person(x), "subject" => E::Person(q.subject)}));
            continue;
        }
        if open && way == Conduct::Withhold && w.person(x).office.is_some() && rng.chance(0.5) { hear(w, ctx, c, n, x, Reply::Absent, &mut rng); continue; }
        let r = candour(w, x, &q);
        hear(w, ctx, c, n, x, r, &mut rng);
    }
    let q = w.country(c).politics.powers.commissions[n].clone();
    if open && rng.chance(0.1 * press) {
        if ruling { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = (pr.scandal + 0.05 * q.proof).min(1.0); }
        w.emit(Event::new("politics.inquiry_leak", (14.0 + 20.0 * q.gravity) * k).country(c).entity(E::Person(q.subject)).args(args! {"country" => E::Country(c), "who" => E::Person(q.subject)}));
    }
    if let Some(k) = q.desk { let more: Vec<PersonId> = w.country(c).bureaus.affairs.iter().filter(|a| a.desk == k && a.date > q.opened && a.who != q.subject && !q.found.contains(&a.who)).map(|a| a.who).collect(); set(w, &|q| q.found.extend(&more)); }
    let late = if way == Conduct::Stall { 6 } else { 0 };
    let waiting = q.hearings.iter().any(|h| h.reply == Reply::Called);
    if now >= q.due.plus(late) && !waiting { report(w, ctx, c, n); }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for c in w.country_ids() {
        for n in 0..w.country(c).politics.powers.commissions.len() {
            let q = &w.country(c).politics.powers.commissions[n];
            if q.open() { sit(w, ctx, c, n); continue; }
            let Some(due) = q.demand.filter(|_| q.obeyed.is_none()) else { continue };
            let x = q.subject;
            if w.person(x).office.is_none() { w.country_mut(c).politics.powers.commissions[n].obeyed = Some(true); continue; }
            if now < due { continue; }
            let ok = own_choice(w, c) && yields(w, c, q);
            w.country_mut(c).politics.powers.commissions[n].obeyed = Some(ok);
            if ok { let cause = w.cause(Some(c), "cause.politics.inquiry", args! {"who" => E::Person(x)}, false); dismiss(w, c, x, cause); } else { defied(w, c, n); }
        }
    }
    for a in affairs(w, now.plus(-1)) { propose(w, ctx, &a); }
    for c in w.country_ids() { if w.country(c).full() && w.country(c).alive() && !w.country(c).politics.regime.democratic() && !own_hand(w, c) { purge(w, ctx, c); } }
}

fn find(w: &World, cmd: &Command) -> Result<usize, String> { let id = cmd.num("inquiry")? as u32; w.country(cmd.actor).politics.powers.commissions.iter().position(|q| q.id == id).ok_or("there is no such inquiry".into()) }
fn running(w: &World, cmd: &Command) -> Result<usize, String> { let n = find(w, cmd)?; if w.country(cmd.actor).politics.powers.commissions[n].open() { Ok(n) } else { Err("this inquiry is already over".into()) } }
fn raised(w: &World, cmd: &Command) -> Result<Affair, String> {
    let (c, x) = (cmd.actor, cmd.person(w, "person")?);
    let p = w.person(x);
    if p.country != c || !p.active() { return Err("this person is not in public life here".into()); }
    if succession::chief(w, c) == Some(x) { return Err("you cannot set up an inquiry into yourself".into()); }
    let mut a = charged(w, c, x);
    let shown: f64 = if cmd.source == Source::System { cmd.opt_num("shown", 0.0) } else { 0.0 };
    if shown > 0.0 { a.gravity = a.gravity.max((0.2 + 0.7 * shown).min(0.9)); if a.kind == "suspicion" { a.kind = "scandal"; } }
    Ok(a)
}
const GROUNDS: usize = 8;
fn charged(w: &World, c: CountryId, x: PersonId) -> Affair {
    let p = w.person(x);
    let known = p.secrets.iter().filter(|s| s.public).map(|s| s.severity).fold(0.0, f64::max);
    Affair { c, kind: if bought(p) { CORRUPTION } else if known > 0.0 { "scandal" } else { "suspicion" }, subject: x, gravity: (0.2 + 0.7 * known).min(0.9), truth: guilt(p), event: None, cause: None, desk: body(w, c, x) }
}
fn grounds(w: &World, c: CountryId, sees: bool) -> Vec<(Affair, Vec<u8>, u32)> {
    let co = w.country(c);
    if !sees || !co.politics.regime.democratic() || co.politics.seats_total == 0 { return vec![]; }
    let chief = succession::chief(w, c);
    let mut list: Vec<Affair> = w.people.iter().filter(|x| x.country == c && x.active() && Some(x.id) != chief && x.secrets.iter().any(|s| s.public) && (in_power(w, c, x.id) || co.bureaus.affairs.iter().any(|a| a.who == x.id))).map(|x| charged(w, c, x.id)).collect();
    list.sort_by(|a, b| in_power(w, c, b.subject).cmp(&in_power(w, c, a.subject)).then(b.gravity.total_cmp(&a.gravity)).then(a.subject.cmp(&b.subject)));
    list.truncate(GROUNDS);
    list.into_iter().map(|a| { let (yes, n, _) = ballot(w, c, a.subject, a.gravity); (a, yes, n) }).collect()
}
fn purchase(w: &World, c: CountryId, x: PersonId) -> f64 {
    let p = w.person(x);
    let own = p.party.is_some_and(|i| w.country(c).politics.governing(i));
    (0.75 - 0.8 * p.traits.integrity + 0.35 * p.traits.greed + 0.25 * p.opinion_of(E::Country(c)) + if own { 0.25 } else { -0.05 }).clamp(0.02, 0.95)
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let co = w.country(c);
    let p = &co.politics;
    let mut out = Preview::default();
    match cmd.action.trim_start_matches("politics.") {
        "inquiry_open" => {
            let a = raised(w, cmd)?;
            if busy(p, a.subject, w.date) { return Err("this person has been looked into lately, or two inquiries are already sitting".into()); }
            out.cost.capital = PRICE;
            out.required = vec![a.subject];
            if a.kind == "suspicion" { warn(&mut out, "inquiry_flimsy"); out.effects.insert("legitimacy".into(), -0.008); }
            if p.regime.democratic() {
                if p.forming.is_some() || p.seats_total == 0 { return Err("parliament is not sitting".into()); }
                let (_, n, all) = ballot(w, c, a.subject, a.gravity);
                let (need, _) = needed(ctx.data, co, all);
                out.effects.insert("votes".into(), n as f64);
                out.effects.insert("votes_needed".into(), need as f64);
                out.success = Some(f64::from(u8::from(n >= need)));
            } else { warn(&mut out, "inquiry_quiet"); }
        }
        "inquiry_conduct" => {
            let q = &p.powers.commissions[running(w, cmd)?];
            if q.forum != Forum::Parliament { return Err("this body answers to you, not to parliament".into()); }
            let way = cmd.str("way")?;
            let way = Conduct::ALL.into_iter().find(|x| x.id() == way).ok_or("unknown way")?;
            if way == q.conduct && q.chosen { return Err("this is already so".into()); }
            if way != Conduct::Cooperate { warn(&mut out, "inquiry_seen"); out.effects.insert("legitimacy".into(), -0.004); out.cost.capital = 2.0; }
        }
        "inquiry_bargain" => {
            let q = &p.powers.commissions[running(w, cmd)?];
            let x = cmd.person(w, "person")?;
            if !q.members.contains(&x) { return Err("this person does not sit on the inquiry".into()); }
            if q.bought.contains(&x) { return Err("this member is already on our side".into()); }
            out.cost.capital = 5.0;
            out.success = Some(purchase(w, c, x));
            warn(&mut out, "inquiry_bribe");
        }
        "inquiry_fall" => {
            let q = &p.powers.commissions[running(w, cmd)?];
            if w.person(q.subject).office.is_none() || succession::chief(w, c) == Some(q.subject) { return Err("this person holds no office you could take away".into()); }
            out.cost.capital = 3.0;
            out.losers.push((E::Person(q.subject), -0.4, "why.dismissed".into()));
        }
        "inquiry_testify" => {
            let q = &p.powers.commissions[running(w, cmd)?];
            if !q.hearings.iter().any(|h| h.reply == Reply::Called) { return Err("the committee has not called you".into()); }
            if !REPLIES.contains(&cmd.str("reply")?) { return Err("unknown answer".into()); }
            if cmd.str("reply")? == "lie" { warn(&mut out, "inquiry_lie"); }
        }
        "inquiry_answer" => {
            let q = &p.powers.commissions[find(w, cmd)?];
            if q.demand.is_none() || q.obeyed.is_some() { return Err("the committee asks for nothing".into()); }
            if !cmd.flag("accept") { out.effects.insert("legitimacy".into(), -defiance(w.country(c))); warn(&mut out, "inquiry_defied"); }
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(out)
}
fn done(w: &mut World, c: CountryId, key: &str, a: Args) -> Outcome { let cause = w.cause(Some(c), "cause.politics.inquiry", a.clone(), false); Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null } }
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let seen = preview(w, ctx, cmd)?;
    let (c, act) = (cmd.actor, cmd.action.trim_start_matches("politics."));
    let mut rng = ctx.rng(&format!("politics.{act}"), c.0 as u64);
    Ok(match act {
        "inquiry_open" => {
            let a = raised(w, cmd)?;
            let who = E::Person(a.subject);
            let p = &mut w.country_mut(c).politics;
            if a.kind == "suspicion" { p.legitimacy = (p.legitimacy - 0.008).max(0.0); }
            if !p.regime.democratic() { let forum = if p.regime == Regime::OneParty { Forum::Party } else { Forum::Service }; let id = set_up(w, ctx, &a, forum, None, false, (0, 0), &mut rng); return Ok(Outcome { data: json!({"inquiry": id}), ..done(w, c, "inquiry_open", args! {"who" => who}) }); }
            let (_, n, all) = ballot(w, c, a.subject, a.gravity);
            if seen.success == Some(0.0) { return Ok(done(w, c, "inquiry_voted_down", args! {"who" => who, "yes" => n})); }
            let by = government::lead(&w.country(c).politics);
            let minority = needed(ctx.data, w.country(c), all).1;
            let id = set_up(w, ctx, &a, Forum::Parliament, by, minority, (n, all - n), &mut rng);
            Outcome { data: json!({"inquiry": id}), ..done(w, c, "inquiry_open", args! {"who" => who}) }
        }
        "inquiry_conduct" => {
            let n = running(w, cmd)?;
            let way = Conduct::ALL.into_iter().find(|x| Some(x.id()) == cmd.params["way"].as_str()).unwrap_or_default();
            let q = &mut w.country_mut(c).politics.powers.commissions[n];
            q.conduct = way;
            q.chosen = true;
            done(w, c, "inquiry_conduct", args! {"way" => format!("#conduct.{}", way.id())})
        }
        "inquiry_bargain" => {
            let (n, x) = (running(w, cmd)?, cmd.person(w, "person")?);
            let who = E::Person(x);
            if rng.chance(purchase(w, c, x)) { w.country_mut(c).politics.powers.commissions[n].bought.push(x); return Ok(done(w, c, "inquiry_bargain", args! {"who" => who})); }
            if w.person(x).traits.integrity * w.person(x).traits.courage > 0.25 {
                let out = done(w, c, "inquiry_bargain_out", args! {"who" => who});
                let pr = &mut w.country_mut(c).services.pressure;
                pr.scandal = (pr.scandal + 0.1).min(1.0);
                let q = &mut w.country_mut(c).politics.powers.commissions[n];
                q.proof += 0.15 * (0.9 - q.proof);
                let k = government::weight(w.country(c));
                w.emit(Event::new("politics.inquiry_bribe", 48.0 * k).country(c).entity(who).args(args! {"country" => E::Country(c), "who" => who}));
                return Ok(out);
            }
            done(w, c, "inquiry_bargain_no", args! {"who" => who})
        }
        "inquiry_fall" => {
            let n = running(w, cmd)?;
            let x = w.country(c).politics.powers.commissions[n].subject;
            let out = done(w, c, "inquiry_fall", args! {"who" => E::Person(x)});
            let now = w.date;
            w.person_mut(x).memories.push(Memory { cause: out.cause, ..Memory::new(now, E::Country(c), -0.5, "memory.took_the_fall") });
            dismiss(w, c, x, out.cause.unwrap_or_default());
            let q = &mut w.country_mut(c).politics.powers.commissions[n];
            q.gravity *= 0.6;
            q.due = q.due.min(now.plus(2));
            if !q.queue.contains(&x) { q.queue.insert(0, x); }
            out
        }
        "inquiry_testify" => {
            let n = running(w, cmd)?;
            let reply = match cmd.str("reply")? { "truth" => Reply::Told, "lie" => Reply::Lied, _ => Reply::Refused };
            let x = w.country(c).politics.powers.commissions[n].hearings.iter().find(|h| h.reply == Reply::Called).map(|h| h.person).ok_or("the committee has not called you")?;
            hear(w, ctx, c, n, x, reply, &mut rng);
            let caught = w.country(c).politics.powers.commissions[n].hearings.last().is_some_and(|h| h.caught);
            if caught { let co = w.country_mut(c); co.politics.legitimacy = (co.politics.legitimacy - 0.015).max(0.0); co.services.pressure.scandal = (co.services.pressure.scandal + 0.12).min(1.0); }
            done(w, c, if caught { "inquiry_caught" } else { "inquiry_testify" }, args! {})
        }
        _ => {
            let n = find(w, cmd)?;
            let yes = cmd.flag("accept");
            let q = &mut w.country_mut(c).politics.powers.commissions[n];
            q.obeyed = Some(yes);
            let x = q.subject;
            let out = done(w, c, if yes { "inquiry_accepted" } else { "inquiry_defied" }, args! {"who" => E::Person(x)});
            if yes { dismiss(w, c, x, out.cause.unwrap_or_default()); } else { defied(w, c, n); }
            out
        }
    })
}

const DEFIED: [f64; 2] = [0.012, 0.004];
fn defiance(c: &Country) -> f64 { DEFIED[usize::from(!c.politics.regime.democratic())] }

fn exposed(w: &World, d: &GameData, c: CountryId) -> Vec<Call> {
    let co = w.country(c);
    let pct = |x: f64| (x * 100.0).round();
    let chief = succession::chief(w, c);
    let mut out = vec![];
    for &(office, x) in &co.politics.offices {
        if Some(x) == chief || matches!(office, Office::OppositionLeader | Office::Speaker) { continue; }
        let p = w.person(x);
        let Some(s) = p.secrets.iter().filter(|s| s.public).max_by(|a, b| a.severity.total_cmp(&b.severity)) else { continue };
        let a = charged(w, c, x);
        let (_, n, all) = ballot(w, c, x, a.gravity);
        let need = needed(d, co, all).0;
        let who = args! {"who" => E::Person(x), "office" => format!("#office.{}", office.id())};
        let mut known = s.args.clone();
        known.extend(who.clone());
        let mut k = Call::situation(format!("scandal:{}", x.0), "scandal", "call.scandal", who.clone(), w.date, None).now(&format!("secret.{}", s.key), known)
            .because("call.why.scandal", args! {"n" => pct(s.severity), "infl" => pct(p.influence)}).stake("call.stake.scandal", args! {"n" => n, "need" => need});
        k.who = Some(x);
        k = k.reply(Answer::new("dismiss", "reply.scandal.dismiss", "politics.dismiss", json!({"office": office.id()})).says("call.says.scandal_dismiss", args! {"n" => pct(p.influence)}));
        if !busy(&co.politics, x, w.date) { k = k.reply(Answer::new("inquiry", "reply.scandal.inquiry", "politics.inquiry_open", json!({"person": E::Person(x)})).says("call.says.scandal_inquiry", args! {"n" => n, "need" => need})); }
        out.push(k.reply(Answer::quiet("none", "reply.scandal.none").says("call.says.scandal_none", args! {"n" => n, "need" => need})));
    }
    out
}

pub fn calls(w: &World, d: &GameData, c: CountryId) -> Vec<Call> {
    let co = w.country(c);
    if !co.played() { return vec![]; }
    let all = candidates(w, c);
    let pct = |x: f64| (x * 100.0).round();
    let mut out = exposed(w, d, c);
    for q in &co.politics.powers.commissions {
        let Some(o) = all.iter().find(|o| o.params["inquiry"] == json!(q.id)) else { continue };
        let named = args! {"who" => E::Person(q.subject)};
        let proof = args! {"n" => pct(q.proof), "line" => pct(LINE)};
        let with = |k: &str, v: Value| { let mut o = o.clone(); if o.params[k] != v { o.value.clear(); } o.params[k] = v; o };
        if o.action == "politics.inquiry_testify" {
            let Some(x) = q.hearings.iter().find(|h| h.reply == Reply::Called).map(|h| h.person) else { continue };
            let mut k = Call::situation(format!("testify:{}", q.id), "scandal", "call.testify", named, w.date, Some(w.date)).now("call.why.proof", proof.clone()).stake("call.stake.proof", proof);
            k.who = Some(x);
            let after = |reply: Reply| { let (signal, pull) = weight(w, q, x, reply, false); pct(q.proof + pull * (signal - q.proof)) };
            for (id, reply) in [("truth", Reply::Told), ("refuse", Reply::Refused), ("lie", Reply::Lied)] {
                let mut a = Answer::of(id, &format!("reply.testify.{id}"), &with("reply", json!(id)));
                a = if reply == Reply::Refused || aware(w, q, x) { a.says("call.says.proof", args! {"old" => pct(q.proof), "new" => after(reply), "line" => pct(LINE)}) } else { a.says("call.says.proof_unknown", Args::new()) };
                if reply == Reply::Lied { a = a.says("call.says.caught", args! {"n" => pct(slip(w, q, x))}); }
                k = k.reply(a);
            }
            out.push(k.reply(Answer::quiet("none", "reply.testify.none").says("call.says.proof", args! {"old" => pct(q.proof), "new" => after(Reply::Absent), "line" => pct(LINE)})));
        } else {
            let lost = (defiance(co) * 1000.0).round() / 10.0;
            let mut k = Call::situation(format!("verdict:{}", q.id), "scandal", "call.inquiry_demand", named.clone(), w.date, q.demand).now("call.why.proof", proof).stake("call.stake.inquiry_demand", args! {"n" => lost, "legit" => pct(co.politics.legitimacy)});
            k.who = Some(q.subject);
            out.push(k.reply(Answer::of("yes", "reply.inquiry.yes", &with("accept", json!(true))).says("call.says.inquiry_yes", named)).reply(Answer::of("no", "reply.inquiry.no", &with("accept", json!(false))).says("call.says.inquiry_no", args! {"old" => pct(co.politics.legitimacy), "new" => ((co.politics.legitimacy - defiance(co)) * 1000.0).round() / 10.0})).reply(Answer::quiet("none", "reply.inquiry.none").says("call.says.inquiry_none", args! {"old" => pct(co.politics.legitimacy), "new" => ((co.politics.legitimacy - defiance(co)) * 1000.0).round() / 10.0})));
        }
    }
    out
}

pub fn candidates(w: &World, c: CountryId) -> Vec<Candidate> {
    let mut out = vec![];
    if !w.country(c).played() { return out; }
    let cand = |action: &str, params: Value, value: &[(&str, f64)], key: &str, who: PersonId| Candidate { action: action.into(), params, value: value.iter().map(|(k, v)| (k.to_string(), *v)).collect(), key: key.into(), args: args! {"who" => E::Person(who)} };
    for q in &w.country(c).politics.powers.commissions {
        if q.open() { if let Some(h) = q.hearings.iter().find(|h| h.reply == Reply::Called) { let r = match candour(w, h.person, q) { Reply::Told => "truth", _ => "refuse" }; out.push(cand("politics.inquiry_testify", json!({"inquiry": q.id, "reply": r}), &[("survival", 0.45), ("stability", 0.2)], "why.ai.inquiry_called", q.subject)); } }
        else if q.demand.is_some() && q.obeyed.is_none() && w.person(q.subject).office.is_some() { out.push(cand("politics.inquiry_answer", json!({"inquiry": q.id, "accept": yields(w, c, q)}), &[("survival", 0.4), ("stability", 0.25)], "why.ai.inquiry_demand", q.subject)); }
    }
    out
}

pub fn query(w: &World, ctx: &Ctx, viewer: Viewer, c: CountryId, lang: &str) -> Value {
    let t = |k: &str| ctx.data.text(lang, k).to_string();
    let co = w.country(c);
    let p = &co.politics;
    let sees = viewer.sees(c);
    let person = |x: PersonId| { let q = w.person(x); json!({"id": E::Person(x), "name": q.called(lang), "face": q.face, "female": q.female, "age": q.age(w.date), "party": q.party, "influence": q.influence, "status": q.status, "office": q.office.map(|o| t(&format!("office.{}", o.id())))}) };
    let party = |i: u8| p.parties.get(i as usize).map(|q| json!({"index": i, "short": q.short, "color": q.color, "name": if lang == "pl" { &q.name_pl } else { &q.name_en }, "governing": p.governing(i)}));
    let seats = |v: &[(u8, u32)]| v.iter().map(|(i, n)| json!({"party": party(*i), "seats": n})).collect::<Vec<_>>();
    let all: u32 = p.parties.iter().filter(|q| !q.banned).map(|q| q.seats).sum::<u32>().max(1);
    let (need, minority) = needed(ctx.data, co, all);
    let affair = |x: PersonId| co.bureaus.affairs.iter().rev().find(|a| a.who == x).map(|a| json!({"date": a.date, "body": t(&format!("desk.{}", DESKS[a.desk as usize])), "amount": a.amount, "by": t(&format!("affair.by.{}", a.by)), "end": t(&format!("affair.end.{}", a.end))}));
    let subjects: Vec<Value> = grounds(w, c, sees).into_iter().map(|(a, yes, n)| json!({"person": person(a.subject), "matter": t(&format!("inquiry.{}", a.kind)), "gravity": a.gravity, "affair": affair(a.subject), "votes": n, "for": yes.into_iter().map(party).collect::<Vec<_>>(), "enough": n >= need, "busy": busy(p, a.subject, w.date)})).collect::<Vec<_>>();
    let sittings: Vec<Value> = p.powers.commissions.iter().rev().filter(|q| q.forum == Forum::Parliament || sees).map(|q| {
        let called = q.open() && q.hearings.iter().any(|h| h.reply == Reply::Called);
        let mut v = json!({
            "id": q.id, "kind": q.kind, "matter": t(&format!("inquiry.{}", q.kind)), "forum": q.forum, "forum_name": t(&format!("forum.{}", serde_json::to_value(q.forum).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())), "phase": q.phase, "open": q.open(),
            "subject": person(q.subject), "by": q.by.and_then(party), "minority": q.minority, "votes": {"yes": q.votes.0, "no": q.votes.1}, "chair": q.chair.map(person), "members": q.members.iter().map(|m| { let mut v = person(*m); v["bought"] = json!(sees && q.bought.contains(m)); if sees && viewer.country == Some(c) && q.open() { v["price"] = json!((purchase(w, c, *m) * 20.0).round() / 20.0); } v }).collect::<Vec<_>>(), "seats": seats(&q.seats),
            "opened": q.opened, "due": q.due, "ended": q.ended, "proof": (q.proof * 20.0).round() / 20.0, "line": LINE, "left": q.queue.len(),
            "hearings": q.hearings.iter().map(|h| { let known = if h.reply == Reply::Lied && !h.caught && !viewer.omniscient { Reply::Told } else { h.reply }; json!({"person": person(h.person), "date": h.date, "reply": known, "text": t(&if h.caught { "reply.caught".to_string() } else { format!("reply.{}", json!(known).as_str().unwrap_or("told")) }), "caught": h.caught}) }).collect::<Vec<_>>(),
            "conduct": if sees { json!(q.conduct) } else { Value::Null }, "chosen": sees && q.chosen, "conduct_name": t(&format!("conduct.{}", q.conduct.id())), "ways": q.ways.iter().map(|x| json!({"date": x.0, "text": t(&format!("conduct.{}", x.1.id()))})).collect::<Vec<_>>(),
            "finding": q.finding.map(|f| json!({"id": f, "text": t(&format!("finding.inquiry.{}", f.id())), "yes": q.tally.0, "no": q.tally.1})), "demand": q.demand.filter(|_| q.obeyed.is_none()), "obeyed": q.obeyed, "called": called, "ruling": in_power(w, c, q.subject)
        });
        v["affair"] = json!(q.desk.and_then(|_| affair(q.subject)));
        v["found"] = q.found.iter().map(|x| { let mut v = person(*x); v["affair"] = json!(affair(*x)); v }).collect();
        v
    }).collect();
    json!({
        "free": p.regime.democratic(), "needed": need, "seats": all, "minority": minority, "sees": sees, "open_cost": PRICE, "grounds": subjects,
        "panels": w.late().country(c).politics.powers.panels.iter().map(|x| json!({"field": x.field, "name": t(&format!("panel.{}", x.field)), "chair": x.chair.map(person), "members": x.members.iter().map(|m| person(*m)).collect::<Vec<_>>(), "seats": seats(&x.seats), "amended": x.amended, "delayed": x.delayed, "buried": x.buried})).collect::<Vec<_>>(),
        "inquiries": sittings
    })
}
