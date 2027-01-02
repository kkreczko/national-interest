use crate::rules::{Rules, rules};
use crate::facts::*;
use ni_core::prelude::*;
use std::collections::BTreeSet;
use EntityRef as E;

pub fn fighting(w: &World, a: CountryId, b: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a))) }
fn place(w: &World, q: &Quarrel) -> RegionId {
    if let Some(r) = q.region { return r; }
    let n = w.network.regions;
    let between = w.network.edges.iter().filter(|e| e.a < n && e.b < n).filter_map(|e| { let (a, b) = (RegionId(e.a as u16), RegionId(e.b as u16)); let (x, y) = (w.owner(a), w.owner(b)); if x == q.by && y == q.holder { Some(b) } else if x == q.holder && y == q.by { Some(a) } else { None } }).min();
    between.unwrap_or(w.country(q.holder).capital)
}
fn loses(rule: &Rules, w: &mut World, h: &HomeRules, c: CountryId, dead: f64) {
    let co = w.country_mut(c);
    co.mourn(h, dead);
    let men: f64 = co.forces.units.iter().map(|u| u.men).sum();
    if men > 0.0 { let k = (rule.border.wounded * dead / men).min(rule.border.loss_most); for u in &mut co.forces.units { u.men *= 1.0 - k; } }
}
pub fn incident(rule: &Rules, w: &mut World, h: &HomeRules, i: usize, scale: f64, cause: Option<CauseId>, rng: &mut Rng) -> f64 {
    let q = w.conflict.disputes[i].clone();
    let (a, b) = (w.country(q.by).military.strength(), w.country(q.holder).military.strength());
    let dead = (rule.border.dead[0] * scale * (rule.border.dead[1] * rng.normal()).exp()).clamp(rule.border.dead[2], rule.border.dead[3]);
    let ours = (b / (a + b).max(1e-9)).clamp(rule.border.side[0], rule.border.side[1]);
    let r = place(w, &q);
    let today = w.date;
    w.warfare.spill(r, dead, 0.0);
    loses(rule, w, h, q.by, dead * ours);
    loses(rule, w, h, q.holder, dead * (1.0 - ours));
    ni_nations::shift(w, q.by, q.holder, -(rule.border.shift[0] + rule.border.shift[1] * dead.max(1.0).log10()), rule.border.shift[2]);
    let cause = cause.unwrap_or_else(|| w.cause(None, "cause.conflict.border", args! {"from" => cref(q.by), "to" => cref(q.holder)}, false));
    let x = &mut w.conflict.disputes[i];
    x.clashes += 1;
    x.dead += dead;
    x.year += dead;
    x.last = Some(today);
    x.crisis = Some(today);
    let first = x.opened.is_none() && x.year >= rule.fight.opened;
    if first { x.opened = Some(today); }
    w.emit(Event::new("conflict.clash", (rule.border.loud_clash[0] + rule.border.loud_clash[1] * dead.max(1.0).log10()).min(rule.border.loud_clash[2])).country(q.by).country(q.holder).entity(E::Region(r)).cause(cause).args(args! {"from" => cref(q.by), "to" => cref(q.holder), "region" => E::Region(r), "dead" => dead.round()}));
    dead
}
fn calm(rule: &Rules, w: &mut World, i: usize, hawk: f64, rng: &mut Rng) {
    let q = w.conflict.disputes[i].clone();
    if q.kind == "backing" { return; }
    let odds = (rule.border.calm[0] + w.diplomacy.score(q.by, q.holder) / rule.border.calm[1] - rule.border.calm[2] * hawk + rule.border.calm[3] * (1.0 + q.dead).ln()).clamp(rule.border.calm_range[0], rule.border.calm_range[1]);
    if rng.f() > odds { return; }
    let x = &mut w.conflict.disputes[i];
    (x.weight, x.heat, x.strain) = (rule.border.calm_left[0] * x.weight, rule.border.calm_left[1] * x.heat, 0.0);
    ni_nations::shift(w, q.by, q.holder, rule.border.calm_shift[0], rule.border.calm_shift[1]);
    let cause = q.cause.unwrap_or_else(|| w.cause(None, "cause.conflict.border", args! {"from" => cref(q.by), "to" => cref(q.holder)}, false));
    w.emit(Event::new("conflict.calmed", rule.border.loud_calm).country(q.by).country(q.holder).cause(cause).args(args! {"from" => cref(q.by), "to" => cref(q.holder)}));
}
fn reckon(rule: &Rules, w: &mut World) {
    let last = w.date.plus(-1);
    for x in w.wars.iter().filter(|x| x.until == Some(last)) {
        let decided = matches!(x.outcome.as_deref(), Some("cession" | "capitulation" | "puppet"));
        for q in w.conflict.disputes.iter_mut().filter(|q| x.attackers.contains(&q.by) && x.defenders.contains(&q.holder) || x.attackers.contains(&q.holder) && x.defenders.contains(&q.by)) {
            q.weight *= if decided { rule.border.war_left[0] } else { rule.border.war_left[1] };
            (q.heat, q.strain, q.crisis) = (rule.border.war_heat * q.heat, 0.0, None);
        }
    }
}
fn brew(w: &mut World, ctx: &Ctx, near: &[BTreeSet<CountryId>]) {
    let rule = rules(ctx.data);
    for a in w.country_ids().collect::<Vec<_>>() {
        for b in near[a.i()].iter().copied().filter(|b| *b > a) {
            let hostile = ((rule.border.brew_score[0] - w.diplomacy.score(a, b)) / rule.border.brew_score[1]).clamp(0.0, 1.0);
            if hostile <= 0.0 || !w.country(a).alive() || !w.country(b).alive() || w.conflict.disputes.iter().any(|q| q.by == a && q.holder == b || q.by == b && q.holder == a) { continue; }
            let mut rng = ctx.rng("conflict.brew", (a.0 as u64) << 16 | b.0 as u64);
            if rng.f() > rule.border.brew * hostile { continue; }
            let (by, holder) = if ni_nations::aggression(w, a) > ni_nations::aggression(w, b) { (a, b) } else { (b, a) };
            w.conflict.disputes.push(Quarrel { by, holder, kind: "rivalry".into(), weight: rng.range(rule.border.brew_weight[0], rule.border.brew_weight[1]), ..Default::default() });
        }
    }
}
pub fn month(w: &mut World, ctx: &Ctx, near: &[BTreeSet<CountryId>]) {
    let rule = rules(ctx.data);
    let today = w.date;
    if today.month() == 1 { for q in &mut w.conflict.disputes { if q.year < rule.fight.opened { q.opened = None; } q.year = 0.0; } }
    for i in 0..w.conflict.disputes.len() {
        let q = w.conflict.disputes[i].clone();
        if !w.country(q.by).alive() || !w.country(q.holder).alive() || fighting(w, q.by, q.holder) { let q = &mut w.conflict.disputes[i]; q.strain = 0.0; q.heat *= rule.border.war_cool; q.crisis = None; continue; }
        let mut rng = ctx.rng("conflict.border", (q.by.0 as u64) << 24 | (q.holder.0 as u64) << 4 | q.kind.len() as u64 % 16);
        let hostile = ((rule.border.hostile[0] - w.diplomacy.score(q.by, q.holder)) / rule.border.hostile[1]).clamp(0.0, 1.0);
        let hawk = 0.5 * (ni_nations::aggression(w, q.by) + ni_nations::aggression(w, q.holder));
        let close = if near[q.by.i()].contains(&q.holder) { 1.0 } else if matches!(q.kind.as_str(), "sea" | "rivalry") { rule.border.far[0] } else { rule.border.far[1] };
        let fresh = q.crisis.is_some_and(|d| today.months_since(d) < rule.border.crisis_months);
        let goal = q.weight * hostile * (rule.border.hawk[0] + rule.border.hawk[1] * hawk) * close * if fresh { rule.border.fresh_heat } else { 1.0 };
        let x = &mut w.conflict.disputes[i];
        x.heat += (goal - x.heat) * rule.border.heat_pace;
        x.strain = (x.strain + (rule.border.strain[0] * x.heat - x.strain) * rule.border.strain[1]).clamp(0.0, 1.0);
        let (heat, strain) = (x.heat, x.strain);
        if q.crisis.is_some_and(|d| today.months_since(d) == rule.border.crisis_months) { calm(rule, w, i, hawk, &mut rng); }
        if rng.f() > rule.border.clash * heat * heat.sqrt() * (rule.border.clash_strain + strain) * if fresh { rule.border.fresh_clash } else { 1.0 } { continue; }
        incident(rule, w, home_rules(ctx.data), i, rule.border.scale[0] + rule.border.scale[1] * heat, q.cause.filter(|_| fresh), &mut rng);
    }
    reckon(rule, w);
    brew(w, ctx, near);
    w.conflict.disputes.retain(|q| q.kind != "backing" || q.origin.is_none() || q.crisis.is_some_and(|d| today.months_since(d) < rule.border.backing_months));
    contests(rule, w);
}
fn contests(rule: &Rules, w: &mut World) {
    let new: Vec<(CountryId, CountryId, RegionId)> = w.territory.contests.iter().filter(|c| c.settled.is_none() && !c.regions.is_empty() && !c.basis.lawful()).map(|c| (c.loser, c.holder, c.regions[0])).filter(|x| x.0 != x.1 && !w.conflict.disputes.iter().any(|q| q.by == x.0 && q.holder == x.1 && q.kind == "land")).collect();
    for (by, holder, r) in new { w.conflict.disputes.push(Quarrel { by, holder, region: Some(r), kind: "land".into(), weight: rule.border.land_weight, ..Default::default() }); }
}

pub struct Motive { pub worth: f64, pub win: f64, pub goal: &'static str, pub region: Option<RegionId>, pub parts: Vec<(&'static str, f64)> }
pub fn motive(rule: &Rules, w: &World, d: &GameData, near: &[BTreeSet<CountryId>], me: CountryId, foe: CountryId, q: &Quarrel) -> Option<Motive> {
    if fighting(w, me, foe) || ni_military::nuclear::fear(w, me, foe) > rule.border.nuclear_fear { return None; }
    let ally = |a: CountryId, b: CountryId| w.diplomacy.treaty(a, b, TreatyKind::Alliance) || w.diplomacy.treaty(a, b, TreatyKind::DefensePact);
    if ally(me, foe) { return None; }
    let c = w.country(me);
    let fresh = q.crisis.is_some_and(|d| w.date.months_since(d) < rule.border.motive_months);
    let blood = q.origin.and_then(|id| w.conflict.get(id)).filter(|m| m.alive() && m.against() == me && m.backing.iter().any(|b| b.country == foe && !b.state)).map_or(0.0, |m| (m.toll() / rule.border.blood).min(1.0));
    let defied = w.diplomacy.threats.iter().any(|t| t.from == me && t.to == foe && !t.resolved && w.date >= t.deadline.plus(-1));
    if !fresh && blood < rule.border.blood_from && !defied { return None; }
    let foes = known(w, d, me, foe) + ni_nations::power::guardians(w, d, near, me, foe).0;
    let friend = w.country_ids().filter(|x| *x != me && *x != foe && w.country(*x).military.nukes > 0 && !ally(*x, me)).map(|x| ((w.diplomacy.score(x, foe) - rule.border.friend[0]) / rule.border.friend[1]).clamp(0.0, 1.0) * f64::from(w.diplomacy.score(x, me) < 0.0)).fold(0.0, f64::max);
    let last = w.wars.iter().filter(|x| x.attackers.contains(&me) && x.defenders.contains(&foe) || x.attackers.contains(&foe) && x.defenders.contains(&me)).filter_map(|x| x.until).max();
    let weary = last.map_or(0.0, |d| rule.border.weary[0] * (-f64::from(w.date.months_since(d)) / rule.border.weary[1]).exp());
    let ours = w.country(me).military.strength() * ni_nations::reach(w, near, me, foe);
    let odds = ours / (rule.border.defence * foes).max(1e-6);
    let win = odds.powf(rule.border.win_power) / (1.0 + odds.powf(rule.border.win_power));
    let p = &c.politics;
    let divert = if p.regime.democratic() { rule.border.divert[0] * (rule.border.divert[1] - p.approval).max(0.0) } else { rule.border.divert[2] * (rule.border.divert[3] - p.approval).max(0.0) + rule.border.divert[4] * (rule.border.divert[5] - p.legitimacy).max(0.0) };
    let parts = vec![
        ("why.conflict.claim", rule.border.claim[0] * q.weight * if q.by == me { 1.0 } else { rule.border.claim[1] }), ("why.conflict.blood", (rule.border.year_blood[0] * (1.0 + q.year).ln()).min(rule.border.year_blood[1])), ("why.conflict.rebels", rule.border.rebels * blood), ("why.conflict.defied", if defied { rule.border.defied } else { 0.0 }),
        ("why.conflict.divert", divert), ("why.conflict.fear", rule.border.fear * w.diplomacy.threat(me, foe)), ("why.conflict.leader", rule.border.leader[0] * (ni_nations::aggression(w, me) - rule.border.leader[1])),
        ("why.conflict.peace", if p.regime.democratic() && w.country(foe).politics.regime.democratic() { rule.border.peace[0] } else if p.regime.democratic() { rule.border.peace[1] } else { 0.0 }), ("why.conflict.trade", rule.border.trade * ni_nations::trade_share(w, me, foe)), ("why.conflict.holdings", rule.border.trade * ni_nations::bond::share(w, d, me, foe)), ("why.conflict.supplies", rule.border.trade * ni_nations::bond::need(w, d, me, foe)),
        ("why.conflict.umbrella", if ni_nations::umbrella(w, foe) { rule.border.umbrella[0] } else { rule.border.umbrella[1] * friend }), ("why.conflict.fatigue", -weary), ("why.conflict.pact", if w.diplomacy.treaty(me, foe, TreatyKind::NonAggression) { rule.border.pact } else { 0.0 }), ("why.conflict.busy", rule.border.busy[0] * (w.conflict.of(me).map(|m| m.held + m.toll() / rule.border.busy[1]).sum::<f64>()).min(1.0) - if w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) || x.defenders.contains(&me))) { rule.border.busy[2] } else { 0.0 }),
    ];
    let worth = parts.iter().map(|x| x.1).sum::<f64>();
    let region = q.region.filter(|r| w.owner(*r) == foe && w.country(foe).regions.len() > 1 && w.country(foe).capital != *r);
    Some(Motive { worth, win, goal: if region.is_some() { "regions" } else if blood > rule.border.regime[0] && win > rule.border.regime[1] { "regime" } else { "punish" }, region, parts })
}
fn known(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { ni_nations::known_strength(w, d, me, x) }
