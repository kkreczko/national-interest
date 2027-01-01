pub mod acts;
pub mod view;
pub mod poll;

use crate::{diplomacy::*, orgs, power::*, war};
use ni_core::prelude::*;
use std::collections::BTreeSet;

pub fn name(r: RegionId) -> EntityRef { EntityRef::Region(r) }
pub fn known<'a>(d: &'a GameData, r: RegionId) -> Option<&'a DormantDef> { let id = &d.regions[r.i()].id; d.dormant.iter().find(|x| !x.reserve && x.regions.contains(id)) }
pub fn queue(w: &mut World, mut h: Handover) -> u32 {
    let busy: Vec<RegionId> = h.regions.iter().copied().filter(|r| w.territory.moving(*r)).collect();
    h.regions.retain(|r| !busy.contains(r));
    if h.regions.is_empty() { return 0; }
    h.id = w.territory.id();
    if h.due < w.date { h.due = w.date; }
    let id = h.id;
    w.territory.queue.push(h);
    id
}
fn landlord(w: &World, r: RegionId) -> CountryId { w.owner(r) }

pub fn ceded(w: &mut World, regions: Vec<RegionId>, to: CountryId, cause: CauseId) {
    let mut left = regions;
    while let Some(r) = left.first().copied() {
        let from = landlord(w, r);
        let (mine, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|x| landlord(w, *x) == from);
        left = rest;
        if from == to { continue; }
        let back = mine.iter().all(|r| w.territory.claim(to, *r) > 0.6);
        queue(w, Handover { kind: if back { Passing::Restitution } else { Passing::Cession }, basis: Basis::Treaty, from, to: Some(to), regions: mine, by: Some(to), cause, ..Default::default() });
    }
}
pub fn held(w: &World, by: &[CountryId], of: &[CountryId]) -> Vec<RegionId> {
    of.iter().flat_map(|c| &w.country(*c).regions).filter(|r| r.occupied_by.is_some_and(|o| by.contains(&o))).map(|r| r.id).collect()
}
pub fn spoils(w: &World, by: &[CountryId], of: &[CountryId]) -> Vec<RegionId> { held(w, by, of).into_iter().filter(|r| w.country(w.owner(*r)).capital != *r).collect() }

fn trouble(w: &World, d: &GameData, c: CountryId) -> f64 {
    let x = w.country(c);
    let all = x.population().max(1e-9);
    x.regions.iter().filter_map(|r| known(d, r.id).map(|k| k.drive * (r.pop.total() / all).sqrt())).fold(0.0, f64::max).min(1.0)
}
pub struct Case { pub holder: CountryId, pub loser: CountryId, pub basis: Basis, pub support: f64, pub parent: bool, pub state: bool }
pub fn view(w: &World, d: &GameData, by: CountryId, k: &Case, with: f64) -> Vec<(&'static str, f64)> {
    let dip = &w.diplomacy;
    let c = w.country(by);
    let free = c.politics.regime.democratic();
    let mut v = vec![("why.lawful", match k.basis { Basis::Consent => 1.2, Basis::Treaty => 0.9, Basis::Plebiscite => 0.7, Basis::Declaration => -0.35, Basis::Conquest => -0.75 })];
    v.push(("why.former_owner", if k.parent { 0.7 } else { -0.2 }));
    let old = if w.country(k.loser).alive() { dip.score(by, k.loser) } else { 0.0 };
    v.push(("why.relations", (dip.score(by, k.holder) - old) / 130.0));
    v.push(("why.ally", if allied(w, by, k.holder) { 0.45 } else { 0.0 } - if w.country(k.loser).alive() && allied(w, by, k.loser) { 0.5 } else { 0.0 }));
    if !k.basis.lawful() { v.push(("why.own_regions", -0.7 * trouble(w, d, by))); }
    if k.state { v.push(("why.peoples_will", (k.support - 0.5) * if free { 0.9 } else { 0.35 })); }
    if !k.state && !k.basis.lawful() { v.push(("why.threat", -0.4 * dip.threat(by, k.holder))); }
    v.push(("why.others_joined", 0.7 * with - 0.1));
    if w.warfare.puppets.iter().any(|p| p.country == by && p.master == k.holder) { v.push(("why.master", 1.5)); }
    v.retain(|x| x.1.abs() > 0.005);
    v
}
fn heft(w: &World, list: &[CountryId]) -> f64 {
    let g = |c: CountryId| (w.country(c).econ.m.gdp / w.country(c).econ.m.fx.max(1e-9)).max(0.0).sqrt();
    list.iter().map(|c| g(*c)).sum::<f64>() / w.country_ids().map(g).sum::<f64>().max(1e-9)
}
fn case(w: &World, x: &LandContest) -> Case { Case { holder: x.holder, loser: x.loser, basis: x.basis, support: w.territory.polls.iter().rev().find(|p| p.held && x.regions.contains(&p.region)).map_or(0.4, |p| p.yes), parent: x.accepted.contains(&x.loser), state: w.territory.states.iter().any(|s| s.country == x.holder && s.since == x.since) } }
fn judge(w: &World, d: &GameData, k: &Case, done: &[CountryId], bar: f64) -> Vec<CountryId> {
    let with = heft(w, done);
    w.country_ids().filter(|c| *c != k.holder && *c != k.loser && !done.contains(c) && !answers_himself(w, *c)).filter(|c| sum(&view(w, d, *c, k, with)) > bar).collect()
}

fn soften(w: &mut World, ctx: &Ctx, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let d = &ctx.data.countries[b.i()];
    let goals = goals(w.country(b), d);
    w.country_mut(b).ai.goals = goals;
    let (score, trust) = match ch.basis { Basis::Consent => (25.0, 0.6), Basis::Plebiscite => (5.0, 0.5), Basis::Treaty => (-10.0, 0.4), Basis::Declaration => (-60.0, 0.15), Basis::Conquest => (-70.0, 0.1) };
    if !ch.ended { let r = w.diplomacy.rel_mut(a, b); (r.score, r.base, r.trust) = (score, score, [trust; 2]); }
    if let Some(s) = ch.by.filter(|s| *s != a && *s != b) { let r = w.diplomacy.rel_mut(s, b); (r.score, r.base) = (r.score.max(55.0), r.base.max(50.0)); }
    if ch.basis == Basis::Consent && !ch.ended { if crate::blocs::trades_alone(w, a, b) { sign(w, a, b, TreatyKind::FreeTrade, false, None); } sign(w, a, b, TreatyKind::NonAggression, false, Some(120)); }
}

pub fn retire(w: &mut World, ch: &Change) {
    let (a, to) = (ch.from, ch.to);
    let today = w.date;
    w.country_mut(a).blocs.clear();
    let d = &mut w.diplomacy;
    for t in &mut d.treaties { t.members.retain(|m| *m != a); }
    d.treaties.retain(|t| t.members.len() > 1);
    d.offers.retain(|o| o.from != a && o.to != a);
    d.threats.retain(|t| t.from != a && t.to != a);
    d.sanctions.retain(|s| s.by != a && s.on != a);
    d.accessions.retain(|x| x.country != a);
    d.stands.retain(|x| x.country != a);
    d.vows.retain(|x| x.from != a && x.about != a);
    d.broken.retain(|x| x.0 != a && x.1 != a);
    for f in &mut d.founded { f.invited.retain(|x| *x != a); }
    for i in 0..w.wars.len() {
        if w.wars[i].until.is_some() || !(w.wars[i].attackers.contains(&a) || w.wars[i].defenders.contains(&a)) { continue; }
        let united = ch.kind == Passing::Union && !w.wars[i].attackers.contains(&to) && !w.wars[i].defenders.contains(&to);
        let x = &mut w.wars[i];
        for v in [&mut x.attackers, &mut x.defenders] { if united { for m in v.iter_mut() { if *m == a { *m = to; } } } else { v.retain(|m| *m != a); } }
        if x.attackers.is_empty() || x.defenders.is_empty() {
            if x.attackers.is_empty() { x.attackers.push(a); }
            if x.defenders.is_empty() { x.defenders.push(a); }
            x.until = Some(today);
            x.outcome = Some("dissolved".into());
            x.front.clear();
            war::cease(w, i, false);
        }
    }
    let iso = w.country(a).iso3.clone();
    for c in &mut w.countries { c.measures.retain(|m| !matches!(&m.op, LawOp::Embargo { country, .. } | LawOp::Border { country: Some(country), .. } if *country == iso)); c.ai.posture.remove(&a); }
    let o = &mut w.orgs;
    for (k, b) in &mut o.bodies { if b.standing[a.i()] == orgs_member() { b.standing[a.i()] = Default::default(); if ch.kind == Passing::Union && k != "court" { b.standing[to.i()] = orgs_member(); } } }
    for p in &mut o.permanent { if *p == a { *p = to; } }
    let mut seen = BTreeSet::new();
    o.permanent.retain(|p| seen.insert(*p));
    o.seats.retain(|s| s.country != a);
    o.accepted.retain(|x| *x != a);
    for x in o.drafts.iter_mut().filter(|x| x.closed.is_none()) { if x.target == a || x.sponsor == Some(a) { x.closed = Some(today); x.stage = ni_core::model::orgs::Stage::Withdrawn; } x.ballots.retain(|b| b.country != a); }
    for r in &mut o.regimes { if r.target == a && r.ended.is_none() { r.ended = Some(today); } r.evaders.retain(|e| e.country != a); }
    o.mandates.retain(|m| m.target != a);
    for m in &mut o.missions { m.troops.retain(|t| t.0 != a); if m.host == a && m.ended.is_none() { m.ended = Some(today); m.fate = "dissolved".into(); } }
    for p in &mut o.programmes { if p.country == a { p.country = to; } }
    for l in &mut o.loans { if l.country == a { l.country = to; } }
    for x in &mut o.disputes { if (x.from == a || x.to == a) && matches!(x.state, ni_core::model::orgs::Dispute::Heard) { x.state = ni_core::model::orgs::Dispute::Dismissed; } }
    o.agenda.retain(|x| x.target != a && x.victim != Some(a));
    w.territory.claims.retain(|c| c.by != a || ch.basis == Basis::Conquest);
    w.territory.queue.retain(|h| h.from != a && h.to != Some(a));
    if ch.basis == Basis::Conquest && !ch.founded {
        let boss = w.country(a).politics.government.leader;
        let alive = w.people.get(boss.i()).is_some_and(|p| p.country == a && p.status == LifeStatus::Exiled);
        let friends: Vec<CountryId> = w.country_ids().filter(|c| *c != to && w.diplomacy.score(*c, a) - w.diplomacy.score(*c, to) > 25.0).collect();
        let host = friends.iter().copied().filter(|c| w.country(*c).politics.regime.democratic()).max_by(|x, y| w.diplomacy.score(*x, a).total_cmp(&w.diplomacy.score(*y, a)).then(y.cmp(x)));
        if alive && !friends.is_empty() { w.territory.exiles.push(Exile { country: a, since: today, by: to, home: host, leader: boss, recognised: friends, ended: None }); }
    }
}
fn orgs_member() -> ni_core::model::orgs::Standing { ni_core::model::orgs::Standing::Member }

fn claims(w: &mut World, ch: &Change) {
    let today = w.date;
    let gone: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    w.territory.claims.retain(|c| !(c.by == ch.to && gone.contains(&c.region)));
    let weight = match ch.basis { Basis::Conquest => 0.95, Basis::Declaration => 0.75, Basis::Treaty if ch.price > 0.0 => 0.1, Basis::Treaty => 0.45, Basis::Plebiscite => 0.15, Basis::Consent => 0.05 };
    if ch.ended && ch.basis != Basis::Conquest || ch.kind == Passing::Restitution { return; }
    for r in gone { if w.territory.claim(ch.from, r) < weight { w.territory.claims.retain(|c| !(c.by == ch.from && c.region == r)); w.territory.claims.push(Claim { region: r, by: ch.from, weight, since: today, key: "lost_land".into(), cause: Some(ch.cause) }); } }
}

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let d = ctx.data;
    let today = w.date;
    let gone: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    if ch.founded { soften(w, ctx, ch); }
    claims(w, ch);
    for r in &gone { w.territory.rule.remove(r); }
    for x in &mut w.territory.crises { if x.ended.is_none() && x.regions.iter().any(|r| gone.contains(r)) { x.ended = Some(today); x.outcome = if ch.founded { "independent".into() } else { "transferred".into() }; } }
    for p in w.territory.polls.iter_mut().filter(|p| !p.held && gone.contains(&p.region)) { p.held = true; }
    for x in w.territory.contests.iter_mut().filter(|x| x.settled.is_none()) {
        x.regions.retain(|r| !gone.contains(r));
        if x.regions.is_empty() { x.settled = Some(today); }
    }
    let base = Case { holder: b, loser: a, basis: ch.basis, support: ch.support, parent: ch.basis.lawful(), state: ch.founded };
    let mut yes = judge(w, d, &base, &[], 0.0);
    yes.push(b);
    if let Some(s) = ch.by.filter(|s| *s != a && !yes.contains(s)) { yes.push(s); }
    if ch.basis.lawful() && !ch.ended { yes.push(a); }
    yes.sort_unstable();
    if ch.founded && let Some(s) = w.territory.states.iter_mut().rev().find(|s| s.country == b) { s.recognised = yes.clone(); }
    if !ch.basis.lawful() {
        let id = w.territory.id();
        w.territory.contests.push(LandContest { id, holder: b, loser: a, regions: gone.clone(), since: today, kind: ch.kind, basis: ch.basis, accepted: yes.clone(), cause: ch.cause, ..Default::default() });
        let weight = (0.4 + 2.5 * ch.people.sqrt()).min(1.6);
        for c in w.country_ids().collect::<Vec<_>>() {
            if c == a || c == b { continue; }
            if yes.contains(&c) { if !ch.ended { shift(w, a, c, -14.0 * weight, 0.6); } continue; }
            let near = if ch.basis == Basis::Conquest { 9.0 + 0.16 * w.diplomacy.score(c, a).max(0.0) + if w.country(c).politics.regime.democratic() { 6.0 } else { 0.0 } } else { 4.0 + 0.08 * w.diplomacy.score(c, a).max(0.0) };
            shift(w, c, b, -near * weight, 0.6);
        }
        if ch.basis == Basis::Conquest { orgs::isolate(w, b, 0.12 + 0.15 * weight); if !ch.ended { shift(w, a, b, -40.0, 0.9); } }
    }
    if ch.ended { retire(w, ch); }
    let main = ch.moved.iter().max_by(|x, y| w.region(x.region).pop.total().total_cmp(&w.region(y.region).pop.total()).then(y.region.cmp(&x.region))).map_or(w.country(b).capital, |m| m.region);
    let key = if ch.founded { "territory.independent" } else if ch.ended && ch.kind == Passing::Union { "territory.united" } else if ch.ended { "territory.absorbed" } else { match ch.kind { Passing::Annexation => "territory.annexed", Passing::Restitution => "territory.returned", Passing::Sale => "territory.sold", _ => "territory.ceded" } };
    w.emit(Event::new(key, (72.0 + 60.0 * ch.people.sqrt()).min(97.0)).country(b).country(a).region(main).cause(ch.cause).args(args! {"from" => cref(a), "to" => cref(b), "region" => name(main), "count" => gone.len(), "recognised" => yes.len(), "basis" => format!("#basis.{}", ch.basis.id())}));
}

pub const TURN: f64 = 0.35;
pub fn standing(w: &mut World, ctx: &Ctx) {
    let Some(Value::Object(list)) = ctx.data.extra("nations/recognition.json") else { return };
    let date = |v: &Value| v.as_str().and_then(|s| s.split_once('-')).and_then(|(y, m)| Some(Date::new(y.parse().ok()?, m.parse().ok()?)));
    for (iso, x) in &list {
        let (Some(me), Some(parent)) = (ctx.data.find_country(iso), x["parent"].as_str().and_then(|p| ctx.data.find_country(p))) else { continue };
        if !w.country(me).alive() || !w.country(parent).alive() || w.territory.statehood(me).is_some() { continue; }
        let since = date(&x["since"]).unwrap_or(w.date);
        let basis = x["basis"].as_str().and_then(Basis::parse).unwrap_or(Basis::Declaration);
        let known = |v: &Value| v.as_array().is_some_and(|spans| spans.iter().any(|s| date(&s[0]).is_some_and(|a| a <= w.date) && date(&s[1]).is_none_or(|b| b > w.date)));
        let mut yes: Vec<CountryId> = x["states"].as_object().into_iter().flatten().filter(|(_, v)| known(v)).filter_map(|(k, _)| ctx.data.find_country(k)).filter(|c| w.country(*c).alive()).collect();
        yes.sort_unstable();
        let regions: Vec<RegionId> = w.country(me).regions.iter().map(|r| r.id).collect();
        let cause = w.cause(None, "cause.history", args! {}, false);
        let weight = x["claim"].as_f64().unwrap_or(0.7);
        for r in &regions { w.territory.claims.push(Claim { region: *r, by: parent, weight, since, key: "stated".into(), cause: Some(cause) }); }
        let mut seen = yes.clone();
        seen.push(me);
        seen.sort_unstable();
        w.territory.states.push(Statehood { country: me, parent, since, basis, def: ctx.data.countries[me.i()].clone(), recognised: seen, ended: None, cause });
        let id = w.territory.id();
        w.territory.contests.push(LandContest { id, holder: me, loser: parent, regions, since, kind: Passing::Secession, basis, accepted: yes.clone(), breaks: x["breaks"].as_bool().unwrap_or(false), cause, ..Default::default() });
        let k = case(w, w.territory.contests.last().unwrap());
        let with = heft(w, &yes);
        let stance = w.country_ids().filter(|c| *c != me && *c != parent).map(|c| (c, sum(&view(w, ctx.data, c, &k, with)))).collect();
        w.territory.contests.last_mut().unwrap().stance = stance;
    }
}
pub fn price(w: &World, d: &GameData, f: &crate::menace::Field, x: &LandContest, c: CountryId) -> f64 {
    let from = x.loser;
    if !w.country(from).alive() { return 0.0; }
    let ties = if x.breaks && !crate::pacts::broken(w, from, c) { harm(w, d, &f.near, from, c, "break_relations") } else { 0.0 };
    let threat = |to: CountryId, demand: &str, means: &str, params: Value| Threat { id: 0, from, to, demand: demand.into(), action: means.into(), params, made: w.date, deadline: w.date, nuclear: false, believed: 0.0, resolved: false, shown: 0.0, raised: false, why: vec![], defied: false };
    let weight = |t: Threat| trusted(w, d, f, &t) * harm(w, d, &f.near, from, t.to, &t.action);
    let own = ["sanctions", "war"].into_iter().map(|m| weight(threat(c, "drop_recognition", m, json!({})))).fold(0.0, f64::max);
    let care = (w.diplomacy.score(c, x.holder) / 100.0).clamp(0.0, 1.0);
    let theirs = x.regions.iter().map(|r| weight(threat(x.holder, "cede_region", "war", json!({"region": name(*r)})))).fold(0.0, f64::max);
    ties + own + care * theirs
}
pub fn recogniser(w: &World, me: CountryId, x: CountryId, settled: bool) -> bool { w.territory.contests.iter().any(|k| k.settled.is_none() && k.loser == me && k.accepted.contains(&x) && (settled || k.turned.contains(&x))) }
pub fn lost_claim(w: &World, me: CountryId, x: CountryId) -> f64 {
    let land = w.territory.contests.iter().filter(|k| k.settled.is_none() && k.loser == me && k.accepted.contains(&x)).flat_map(|k| &k.regions).map(|r| w.territory.claim(me, *r)).fold(0.0, f64::max);
    land * (crate::barter::gdp(w, x) / crate::barter::gdp(w, me)).sqrt().min(1.0)
}
pub fn unrecognise(w: &mut World, by: CountryId, of: CountryId) { for i in 0..w.territory.contests.len() { let k = &w.territory.contests[i]; if k.settled.is_none() && k.loser == of && k.accepted.contains(&by) { revoke(w, i, by); } } }
fn recognition(w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let today = w.date;
    for i in 0..w.territory.contests.len() {
        let x = w.territory.contests[i].clone();
        if x.settled.is_some() { continue; }
        if !w.country(x.holder).alive() || x.regions.is_empty() || x.accepted.contains(&x.loser) { w.territory.contests[i].settled = Some(today); continue; }
        if (today.0 + x.id as i32) % 3 != 0 { continue; }
        let age = today.months_since(x.since) as f64;
        let mut k = case(w, &x);
        if !x.stance.is_empty() {
            let with = heft(w, &x.accepted);
            let mut new: Vec<(CountryId, f64)> = x.stance.iter().filter(|(c, _)| w.country(**c).alive() && !x.accepted.contains(c) && !answers_himself(w, **c)).map(|(c, was)| (*c, sum(&view(w, d, *c, &k, with)) - was - TURN)).filter(|p| p.1 > 0.0).collect();
            if !new.is_empty() { let f = crate::menace::Field::new(w, d); new.retain(|(c, more)| *more > price(w, d, &f, &x, *c)); }
            for (c, _) in new { accept_land(w, i, c, x.cause); }
            let gone: Vec<CountryId> = x.stance.iter().filter(|(c, was)| x.accepted.contains(c) && !answers_himself(w, **c) && sum(&view(w, d, **c, &k, with)) < **was - TURN).map(|p| *p.0).collect();
            for c in gone { revoke(w, i, c); }
            continue;
        }
        k.support += (age / 240.0).min(0.5);
        let new = judge(w, d, &k, &x.accepted, 0.12 - (age / 360.0).min(0.3));
        for c in new { accept_land(w, i, c, x.cause); }
    }
    for i in 0..w.territory.states.len() {
        let s = &w.territory.states[i];
        if s.ended.is_some() || !s.basis.lawful() { continue; }
        let missing: Vec<CountryId> = w.country_ids().filter(|c| !s.recognised.contains(c)).collect();
        if missing.is_empty() || today.months_since(s.since) < 2 { continue; }
        w.territory.states[i].recognised.extend(missing);
        w.territory.states[i].recognised.sort_unstable();
    }
    for i in 0..w.territory.states.len() {
        let s = w.territory.states[i].clone();
        if s.ended.is_some() || !w.country(s.country).alive() || w.orgs.member("un", s.country) || today.months_since(s.since) < 3 { continue; }
        let opposed = w.orgs.permanent.iter().filter(|p| w.country(**p).alive() && !s.recognised.contains(p)).count();
        if opposed > 0 || heft(w, &s.recognised) < 0.6 { continue; }
        for k in ["un", "atom", "fund", "trade"] { if let Some(b) = w.orgs.bodies.get_mut(k) { b.standing[s.country.i()] = orgs_member(); } }
        w.emit(Event::new("territory.admitted", 60.0).country(s.country).cause(s.cause).args(args! {"country" => cref(s.country)}));
    }
}
pub fn accept_land(w: &mut World, i: usize, c: CountryId, cause: CauseId) {
    let x = w.territory.contests[i].clone();
    if x.accepted.contains(&c) { return; }
    let today = w.date;
    w.territory.contests[i].accepted.push(c);
    if c == x.loser { w.territory.contests[i].settled = Some(today); w.territory.claims.retain(|k| !(k.by == c && x.regions.contains(&k.region))); }
    if let Some(s) = w.territory.states.iter_mut().find(|s| s.country == x.holder && s.ended.is_none()) && !s.recognised.contains(&c) { s.recognised.push(c); s.recognised.sort_unstable(); }
    shift(w, c, x.holder, 12.0, 0.7);
    if c != x.loser && w.country(x.loser).alive() { shift(w, c, x.loser, -14.0, 0.6); }
    let state = w.territory.states.iter().any(|s| s.country == x.holder && s.ended.is_none());
    if c != x.loser { w.territory.contests[i].turned.push(c); }
    let great = heft(w, &[c]) > 0.03 || c == x.loser;
    let main = x.regions[0];
    if great { w.emit(Event::new(if state { "territory.recognised_state" } else { "territory.recognised" }, if c == x.loser { 74.0 } else { 52.0 }).country(c).country(x.holder).country(x.loser).region(main).cause(cause).args(args! {"by" => cref(c), "to" => cref(x.holder), "from" => cref(x.loser), "region" => name(main)})); }
    if x.breaks && c != x.loser && w.country(x.loser).alive() && !crate::pacts::broken(w, x.loser, c) { crate::pacts::sever(w, x.loser, c); }
}
pub fn revoke(w: &mut World, i: usize, c: CountryId) {
    let x = w.territory.contests[i].clone();
    w.territory.contests[i].accepted.retain(|y| *y != c);
    w.territory.contests[i].turned.retain(|y| *y != c);
    if let Some(s) = w.territory.states.iter_mut().find(|s| s.country == x.holder && s.ended.is_none()) { s.recognised.retain(|y| *y != c); }
    shift(w, c, x.holder, -18.0, 0.7);
    if w.country(x.loser).alive() { shift(w, c, x.loser, 8.0, 0.6); }
}

fn annexations(w: &mut World, ctx: &Ctx) {
    let today = w.date;
    let start = Date::new(ctx.data.start, 1);
    let mut lots: std::collections::BTreeMap<(CountryId, CountryId), Vec<RegionId>> = Default::default();
    for o in &w.warfare.occupations {
        let Some(since) = o.annexed else { continue };
        let owner = w.owner(o.region);
        if owner == o.by || since < start || today.months_since(since) < 3 || w.territory.moving(o.region) || w.region(o.region).occupied_by != Some(o.by) { continue; }
        if w.warfare.gains.contains_key(&o.region) || w.warfare.lines.contains_key(&o.region) || w.warfare.sectors.iter().any(|s| s.ends.contains(&o.region)) || o.resistance > 0.6 { continue; }
        lots.entry((owner, o.by)).or_default().push(o.region);
    }
    for ((from, by), regions) in lots {
        let cause = w.cause(Some(by), "cause.annexation", args! {"by" => cref(by), "from" => cref(from), "region" => name(regions[0])}, false);
        let back = regions.iter().all(|r| w.territory.claim(by, *r) > 0.6);
        queue(w, Handover { kind: if back { Passing::Restitution } else { Passing::Annexation }, basis: Basis::Conquest, from, to: Some(by), regions, by: Some(by), cause, ..Default::default() });
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    annexations(w, ctx);
    poll::month(w, ctx);
    if w.territory.is_empty() { return; }
    let standing: Vec<(CountryId, RegionId)> = w.territory.contests.iter().filter(|x| x.settled.is_none() && !x.stance.is_empty()).flat_map(|x| x.regions.iter().map(|r| (x.loser, *r))).collect();
    for c in w.territory.claims.iter_mut().filter(|c| !standing.contains(&(c.by, c.region))) { c.weight *= 0.9985; }
    w.territory.claims.retain(|c| c.weight > 0.03);
    recognition(w, ctx);
    let today = w.date;
    for i in 0..w.territory.exiles.len() {
        let x = w.territory.exiles[i].clone();
        if x.ended.is_some() { continue; }
        let lost = w.people.get(x.leader.i()).is_none_or(|p| p.status == LifeStatus::Dead);
        let friends: Vec<CountryId> = x.recognised.iter().copied().filter(|c| w.country(*c).alive() && w.diplomacy.score(*c, x.by) < 45.0).collect();
        if w.country(x.country).alive() || friends.is_empty() || lost && today.months_since(x.since) > 60 { w.territory.exiles[i].ended = Some(today); }
        w.territory.exiles[i].recognised = friends;
    }
    if w.territory.polls.len() > 60 { w.territory.polls.drain(..20); }
}
