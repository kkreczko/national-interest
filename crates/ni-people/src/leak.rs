use crate::rules::{Rules, rules};
use crate::{attitude::*, intel, make::*, ops, press};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Motive { pub grievance: f64, pub opposition: f64, pub money: f64, pub blackmail: f64, pub restraint: f64 }
impl Motive { pub fn margin(&self) -> f64 { self.grievance + self.opposition + self.money + self.blackmail - self.restraint } }
pub const THRESHOLD: f64 = 0.12;

pub fn opposition(w: &World, o: &Operation, p: PersonId) -> f64 {
    let x = w.person(p);
    let mut axes = ops::kind(&o.kind).map_or([0.0; 4], |k| k.axes);
    if o.kind == "plan" {
        let i = match o.params.get("axis").and_then(Value::as_str) { Some("econ") => 0, Some("social") => 1, Some("auth") => 2, Some("foreign") => 3, _ => 4 };
        if i < 4 { axes[i] = o.params.get("direction").and_then(Value::as_f64).unwrap_or(1.0).clamp(-1.0, 1.0) * 1.5; }
    }
    let views: f64 = -axes.iter().zip(x.views).map(|(a, b)| a * b).sum::<f64>();
    let target = if o.target == E::Country(o.actor) || o.target == E::Person(p) { 0.0 } else { attitude(w, p, o.target) };
    let conscience = ops::gravity(o) * x.traits.integrity;
    (conscience * 1.05 + 0.4 * views + 0.5 * target.max(0.0) + 0.3 * target.min(0.0) - 0.15).clamp(0.0, 1.0)
}

pub fn motive(w: &World, o: &Operation, p: PersonId) -> Motive {
    let x = w.person(p);
    let home = E::Country(o.actor);
    let feel = if x.country == o.actor { feeling(w, p) } else { x.opinion_of(home) };
    let ties = || w.ties.of(E::Person(p));
    let debts: f64 = ties().filter(|t| t.kind == TieKind::Owes).map(|t| t.strength).sum::<f64>().min(1.0);
    let hook = ties().filter(|t| t.kind == TieKind::Leverage && t.to != home).map(|t| match t.to { E::Person(q) if w.person(q).opinion_of(home) > 0.0 => 0.0, _ => t.strength }).fold(0.0, f64::max);
    let ours = ties().filter(|t| t.kind == TieKind::Leverage && t.to == home).map(|t| t.strength).fold(0.0, f64::max);
    let watched = w.country(o.actor).services.watched.iter().any(|y| y.0 == p);
    Motive {
        grievance: 0.95 * (-feel).max(0.0),
        opposition: 0.75 * opposition(w, o, p),
        money: (x.traits.greed - 0.6).max(0.0) * (1.0 - x.traits.integrity) * 0.8 + 0.35 * debts * (1.0 - x.traits.integrity),
        blackmail: 0.55 * hook,
        restraint: 0.38 * x.traits.loyalty + 0.35 * feel.max(0.0) + 0.3 * x.fear + 0.12 * (1.0 - x.traits.courage) + 0.35 * ours + if watched { 0.15 * x.traits.cunning } else { 0.0 },
    }
}

fn outlet_of(w: &World, j: PersonId) -> Option<(CountryId, u8, PersonId)> {
    let p = w.people.get(j.i())?;
    if !p.active() || !matches!(p.roles[0], Role::Journalist | Role::Editor) { return None; }
    match p.employer { Some(E::Media(c, i)) if w.country(c).media.len() > i as usize => Some((c, i, j)), _ => None }
}
pub fn journalist_for(w: &World, p: PersonId) -> Option<(CountryId, u8, PersonId)> {
    let near = |q: PersonId, min: f64| -> Vec<(PersonId, f64)> { w.ties.of(E::Person(q)).filter(|t| t.strength >= min && matches!(t.kind, TieKind::Friend | TieKind::Family | TieKind::Patron | TieKind::Funds)).filter_map(|t| if let E::Person(x) = t.to { Some((x, t.strength)) } else { None }).collect() };
    let first = near(p, 0.2);
    let mut all: Vec<(CountryId, u8, PersonId, f64)> = first.iter().filter_map(|(j, s)| outlet_of(w, *j).map(|(c, i, j)| (c, i, j, *s))).collect();
    if all.is_empty() { all = first.iter().filter(|x| x.1 >= 0.4).flat_map(|(q, s)| near(*q, 0.4).into_iter().map(move |(j, z)| (j, s * z))).filter_map(|(j, s)| outlet_of(w, j).map(|(c, i, j)| (c, i, j, s))).collect(); }
    all.into_iter().max_by(|a, b| { let f = |x: &(CountryId, u8, PersonId, f64)| x.3 + w.country(x.0).media[x.1 as usize].independence; f(a).total_cmp(&f(b)).then(b.2.cmp(&a.2)) }).map(|x| (x.0, x.1, x.2))
}
pub fn any_journalist(w: &World, p: PersonId, rs: &'static Rules) -> Option<(CountryId, u8, PersonId)> {
    let x = w.person(p);
    let best = |c: CountryId| w.country(c).media.iter().enumerate().filter(|(_, m)| m.independence > 0.3).flat_map(|(i, m)| m.journalists.iter().map(move |j| (i, m, *j))).filter(|(.., j)| *j != p && w.person(*j).active())
        .max_by(|a, b| { let f = |z: &(usize, &MediaOutlet, PersonId)| z.1.independence + 0.5 * z.1.quality - view_distance(&z.1.views, &x.views) + 0.2 * w.person(z.2).traits.courage; f(a).total_cmp(&f(b)).then(b.2.cmp(&a.2)) }).map(|(i, _, j)| (c, i as u8, j));
    best(x.country).or_else(|| w.country_ids().filter(|c| *c != x.country && w.country(*c).full()).max_by(|a, b| { let f = |c: CountryId| w.country(c).media.iter().map(|m| m.independence).fold(0.0, f64::max) + 0.5 * closeness(w, x.country, c, rs); f(*a).total_cmp(&f(*b)).then(b.cmp(a)) }).and_then(best))
}

pub fn month(w: &mut World, _ctx: &Ctx) {
    let rs = rules(_ctx.data);
    let now = w.date;
    for i in 0..w.ops.len() {
        let o = &w.ops[i];
        if o.leak.is_some() || o.published.is_some() || now.months_since(o.started) > 48 || (o.status == OpStatus::Aborted && now.months_since(o.started) > 12) { continue; }
        let best = o.insiders.iter().filter(|x| w.person(x.person).active() || w.person(x.person).status == LifeStatus::Retired)
            .map(|x| (x.clone(), motive(w, o, x.person).margin())).filter(|x| x.1 > THRESHOLD).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.person.cmp(&a.0.person)));
        let Some((x, m)) = best else { continue };
        let p = x.person;
        if (now.months_since(x.since) as f64) < 3.0 * (1.0 - m / 0.6) { continue; }
        match journalist_for(w, p) {
            Some((c, media, j)) => {
                let actor = w.ops[i].actor;
                w.ops[i].leak = Some((p, now, x.version));
                press::open(w, c, media, j, E::Country(actor), None, Some(OpId(i as u32)), 0.8, Some(p));
            }
            None => if let Some((_, _, j)) = any_journalist(w, p, rs) { tie_between(w, E::Person(p), E::Person(j), TieKind::Friend, 0.35, true, vec![]); },
        }
    }
}

pub enum Source { Unpublished, Interception(CountryId), Victim(PersonId), Certain(PersonId), Suspects(Vec<PersonId>), Service }
pub fn source(w: &World, i: usize) -> Source {
    let o = &w.ops[i];
    if o.published.is_none() { return Source::Unpublished; }
    if let Some((c, _)) = o.intercepted { return Source::Interception(c); }
    if o.params.get("victim_spoke").is_some() { if let E::Person(p) = o.target { return Source::Victim(p); } }
    let Some((_, when, version)) = o.leak else { return Source::Service };
    let c: Vec<PersonId> = o.insiders.iter().filter(|x| x.version == version && x.since <= when).map(|x| x.person).collect();
    if c.len() == 1 { Source::Certain(c[0]) } else { Source::Suspects(c) }
}
pub fn suspicion(w: &World, v: Viewer, i: usize, p: PersonId) -> f64 {
    let known: f64 = reasons(w, v, p).iter().filter(|r| r.known).map(|r| r.value).sum();
    let press = w.ties.of(E::Person(p)).filter(|t| tie_known(t, v)).filter_map(|t| if let E::Person(q) = t.to { outlet_of(w, q).map(|_| t.strength) } else { None }).fold(0.0, f64::max);
    let said = v.country.map_or(0.0, |c| w.country(c).services.findings.iter().filter(|f| f.about == E::Person(p) && f.args.get("op") == Some(&json!(i))).map(|f| if f.key == "finding.people.confessed" { f.confidence } else { -0.15 }).sum());
    clamp01(0.25 - 0.45 * known + 0.35 * press + said)
}
pub fn seems_risky(w: &World, v: Viewer, p: PersonId) -> bool {
    let known: f64 = reasons(w, v, p).iter().filter(|r| r.known).map(|r| r.value).sum();
    known < -0.12 || (dossier(w, v, p) > 0.3 && w.person(p).traits.loyalty < 0.3) || w.ties.of(E::Person(p)).any(|t| tie_known(t, v) && t.strength > 0.5 && known < 0.15 && matches!(t.to, E::Person(q) if outlet_of(w, q).is_some()))
}

pub fn interrogate(w: &mut World, ctx: &Ctx, me: usize, x: PersonId, harsh: bool) {
    let _ = ctx;
    let a = w.ops[me].actor;
    let asked = w.ops[me].params.get("op").and_then(Value::as_u64).map(|i| i as usize).filter(|i| w.ops.get(*i).is_some_and(|o| o.actor == a))
        .or_else(|| (0..w.ops.len()).rev().find(|i| w.ops[*i].actor == a && w.ops[*i].published.is_some() && w.ops[*i].insiders.iter().any(|y| y.person == x)));
    let guilty = asked.is_some_and(|i| w.ops[i].leak.is_some_and(|l| l.0 == x));
    let t = w.person(x).traits;
    let push = 0.35 + if harsh { 0.4 } else { 0.0 } + 0.2 * w.country(a).services.counter;
    let hold = 0.5 * t.courage + 0.35 * t.cunning;
    let held = w.person(x).status == LifeStatus::Arrested;
    let (key, conf, truth) = if asked.is_some() && guilty && push > hold { ("finding.people.confessed", if harsh { 0.65 } else { 0.88 }, true) }
        else if asked.is_some() && !guilty && harsh && push > hold + 0.25 { ("finding.people.confessed", 0.65, false) }
        else { ("finding.people.denied", 0.5, !guilty) };
    intel::finding(w, a, E::Person(x), key, args! {"who" => E::Person(x), "op" => asked.unwrap_or(me)}, conf, truth);
    let told = if harsh || held { if push > hold { intel::tell(w, a, x) } else { 0 } } else { 0 };
    w.ops[me].params["note"] = json!(if key.ends_with("confessed") { "opres.confessed" } else if told > 0 { "opres.told" } else { "opres.denied" });
    let date = w.date;
    let p = w.person_mut(x);
    p.fear = clamp01(p.fear + if harsh { 0.35 } else { 0.1 });
    p.stress = clamp01(p.stress + if harsh { 0.4 } else { 0.1 });
    if harsh { p.health = (p.health - 0.05).max(0.1); }
    remember(p, Memory::new(date, E::Country(a), if harsh { -0.65 } else { -0.12 }, if harsh { "memory.tortured" } else { "memory.interrogated" }));
}
