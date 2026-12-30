use crate::rules::{Rules, rules};
use super::{deals, lawless, leader, played, purse, strength};
use crate::{intel, make::*, ops::*, press, talk::money};
use ni_core::prelude::*;
use std::collections::BTreeSet;
use EntityRef as E;

pub fn lawyers(w: &World, p: PersonId) -> f64 { if w.person(p).fortune.owns("lawyers") { 1.0 } else { 0.0 } }
pub fn hides_much(w: &World, p: PersonId) -> f64 { let u = income_unit(w, w.person(p).country); let h = w.person(p).fortune.hidden(); h / (h + 25.0 * u) }
pub fn wealth_secret(w: &World, p: PersonId) -> Option<usize> { w.person(p).secrets.iter().position(|s| s.key == "hidden_wealth") }
pub fn note_wealth(w: &mut World, p: PersonId, knows: Option<E>) -> Option<usize> {
    let c = w.person(p).country;
    let u = income_unit(w, c);
    let hidden = w.person(p).fortune.hidden();
    if hidden < 6.0 * u { return None; }
    let grave = (0.16 + 0.13 * (hidden / u).max(1.0).log10() + 0.12 * (w.person(p).fortune.dirty() / hidden.max(1e-9)).min(1.0)).clamp(0.15, 0.8);
    let year = w.date.year();
    let n = match wealth_secret(w, p) {
        Some(n) => { if !w.person(p).secrets[n].public { w.person_mut(p).secrets[n].severity = grave; } n }
        None => { w.person_mut(p).secrets.push(Secret { key: "hidden_wealth".into(), args: args! {"year" => year}, severity: grave, known_by: vec![], public: false, fake: false }); w.person(p).secrets.len() - 1 }
    };
    if let Some(e) = knows { let s = &mut w.person_mut(p).secrets[n]; if !s.known_by.contains(&e) { s.known_by.push(e); } }
    Some(n)
}
pub fn whisper(w: &mut World, _ctx: &Ctx) {
    let all: Vec<PersonId> = w.people.iter().filter(|p| p.active() && !p.backbench && p.influence > 0.3 && purse::powerful(p) && !p.secrets.iter().any(|s| s.key == "hidden_company")).map(|p| p.id).collect();
    let bankers: Vec<Vec<PersonId>> = { let mut v = vec![vec![]; w.countries.len()]; for p in w.people.iter().filter(|p| p.active() && p.roles[0] == Role::Banker) { v[p.country.i()].push(p.id); } v };
    for p in all { if hides_much(w, p) < 0.6 { continue; } let l = &bankers[w.person(p).country.i()]; let k = l.get(p.i() % l.len().max(1)).map(|q| E::Person(*q)); note_wealth(w, p, k); }
}
pub fn audit(w: &mut World, a: CountryId, p: PersonId, rs: &'static Rules) -> f64 {
    let c = w.person(p).country;
    let power = if a == c { 0.4 + 0.4 * w.country(a).services.counter } else { 0.5 * w.country(a).services.foreign };
    let sum = purse::found(w, p, power);
    if sum < 2.0 * income_unit(w, c) { return 0.0; }
    note_wealth(w, p, Some(E::Country(a)));
    let abroad = w.person(p).fortune.assets.iter().filter(|x| !x.declared && x.place != c).max_by(|x, y| x.value.total_cmp(&y.value)).map(|x| x.place);
    let mut args = args! {"who" => E::Person(p), "amount" => money(deals::round2(if a == c { sum } else { fx(w, c, a, sum) }))};
    if let Some(x) = abroad { args.insert("country".into(), json!(E::Country(x))); }
    intel::finding(w, a, E::Person(p), if abroad.is_some() { "finding.people.fortune_abroad" } else { "finding.people.fortune" }, args, 0.85, true, rs);
    sum
}

pub fn open(w: &mut World, ctx: &Ctx, c: CountryId, who: PersonId, by: &str, evidence: f64) -> Option<u32> {
    if w.person(who).country != c || !matches!(w.person(who).status, LifeStatus::Active | LifeStatus::Retired) { return None; }
    if by != "successor" && by != "order" && strength(w, ctx.data, c) < 0.14 { return None; }
    if let Some(p) = w.interest.probes.iter_mut().find(|p| p.who == who && p.stage.open()) { if p.stage == ProbeStage::Inquiry { p.evidence = (p.evidence + 0.5 * evidence).max(evidence); } return Some(p.id); }
    let id = w.interest.id();
    let now = w.date;
    w.interest.probes.push(Probe { id, country: c, who, by: by.into(), since: now, evidence, stage: ProbeStage::Inquiry, moved: now, taken: 0.0 });
    Some(id)
}
pub fn watch(w: &mut World, ctx: &Ctx) {
    let date = w.date;
    let seen: Vec<(CountryId, PersonId, f64)> = w.interest.deals.iter().filter(|d| d.what == "insider" && !d.told && date.months_since(d.since) == 2).filter_map(|d| {
        let f = d.firm?;
        let market = &w.country(f.country()).market;
        let l = market.of(f.idx())?;
        let before = *l.hist.get(l.hist.len().checked_sub(3)?)? as f64;
        let jump = (w.firm(f).share_price / before.max(1e-12)).max(1e-6).ln().abs() / (3.0 * 4.0 * l.var.max(1e-6)).sqrt();
        let large = (d.amount / l.last.max(1e-9) / 0.002).min(1.0);
        let grip = w.country(d.country).market.code.insiders;
        let v = grip * (0.5 * jump + 0.6 * large) * (1.2 - 0.6 * w.person(d.taker).traits.cunning);
        (v > 0.45).then_some((d.country, d.taker, v))
    }).collect();
    for (c, who, v) in seen { open(w, ctx, c, who, "exchange", (0.2 + 0.4 * v).min(0.6)); }
}
pub fn guilt(w: &World, p: PersonId) -> f64 {
    let x = w.person(p);
    let money = |k: &str| k.starts_with("sold_") || matches!(k, "bribe_taken" | "bribe_given" | "embezzlement" | "kickbacks" | "skimming" | "insider_trading" | "hidden_wealth" | "slush_fund" | "tax_fraud" | "hidden_company" | "nepotism");
    let deeds = x.secrets.iter().filter(|s| !s.fake && money(&s.key)).map(|s| s.severity).fold(0.0, f64::max);
    let v = x.fortune.total().max(1e-9);
    clamp01(deeds + 0.2 * (x.fortune.dirty() / v))
}
fn ruling(w: &World, c: CountryId, p: PersonId) -> bool { let x = w.person(p); leader(w, c) == Some(p) || x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| w.country(c).politics.governing(i)) }

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    if now.month() == 1 { declarations(w, ctx); }
    if now.month() == 3 { missing(w); }
    if now.0 % 3 == 0 { freeze(w, ctx); }
    for i in 0..w.interest.probes.len() { if w.interest.probes[i].stage.open() { step(w, ctx, i); } }
    w.interest.probes.retain(|p| p.stage.open() || now.months_since(p.moved) < 60);
    for c in w.country_ids() {
        let Some(p) = leader(w, c) else { continue };
        let f = &w.person(p).fortune;
        let dirty = f.dirty() > 0.02 * f.total() || w.interest.lands[c.i()].kickback > 0.004;
        let l = &mut w.interest.lands[c.i()];
        l.clean = if dirty { (l.clean - 0.02).max(0.0) } else { (l.clean + 0.012).min(1.0) };
        let k = l.clean;
        if k > 0.3 && w.country(c).full() {
            let rot = lawless(w, ctx.data, c);
            let co = w.country_mut(c);
            co.society.trust = clamp01(co.society.trust + 0.0008 * (k - 0.3) * (1.0 - co.society.trust));
            *co.politics.anchors.entry("favor/2".into()).or_insert(0.0) -= 0.0025 * k * rot;
        }
    }
}

fn step(w: &mut World, ctx: &Ctx, i: usize) {
    let rs = rules(ctx.data);
    let p = w.interest.probes[i].clone();
    let (c, d, now) = (p.country, ctx.data, w.date);
    let who = p.who;
    let me = E::Person(who);
    if w.person(who).country != c || !matches!(w.person(who).status, LifeStatus::Active | LifeStatus::Retired) { let q = &mut w.interest.probes[i]; q.stage = ProbeStage::Dropped; q.moved = now; return; }
    let ind = policy(w, d, c, "judicial_independence");
    let s = strength(w, d, c);
    let boss = leader(w, c);
    let top = boss == Some(who);
    let rules = ruling(w, c, who);
    let shield = if rules { (0.78 - ind).max(0.0) * if top { 1.8 } else { 1.0 } } else { 0.0 };
    let hate = boss.map_or(0.0, |b| (-w.person(b).opinion_of(me)).max(0.0));
    let hunted = if rules { 0.0 } else { (0.75 - ind).max(0.0) * (if p.by == "successor" || p.by == "order" { 0.6 } else { 0.0 } + hate) };
    let infl = w.person(who).influence;
    let title = args! {"who" => me, "country" => E::Country(c)};
    if p.stage == ProbeStage::Inquiry {
        let found = purse::found(w, who, s);
        let trail = 0.5 * found / (found + 20.0 * income_unit(w, c)) + 0.35 * evidence(w, c, who, rs);
        let e = p.evidence + 0.015 + 0.075 * s + 0.09 * trail + 0.12 * hunted - 0.22 * shield - 0.03 * lawyers(w, who);
        w.interest.probes[i].evidence = e;
        if e <= 0.0 || now.months_since(p.since) > 40 { let q = &mut w.interest.probes[i]; q.stage = ProbeStage::Dropped; q.moved = now; return; }
        if e < 1.0 { return; }
        if top && !(ind > 0.55 && s > 0.45) { w.interest.probes[i].evidence = 0.9; return; }
        { let q = &mut w.interest.probes[i]; q.stage = ProbeStage::Charged; q.moved = now; }
        let cause = w.cause(None, "cause.people.interest_charged", args! {"who" => me}, false);
        if rules { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = clamp01(pr.scandal + 0.35 * infl); }
        if let Some(k) = w.person(who).party { w.impact(E::Party(c, k), -0.2 * infl, 0.0, cause); }
        public_event(w, &[c], if top { "people.interest_leader_charged" } else { "people.interest_charged" }, 18.0 + 40.0 * infl, title, &[me], Some(cause));
        return;
    }
    if top { return; }
    if (now.months_since(p.moved) as f64) < 5.0 + 12.0 * (1.1 - s) { return; }
    let g = guilt(w, who);
    let score = 0.35 * p.evidence.clamp(0.0, 1.3) + 0.65 * g + 0.7 * hunted - 0.6 * shield - 0.12 * lawyers(w, who);
    let bad = score > 0.62;
    let q = &mut w.interest.probes[i];
    q.moved = now;
    q.stage = if bad { ProbeStage::Convicted } else { ProbeStage::Acquitted };
    if !bad { public_event(w, &[c], "people.interest_acquitted", 12.0 + 32.0 * infl, title, &[me], None); return; }
    let want = purse::found(w, who, s + 0.3) + 0.15 * w.person(who).fortune.total() * g;
    let got = purse::seize(w, who, want, c);
    w.interest.probes[i].taken = got;
    let cause = w.cause(None, "cause.people.interest_convicted", args! {"who" => me}, false);
    let jail = g > 0.45 || hunted > 0.3;
    let mut a = title;
    a.insert("amount".into(), json!(money(deals::round2(got))));
    if jail { arrest(w, who, cause, rs); intel::tell(w, c, who, rs); } else if w.person(who).office.is_some() { resign(w, who, Some(cause), true, rs); }
    public_event(w, &[c], if jail { "people.interest_jailed" } else { "people.interest_fined" }, 20.0 + 38.0 * infl, a, &[me], Some(cause));
    let others: Vec<PersonId> = w.interest.deals.iter().filter(|x| x.taker == who && x.country == c && now.months_since(x.since) < 48).filter_map(|x| x.by).collect::<BTreeSet<_>>().into_iter().take(2).collect();
    for o in others { open(w, ctx, c, o, "testimony", 0.35); }
}

fn declarations(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for c in w.country_ids() {
        if !w.country(c).full() { continue; }
        let s = strength(w, ctx.data, c);
        let u = income_unit(w, c);
        let mut rng = ctx.rng("people.interest.check", c.0 as u64);
        let boss = leader(w, c);
        let list: Vec<(PersonId, f64)> = w.people.iter().filter(|p| p.country == c && p.active() && !p.backbench && purse::powerful(p) && p.fortune.hidden() > 4.0 * u).map(|p| (p.id, purse::found(w, p.id, s) / (p.fortune.hidden() + 0.4 * (p.fortune.total() - p.fortune.hidden()) + 6.0 * u))).collect();
        for (p, gap) in list {
            if Some(p) == boss && played(w, c) && w.interest.lands[c.i()].filed.is_none_or(|f| now.months_since(f.0) > 14) { continue; }
            if !rng.chance(0.3 * s.powf(1.5) * gap * (1.0 - 0.5 * lawyers(w, p))) { continue; }
            note_wealth(w, p, Some(E::Country(c)));
            open(w, ctx, c, p, "declaration", 0.3);
        }
        if let Some(p) = boss.filter(|p| !played(w, c) || w.country(c).steered("justice") && w.person(*p).fortune.hidden() < u) { let open = w.person(p).fortune.hidden() < u; w.interest.lands[c.i()].filed = Some((now, open)); }
        else if boss.is_some() { secret_event(w, c, "people.interest_declare", 40.0, args! {"country" => E::Country(c)}, &[]); }
    }
}
fn missing(w: &mut World) {
    let now = w.date;
    for c in w.country_ids() {
        if !played(w, c) || w.interest.lands[c.i()].filed.is_some_and(|f| now.months_since(f.0) <= 6) { continue; }
        let Some(p) = leader(w, c) else { continue };
        if w.country(c).steered("justice") {
            w.interest.lands[c.i()].filed = Some((now, false));
            secret_event(w, c, "people.interest_filed", 30.0, args! {"country" => E::Country(c)}, &[]);
            continue;
        }
        let rot = 1.0 - w.country(c).society.trust;
        let pr = &mut w.country_mut(c).services.pressure;
        pr.scandal = clamp01(pr.scandal + 0.12 * (1.0 - 0.5 * rot));
        public_event(w, &[c], "people.interest_undeclared", 36.0, args! {"who" => E::Person(p)}, &[E::Person(p)], None);
    }
}
pub fn declare(w: &mut World, ctx: &Ctx, c: CountryId, p: PersonId, honest: bool) -> &'static str {
    let now = w.date;
    let u = income_unit(w, c);
    let hidden = w.person(p).fortune.hidden();
    w.interest.lands[c.i()].filed = Some((now, honest || hidden < u));
    if !honest && hidden >= u { return "result.people.declared_false"; }
    let foul = w.person(p).fortune.dirty() > 0.1 * hidden;
    let n = if hidden < u { None } else { note_wealth(w, p, None) };
    { let x = w.person_mut(p); let list = std::mem::take(&mut x.fortune.assets); for mut a in list { a.declared = true; purse::add(&mut x.fortune, a); } }
    if let (true, Some(n)) = (foul, n) { w.person_mut(p).secrets[n].severity *= 0.6; press::secret_out(w, ctx, p, n, None); }
    else if let Some(n) = n { let s = &mut w.person_mut(p).secrets[n]; s.public = true; s.severity = 0.05; }
    if hidden >= u { return "result.people.declared_all"; }
    { let x = w.person_mut(p); for a in &mut x.fortune.assets { a.value *= 1.0 - a.dirty as f64; a.dirty = 0.0; } purse::settle(x); }
    let l = &mut w.interest.lands[c.i()];
    l.clean = clamp01(l.clean + 0.08);
    w.country_mut(c).society.trust = clamp01(w.country(c).society.trust + 0.002);
    "result.people.declared_clean"
}

pub fn blocked(w: &World, by: CountryId, on: CountryId) -> bool { let iso = &w.country(on).iso3; w.country(by).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, on: true, .. } if country == iso)) }
pub fn freeze(w: &mut World, ctx: &Ctx) {
    let _ = ctx;
    let now = w.date;
    let marked: Vec<PersonId> = w.people.iter().filter(|p| p.fortune.assets.iter().any(|a| a.place != p.country && (a.frozen.is_some() || a.kind != AssetKind::Crypto)) && (p.office.is_some() || p.influence > 0.45 || p.fortune.assets.iter().any(|a| a.frozen.is_some()))).map(|p| p.id).collect();
    let mut walls: std::collections::BTreeMap<(CountryId, CountryId), bool> = Default::default();
    for p in marked {
        let c = w.person(p).country;
        let places: BTreeSet<CountryId> = w.person(p).fortune.assets.iter().map(|a| a.place).filter(|x| *x != c).collect();
        for place in places {
            let shut = *walls.entry((place, c)).or_insert_with(|| blocked(w, place, c) || crate::attitude::at_war(w, place, c));
            let mut sum = 0.0;
            let x = w.person_mut(p);
            let first = !x.fortune.assets.iter().any(|a| a.place == place && a.frozen.is_some());
            for a in x.fortune.assets.iter_mut().filter(|a| a.place == place) {
                if shut && a.frozen.is_none() && (a.trace > 0.18 || a.declared) { a.frozen = Some(now); sum += a.value; } else if !shut { a.frozen = None; }
            }
            if !first { continue; }
            if sum > 20.0 * income_unit(w, c) && leader(w, c) == Some(p) { public_event(w, &[c, place], "people.interest_frozen", 40.0, args! {"who" => E::Person(p), "country" => E::Country(place), "amount" => money(deals::round2(sum))}, &[E::Person(p), E::Country(place)], None); }
            else if sum > 0.0 && leader(w, c) == Some(p) { secret_event(w, c, "people.interest_frozen", 34.0, args! {"who" => E::Person(p), "country" => E::Country(place), "amount" => money(deals::round2(sum))}, &[E::Person(p)]); }
        }
    }
}

pub fn changes(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for c in w.country_ids() {
        let new = leader(w, c);
        let old = w.interest.lands[c.i()].leader;
        if new == Some(old) || new.is_none() { continue; }
        let since = w.interest.lands[c.i()].since;
        let (fx, unit) = (w.country(c).econ.m.fx, income_unit(w, c));
        let rot = lawless(w, ctx.data, c);
        let next = new.unwrap_or_default();
        let share = if played(w, c) { 0.0 } else { super::offers::habit(w, next, rot) };
        let scandals = w.interest.lands[c.i()].scandals;
        w.interest.lands[c.i()] = LandInterest { leader: next, since: now, fx, unit, last_offer: now, kickback: share, scandals, ..Default::default() };
        if let Some(l) = shop_style(w, next) { w.interest.lands[c.i()].skin = l; }
        w.interest.offers.retain(|o| o.country != c);
        w.country_mut(c).politics.anchors.remove("legacy");
        if old.i() < w.people.len() && now.months_since(since) >= 1 && w.person(old).country == c && matches!(w.person(old).status, LifeStatus::Active | LifeStatus::Retired) { fate(w, ctx, c, old, next); }
    }
}
fn shop_style(w: &World, p: PersonId) -> Option<String> { w.person(p).fortune.goods.iter().rev().find_map(|g| g.id.strip_prefix("style_").map(String::from)) }

#[derive(Clone, Copy, Debug)]
pub struct Odds { pub threat: f64, pub escape: f64 }
pub fn odds(w: &World, ctx: &Ctx, c: CountryId, old: PersonId, new: Option<PersonId>, violent: bool) -> Odds {
    let rs = rules(ctx.data);
    let me = E::Person(old);
    let d = ctx.data;
    let known = evidence(w, c, old, rs);
    let ind = policy(w, d, c, "judicial_independence");
    let hate = new.map_or(0.2, |n| (-w.person(n).opinion_of(me)).max(0.0));
    let x = w.person(old);
    let charged = w.interest.probes.iter().any(|p| p.who == old && p.stage == ProbeStage::Charged);
    let threat = clamp01(0.62 * known * (0.35 + 0.65 * strength(w, d, c)) + 0.3 * guilt(w, old) * (1.0 - ind) * (0.4 + hate) + 0.35 * hate * (1.0 - ind) + if violent { 0.42 } else { 0.0 } + if charged { 0.3 } else { 0.0 });
    let away: f64 = x.fortune.assets.iter().filter(|a| a.place != c && a.frozen.is_none()).map(|a| a.value).sum();
    let has = |k: &str| f64::from(x.fortune.owns(k));
    let escape = clamp01(0.42 * has("refuge") + 0.25 * has("passport") + 0.1 * has("guard") + 0.08 * has("bunker") + 0.08 * has("plane") + 0.2 * away / (away + 60.0 * income_unit(w, c)) + 0.15 * x.traits.cunning - if violent { 0.12 } else { 0.0 });
    Odds { threat, escape }
}
pub fn fate(w: &mut World, ctx: &Ctx, c: CountryId, old: PersonId, new: PersonId) {
    let rs = rules(ctx.data);
    let fall = w.country(c).politics.past.last().and_then(|g| g.fall.clone()).unwrap_or_default();
    let violent = matches!(fall.as_str(), "coup" | "revolution");
    let o = odds(w, ctx, c, old, Some(new), violent);
    let me = E::Person(old);
    let infl = w.person(old).influence;
    let loud = 30.0 + 35.0 * infl;
    if o.threat < 0.34 {
        if guilt(w, old) > 0.3 { public_event(w, &[c], "people.interest_fate_quiet", loud - 8.0, args! {"who" => me, "country" => E::Country(c)}, &[me], None); }
        return;
    }
    let cause = w.cause(None, "cause.people.interest_fate", args! {"who" => me}, false);
    if o.escape > if violent { 0.3 } else { 0.45 } && o.escape + 0.25 > o.threat * 0.8 {
        let host = w.person(old).fortune.goods.iter().find(|g| g.id == "refuge").and_then(|g| if let Some(E::Country(x)) = g.target { Some(x) } else { None })
            .or_else(|| w.person(old).fortune.assets.iter().filter(|a| a.place != c).max_by(|a, b| a.value.total_cmp(&b.value)).map(|a| a.place)).or_else(|| purse::haven(w, ctx.data, old));
        if let Some(h) = host.filter(|h| w.country(*h).alive()) {
            let home: f64 = w.person(old).fortune.assets.iter().filter(|a| a.place == c).map(|a| a.value).sum();
            let warm = w.diplomacy.score(c, h) > 55.0 && policy(w, ctx.data, h, "judicial_independence") > 0.7 && guilt(w, old) > 0.5 && !violent;
            if warm { public_event(w, &[c, h], "people.interest_fate_handed", loud + 8.0, args! {"who" => me, "country" => E::Country(h), "home" => E::Country(c)}, &[me, E::Country(h)], Some(cause)); open(w, ctx, c, old, "successor", 1.05); return; }
            let got = { let x = w.person_mut(old); let mut sum = 0.0; x.fortune.assets.retain(|a| if a.place == c { sum += a.value; false } else { true }); x.status = LifeStatus::Exiled; x.office = None; x.region = None; purse::settle(x); sum };
            let co = w.country_mut(c);
            let gov = co.econ.gov;
            if let Some(acc) = deals::capital_group(w, c) { w.country_mut(c).econ.ledger.pay(acc, gov, got.min(home), Flow::Seizure); }
            public_event(w, &[c, h], "people.interest_fate_exile", loud + 6.0, args! {"who" => me, "country" => E::Country(h), "home" => E::Country(c), "amount" => money(deals::round2(w.person(old).fortune.total() - w.person(old).fortune.shares))}, &[me, E::Country(h)], Some(cause));
            return;
        }
    }
    open(w, ctx, c, old, "successor", 0.55 + 0.4 * o.threat);
    if violent && o.threat > 0.6 { arrest(w, old, cause, rs); let got = purse::found(w, old, 0.7); let got = purse::seize(w, old, got, c); public_event(w, &[c], "people.interest_fate_jail", loud + 8.0, args! {"who" => me, "country" => E::Country(c), "amount" => money(deals::round2(got))}, &[me], Some(cause)); return; }
    public_event(w, &[c], "people.interest_fate_trial", loud, args! {"who" => me, "country" => E::Country(c)}, &[me], Some(cause));
}

pub fn exposure(w: &World, ctx: &Ctx, p: PersonId) -> Vec<(&'static str, f64)> {
    let x = w.person(p);
    let c = x.country;
    let u = income_unit(w, c);
    let s = strength(w, ctx.data, c);
    let found = purse::found(w, p, s);
    let deals: f64 = w.interest.deals.iter().filter(|d| (d.taker == p || d.payer == E::Person(p)) && !d.told).map(|d| d.gravity * 0.1 * (d.knows.len() as f64).sqrt() * if d.state == DealState::Broken { 2.0 } else { 1.0 }).sum();
    let show: f64 = x.fortune.goods.iter().filter(|g| !g.out).map(|g| super::shop::show(ctx.data, &g.id)).sum();
    let afar = x.secrets.iter().filter(|z| !z.public && z.known_by.iter().any(|e| matches!(e, E::Country(k) if *k != c))).map(|z| z.severity).fold(0.0, f64::max);
    let probe = w.interest.probes.iter().find(|q| q.who == p && q.stage.open());
    let seen = probe.is_some_and(|q| q.stage == ProbeStage::Charged || w.country(c).services.counter > 0.45 || !ruling(w, c, p));
    let mut v = vec![("assets", 0.4 * found / (found + 20.0 * u)), ("deals", 0.45 * (1.0 - (-deals).exp())), ("show", 0.25 * (1.0 - (-show).exp())), ("foreign", 0.15 * afar), ("probe", if seen { 0.25 * probe.map_or(0.0, |q| q.evidence.clamp(0.2, 1.0)) } else { 0.0 })];
    let sum: f64 = v.iter().map(|x| x.1).sum();
    if x.fortune.owns("lawyers") { v.push(("lawyers", -0.12 * sum)); }
    if x.fortune.owns("foundation") { v.push(("foundation", -0.06 * sum)); }
    v.retain(|x| x.1.abs() > 1e-4);
    v
}
