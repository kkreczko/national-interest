use crate::{arsenal, book::*};
use ni_core::prelude::*;

pub const LAUNCHER: f64 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow { Tactical, Counterforce, Cities }

pub fn temper(w: &World, c: CountryId) -> f64 {
    let x = w.country(c);
    let lead = w.people.get(x.politics.leader().i()).map_or(0.4, |p| p.traits.aggression);
    let regime = match x.politics.regime { r if r.democratic() => 0.12, Regime::OneParty | Regime::AbsoluteMonarchy => 0.4, _ => 0.6 };
    0.5 * lead + 0.5 * regime
}

pub fn knows(c: &Country) -> bool { c.tech.year("nuclear") >= 1960.0 }
pub fn designed(c: &Country) -> bool { c.tech.has("atomic_bomb") }
pub fn progress(c: &Country) -> f64 { 0.6 * c.forces.arsenal.material + if designed(c) { 0.4 } else { 0.0 } }
pub fn publish(c: &mut Country) {
    if c.military.nukes > 0 { c.forces.arsenal.material = 1.0; c.forces.arsenal.signs = 1.0; return; }
    let now = progress(c);
    c.military.nuke_program = now;
    let a = &mut c.forces.arsenal;
    a.shown = now;
    a.signs = (0.15 + 0.6 * a.material).min(0.9) * f64::from(a.material > 0.02);
}
pub fn absorb(c: &mut Country) {
    if !c.forces.armed || c.military.nukes > 0 { return; }
    let d = c.military.nuke_program - c.forces.arsenal.shown;
    let bump = designed(c) && (c.military.nuke_program - 0.9).abs() < 1e-9;
    if d.abs() > 1e-9 && !bump { let a = &mut c.forces.arsenal; a.material = (a.material + d / 0.6).clamp(0.0, 1.0); }
    publish(c);
}
pub fn enrich(c: &mut Country, usd: f64) -> bool {
    absorb(c);
    let craft = age(c.tech.year("nuclear")).clamp(0.3, 1.5);
    let step = usd / 25_000.0 * (0.4 + 0.8 * c.society.education) * craft / 0.6;
    let a = &mut c.forces.arsenal;
    a.material = (a.material + step).min(1.0);
    let ready = a.material >= 1.0 && designed(c);
    if ready { c.military.nukes = 4; c.military.nuke_reliability = 0.55; c.military.nuke_program = 1.0; }
    publish(c);
    ready
}
pub fn obstacle(c: &Country) -> Option<&'static str> {
    if c.military.nukes > 0 { Some("we already have an arsenal") }
    else if !knows(c) { Some("our nuclear science is too weak: research nuclear technology first") }
    else if c.forces.arsenal.material >= 1.0 && !designed(c) { Some("we already have the material but no warhead design: the “atomic bomb” breakthrough is needed in research") }
    else { None }
}

pub struct Survival { pub total: f64, pub left: f64, pub delivered: f64 }
pub fn survival(w: &World, d: CountryId, a: CountryId) -> Survival {
    let (x, y) = (w.country(d), w.country(a));
    let n = x.military.nukes as f64;
    if n < 1.0 { return Survival { total: 0.0, left: 0.0, delivered: 0.0 }; }
    let q = &x.forces.arsenal;
    let sum: f64 = q.legs.iter().sum::<f64>().max(1e-9);
    let leg = |i: usize| n * q.legs[i] / sum;
    let near = apart(w, x.capital, y.capital);
    let aim = (0.3 + 0.25 * age(y.tech.year("missiles")) + 0.12 * (age(y.tech.year("sensors")) - 1.0)).clamp(0.15, 0.85);
    let deep = if near < 3000.0 || y.tech.has("icbm") { 1.0 } else { 0.15 };
    let hammer = y.military.nukes as f64 * y.military.nuke_reliability * deep * 0.5 + 6.0 * (y.forces.stores[0] / 400.0).min(1.5);
    let alert = q.alert.min(3) as f64;
    let warned = if q.doctrine == Doctrine::Warning { 0.18 * alert } else { 0.05 * alert };
    let field = |m: f64, sites: f64, hard: f64| if m <= 0.0 { 0.0 } else { m * (1.0 - (aim * (1.0 - hard) * (hammer / (1.6 * sites.max(1.0))).min(1.0)) * (1.0 - warned)) };
    let sites = leg(0) / LAUNCHER + 4.0;
    let land = field(leg(0), sites, 0.12 + 0.1 * age(x.tech.year("missiles")).min(2.0));
    let out = if q.boats >= 1.0 { ((0.3 + 0.17 * alert) * (q.boats / 3.0).min(1.0)).min(0.85) } else { 0.0 };
    let hunt = { let s: f64 = y.forces.fleets.iter().map(|f| f.ships[1] * age(f.year)).sum(); 0.3 * s / (s + 30.0 * age(x.tech.year("naval"))) };
    let sea = leg(1) * (out * (1.0 - hunt) + (1.0 - out) * (1.0 - aim).powi(2) * 0.3);
    let sky = field(leg(2), 6.0, 0.05 + 0.2 * alert);
    let small = field(leg(3), 8.0, 0.2);
    let left = land + sea + sky + 0.4 * small;
    let far = if near < 2500.0 || x.tech.has("icbm") || q.legs[1] > 0.05 { 1.0 } else { (1.0 - near / 9000.0).clamp(0.05, 0.8) };
    let delivered = left * x.military.nuke_reliability * far * (1.0 - arsenal::shield(y) * (60.0 / (left * 0.4 + 60.0)));
    Survival { total: n, left, delivered }
}
pub fn dread(x: f64) -> f64 { 1.0 - (-x / 6.0).exp() }
pub fn fear(w: &World, me: CountryId, foe: CountryId) -> f64 {
    let own = dread(survival(w, foe, me).delivered);
    let roof = w.countries.iter().filter(|p| p.id != me && p.id != foe && p.military.nukes > 0 && [TreatyKind::Alliance, TreatyKind::DefensePact].into_iter().any(|k| w.diplomacy.treaty(p.id, foe, k)))
        .map(|p| dread(survival(w, p.id, me).delivered) * (0.45 + 0.35 * (w.diplomacy.score(p.id, foe) / 100.0).max(0.0) + 0.1 * p.forces.arsenal.alert.min(2) as f64) * if w.diplomacy.treaty(p.id, me, TreatyKind::Alliance) { 0.3 } else { 1.0 }).fold(0.0, f64::max);
    own.max(roof)
}
pub fn mutual(w: &World, a: CountryId, b: CountryId) -> f64 { fear(w, a, b).min(fear(w, b, a)) }

fn lost_home(w: &World, c: CountryId, war: usize) -> f64 {
    let co = w.country(c);
    let all = co.population().max(1e-9);
    let s = side_of(&w.wars[war], c).unwrap_or(0) as u8;
    co.regions.iter().map(|r| r.pop.total() / all * if r.occupied_by.is_some() { 1.0 } else { w.warfare.gains.get(&r.id).filter(|h| h.war == war as u32 && h.side != s).map_or(0.0, |h| h.share.min(1.0)) }).sum()
}
pub fn pressure(w: &World, war: usize, me: CountryId, foe: CountryId) -> (f64, f64, Vec<(String, f64)>) {
    let x = &w.wars[war];
    let s = side_of(x, me).unwrap_or(0);
    let c = w.country(me);
    let q = &c.forces.arsenal;
    let lost = lost_home(w, me, war);
    let cap = w.region(c.capital).occupied_by.is_some() || w.warfare.gains.get(&c.capital).is_some_and(|h| h.side as usize != s);
    let (mine, theirs) = w.warfare.sectors.iter().filter(|z| z.war == war as u32).fold((0.0, 0.0), |a, z| (a.0 + z.power[s], a.1 + z.power[1 - s]));
    let rout = if mine + theirs > 0.0 && lost > 0.0 { (1.0 - mine / theirs.max(1e-6)).clamp(0.0, 0.8) } else { 0.0 };
    let losing = (if s == 0 { -x.score } else { x.score }).max(0.0) / 100.0;
    let other = w.warfare.ladders.iter().find(|l| l.war == war as u32 && l.who == foe);
    let hit = other.map_or(0.0, |l| if l.used > 0 { 0.75 } else { 0.05 * l.rung.i() as f64 });
    let fear = fear(w, me, foe);
    let v = vec![
        ("why.nuclear.homeland", (2.2 * lost).min(0.9) + if cap { 0.35 } else { 0.0 }), ("why.nuclear.front", 0.3 * rout + 0.25 * losing), ("why.nuclear.provoked", hit),
        ("why.nuclear.leader", 0.35 * (temper(w, me) - 0.4)), ("why.nuclear.doctrine", match q.doctrine { Doctrine::NoFirstUse => if hit > 0.7 { 0.0 } else { -0.45 }, Doctrine::Retaliation => if hit > 0.7 { 0.05 } else { -0.25 }, Doctrine::Warning => -0.12, Doctrine::Escalate => 0.05 }),
        ("why.nuclear.fear", -0.7 * fear), ("why.nuclear.taboo", -0.35),
    ];
    let sum = v.iter().map(|q| q.1).sum();
    (sum, fear, v.into_iter().filter(|q| q.1.abs() > 0.01).map(|q| (q.0.to_string(), q.1)).collect())
}
pub fn wish(p: f64) -> Rung { match p { p if p > 0.75 => Rung::Cities, p if p > 0.45 => Rung::Counterforce, p if p > 0.15 => Rung::Tactical, p if p > 0.0 => Rung::Test, p if p > -0.3 => Rung::Alert, p if p > -0.62 => Rung::Threat, _ => Rung::Calm } }

fn shift(w: &mut World, a: CountryId, c: CountryId, d: f64, lasting: f64) { if a == c { return; } let r = w.diplomacy.rel_mut(a, c); r.score = (r.score + d).clamp(-100.0, 100.0); r.base = (r.base + d * lasting).clamp(-100.0, 100.0); }

pub fn ladders(w: &mut World, ctx: &Ctx, b: &Book) {
    let today = w.date;
    let mut old = std::mem::take(&mut w.warfare.ladders);
    let mut now = vec![];
    for i in 0..w.wars.len() {
        if w.wars[i].until.is_some() { continue; }
        for s in 0..2 {
            let foe = members(&w.wars[i], 1 - s)[0];
            for c in members(&w.wars[i], s).clone() {
                if w.country(c).military.nukes == 0 { continue; }
                let k = old.iter().position(|l| l.war == i as u32 && l.who == c);
                now.push(k.map_or(Ladder { war: i as u32, who: c, foe, since: today, ..Default::default() }, |k| Ladder { foe, ..old.swap_remove(k) }));
            }
        }
    }
    w.warfare.ladders = now;
    for k in 0..w.warfare.ladders.len() {
        let l = w.warfare.ladders[k].clone();
        if w.country(l.who).military.nukes == 0 || w.wars[l.war as usize].until.is_some() { continue; }
        let lead = members(&w.wars[l.war as usize], side_of(&w.wars[l.war as usize], l.who).unwrap_or(0))[0] == l.who;
        let (mut p, fear, why) = pressure(w, l.war as usize, l.who, l.foe);
        if !lead { p -= 0.4; }
        let want = wish(p);
        { let q = &mut w.warfare.ladders[k]; q.pressure = p; q.fear = fear; q.why = why; q.want = want; }
        if w.country(l.who).controller != Controller::Algorithm { continue; }
        let age = today.months_since(l.since);
        if want > l.rung && (age >= 1 || l.steps.is_empty()) { climb(w, ctx, b, k, Rung::ALL[l.rung.i() + 1], None, None); }
        else if want == l.rung && want >= Rung::Tactical && age >= 2 { climb(w, ctx, b, k, want, None, None); }
        else if want < l.rung && age >= 4 { let q = &mut w.warfare.ladders[k]; q.rung = Rung::ALL[l.rung.i() - 1]; q.since = today; q.steps.push((today, q.rung)); let r = q.rung; if r < Rung::Alert { let a = &mut w.country_mut(l.who).forces.arsenal; a.alert = a.alert.min(1); } }
    }
}

pub fn aim(w: &World, war: usize, me: CountryId, foe: CountryId, rung: Rung) -> RegionId {
    let s = side_of(&w.wars[war], me).unwrap_or(0);
    if rung == Rung::Tactical {
        let spot = w.warfare.sectors.iter().filter(|q| q.war == war as u32).max_by(|a, z| a.power[1 - s].total_cmp(&z.power[1 - s]).then(z.id.cmp(&a.id))).map(|q| q.ends[1 - s]);
        if let Some(r) = spot.filter(|r| w.region_loc[r.i()].0 != me) { return r; }
        return w.country(foe).regions.iter().filter(|r| r.id != w.country(foe).capital && r.occupied_by != Some(me)).min_by(|p, q| p.pop.total().total_cmp(&q.pop.total())).map_or(w.country(foe).capital, |r| r.id);
    }
    w.country(foe).capital
}
pub fn climb(w: &mut World, ctx: &Ctx, b: &Book, k: usize, rung: Rung, at: Option<RegionId>, cause: Option<CauseId>) -> bool {
    let l = w.warfare.ladders[k].clone();
    let today = w.date;
    let cause = cause.unwrap_or_else(|| w.cause(Some(l.who), "cause.military.escalate", args! {"country" => cref(l.who), "rung" => format!("#rung.{}", rung.id())}, false));
    { let q = &mut w.warfare.ladders[k]; q.rung = rung; q.since = today; q.steps.push((today, rung)); if rung >= Rung::Tactical { q.used += 1; } }
    if rung < Rung::Tactical { w.emit(Event::new("military.escalation", [0.0, 60.0, 74.0, 84.0][rung.i().min(3)]).country(l.who).country(l.foe).cause(cause).args(args! {"country" => cref(l.who), "foe" => cref(l.foe), "rung" => format!("#rung.{}", rung.id())})); }
    let war = l.war as usize;
    let s = side_of(&w.wars[war], l.who).unwrap_or(0);
    match rung {
        Rung::Calm => {}
        Rung::Threat => { for x in w.country_ids().collect::<Vec<_>>() { if x != l.who { shift(w, l.who, x, -3.0, 0.3); } } let e = &mut w.wars[war].exhaustion[1 - s]; *e = (*e + 0.02).min(1.0); }
        Rung::Alert => { let a = &mut w.country_mut(l.who).forces.arsenal; a.alert = a.alert.max(2); for x in w.country_ids().collect::<Vec<_>>() { if x != l.who { shift(w, l.who, x, -5.0, 0.3); } } let e = &mut w.wars[war].exhaustion[1 - s]; *e = (*e + 0.03).min(1.0); }
        Rung::Test => { let m = &mut w.country_mut(l.who).military; m.nukes = m.nukes.saturating_sub(1); m.tested = Some(today); m.nuke_reliability = (m.nuke_reliability + 0.03).min(0.97); w.country_mut(l.who).forces.arsenal.alert = 3; for x in w.country_ids().collect::<Vec<_>>() { if x != l.who { shift(w, l.who, x, -14.0, 0.4); } } let e = &mut w.wars[war].exhaustion[1 - s]; *e = (*e + 0.06).min(1.0); }
        _ => {
            w.country_mut(l.who).forces.arsenal.alert = 3;
            let r = at.unwrap_or_else(|| aim(w, war, l.who, l.foe, rung));
            let blow = match rung { Rung::Tactical => Blow::Tactical, Rung::Counterforce => Blow::Counterforce, _ => Blow::Cities };
            return strike(w, ctx, b, l.who, r, blow, cause).unwrap_or(false);
        }
    }
    true
}

fn blast(w: &mut World, b: &Book, r: RegionId, by: CountryId, damage: f64, deaths: f64, ash: f64) -> f64 {
    let date = w.date;
    let safe = 1.0 - 0.45 * w.countries[w.region_loc[r.i()].0.i()].forces.shelter;
    let x = w.region_mut(r);
    x.damage = (x.damage + damage * (1.0 - x.damage)).min(1.0);
    let k = (deaths * (1.0 + x.damage) * safe).min(0.8);
    let dead = x.pop.total() * k * 1000.0;
    for g in &mut x.pop.ages { for e in g { *e *= 1.0 - k; } }
    let mut mark = |r: RegionId, n: f64| { let d = w.warfare.dust.entry(r).or_insert(Dust { level: 0.0, since: date, by }); d.level = (d.level + n * (1.0 - d.level)).min(1.0); };
    mark(r, ash);
    for y in &b.borders[r.i()] { mark(y.to, ash * 0.12); }
    dead
}

pub fn strike(w: &mut World, ctx: &Ctx, b: &Book, from: CountryId, r: RegionId, blow: Blow, cause: CauseId) -> Result<bool, String> {
    let to = w.region_loc[r.i()].0;
    let m = &w.country(from).military;
    if m.nukes == 0 { return Err("this country has no nuclear weapons".into()); }
    let whole = blow != Blow::Tactical;
    let reliable = m.nuke_reliability;
    let volley = match blow { Blow::Tactical => 1, Blow::Counterforce => (m.nukes / 3).clamp(1, 900), Blow::Cities => (m.nukes / 2).clamp(1, 600) };
    let shield = arsenal::shield(w.country(to));
    let through = if whole { let v = volley as f64 * reliable; v - (shield * v).min(20.0 + 40.0 * shield) } else { 1.0 };
    let left = if blow == Blow::Counterforce && w.country(to).military.nukes > 0 { let s = survival(w, to, from); Some(s.left / s.total.max(1.0)) } else { None };
    w.country_mut(from).military.nukes -= volley;
    let works = whole && through >= 0.5 || !whole && ctx.rng("nations.nuke", (from.0 as u64) << 16 | r.0 as u64).chance(reliable * (1.0 - 0.8 * shield));
    let mut dead = 0.0;
    if !works {
        w.diplomacy.resolve[from.i()] = 0.05;
        w.emit(Event::new("nuke_failed", 95.0).country(from).country(to).region(r).cause(cause).args(args! {"from" => cref(from), "to" => cref(to), "region" => EntityRef::Region(r)}));
    } else {
        let hit: Vec<RegionId> = if whole { w.country(to).regions.iter().map(|x| x.id).collect() } else { vec![r] };
        let force = if whole { (through / hit.len() as f64).min(8.0) } else { 1.0 };
        for c in &mut w.countries {
            for u in &mut c.forces.units { if hit.contains(&u.region) { let k = (0.35 * force).min(0.9); u.men *= 1.0 - k; u.org *= 1.0 - k; for g in &mut u.gear { *g *= 1.0 - k; } } }
            for q in &mut c.forces.wings { if hit.contains(&q.base) { let k = (0.3 * force).min(0.85); q.planes *= 1.0 - k; q.ready *= 1.0 - k; } }
            for q in &mut c.forces.fleets { if hit.contains(&q.port) && q.sea.is_none() { let k = (0.3 * force).min(0.8); for n in &mut q.ships { *n *= 1.0 - k; } } }
        }
        let (damage, deaths, ash) = match blow { Blow::Tactical => (0.45, 0.02, 0.4), Blow::Counterforce => ((0.22 * force).min(0.7), (0.012 * force).min(0.12), (0.3 * force).min(0.8)), Blow::Cities => ((0.45 * force).min(0.95), (0.035 * force).min(0.35), (0.4 * force).min(0.95)) };
        for h in hit { dead += blast(w, b, h, from, damage, deaths, ash); }
        w.warfare.soot += match blow { Blow::Tactical => 0.3, Blow::Counterforce => 0.35 * through, Blow::Cities => through };
        if let Some(k) = left { let m = &mut w.country_mut(to).military; m.nukes = (m.nukes as f64 * k).round() as u32; }
        w.emit(Event::new("nuke_strike", 100.0).country(from).country(to).region(r).cause(cause).args(args! {"from" => cref(from), "to" => cref(to), "region" => EntityRef::Region(r), "dead" => (dead / 1000.0).round(), "kind" => format!("#blow.{}", match blow { Blow::Tactical => "tactical", Blow::Counterforce => "counterforce", Blow::Cities => "cities" })}));
        w.impact(cref(to), -1.0, 0.0, cause);
        for c in w.country_ids().collect::<Vec<_>>() { let k = if c == to { -0.8 } else if whole { -0.35 } else { -0.15 }; for g in 0..10 { w.impact(EntityRef::Group(c, g), k, 0.0, cause); } }
    }
    let war = w.wars.iter().position(|x| x.until.is_none() && side_of(x, from).is_some() && side_of(x, to).is_some() && side_of(x, from) != side_of(x, to));
    if let Some(i) = war { let s = side_of(&w.wars[i], from).unwrap_or(0); w.wars[i].civilian += dead * 0.9; let e = &mut w.wars[i].exhaustion; e[1 - s] = (e[1 - s] + if whole { 0.6 } else { 0.3 }).min(1.0); e[s] = (e[s] + 0.15).min(1.0); }
    for x in w.country_ids().collect::<Vec<_>>() { if x != from { shift(w, from, x, if works { -70.0 } else { -45.0 }, 0.8); if works { *w.diplomacy.threat_mut(x, from) = w.diplomacy.threat(x, from).max(0.7); } } }
    let avenger = if w.country(to).military.nukes > 0 { Some(to) } else { w.countries.iter().filter(|x| x.id != from && x.military.nukes > 0 && w.diplomacy.treaty(x.id, to, TreatyKind::Alliance)).max_by_key(|x| x.military.nukes).map(|x| x.id) };
    if let Some(v) = avenger.filter(|v| whole || *v == to || works) {
        let first = !w.events.iter().rev().take_while(|e| e.date == w.date).any(|e| e.key.starts_with("nuke_") && e.countries.first() == Some(&v));
        if first {
            let answer = w.cause(Some(v), "cause.retaliation", args! {"from" => cref(v), "to" => cref(from)}, false);
            let target = w.country(from).capital;
            let _ = strike(w, ctx, b, v, target, if whole { Blow::Cities } else { Blow::Tactical }, answer);
            if let Some(l) = w.warfare.ladders.iter_mut().find(|l| l.who == v && l.foe == from) { l.rung = l.rung.max(if whole { Rung::Cities } else { Rung::Tactical }); l.used += 1; l.since = w.date; let d = w.date; l.steps.push((d, l.rung)); }
        }
    }
    Ok(works)
}

pub fn quality(c: &Country) -> f64 { (0.35 * age(c.tech.year("sensors")) + 0.35 * age(c.tech.year("space")) + 0.15 * (c.tech.effect("military.sensors") - 1.0) * 3.0).clamp(0.05, 0.98) }
pub fn alarms(w: &mut World, ctx: &Ctx, b: &Book) {
    for c in w.country_ids().collect::<Vec<_>>() {
        let x = w.country(c);
        let a = &x.forces.arsenal;
        let level = a.alert as f64 + if a.doctrine == Doctrine::Warning { 1.0 } else { 0.0 };
        if x.military.nukes == 0 || level < 2.0 { continue; }
        let Some((t, foe)) = w.countries.iter().filter(|y| y.id != c && y.military.nukes > 0).map(|y| (w.diplomacy.threat(c, y.id), y.id)).max_by(|p, q| p.0.total_cmp(&q.0).then(q.1.cmp(&p.1))) else { continue };
        let see = quality(x);
        if !ctx.rng("military.alarm", c.0 as u64).chance(0.004 * level * level * t * (1.1 - see)) { continue; }
        let hot = w.warfare.ladders.iter().any(|l| l.who == foe && l.rung >= Rung::Test && l.foe == c);
        let blind = a.doctrine == Doctrine::Warning && a.alert >= 3 && see < 0.6 && temper(w, c) > 0.55 && hot && x.controller == Controller::Algorithm;
        let cause = w.cause(Some(c), "cause.military.alarm", args! {"country" => cref(c)}, false);
        w.country_mut(c).forces.arsenal.scares += 1;
        shift(w, c, foe, -6.0, 0.2);
        w.emit(Event::new("military.false_alarm", 80.0).country(c).country(foe).cause(cause).args(args! {"country" => cref(c), "foe" => cref(foe)}));
        for g in 0..10 { w.impact(EntityRef::Group(c, g), -0.1, 0.0, cause); }
        if blind { let r = w.country(foe).capital; let _ = strike(w, ctx, b, c, r, Blow::Counterforce, cause); }
        else if w.country(c).controller == Controller::Algorithm { let a = &mut w.country_mut(c).forces.arsenal; a.alert = a.alert.saturating_sub(1); }
    }
}

pub fn upkeep(w: &mut World, d: &GameData) {
    let busy: Vec<bool> = w.slots().map(|c| w.warfare.ladders.iter().any(|l| l.who == c && l.rung >= Rung::Alert)).collect();
    let menace: Vec<f64> = w.slots().map(|c| if w.country(c).military.nukes == 0 { 0.0 } else { w.countries.iter().filter(|y| y.id != c && y.military.nukes > 0).map(|y| w.diplomacy.threat(c, y.id)).fold(0.0, f64::max) }).collect();
    let spend = d.policy("spend_military").i();
    for (c, (busy, menace)) in w.countries.iter_mut().zip(busy.into_iter().zip(menace)) {
        absorb(c);
        if c.military.nukes == 0 { continue; }
        let pay = c.policies[spend] / c.military.spend0.max(1e-4);
        c.military.nuke_reliability += ((0.45 + 0.35 * pay.min(1.5)).min(0.97) - c.military.nuke_reliability) * 0.004;
        let steady = c.controller == Controller::Algorithm;
        let a = &mut c.forces.arsenal;
        a.work += a.growth * pay.clamp(0.3, 2.0);
        if a.work >= 1.0 { c.military.nukes += a.work as u32; a.work = a.work.fract(); }
        if steady && !busy { a.alert = if menace > 0.55 { a.alert.clamp(1, 2) } else { a.alert.min(1) }; }
    }
}

pub fn cool(soot: f64) -> f64 { 7.0 * (1.0 - (-soot / 700.0).exp()) }
pub fn aftermath(w: &mut World) {
    if w.warfare.dust.is_empty() && w.warfare.soot <= 0.0 && w.warfare.chill == 0.0 { return; }
    for (r, d) in std::mem::take(&mut w.warfare.dust) {
        let x = w.region_mut(r);
        x.damage = x.damage.max(0.6 * d.level);
        let k = 0.0009 * d.level;
        for g in &mut x.pop.ages { for e in g { *e *= 1.0 - k; } }
        let level = d.level * 0.9885;
        if level > 0.02 { w.warfare.dust.insert(r, Dust { level, ..d }); }
    }
    w.warfare.soot *= 0.984;
    if w.warfare.soot < 0.5 { w.warfare.soot = 0.0; }
    let now = cool(w.warfare.soot);
    w.climate.warming += w.warfare.chill - now;
    w.warfare.chill = now;
}
pub fn dampen(w: &mut World) {
    for i in 0..w.wars.len() {
        let x = &w.wars[i];
        if x.until.is_some() { continue; }
        let (a, d) = (x.attackers[0], x.defenders[0]);
        if w.country(a).military.nukes == 0 || w.country(d).military.nukes == 0 { continue; }
        let k = mutual(w, a, d);
        let e = &mut w.wars[i].exhaustion;
        for s in e.iter_mut() { *s = (*s + 0.07 * k).min(1.0); }
    }
}
pub fn aims(w: &World, x: &War) -> f64 { if x.goal == "punish" && w.date.months_since(x.since) < 18 { 0.45 } else { 0.0 } }
pub fn scope(w: &World, x: &War) -> f64 {
    let age = w.date.months_since(x.since) as f64;
    let part = match x.goal.as_str() {
        "punish" => 0.12,
        "regions" if !x.targets.is_empty() => {
            let d = w.country(x.defenders[0]);
            if x.targets.contains(&d.capital) { 1.0 } else { let sum: f64 = x.targets.iter().filter(|r| w.owner(**r) == d.id).map(|r| w.region(*r).pop.total()).sum(); 0.2 + 2.5 * sum / d.population().max(1e-9) }
        }
        _ => 1.0,
    };
    (part + (age - 12.0).max(0.0) / 24.0).min(1.0)
}
pub fn share(w: &World, x: &War) -> f64 {
    let part = scope(w, x);
    if part >= 1.0 { return f64::MAX; }
    let men = |c: CountryId| w.country(c).forces.units.iter().map(|u| u.men).sum::<f64>();
    let (a, d) = (men(x.attackers[0]), men(x.defenders[0]));
    (part * a).min((1.2 + 10.0 * (part - 0.12)) * d).max(5000.0)
}
pub fn limited(w: &World, x: &War) -> f64 {
    let (a, d) = (x.attackers[0], x.defenders[0]);
    if w.country(a).military.nukes == 0 || w.country(d).military.nukes == 0 { 0.0 } else { mutual(w, a, d) }
}
