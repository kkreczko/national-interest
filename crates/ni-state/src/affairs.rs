use crate::honest::{policy, risk};
use ni_core::prelude::*;
use ni_people::{interest::risk::open, make::{Maker, Spec, clamp01}, ops::{public_event, resign}, talk::money};
use EntityRef as E;

pub const WAYS: [&str; 5] = ["press", "prosecutors", "insider", "firm", "abroad"];
const PROSECUTORS: usize = 1;
const LAW_HOME: &str = "USA";

fn sought_abroad(w: &World, d: &GameData, c: CountryId) -> f64 {
    let r = bureau_rules(d);
    let co = w.country(c);
    let bought = w.trade.flow.get(c.i()).map_or(0.0, |row| row.iter().zip(&w.countries).filter(|(v, _)| **v > 0.0).map(|(v, from)| *v as f64 * risk(from, d, r)).sum());
    bought / (co.econ.m.gdp / co.econ.m.fx.max(1e-9)).max(1e-9)
}
pub fn eyes(w: &World, d: &GameData, c: CountryId, k: usize) -> [f64; 5] { by_body(bureau_rules(d), who_can_know(w, d, c), k) }
fn by_body(r: &BureauRules, mut eye: [f64; 5], k: usize) -> [f64; 5] { for x in &mut eye[3..] { *x *= r.payer[k]; } eye }
fn who_can_know(w: &World, d: &GameData, c: CountryId) -> [f64; 5] {
    let (co, r) = (w.country(c), bureau_rules(d));
    let press = policy(co, d, "press_freedom");
    let voice = if co.media.is_empty() { r.no_media } else { 1.0 };
    let sour = co.regions.iter().map(|x| x.groups[GroupKind::PublicServants.i()].approval * x.pop.total()).sum::<f64>() / co.population().max(1e-9);
    let law = risk(co, d, r);
    [r.eye[0] * press.powf(r.press_power) * voice, r.eye[1] * law, r.eye[2] * press * ((1.0 - sour).clamp(0.0, 1.0).powi(2) + r.leak * co.bureaus.strain.min(1.0)), r.eye[3] * law, r.eye[4] * sought_abroad(w, d, c)]
}
fn ruling(w: &World, p: PersonId) -> bool { let x = w.person(p); x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| w.country(x.country).politics.governing(i)) }

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let r = bureau_rules(ctx.data);
    follow(w, ctx, c);
    if w.country(c).bureaus.months < r.settle { return; }
    let eye = who_can_know(w, ctx.data, c);
    let now = w.date;
    let begin = w.country(c).bureaus.months == r.settle;
    let stood = administration_since(ctx.data, &w.country(c).iso3, now).map_or(0.0, |d| now.months_since(d) as f64);
    let mut ripe = vec![];
    for (k, x) in w.country_mut(c).bureaus.desks.iter_mut().enumerate() {
        let looked = if x.inquiry.is_some_and(|q| q > now) { 1.0 + r.inquiry[1] / r.looked } else { 1.0 };
        let still = x.hit.map_or(1.0, |h| (now.months_since(h) as f64 / r.quiet).min(1.0));
        let deeds = r.affair / 12.0 * r.affair_weight[k] * (1.0 - x.honest);
        for (i, (t, seen)) in x.trails.iter_mut().zip(by_body(r, eye, k)).enumerate() {
            let step = deeds * seen;
            if begin { *t = standing(step, stood); continue; }
            t.seen += step * still * if i == PROSECUTORS { looked } else { 1.0 };
            t.months += 1.0;
            if t.seen >= 1.0 { ripe.push((k, i, t.months.min(r.buried as f64))); *t = Trail::default(); x.hit = Some(now); }
        }
    }
    for (k, i, months) in ripe { break_out(w, ctx, c, k, WAYS[i], months); }
}

pub fn standing(step: f64, months: f64) -> Trail {
    let seen = (step * months).fract();
    Trail { seen, months: if step > 0.0 { seen / step } else { 0.0 } }
}

pub fn part(r: &BureauRules, staff: f64, rank: f64) -> f64 {
    (staff * 1000.0 / r.span).max(1.0).powf(rank.clamp(0.0, 1.0) - 1.0)
}
fn income(gdp: f64, people: f64) -> f64 { gdp / people.max(1e-9) }
pub fn weight(r: &BureauRules, severity: f64) -> f64 {
    let top = r.law_level[4];
    let months = |level: f64| r.law_months[(r.law_months.len() - 1).saturating_sub((top - level).round() as usize)];
    months(severity * top) / months(r.law_usual)
}
pub fn severity(d: &GameData, co: &Country, usd: f64, high: bool) -> f64 {
    let r = bureau_rules(d);
    let home = d.find_country(LAW_HOME).map_or(1.0, |h| { let h = &d.countries[h.i()]; income(h.ind("gdp_musd") * 1e6, h.ind("population")) });
    let here = income(co.econ.m.gdp / co.econ.m.fx.max(1e-9) * 1e6, co.population() * 1000.0);
    let sum = usd * 1e6 * home / here.max(1e-9);
    let [base, again, office, least, top] = r.law_level;
    let level = base + again + r.law_step * r.law_sums.iter().filter(|x| sum > **x).count() as f64;
    (if high { (level + office).max(least) } else { level }).min(top) / top
}

fn suspect(w: &mut World, ctx: &Ctx, c: CountryId, k: usize) -> PersonId {
    let r = bureau_rules(ctx.data);
    let fresh = |w: &World, p: PersonId| !w.country(c).bureaus.affairs.iter().any(|a| a.who == p) && !w.interest.probes.iter().any(|q| q.who == p && q.stage.open());
    let fits = |x: &Person| match k { REGIONS => x.roles[0] == Role::Governor, COURTS => x.roles[0] == Role::Judge, MINISTRIES | TENDERS => x.office.is_some_and(|o| Office::CABINET.contains(&o)), _ => false };
    let found = w.people.iter().filter(|x| x.country == c && x.active() && !x.backbench && fits(x) && x.traits.integrity < r.weak).min_by(|a, b| a.traits.integrity.total_cmp(&b.traits.integrity).then(a.id.cmp(&b.id))).map(|x| x.id).filter(|p| fresh(w, *p));
    if let Some(p) = found { return p; }
    let role = match k { CUSTOMS | POLICE => Role::Officer, COURTS => Role::Judge, _ => Role::Politician };
    let party = if matches!(k, MINISTRIES | REGIONS | TENDERS) { let g = &w.country(c).politics.government; g.coalition.first().copied() } else { None };
    let mut seed = Rng::derive(w.seed, w.date.0 as u64, "state.suspect", (c.0 as u64) << 24 | (w.country(c).bureaus.affairs.len() as u64) << 8 | k as u64);
    let influence = seed.range(r.nobody[0], r.nobody[1]);
    let p = Maker::new(w, ctx.data, c, seed).person(w, role, Spec { influence, party, wealth: r.nobody_wealth, ..Default::default() });
    let x = &mut w.person_mut(p).traits;
    x.integrity = x.integrity.min(r.weak);
    p
}

pub fn break_out(w: &mut World, ctx: &Ctx, c: CountryId, k: usize, by: &str, months: f64) -> PersonId {
    let r = bureau_rules(ctx.data);
    let who = suspect(w, ctx, c, k);
    let me = E::Person(who);
    let co = w.country(c);
    let press = policy(co, ctx.data, "press_freedom");
    let rank = w.person(who).influence;
    let staff = co.bureaus.desks[if k == TENDERS { MINISTRIES } else { k }].staff;
    let amount = (co.econ.m.gdp * co.bureaus.desks[k].taken * months / 12.0 * part(r, staff, rank)).max(co.econ.m.gdp * 1e-12);
    let high = w.person(who).office.is_some() || w.person(who).roles[0] == Role::Governor;
    let severity = severity(ctx.data, co, amount / co.econ.m.fx.max(1e-9), high);
    let grave = weight(r, severity);
    let free = co.politics.regime.democratic();
    let rules = ruling(w, who);
    let amount = { let m = 10f64.powf(amount.log10().floor() - 1.0); (amount / m).round() * m };
    let year = w.date.year();
    w.person_mut(who).secrets.push(Secret { key: "bribe_taken".into(), args: args! {"year" => year}, severity, known_by: vec![], public: true, fake: false });
    let desk = format!("#desk.{}", DESKS[k]);
    let a = args! {"who" => me, "country" => E::Country(c), "body" => desk, "amount" => money(amount), "by" => format!("#affair.by.{by}")};
    let cause = w.cause(None, "cause.state.affair", a.clone(), false);
    let loud = r.loud_affair[0] + r.loud_affair[1] * rank + if rules { r.loud_affair[2] } else { 0.0 };
    let loud = loud * severity * r.law_level[4] / r.law_usual;
    public_event(w, &[c], "state.affair", loud, a, &[me], Some(cause));
    let pr = &mut w.country_mut(c).services.pressure;
    pr.scandal = clamp01(pr.scandal + grave * (r.scandal[0] + if rules { r.scandal[1] * rank } else { 0.0 }) * (r.scandal_press[0] + r.scandal_press[1] * press));
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -r.anger * grave * (r.anger_rank + rank) * press, 0.0, cause); }
    if let Some(p) = w.person(who).party { w.impact(E::Party(c, p), -r.party * grave * (r.party_rank + rank), 0.0, cause); }
    let probe = proceed(w, ctx, c, who, by);
    let date = w.date;
    w.country_mut(c).bureaus.affairs.push(Affair { date, desk: k as u8, who, amount, by: by.into(), end: "open".into(), probe });
    let leader = ni_people::interest::leader(w, c);
    let minister = w.person(who).office.is_some() && leader != Some(who);
    if minister && free {
        let fond = leader.map_or(0.0, |l| w.person(l).opinion_of(me));
        if w.country(c).services.pressure.scandal * press + r.fall[0] * severity - r.fall[1] * fond > r.step_down { resign(w, who, Some(cause), true, ni_people::rules::rules(ctx.data)); }
    }
    who
}

fn proceed(w: &mut World, ctx: &Ctx, c: CountryId, who: PersonId, by: &str) -> Option<u32> {
    let r = bureau_rules(ctx.data);
    open(w, ctx, c, who, if by == "press" { "press" } else { "reported" }, r.evidence[0] + r.evidence[1] * risk(w.country(c), ctx.data, r))
}

fn within_reach(w: &World, c: CountryId, who: PersonId) -> bool { let x = w.person(who); x.country == c && matches!(x.status, LifeStatus::Active | LifeStatus::Retired) }
fn follow(w: &mut World, ctx: &Ctx, c: CountryId) {
    let r = bureau_rules(ctx.data);
    let now = w.date;
    let waiting: Vec<(usize, PersonId, String)> = w.country(c).bureaus.affairs.iter().enumerate().filter(|a| a.1.end == "open" && a.1.probe.is_none()).map(|(i, a)| (i, a.who, a.by.clone())).collect();
    for (i, who, by) in waiting { let probe = proceed(w, ctx, c, who, &by); w.country_mut(c).bureaus.affairs[i].probe = probe; }
    let ends: Vec<(usize, &'static str)> = w.country(c).bureaus.affairs.iter().enumerate().filter(|a| a.1.end == "open").filter_map(|(i, a)| {
        let end = match a.probe.and_then(|p| w.interest.probes.iter().find(|q| q.id == p)) {
            Some(q) => match q.stage { ProbeStage::Convicted => "convicted", ProbeStage::Acquitted => "acquitted", ProbeStage::Dropped => "dropped", _ => return None },
            None => if now.months_since(a.date) >= r.buried || !within_reach(w, c, a.who) { "buried" } else { return None },
        };
        Some((i, end))
    }).collect();
    for (i, end) in ends {
        let rank = w.person(w.country(c).bureaus.affairs[i].who).influence;
        let b = &mut w.country_mut(c).bureaus;
        b.affairs[i].end = end.into();
        let hope = (b.at("risk") / (r.risk[0] + r.risk[1])).clamp(r.hope_span[0], r.hope_span[1]);
        b.bite = (b.bite + if end == "convicted" { r.convicted * (1.0 - hope) * (1.0 + rank) } else { -r.freed * hope * (1.0 + rank) }).clamp(-r.bite_most, r.bite_most);
    }
    let b = &mut w.country_mut(c).bureaus;
    b.affairs.retain(|a| a.end == "open" || now.months_since(a.date) < r.affairs_kept);
}
