use crate::honest::{policy, risk};
use ni_core::prelude::*;
use ni_people::{interest::risk::open, make::{Maker, Spec, clamp01}, ops::{public_event, resign}, talk::money};
use EntityRef as E;

pub const WAYS: [&str; 3] = ["press", "prosecutors", "insider"];

pub fn eyes(w: &World, d: &GameData, c: CountryId) -> [f64; 3] {
    let (co, r) = (w.country(c), bureau_rules(d));
    let press = policy(co, d, "press_freedom");
    let voice = if co.media.is_empty() { r.no_media } else { 1.0 };
    let sour = co.regions.iter().map(|x| x.groups[GroupKind::PublicServants.i()].approval * x.pop.total()).sum::<f64>() / co.population().max(1e-9);
    [r.eye[0] * press.powf(r.press_power) * voice, r.eye[1] * risk(co, d, r), r.eye[2] * press * ((1.0 - sour).clamp(0.0, 1.0).powi(2) + r.leak * co.bureaus.strain.min(1.0))]
}
fn ruling(w: &World, p: PersonId) -> bool { let x = w.person(p); x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| w.country(x.country).politics.governing(i)) }

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let r = bureau_rules(ctx.data);
    follow(w, r, c);
    if w.country(c).bureaus.months < r.settle { return; }
    if w.country(c).bureaus.months == r.settle { let mut rng = ctx.rng("state.trails", c.0 as u64); for x in &mut w.country_mut(c).bureaus.desks { x.trail = rng.f(); } return; }
    let eye = eyes(w, ctx.data, c);
    let now = w.date;
    let mut rng = ctx.rng("state.affairs", c.0 as u64);
    let sum: f64 = eye.iter().sum();
    let mut ripe = None;
    let b = &mut w.country_mut(c).bureaus;
    for (k, x) in b.desks.iter_mut().enumerate() {
        let looked = if x.inquiry.is_some_and(|q| q > now) { 1.0 + r.inquiry[1] / r.looked } else { 1.0 };
        let still = x.hit.map_or(1.0, |h| (now.months_since(h) as f64 / r.quiet).min(1.0));
        x.trail += r.affair / 12.0 * r.affair_weight[k] * (1.0 - x.honest) * sum * looked * still * (1.0 + r.spread * rng.range(-1.0, 1.0));
        if x.trail >= 1.0 && ripe.is_none() { x.trail = 0.0; x.hit = Some(now); ripe = Some(k); }
    }
    let Some(k) = ripe else { return };
    let by = WAYS[rng.weighted(&eye).unwrap_or(0)];
    break_out(w, ctx, c, k, by, &mut rng);
}

fn suspect(w: &mut World, ctx: &Ctx, c: CountryId, k: usize, rng: &mut Rng) -> PersonId {
    let r = bureau_rules(ctx.data);
    let fresh = |w: &World, p: PersonId| !w.country(c).bureaus.affairs.iter().any(|a| a.who == p) && !w.interest.probes.iter().any(|q| q.who == p && q.stage.open());
    let fits = |x: &Person| match k { REGIONS => x.roles[0] == Role::Governor, COURTS => x.roles[0] == Role::Judge, MINISTRIES | TENDERS => x.office.is_some_and(|o| Office::CABINET.contains(&o)), _ => false };
    let found = w.people.iter().filter(|x| x.country == c && x.active() && !x.backbench && fits(x) && x.traits.integrity < r.weak).min_by(|a, b| a.traits.integrity.total_cmp(&b.traits.integrity).then(a.id.cmp(&b.id))).map(|x| x.id).filter(|p| fresh(w, *p));
    if let Some(p) = found { return p; }
    let role = match k { CUSTOMS | POLICE => Role::Officer, COURTS => Role::Judge, _ => Role::Politician };
    let influence = rng.range(r.nobody[0], r.nobody[1]);
    let party = if matches!(k, MINISTRIES | REGIONS | TENDERS) { let g = &w.country(c).politics.government; g.coalition.first().copied() } else { None };
    let seed = Rng::derive(w.seed, w.date.0 as u64, "state.suspect", (c.0 as u64) << 8 | k as u64);
    let p = Maker::new(w, ctx.data, c, seed).person(w, role, Spec { influence, party, wealth: r.nobody_wealth, ..Default::default() });
    let x = &mut w.person_mut(p).traits;
    x.integrity = x.integrity.min(r.weak);
    p
}

pub fn break_out(w: &mut World, ctx: &Ctx, c: CountryId, k: usize, by: &str, rng: &mut Rng) -> PersonId {
    let r = bureau_rules(ctx.data);
    let who = suspect(w, ctx, c, k, rng);
    let me = E::Person(who);
    let co = w.country(c);
    let press = policy(co, ctx.data, "press_freedom");
    let amount = (co.econ.m.gdp * co.bureaus.desks[k].taken * (rng.normal() * r.amount[0] - r.amount[1]).exp()).max(co.econ.m.gdp * 1e-7);
    let free = co.politics.regime.democratic();
    let rules = ruling(w, who);
    let rank = w.person(who).influence;
    let severity = (r.severity[0] + r.severity[1] * rng.f() + r.severity[2] * (1.0 - co.bureaus.desks[k].honest)).min(r.severity[3]);
    let amount = { let m = 10f64.powf(amount.max(1e-6).log10().floor() - 1.0); (amount / m).round() * m };
    let year = w.date.year();
    w.person_mut(who).secrets.push(Secret { key: "bribe_taken".into(), args: args! {"year" => year}, severity, known_by: vec![], public: true, fake: false });
    let desk = format!("#desk.{}", DESKS[k]);
    let a = args! {"who" => me, "country" => E::Country(c), "body" => desk, "amount" => money(amount), "by" => format!("#affair.by.{by}")};
    let cause = w.cause(None, "cause.state.affair", a.clone(), false);
    let loud = r.loud_affair[0] + r.loud_affair[1] * rank + if rules { r.loud_affair[2] } else { 0.0 };
    public_event(w, &[c], "state.affair", loud, a, &[me], Some(cause));
    let pr = &mut w.country_mut(c).services.pressure;
    pr.scandal = clamp01(pr.scandal + (r.scandal[0] + if rules { r.scandal[1] * rank } else { 0.0 }) * (r.scandal_press[0] + r.scandal_press[1] * press));
    for g in GroupKind::ALL { w.impact(E::Group(c, g.i() as u8), -r.anger * (r.anger_rank + rank) * press, 0.0, cause); }
    if let Some(p) = w.person(who).party { w.impact(E::Party(c, p), -r.party * (r.party_rank + rank), 0.0, cause); }
    let probe = open(w, ctx, c, who, if by == "press" { "press" } else { "reported" }, r.evidence[0] + r.evidence[1] * risk(w.country(c), ctx.data, r));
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

fn follow(w: &mut World, r: &BureauRules, c: CountryId) {
    let now = w.date;
    let ends: Vec<(usize, &'static str)> = w.country(c).bureaus.affairs.iter().enumerate().filter(|a| a.1.end == "open").filter_map(|(i, a)| {
        let end = match a.probe.and_then(|p| w.interest.probes.iter().find(|q| q.id == p)) {
            Some(q) => match q.stage { ProbeStage::Convicted => "convicted", ProbeStage::Acquitted => "acquitted", ProbeStage::Dropped => "dropped", _ => return None },
            None => if now.months_since(a.date) >= r.buried { "buried" } else { return None },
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
