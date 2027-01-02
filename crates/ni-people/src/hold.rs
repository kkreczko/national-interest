use crate::rules::rules as book;
use crate::{info::moves, intel, make::{clamp01, policy}, ops::*, station};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use EntityRef as E;

pub const DAYS: f64 = 365.25 / 12.0;
pub const HOLES: [&str; 6] = ["power", "banks", "government", "media", "military", "parties"];
pub const CROWDS: [&str; 2] = ["protest", "union"];
const IDS: [&str; 6] = ["unmask", "close", "play_back", "leave_be", "protect", "unprotect"];

#[derive(Deserialize)]
pub struct Rules {
    pub lag: Vec<[f64; 2]>, pub outage: Vec<[f64; 2]>, pub wired: BTreeMap<String, f64>, pub army: f64, pub others: f64, pub find: f64, pub pairs: Vec<(String, String, f64)>, pub settle: f64, pub see: f64, pub dig: i32, pub upkeep: f64, pub call: f64, pub mouths: f64,
    pub home: f64, pub cover: f64, pub cover_months: i32, pub protect: f64, pub strike_days: f64, pub lie: f64, pub answer: i32, pub report: i32, pub news: [f64; 2],
}
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("people/holds.json").expect("people/holds.json")).expect("people/holds.json")) }
pub fn at(table: &[[f64; 2]], q: f64) -> f64 {
    let n = table.iter().position(|x| x[0] >= q).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[n - 1], table[n]);
    if b[0] > a[0] { a[1] + (b[1] - a[1]) * ((q - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { b[1] }
}

pub fn owns(a: &str) -> bool { a.strip_prefix("people.").is_some_and(|x| IDS.contains(&x)) }
pub fn actions() -> Vec<ActionDef> {
    let op = || vec![param("op", ParamKind::index("index"))];
    let mut v: Vec<ActionDef> = IDS[..4].iter().map(|id| action(&format!("people.{id}"), "people", *id != "unmask", op())).collect();
    for id in &IDS[4..] { v.push(action(&format!("people.{id}"), "people", true, vec![param("what", ParamKind::Entity { kinds: ["person", "party", "region", "country"].map(String::from).to_vec() })])); }
    v
}

pub fn live(o: &Operation) -> bool { matches!(o.status, OpStatus::Preparing | OpStatus::Running) }
pub fn going(o: &Operation) -> bool { live(o) || o.kind == "recruit" && o.status == OpStatus::Succeeded && o.case.hold.is_some() }
pub fn offer(o: &Operation) -> bool { matches!(o.kind.as_str(), "recruit" | "turn_officer") }
pub fn told_us(w: &World, i: usize, p: PersonId) -> bool { w.ops.iter().enumerate().any(|(n, o)| n != i && offer(o) && o.target == E::Person(p) && o.status == OpStatus::Failed && o.case.noticed.is_some()) }
pub fn posing(w: &World, a: CountryId) -> impl Iterator<Item = (PersonId, f64)> + '_ { w.ops.iter().filter(move |o| o.actor == a && o.kind == "recruit" && going(o)).filter_map(|o| match (o.target, &o.case.hold) { (E::Person(p), Some(h)) => Some((p, h.depth)), _ => None }) }
pub fn standing(kind: &str) -> bool { matches!(kind, "implant" | "rouse" | "source") }
pub fn quiet(o: &Operation) -> bool { matches!(o.kind.as_str(), "implant" | "source") && o.case.hold.is_some() }
pub fn access(w: &World, a: CountryId, c: CountryId, sector: &str) -> Option<(usize, f64)> {
    w.ops.iter().enumerate().filter(|(_, o)| o.actor == a && o.kind == "implant" && o.target == E::Country(c) && live(o) && o.params.get("sector").and_then(Value::as_str) == Some(sector)).find_map(|(i, o)| o.case.hold.as_ref().map(|h| (i, h.depth)))
}
pub fn source(w: &World, a: CountryId, c: CountryId, place: &str) -> bool { w.ops.iter().any(|o| o.actor == a && o.kind == "source" && o.target == E::Country(c) && live(o) && station::of(o) == place) }
pub fn guarded(w: &World, c: CountryId, target: E) -> bool { w.country(c).services.guarded.iter().any(|x| x.0 == target && x.1 >= w.date) }
pub fn covered(w: &World, d: &GameData, c: CountryId, target: E, level: f64) -> f64 { if guarded(w, c, target) || matches!(target, E::Party(..)) && guarded(w, c, E::Country(c)) { level + (1.0 - level) * rules(d).cover } else { level } }

pub fn halt(w: &mut World, d: &GameData, c: CountryId, industry: usize, days: f64) {
    let x = &mut w.country_mut(c).econ.x.halt;
    if x.len() < d.industries.len() { x.resize(d.industries.len(), 0.0); }
    x[industry] += days;
}
pub fn stop(w: &mut World, d: &GameData, f: FirmId) {
    let co = w.country(f.country());
    let i = w.firm(f).industry;
    let (own, all) = co.econ.plants.iter().filter(|p| p.industry == i).fold((0.0, 0.0), |(a, b), p| (a + if p.owner == Some(f) { p.capacity } else { 0.0 }, b + p.capacity));
    if all > 0.0 { halt(w, d, f.country(), i.i(), rules(d).strike_days * own / all); }
}
pub fn silent(d: &GameData, co: &Country) -> f64 {
    let i = d.industry("media_ind").i();
    (co.econ.x.halt.get(i).copied().unwrap_or(0.0) / DAYS / rules(d).wired["media_ind"]).min(1.0)
}
pub fn outage(w: &mut World, d: &GameData, c: CountryId, sector: &str, days: f64) {
    let r = rules(d);
    match sector {
        "banks" | "media" | "government" => { let id = match sector { "banks" => "finance_ind", "media" => "media_ind", _ => "public_ind" }; halt(w, d, c, d.industry(id).i(), days * r.wired[id]); }
        "military" => { let k = r.army * (days / DAYS).min(1.0); for u in &mut w.country_mut(c).forces.units { u.org *= 1.0 - k; } }
        _ => {}
    }
}

fn eyes(w: &World, d: &GameData, c: CountryId) -> f64 { covered(w, d, c, E::Country(c), 0.5 * (w.country(c).services.cyber + policy(w, d, c, "cyber_defense"))) }
pub fn found(w: &World, d: &GameData, a: CountryId, c: CountryId, kind: &str, depth: f64) -> f64 {
    let (r, rule) = (rules(d), &book(d).intel);
    let (us, it) = (&w.country(a).services, &w.country(c).services);
    clamp01(if kind == "implant" { r.find * eyes(w, d, c) * (rule.trail[1] - us.cyber) } else { intel::trail(rule, covered(w, d, c, E::Country(c), it.counter), us.foreign) * (1.0 + mouths(r, kind) * depth) * (1.0 + station::exposed(w, d, a, c, kind)) })
}
pub fn strength(w: &World, d: &GameData, o: &Operation, c: CountryId) -> f64 { o.case.hold.as_ref().filter(|h| h.turned.is_none() && live(o)).map_or(0.0, |h| h.depth * moves::force(w, o.actor, c, h.monthly, book(d))) }

pub fn settle(w: &mut World, d: &GameData) {
    let mut sum = vec![[1.0f64; 2]; w.countries.len()];
    for o in w.ops.iter().filter(|o| o.kind == "rouse" && o.case.hold.is_some()) {
        let E::Country(c) = o.target else { continue };
        let n = usize::from(o.params.get("what").and_then(Value::as_str) == Some(CROWDS[1]));
        sum[c.i()][n] *= 1.0 - strength(w, d, o, c);
    }
    let call = rules(d).call;
    for (co, x) in w.countries.iter_mut().zip(sum) { let p = &mut co.services.pressure; p.roused = call * (1.0 - x[0]); p.fund = 1.0 - x[1]; }
    let now = w.date;
    for co in &mut w.countries { co.services.guarded.retain(|x| x.1 >= now); }
}

pub fn begin(w: &mut World, d: &GameData, i: usize) {
    let rs = book(d);
    let (date, o) = (w.date, &w.ops[i]);
    let Some(c) = target_country(w, o.target) else { return };
    let depth = start(w, d, o.actor, c, &o.kind, rs);
    let monthly = if o.kind == "rouse" { o.budget } else { 0.0 };
    let o = &mut w.ops[i];
    o.status = OpStatus::Running;
    o.progress = depth;
    o.case.hold = Some(OpHold { depth, since: date, monthly, turned: None });
}
fn start(w: &World, d: &GameData, a: CountryId, c: CountryId, kind: &str, rs: &'static crate::rules::Rules) -> f64 { rules(d).settle * reach(w, d, a, c, kind, rs) }
fn reach(w: &World, d: &GameData, a: CountryId, c: CountryId, kind: &str, rs: &'static crate::rules::Rules) -> f64 {
    if kind == "source" { rs.ops.agent_tie[1] } else if kind == "implant" { chance(rs.ops.cyber[0] + rs.ops.cyber[1] * w.country(a).services.cyber - wall(w, d, c, rs), rs) } else { clamp01(f64::from(w.country(a).services.intel.get(c.i()).copied().unwrap_or(0.0))) }
}
pub fn wall(w: &World, d: &GameData, c: CountryId, rs: &'static crate::rules::Rules) -> f64 { rs.ops.cyber[2] * w.country(c).services.cyber + rs.ops.cyber[3] * policy(w, d, c, "cyber_defense") }

fn know(w: &mut World, who: CountryId, of: CountryId, part: f64) { if let Some(x) = w.country_mut(who).services.intel.get_mut(of.i()) { *x += (1.0 - *x) * part as f32; } }
fn told(w: &mut World, to: CountryId, key: &str, n: f64, i: usize, other: Option<CountryId>) {
    let (t, k) = (w.ops[i].target, w.ops[i].kind.clone());
    let mut a = args! {"target" => t, "kind" => format!("#op.{k}"), "where" => place(&w.ops[i])};
    if let Some(x) = other { a.insert("actor".into(), json!(E::Country(x))); }
    secret_event(w, to, key, n, a, &[t]);
}
pub fn place(o: &Operation) -> String {
    let s = |k: &str| o.params.get(k).and_then(Value::as_str).unwrap_or_default();
    if o.kind == "implant" { format!("#hole.{}", s("sector")) } else if o.kind == "rouse" { format!("#crowd.{}", s("what")) } else if o.kind == "source" { format!("#place.{}", s("place")) } else { format!("#op.{}", o.kind) }
}

pub fn month(w: &mut World, ctx: &Ctx, i: usize) {
    let (d, rs) = (ctx.data, book(ctx.data));
    let r = rules(d);
    let (a, kind, date) = (w.ops[i].actor, w.ops[i].kind.clone(), w.date);
    let (Some(h), Some(c)) = (w.ops[i].case.hold.clone(), target_country(w, w.ops[i].target)) else { return };
    if !w.country(a).alive() || !w.country(c).alive() || a == c { w.ops[i].status = OpStatus::Aborted; return; }
    if let E::Person(p) = w.ops[i].target { if !w.person(p).active() || h.turned.is_none() && date.months_since(h.since) >= r.answer { w.ops[i].status = OpStatus::Failed; w.ops[i].case.asks = false; return; } }
    if quiet(&w.ops[i]) {
        let s = &mut w.country_mut(a).services;
        if s.points < r.upkeep { w.ops[i].status = OpStatus::Aborted; told(w, a, "people.hold_lapsed", r.news[1], i, None); return; }
        s.points -= r.upkeep;
    } else if h.monthly > 0.0 && give(w, a, c, h.monthly, GroupKind::MiddleClass, Flow::Other) <= 0.0 { w.ops[i].status = OpStatus::Aborted; told(w, a, "people.hold_lapsed", r.news[1], i, None); return; }
    let depth = if kind == "recruit" { h.depth } else { h.depth + (1.0 - h.depth) * r.settle * reach(w, d, a, c, &kind, rs) };
    if standing(&kind) { w.ops[i].progress = depth; }
    if let Some(x) = &mut w.ops[i].case.hold { x.depth = depth; }
    let mut rng = ctx.rng("people.hold", i as u64);
    let months = date.months_since(h.since);
    let due = months > 0 && months % r.dig == 0;
    if let Some(by) = h.turned {
        let counter = w.country(by).services.counter;
        know(w, by, a, r.see * counter);
        if due { intel::finding(w, a, E::Country(by), "finding.people.metric", args! {"metric" => "#metric.military", "id" => "military", "value" => 1.0}, r.lie * counter, false, rs); }
        if rng.chance(intel::trail(&rs.intel, w.country(a).services.foreign, counter) * (1.0 + mouths(r, &kind) * depth)) { w.ops[i].status = OpStatus::Aborted; told(w, a, "people.turned_seen", r.news[0], i, Some(by)); told(w, by, "people.turned_over", r.news[0], i, Some(a)); }
        return;
    }
    if kind == "implant" {
        let sector = w.ops[i].params.get("sector").and_then(Value::as_str).unwrap_or_default().to_string();
        if matches!(sector.as_str(), "government" | "military") { know(w, a, c, r.see * depth); }
        if due {
            let p = &w.country(c).politics;
            let who = match sector.as_str() { "government" => p.holder(Office::Interior), "parties" => { let l: Vec<PersonId> = p.parties.iter().filter(|q| q.dissolved.is_none()).filter_map(|q| q.leader).collect(); l.get((months / r.dig) as usize % l.len().max(1)).copied() } _ => None };
            if let Some(x) = who.filter(|x| w.people.get(x.i()).is_some_and(|x| x.active())) { intel::dig(w, a, x, &mut rng, rs); crate::files::note(w, ctx.data, a, x, None); }
        }
    }
    if kind == "source" { told_by_source(w, ctx, i, a, c, depth); }
    if !rng.chance(found(w, d, a, c, &kind, depth)) { return; }
    if kind != "implant" { uncover(w, ctx, i, c); return; }
    w.ops[i].status = OpStatus::Failed;
    w.ops[i].case.noticed = Some(date);
    told(w, a, "people.access_lost", r.news[1], i, None);
    told(w, c, "people.access_found", r.news[0], i, None);
    if let Some(k) = crate::ops::kind(&kind, rs) { if rng.chance(traced(w, a, c, k, false, rs)) { trace_later(w, ctx, i, rng.f()); } }
}
fn told_by_source(w: &mut World, ctx: &Ctx, i: usize, a: CountryId, c: CountryId, depth: f64) {
    let d = ctx.data;
    let eye = depth * station::at(w, d, a, c);
    if station::of(&w.ops[i]) != "service" { know(w, a, c, rules(d).see * eye); return; }
    let odds = station::rules(d).desk * eye;
    for n in 0..w.ops.len() {
        let o = &w.ops[n];
        let theirs = o.actor == c && !o.detected_by.contains(&a) && target_country(w, o.target) == Some(a) && (going(o) || o.case.due.is_some());
        let fed = o.actor == a && going(o) && o.case.hold.as_ref().is_some_and(|h| h.turned == Some(c));
        if !theirs && !fed || !ctx.rng("people.mole", (i as u64) << 32 | n as u64).chance(odds) { continue; }
        if theirs { uncover(w, ctx, n, a); } else { w.ops[n].status = OpStatus::Aborted; told(w, a, "people.turned_seen", rules(d).news[0], n, Some(c)); }
    }
}
fn mouths(r: &Rules, kind: &str) -> f64 { if kind == "rouse" { r.mouths } else { 0.0 } }
fn name(w: &mut World, ctx: &Ctx, i: usize, c: CountryId) { if ctx.rng("people.named", i as u64).chance(rules(ctx.data).others) { expose(w, ctx, i, "researchers"); } else { uncover(w, ctx, i, c); } }
pub fn trace_later(w: &mut World, ctx: &Ctx, i: usize, q: f64) {
    let wait = at(&rules(ctx.data).lag, q).round() as i32;
    if wait > 0 { w.ops[i].case.due = Some(w.date.plus(wait)); } else if let Some(c) = target_country(w, w.ops[i].target) { name(w, ctx, i, c); }
}
pub fn named(w: &mut World, ctx: &Ctx) {
    for i in 0..w.ops.len() {
        if w.ops[i].case.due.is_none_or(|t| t > w.date) { continue; }
        w.ops[i].case.due = None;
        if let Some(c) = target_country(w, w.ops[i].target).filter(|c| w.country(*c).alive()) { name(w, ctx, i, c); }
    }
}

pub fn met(w: &mut World, ctx: &Ctx, i: usize, by: CountryId, loud: bool, route: &str) {
    if w.ops[i].published.is_some() || w.ops[i].case.hold.as_ref().is_some_and(|h| h.turned.is_some()) { return; }
    if w.country(by).played() { w.ops[i].case.asks = true; w.ops[i].case.noticed = Some(w.date); return; }
    let o = &w.ops[i];
    let able = w.country(by).services.counter > w.country(o.actor).services.foreign;
    if going(o) && o.case.hold.is_some() && able { turn(w, ctx.data, i, by); } else if loud { expose(w, ctx, i, route); } else if going(o) { close(w, ctx.data, i, by); }
}
fn turn(w: &mut World, d: &GameData, i: usize, by: CountryId) {
    if let Some(h) = &mut w.ops[i].case.hold { h.turned = Some(by); }
    w.ops[i].case.asks = false;
    let a = w.ops[i].actor;
    told(w, by, "people.op_turned", rules(d).news[0], i, Some(a));
}
fn close(w: &mut World, d: &GameData, i: usize, by: CountryId) {
    let (r, a) = (rules(d), w.ops[i].actor);
    w.ops[i].status = OpStatus::Aborted;
    w.ops[i].case.asks = false;
    know(w, by, a, r.see);
    told(w, by, "people.op_closed", r.news[1], i, Some(a));
    told(w, a, "people.op_broken", r.news[0], i, None);
}
pub fn sent_home(w: &mut World, d: &GameData, host: CountryId, of: CountryId, all: bool) {
    let left = if all { 0.0 } else { 1.0 - rules(d).home };
    if let Some(x) = w.country_mut(of).services.intel.get_mut(host.i()) { *x *= left as f32; }
    station::leave(w, d, host, of, rules(d).home, all);
    for o in w.ops.iter_mut().filter(|o| o.actor == of && o.target == E::Country(host) && o.kind == "rouse" && matches!(o.status, OpStatus::Running)) { if let Some(h) = &mut o.case.hold { h.depth *= left; o.progress = h.depth; } }
}

fn case(w: &World, me: CountryId, cmd: &Command) -> Result<usize, String> {
    let i = cmd.num("op")? as usize;
    w.ops.get(i).filter(|o| o.actor != me && o.detected_by.contains(&me) && target_country(w, o.target) == Some(me)).map(|_| i).ok_or_else(|| "we know of no such operation against us".into())
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let (me, r) = (cmd.actor, rules(ctx.data));
    let mut out = Preview::default();
    if matches!(cmd.action.as_str(), "people.protect" | "people.unprotect") {
        let what = cmd.entity("what")?;
        let ours = match what { E::Person(p) => w.people.get(p.i()).is_some_and(|p| p.country == me && p.active()), E::Party(c, n) => c == me && w.country(me).politics.parties.get(n as usize).is_some_and(|q| q.dissolved.is_none()), E::Region(x) => w.region_loc.get(x.i()).is_some_and(|x| x.0 == me), E::Country(c) => c == me, _ => false };
        if !ours { return Err("our services protect only what is ours".into()); }
        if cmd.action == "people.unprotect" { return if guarded(w, me, what) { Ok(out) } else { Err("nobody is protecting this".into()) }; }
        if guarded(w, me, what) { return Err("this is already under protection".into()); }
        out.cost.covert = r.protect;
        return Ok(out);
    }
    let o = &w.ops[case(w, me, cmd)?];
    let turned = o.case.hold.as_ref().is_some_and(|h| h.turned.is_some());
    match cmd.action.strip_prefix("people.").unwrap_or_default() {
        "unmask" => { if o.published.is_some() { return Err("the world knows about it already".into()); } out.warnings.push("warn.people.unmask".into()); }
        "close" => if !going(o) { return Err("this operation is over".into()); },
        "play_back" => {
            if !going(o) || o.case.hold.is_none() { return Err("only an operation that is still going on can be played back".into()); }
            if turned { return Err("we are already playing it back".into()); }
            out.success = Some(clamp01(1.0 - intel::trail(&book(ctx.data).intel, w.country(me).services.intel.get(o.actor.i()).copied().unwrap_or(0.0) as f64, w.country(me).services.counter) * (1.0 + mouths(r, &o.kind))));
        }
        _ => {}
    }
    Ok(out)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let (me, r) = (cmd.actor, rules(ctx.data));
    preview(w, ctx, cmd)?;
    let id = cmd.action.strip_prefix("people.").unwrap_or_default().to_string();
    let args = if id.ends_with("protect") { args! {"target" => cmd.entity("what")?} } else { let o = &w.ops[case(w, me, cmd)?]; args! {"target" => o.target, "kind" => format!("#op.{}", o.kind), "actor" => E::Country(o.actor)} };
    match id.as_str() {
        "protect" | "unprotect" => {
            let (what, until) = (cmd.entity("what")?, w.date.plus(r.cover_months));
            let g = &mut w.country_mut(me).services.guarded;
            g.retain(|x| x.0 != what);
            if id == "protect" { g.push((what, until)); }
        }
        k => {
            let i = case(w, me, cmd)?;
            w.ops[i].case.asks = false;
            match k { "unmask" => expose(w, ctx, i, "caught"), "close" => close(w, ctx.data, i, me), "play_back" => turn(w, ctx.data, i, me), _ => {} }
        }
    }
    let cause = w.cause(Some(me), &format!("cause.people.{id}"), args.clone(), id != "unmask");
    Ok(Outcome { args, ..Outcome::ok(&format!("result.people.{id}"), cause) })
}

fn cases(w: &World, me: CountryId) -> impl Iterator<Item = (usize, &Operation)> { w.ops.iter().enumerate().filter(move |(_, o)| o.actor != me && target_country(w, o.target) == Some(me) && (o.detected_by.contains(&me) || o.kind == "implant" && o.case.noticed.is_some())) }
pub fn calls(w: &World, d: &GameData, me: CountryId) -> Vec<Call> {
    let r = rules(d);
    cases(w, me).filter(|(_, o)| o.case.asks && o.published.is_none() && o.case.noticed.is_some_and(|t| w.date.months_since(t) < r.answer)).map(|(i, o)| {
        let made = o.case.noticed.unwrap_or(w.date);
        let to = |id: &str, k: &str| Answer::new(id, k, &format!("people.{id}"), json!({"op": i}));
        let known = args! {"actor" => E::Country(o.actor), "n" => w.date.months_since(o.started).max(0), "score" => w.diplomacy.score(me, o.actor).round()};
        let mut c = Call::new(format!("spies:{i}"), "foreign", if o.kind == "recruit" && going(o) && o.case.hold.is_some() { "call.spies_double" } else if going(o) { "call.spies_live" } else { "call.spies_past" }, args! {"actor" => E::Country(o.actor), "kind" => format!("#op.{}", o.kind), "target" => o.target}, made, made.plus(r.answer)).from(E::Country(o.actor), None).reply(to("leave_be", "reply.leave_be")).now(if going(o) { "call.why.spies_live" } else { "call.why.spies_past" }, known.clone()).stake("call.stake.spies", known).see("intel", json!({"tab": "defence"}));
        if going(o) { c = c.reply(to("close", "reply.close_quietly")); if o.case.hold.is_some() { c = c.reply(to("play_back", "reply.play_back")); } }
        c.reply(to("unmask", "reply.unmask")).lapses("lapse.spies")
    }).collect()
}
pub fn exposed<'a>(w: &'a World, me: CountryId, d: &GameData) -> Vec<(E, &'a Operation)> {
    let r = rules(d);
    cases(w, me).filter(|(_, o)| o.detected_by.contains(&me) && o.case.noticed.is_some_and(|t| w.date.months_since(t) < r.answer)).map(|(_, o)| (match o.target { E::Country(_) if !matches!(o.kind.as_str(), "disinformation" | "rouse" | "implant" | "source") => None, t => Some(t) }, o)).filter_map(|(t, o)| t.map(|t| (t, o))).filter(|(t, _)| matches!(t, E::Person(_) | E::Party(..) | E::Region(_) | E::Country(_)) && !guarded(w, me, *t)).collect()
}

pub fn view(w: &World, d: &GameData, me: CountryId, lang: &str) -> Value {
    let (r, rs) = (rules(d), book(d));
    let rule = &rs.ops;
    let words = |k: String| d.text(lang, k.trim_start_matches('#')).to_string();
    let fresh = |t: Option<Date>| t.is_some_and(|t| w.date.months_since(t) < r.report);
    let mut list: Vec<(usize, &Operation)> = cases(w, me).filter(|(_, o)| fresh(o.case.noticed) || going(o)).collect();
    list.sort_by_key(|(i, o)| (std::cmp::Reverse(o.case.noticed.unwrap_or(o.started)), *i));
    let (mut by, mut kinds) = (BTreeMap::<CountryId, usize>::new(), BTreeMap::<&str, usize>::new());
    let mut unknown = 0;
    for (_, o) in &list { if o.detected_by.contains(&me) { *by.entry(o.actor).or_default() += 1; } else { unknown += 1; } *kinds.entry(o.kind.as_str()).or_default() += 1; }
    let full: Vec<&Country> = w.countries.iter().filter(|c| c.alive() && c.full() && c.id != me).collect();
    let usual = full.iter().map(|c| c.services.foreign).sum::<f64>() / full.len().max(1) as f64;
    let s = &w.country(me).services;
    let sight = chance(rule.trace[0] * s.counter + rule.trace[1] * s.cyber - rule.trace[4] * usual - rule.trace_gap, rs);
    let own: Vec<&Operation> = w.ops.iter().filter(|o| o.actor == me && target_country(w, o.target).is_some_and(|t| t != me) && w.date.months_since(o.started) < r.report).collect();
    let n = |f: &dyn Fn(&&&Operation) -> bool| own.iter().filter(f).count();
    let mut by: Vec<(CountryId, usize)> = by.into_iter().collect();
    by.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut kinds: Vec<(&str, usize)> = kinds.into_iter().collect();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let case = |i: usize, o: &Operation| { let known = o.detected_by.contains(&me); let hold = going(o) && o.case.hold.is_some(); let turned = o.case.hold.as_ref().is_some_and(|h| h.turned == Some(me)) && going(o); json!({
        "op": i, "actor": known.then_some(o.actor), "actor_name": known.then(|| w.name(d, E::Country(o.actor), lang)), "text": words(format!("op.{}", o.kind)), "place": standing(&o.kind).then(|| words(place(o))), "target": o.target, "target_name": w.name(d, o.target, lang),
        "since": o.case.noticed, "live": known && going(o), "published": o.published, "turned": turned, "asks": o.case.asks,
        "can": if !known { vec![] } else { [("unmask", o.published.is_none()), ("close", going(o)), ("play_back", hold && o.case.hold.as_ref().is_some_and(|h| h.turned.is_none()))].into_iter().filter(|x| x.1).map(|x| x.0).collect::<Vec<_>>() },
    }) };
    let mut files: Vec<Value> = vec![];
    let mut of: BTreeMap<PersonId, usize> = BTreeMap::new();
    for (i, o) in &list {
        let mut x = case(*i, o);
        let E::Person(p) = o.target else { files.push(x); continue };
        if let Some(n) = of.get(&p) { if let Some(l) = files[*n]["more"].as_array_mut() { l.push(x); } continue; }
        let double = list.iter().any(|(_, y)| y.target == o.target && going(y) && y.case.hold.as_ref().is_some_and(|h| h.turned == Some(me)));
        let agent = intel::spies(w, me).any(|s| s.0 == p);
        let spoke = list.iter().any(|(_, y)| y.target == o.target && offer(y) && y.status == OpStatus::Failed);
        x["stands"] = json!(if double { Some("double") } else if agent { Some("agent") } else if spoke { Some("loyal") } else { None });
        x["more"] = json!([]);
        of.insert(p, files.len());
        files.push(x);
    }
    json!({
        "months": r.report, "sight": sight, "unknown": unknown,
        "by": by.iter().map(|(c, n)| json!({"country": c, "name": w.name(d, E::Country(*c), lang), "count": n})).collect::<Vec<_>>(),
        "kinds": kinds.iter().map(|(k, n)| json!({"kind": k, "name": words(format!("op.{k}")), "count": n})).collect::<Vec<_>>(),
        "found": list.len(), "cases": files,
        "guarded": s.guarded.iter().map(|(e, t)| json!({"id": e, "name": w.name(d, *e, lang), "until": t, "vote": *e == E::Country(me)})).collect::<Vec<_>>(),
        "holds": w.ops.iter().enumerate().filter(|(_, o)| o.actor == me && live(o) && standing(&o.kind)).filter_map(|(i, o)| o.case.hold.as_ref().map(|h| (i, o, h))).map(|(i, o, h)| json!({"op": i, "kind": o.kind, "text": words(format!("op.{}", o.kind)), "place": words(place(o)), "sector": o.params.get("sector"), "target": o.target, "target_name": w.name(d, o.target, lang), "since": h.since, "depth": h.depth, "usd": h.monthly / w.country(me).econ.m.fx.max(1e-6), "points": if quiet(o) { r.upkeep } else { 0.0 }})).collect::<Vec<_>>(),
        "own": {"ordered": own.len(), "won": n(&|o| o.status == OpStatus::Succeeded || o.case.hold.is_some() && live(o)), "failed": n(&|o| o.status == OpStatus::Failed), "dropped": n(&|o| o.status == OpStatus::Aborted), "known": n(&|o| o.published.is_some())},
    })
}
