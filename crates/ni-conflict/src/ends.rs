use crate::{facts::*, fight::{self, *}, onset};
use ni_core::prelude::*;
use EntityRef as E;

pub const TERMS: [&str; 4] = ["ceasefire", "power_sharing", "autonomy", "independence"];

pub fn weigh(w: &World, m: &Movement, terms: &str) -> Vec<(&'static str, f64)> {
    let co = w.country(m.against());
    let gain = match (m.band, terms) {
        (Band::Insurgency | Band::Militia, "ceasefire") => 0.12, (Band::Insurgency | Band::Militia, "power_sharing") => 0.5, (Band::Insurgency, "autonomy") => 0.2,
        (Band::Separatist, "ceasefire") => 0.14, (Band::Separatist, "power_sharing") => 0.15, (Band::Separatist, "autonomy") => 0.5, (Band::Separatist, "independence") => 1.3,
        (Band::Jihadist, "ceasefire") => -0.1, (Band::Jihadist, "power_sharing") => 0.05, (Band::Cartel, "ceasefire") => 0.05, _ => 0.0,
    };
    let years = f64::from(w.date.months_since(m.founded)) / 12.0;
    let boss = m.leader.map(|p| w.person(p).traits);
    let guard = guarded(w, m.home);
    vec![
        ("why.conflict.terms", gain), ("why.conflict.refused", -m.grudge), ("why.conflict.distrust", -0.62 + 0.5 * co.politics.legitimacy), ("why.conflict.fatigue", (0.02 * years).min(0.3) + (0.6 * m.recent[0] / m.fighters.max(1.0)).min(0.2)),
        ("why.conflict.pressure", 0.22 * m.odds.min(1.5)), ("why.conflict.odds", -(0.7 * m.held + 0.18 / (1.0 + 5.0 * m.odds))),
        ("why.conflict.patrons", -0.08 * m.backing.iter().filter(|b| !b.state && !b.empty()).count().min(3) as f64), ("why.conflict.leader", boss.map_or(0.0, |t| -0.4 * (0.5 * t.aggression + 0.5 * t.ambition - 0.5))), ("why.conflict.guard", if guard { 0.16 } else { 0.0 }),
    ]
}
pub fn guarded(w: &World, c: CountryId) -> bool { w.orgs.missions.iter().any(|x| x.host == c && x.ended.is_none()) }
pub fn willing(w: &World, m: &Movement, terms: &str) -> f64 { weigh(w, m, terms).iter().map(|x| x.1).sum() }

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

pub fn agree(w: &mut World, i: usize, terms: &str, cause: CauseId) {
    let m = w.conflict.movements[i].clone();
    let today = w.date;
    let big = 50.0 + 8.0 * (m.killed() / 1000.0).max(1.0).log10();
    if terms == "independence" { secede(w, i, cause, Basis::Consent); return; }
    w.emit(told(w, &m, if terms == "ceasefire" { "conflict.ceasefire" } else { "conflict.accord" }, big, cause));
    if let Some(e) = w.events.last_mut() { e.args.insert("terms".into(), json!(format!("#conflict.terms.{terms}"))); }
    let x = &mut w.conflict.movements[i];
    x.phase = Course::Frozen;
    x.since = today;
    x.truce = Some(today);
    x.talks = 0.0;
    if terms != "ceasefire" {
        let guard = guarded(w, m.home).then_some(m.home);
        w.conflict.movements[i].accord = Some(Accord { since: today, terms: terms.into(), kept: 0.5, guard, men: m.fighters });
        if terms == "autonomy" { for b in &m.bases { let level = (w.territory.autonomy(b.region) + 0.45).min(0.9); if w.country(m.home).regions.len() > 1 { ni_nations::territory::acts::grant(w, b.region, level, cause); } } }
        if let Some(v) = w.conflict.excluded.get_mut(&m.home) { *v *= 0.45; }
        let p = &mut w.country_mut(m.home).politics;
        p.legitimacy = (p.legitimacy + 0.03).min(1.0);
    }
}

fn secede(w: &mut World, i: usize, cause: CauseId, basis: Basis) {
    let m = w.conflict.movements[i].clone();
    let regions: Vec<RegionId> = m.bases.iter().filter(|b| b.hold > 0.35 || basis.lawful()).map(|b| b.region).filter(|r| w.owner(*r) == m.home && !w.territory.moving(*r)).collect();
    let co = w.country(m.home);
    let (stuck, soldiers) = (regions.is_empty() || regions.len() >= co.regions.len() || regions.contains(&co.capital), co.military.personnel.max(1.0));
    let today = w.date;
    w.conflict.movements[i].claimed = Some(today);
    if stuck { let x = &mut w.conflict.movements[i]; x.phase = Course::Frozen; x.truce = Some(today); x.since = today; return; }
    let army = (m.fighters / soldiers).clamp(0.01, 0.45);
    let state = m.state.clone().unwrap_or_else(|| m.name.clone());
    ni_nations::territory::queue(w, Handover { kind: Passing::Secession, basis, from: m.home, to: None, state: Some(state), regions, by: None, debt: 0.0, coin: Coin::Keep, army, regime: Some(Regime::Autocracy), support: backing(w.region(m.bases[0].region), &m.bases[0].support), price: 0.0, due: today, cause, ..Default::default() });
    w.conflict.movements[i].phase = Course::State;
    w.conflict.movements[i].since = today;
}
pub fn founded(w: &mut World, ctx: &Ctx, ch: &Change) {
    let Some(i) = w.conflict.movements.iter().position(|m| m.phase == Course::State && m.country.is_none() && m.home == ch.from && m.bases.iter().any(|b| ch.has(b.region))) else { return };
    let (parent, new) = (ch.from, ch.to);
    w.conflict.movements[i].country = Some(new);
    if ch.basis.lawful() { return; }
    let (ours, theirs) = (w.country(parent).military.strength(), w.country(new).military.strength());
    if w.country(parent).alive() && ours > 0.6 * theirs {
        let cause = w.cause(Some(parent), "cause.conflict.secession", args! {"from" => cref(parent), "to" => cref(new)}, false);
        let targets = w.country(new).regions.iter().map(|r| r.id).collect();
        ni_nations::war::declare(w, ctx, parent, new, "regions", targets, cause);
        w.conflict.movements[i].war = w.wars.iter().rposition(|x| x.attackers[0] == parent && x.defenders[0] == new && x.until.is_none()).map(|x| x as u32);
    }
}

pub fn victory(w: &mut World, ctx: &Ctx, i: usize) {
    let m = w.conflict.movements[i].clone();
    let c = m.home;
    let cause = w.cause(None, "cause.conflict.victory", args! {"name" => m.name.clone(), "country" => cref(c)}, false);
    w.emit(told(w, &m, "conflict.victory", 88.0, cause));
    let regime = match m.band { Band::Jihadist => Regime::Theocracy, Band::Militia => Regime::Junta, _ => Regime::Autocracy };
    ni_politics::takeover(w, ctx, c, m.leader, regime, "rebellion", cause);
    let co = w.country_mut(c);
    co.forces.pool += m.fighters * 0.6;
    if let Some(v) = w.conflict.excluded.get_mut(&c) { *v = 0.6 * *v + 0.08; }
    w.conflict.stances.remove(&c);
    close(w, i, End::Victory);
    for b in &m.backing { let k = if b.state { -25.0 } else { 30.0 }; ni_nations::shift(w, b.country, c, k, 0.6); }
}

fn ember(end: End, years: f64) -> f64 {
    match end {
        End::Fading => 0.02 + 0.34 * (-years / 2.7).exp(),
        End::Settlement | End::Disbanded => 0.15 * (-years / 5.0).exp(),
        End::Defeat | End::Secession => 0.045 * (-years / 15.0).exp(),
        End::Victory => 0.05 + 0.2 * (-years / 1.5).exp(),
    }
}
pub fn embers(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let today = w.date;
    let risk = |m: &Movement| onset::risk(ctx.data, &facts[m.home.i()], m.band);
    let cold: Vec<f64> = w.conflict.movements.iter().filter(|m| m.end.is_some() && m.opened.is_some() && m.band.rebel()).map(risk).collect();
    let mean = cold.iter().sum::<f64>() / cold.len().max(1) as f64;
    for i in 0..w.conflict.movements.len() {
        let m = &w.conflict.movements[i];
        let (Some(end), Some(since)) = (m.end, m.ended.filter(|d| *d < today)) else { continue };
        if m.alive() || m.spent || m.opened.is_none() || !m.band.rebel() || !w.country(m.home).alive() { continue; }
        let years = f64::from(today.months_since(since)) / 12.0;
        if years > 20.0 { continue; }
        let mut rng = ctx.rng("conflict.ember", m.id as u64);
        if rng.f() > ember(end, years) / 12.0 * (facts[m.home.i()].shock + 0.5 * (risk(m) - mean)).exp().clamp(0.1, 3.0) { continue; }
        let bases: Vec<Base> = m.bases.iter().filter(|b| w.owner(b.region) == m.home && w.region(b.region).occupied_by.is_none()).cloned().collect();
        if bases.is_empty() { continue; }
        let (men, home, cause) = ((m.peak * rng.range(0.15, 0.45)).clamp(200.0, 5000.0), m.home, m.cause);
        if end == End::Victory {
            w.conflict.movements[i].spent = true;
            let r = bases[0].region;
            let cause = w.cause(None, "cause.conflict.insurgency", args! {"country" => cref(home), "region" => E::Region(r)}, false);
            onset::found(w, ctx, Band::Insurgency, home, vec![r], men, 0.35, cause, &mut rng);
            continue;
        }
        let appeal = onset::appeal(m.band);
        let x = &mut w.conflict.movements[i];
        (x.phase, x.end, x.ended, x.since, x.cause) = (Course::Cells, None, None, today, cause);
        (x.truce, x.accord, x.talks, x.quiet, x.warned) = (None, None, 0.0, 0, 0);
        (x.fighters, x.peak, x.funded, x.beaten, x.held) = (men, men.max(0.5 * x.peak), 0.8, 0.0, 0.0);
        x.tempo = fight::TEMPO * rng.normal();
        x.recent = [0.0; 3];
        x.bases = bases.into_iter().map(|b| Base { hold: 0.0, support: appeal.map(|a| 0.2 * a), ..b }).collect();
    }
}
pub fn month(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let today = w.date;
    for i in 0..w.conflict.movements.len() {
        let m = w.conflict.movements[i].clone();
        if !m.alive() { continue; }
        if m.phase == Course::State {
            let Some(new) = m.country else { if today.months_since(m.since) > 6 { w.conflict.movements[i].phase = Course::Frozen; } continue };
            let busy = m.war.is_some_and(|k| w.wars[k as usize].until.is_none());
            if !w.country(new).alive() { w.emit(told(w, &m, "conflict.crushed", 60.0, m.cause)); close(w, i, End::Defeat); }
            else if !busy && today.months_since(m.since) >= 24 { w.emit(told(w, &m, "conflict.seceded", 70.0, m.cause)); close(w, i, End::Secession); }
            continue;
        }
        let f = &facts[m.against().i()];
        let s = w.conflict.stances.get(&m.against()).copied().unwrap_or_default();
        let mut rng = ctx.rng("conflict.end", m.id as u64);
        if m.band == Band::Militia && m.foe.is_none() { mutiny(w, i, facts, &s, &mut rng); continue; }
        if m.band == Band::Mercenary { if m.fighters < 150.0 { close(w, i, End::Disbanded); } continue; }
        if m.phase == Course::Frozen {
            if let Some(a) = &m.accord {
                let co = w.country(m.home);
                let guard = guarded(w, m.home);
                let kept = a.kept + (0.25 * (1.0 - f.weak) + 0.45 * co.politics.legitimacy + 0.2 * co.politics.stability + if guard { 0.14 } else { 0.0 } - 0.32 - 0.1 * f.shock.max(0.0)) * 0.08 + 0.03 * rng.normal();
                let x = &mut w.conflict.movements[i];
                x.accord.as_mut().unwrap().kept = kept;
                x.fighters = (x.fighters - a.men * 0.04).max(a.men * 0.05);
                for b in &mut x.bases { b.hold *= 0.9; }
                if kept < 0.2 { resume(w, i, "conflict.accord_broken"); }
                else if today.months_since(a.since) >= 24 { w.emit(told(w, &m, "conflict.settled", 58.0, m.cause)); close(w, i, End::Settlement); }
                continue;
            }
            let strong = f.army() > 1.4 * m.fighters * edge(&m);
            let age = f64::from(today.months_since(m.truce.unwrap_or(m.since))) / 12.0;
            let slip = 0.012 / (1.0 + age / 4.0) * (1.0 + f.shock).clamp(0.3, 3.0) + if s.approach == Strategy::Force && strong { 0.05 } else { 0.0 };
            if rng.f() < slip { resume(w, i, "conflict.resumed"); }
            else if m.foe.is_none() && today.months_since(m.truce.unwrap_or(today)) > 180 && m.held < 0.03 && m.fighters < 3000.0 { w.emit(told(w, &m, "conflict.faded", 40.0, m.cause)); close(w, i, End::Fading); }
            continue;
        }
        let capital = w.country(m.home).capital;
        let center = m.base(capital).map_or(0.0, |b| b.hold);
        let ours = m.fighters * edge(&m);
        let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops * facts[b.country.i()].quality.min(1.6) * 1.8).sum();
        if m.foe.is_none() && m.band != Band::Cartel && m.band != Band::Separatist && center > 0.42 && m.odds < 0.35 && guests < ours && today.months_since(m.since) > 3 { victory(w, ctx, i); continue; }
        if m.band == Band::Separatist && m.claimed.is_none() && w.country(m.home).regions.len() > 1 {
            let hold = m.bases.iter().map(|b| b.hold).sum::<f64>() / m.bases.len() as f64;
            if hold > 0.6 && today.months_since(m.founded) > 12 { let cause = w.cause(None, "cause.conflict.separatist", args! {"country" => cref(m.home), "region" => E::Region(m.bases[0].region)}, false); w.emit(told(w, &m, "conflict.declared", 80.0, cause)); secede(w, i, cause, Basis::Declaration); continue; }
        }
        let broken = m.opened.is_some() && m.beaten > 0.4 && m.odds > 3.0 && m.held < 0.02 && m.fighters < 0.35 * m.peak && rng.f() < 0.06;
        let spent = broken || m.fighters < 40.0 || m.quiet >= 14 && m.fighters < 1500.0 || m.quiet >= 48;
        if !spent { continue; }
        let end = if m.odds > 1.2 && m.beaten > 0.4 || m.odds > 3.0 && (s.approach == Strategy::Force || m.peak > 6.0 * m.fighters.max(1.0) && m.atrocities + f64::from(m.leader.is_none()) > 0.0 && s.effort > 0.25) { End::Defeat } else { End::Fading };
        if m.opened.is_some() { w.emit(told(w, &m, if end == End::Defeat { "conflict.crushed" } else { "conflict.faded" }, 46.0, m.cause)); }
        close(w, i, end);
    }
    if w.conflict.movements.len() > 400 { let old = today.plus(-240); w.conflict.movements.retain(|m| m.alive() || m.opened.is_some() && m.ended.is_some_and(|e| e > old)); }
}
pub fn resume(w: &mut World, i: usize, key: &str) {
    let today = w.date;
    let x = &mut w.conflict.movements[i];
    x.phase = Course::Insurgency;
    x.since = today;
    x.accord = None;
    x.truce = None;
    x.talks = 0.0;
    x.quiet = 0;
    let m = x.clone();
    let e = told(w, &m, key, 60.0, m.cause);
    w.emit(e);
}
fn mutiny(w: &mut World, i: usize, facts: &[Facts], s: &Counter, rng: &mut Rng) {
    let m = w.conflict.movements[i].clone();
    let f = &facts[m.home.i()];
    if m.fighters < 120.0 { close(w, i, End::Disbanded); return; }
    if s.militias < 0.05 && m.funded < 0.5 && m.fighters > 600.0 && rng.f() < 0.2 * f.weak {
        let x = &mut w.conflict.movements[i];
        x.band = Band::Cartel;
        x.fighters *= 0.5;
        x.phase = Course::Cells;
        w.emit(told(w, &m, "conflict.militia_crime", 48.0, m.cause));
        return;
    }
    let boss = m.leader.map_or(0.5, |p| w.person(p).traits.ambition * 0.6 + (1.0 - w.person(p).traits.loyalty) * 0.4);
    let power = m.fighters * edge(&m) / f.army().max(1.0);
    let co = w.country(m.home);
    let push = 0.07 * (power - 0.3).max(0.0) * (0.3 + boss) * (0.4 + (0.45 - co.politics.legitimacy).max(0.0) * 2.0 + (1.0 - m.funded));
    let x = &mut w.conflict.movements[i];
    x.talks = (x.talks + push - 0.004).max(0.0);
    if x.talks < 1.0 { return; }
    x.talks = 0.0;
    x.band = Band::Insurgency;
    x.phase = Course::Insurgency;
    x.opened = Some(w.date);
    x.since = w.date;
    for b in &mut x.bases { b.hold = b.hold.max(0.15); }
    if let Some(p) = x.leader { w.person_mut(p).opinion.insert(cref(m.home), -0.8); }
    if let Some(s) = w.conflict.stances.get_mut(&m.home) { s.militias = 0.0; }
    let cause = w.cause(None, "cause.conflict.mutiny", args! {"name" => m.name.clone(), "country" => cref(m.home)}, false);
    w.conflict.movements[i].cause = cause;
    w.emit(told(w, &m, "conflict.mutiny", 80.0, cause));
}
