use super::{choose::cabinet, *};
use crate::{hold, intel, make::policy, ops::target_country};
use ni_core::prelude::*;

#[derive(Deserialize)]
struct Asked { other: f64 }
#[derive(Deserialize)]
struct Feeling { asked: Asked, asked_lasts: f64 }
#[derive(Deserialize)]
struct Price { pride: [f64; 2] }
#[derive(Deserialize)]
struct Demands { feeling: Feeling, price: Price }
fn demands(d: &GameData) -> &'static Demands { d.table(|d| serde_json::from_value(d.extra("nations/demands.json").expect("nations/demands.json")).expect("nations/demands.json")) }

pub fn foreign_view(c: &Country) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.views[3] * g.size; n += g.size; }
    s / f64::max(n, 1e-9)
}
pub fn pride(w: &World, d: &GameData, c: CountryId) -> f64 { let k = demands(d).price.pride; k[0] + k[1] * foreign_view(w.country(c)).max(0.0) }
pub fn exact(x: &Stain) -> f64 { x.proof / x.severity.max(1e-9) }

pub fn fear(w: &World, d: &GameData, t: CountryId, e: E, x: &Stain) -> f64 {
    if x.public { return 0.0; }
    let home = policy(w, d, t, "press_freedom") * book(d).ops.scandal_pressure;
    let harm = match (e, x.op) {
        (_, Some(i)) if w.ops[i].actor == t => match target_country(w, w.ops[i].target).filter(|v| *v != t) {
            Some(v) => w.diplomacy.design(t, v)[1] * x.severity + w.diplomacy.dread(t, v) + home * x.severity,
            None => home * x.severity,
        },
        (E::Person(p), None) if w.person(p).country == t => home * x.severity * w.person(p).influence,
        _ => 0.0,
    };
    harm * exact(x)
}
#[derive(Clone, Debug)]
pub struct Grip { pub file: E, pub stain: Stain, pub fear: f64 }
pub fn of(w: &World, d: &GameData, a: CountryId, t: CountryId, e: E) -> Option<Grip> {
    let f = folder(w, d, a, e);
    deeds(w, d, e, &f).into_iter().map(|x| Grip { file: e, fear: fear(w, d, t, e, &x), stain: x }).filter(|g| g.fear > 0.0).max_by(|x, y| x.fear.total_cmp(&y.fear))
}
pub fn grip(w: &World, d: &GameData, a: CountryId, t: CountryId) -> Option<Grip> {
    let own = E::Country(a);
    let known = |p: &PersonId| w.person(*p).secrets.iter().any(|s| !s.public && s.known_by.contains(&own)) || w.ties.of(E::Person(*p)).any(|x| x.hidden && x.to != own && x.known_to.contains(&a));
    let ops = w.ops.iter().any(|o| o.actor == t && o.published.is_none() && o.detected_by.contains(&a)).then_some(E::Country(t));
    cabinet(w, t).into_iter().filter(known).map(E::Person).chain(ops).filter_map(|e| of(w, d, a, t, e)).max_by(|x, y| x.fear.total_cmp(&y.fear).then(y.file.cmp(&x.file)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source { Op(usize), Sight }
fn source(w: &World, a: CountryId, t: CountryId, e: E, x: &Stain) -> Option<Source> {
    let there = |i: usize| w.ops[i].actor == a && target_country(w, w.ops[i].target) == Some(t);
    if let Some(i) = x.by.map(|o| o.0 as usize).filter(|i| there(*i)) { return Some(Source::Op(i)); }
    if lent(w, a, e).is_some() { return None; }
    match x.op {
        Some(i) if target_country(w, w.ops[i].target) == Some(a) => None,
        Some(_) => w.ops.iter().rposition(|o| o.actor == a && o.kind == "source" && o.target == E::Country(t) && hold::live(o)).map(Source::Op).or(Some(Source::Sight)),
        None => Some(Source::Sight),
    }
}
pub fn margin(w: &World, a: CountryId, x: &Stain, counter: f64) -> f64 { counter * exact(x) - w.country(a).services.foreign }
pub fn risky(w: &World, d: &GameData, a: CountryId, t: CountryId, e: E, list: &[Stain]) -> bool {
    let counter = intel::estimate(w, a, t, "counter", book(d)).map_or(0.0, |x| x.value);
    list.iter().any(|x| margin(w, a, x, counter) > 0.0 && source(w, a, t, e, x).is_some())
}
pub fn burn(w: &mut World, ctx: &Ctx, a: CountryId, t: CountryId, e: E, list: &[Stain]) -> bool {
    let counter = w.country(t).services.counter;
    let Some((x, over)) = list.iter().map(|x| (x, margin(w, a, x, counter))).filter(|x| x.1 > 0.0).max_by(|x, y| x.1.total_cmp(&y.1)) else { return false };
    let Some(s) = source(w, a, t, e, x) else { return false };
    let rs = book(ctx.data);
    match s {
        Source::Op(i) => { if w.ops[i].detected_by.contains(&t) { return false; } ops::uncover(w, ctx, i, t); }
        Source::Sight => if let Some(k) = w.country_mut(a).services.intel.get_mut(t.i()) { *k *= (1.0 - over.min(1.0)) as f32; },
    }
    ops::secret_event(w, a, "people.source_burnt", rs.ops.loud_uncovered, args! {"country" => E::Country(t), "who" => e}, &[E::Country(t), e]);
    true
}

pub fn lent(w: &World, a: CountryId, e: E) -> Option<CountryId> {
    let leaf = w.country(a).services.files.get(&e).into_iter().flat_map(|f| &f.leaves).find_map(|l| if let Some(E::Country(z)) = l.from { Some(z) } else { None });
    leaf.or_else(|| w.diplomacy.shared.iter().rev().find(|s| s.to == a && s.file == e).map(|s| s.by)).filter(|z| *z != a)
}
pub fn breach_of_trust(w: &mut World, d: &GameData, a: CountryId, e: E, to: Option<CountryId>, proof: f64) -> Option<CountryId> {
    let z = lent(w, a, e).filter(|z| Some(*z) != to)?;
    *w.diplomacy.trust_mut(z, a) *= 1.0 - proof.clamp(0.0, 1.0);
    ops::secret_event(w, z, "people.file_passed_over", book(d).ops.loud_uncovered, args! {"country" => E::Country(a), "who" => e}, &[E::Country(a), e]);
    Some(z)
}

pub fn lay_before(w: &mut World, ctx: &Ctx, a: CountryId, t: CountryId, e: E) -> Option<Grip> {
    let d = ctx.data;
    let g = of(w, d, a, t, e)?;
    let date = w.date;
    let proud = pride(w, d, t);
    w.diplomacy.tabled.retain(|x| !(x.by == a && x.to == t && x.own));
    w.diplomacy.tabled.push(Tabled { by: a, to: t, file: e, own: true, weight: g.fear, pride: proud, date, op: g.stain.op.map(|i| OpId(i as u32)) });
    let k = &demands(d).feeling;
    let r = w.diplomacy.rel_mut(a, t);
    r.score = (r.score + k.asked.other).clamp(-100.0, 100.0);
    r.base = (r.base + k.asked.other * k.asked_lasts).clamp(-100.0, 100.0);
    let (key, args) = said(w, a, e, &g.stain);
    ops::secret_event(w, t, key, book(d).ops.loud_uncovered, args, &[E::Country(a), e]);
    Some(g)
}
pub fn asked(d: &GameData) -> f64 { demands(d).feeling.asked.other }
pub fn said(w: &World, a: CountryId, e: E, x: &Stain) -> (&'static str, Args) {
    match x.op {
        Some(i) => ("people.evidence_op", args! {"country" => E::Country(a), "kind" => format!("#op.{}", w.ops[i].kind), "target" => w.ops[i].target}),
        None => ("people.evidence_person", args! {"country" => E::Country(a), "who" => e, "secret" => format!("#secret.{}", x.key)}),
    }
}
pub fn publish(w: &mut World, ctx: &Ctx, a: CountryId, g: &Grip) {
    breach_of_trust(w, ctx.data, a, g.file, None, g.stain.proof);
    match (g.file, g.stain.op) {
        (_, Some(i)) => ops::expose(w, ctx, i, "caught"),
        (E::Person(p), None) => if let Some(n) = lay(w, a, p, &g.stain) { crate::press::secret_out(w, ctx, p, n, None); },
        _ => {}
    }
}
pub fn view(w: &World, d: &GameData, a: CountryId, lang: &str) -> Value {
    let months = rules(d).tabled;
    json!(w.diplomacy.tabled.iter().filter(|x| x.by == a || x.to == a).map(|x| { let z = if x.by == a { x.to } else { x.by }; json!({"ours": x.by == a, "country": E::Country(z), "country_name": w.name(d, E::Country(z), lang), "file": x.file, "name": w.name(d, x.file, lang), "press": x.own, "fear": x.weight, "pride": x.pride, "date": x.date, "until": x.date.plus(months)}) }).collect::<Vec<_>>())
}
pub fn month(w: &mut World, d: &GameData) {
    let (now, months) = (w.date, rules(d).tabled);
    let list = std::mem::take(&mut w.diplomacy.tabled);
    let kept: Vec<Tabled> = list.into_iter().filter(|x| now.months_since(x.date) < months).filter_map(|x| if x.own { of(w, d, x.by, x.to, x.file).map(|g| Tabled { weight: g.fear, ..x }) } else { Some(x) }).collect();
    w.diplomacy.tabled = kept;
}
