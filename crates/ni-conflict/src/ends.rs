use crate::{rules::{Rules, rules}, book::*, facts::*, fight::*, onset};
use ni_core::prelude::*;
use EntityRef as E;

pub const TERMS: [&str; 4] = ["ceasefire", "power_sharing", "autonomy", "independence"];

pub fn weigh(rule: &Rules, w: &World, m: &Movement, terms: &str) -> Vec<(&'static str, f64)> {
    let co = w.country(m.against());
    let gain = TERMS.iter().position(|t| *t == terms).map_or(0.0, |k| rule.ends.gain.of(m.band)[k]);
    let years = f64::from(w.date.months_since(m.founded)) / 12.0;
    let boss = m.leader.map(|p| w.person(p).traits);
    let guard = guarded(w, m.home);
    vec![
        ("why.conflict.terms", gain), ("why.conflict.refused", -m.grudge), ("why.conflict.distrust", rule.ends.distrust[0] + rule.ends.distrust[1] * co.politics.legitimacy), ("why.conflict.fatigue", (rule.ends.fatigue[0] * years).min(rule.ends.fatigue[1]) + (rule.ends.fatigue[2] * m.recent[0] / m.fighters.max(1.0)).min(rule.ends.fatigue[3])),
        ("why.conflict.pressure", rule.ends.pressure[0] * m.odds.min(rule.ends.pressure[1])), ("why.conflict.odds", -(rule.ends.chances[0] * m.held + rule.ends.chances[1] / (1.0 + rule.ends.chances[2] * m.odds))),
        ("why.conflict.patrons", rule.ends.patrons * m.backing.iter().filter(|b| !b.state && !b.empty()).count().min(rule.ends.patrons_most) as f64), ("why.conflict.leader", boss.map_or(0.0, |t| rule.ends.leader[0] * (rule.ends.leader[1] * t.aggression + rule.ends.leader[2] * t.ambition - rule.ends.leader[3]))), ("why.conflict.guard", if guard { rule.ends.guard } else { 0.0 }),
    ]
}
pub fn guarded(w: &World, c: CountryId) -> bool { w.orgs.missions.iter().any(|x| x.host == c && x.ended.is_none()) }
pub fn willing(rule: &Rules, w: &World, m: &Movement, terms: &str) -> f64 { weigh(rule, w, m, terms).iter().map(|x| x.1).sum() }

pub fn told(w: &World, m: &Movement, key: &str, big: f64, cause: CauseId) -> Event {
    let years = (f64::from(w.date.months_since(m.opened.unwrap_or(m.founded))) / 12.0).round();
    Event::new(key, big).country(m.home).entity(E::Region(m.bases[0].region)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(m.home), "region" => E::Region(m.bases[0].region), "years" => years, "dead" => (m.killed() / 100.0).round() * 100.0})
}
pub fn close(w: &mut World, i: usize, end: End) {
    let today = w.date;
    let m = &mut w.conflict.movements[i];
    m.phase = Course::Over;
    m.ended = Some(today);
    m.since = today;
    m.end = Some(end);
    m.backing.clear();
    let (home, acc, r) = (m.home, m.acc, m.bases[0].region);
    let c = w.country_mut(home);
    let left = c.econ.ledger.balance(acc);
    if let Some(a) = c.regions.iter().find(|x| x.id == r).or(c.regions.first()).map(|x| x.groups[GroupKind::Jobless.i()].acc) { c.econ.ledger.pay(acc, a, left, Flow::Other); }
}

pub fn agree(rule: &Rules, w: &mut World, i: usize, terms: &str, cause: CauseId) {
    let m = w.conflict.movements[i].clone();
    let today = w.date;
    let big = rule.ends.loud_agree[0] + rule.ends.loud_agree[1] * (m.killed() / rule.ends.loud_agree[2]).max(1.0).log10();
    if terms == "independence" { secede(rule, w, i, cause, Basis::Consent); return; }
    w.emit(told(w, &m, if terms == "ceasefire" { "conflict.ceasefire" } else { "conflict.accord" }, big, cause));
    if let Some(e) = w.events.last_mut() { e.args.insert("terms".into(), json!(format!("#conflict.terms.{terms}"))); }
    let x = &mut w.conflict.movements[i];
    x.phase = Course::Frozen;
    x.since = today;
    x.truce = Some(today);
    x.talks = 0.0;
    if terms != "ceasefire" {
        let guard = guarded(w, m.home).then_some(m.home);
        w.conflict.movements[i].accord = Some(Accord { since: today, terms: terms.into(), kept: rule.ends.accord, guard, men: m.fighters });
        if terms == "autonomy" { for b in &m.bases { let level = (w.territory.autonomy(b.region) + rule.ends.autonomy[0]).min(rule.ends.autonomy[1]); if w.country(m.home).regions.len() > 1 { ni_nations::territory::acts::grant(w, b.region, level, cause); } } }
        if let Some(v) = w.conflict.excluded.get_mut(&m.home) { *v *= rule.ends.excluded; }
        let p = &mut w.country_mut(m.home).politics;
        p.legitimacy = (p.legitimacy + rule.ends.legitimacy).min(1.0);
    }
}

fn secede(rule: &Rules, w: &mut World, i: usize, cause: CauseId, basis: Basis) {
    let m = w.conflict.movements[i].clone();
    let regions: Vec<RegionId> = m.bases.iter().filter(|b| b.hold > rule.ends.secede_hold || basis.lawful()).map(|b| b.region).filter(|r| w.owner(*r) == m.home && !w.territory.moving(*r)).collect();
    let co = w.country(m.home);
    let (stuck, soldiers) = (regions.is_empty() || regions.len() >= co.regions.len() || regions.contains(&co.capital), co.military.personnel.max(1.0));
    let today = w.date;
    w.conflict.movements[i].claimed = Some(today);
    if stuck { let x = &mut w.conflict.movements[i]; x.phase = Course::Frozen; x.truce = Some(today); x.since = today; return; }
    let army = (m.fighters / soldiers).clamp(rule.ends.army[0], rule.ends.army[1]);
    let state = m.state.clone().unwrap_or_else(|| m.name.clone());
    ni_nations::territory::queue(w, Handover { kind: Passing::Secession, basis, from: m.home, to: None, state: Some(state), regions, by: None, debt: 0.0, coin: Coin::Keep, army, regime: Some(Regime::Autocracy), support: backing(w.region(m.bases[0].region), &m.bases[0].support), price: 0.0, due: today, cause, ..Default::default() });
    w.conflict.movements[i].phase = Course::State;
    w.conflict.movements[i].since = today;
}
pub fn founded(w: &mut World, ctx: &Ctx, ch: &Change) {
    let rule = rules(ctx.data);
    let Some(i) = w.conflict.movements.iter().position(|m| m.phase == Course::State && m.country.is_none() && m.home == ch.from && m.bases.iter().any(|b| ch.has(b.region))) else { return };
    let (parent, new) = (ch.from, ch.to);
    w.conflict.movements[i].country = Some(new);
    if ch.basis.lawful() { return; }
    let (ours, theirs) = (w.country(parent).military.strength(), w.country(new).military.strength());
    if w.country(parent).alive() && ours > rule.ends.war_ratio * theirs {
        let cause = w.cause(Some(parent), "cause.conflict.secession", args! {"from" => cref(parent), "to" => cref(new)}, false);
        let targets = w.country(new).regions.iter().map(|r| r.id).collect();
        ni_nations::war::declare(w, ctx, parent, new, "regions", targets, cause);
        w.conflict.movements[i].war = w.wars.iter().rposition(|x| x.attackers[0] == parent && x.defenders[0] == new && x.until.is_none()).map(|x| x as u32);
    }
}

pub fn victory(w: &mut World, ctx: &Ctx, i: usize) {
    let rule = rules(ctx.data);
    let m = w.conflict.movements[i].clone();
    let c = m.home;
    let cause = w.cause(None, "cause.conflict.victory", args! {"name" => m.name.clone(), "country" => cref(c)}, false);
    w.emit(told(w, &m, "conflict.victory", rule.ends.loud_victory, cause));
    let regime = match m.band { Band::Jihadist => Regime::Theocracy, Band::Militia => Regime::Junta, _ => Regime::Autocracy };
    ni_politics::takeover(w, ctx, c, m.leader, regime, "rebellion", cause);
    let co = w.country_mut(c);
    co.forces.pool += m.fighters * rule.ends.victory_men;
    if let Some(v) = w.conflict.excluded.get_mut(&c) { *v = rule.ends.victory_excluded[0] * *v + rule.ends.victory_excluded[1]; }
    w.conflict.stances.remove(&c);
    close(w, i, End::Victory);
    for b in &m.backing { let k = if b.state { rule.ends.victory_shift[0] } else { rule.ends.victory_shift[1] }; ni_nations::shift(w, b.country, c, k, rule.ends.victory_shift[2]); }
}

fn ember(b: &Recurrence, end: End, years: f64) -> f64 {
    match end { End::Fading => &b.fading, End::Settlement | End::Disbanded => &b.agreement, End::Defeat | End::Secession => &b.government, End::Victory => &b.rebels }.at(years)
}
pub fn embers(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    let today = w.date;
    let risk = |m: &Movement| onset::risk(ctx.data, &facts[m.home.i()], m.band);
    let cold: Vec<f64> = w.conflict.movements.iter().filter(|m| m.end.is_some() && m.opened.is_some() && m.band.rebel()).map(risk).collect();
    let mean = cold.iter().sum::<f64>() / cold.len().max(1) as f64;
    for i in 0..w.conflict.movements.len() {
        let m = &w.conflict.movements[i];
        let (Some(end), Some(since)) = (m.end, m.ended.filter(|d| *d < today)) else { continue };
        if m.alive() || m.spent || m.opened.is_none() || !m.band.rebel() || !w.country(m.home).alive() { continue; }
        let years = f64::from(today.months_since(since)) / 12.0;
        if years > rule.ends.ember_years { continue; }
        let mut rng = ctx.rng("conflict.ember", m.id as u64);
        if rng.f() > ember(&book(ctx.data).again, end, years) / 12.0 * (facts[m.home.i()].shock + rule.ends.ember_risk * (risk(m) - mean)).exp().clamp(rule.ends.ember_range[0], rule.ends.ember_range[1]) { continue; }
        let bases: Vec<Base> = m.bases.iter().filter(|b| w.owner(b.region) == m.home && w.region(b.region).occupied_by.is_none()).cloned().collect();
        if bases.is_empty() { continue; }
        let (men, home, cause) = ((m.peak * rng.range(rule.ends.ember_men[0], rule.ends.ember_men[1])).clamp(rule.ends.ember_men[2], rule.ends.ember_men[3]), m.home, m.cause);
        if end == End::Victory {
            w.conflict.movements[i].spent = true;
            let r = bases[0].region;
            let cause = w.cause(None, "cause.conflict.insurgency", args! {"country" => cref(home), "region" => E::Region(r)}, false);
            onset::found(w, ctx, Band::Insurgency, home, vec![r], men, rule.start.arms, cause, &mut rng);
            continue;
        }
        let appeal = onset::appeal(rule, m.band);
        let x = &mut w.conflict.movements[i];
        (x.phase, x.end, x.ended, x.since, x.cause) = (Course::Cells, None, None, today, cause);
        (x.truce, x.accord, x.talks, x.quiet, x.warned) = (None, None, 0.0, 0, 0);
        (x.fighters, x.peak, x.funded, x.beaten, x.held) = (men, men.max(rule.ends.ember_peak * x.peak), rule.ends.ember_funded, 0.0, 0.0);
        x.tempo = rule.fight.tempo * rng.normal();
        x.recent = [0.0; 3];
        x.bases = bases.into_iter().map(|b| Base { hold: 0.0, support: appeal.map(|a| rule.start.old_support * a), ..b }).collect();
    }
}
pub fn month(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    let today = w.date;
    for i in 0..w.conflict.movements.len() {
        let m = w.conflict.movements[i].clone();
        if !m.alive() { continue; }
        if m.phase == Course::State {
            let Some(new) = m.country else { if today.months_since(m.since) > rule.ends.state_months { w.conflict.movements[i].phase = Course::Frozen; } continue };
            let busy = m.war.is_some_and(|k| w.wars[k as usize].until.is_none());
            if !w.country(new).alive() { w.emit(told(w, &m, "conflict.crushed", rule.ends.loud_crushed[0], m.cause)); close(w, i, End::Defeat); }
            else if !busy && today.months_since(m.since) >= rule.ends.settle_months { w.emit(told(w, &m, "conflict.seceded", rule.ends.loud_seceded, m.cause)); close(w, i, End::Secession); }
            continue;
        }
        let f = &facts[m.against().i()];
        let s = w.conflict.stances.get(&m.against()).copied().unwrap_or_default();
        let mut rng = ctx.rng("conflict.end", m.id as u64);
        if m.band == Band::Militia && m.foe.is_none() { mutiny(rule, w, i, facts, &s, &mut rng); continue; }
        if m.band == Band::Mercenary { if m.fighters < rule.ends.hired_least { close(w, i, End::Disbanded); } continue; }
        if m.phase == Course::Frozen {
            if let Some(a) = &m.accord {
                let co = w.country(m.home);
                let guard = guarded(w, m.home);
                let kept = a.kept + (rule.ends.kept[0] * (1.0 - f.weak) + rule.ends.kept[1] * co.politics.legitimacy + rule.ends.kept[2] * co.politics.stability + if guard { rule.ends.kept[3] } else { 0.0 } - rule.ends.kept[4] - rule.ends.kept[5] * f.shock.max(0.0)) * rule.ends.kept_pace + rule.ends.kept_noise * rng.normal();
                let x = &mut w.conflict.movements[i];
                x.accord.as_mut().unwrap().kept = kept;
                x.fighters = (x.fighters - a.men * rule.ends.disarm[0]).max(a.men * rule.ends.disarm[1]);
                for b in &mut x.bases { b.hold *= rule.ends.disarm_hold; }
                if kept < rule.ends.broken_accord { resume(rule, w, i, "conflict.accord_broken"); }
                else if today.months_since(a.since) >= rule.ends.settle_months { w.emit(told(w, &m, "conflict.settled", rule.ends.loud_settled, m.cause)); close(w, i, End::Settlement); }
                continue;
            }
            let strong = f.army() > rule.ends.strong * m.fighters * edge(rule, &m);
            let age = f64::from(today.months_since(m.truce.unwrap_or(m.since))) / 12.0;
            let slip = rule.ends.slip[0] / (1.0 + age / rule.ends.slip[1]) * (1.0 + f.shock).clamp(rule.ends.slip_range[0], rule.ends.slip_range[1]) + if s.approach == Strategy::Force && strong { rule.ends.slip_force } else { 0.0 };
            if rng.f() < slip { resume(rule, w, i, "conflict.resumed"); }
            else if m.foe.is_none() && today.months_since(m.truce.unwrap_or(today)) > rule.ends.freeze_months && m.held < rule.ends.freeze_held && m.fighters < rule.ends.freeze_men { w.emit(told(w, &m, "conflict.faded", rule.ends.loud_faded, m.cause)); close(w, i, End::Fading); }
            continue;
        }
        let capital = w.country(m.home).capital;
        let center = m.base(capital).map_or(0.0, |b| b.hold);
        let ours = m.fighters * edge(rule, &m);
        let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops * facts[b.country.i()].quality.min(rule.fight.guest_quality[1]) * rule.fight.guest_worth).sum();
        if m.foe.is_none() && m.band != Band::Cartel && m.band != Band::Separatist && center > rule.ends.win[0] && m.odds < rule.ends.win[1] && guests < ours && today.months_since(m.since) > rule.ends.win_months { victory(w, ctx, i); continue; }
        if m.band == Band::Separatist && m.claimed.is_none() && w.country(m.home).regions.len() > 1 {
            let hold = m.bases.iter().map(|b| b.hold).sum::<f64>() / m.bases.len() as f64;
            if hold > rule.ends.declare_hold && today.months_since(m.founded) > rule.ends.declare_months { let cause = w.cause(None, "cause.conflict.separatist", args! {"country" => cref(m.home), "region" => E::Region(m.bases[0].region)}, false); w.emit(told(w, &m, "conflict.declared", rule.ends.loud_declared, cause)); secede(rule, w, i, cause, Basis::Declaration); continue; }
        }
        let broken = m.opened.is_some() && m.beaten > rule.ends.beaten && m.odds > rule.ends.broken[0] && m.held < rule.ends.broken[1] && m.fighters < rule.ends.broken[2] * m.peak && rng.f() < rule.ends.broken[3];
        let spent = broken || m.fighters < rule.ends.spent_men || m.quiet >= rule.ends.quiet_months[0] && m.fighters < rule.ends.quiet_men || m.quiet >= rule.ends.quiet_months[1];
        if !spent { continue; }
        let end = if m.odds > rule.ends.defeat[0] && m.beaten > rule.ends.beaten || m.odds > rule.ends.broken[0] && (s.approach == Strategy::Force || m.peak > rule.ends.defeat[1] * m.fighters.max(1.0) && m.atrocities + f64::from(m.leader.is_none()) > 0.0 && s.effort > rule.ends.defeat[2]) { End::Defeat } else { End::Fading };
        if m.opened.is_some() { w.emit(told(w, &m, if end == End::Defeat { "conflict.crushed" } else { "conflict.faded" }, rule.ends.loud_crushed[1], m.cause)); }
        close(w, i, end);
    }
    if w.conflict.movements.len() > 400 { let old = today.plus(-240); w.conflict.movements.retain(|m| m.alive() || m.opened.is_some() && m.ended.is_some_and(|e| e > old)); }
}
pub fn resume(rule: &Rules, w: &mut World, i: usize, key: &str) {
    let today = w.date;
    let x = &mut w.conflict.movements[i];
    x.phase = Course::Insurgency;
    x.since = today;
    x.accord = None;
    x.truce = None;
    x.talks = 0.0;
    x.quiet = 0;
    let m = x.clone();
    let e = told(w, &m, key, rule.ends.loud_resumed, m.cause);
    w.emit(e);
}
fn mutiny(rule: &Rules, w: &mut World, i: usize, facts: &[Facts], s: &Counter, rng: &mut Rng) {
    let m = w.conflict.movements[i].clone();
    let f = &facts[m.home.i()];
    if m.fighters < rule.ends.militia_least { close(w, i, End::Disbanded); return; }
    if s.militias < rule.mind.militia_none && m.funded < rule.ends.crime[0] && m.fighters > rule.ends.crime[1] && rng.f() < rule.ends.crime[2] * f.weak {
        let x = &mut w.conflict.movements[i];
        x.band = Band::Cartel;
        x.fighters *= rule.ends.crime_men;
        x.phase = Course::Cells;
        w.emit(told(w, &m, "conflict.militia_crime", rule.ends.loud_crime, m.cause));
        return;
    }
    let boss = m.leader.map_or(rule.ends.boss[0], |p| w.person(p).traits.ambition * rule.ends.boss[1] + (1.0 - w.person(p).traits.loyalty) * rule.ends.boss[2]);
    let power = m.fighters * edge(rule, &m) / f.army().max(1.0);
    let co = w.country(m.home);
    let push = rule.ends.mutiny[0] * (power - rule.ends.mutiny[1]).max(0.0) * (rule.ends.mutiny[2] + boss) * (rule.ends.mutiny[3] + (rule.ends.mutiny[4] - co.politics.legitimacy).max(0.0) * rule.ends.mutiny[5] + (1.0 - m.funded));
    let x = &mut w.conflict.movements[i];
    x.talks = (x.talks + push - rule.ends.mutiny_ease).max(0.0);
    if x.talks < 1.0 { return; }
    x.talks = 0.0;
    x.band = Band::Insurgency;
    x.phase = Course::Insurgency;
    x.opened = Some(w.date);
    x.since = w.date;
    for b in &mut x.bases { b.hold = b.hold.max(rule.ends.mutiny_hold); }
    if let Some(p) = x.leader { w.person_mut(p).opinion.insert(cref(m.home), rule.onset.leader_opinion); }
    if let Some(s) = w.conflict.stances.get_mut(&m.home) { s.militias = 0.0; }
    let cause = w.cause(None, "cause.conflict.mutiny", args! {"name" => m.name.clone(), "country" => cref(m.home)}, false);
    w.conflict.movements[i].cause = cause;
    w.emit(told(w, &m, "conflict.mutiny", rule.ends.loud_mutiny, cause));
}
