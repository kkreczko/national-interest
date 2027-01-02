use super::{give::Plan, *};
use crate::intel;
use ni_core::prelude::*;

pub fn stake(w: &World, t: CountryId, c: CountryId) -> f64 { if t == c { 1.0 } else { ((100.0 - w.diplomacy.score(t, c)) / 200.0).clamp(0.0, 1.0) } }
pub fn trust(w: &World, a: CountryId, t: CountryId) -> f64 { (1.0 + w.diplomacy.score(a, t) / 100.0).clamp(0.0, 1.0) }
fn value(w: &World, t: CountryId, e: E, severity: f64) -> f64 { match e { E::Person(p) => severity * w.person(p).influence * stake(w, t, w.person(p).country), E::Country(c) => severity * stake(w, t, c), _ => 0.0 } }
fn target(w: &World, t: CountryId, i: usize) -> f64 { if ops::target_country(w, w.ops[i].target) == Some(t) { 1.0 } else { stake(w, t, w.ops[i].actor) } }
fn unknown(w: &World, t: CountryId, e: E, x: &Stain) -> bool {
    let me = E::Country(t);
    match (e, x.at, x.op) { (E::Person(p), Some(n), _) => !x.public && !w.person(p).secrets[n].known_by.contains(&me), (_, _, Some(i)) => !x.public && !w.ops[i].detected_by.contains(&t) && w.ops[i].actor != t, _ => !x.public }
}
pub fn worth(w: &World, t: CountryId, e: E, deeds: &[Stain]) -> f64 { deeds.iter().filter(|x| unknown(w, t, e, x)).map(|x| x.op.map_or_else(|| value(w, t, e, x.proof), |i| x.proof * target(w, t, i))).fold(0.0, f64::max) }

pub fn price(w: &World, d: &GameData, a: CountryId, t: CountryId, worth: f64) -> f64 { rules(d).money * worth * trust(w, t, a) * w.country(t).econ.m.gdp * crate::make::policy(w, d, t, "spend_intelligence") / 12.0 }
pub fn pay(w: &mut World, from: CountryId, to: CountryId, amount: f64) -> f64 {
    let c = w.country_mut(from);
    let (gov, dealer) = (c.econ.gov, c.econ.fx_dealer);
    let sent = c.econ.ledger.pay(gov, dealer, amount.max(0.0), Flow::ForeignAid);
    let there = ops::fx(w, from, to, sent);
    let c = w.country_mut(to);
    let (gov, dealer) = (c.econ.gov, c.econ.fx_dealer);
    c.econ.ledger.pay(dealer, gov, there, Flow::ForeignAid)
}

pub fn pass(w: &mut World, ctx: &Ctx, a: CountryId, t: CountryId, p: &Plan, secrets: &[usize]) {
    let rs = book(ctx.data);
    if let Some(x) = p.person {
        for (y, n) in p.deeds.iter().zip(secrets) { hand(w, ctx.data, a, t, x, *n, y.proof / y.severity.max(1e-9), rs); }
        return;
    }
    for (i, sure) in p.deeds.iter().filter_map(|y| Some((y.op?, y.proof / y.severity.max(1e-9)))) { tip(w, ctx.data, a, t, i, sure, rs); }
}
fn hand(w: &mut World, d: &GameData, from: CountryId, to: CountryId, x: PersonId, n: usize, sure: f64, rs: &'static Book) {
    let s = &mut w.person_mut(x).secrets[n];
    if s.known_by.contains(&E::Country(to)) { return; }
    s.known_by.push(E::Country(to));
    let (key, severity, with) = (s.key.clone(), s.severity, word(&s.args, "with").and_then(|e| e.parse().ok()));
    if let Some(e) = with { for t in w.ties.list.iter_mut().filter(|t| t.from == E::Person(x) && t.to == e && t.hidden && !t.known_to.contains(&to)) { t.known_to.push(to); } }
    intel::finding(w, to, E::Person(x), "finding.people.secret", args! {"who" => E::Person(x), "secret" => format!("#secret.{key}"), "severity" => (severity * 100.0).round()}, sure, true, rs);
    if keeps(w, to) {
        let who = Some(E::Country(from));
        for l in about(w, d, to, x, false, who) { add(w, to, E::Person(x), Leaf { how: "handed".into(), sure: l.sure.min(sure), ..l }); }
        let args = args! {"who" => E::Person(x), "by" => E::Country(from), "secret" => format!("#secret.{key}")};
        ops::secret_event(w, to, "people.file_handed", rs.ops.loud_uncovered, args, &[E::Person(x), E::Country(from)]);
    }
}
fn tip(w: &mut World, d: &GameData, from: CountryId, to: CountryId, i: usize, sure: f64, rs: &'static Book) {
    if w.ops[i].detected_by.contains(&to) { return; }
    let (a, t, kind) = (w.ops[i].actor, w.ops[i].target, format!("#op.{}", w.ops[i].kind));
    let args = args! {"actor" => E::Country(a), "target" => t, "kind" => kind, "by" => E::Country(from)};
    intel::finding(w, to, E::Country(a), "finding.people.foreign_op", args.clone(), sure, true, rs);
    ops::notice(w, d, i, to);
    ops::secret_event(w, to, "people.op_passed_on", rs.ops.loud_uncovered, args, &[E::Country(a), E::Country(from)]);
}

pub fn back(w: &mut World, ctx: &Ctx, t: CountryId, a: CountryId, most: f64) -> Option<(E, f64)> {
    let (d, rs) = (ctx.data, book(ctx.data));
    let (us, them) = (E::Country(a), E::Country(t));
    let mut list: Vec<(E, Option<Stain>, usize, f64)> = w.people.iter().filter(|p| p.country != t && p.active()).flat_map(|p| p.secrets.iter().enumerate().filter(|(_, s)| !s.public && s.known_by.contains(&them) && !s.known_by.contains(&us)).map(move |(n, s)| (E::Person(p.id), None, n, s.severity))).map(|(e, x, n, s)| (e, x, n, value(w, a, e, s * rs.intel.sure[1]))).collect();
    for (e, f) in all(w, d, t) {
        let E::Person(p) = e else { continue };
        if w.person(p).country == t || !w.person(p).active() { continue; }
        for x in deeds(w, d, e, &f).into_iter().filter(|x| x.at.is_none() && x.with.is_some_and(|y| y != us && y != them)) {
            if w.ties.of(e).any(|y| y.hidden && Some(y.to) == x.with && y.known_to.contains(&a)) { continue; }
            let v = value(w, a, e, x.proof);
            list.push((e, Some(x), 0, v));
        }
    }
    list.extend(w.ops.iter().enumerate().filter(|(_, o)| o.actor != a && o.actor != t && o.detected_by.contains(&t) && !o.detected_by.contains(&a) && o.published.is_none()).map(|(i, o)| (E::Country(o.actor), None, i, ops::gravity(o, rs) * target(w, a, i))));
    let (e, x, n, v) = list.into_iter().filter(|x| x.3 > 0.0 && x.3 <= most).max_by(|x, y| x.3.total_cmp(&y.3).then(y.0.cmp(&x.0)).then(y.2.cmp(&x.2)))?;
    match e {
        E::Person(p) => { let n = match x { Some(x) => lay(w, t, p, &x)?, None => n }; hand(w, d, t, a, p, n, rs.intel.sure[1], rs); }
        _ => tip(w, d, t, a, n, rs.ops.overheard, rs),
    }
    Some((e, v))
}
