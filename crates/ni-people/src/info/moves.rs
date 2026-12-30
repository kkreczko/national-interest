use crate::rules::{Rules, rules};
use super::{book::{Kind, *}, facts::*, rise, spread::{self, Pushes}};
use crate::{intel, make::clamp01, ops::*};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub fn price(w: &World, c: CountryId) -> f64 { w.country(c).econ.m.gdp.max(1.0) * 1e-6 }
pub fn force(w: &World, actor: CountryId, target: CountryId, monthly: f64) -> f64 { 1.0 - (-(fx(w, actor, target, monthly) / price(w, target)) * 0.7).exp() }
pub fn craft(w: &World, a: CountryId) -> f64 { let s = &w.country(a).services; clamp01(0.55 * s.foreign + 0.45 * s.cyber) }
pub fn watch(w: &World, d: &GameData, target: CountryId, actor: CountryId) -> f64 {
    let s = &w.country(target).services;
    clamp01(0.5 * s.counter + 0.25 * s.cyber + 0.2 * s.intel.get(actor.i()).copied().unwrap_or(0.0) as f64 + 0.12 * crate::make::policy(w, d, target, "cyber_defense") + if s.focus.contains(&actor) { 0.12 } else { 0.0 })
}
pub fn risk(w: &World, d: &GameData, actor: CountryId, target: CountryId, monthly: f64, check: f64, mode: &str) -> f64 {
    if mode == "open" || mode == "state" { return 0.0; }
    let trolls = w.info.land(actor).map_or(0.0, |l| l.trolls);
    let loud = 0.3 + 0.5 * force(w, actor, target, monthly) + 0.35 * trolls;
    let seen = 0.35 + 0.9 * watch(w, d, target, actor) + 0.35 * check - 0.75 * craft(w, actor);
    (seen.max(0.06) * loud * 0.16 * if mode == "amplify" { 0.55 } else { 1.0 }).clamp(0.002, 0.6)
}

pub struct Launch<'a> { pub actor: CountryId, pub target: CountryId, pub story: u32, pub mode: &'a str, pub monthly: f64, pub months: i32, pub op: Option<OpId> }
pub fn launch(w: &mut World, ctx: &Ctx, l: Launch) -> u32 {
    let (since, until) = (w.date, w.date.plus(l.months.clamp(1, 60)));
    if let Some(c) = w.info.campaigns.iter_mut().find(|c| c.actor == l.actor && c.target == l.target && c.story == l.story && c.mode == l.mode && c.until > since) { c.monthly = l.monthly.max(c.monthly); c.until = c.until.max(until); c.op = c.op.or(l.op); return c.id; }
    let id = w.info.next.max(1);
    w.info.next = id + 1;
    let limit = 0.12 - (1.0 - ctx.rng("people.info.trace", id as u64).f()).ln();
    w.info.campaigns.push(InfoCampaign { id, actor: l.actor, target: l.target, story: l.story, mode: l.mode.into(), monthly: l.monthly, since, until, op: l.op, trail: 0.0, limit, hazard: 0.0, traced: None, exposed: None });
    let target = l.target;
    if let Some(n) = w.info.find_mut(l.story) { if n.spot(target).is_none() { n.spots.push(Spot { country: target, since, belief: [0.006; 10], reach: 0.006, ..Default::default() }); } }
    id
}

pub fn plant(w: &mut World, ctx: &Ctx, actor: CountryId, target: CountryId, story: Option<&str>, about: Option<E>, budget: f64, op: Option<OpId>) -> Option<u32> {
    let b = book(ctx.data);
    let h = one(w, ctx.data, target);
    let pick = story.and_then(|s| b.find(s)).or_else(|| best(w, ctx.data, &h, actor, target));
    let k = &b.kinds[pick?];
    let mut theme = rise::theme(w, ctx.data, k, &h, target).or(match (k.subject.as_str(), about) { (_, Some(e)) => Some(rise::Theme { subject: e, other: None, faith: None }), _ => None })?;
    if let Some(e) = about { if fits(w, k, e, target) { theme.subject = e; } }
    if k.id == "foreign_model" { theme.subject = E::Country(actor); }
    if theme.subject == E::Country(actor) && k.toward < 0.0 { theme.subject = E::Country(h.patron.or(h.rival).filter(|x| *x != actor)?); }
    let truth = rise::truth(w, k, &h, &theme);
    let id = rise::born(w, rise::Birth { kind: k.id.clone(), home: target, theme, truth, origin: E::Country(actor), hidden: true, claim: 0.75, event: None, against: None, denial: false });
    launch(w, ctx, Launch { actor, target, story: id, mode: "covert", monthly: budget / 6.0, months: 10, op });
    Some(id)
}
pub fn fits(w: &World, k: &Kind, e: E, home: CountryId) -> bool {
    match (k.subject.as_str(), e) {
        ("foe" | "ally" | "patron" | "rival" | "culprit" | "newcomers", E::Country(c)) => c != home,
        ("suspect" | "leader", E::Person(p)) => w.people.get(p.i()).is_some_and(|p| p.country == home && p.active()),
        ("region", E::Region(r)) => w.region_loc.get(r.i()).is_some_and(|x| x.0 == home),
        ("opposition", E::Party(c, i)) => c == home && w.country(c).politics.parties.len() > i as usize,
        _ => false,
    }
}
pub fn best(w: &World, d: &GameData, h: &Here, actor: CountryId, target: CountryId) -> Option<usize> {
    let b = book(d);
    b.kinds.iter().enumerate().filter(|(_, k)| k.plant).filter_map(|(i, k)| {
        let t = rise::theme(w, d, k, h, target)?;
        let toward = if k.toward < 0.0 && t.subject == E::Country(actor) { return None } else { k.toward.abs() * 0.1 };
        let harm = -k.feel[0] - 0.7 * k.feel[1] + 0.5 * k.feel[4] + toward + if k.id == "bank_panic" { 0.05 } else { 0.0 };
        let r: f64 = (0..10).map(|g| h.size[g] * spread::resonance(k, h, g, k.side, whole(&h.facts, &k.when), 0.75)).sum();
        let used = if w.info.list.iter().any(|n| n.home == target && n.kind == k.id && n.origin == E::Country(actor)) { 0.4 } else { 1.0 };
        Some((i, harm * r * used))
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}

pub fn month(w: &mut World, ctx: &Ctx, here: &[Here]) -> Pushes {
    let rs = rules(ctx.data);
    let now = w.date;
    let mut push: Pushes = BTreeMap::new();
    for i in 0..w.info.campaigns.len() {
        let c = w.info.campaigns[i].clone();
        if c.until <= now || c.exposed.is_some() || w.info.find(c.story).is_none() { continue; }
        let paid = if c.monthly > 0.0 { give(w, c.actor, c.target, c.monthly, GroupKind::MiddleClass, Flow::Other) } else { 0.0 };
        let paid = if c.target == c.actor { paid } else { fx(w, c.target, c.actor, paid) };
        let s = force(w, c.actor, c.target, paid);
        let (h, own) = (&here[c.target.i()], &here[c.actor.i()]);
        let trolls = w.info.land(c.actor).map_or(0.0, |l| l.trolls);
        let p = push.entry((c.story, c.target)).or_default();
        match c.mode.as_str() {
            "state" => { let grip = h.voices.iter().filter(|v| v.state || v.independence < 0.3).map(|v| v.reach).sum::<f64>() / h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9); p.media += s * 0.12 * (0.3 + grip); p.social += s * 0.05 + 0.1 * trolls; }
            "open" => { let heard = if c.actor == c.target { 1.0 } else { 0.35 + 0.3 * own.press }; p.media += s * 0.055 * heard; p.social += s * 0.06 * heard; }
            _ => { p.media += s * 0.03; p.social += s * 0.13 * (0.6 + 0.4 * craft(w, c.actor)) * (1.0 + 0.9 * trolls); }
        }
        if matches!(c.mode.as_str(), "state" | "open") { continue; }
        let gain = risk(w, ctx.data, c.actor, c.target, c.monthly, h.check, &c.mode);
        let leaked = c.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.published.is_some());
        w.info.campaigns[i].hazard += gain;
        if leaked { expose(w, ctx, c.story, c.actor, None); continue; }
        let z = &w.info.campaigns[i];
        if z.hazard >= z.limit && z.traced.is_none() { trace(w, i, rs); }
        let z = &w.info.campaigns[i];
        if z.traced.is_some_and(|t| now.months_since(t) > 2) && z.hazard > z.limit + 0.35 / (0.2 + h.press * h.check * 2.0) { expose(w, ctx, c.story, c.actor, None); }
    }
    w.info.campaigns.retain(|c| now.months_since(c.until) < 24);
    for c in w.country_ids() { house(w, ctx, c, &here[c.i()]); }
    push
}

pub fn trace(w: &mut World, i: usize, rs: &'static Rules) {
    let now = w.date;
    let c = w.info.campaigns[i].clone();
    w.info.campaigns[i].traced = Some(now);
    let Some(n) = w.info.find_mut(c.story) else { return };
    if !n.known_to.contains(&c.target) { n.known_to.push(c.target); }
    let mut a = rise::args(n);
    a.insert("actor".into(), json!(E::Country(c.actor)));
    let conf = clamp01(0.55 + 0.4 * w.country(c.target).services.counter);
    intel::finding(w, c.target, E::Country(c.actor), "finding.people.info_source", a.clone(), conf, true, rs);
    if let Some(o) = c.op.and_then(|o| w.ops.get_mut(o.0 as usize)) { if !o.detected_by.contains(&c.target) { o.detected_by.push(c.target); } }
    secret_event(w, c.target, "people.info_traced", 46.0, a, &[E::Country(c.actor)]);
}

pub fn expose(w: &mut World, ctx: &Ctx, story: u32, actor: CountryId, by: Option<CountryId>) -> Option<u32> {
    let now = w.date;
    let n = w.info.find(story)?.clone();
    let targets: Vec<usize> = (0..w.info.campaigns.len()).filter(|i| { let c = &w.info.campaigns[*i]; c.story == story && c.actor == actor && c.exposed.is_none() && !matches!(c.mode.as_str(), "open" | "state") }).collect();
    let target = targets.first().map(|i| w.info.campaigns[*i].target).unwrap_or(n.home);
    for i in targets {
        let c = &mut w.info.campaigns[i];
        c.exposed = Some(now);
        c.traced = c.traced.or(Some(now));
        c.until = now;
        if let Some(o) = c.op { if let Some(o) = w.ops.get_mut(o.0 as usize) { o.published = o.published.or(Some(now)); if !o.detected_by.contains(&target) { o.detected_by.push(target); } } }
    }
    let k = book(ctx.data).kind(&n.kind);
    let trust: Vec<f64> = n.spots.iter().map(|s| w.country(s.country).society.trust).collect();
    let mut reach = 0.0;
    if let Some(n) = w.info.find_mut(story) {
        n.known_to = n.spots.iter().map(|s| s.country).collect();
        n.hidden = false;
        let truth = n.truth;
        for (s, t) in n.spots.iter_mut().zip(trust) {
            if s.country == target { reach = s.reach; }
            s.exposed = Some(now);
            let turned = (0.25 + 0.55 * t) * (1.0 - 0.6 * truth);
            s.belief.iter_mut().for_each(|x| *x *= 1.0 - turned);
            s.reach *= 1.0 - turned;
        }
    }
    let mut a = rise::args(&n);
    a.insert("actor".into(), json!(E::Country(actor)));
    a.insert("target".into(), json!(E::Country(target)));
    a.insert("by".into(), json!(by.map_or("#info.by.press".to_string(), |c| E::Country(c).to_string())));
    let cause = w.cause(Some(actor), "cause.people.info_exposed", a.clone(), false);
    let weight = clamp01(0.35 + 1.2 * reach + if k.toward < -0.3 || k.id == "stolen_election" { 0.12 } else { 0.0 });
    w.info.unmasked.push(Unmasked { by: actor, against: target, date: now, weight, story, cause });
    Some(public_event(w, &[target, actor], "people.info_exposed", 44.0 + 24.0 * weight, a, &[E::Country(actor), E::Country(target)], Some(cause)))
}

fn house(w: &mut World, ctx: &Ctx, c: CountryId, h: &Here) {
    let now = w.date;
    let l = &w.info.lands[c.i()];
    if l.trolls + l.trolls_goal + l.checkers + l.checkers_goal + l.block + l.silenced + l.bypass + l.digital_loss <= 0.0 && l.shutdowns.is_empty() && l.revoked.is_empty() { return; }
    let unit = price(w, c);
    let (trolls, checkers) = (l.trolls.max(l.trolls_goal * 0.5), l.checkers.max(l.checkers_goal * 0.5));
    let due = (trolls * 1.4 + checkers * 1.1) * unit;
    let paid = if due > 0.0 { give(w, c, c, due, GroupKind::Professionals, Flow::Other) / due } else { 1.0 };
    let craft = craft(w, c);
    let l = &mut w.info.lands[c.i()];
    let step = |x: f64, goal: f64| x + (goal * paid.min(1.0) - x).clamp(-0.12, 0.07);
    l.trolls = step(l.trolls, l.trolls_goal).max(0.0);
    l.checkers = step(l.checkers, l.checkers_goal).max(0.0);
    l.trolls_trail += l.trolls * (0.05 + 0.08 * h.press) * (1.2 - 0.8 * craft);
    l.bypass += (if l.block > 0.05 { clamp01(0.25 + 0.6 * h.education) * h.digital.max(0.2) * 0.85 } else { 0.0 } - l.bypass) * 0.07;
    l.silenced *= 0.93;
    if l.silenced < 0.02 { l.silenced = 0.0; }
    l.shutdowns.retain(|s| s.2 > now);
    let total: f64 = w.country(c).population().max(1e-9);
    let l = &w.info.lands[c.i()];
    let dark: f64 = l.shutdowns.iter().map(|s| s.1 * w.region(s.0).pop.total() / total).sum();
    let loss = clamp01(0.25 * l.block * (1.0 - 0.6 * l.bypass) + 0.9 * dark) * internet(w, ctx.data, c);
    let found = l.trolls_trail > 1.8 && l.trolls > 0.1 && l.trolls_known.is_none();
    let l = &mut w.info.lands[c.i()];
    l.digital_loss = loss;
    if l.trolls < 0.01 && l.trolls_goal == 0.0 { l.trolls = 0.0; l.trolls_trail *= 0.9; if l.trolls_known.is_some_and(|d| now.months_since(d) > 24) { l.trolls_known = None; } }
    if found {
        l.trolls_known = Some(now);
        l.trolls_goal *= 0.5;
        l.trolls *= 0.5;
        let a = args! {"country" => E::Country(c)};
        let cause = w.cause(Some(c), "cause.people.info_trolls", a.clone(), false);
        for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -0.05 * h.press, 0.0, cause); }
        public_event(w, &[c], "people.info_trolls_found", 50.0, a, &[E::Country(c)], Some(cause));
    }
}

pub fn pressure(l: &InfoLand, h: &Here, region: f64) -> f64 {
    let muted = h.voices.iter().map(|v| v.reach * v.muted).sum::<f64>() / h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9);
    clamp01(0.7 * l.block * (1.0 - l.bypass) * h.digital.max(0.15) + 0.6 * l.silenced + 0.8 * muted + 0.5 * region)
}
pub fn hushed(w: &mut World, ctx: &Ctx, here: &[Here]) {
    let b = book(ctx.data);
    let mut out: Vec<(u32, CountryId, bool)> = vec![];
    let hard: Vec<f64> = here.iter().enumerate().map(|(i, h)| { let l = &w.info.lands[i]; pressure(l, h, l.shutdowns.iter().map(|s| s.1).fold(0.0, f64::max)) }).collect();
    let abroad: Vec<f64> = w.countries.iter().map(|c| (c.society.refuge.abroad() / c.population().max(1e-9) * 6.0).min(0.4)).collect();
    for n in &mut w.info.list {
        let k = b.kind(&n.kind);
        let (id, truth, denial, home, against) = (n.id, n.truth, n.denial, n.home, k.side < 0.0);
        for s in &mut n.spots {
            let (h, x) = (&here[s.country.i()], hard[s.country.i()]);
            if denial {
                s.leak += (0.025 + 0.18 * h.press * (0.3 + h.check)) * clamp01(1.0 - truth) * (0.4 + s.reach);
            } else if against && s.country == home && x > 0.03 {
                s.hushed = clamp01(s.hushed + 0.16 * x * (0.3 + s.reach * 2.0).min(1.0));
                s.leak += x * truth * (0.02 + 0.10 * h.digital * (0.3 + w.info.lands[home.i()].bypass) + 0.08 * h.press + 0.12 * abroad[home.i()]) * (0.4 + 0.6 * h.education);
            } else { s.hushed *= 0.96; continue; }
            if s.leak_limit <= 0.0 { s.leak_limit = 0.1 - 0.35 * (1.0 - ctx.rng("people.info.leak", (id as u64) << 16 | s.country.0 as u64).f()).ln(); }
            if s.leak >= s.leak_limit { s.leak = 0.0; s.leak_limit = 0.0; if denial || s.hushed > 0.12 { out.push((id, s.country, denial)); } }
        }
    }
    for (id, c, denial) in out { if denial { lie_out(w, id, c); } else { hush_out(w, id, c); } }
}
pub fn hush_out(w: &mut World, id: u32, c: CountryId) {
    let Some(n) = w.info.find_mut(id) else { return };
    let mut a = rise::args(n);
    let subject = n.subject;
    let Some(s) = n.spot_mut(c) else { return };
    let force = s.hushed;
    s.freed = (s.freed + 0.6 + 1.6 * force).min(2.2);
    s.tired.iter_mut().for_each(|x| *x *= 0.35);
    s.belief.iter_mut().for_each(|x| *x = (*x + 0.07 * force).min(0.6));
    s.hushed = 0.0;
    a.insert("country".into(), json!(E::Country(c)));
    let blame = w.cause(Some(c), "cause.people.info_hush", a.clone(), false);
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -0.10 * force, 0.0, blame); }
    public_event(w, &[c], "people.info_hush_out", 42.0 + 18.0 * force, a, &[subject], Some(blame));
}
fn lie_out(w: &mut World, id: u32, c: CountryId) {
    let now = w.date;
    let Some(n) = w.info.find_mut(id) else { return };
    n.denial = false;
    let (origin, against) = (n.origin, n.against);
    let mut a = rise::args(n);
    for s in &mut n.spots { s.exposed = Some(now); s.belief.iter_mut().for_each(|x| *x *= 0.35); s.reach *= 0.35; }
    if let Some(t) = against.and_then(|t| w.info.find_mut(t)) {
        a.insert("story".into(), json!(format!("#story.info.{}", t.kind)));
        a.insert("subject".into(), json!(t.subject));
        if let Some(s) = t.spot_mut(c) { s.freed = (s.freed + 0.9).min(2.2); s.tired.iter_mut().for_each(|x| *x *= 0.4); }
    }
    let cause = w.cause(Some(c), "cause.people.info_lie", a.clone(), false);
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -0.08, 0.0, cause); }
    public_event(w, &[c], "people.info_lie_out", 52.0, a, &[origin], Some(cause));
}
