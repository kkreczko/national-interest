use super::book::{self, Branch, Choice, Fx, GAUGES, Script};
use crate::{government, power, succession};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Debug, Default)]
pub struct Spark { pub foe: Option<CountryId>, pub region: Option<RegionId>, pub threat: Option<u32>, pub person: Option<PersonId>, pub stake: f64, pub cause: Option<CauseId>, pub hold: bool }

pub fn hero(w: &World, c: CountryId) -> Option<PersonId> {
    let p = &w.country(c).politics;
    p.succession.acting.as_ref().and_then(|a| government::valid(w, c, a.who)).or_else(|| succession::chief(w, c).filter(|x| w.person(*x).active()))
}
fn agency(w: &World, c: CountryId, a: u8) -> Option<PersonId> { w.people.iter().filter(|p| p.country == c && p.active() && p.employer == Some(E::Agency(c, a))).max_by(|x, y| x.influence.total_cmp(&y.influence).then(y.id.cmp(&x.id))).map(|p| p.id) }
fn envoy(w: &World, foe: CountryId) -> Option<PersonId> { w.people.iter().filter(|p| p.country == foe && p.active() && p.roles.contains(&Role::Diplomat)).max_by(|x, y| x.influence.total_cmp(&y.influence).then(y.id.cmp(&x.id))).map(|p| p.id).or_else(|| government::valid(w, foe, w.country(foe).politics.holder(Office::Foreign))) }
fn cast(w: &World, c: CountryId, from: &str, s: &Spark) -> Option<PersonId> {
    let p = &w.country(c).politics;
    let (kind, arg) = from.split_once(':').unwrap_or((from, ""));
    match kind {
        "office" => government::valid(w, c, Office::parse(arg).and_then(|o| p.holder(o))),
        "agency" => agency(w, c, arg.parse().ok()?).or_else(|| government::valid(w, c, p.holder(Office::Interior))),
        "foe" => s.foe.and_then(|f| succession::chief(w, f)).filter(|x| w.person(*x).active()),
        "envoy" => s.foe.and_then(|f| envoy(w, f)),
        "rival" => government::valid(w, c, p.holder(Office::OppositionLeader)),
        "spark" => s.person,
        "union" => w.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&Role::UnionLeader)).max_by(|x, y| x.influence.total_cmp(&y.influence).then(y.id.cmp(&x.id))).map(|x| x.id),
        "banker" => government::valid(w, c, p.holder(Office::CentralBankGovernor)),
        "plotter" => p.plot.as_ref().and_then(|q| q.members.iter().copied().filter(|x| w.people.get(x.i()).is_some_and(|z| z.active())).max_by(|a, b| w.person(*a).influence.total_cmp(&w.person(*b).influence).then(b.cmp(a)))).or_else(|| p.plot.as_ref().and_then(|q| government::valid(w, c, p.holder(if q.pillar == 1 { Office::IntelligenceChief } else { Office::ArmyChief })))),
        _ => None,
    }
}

pub fn raw(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, key: &str) -> f64 {
    let co = w.country(c);
    let p = &co.politics;
    let v = |k: &str| co.policy(ctx.data.policy(k));
    let traits = |x: Option<PersonId>, t: &str| x.map_or(0.5, |x| { let q = w.person(x); match t { "ambition" => q.traits.ambition, "courage" => q.traits.courage, "greed" => q.traits.greed, "integrity" => q.traits.integrity, "loyalty" => q.traits.loyalty, "cunning" => q.traits.cunning, "empathy" => q.traits.empathy, "aggression" => q.traits.aggression, "competence" => q.calling(), "fear" => 0.2 + q.fear, "love" => 0.5 + 0.5 * q.opinion_of(E::Country(c)), _ => 0.5 } });
    if let Some(g) = cr.gauges.get(key) { return *g; }
    if let Some((who, t)) = key.split_once('.') { return if who == "me" { traits(hero(w, c), t) } else { traits(cr.cast.get(who).copied(), t) }; }
    match key {
        "stake" => cr.stake, "army" => p.pillars[0], "services" => p.pillars[1], "elites" => p.pillars[2], "counter" => co.services.counter, "legitimacy" => p.legitimacy, "approval" => p.approval, "stability" => p.stability,
        "capacity" => p.delivery.capacity, "press" => v("press_freedom"), "free" => if p.regime.democratic() { 1.0 } else { 0.0 }, "nukes" => if co.military.nukes > 0 { 1.0 } else { 0.0 }, "foe_nukes" => cr.foe.map_or(0.0, |f| if w.country(f).military.nukes > 0 { 1.0 } else { 0.0 }),
        "force" => cr.foe.map_or(0.6, |f| { let (a, b) = (co.military.strength().max(1e-6), w.country(f).military.strength().max(1e-6)); 0.5 + 0.5 * (0.6 * (a / b).ln()).tanh() }),
        "friends" => cr.foe.map_or(0.5, |f| { let k = |x: CountryId| w.country_ids().filter(|y| *y != c && *y != f && (w.diplomacy.treaty(x, *y, TreatyKind::Alliance) || w.diplomacy.treaty(x, *y, TreatyKind::DefensePact))).map(|y| w.country(y).military.strength()).sum::<f64>(); let (a, b) = (k(c) + 0.1, k(f) + 0.1); 0.5 + 0.5 * (0.5 * (a / b).ln()).tanh() }),
        "rel" => cr.foe.map_or(0.5, |f| 0.5 + w.diplomacy.score(c, f) / 200.0), "faith" => cr.foe.map_or(0.5, |f| w.diplomacy.trust(f, c).clamp(0.0, 1.0)),
        "precedent" => 0.5 - 0.5 * p.crisis.precedent(w.date), "reserves" => (co.econ.m.reserves / (co.econ.m.imports / 12.0).max(1e-9) / 8.0).clamp(0.0, 1.0), "budget" => (0.5 + 4.0 * (co.econ.m.revenue - co.econ.m.spending) / co.econ.m.gdp.max(1.0) + 0.1).clamp(0.0, 1.0),
        "guarantee" => v("deposit_guarantee"), "seats" => (p.coalition_seats() as f64 / p.seats_total.max(1) as f64).clamp(0.0, 1.0), "unrest" => { let n = co.regions.len().max(1) as f64; co.regions.iter().map(|r| r.unrest).sum::<f64>() / n }
        "foe" => f64::from(cr.foe.is_some()), "channel" => f64::from(cr.channel), "threat" => f64::from(cr.threat.is_some()), "emergency" => f64::from(p.emergency.is_some_and(|e| e >= w.date)),
        _ => 0.5,
    }
}
pub fn holds(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, needs: &[String]) -> bool {
    needs.iter().all(|n| if let Some((k, v)) = n.split_once('>') { raw(w, ctx, c, cr, k.trim()) > v.trim().parse().unwrap_or(0.5) } else if let Some((k, v)) = n.split_once('<') { raw(w, ctx, c, cr, k.trim()) < v.trim().parse().unwrap_or(0.5) } else if let Some(k) = n.strip_prefix('!') { raw(w, ctx, c, cr, k) < 0.5 } else { raw(w, ctx, c, cr, n) >= 0.5 })
}
pub fn odds(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, o: &Choice) -> f64 { if o.odds.is_empty() && o.base >= 1.0 { return 1.0; } (o.base + o.odds.iter().map(|(k, v)| v * (raw(w, ctx, c, cr, k) - 0.5)).sum::<f64>()).clamp(0.03, 0.97) }

pub fn args(w: &World, c: CountryId, cr: &Crisis) -> Args {
    let mut a = args! {"country" => E::Country(c), "dead" => cr.dead.round() as i64};
    if let Some(f) = cr.foe { a.insert("foe".into(), json!(E::Country(f))); } else { a.insert("foe".into(), json!("#crisis.nobody")); }
    let r = cr.region.unwrap_or(w.country(c).capital);
    a.insert("region".into(), json!(E::Region(r)));
    a.insert("me".into(), hero(w, c).map_or(json!("#politics.unnamed"), |x| json!(E::Person(x))));
    for (k, x) in &cr.cast { a.insert(k.clone(), json!(E::Person(*x))); }
    for (k, x) in &cr.made { a.insert(k.clone(), json!(x)); }
    a
}

pub fn begin(w: &mut World, ctx: &Ctx, c: CountryId, script: &Script, s: Spark) {
    let date = w.date;
    let co = w.country(c);
    let player = s.hold || co.played();
    let reach = s.foe.map_or(0.5, |f| co.services.intel.get(f.i()).copied().unwrap_or(0.2) as f64);
    let watch = agency(w, c, 0).or(co.politics.holder(Office::IntelligenceChief).filter(|x| government::valid(w, c, Some(*x)).is_some()));
    let faith = watch.map_or(0.0, |x| w.person(x).opinion_of(E::Country(c)));
    let mut gauges: std::collections::BTreeMap<String, f64> = [("tension", 0.4), ("edge", 0.45), ("trust", 0.35), ("public", 0.4)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    gauges.extend(script.gauges.iter().map(|(k, v)| (k.clone(), *v)));
    gauges.insert("intel".into(), (0.1 + 0.4 * co.services.counter + 0.3 * reach + 0.2 * faith + 0.1 * co.politics.delivery.capacity).clamp(0.05, 0.95));
    let soft = co.politics.crisis.precedent(date);
    *gauges.get_mut("edge").expect("always present") = (gauges["edge"] - 0.12 * soft).clamp(0.0, 1.0);
    *gauges.get_mut("tension").expect("always present") = (gauges["tension"] + 0.25 * (s.stake - 0.5)).clamp(0.0, 1.0);
    let mut people = std::collections::BTreeMap::new();
    let mut made = std::collections::BTreeMap::new();
    for (i, (role, from)) in script.cast.iter().enumerate() {
        if from == "made" { made.insert(role.clone(), crate::brand::stranger(ctx.data, c, &mut ctx.rng("crisis.name", (c.0 as u64) << 8 | i as u64))); } else if let Some(x) = cast(w, c, from, &s) { people.insert(role.clone(), x); } else { made.insert(role.clone(), "#politics.unnamed".into()); }
    }
    let cause = s.cause.unwrap_or_else(|| w.cause(Some(c), "cause.crisis", args! {"country" => E::Country(c), "title" => format!("#crisis.{}.title", script.id)}, false));
    let b = &mut w.country_mut(c).politics.crisis;
    b.next += 1;
    let first = &script.phases[0];
    let cr = Crisis { id: b.next, kind: script.id.clone(), foe: s.foe, region: s.region, threat: s.threat, cast: people, made, since: date, phase: first.id.clone(), due: first.hours, stake: s.stake, start: gauges.clone(), gauges, cause, ..Default::default() };
    b.rest.insert(script.id.clone(), date.plus(script.rest));
    b.open = Some(cr);
    flow(w, ctx, c, 0.0);
    if player {
        let cr = w.country(c).politics.crisis.open.clone().expect("just opened");
        let a = args(w, c, &cr);
        let mut e = Event::new(&format!("crisis.{}.start", script.id), script.importance.max(64.0)).country(c).cause(cause).args(a);
        if let Some(f) = cr.foe { e = e.entity(E::Country(f)); }
        if let Some(x) = cr.cast.values().next() { e = e.entity(E::Person(*x)); }
        w.emit(e);
    } else { settle(w, ctx, c); }
}
fn flow(w: &mut World, ctx: &Ctx, c: CountryId, hours: f64) {
    let Some(mut cr) = w.country_mut(c).politics.crisis.open.take() else { return };
    let to = cr.hour + hours;
    if let Some(ph) = book::get(ctx.data, &cr.kind).and_then(|s| s.phase(&cr.phase)) {
        for f in &ph.feed {
            let tag = format!("{}.{}", cr.phase, f.id);
            if cr.opened + f.at > to || cr.sent.contains(&tag) { continue; }
            cr.sent.push(tag);
            if !holds(w, ctx, c, &cr, &f.needs) { continue; }
            let intel = cr.gauges["intel"];
            if f.need > intel + 0.25 { continue; }
            let a = args(w, c, &cr);
            cr.feed.push(Dispatch { hour: cr.opened + f.at, key: format!("crisis.{}.{}.wire.{}", cr.kind, cr.phase, f.id), args: a, source: f.from.clone(), sure: (0.45 + 0.6 * intel - 0.5 * f.need).clamp(0.15, 0.98), kind: if f.kind.is_empty() { "report".into() } else { f.kind.clone() } });
            for (k, v) in f.fx.values() { if let Some(g) = cr.gauges.get_mut(k) { *g = (*g + v).clamp(0.0, 1.0); } }
        }
    }
    let heat = cr.gauges.get_mut("tension").expect("always present");
    *heat = (*heat + 0.0015 * hours).min(1.0);
    cr.hour = to;
    w.country_mut(c).politics.crisis.open = Some(cr);
}
pub fn wait(w: &mut World, ctx: &Ctx, c: CountryId, hours: f64) {
    let Some(cr) = &w.country(c).politics.crisis.open else { return };
    let left = cr.due - cr.hour;
    flow(w, ctx, c, hours.min(left).max(0.0));
    if hours + 1e-6 < left { return; }
    let cr = w.country(c).politics.crisis.open.clone().expect("in progress");
    let Some(ph) = book::get(ctx.data, &cr.kind).and_then(|s| s.phase(&cr.phase)) else { return };
    let a = args(w, c, &cr);
    let open = w.country_mut(c).politics.crisis.open.as_mut().expect("in progress");
    open.steps.push(CrisisStep { phase: cr.phase.clone(), option: "late".into(), hour: cr.hour, ok: false, odds: 0.0 });
    open.feed.push(Dispatch { hour: cr.hour, key: format!("crisis.{}.{}.late", cr.kind, cr.phase), args: a, source: "clock".into(), sure: 1.0, kind: "result".into() });
    branch(w, ctx, c, &ph.late);
}
pub fn choose(w: &mut World, ctx: &Ctx, c: CountryId, id: &str) -> Option<bool> {
    let cr = w.country(c).politics.crisis.open.clone()?;
    let ph = book::get(ctx.data, &cr.kind)?.phase(&cr.phase)?;
    let o = ph.options.iter().find(|o| o.id == id)?;
    let p = odds(w, ctx, c, &cr, o);
    if o.gdp > 0.0 { pay(w, c, o.gdp); }
    flow(w, ctx, c, o.hours);
    let ok = ctx.rng("crisis.roll", (c.0 as u64) << 24 | (cr.id as u64) << 8 | cr.steps.len() as u64).chance(p);
    let cr = w.country(c).politics.crisis.open.clone()?;
    let a = args(w, c, &cr);
    let open = w.country_mut(c).politics.crisis.open.as_mut()?;
    open.steps.push(CrisisStep { phase: cr.phase.clone(), option: id.into(), hour: cr.hour, ok, odds: p });
    open.feed.push(Dispatch { hour: cr.hour, key: format!("crisis.{}.{}.{id}.{}", cr.kind, cr.phase, if ok || p >= 1.0 { "ok" } else { "fail" }), args: a, source: "desk".into(), sure: 1.0, kind: if ok { "result" } else { "setback" }.into() });
    branch(w, ctx, c, if ok { &o.ok } else { &o.fail });
    Some(ok)
}
fn branch(w: &mut World, ctx: &Ctx, c: CountryId, b: &Branch) {
    let cr = w.country(c).politics.crisis.open.clone().expect("in progress");
    apply(w, ctx, c, &cr, &b.fx);
    if w.country(c).politics.crisis.open.is_none() { return; }
    if !b.end.is_empty() { close(w, ctx, c, &b.end); return; }
    let Some(script) = book::get(ctx.data, &cr.kind) else { return };
    let open = w.country_mut(c).politics.crisis.open.as_mut().expect("in progress");
    if let Some(ph) = script.phase(&b.to) { open.phase = b.to.clone(); open.opened = open.hour; open.due = open.hour + ph.hours; flow(w, ctx, c, 0.0); } else { open.due = open.due.max(open.hour + 6.0); }
}
fn pay(w: &mut World, c: CountryId, share: f64) {
    let co = w.country_mut(c);
    let gov = co.econ.gov;
    let sum = share * co.econ.m.gdp;
    if let Some(to) = co.regions.iter().find(|r| r.id == co.capital).and_then(|r| r.econ.small_acc) { co.econ.ledger.pay(gov, to, sum, Flow::Program); }
}
pub fn order(w: &mut World, ctx: &Ctx, c: CountryId, action: &str, params: Value) -> bool {
    let cmd = Command::new(c, Source::System, action, params);
    let Some(s) = ctx.systems.iter().find(|s| s.actions(ctx.data).iter().any(|a| a.id == action)) else { return false };
    s.preview(w, ctx, &cmd).is_ok() && s.apply(w, ctx, &cmd).is_ok()
}
fn mark(w: &mut World, c: CountryId, k: &str, v: f64) { if let Some(o) = &mut w.country_mut(c).politics.crisis.open { match o.marks.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += v, None => o.marks.push((k.into(), v)) } } }
fn apply(w: &mut World, ctx: &Ctx, c: CountryId, cr: &Crisis, fx: &Fx) {
    let cause = cr.cause;
    for (k, v) in fx.values() {
        if GAUGES.contains(&k) || cr.gauges.contains_key(k) { if let Some(g) = w.country_mut(c).politics.crisis.open.as_mut().and_then(|o| o.gauges.get_mut(k)) { *g = (*g + v).clamp(0.0, 1.0); } continue; }
        if k != "dead" { mark(w, c, k, v); }
        if let Some(g) = k.strip_prefix("group:") { if let Some(i) = GroupKind::ALL.iter().position(|x| x.id() == g) { w.impact(E::Group(c, i as u8), v, 0.0, cause); } continue; }
        match k {
            "mood" => for g in 0..10u8 { w.impact(E::Group(c, g), v, 0.0, cause); },
            "money" => pay(w, c, v),
            "dead" => if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.dead += (v * (0.4 + cr.stake)).round(); },
            "rel" => if let Some(f) = cr.foe { w.diplomacy.add_score(c, f, v); let t = w.diplomacy.trust_mut(f, c); *t = (*t + v / 150.0).clamp(0.0, 1.0); },
            _ => {
                let co = w.country_mut(c);
                let p = &mut co.politics;
                let slot = match k { "legitimacy" => &mut p.legitimacy, "approval" => &mut p.approval, "stability" => &mut p.stability, "army" => &mut p.pillars[0], "services" => &mut p.pillars[1], "elites" => &mut p.pillars[2], "fourth" => &mut p.pillars[3], "revolt" => &mut p.revolt, "coalition" => { for i in p.government.coalition.clone().into_iter().skip(1) { let q = &mut p.parties[i as usize]; q.relation = (q.relation + v).clamp(-1.0, 1.0); } continue; }
                    "capital" => { p.capital = (p.capital + v).clamp(0.0, 100.0); continue; } "scandal" => &mut co.services.pressure.scandal, "strike" => &mut co.services.pressure.strike, "protest" => &mut co.services.pressure.protest, other => panic!("unknown crisis effect: {other}") };
                let was = *slot;
                *slot = (was + v).clamp(0.0, 1.0);
                let step = *slot - was;
                if matches!(k, "stability" | "approval") { co.why.strike(k, "why.crisis", Some(cause), step); }
                if matches!(k, "legitimacy" | "stability" | "approval") { co.explain.add(k, "why.crisis", v, Some(cause)); }
                if let Some(i) = ["army", "services", "elites", "fourth"].iter().position(|x| *x == k) { let name = if i == 3 { co.politics.fourth.clone() } else { k.to_string() }; co.explain.add(&format!("pillar.{name}"), "why.crisis", v, Some(cause)); }
            }
        }
    }
    for d in &fx.deeds { deed(w, ctx, c, cr, d); }
}
fn deed(w: &mut World, ctx: &Ctx, c: CountryId, cr: &Crisis, d: &str) {
    let date = w.date;
    let (verb, rest) = d.split_once(':').unwrap_or((d, ""));
    let who = |r: &str| cr.cast.get(r).copied().filter(|x| w.people.get(x.i()).is_some_and(|p| p.status != LifeStatus::Dead));
    match verb {
        "emergency" => { let m: i32 = rest.parse().unwrap_or(3); let p = &mut w.country_mut(c).politics; p.emergency = Some(p.emergency.unwrap_or(date).max(date.plus(m))); }
        "emergency_off" => w.country_mut(c).politics.emergency = None,
        "arrest" => if let Some(x) = who(rest) { let q = w.person_mut(x); q.status = LifeStatus::Arrested; q.office = None; w.country_mut(c).politics.offices.retain(|o| o.1 != x); },
        "fire" => if let Some(x) = who(rest).filter(|x| w.chief(c) != Some(*x) && w.country(c).politics.leader() != *x) { let q = w.person_mut(x); q.office = None; q.influence *= 0.6; q.memories.push(Memory { cause: Some(cr.cause), args: args! {"title" => format!("#crisis.{}.title", cr.kind)}, ..Memory::new(date, E::Country(c), -0.5, "memory.crisis_blamed") }); w.country_mut(c).politics.offices.retain(|o| o.1 != x); },
        "wound" => if let Some(x) = who(rest).or_else(|| if rest == "me" { hero(w, c) } else { None }) { let v = &mut w.person_mut(x).vitals; v.since = Some(date); v.away = Some(date.plus(2)); v.open = true; },
        "credit" | "blame" => if let Some(x) = who(rest) { let v = if verb == "credit" { 0.35 } else { -0.35 }; let q = w.person_mut(x); q.influence = (q.influence + 0.15 * v).clamp(0.0, 1.0); q.memories.push(Memory { cause: Some(cr.cause), args: args! {"title" => format!("#crisis.{}.title", cr.kind)}, ..Memory::new(date, E::Country(c), v, if v > 0.0 { "memory.crisis_credit" } else { "memory.crisis_blamed" }) }); },
        "order" => { let (a, p) = rest.split_once(':').unwrap_or((rest, "{}")); let mut t = p.to_string(); if let Some(f) = cr.foe { t = t.replace("$foe", &E::Country(f).to_string()); } t = t.replace("$region", &E::Region(cr.region.unwrap_or(w.country(c).capital)).to_string()).replace("\"$threat\"", &cr.threat.unwrap_or(u32::MAX).to_string()); if t.contains('$') { return; } if let Ok(v) = serde_json::from_str(&t) { order(w, ctx, c, a, v); } }
        "foe_order" => { let Some(f) = cr.foe else { return }; let (a, p) = rest.split_once(':').unwrap_or((rest, "{}")); let t = p.replace("$us", &E::Country(c).to_string()); if let Ok(v) = serde_json::from_str(&t) { order(w, ctx, f, a, v); } }
        "law" => { let mut it = rest.split(':'); if let (Some(k), Some(v)) = (it.next(), it.next().and_then(|x| x.parse::<f64>().ok())) { if let Some(p) = ctx.data.find_policy(k) { let def = &ctx.data.policies[p.i()]; let value = (w.country(c).policy(p) + v).clamp(def.min, def.max); ni_core::laws::enact(w, ctx.data, c, &[LawOp::SetPolicy { policy: k.into(), value }], cr.cause); } } }
        "coup" => power::topple(w, ctx, c),
        "foil" => power::foil(w, c, "coup_failed"),
        "plot" => { let v: f64 = rest.parse().unwrap_or(0.2); let p = &mut w.country_mut(c).politics; if let Some(q) = &mut p.plot { q.strength = (q.strength + v).max(0.05); } else if v > 0.0 { p.plot = Some(Plot { since: date, strength: v, exposure: 0.0, pillar: u8::from(p.pillars[1] < p.pillars[0]), members: vec![], foreign: cr.foe }); } }
        "fall" => if w.country(c).politics.regime.needs_majority() { government::fall(w, c, "protests", Some(cr.cause)); } else { let p = &mut w.country_mut(c).politics; p.revolt = (p.revolt + 0.2).min(0.95); },
        "vote" => { let m: i32 = rest.parse().unwrap_or(3); let p = &mut w.country_mut(c).politics; let soon = date.plus(m); p.next_election = Some(p.next_election.map_or(soon, |n| n.min(soon))); if let (Regime::Presidential, Some(x)) = (p.regime, &mut p.presidency) { x.next = x.next.min(soon); } }
        _ => panic!("unknown crisis step: {d}"),
    }
}
fn close(w: &mut World, ctx: &Ctx, c: CountryId, id: &str) {
    let cr = w.country(c).politics.crisis.open.clone().expect("in progress");
    let Some(script) = book::get(ctx.data, &cr.kind) else { return };
    let Some(end) = script.ending(id) else { panic!("crisis {} has no ending {id}", cr.kind) };
    apply(w, ctx, c, &cr, &end.fx);
    let date = w.date;
    let done = w.country(c).politics.crisis.open.clone().unwrap_or(cr);
    let player = w.country(c).played();
    let k = if player { 1.0 } else { government::weight(w.country(c)) };
    let title = format!("#crisis.{}.title", done.kind);
    let grade = match end.tone.as_str() { "clean" => 0.3, "firm" => 0.12, "soft" => -0.05, "dirty" => -0.15, _ => -0.25 };
    for (role, x) in &done.cast {
        if script.cast.get(role).is_some_and(|f| f == "foe" || f == "envoy") {
            let v = 0.25 * (done.gauges["trust"] - done.start["trust"]) + 0.08 * grade - if end.tone == "firm" { 0.12 } else { 0.0 };
            if v.abs() > 0.02 { w.person_mut(*x).memories.push(Memory { cause: Some(done.cause), args: args! {"title" => title.clone()}, ..Memory::new(date, E::Country(c), v, "memory.crisis_foe") }); }
        } else if w.person(*x).country == c { w.person_mut(*x).memories.push(Memory { cause: Some(done.cause), args: args! {"title" => title.clone()}, ..Memory::new(date, E::Country(c), 0.6 * grade, "memory.crisis") }); }
    }
    let a = args(w, c, &done);
    let mut e = Event::new(&format!("crisis.{}.end.{id}", done.kind), end.importance.max(20.0) * k).country(c).cause(done.cause).args(a);
    if let Some(f) = done.foe { e = e.country(f).entity(E::Country(f)); }
    if let Some(x) = hero(w, c) { e = e.entity(E::Person(x)); }
    w.emit(e);
    let b = &mut w.country_mut(c).politics.crisis;
    b.past.push(CrisisPast { kind: done.kind.clone(), ending: id.into(), tone: end.tone.clone(), date, foe: done.foe });
    if b.past.len() > 16 { b.past.remove(0); }
    b.open = None;
    b.last = player.then_some(Crisis { ending: Some(id.into()), ended: Some(date), ..done });
}

pub fn worth(script: &Script, b: &Branch) -> f64 {
    let one = |fx: &Fx| fx.values().map(|(k, v)| v * match k { "legitimacy" => 3.0, "approval" => 1.6, "stability" => 1.6, "army" | "services" | "elites" | "fourth" => 0.8, "edge" => 0.7, "trust" => 0.45, "intel" => 0.2, "tension" => -0.6, "public" => -0.15, "mood" => 0.9, "revolt" => -1.2, "scandal" => -0.7, "money" => -12.0, "dead" => -0.004, "rel" => 0.008, "capital" => 0.01, "coalition" => 0.5, "strike" | "protest" => -0.5, _ => 0.2 }).sum::<f64>() + fx.deeds.iter().map(|d| match d.split(':').next().unwrap_or("") { "coup" => -2.5, "fall" => -0.7, "arrest" | "fire" => -0.05, "wound" => -0.4, "emergency" => -0.08, _ => 0.0 }).sum::<f64>();
    one(&b.fx) + script.ending(&b.end).map_or(0.0, |e| one(&e.fx) + match e.tone.as_str() { "clean" => 0.7, "firm" => 0.4, "soft" => 0.05, "dirty" => -0.1, _ => -0.6 })
}
pub fn urge(w: &World, who: PersonId, lean: &str) -> f64 {
    let t = &w.person(who).traits;
    let v = &w.person(who).views;
    match lean { "force" => 0.9 * (t.aggression - 0.45) + 0.25 * v[2] + 0.3 * (t.courage - 0.5), "talk" => 0.8 * (t.empathy - 0.45) - 0.15 * v[2], "open" => 0.8 * (t.integrity - 0.5), "hide" => 0.6 * (t.cunning - 0.5) + 0.6 * (0.45 - t.integrity), _ => 0.6 * (0.45 - t.courage) }
}
pub fn favourite(w: &World, ctx: &Ctx, c: CountryId, who: Option<PersonId>, spite: bool) -> Option<(usize, f64)> {
    let cr = w.country(c).politics.crisis.open.as_ref()?;
    let script = book::get(ctx.data, &cr.kind)?;
    let ph = script.phase(&cr.phase)?;
    let sense = who.map_or(0.5, |x| w.person(x).skill(Skill::Organisation));
    ph.options.iter().enumerate().filter(|(_, o)| !cr.used.contains(&format!("{}.{}", cr.phase, o.id)) && holds(w, ctx, c, cr, &o.needs)).map(|(i, o)| {
        let p = odds(w, ctx, c, cr, o);
        let v = p * worth(script, &o.ok) + (1.0 - p) * worth(script, &o.fail);
        (i, if spite { -v } else { v * (0.35 + 0.8 * sense) + who.map_or(0.0, |x| urge(w, x, &o.lean)) - 0.004 * o.capital })
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
}
pub fn settle(w: &mut World, ctx: &Ctx, c: CountryId) {
    for _ in 0..14 {
        let Some(cr) = &w.country(c).politics.crisis.open else { return };
        let ph = cr.phase.clone();
        let boss = hero(w, c);
        let Some((i, _)) = favourite(w, ctx, c, boss, false) else { wait(w, ctx, c, 1e4); continue };
        let Some(id) = book::get(ctx.data, &cr.kind).and_then(|s| s.phase(&ph)).map(|p| p.options[i].id.clone()) else { return };
        if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.used.push(format!("{ph}.{id}")); }
        choose(w, ctx, c, &id);
    }
    while w.country(c).politics.crisis.open.is_some() {
        let (kind, ph) = { let cr = w.country(c).politics.crisis.open.as_ref().expect("in progress"); (cr.kind.clone(), cr.phase.clone()) };
        let end = book::get(ctx.data, &kind).and_then(|s| s.phase(&ph).map(|p| p.late.end.clone()).filter(|e| !e.is_empty()).or_else(|| s.endings.last().map(|e| e.id.clone()))).expect("ending");
        close(w, ctx, c, &end);
    }
}
