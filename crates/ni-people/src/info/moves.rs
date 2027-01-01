use crate::rules::{Rules, rules};
use super::{book::{Kind, *}, facts::*, rise, spread::{self, Pushes}};
use crate::{intel, make::clamp01, ops::*};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub fn price(w: &World, c: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.moves; w.country(c).econ.m.gdp.max(1.0) * rule.price }
pub fn force(w: &World, actor: CountryId, target: CountryId, monthly: f64, rs: &'static Rules) -> f64 { let rule = &rs.moves; 1.0 - (-(fx(w, actor, target, monthly) / price(w, target, rs)) * rule.force).exp() }
pub fn craft(w: &World, a: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.moves; let s = &w.country(a).services; clamp01(rule.craft[0] * s.foreign + rule.craft[1] * s.cyber) }
pub fn watch(w: &World, d: &GameData, target: CountryId, actor: CountryId) -> f64 {
    let rule = &rules(d).moves;
    let s = &w.country(target).services;
    clamp01(rule.watch[0] * crate::hold::covered(w, d, target, EntityRef::Country(target), s.counter) + rule.watch[1] * s.cyber + rule.watch[2] * s.intel.get(actor.i()).copied().unwrap_or(0.0) as f64 + rule.watch[3] * crate::make::policy(w, d, target, "cyber_defense") + if s.focus.contains(&actor) { rule.watch[4] } else { 0.0 })
}
pub fn risk(w: &World, d: &GameData, actor: CountryId, target: CountryId, monthly: f64, check: f64, mode: &str) -> f64 {
    let rs = rules(d);
    let rule = &rs.moves;
    if mode == "open" || mode == "state" { return 0.0; }
    let trolls = w.info.land(actor).map_or(0.0, |l| l.trolls);
    let loud = rule.loud[0] + rule.loud[1] * force(w, actor, target, monthly, rs) + rule.loud[2] * trolls;
    let seen = rule.seen[0] + rule.seen[1] * watch(w, d, target, actor) + rule.seen[2] * check - rule.seen[3] * craft(w, actor, rs);
    (seen.max(rule.risk[0]) * loud * rule.risk[1] * if mode == "amplify" { rule.risk[2] } else { 1.0 }).clamp(rule.risk[3], rule.risk[4])
}

pub struct Launch<'a> { pub actor: CountryId, pub target: CountryId, pub story: u32, pub mode: &'a str, pub monthly: f64, pub months: i32, pub op: Option<OpId> }
pub fn launch(w: &mut World, ctx: &Ctx, l: Launch) -> u32 {
    let rule = &rules(ctx.data).moves;
    let (since, until) = (w.date, w.date.plus(l.months.clamp(1, rule.months_most)));
    if let Some(c) = w.info.campaigns.iter_mut().find(|c| c.actor == l.actor && c.target == l.target && c.story == l.story && c.mode == l.mode && c.until > since) { c.monthly = l.monthly.max(c.monthly); c.until = c.until.max(until); c.op = c.op.or(l.op); return c.id; }
    let id = w.info.next.max(1);
    w.info.next = id + 1;
    let limit = rule.limit - (1.0 - ctx.rng("people.info.trace", id as u64).f()).ln();
    w.info.campaigns.push(InfoCampaign { id, actor: l.actor, target: l.target, story: l.story, mode: l.mode.into(), monthly: l.monthly, since, until, op: l.op, trail: 0.0, limit, hazard: 0.0, traced: None, exposed: None });
    let target = l.target;
    if let Some(n) = w.info.find_mut(l.story) { if n.spot(target).is_none() { n.spots.push(Spot { country: target, since, belief: [rule.start; 10], reach: rule.start, ..Default::default() }); } }
    id
}

pub fn plant(w: &mut World, ctx: &Ctx, actor: CountryId, target: CountryId, story: Option<&str>, about: Option<E>, budget: f64, op: Option<OpId>) -> Option<u32> {
    let rs = rules(ctx.data);
    let rule = &rs.moves;
    let b = book(ctx.data);
    let h = one(w, ctx.data, target);
    let pick = story.and_then(|s| b.find(s)).or_else(|| best(w, ctx.data, &h, actor, target));
    let k = &b.kinds[pick?];
    let mut theme = rise::theme(w, ctx.data, k, &h, target).or(match (k.subject.as_str(), about) { (_, Some(e)) => Some(rise::Theme { subject: e, other: None, faith: None }), _ => None })?;
    if let Some(e) = about { if fits(w, k, e, target) { theme.subject = e; } }
    if k.id == "foreign_model" { theme.subject = E::Country(actor); }
    if theme.subject == E::Country(actor) && k.toward < 0.0 { theme.subject = E::Country(h.patron.or(h.rival).filter(|x| *x != actor)?); }
    let truth = rise::truth(w, k, &h, &theme, rs);
    let id = rise::born(w, rise::Birth { kind: k.id.clone(), home: target, theme, truth, origin: E::Country(actor), hidden: true, claim: rule.plant_claim, event: None, against: None, denial: false }, rs);
    launch(w, ctx, Launch { actor, target, story: id, mode: "covert", monthly: budget / rule.plant_spread, months: rule.plant_months, op });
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
    let rs = rules(d);
    let rule = &rs.moves;
    let b = book(d);
    b.kinds.iter().enumerate().filter(|(_, k)| k.plant).filter_map(|(i, k)| {
        let t = rise::theme(w, d, k, h, target)?;
        let toward = if k.toward < 0.0 && t.subject == E::Country(actor) { return None } else { k.toward.abs() * rule.own_praise };
        let harm = -k.feel[0] - rule.harm[0] * k.feel[1] + rule.harm[1] * k.feel[4] + toward + if k.id == "bank_panic" { rule.harm[2] } else { 0.0 };
        let r: f64 = (0..10).map(|g| h.size[g] * spread::resonance(k, h, g, k.side, whole(&h.facts, &k.when), rule.plant_claim, rs)).sum();
        let used = if w.info.list.iter().any(|n| n.home == target && n.kind == k.id && n.origin == E::Country(actor)) { rule.used } else { 1.0 };
        Some((i, harm * r * used))
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}

pub fn month(w: &mut World, ctx: &Ctx, here: &[Here]) -> Pushes {
    let rs = rules(ctx.data);
    let rule = &rs.moves;
    let now = w.date;
    let mut push: Pushes = BTreeMap::new();
    for i in 0..w.info.campaigns.len() {
        let c = w.info.campaigns[i].clone();
        if c.until <= now || c.exposed.is_some() || w.info.find(c.story).is_none() { continue; }
        let paid = if c.monthly > 0.0 { give(w, c.actor, c.target, c.monthly, GroupKind::MiddleClass, Flow::Other) } else { 0.0 };
        let paid = if c.target == c.actor { paid } else { fx(w, c.target, c.actor, paid) };
        let s = force(w, c.actor, c.target, paid, rs);
        let (h, own) = (&here[c.target.i()], &here[c.actor.i()]);
        let trolls = w.info.land(c.actor).map_or(0.0, |l| l.trolls);
        let p = push.entry((c.story, c.target)).or_default();
        match c.mode.as_str() {
            "state" => { let grip = h.voices.iter().filter(|v| v.state || v.independence < rule.state[0]).map(|v| v.reach).sum::<f64>() / h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9); p.media += s * rule.state[1] * (rule.state[2] + grip); p.social += s * rule.state[3] + rule.state[4] * trolls; }
            "open" => { let heard = if c.actor == c.target { 1.0 } else { rule.open[0] + rule.open[1] * own.press }; p.media += s * rule.open[2] * heard; p.social += s * rule.open[3] * heard; }
            _ => { p.media += s * rule.covert[0]; p.social += s * rule.covert[1] * (rule.covert[2] + rule.covert[3] * craft(w, c.actor, rs)) * (1.0 + rule.covert[4] * trolls); }
        }
        if matches!(c.mode.as_str(), "state" | "open") { continue; }
        let gain = risk(w, ctx.data, c.actor, c.target, c.monthly, h.check, &c.mode);
        let leaked = c.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.published.is_some());
        w.info.campaigns[i].hazard += gain;
        if leaked { expose(w, ctx, c.story, c.actor, None); continue; }
        let z = &w.info.campaigns[i];
        if z.hazard >= z.limit && z.traced.is_none() { trace(w, i, rs); }
        let z = &w.info.campaigns[i];
        if z.traced.is_some_and(|t| now.months_since(t) > rule.publish_wait) && z.hazard > z.limit + rule.publish[0] / (rule.publish[1] + h.press * h.check * rule.publish[2]) { expose(w, ctx, c.story, c.actor, None); }
    }
    w.info.campaigns.retain(|c| now.months_since(c.until) < rule.kept);
    for c in w.country_ids() { house(w, ctx, c, &here[c.i()]); }
    push
}

pub fn trace(w: &mut World, i: usize, rs: &'static Rules) {
    let rule = &rs.moves;
    let now = w.date;
    let c = w.info.campaigns[i].clone();
    w.info.campaigns[i].traced = Some(now);
    let Some(n) = w.info.find_mut(c.story) else { return };
    if !n.known_to.contains(&c.target) { n.known_to.push(c.target); }
    let mut a = rise::args(n);
    a.insert("actor".into(), json!(E::Country(c.actor)));
    let conf = clamp01(rule.traced_sure[0] + rule.traced_sure[1] * w.country(c.target).services.counter);
    intel::finding(w, c.target, E::Country(c.actor), "finding.people.info_source", a.clone(), conf, true, rs);
    if let Some(o) = c.op.and_then(|o| w.ops.get_mut(o.0 as usize)) { if !o.detected_by.contains(&c.target) { o.detected_by.push(c.target); } }
    secret_event(w, c.target, "people.info_traced", rule.loud_traced, a, &[E::Country(c.actor)]);
}

pub fn expose(w: &mut World, ctx: &Ctx, story: u32, actor: CountryId, by: Option<CountryId>) -> Option<u32> {
    let rule = &rules(ctx.data).moves;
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
            let turned = (rule.turned[0] + rule.turned[1] * t) * (1.0 - rule.turned[2] * truth);
            s.belief.iter_mut().for_each(|x| *x *= 1.0 - turned);
            s.reach *= 1.0 - turned;
        }
    }
    let mut a = rise::args(&n);
    a.insert("actor".into(), json!(E::Country(actor)));
    a.insert("target".into(), json!(E::Country(target)));
    a.insert("by".into(), json!(by.map_or("#info.by.press".to_string(), |c| E::Country(c).to_string())));
    let cause = w.cause(Some(actor), "cause.people.info_exposed", a.clone(), false);
    let weight = clamp01(rule.exposed[0] + rule.exposed[1] * reach + if k.toward < -rule.exposed_toward || k.id == "stolen_election" { rule.exposed[2] } else { 0.0 });
    w.info.unmasked.push(Unmasked { by: actor, against: target, date: now, weight, hands: weight, story, cause });
    Some(public_event(w, &[target, actor], "people.info_exposed", rule.loud_exposed[0] + rule.loud_exposed[1] * weight, a, &[E::Country(actor), E::Country(target)], Some(cause)))
}

fn house(w: &mut World, ctx: &Ctx, c: CountryId, h: &Here) {
    let rs = rules(ctx.data);
    let rule = &rs.moves;
    let now = w.date;
    let l = &w.info.lands[c.i()];
    if l.trolls + l.trolls_goal + l.checkers + l.checkers_goal + l.block + l.silenced + l.bypass + l.digital_loss <= 0.0 && l.shutdowns.is_empty() && l.revoked.is_empty() { return; }
    let unit = price(w, c, rs);
    let (trolls, checkers) = (l.trolls.max(l.trolls_goal * rule.start_part), l.checkers.max(l.checkers_goal * rule.start_part));
    let due = (trolls * rule.house_cost[0] + checkers * rule.house_cost[1]) * unit;
    let paid = if due > 0.0 { give(w, c, c, due, GroupKind::Professionals, Flow::Other) / due } else { 1.0 };
    let craft = craft(w, c, rs);
    let l = &mut w.info.lands[c.i()];
    let step = |x: f64, goal: f64| x + (goal * paid.min(1.0) - x).clamp(rule.step[0], rule.step[1]);
    l.trolls = step(l.trolls, l.trolls_goal).max(0.0);
    l.checkers = step(l.checkers, l.checkers_goal).max(0.0);
    l.trolls_trail += l.trolls * (rule.trail[0] + rule.trail[1] * h.press) * (rule.trail[2] - rule.trail[3] * craft);
    l.bypass += (if l.block > rule.bypass[0] { clamp01(rule.bypass[1] + rule.bypass[2] * h.education) * h.digital.max(rule.bypass[3]) * rule.bypass[4] } else { 0.0 } - l.bypass) * rule.bypass[5];
    l.silenced *= rule.silence_keep;
    if l.silenced < rule.silence_least { l.silenced = 0.0; }
    l.shutdowns.retain(|s| s.2 > now);
    let total: f64 = w.country(c).population().max(1e-9);
    let l = &w.info.lands[c.i()];
    let dark: f64 = l.shutdowns.iter().map(|s| s.1 * w.region(s.0).pop.total() / total).sum();
    let loss = clamp01(rule.digital_loss[0] * l.block * (1.0 - rule.digital_loss[1] * l.bypass) + rule.digital_loss[2] * dark) * internet(w, ctx.data, c);
    let found = l.trolls_trail > rule.troll_limit[0] && l.trolls > rule.troll_limit[1] && l.trolls_known.is_none();
    let l = &mut w.info.lands[c.i()];
    l.digital_loss = loss;
    if l.trolls < rule.troll_least && l.trolls_goal == 0.0 { l.trolls = 0.0; l.trolls_trail *= rule.troll_keep; if l.trolls_known.is_some_and(|d| now.months_since(d) > rule.troll_months) { l.trolls_known = None; } }
    if found {
        l.trolls_known = Some(now);
        l.trolls_goal *= rule.troll_found;
        l.trolls *= rule.troll_found;
        let a = args! {"country" => E::Country(c)};
        let cause = w.cause(Some(c), "cause.people.info_trolls", a.clone(), false);
        for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -rule.troll_groups * h.press, 0.0, cause); }
        public_event(w, &[c], "people.info_trolls_found", rule.loud_trolls, a, &[E::Country(c)], Some(cause));
    }
}

pub fn pressure(l: &InfoLand, h: &Here, region: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.moves;
    let muted = h.voices.iter().map(|v| v.reach * v.muted).sum::<f64>() / h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9);
    clamp01(rule.hush[0] * l.block * (1.0 - l.bypass) * h.digital.max(rule.hush[1]) + rule.hush[2] * l.silenced + rule.hush[3] * muted + rule.hush[4] * region)
}
pub fn hushed(w: &mut World, ctx: &Ctx, here: &[Here]) {
    let rs = rules(ctx.data);
    let rule = &rs.moves;
    let b = book(ctx.data);
    let mut out: Vec<(u32, CountryId, bool)> = vec![];
    let hard: Vec<f64> = here.iter().enumerate().map(|(i, h)| { let l = &w.info.lands[i]; pressure(l, h, l.shutdowns.iter().map(|s| s.1).fold(0.0, f64::max), rs) }).collect();
    let abroad: Vec<f64> = w.countries.iter().map(|c| (c.society.refuge.abroad() / c.population().max(1e-9) * rule.abroad[0]).min(rule.abroad[1])).collect();
    for n in &mut w.info.list {
        let k = b.kind(&n.kind);
        let (id, truth, denial, home, against) = (n.id, n.truth, n.denial, n.home, k.side < 0.0);
        for s in &mut n.spots {
            let (h, x) = (&here[s.country.i()], hard[s.country.i()]);
            if denial {
                s.leak += (rule.lie_leak[0] + rule.lie_leak[1] * h.press * (rule.lie_leak[2] + h.check)) * clamp01(1.0 - truth) * (rule.lie_leak[3] + s.reach);
            } else if against && s.country == home && x > rule.hush_from {
                s.hushed = clamp01(s.hushed + rule.hushed[0] * x * (rule.hushed[1] + s.reach * rule.hushed[2]).min(1.0));
                s.leak += x * truth * (rule.hush_leak[0] + rule.hush_leak[1] * h.digital * (rule.hush_leak[2] + w.info.lands[home.i()].bypass) + rule.hush_leak[3] * h.press + rule.hush_leak[4] * abroad[home.i()]) * (rule.hush_leak[5] + rule.hush_leak[6] * h.education);
            } else { s.hushed *= rule.hushed_keep; continue; }
            if s.leak_limit <= 0.0 { s.leak_limit = rule.leak_limit[0] - rule.leak_limit[1] * (1.0 - ctx.rng("people.info.leak", (id as u64) << 16 | s.country.0 as u64).f()).ln(); }
            if s.leak >= s.leak_limit { s.leak = 0.0; s.leak_limit = 0.0; if denial || s.hushed > rule.hushed_least { out.push((id, s.country, denial)); } }
        }
    }
    for (id, c, denial) in out { if denial { lie_out(w, id, c, rs); } else { hush_out(w, id, c, rs); } }
}
pub fn hush_out(w: &mut World, id: u32, c: CountryId, rs: &'static Rules) {
    let rule = &rs.moves;
    let Some(n) = w.info.find_mut(id) else { return };
    let mut a = rise::args(n);
    let subject = n.subject;
    let Some(s) = n.spot_mut(c) else { return };
    let force = s.hushed;
    s.freed = (s.freed + rule.freed[0] + rule.freed[1] * force).min(rule.freed[2]);
    s.tired.iter_mut().for_each(|x| *x *= rule.freed_tired);
    s.belief.iter_mut().for_each(|x| *x = (*x + rule.freed_belief[0] * force).min(rule.freed_belief[1]));
    s.hushed = 0.0;
    a.insert("country".into(), json!(E::Country(c)));
    let blame = w.cause(Some(c), "cause.people.info_hush", a.clone(), false);
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -rule.hush_groups * force, 0.0, blame); }
    public_event(w, &[c], "people.info_hush_out", rule.loud_hush[0] + rule.loud_hush[1] * force, a, &[subject], Some(blame));
}
fn lie_out(w: &mut World, id: u32, c: CountryId, rs: &'static Rules) {
    let rule = &rs.moves;
    let now = w.date;
    let Some(n) = w.info.find_mut(id) else { return };
    n.denial = false;
    let (origin, against) = (n.origin, n.against);
    let mut a = rise::args(n);
    for s in &mut n.spots { s.exposed = Some(now); s.belief.iter_mut().for_each(|x| *x *= rule.lie_left); s.reach *= rule.lie_left; }
    if let Some(t) = against.and_then(|t| w.info.find_mut(t)) {
        a.insert("story".into(), json!(format!("#story.info.{}", t.kind)));
        a.insert("subject".into(), json!(t.subject));
        if let Some(s) = t.spot_mut(c) { s.freed = (s.freed + rule.lie_freed).min(rule.freed[2]); s.tired.iter_mut().for_each(|x| *x *= rule.lie_tired); }
    }
    let cause = w.cause(Some(c), "cause.people.info_lie", a.clone(), false);
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -rule.lie_groups, 0.0, cause); }
    public_event(w, &[c], "people.info_lie_out", rule.loud_lie, a, &[origin], Some(cause));
}
