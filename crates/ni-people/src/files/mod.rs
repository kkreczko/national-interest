pub mod choose;
mod give;
pub mod proof;
pub mod share;
pub mod table;
mod trade;
pub mod view;
pub use give::{WAYS, actions, apply, behind, hear, owns, preview, ways};
use crate::{attitude::tie_id, make::clamp01, ops::{self, crime}, oversight, rules::{Rules as Book, rules as book}};
use ni_core::prelude::*;
use serde::Deserialize;
use EntityRef as E;

#[derive(Deserialize)]
pub struct Link { pub tie: String, pub to: String, pub deed: String, pub weight: f64 }
#[derive(Deserialize)]
pub struct Rules { pub links: Vec<Link>, pub learns: Vec<String>, pub uses: [f64; 4], pub grateful: f64, pub wronged: f64, pub goodwill: f64, pub thanks: f64, pub price: f64, pub news: [f64; 2], pub money: f64, pub tabled: i32, pub table: usize, pub figures: Vec<String> }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("people/files.json").expect("people/files.json")).expect("people/files.json")) }

fn word(a: &Args, k: &str) -> Option<String> { a.get(k).and_then(Value::as_str).map(String::from) }
fn other(l: &Leaf) -> Option<E> { word(&l.args, "other").and_then(|s| s.parse().ok()) }
fn same(a: &Leaf, b: &Leaf) -> bool { a.key == b.key && a.at == b.at && (a.at.is_some() || ["other", "kind", "country", "secret"].iter().all(|k| a.args.get(*k) == b.args.get(*k))) }

fn via(w: &World, d: &GameData, a: CountryId, p: PersonId, old: bool) -> (String, Option<usize>) {
    let ours = |f: &dyn Fn(&Operation) -> bool| w.ops.iter().rposition(|o| o.actor == a && o.target == E::Person(p) && rules(d).learns.contains(&o.kind) && f(o));
    let busy = |o: &Operation| o.status == OpStatus::Running && (o.progress >= 0.999 || ops::kind(&o.kind, book(d)).is_some_and(|k| k.months == 0));
    let watched = w.country(a).services.watched.iter().any(|x| x.0 == p);
    let found = ours(&busy).or_else(|| ours(&|o| o.kind == "surveil" && o.status == OpStatus::Succeeded).filter(|_| watched)).or_else(|| ours(&|o| o.status == OpStatus::Succeeded).filter(|_| old));
    match found {
        Some(i) => (w.ops[i].kind.clone(), Some(i)),
        None => (if old { "earlier" } else if w.person(p).country == a { "counter" } else { "recon" }.into(), None),
    }
}
fn leaf(w: &World, key: &str, at: Option<u32>, args: Args, sure: f64, (how, op): (String, Option<usize>), from: Option<E>) -> Leaf {
    Leaf { date: w.date, key: key.into(), at, args, sure: clamp01(sure), breach: op.map_or(0.0, |i| oversight::breach(&w.ops[i])), op: op.map(|i| OpId(i as u32)), how, from }
}

fn about(w: &World, d: &GameData, a: CountryId, p: PersonId, old: bool, from: Option<E>) -> Vec<Leaf> {
    let rs = book(d);
    let (me, who) = (E::Country(a), E::Person(p));
    let x = w.person(p);
    let when = |key: &str, k: &str, v: &str| w.country(a).services.findings.iter().filter(|f| f.about == who && f.key == key && word(&f.args, k).is_some_and(|x| x == v)).map(|f| f.date).max().filter(|_| old);
    let how = match from { Some(_) => ("told".to_string(), None), None => via(w, d, a, p, old) };
    let mut out = vec![];
    for (i, s) in x.secrets.iter().enumerate().filter(|(_, s)| s.known_by.contains(&me) && !s.args.contains_key("with")) {
        let forged = s.fake.then(|| w.ops.iter().rposition(|o| o.actor == a && o.kind == "fabricate" && o.target == who && o.status != OpStatus::Failed)).flatten();
        let how = forged.map_or_else(|| how.clone(), |i| ("fabricate".into(), Some(i)));
        let day = when("finding.people.secret", "secret", &format!("#secret.{}", s.key)).or_else(|| how.1.filter(|_| old).map(|i| w.ops[i].started));
        let sure = if from.is_some() { rs.intel.sure[3] } else if how.0 == "earlier" && !crate::intel::firm(w, a, p, &s.key) { rs.intel.sure[1] * w.country(a).services.counter } else { rs.intel.sure[1] };
        let mut l = leaf(w, "secret", Some(i as u32), args! {"who" => who, "secret" => format!("#secret.{}", s.key)}, sure, how, from);
        l.date = day.unwrap_or(l.date);
        out.push(l);
    }
    for i in w.ties.indices_of(who) {
        let t = &w.ties.list[*i as usize];
        if !t.hidden || !t.known_to.contains(&a) || t.to == me { continue; }
        let day = when("finding.people.tie", "other", &t.to.to_string()).or_else(|| how.1.filter(|_| old).map(|i| w.ops[i].started));
        let sure = if from.is_some() { rs.intel.sure[2] } else if how.0 == "earlier" && !crate::intel::sure_of(w, a, p, t) { rs.intel.sure[0] * w.country(a).services.counter } else { rs.intel.sure[0] };
        let mut l = leaf(w, "tie", None, args! {"who" => who, "other" => t.to, "kind" => format!("#tie.{}", tie_id(t.kind))}, sure, how.clone(), from);
        l.date = day.unwrap_or(l.date);
        out.push(l);
    }
    for f in w.country(a).services.findings.iter().filter(|f| f.about == who) {
        let key = match f.key.as_str() { "finding.people.conspirator" => "plot", "finding.people.fortune" | "finding.people.fortune_abroad" => "fortune", "finding.people.rumor" => "rumor", "finding.people.leaker" | "finding.people.confessed" => "leaker", _ => continue };
        let op = f.args.get("op").and_then(Value::as_u64).map(|x| x as u32).filter(|x| (*x as usize) < w.ops.len());
        let mut l = leaf(w, key, op, f.args.clone(), f.confidence, how.clone(), from);
        l.date = f.date;
        out.push(l);
    }
    out
}
fn abroad(w: &World, a: CountryId, c: CountryId) -> Vec<Leaf> {
    let me = E::Country(a);
    w.ops.iter().enumerate().filter(|(_, o)| o.actor == c && o.detected_by.contains(&a)).map(|(i, o)| {
        let sure = w.country(a).services.findings.iter().filter(|f| f.about == E::Country(c) && f.key == "finding.people.foreign_op" && word(&f.args, "kind") == Some(format!("#op.{}", o.kind)) && word(&f.args, "target") == Some(o.target.to_string())).map(|f| f.confidence).fold(0.0, f64::max);
        let passed = w.country(a).services.findings.iter().filter(|f| f.about == E::Country(c)).find_map(|f| word(&f.args, "by").filter(|_| word(&f.args, "target") == Some(o.target.to_string()))).and_then(|s| s.parse().ok());
        let date = if ops::target_country(w, o.target) == Some(a) { o.case.noticed.unwrap_or(o.started) } else { o.started };
        Leaf { date, key: "op".into(), at: Some(i as u32), args: args! {"actor" => E::Country(c), "kind" => format!("#op.{}", o.kind), "target" => o.target}, sure, how: if passed.is_some() { "handed" } else { "caught" }.into(), op: None, breach: 0.0, from: passed.filter(|x| *x != me) }
    }).collect()
}
fn put(f: &mut Folder, l: Leaf) -> bool {
    if let Some(x) = f.leaves.iter_mut().find(|x| same(x, &l)) { if x.how == "earlier" && l.from.is_none() && l.sure > x.sure { f.moved = f.moved.max(l.date); *x = l; return true; } if !matches!(l.key.as_str(), "secret" | "tie") { x.sure = x.sure.max(l.sure); } return false; }
    if f.leaves.is_empty() { f.since = l.date; }
    f.since = f.since.min(l.date);
    f.moved = f.moved.max(l.date);
    f.leaves.push(l);
    true
}
pub fn add(w: &mut World, a: CountryId, e: E, l: Leaf) { put(w.country_mut(a).services.files.entry(e).or_default(), l); }

fn keeps(w: &World, a: CountryId) -> bool { w.country(a).played() }
pub fn note(w: &mut World, d: &GameData, a: CountryId, p: PersonId, from: Option<E>) {
    if !keeps(w, a) { return; }
    for l in about(w, d, a, p, false, from) { add(w, a, E::Person(p), l); }
}
pub fn told(w: &mut World, d: &GameData, a: CountryId, x: PersonId) {
    if !keeps(w, a) { return; }
    let new: Vec<(E, Vec<Leaf>)> = subjects(w, a).into_iter().filter_map(|e| if let E::Person(p) = e { Some((e, about(w, d, a, p, false, Some(E::Person(x))))) } else { None }).collect();
    for (e, v) in new { for l in v { add(w, a, e, l); } }
}
pub fn spotted(w: &mut World, a: CountryId, i: usize) {
    if !keeps(w, a) { return; }
    let c = w.ops[i].actor;
    for l in abroad(w, a, c) { add(w, a, E::Country(c), l); }
}

fn subjects(w: &World, a: CountryId) -> Vec<E> {
    let me = E::Country(a);
    let mut v: Vec<E> = w.people.iter().filter(|p| p.secrets.iter().any(|s| s.known_by.contains(&me))).map(|p| E::Person(p.id)).collect();
    v.extend(w.ties.list.iter().filter(|t| t.hidden && t.to != me && matches!(t.from, E::Person(_)) && t.known_to.contains(&a)).map(|t| t.from));
    v.extend(w.country(a).services.findings.iter().filter(|f| matches!(f.about, E::Person(_)) && matches!(f.key.as_str(), "finding.people.conspirator" | "finding.people.fortune" | "finding.people.fortune_abroad" | "finding.people.rumor" | "finding.people.leaker" | "finding.people.confessed")).map(|f| f.about));
    v.extend(w.ops.iter().filter(|o| o.actor != a && o.detected_by.contains(&a)).map(|o| E::Country(o.actor)));
    v.extend(w.country(a).services.files.keys().copied());
    v.sort_unstable();
    v.dedup();
    v.retain(|e| if let E::Person(p) = e { p.i() < w.people.len() } else { true });
    v
}
pub fn folder(w: &World, d: &GameData, a: CountryId, e: E) -> Folder {
    let mut f = w.country(a).services.files.get(&e).cloned().unwrap_or_default();
    let more = match e { E::Person(p) => about(w, d, a, p, true, None), E::Country(c) if c != a => abroad(w, a, c), _ => vec![] };
    for l in more { put(&mut f, l); }
    f
}
pub fn all(w: &World, d: &GameData, a: CountryId) -> Vec<(E, Folder)> { subjects(w, a).into_iter().map(|e| (e, folder(w, d, a, e))).filter(|x| !x.1.leaves.is_empty()).collect() }
pub fn month(w: &mut World, d: &GameData) {
    for a in w.country_ids().filter(|a| keeps(w, *a)).collect::<Vec<_>>() {
        for (e, f) in all(w, d, a) { w.country_mut(a).services.files.insert(e, f); }
    }
}

pub fn link(d: &GameData, kind: &str, to: E) -> Option<&'static Link> {
    let at = match to { E::Country(_) => "country", E::Gang(_) => "gang", E::Firm(_) => "firm", _ => return None };
    rules(d).links.iter().find(|l| l.tie == kind && l.to == at)
}
#[derive(Clone, Debug)]
pub struct Stain { pub key: String, pub at: Option<usize>, pub op: Option<usize>, pub with: Option<E>, pub severity: f64, pub proof: f64, pub breach: f64, pub by: Option<OpId>, pub public: bool, pub since: i32 }
fn laid(w: &World, p: PersonId, key: &str, with: E) -> Option<usize> { let with = with.to_string(); w.person(p).secrets.iter().position(|s| s.key == key && word(&s.args, "with").as_ref() == Some(&with)) }
pub fn deed(w: &World, d: &GameData, e: E, l: &Leaf) -> Option<Stain> {
    let rs: &'static Book = book(d);
    let found = |p: PersonId, key: &str, with: E, fresh: Option<(f64, i32)>| {
        let at = laid(w, p, key, with);
        let s = at.map(|i| &w.person(p).secrets[i]);
        let (severity, since) = s.map(|s| (s.severity, w.date.year())).or(fresh)?;
        Some((key.to_string(), at, None, Some(with), severity, s.is_some_and(|s| s.public), since))
    };
    let (key, at, op, with, severity, public, since) = match (e, l.key.as_str()) {
        (E::Person(p), "secret") => { let i = l.at? as usize; let s = w.person(p).secrets.get(i)?; (s.key.clone(), Some(i), None, None, s.severity, s.public, w.date.year()) }
        (E::Person(p), "tie") => {
            let (to, kind) = (other(l)?, word(&l.args, "kind")?);
            let kind = kind.strip_prefix("#tie.")?;
            let law = link(d, kind, to)?;
            let t = w.ties.of(E::Person(p)).find(|t| t.to == to && tie_id(t.kind) == kind);
            found(p, &law.deed, to, t.map(|t| (t.strength.abs() * law.weight, t.since.year())))?
        }
        (E::Person(p), "plot") => { let c = w.person(p).country; found(p, "conspiracy", E::Country(c), w.country(c).services.pressure.conspirators.contains(&p).then(|| (rs.ops.plot_proof, w.date.year())))? }
        (_, "op") => { let i = l.at? as usize; let o = w.ops.get(i)?; ("op".into(), None, Some(i), None, ops::gravity(o, rs), o.published.is_some(), o.started.year()) }
        _ => return None,
    };
    Some(Stain { key, at, op, with, severity, proof: severity * l.sure, breach: l.breach, by: l.op, public, since })
}
pub fn lay(w: &mut World, a: CountryId, p: PersonId, x: &Stain) -> Option<usize> {
    if x.at.is_some() { return x.at; }
    let with = x.with?;
    if let Some(i) = laid(w, p, &x.key, with) { return Some(i); }
    w.person_mut(p).secrets.push(Secret { key: x.key.clone(), args: args! {"year" => x.since, "with" => with}, severity: x.severity, known_by: vec![E::Country(a)], public: false, fake: false });
    Some(w.person(p).secrets.len() - 1)
}
pub fn deeds(w: &World, d: &GameData, e: E, f: &Folder) -> Vec<Stain> { f.leaves.iter().filter_map(|l| deed(w, d, e, l)).collect() }
pub fn together(v: impl Iterator<Item = f64>) -> f64 { 1.0 - v.map(|x| 1.0 - clamp01(x)).product::<f64>() }
pub fn stands(severity: f64, breach: f64) -> bool { breach <= severity }
