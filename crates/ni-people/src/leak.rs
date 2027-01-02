use crate::rules::{Rules, rules};
use crate::{attitude::*, intel, make::*, ops, press};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Motive { pub grievance: f64, pub opposition: f64, pub money: f64, pub blackmail: f64, pub restraint: f64 }
impl Motive { pub fn margin(&self) -> f64 { self.grievance + self.opposition + self.money + self.blackmail - self.restraint } }


pub fn opposition(w: &World, o: &Operation, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.leak;
    let x = w.person(p);
    let mut axes = ops::kind(&o.kind, rs).map_or([0.0; 4], |k| k.axes);
    if o.kind == "plan" {
        let i = match o.params.get("axis").and_then(Value::as_str) { Some("econ") => 0, Some("social") => 1, Some("auth") => 2, Some("foreign") => 3, _ => 4 };
        if i < 4 { axes[i] = o.params.get("direction").and_then(Value::as_f64).unwrap_or(1.0).clamp(-1.0, 1.0) * rule.plan_axis; }
    }
    let views: f64 = -axes.iter().zip(x.views).map(|(a, b)| a * b).sum::<f64>();
    let target = if o.target == E::Country(o.actor) || o.target == E::Person(p) { 0.0 } else { attitude(w, p, o.target, rs) };
    let conscience = ops::gravity(o, rs) * x.traits.integrity;
    (conscience * rule.opposition[0] + rule.opposition[1] * views + rule.opposition[2] * target.max(0.0) + rule.opposition[3] * target.min(0.0) - rule.opposition[4]).clamp(0.0, 1.0)
}

pub fn motive(w: &World, o: &Operation, p: PersonId, rs: &'static Rules) -> Motive {
    let rule = &rs.leak;
    let x = w.person(p);
    let home = E::Country(o.actor);
    let feel = if x.country == o.actor { feeling(w, p, rs) } else { x.opinion_of(home) };
    let ties = || w.ties.of(E::Person(p));
    let debts: f64 = ties().filter(|t| t.kind == TieKind::Owes).map(|t| t.strength).sum::<f64>().min(1.0);
    let hook = ties().filter(|t| t.kind == TieKind::Leverage && t.to != home).map(|t| match t.to { E::Person(q) if w.person(q).opinion_of(home) > 0.0 => 0.0, _ => t.strength }).fold(0.0, f64::max);
    let ours = ties().filter(|t| t.kind == TieKind::Leverage && t.to == home).map(|t| t.strength).fold(0.0, f64::max);
    let watched = w.country(o.actor).services.watched.iter().any(|y| y.0 == p);
    Motive {
        grievance: rule.grievance * (-feel).max(0.0),
        opposition: rule.against * opposition(w, o, p, rs),
        money: (x.traits.greed - rule.greed_from).max(0.0) * (1.0 - x.traits.integrity) * rule.money[0] + rule.money[1] * debts * (1.0 - x.traits.integrity),
        blackmail: rule.hold * hook,
        restraint: rule.restraint[0] * x.traits.loyalty + rule.restraint[1] * feel.max(0.0) + rule.restraint[2] * x.fear + rule.restraint[3] * (1.0 - x.traits.courage) + rule.restraint[4] * ours + if watched { rule.restraint[5] * x.traits.cunning } else { 0.0 },
    }
}

pub(crate) fn outlet_of(w: &World, j: PersonId) -> Option<(CountryId, u8, PersonId)> {
    let p = w.people.get(j.i())?;
    if !p.active() || !matches!(p.roles[0], Role::Journalist | Role::Editor) { return None; }
    match p.employer { Some(E::Media(c, i)) if w.country(c).media.len() > i as usize => Some((c, i, j)), _ => None }
}
pub fn journalist_for(w: &World, p: PersonId, rs: &'static Rules) -> Option<(CountryId, u8, PersonId)> {
    let rule = &rs.leak;
    let near = |q: PersonId, min: f64| -> Vec<(PersonId, f64)> { w.ties.of(E::Person(q)).filter(|t| t.strength >= min && matches!(t.kind, TieKind::Friend | TieKind::Family | TieKind::Patron | TieKind::Funds)).filter_map(|t| if let E::Person(x) = t.to { Some((x, t.strength)) } else { None }).collect() };
    let first = near(p, rule.press_tie);
    let mut all: Vec<(CountryId, u8, PersonId, f64)> = first.iter().filter_map(|(j, s)| outlet_of(w, *j).map(|(c, i, j)| (c, i, j, *s))).collect();
    if all.is_empty() { all = first.iter().filter(|x| x.1 >= rule.press_far).flat_map(|(q, s)| near(*q, rule.press_far).into_iter().map(move |(j, z)| (j, s * z))).filter_map(|(j, s)| outlet_of(w, j).map(|(c, i, j)| (c, i, j, s))).collect(); }
    all.into_iter().max_by(|a, b| { let f = |x: &(CountryId, u8, PersonId, f64)| x.3 + w.country(x.0).media[x.1 as usize].independence; f(a).total_cmp(&f(b)).then(b.2.cmp(&a.2)) }).map(|x| (x.0, x.1, x.2))
}
pub fn any_journalist(w: &World, p: PersonId, rs: &'static Rules) -> Option<(CountryId, u8, PersonId)> {
    let rule = &rs.leak;
    let x = w.person(p);
    let best = |c: CountryId| w.country(c).media.iter().enumerate().filter(|(_, m)| m.independence > rule.outlet_free).flat_map(|(i, m)| m.journalists.iter().map(move |j| (i, m, *j))).filter(|(.., j)| *j != p && w.person(*j).active())
        .max_by(|a, b| { let f = |z: &(usize, &MediaOutlet, PersonId)| z.1.independence + rule.outlet[0] * z.1.quality - view_distance(&z.1.views, &x.views) + rule.outlet[1] * w.person(z.2).traits.courage; f(a).total_cmp(&f(b)).then(b.2.cmp(&a.2)) }).map(|(i, _, j)| (c, i as u8, j));
    best(x.country).or_else(|| w.country_ids().filter(|c| *c != x.country && w.country(*c).full()).max_by(|a, b| { let f = |c: CountryId| w.country(c).media.iter().map(|m| m.independence).fold(0.0, f64::max) + rule.abroad * closeness(w, x.country, c, rs); f(*a).total_cmp(&f(*b)).then(b.cmp(a)) }).and_then(best))
}

pub fn month(w: &mut World, _ctx: &Ctx) {
    let rs = rules(_ctx.data);
    let rule = &rs.leak;
    let now = w.date;
    for i in 0..w.ops.len() {
        let o = &w.ops[i];
        if o.leak.is_some() || o.published.is_some() || now.months_since(o.started) > rule.old[0] || (o.status == OpStatus::Aborted && now.months_since(o.started) > rule.old[1]) { continue; }
        let best = o.insiders.iter().filter(|x| w.person(x.person).active() || w.person(x.person).status == LifeStatus::Retired)
            .map(|x| (x.clone(), motive(w, o, x.person, rs).margin())).filter(|x| x.1 > rule.threshold).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.person.cmp(&a.0.person)));
        let Some((x, m)) = best else { continue };
        let p = x.person;
        if (now.months_since(x.since) as f64) < rule.wait[0] * (1.0 - m / rule.wait[1]) { continue; }
        match journalist_for(w, p, rs) {
            Some((c, media, j)) => {
                let actor = w.ops[i].actor;
                w.ops[i].leak = Some((p, now, x.version));
                press::open(w, c, media, j, E::Country(actor), None, Some(OpId(i as u32)), rule.proof, Some(p), rs);
            }
            None => if let Some((_, _, j)) = any_journalist(w, p, rs) { tie_between(w, E::Person(p), E::Person(j), TieKind::Friend, rule.contact, true, vec![]); },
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
pub fn suspicion(w: &World, v: Viewer, i: usize, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.leak;
    let known: f64 = reasons(w, v, p, rs).iter().filter(|r| r.known).map(|r| r.value).sum();
    let press = w.ties.of(E::Person(p)).filter(|t| tie_known(t, v)).filter_map(|t| if let E::Person(q) = t.to { outlet_of(w, q).map(|_| t.strength) } else { None }).fold(0.0, f64::max);
    let said = v.country.map_or(0.0, |c| w.country(c).services.findings.iter().filter(|f| f.about == E::Person(p) && f.args.get("op") == Some(&json!(i))).map(|f| if f.key == "finding.people.confessed" { f.confidence } else { -rule.denied }).sum());
    clamp01(rule.suspicion[0] - rule.suspicion[1] * known + rule.suspicion[2] * press + said)
}
pub fn seems_risky(w: &World, v: Viewer, p: PersonId, rs: &'static Rules) -> bool {
    let rule = &rs.leak;
    let known: f64 = reasons(w, v, p, rs).iter().filter(|r| r.known).map(|r| r.value).sum();
    known < rule.risky[0] || (dossier(w, v, p) > rule.risky[1] && w.person(p).traits.loyalty < rule.risky[2]) || w.ties.of(E::Person(p)).any(|t| tie_known(t, v) && t.strength > rule.risky[3] && known < rule.risky[4] && matches!(t.to, E::Person(q) if outlet_of(w, q).is_some()))
}

pub fn interrogate(w: &mut World, ctx: &Ctx, me: usize, x: PersonId, harsh: bool) {
    let rs = rules(ctx.data);
    let rule = &rs.leak;
    let a = w.ops[me].actor;
    let asked = w.ops[me].params.get("op").and_then(Value::as_u64).map(|i| i as usize).filter(|i| w.ops.get(*i).is_some_and(|o| o.actor == a))
        .or_else(|| (0..w.ops.len()).rev().find(|i| w.ops[*i].actor == a && w.ops[*i].published.is_some() && w.ops[*i].insiders.iter().any(|y| y.person == x)));
    let guilty = asked.is_some_and(|i| w.ops[i].leak.is_some_and(|l| l.0 == x));
    let t = w.person(x).traits;
    let push = rule.push[0] + if harsh { rule.push[1] } else { 0.0 } + rule.push[2] * w.country(a).services.counter;
    let hold = rule.stand[0] * t.courage + rule.stand[1] * t.cunning;
    let held = w.person(x).status == LifeStatus::Arrested;
    let (key, conf, truth) = if asked.is_some() && guilty && push > hold { ("finding.people.confessed", if harsh { rule.confess_sure[0] } else { rule.confess_sure[1] }, true) }
        else if asked.is_some() && !guilty && harsh && push > hold + rule.confess_false { ("finding.people.confessed", rule.confess_sure[0], false) }
        else { ("finding.people.denied", rule.deny_sure, !guilty) };
    intel::finding(w, a, E::Person(x), key, args! {"who" => E::Person(x), "op" => asked.unwrap_or(me)}, conf, truth, rs);
    let told = if harsh || held { if push > hold { let n = intel::tell(w, a, x, rs); crate::files::told(w, ctx.data, a, x); n } else { 0 } } else { 0 };
    w.ops[me].params["note"] = json!(if key.ends_with("confessed") { "opres.confessed" } else if told > 0 { "opres.told" } else { "opres.denied" });
    let date = w.date;
    let p = w.person_mut(x);
    p.fear = clamp01(p.fear + if harsh { rule.ask_fear[0] } else { rule.ask_fear[1] });
    p.stress = clamp01(p.stress + if harsh { rule.ask_stress[0] } else { rule.ask_stress[1] });
    if harsh { p.health = (p.health - rule.ask_health[0]).max(rule.ask_health[1]); }
    remember(p, Memory::new(date, E::Country(a), if harsh { rule.ask_feel[0] } else { rule.ask_feel[1] }, if harsh { "memory.tortured" } else { "memory.interrogated" }), rs);
}
