use crate::rules::{Rules, rules};
use super::{deals, lawless, leader, played, purse, strength};
use crate::{intel, make::*, ops::*, press, talk::money};
use ni_core::prelude::*;
use std::collections::BTreeSet;
use EntityRef as E;

pub fn lawyers(w: &World, p: PersonId) -> f64 { if w.person(p).fortune.owns("lawyers") { 1.0 } else { 0.0 } }
pub fn hides_much(w: &World, p: PersonId, rs: &'static Rules) -> f64 { let rule = &rs.case; let u = income_unit(w, w.person(p).country); let h = w.person(p).fortune.hidden(); h / (h + rule.much * u) }
pub fn wealth_secret(w: &World, p: PersonId) -> Option<usize> { w.person(p).secrets.iter().position(|s| s.key == "hidden_wealth") }
pub fn note_wealth(w: &mut World, p: PersonId, knows: Option<E>, rs: &'static Rules) -> Option<usize> {
    let rule = &rs.case;
    let c = w.person(p).country;
    let u = income_unit(w, c);
    let hidden = w.person(p).fortune.hidden();
    if hidden < rule.note_from * u { return None; }
    let grave = (rule.note[0] + rule.note[1] * (hidden / u).max(1.0).log10() + rule.note[2] * (w.person(p).fortune.dirty() / hidden.max(1e-9)).min(1.0)).clamp(rule.note[3], rule.note[4]);
    let year = w.date.year();
    let n = match wealth_secret(w, p) {
        Some(n) => { if !w.person(p).secrets[n].public { w.person_mut(p).secrets[n].severity = grave; } n }
        None => { w.person_mut(p).secrets.push(Secret { key: "hidden_wealth".into(), args: args! {"year" => year}, severity: grave, known_by: vec![], public: false, fake: false }); w.person(p).secrets.len() - 1 }
    };
    if let Some(e) = knows { let s = &mut w.person_mut(p).secrets[n]; if !s.known_by.contains(&e) { s.known_by.push(e); } }
    Some(n)
}
pub fn whisper(w: &mut World, _ctx: &Ctx) {
    let rs = rules(_ctx.data);
    let rule = &rs.case;
    let all: Vec<PersonId> = w.people.iter().filter(|p| p.active() && !p.backbench && p.influence > rule.whisper[0] && purse::powerful(p) && !p.secrets.iter().any(|s| s.key == "hidden_company")).map(|p| p.id).collect();
    let bankers: Vec<Vec<PersonId>> = { let mut v = vec![vec![]; w.countries.len()]; for p in w.people.iter().filter(|p| p.active() && p.roles[0] == Role::Banker) { v[p.country.i()].push(p.id); } v };
    for p in all { if hides_much(w, p, rs) < rule.whisper[1] { continue; } let l = &bankers[w.person(p).country.i()]; let k = l.get(p.i() % l.len().max(1)).map(|q| E::Person(*q)); note_wealth(w, p, k, rs); }
}
pub fn audit(w: &mut World, a: CountryId, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.case;
    let c = w.person(p).country;
    let power = if a == c { rule.audit[0] + rule.audit[1] * w.country(a).services.counter } else { rule.audit[2] * w.country(a).services.foreign };
    let sum = purse::found(w, p, power, rs);
    if sum < rule.audit_from * income_unit(w, c) { return 0.0; }
    note_wealth(w, p, Some(E::Country(a)), rs);
    let abroad = w.person(p).fortune.assets.iter().filter(|x| !x.declared && x.place != c).max_by(|x, y| x.value.total_cmp(&y.value)).map(|x| x.place);
    let mut args = args! {"who" => E::Person(p), "amount" => money(deals::round2(if a == c { sum } else { fx(w, c, a, sum) }))};
    if let Some(x) = abroad { args.insert("country".into(), json!(E::Country(x))); }
    intel::finding(w, a, E::Person(p), if abroad.is_some() { "finding.people.fortune_abroad" } else { "finding.people.fortune" }, args, rule.audit_sure, true, rs);
    sum
}

pub fn open(w: &mut World, ctx: &Ctx, c: CountryId, who: PersonId, by: &str, evidence: f64) -> Option<u32> {
    let rule = &rules(ctx.data).case;
    if w.person(who).country != c || !matches!(w.person(who).status, LifeStatus::Active | LifeStatus::Retired) { return None; }
    if by != "successor" && by != "order" && strength(w, ctx.data, c) < rule.opens { return None; }
    if let Some(p) = w.interest.probes.iter_mut().find(|p| p.who == who && p.stage.open()) { if p.stage == ProbeStage::Inquiry { p.evidence = (p.evidence + rule.again * evidence).max(evidence); } return Some(p.id); }
    let id = w.interest.id();
    let now = w.date;
    w.interest.probes.push(Probe { id, country: c, who, by: by.into(), since: now, evidence, stage: ProbeStage::Inquiry, moved: now, taken: 0.0, judge: None, papers: vec![] });
    Some(id)
}

pub fn trial_months(w: &World, c: CountryId, rs: &'static Rules) -> f64 {
    let rule = &rs.case;
    let courts = &w.country(c).society.prisons;
    let queue = if courts.judged > 0.0 { courts.backlog() } else { courts.at("backlog") };
    let slow = if queue > 0.0 { (queue / rule.trial_queue[0]).powf(rule.trial_queue[1]) } else { 1.0 };
    rule.trial_days * slow * 12.0 / 365.25
}

pub fn assign(w: &mut World, i: usize) -> Option<PersonId> {
    let (c, who, now) = { let p = &w.interest.probes[i]; (p.country, p.who, p.judge) };
    let sits = |p: &Person| p.country == c && p.active() && p.id != who && p.roles.contains(&Role::Judge);
    if let Some(j) = now.filter(|j| sits(w.person(*j))) { return Some(j); }
    let cases = |j: PersonId| w.interest.probes.iter().filter(|p| p.judge == Some(j)).count();
    let next = w.people.iter().filter(|p| sits(p)).map(|p| p.id).min_by_key(|j| (cases(*j), *j));
    w.interest.probes[i].judge = next;
    next
}
pub fn watch(w: &mut World, ctx: &Ctx) {
    let rule = &rules(ctx.data).case;
    let date = w.date;
    let seen: Vec<(CountryId, PersonId, f64)> = w.interest.deals.iter().filter(|d| d.what == "insider" && !d.told && date.months_since(d.since) == rule.watch_months).filter_map(|d| {
        let f = d.firm?;
        let market = &w.country(f.country()).market;
        let l = market.of(f.idx())?;
        let before = *l.hist.get(l.hist.len().checked_sub(3)?)? as f64;
        let jump = (w.firm(f).share_price / before.max(1e-12)).max(1e-6).ln().abs() / (rule.watch_weeks[0] * rule.watch_weeks[1] * l.var.max(1e-6)).sqrt();
        let large = (d.amount / l.last.max(1e-9) / rule.large).min(1.0);
        let grip = w.country(d.country).market.code.insiders;
        let v = grip * (rule.watch[0] * jump + rule.watch[1] * large) * (rule.watch[2] - rule.watch[3] * w.person(d.taker).traits.cunning);
        (v > rule.watch[4]).then_some((d.country, d.taker, v))
    }).collect();
    for (c, who, v) in seen { open(w, ctx, c, who, "exchange", (rule.watch_evidence[0] + rule.watch_evidence[1] * v).min(rule.watch_evidence[2])); }
}
pub fn guilt(w: &World, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.case;
    let x = w.person(p);
    let money = |k: &str| k.starts_with("sold_") || matches!(k, "bribe_taken" | "bribe_given" | "embezzlement" | "kickbacks" | "skimming" | "insider_trading" | "hidden_wealth" | "slush_fund" | "tax_fraud" | "hidden_company" | "nepotism");
    let deeds = x.secrets.iter().filter(|s| !s.fake && money(&s.key)).map(|s| s.severity).fold(0.0, f64::max);
    let v = x.fortune.total().max(1e-9);
    clamp01(deeds + rule.guilt * (x.fortune.dirty() / v))
}
fn ruling(w: &World, c: CountryId, p: PersonId) -> bool { let x = w.person(p); leader(w, c) == Some(p) || x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| w.country(c).politics.governing(i)) }

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.case;
    let now = w.date;
    if now.month() == 1 { declarations(w, ctx); }
    if now.month() == 3 { missing(w, rs); }
    if now.0 % 3 == 0 { freeze(w, ctx); }
    for i in 0..w.interest.probes.len() { if w.interest.probes[i].stage.open() { step(w, ctx, i); } }
    w.interest.probes.retain(|p| p.stage.open() || now.months_since(p.moved) < rule.kept);
    for c in w.country_ids() {
        let Some(p) = leader(w, c) else { continue };
        let f = &w.person(p).fortune;
        let dirty = f.dirty() > rule.dirty[0] * f.total() || w.interest.lands[c.i()].kickback > rule.dirty[1];
        let l = &mut w.interest.lands[c.i()];
        l.clean = if dirty { (l.clean - rule.clean[0]).max(0.0) } else { (l.clean + rule.clean[1]).min(1.0) };
        let k = l.clean;
        if k > rule.clean_from && w.country(c).full() {
            let rot = lawless(w, ctx.data, c);
            let co = w.country_mut(c);
            co.society.trust = clamp01(co.society.trust + rule.clean_effect[0] * (k - rule.clean_from) * (1.0 - co.society.trust));
            *co.politics.anchors.entry("favor/2".into()).or_insert(0.0) -= rule.clean_effect[1] * k * rot;
        }
    }
}

fn step(w: &mut World, ctx: &Ctx, i: usize) {
    let rs = rules(ctx.data);
    let rule = &rs.case;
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
    let shield = if rules { (rule.shield[0] - ind).max(0.0) * if top { rule.shield[1] } else { 1.0 } } else { 0.0 };
    let hate = boss.map_or(0.0, |b| (-w.person(b).opinion_of(me)).max(0.0));
    let hunted = if rules { 0.0 } else { (rule.hunted[0] - ind).max(0.0) * (if p.by == "successor" || p.by == "order" { rule.hunted[1] } else { 0.0 } + hate) };
    let infl = w.person(who).influence;
    let title = args! {"who" => me, "country" => E::Country(c)};
    if p.stage == ProbeStage::Inquiry {
        let found = purse::found(w, who, s, rs);
        let trail = rule.trail[0] * found / (found + rule.trail[1] * income_unit(w, c)) + rule.trail[2] * evidence(w, c, who, rs);
        let e = p.evidence + rule.step[0] + rule.step[1] * s + rule.step[2] * trail + rule.step[3] * hunted - rule.step[4] * shield - rule.step[5] * lawyers(w, who);
        w.interest.probes[i].evidence = e;
        if e <= 0.0 || now.months_since(p.since) > rule.drop_months { let q = &mut w.interest.probes[i]; q.stage = ProbeStage::Dropped; q.moved = now; return; }
        if e < 1.0 { return; }
        if top && !(ind > rule.leader[0] && s > rule.leader[1]) { w.interest.probes[i].evidence = rule.leader[2]; return; }
        { let q = &mut w.interest.probes[i]; q.stage = ProbeStage::Charged; q.moved = now; }
        assign(w, i);
        let cause = w.cause(None, "cause.people.interest_charged", args! {"who" => me}, false);
        if rules { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = clamp01(pr.scandal + rule.charge[0] * infl); }
        if let Some(k) = w.person(who).party { w.impact(E::Party(c, k), rule.charge[1] * infl, 0.0, cause); }
        public_event(w, &[c], if top { "people.interest_leader_charged" } else { "people.interest_charged" }, rule.loud_charge[0] + rule.loud_charge[1] * infl, title, &[me], Some(cause));
        return;
    }
    if top { return; }
    if (now.months_since(p.moved) as f64) < trial_months(w, c, rs).round() { return; }
    let shown = crate::files::hear(w, ctx, i);
    let held = w.interest.probes[i].evidence;
    let g = guilt(w, who, rs).max(shown);
    let score = rule.score[0] * held.clamp(0.0, rule.score[1]) + rule.score[2] * g + rule.score[3] * hunted - rule.score[4] * shield - rule.score[5] * lawyers(w, who);
    let bad = score > rule.score[6];
    let q = &mut w.interest.probes[i];
    q.moved = now;
    q.stage = if bad { ProbeStage::Convicted } else { ProbeStage::Acquitted };
    if !bad { public_event(w, &[c], "people.interest_acquitted", rule.loud_acquitted[0] + rule.loud_acquitted[1] * infl, title, &[me], None); return; }
    let want = purse::found(w, who, s + rule.seized[0], rs) + rule.seized[1] * w.person(who).fortune.total() * g;
    let got = purse::seize(w, who, want, c, rs);
    w.interest.probes[i].taken = got;
    let cause = w.cause(None, "cause.people.interest_convicted", args! {"who" => me}, false);
    let jail = g > rule.jail[0] || hunted > rule.jail[1];
    let mut a = title;
    a.insert("amount".into(), json!(money(deals::round2(got))));
    if jail { arrest(w, who, cause, rs); intel::tell(w, c, who, rs); crate::files::told(w, ctx.data, c, who); } else if w.person(who).office.is_some() { resign(w, who, Some(cause), true, rs); }
    public_event(w, &[c], if jail { "people.interest_jailed" } else { "people.interest_fined" }, rule.loud_sentence[0] + rule.loud_sentence[1] * infl, a, &[me], Some(cause));
    let others: Vec<PersonId> = w.interest.deals.iter().filter(|x| x.taker == who && x.country == c && now.months_since(x.since) < rule.testimony_months).filter_map(|x| x.by.or(super::chest::behind(x, who))).chain(w.interest.deals.iter().filter(|x| x.via == Some(who) && x.what == "campaign" && x.country == c).filter_map(|x| super::chest::behind(x, who))).collect::<BTreeSet<_>>().into_iter().take(rule.testimony).collect();
    for o in others { open(w, ctx, c, o, "testimony", rule.testimony_evidence); }
}

fn declarations(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.case;
    let now = w.date;
    for c in w.country_ids() {
        if !w.country(c).full() { continue; }
        let s = strength(w, ctx.data, c);
        let u = income_unit(w, c);
        let mut rng = ctx.rng("people.interest.check", c.0 as u64);
        let boss = leader(w, c);
        let list: Vec<(PersonId, f64)> = w.people.iter().filter(|p| p.country == c && p.active() && !p.backbench && purse::powerful(p) && p.fortune.hidden() > rule.declared[0] * u).map(|p| (p.id, purse::found(w, p.id, s, rs) / (p.fortune.hidden() + rule.declared[1] * (p.fortune.total() - p.fortune.hidden()) + rule.declared[2] * u))).collect();
        for (p, gap) in list {
            if Some(p) == boss && played(w, c) && w.interest.lands[c.i()].filed.is_none_or(|f| now.months_since(f.0) > rule.filed_months) { continue; }
            if !rng.chance(rule.checked[0] * s.powf(rule.checked[1]) * gap * (1.0 - rule.checked[2] * lawyers(w, p))) { continue; }
            note_wealth(w, p, Some(E::Country(c)), rs);
            open(w, ctx, c, p, "declaration", rule.checked_evidence);
        }
        if let Some(p) = boss.filter(|p| !played(w, c) || w.country(c).steered("justice") && w.person(*p).fortune.hidden() < u) { let open = w.person(p).fortune.hidden() < u; w.interest.lands[c.i()].filed = Some((now, open)); }
        else if boss.is_some() { secret_event(w, c, "people.interest_declare", rule.loud_declare[0], args! {"country" => E::Country(c)}, &[]); }
    }
}
fn missing(w: &mut World, rs: &'static Rules) {
    let rule = &rs.case;
    let now = w.date;
    for c in w.country_ids() {
        if !played(w, c) || w.interest.lands[c.i()].filed.is_some_and(|f| now.months_since(f.0) <= rule.missing_months) { continue; }
        let Some(p) = leader(w, c) else { continue };
        if w.country(c).steered("justice") {
            w.interest.lands[c.i()].filed = Some((now, false));
            secret_event(w, c, "people.interest_filed", rule.loud_declare[1], args! {"country" => E::Country(c)}, &[]);
            continue;
        }
        let rot = 1.0 - w.country(c).society.trust;
        let pr = &mut w.country_mut(c).services.pressure;
        pr.scandal = clamp01(pr.scandal + rule.missing[0] * (1.0 - rule.missing[1] * rot));
        public_event(w, &[c], "people.interest_undeclared", rule.loud_missing, args! {"who" => E::Person(p)}, &[E::Person(p)], None);
    }
}
pub fn declare(w: &mut World, ctx: &Ctx, c: CountryId, p: PersonId, honest: bool) -> &'static str {
    let rs = rules(ctx.data);
    let rule = &rs.case;
    let now = w.date;
    let u = income_unit(w, c);
    let hidden = w.person(p).fortune.hidden();
    w.interest.lands[c.i()].filed = Some((now, honest || hidden < u));
    if !honest && hidden >= u { return "result.people.declared_false"; }
    let foul = w.person(p).fortune.dirty() > rule.honest[0] * hidden;
    let n = if hidden < u { None } else { note_wealth(w, p, None, rs) };
    { let x = w.person_mut(p); let list = std::mem::take(&mut x.fortune.assets); for mut a in list { a.declared = true; purse::add(&mut x.fortune, a); } }
    if let (true, Some(n)) = (foul, n) { w.person_mut(p).secrets[n].severity *= rule.honest[1]; press::secret_out(w, ctx, p, n, None); }
    else if let Some(n) = n { let s = &mut w.person_mut(p).secrets[n]; s.public = true; s.severity = rule.honest[2]; }
    if hidden >= u { return "result.people.declared_all"; }
    { let x = w.person_mut(p); for a in &mut x.fortune.assets { a.value *= 1.0 - a.dirty as f64; a.dirty = 0.0; } purse::settle(x); }
    let l = &mut w.interest.lands[c.i()];
    l.clean = clamp01(l.clean + rule.honest[3]);
    w.country_mut(c).society.trust = clamp01(w.country(c).society.trust + rule.honest[4]);
    "result.people.declared_clean"
}

pub fn blocked(w: &World, by: CountryId, on: CountryId) -> bool { let iso = &w.country(on).iso3; w.country(by).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, on: true, .. } if country == iso)) }
pub fn freeze(w: &mut World, ctx: &Ctx) {
    let rule = &rules(ctx.data).case;
    let _ = ctx;
    let now = w.date;
    let marked: Vec<PersonId> = w.people.iter().filter(|p| p.fortune.assets.iter().any(|a| a.place != p.country && (a.frozen.is_some() || a.kind != AssetKind::Crypto)) && (p.office.is_some() || p.influence > rule.freeze[0] || p.fortune.assets.iter().any(|a| a.frozen.is_some()))).map(|p| p.id).collect();
    let mut walls: std::collections::BTreeMap<(CountryId, CountryId), bool> = Default::default();
    for p in marked {
        let c = w.person(p).country;
        let places: BTreeSet<CountryId> = w.person(p).fortune.assets.iter().map(|a| a.place).filter(|x| *x != c).collect();
        for place in places {
            let shut = *walls.entry((place, c)).or_insert_with(|| blocked(w, place, c) || crate::attitude::at_war(w, place, c));
            let shut = shut || w.diplomacy.marked(place, E::Person(p), NamedKind::Listed);
            let mut sum = 0.0;
            let x = w.person_mut(p);
            let first = !x.fortune.assets.iter().any(|a| a.place == place && a.frozen.is_some());
            for a in x.fortune.assets.iter_mut().filter(|a| a.place == place) {
                if shut && a.frozen.is_none() && (a.trace > rule.freeze[1] as f32 || a.declared) { a.frozen = Some(now); sum += a.value; } else if !shut { a.frozen = None; }
            }
            if !first { continue; }
            if sum > rule.freeze_loud * income_unit(w, c) && leader(w, c) == Some(p) { public_event(w, &[c, place], "people.interest_frozen", rule.loud_frozen[0], args! {"who" => E::Person(p), "country" => E::Country(place), "amount" => money(deals::round2(sum))}, &[E::Person(p), E::Country(place)], None); }
            else if sum > 0.0 && leader(w, c) == Some(p) { secret_event(w, c, "people.interest_frozen", rule.loud_frozen[1], args! {"who" => E::Person(p), "country" => E::Country(place), "amount" => money(deals::round2(sum))}, &[E::Person(p)]); }
        }
    }
}

pub fn changes(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let now = w.date;
    for c in w.country_ids() {
        let new = leader(w, c);
        let old = w.interest.lands[c.i()].leader;
        if new == Some(old) || new.is_none() { continue; }
        let since = w.interest.lands[c.i()].since;
        let (fx, unit) = (w.country(c).econ.m.fx, income_unit(w, c));
        let rot = lawless(w, ctx.data, c);
        let next = new.unwrap_or_default();
        let share = if played(w, c) { 0.0 } else { super::offers::habit(w, next, rot, rs) };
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
    let rule = &rs.case;
    let me = E::Person(old);
    let d = ctx.data;
    let known = evidence(w, c, old, rs);
    let ind = policy(w, d, c, "judicial_independence");
    let hate = new.map_or(rule.hate_none, |n| (-w.person(n).opinion_of(me)).max(0.0));
    let x = w.person(old);
    let charged = w.interest.probes.iter().any(|p| p.who == old && p.stage == ProbeStage::Charged);
    let threat = clamp01(rule.threat[0] * known * (rule.threat[1] + rule.threat[2] * strength(w, d, c)) + rule.threat[3] * guilt(w, old, rs) * (1.0 - ind) * (rule.threat[4] + hate) + rule.threat[5] * hate * (1.0 - ind) + if violent { rule.threat[6] } else { 0.0 } + if charged { rule.threat[7] } else { 0.0 });
    let away: f64 = x.fortune.assets.iter().filter(|a| a.place != c && a.frozen.is_none()).map(|a| a.value).sum();
    let has = |k: &str| f64::from(x.fortune.owns(k));
    let escape = clamp01(rule.escape[0] * has("refuge") + rule.escape[1] * has("passport") + rule.escape[2] * has("guard") + rule.escape[3] * has("bunker") + rule.escape[4] * has("plane") + rule.escape[5] * away / (away + rule.escape[6] * income_unit(w, c)) + rule.escape[7] * x.traits.cunning - if violent { rule.escape[8] } else { 0.0 });
    Odds { threat, escape }
}
pub fn fate(w: &mut World, ctx: &Ctx, c: CountryId, old: PersonId, new: PersonId) {
    let rs = rules(ctx.data);
    let rule = &rs.case;
    let fall = w.country(c).politics.past.last().and_then(|g| g.fall.clone()).unwrap_or_default();
    let violent = matches!(fall.as_str(), "coup" | "revolution");
    let o = odds(w, ctx, c, old, Some(new), violent);
    let me = E::Person(old);
    let infl = w.person(old).influence;
    let loud = rule.loud_fate[0] + rule.loud_fate[1] * infl;
    if o.threat < rule.quiet[0] {
        if guilt(w, old, rs) > rule.quiet[1] { public_event(w, &[c], "people.interest_fate_quiet", loud - rule.loud_fate[2], args! {"who" => me, "country" => E::Country(c)}, &[me], None); }
        return;
    }
    let cause = w.cause(None, "cause.people.interest_fate", args! {"who" => me}, false);
    if o.escape > if violent { rule.flees[0] } else { rule.flees[1] } && o.escape + rule.flees[2] > o.threat * rule.flees[3] {
        let host = w.person(old).fortune.goods.iter().find(|g| g.id == "refuge").and_then(|g| if let Some(E::Country(x)) = g.target { Some(x) } else { None })
            .or_else(|| w.person(old).fortune.assets.iter().filter(|a| a.place != c).max_by(|a, b| a.value.total_cmp(&b.value)).map(|a| a.place)).or_else(|| purse::haven(w, ctx.data, old));
        if let Some(h) = host.filter(|h| w.country(*h).alive()) {
            let home: f64 = w.person(old).fortune.assets.iter().filter(|a| a.place == c).map(|a| a.value).sum();
            let warm = w.diplomacy.score(c, h) > rule.handed[0] && policy(w, ctx.data, h, "judicial_independence") > rule.handed[1] && guilt(w, old, rs) > rule.handed[2] && !violent;
            if warm { public_event(w, &[c, h], "people.interest_fate_handed", loud + rule.loud_fate[3], args! {"who" => me, "country" => E::Country(h), "home" => E::Country(c)}, &[me, E::Country(h)], Some(cause)); open(w, ctx, c, old, "successor", rule.handed[3]); return; }
            let got = { let x = w.person_mut(old); let mut sum = 0.0; x.fortune.assets.retain(|a| if a.place == c { sum += a.value; false } else { true }); x.status = LifeStatus::Exiled; x.office = None; x.region = None; purse::settle(x); sum };
            let co = w.country_mut(c);
            let gov = co.econ.gov;
            if let Some(acc) = deals::capital_group(w, c) { w.country_mut(c).econ.ledger.pay(acc, gov, got.min(home), Flow::Seizure); }
            public_event(w, &[c, h], "people.interest_fate_exile", loud + rule.loud_fate[4], args! {"who" => me, "country" => E::Country(h), "home" => E::Country(c), "amount" => money(deals::round2(w.person(old).fortune.total() - w.person(old).fortune.shares))}, &[me, E::Country(h)], Some(cause));
            return;
        }
    }
    open(w, ctx, c, old, "successor", rule.successor[0] + rule.successor[1] * o.threat);
    if violent && o.threat > rule.prison[0] { arrest(w, old, cause, rs); let got = purse::found(w, old, rule.prison[1], rs); let got = purse::seize(w, old, got, c, rs); public_event(w, &[c], "people.interest_fate_jail", loud + rule.loud_fate[5], args! {"who" => me, "country" => E::Country(c), "amount" => money(deals::round2(got))}, &[me], Some(cause)); return; }
    public_event(w, &[c], "people.interest_fate_trial", loud, args! {"who" => me, "country" => E::Country(c)}, &[me], Some(cause));
}

pub fn exposure(w: &World, ctx: &Ctx, p: PersonId) -> Vec<(&'static str, f64)> {
    let rs = rules(ctx.data);
    let rule = &rs.case;
    let x = w.person(p);
    let c = x.country;
    let u = income_unit(w, c);
    let s = strength(w, ctx.data, c);
    let found = purse::found(w, p, s, rs);
    let deals: f64 = w.interest.deals.iter().filter(|d| (d.taker == p || d.payer == E::Person(p)) && !d.told).map(|d| d.gravity * rule.told[0] * (d.knows.len() as f64).sqrt() * if d.state == DealState::Broken { rule.told[1] } else { 1.0 }).sum();
    let show: f64 = x.fortune.goods.iter().filter(|g| !g.out).map(|g| super::shop::show(ctx.data, &g.id)).sum();
    let afar = x.secrets.iter().filter(|z| !z.public && z.known_by.iter().any(|e| matches!(e, E::Country(k) if *k != c))).map(|z| z.severity).fold(0.0, f64::max);
    let probe = w.interest.probes.iter().find(|q| q.who == p && q.stage.open());
    let seen = probe.is_some_and(|q| q.stage == ProbeStage::Charged || w.country(c).services.counter > rule.seen_counter || !ruling(w, c, p));
    let mut v = vec![("assets", rule.exposure[0] * found / (found + rule.exposure[1] * u)), ("deals", rule.exposure[2] * (1.0 - (-deals).exp())), ("show", rule.exposure[3] * (1.0 - (-show).exp())), ("foreign", rule.exposure[4] * afar), ("probe", if seen { rule.exposure[5] * probe.map_or(0.0, |q| q.evidence.clamp(rule.exposure[6], 1.0)) } else { 0.0 })];
    let sum: f64 = v.iter().map(|x| x.1).sum();
    if x.fortune.owns("lawyers") { v.push(("lawyers", rule.cover[0] * sum)); }
    if x.fortune.owns("foundation") { v.push(("foundation", rule.cover[1] * sum)); }
    v.retain(|x| x.1.abs() > 1e-4);
    v
}
