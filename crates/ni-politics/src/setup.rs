use crate::{government, support};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct RawParty { short: String, name_pl: String, name_en: String, color: String, leader: String, female: bool, views: Views, seats: u32, vote: f64, polls: f64, lead: bool, gov: bool, support: bool, outcast: bool, regional: bool, strongholds: BTreeMap<String, f64> }
#[derive(Deserialize)]
struct RawChamber { name_pl: String, name_en: String, seats: u32, voting: Voting, threshold: f64, constitutional: f64 }
#[derive(Deserialize)]
struct RawPresident { name: String, female: bool, party: String, next: String, term_months: i32, powers: f64, veto_override: f64 }
#[derive(Deserialize)]
struct RawHeir { name: String, born: i32 }
#[derive(Deserialize)]
struct RawRuler { name: String, born: i32, heir: Option<RawHeir>, clarity: f64 }
#[derive(Deserialize)]
struct Raw { regime: Regime, chamber: RawChamber, term_months: i32, next_election: Option<String>, parties: Vec<RawParty>, president: Option<RawPresident>, ruler: Option<RawRuler>, fourth: String, pillars: Option<[f64; 4]>, pillar_power: Option<[f64; 4]>, #[serde(default)] emergency: Option<String> }
#[derive(Deserialize)]
struct RawSimple { regime: Regime, next_election: Option<String>, term_months: i32, views: Views, power: f64 }

pub fn date(s: &str) -> Option<Date> { let (y, m) = s.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok().filter(|m| (1..=12).contains(m))?)) }

pub fn init(w: &mut World, ctx: &Ctx) {
    let simple: BTreeMap<String, RawSimple> = ctx.data.extra("politics/defaults.json").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let start = w.date;
    for c in &mut w.countries {
        let raw = ctx.data.extra(&format!("politics/{}.json", c.iso3)).map(|v| serde_json::from_value::<Raw>(v).unwrap_or_else(|e| panic!("politics/{}.json: {e}", c.iso3)));
        match raw { Some(r) => full(c, ctx.data, r, start), None => basic(c, ctx, simple.get(&c.iso3), start) }
        open(c, ctx, start);
    }
}

pub fn open(c: &mut Country, ctx: &Ctx, start: Date) {
    let d = &ctx.data.countries[c.id.i()];
    let p = &mut c.politics;
    p.norms = c.policies.clone();
    p.center = center(p);
    p.legitimacy = if p.regime.democratic() { 0.3 + 0.3 * d.ind("voice") + 0.2 * d.ind("rule_of_law") + 0.15 * d.ind("stability") } else { 0.3 + 0.35 * d.ind("stability") + 0.2 * d.ind("gov_eff") };
    relations(p);
    government::share_portfolio(p);
    support::calibrate(c);
    support::polls(c);
    support::update_approval(c);
    government::open_term(c, ctx.data, start);
}
pub fn fresh(c: &mut Country, ctx: &Ctx, regime: Regime, views: Views, start: Date) {
    c.politics = Politics { capital: 45.0, capital_gain: 5.0, approval: 0.55, stability: 0.5, legitimacy: 0.5, ..Default::default() };
    basic(c, ctx, Some(&RawSimple { regime, next_election: None, term_months: 48, views, power: if regime.democratic() { 0.42 } else { 0.7 } }), start);
    c.politics.next_election = Some(start.plus(if regime.democratic() { 9 } else { 24 }));
}

fn center(p: &Politics) -> Views {
    let all: f64 = p.parties.iter().map(|q| q.seats as f64).sum();
    let mut v = [0.0; 4];
    for q in &p.parties { for i in 0..4 { v[i] += q.views[i] * q.seats as f64 / all.max(1.0); } }
    v
}
pub fn relations(p: &mut Politics) {
    let lead = p.government.coalition.first().map_or(p.center, |i| p.parties[*i as usize].views);
    let democratic = p.regime.democratic();
    for i in 0..p.parties.len() {
        let gov = p.governing(i as u8);
        let q = &mut p.parties[i];
        let d = view_distance(&q.views, &lead);
        q.relation = if gov { 0.7 - 0.9 * d } else if q.relation > 0.0 { q.relation } else if democratic { (-0.05 - 1.0 * d).max(-0.8) } else { (0.1 - d).max(-0.8) };
    }
}

fn pillars(r: Regime) -> ([f64; 4], [f64; 4]) {
    match r {
        x if x.democratic() => ([0.68, 0.64, 0.62, 0.58], [0.3, 0.35, 0.55, 0.35]),
        Regime::AbsoluteMonarchy => ([0.74, 0.76, 0.7, 0.62], [0.55, 0.7, 0.6, 0.45]),
        Regime::OneParty => ([0.72, 0.76, 0.6, 0.7], [0.7, 0.85, 0.4, 0.9]),
        Regime::Theocracy => ([0.7, 0.72, 0.5, 0.75], [0.8, 0.75, 0.4, 0.9]),
        Regime::Junta => ([0.68, 0.66, 0.5, 0.5], [0.95, 0.7, 0.4, 0.3]),
        _ => ([0.64, 0.7, 0.6, 0.58], [0.75, 0.8, 0.5, 0.45]),
    }
}

fn full(c: &mut Country, data: &GameData, r: Raw, start: Date) {
    let all_regions: Vec<RegionId> = c.regions.iter().map(|x| x.id).collect();
    let p = &mut c.politics;
    p.regime = r.regime;
    p.chamber = Chamber { name_pl: r.chamber.name_pl, name_en: r.chamber.name_en, voting: r.chamber.voting, threshold: r.chamber.threshold, constitutional: r.chamber.constitutional };
    p.seats_total = r.chamber.seats;
    p.term_months = r.term_months;
    p.next_election = r.next_election.as_deref().and_then(date);
    p.emergency = r.emergency.as_deref().and_then(date);
    p.fourth = r.fourth;
    (p.pillars, p.pillar_power) = pillars(r.regime);
    if let Some(x) = r.pillars { p.pillars = x; }
    if let Some(x) = r.pillar_power { p.pillar_power = x; }
    let find = |s: &str| r.parties.iter().position(|q| q.short == s).map(|i| i as u8);
    p.presidency = r.president.map(|x| Presidency { person: None, name: x.name, female: x.female, party: find(&x.party), next: date(&x.next).unwrap_or(start.plus(48)), term_months: x.term_months, powers: x.powers, veto_override: x.veto_override });
    p.ruler = r.ruler.map(|x| Ruler { person: None, name: x.name, female: false, born: x.born, heir: x.heir.map(|h| Heir { person: None, name: h.name, female: false, born: h.born }), clarity: x.clarity });
    let mut coalition: Vec<(bool, u32, u8)> = r.parties.iter().enumerate().filter(|(_, q)| q.gov).map(|(i, q)| (q.lead, q.seats, i as u8)).collect();
    coalition.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
    p.government.coalition = coalition.iter().map(|x| x.2).collect();
    p.parties = r.parties.into_iter().map(|q| {
        let mut st: Vec<(RegionId, f64)> = q.strongholds.iter().filter_map(|(k, v)| Some((data.find_region(k)?, *v))).collect();
        if q.regional { for x in &all_regions { if !st.iter().any(|s| s.0 == *x) { st.push((*x, -5.0)); } } }
        Party { name_pl: q.name_pl, name_en: q.name_en, short: q.short, color: q.color, views: q.views, leader: None, leader_name: q.leader, leader_female: q.female, vote: q.vote, seats: q.seats, polls: q.polls, funds: q.polls, cohesion: if q.outcast { 0.93 } else { 0.87 }, banned: false,
            relation: if q.support { 0.2 } else { 0.0 }, appeal: 0.0, strongholds: st, outcast: q.outcast, core: q.views, organisation: 1.0, origin: Origin { kind: "old".into(), ..Default::default() }, ..Default::default() }
    }).collect();
}

const NAMES: [[(&str, &str, &str, &str); 4]; 3] = [
    [("FL", "Front Ludu", "People's Front", "#c0392b"), ("PSO", "Partia Solidarności", "Solidarity Party", "#d35400"), ("RP", "Ruch Pracujących", "Movement of Working People", "#a93226"), ("NS", "Nowa Sprawiedliwość", "New Justice", "#e74c3c")],
    [("UN", "Unia Narodowa", "National Union", "#1f4e79"), ("POR", "Partia Porządku i Rozwoju", "Order and Growth Party", "#2c3e50"), ("ZZ", "Zgromadzenie Zachowawcze", "Conservative Assembly", "#1b4f72"), ("WO", "Wspólna Ojczyzna", "Common Homeland", "#6e2c00")],
    [("SO", "Sojusz Obywatelski", "Civic Alliance", "#f39c12"), ("ND", "Nowa Droga", "New Path", "#16a085"), ("PR", "Partia Reform", "Reform Party", "#2980b9"), ("OK", "Otwarty Kraj", "Open Country", "#27ae60")],
];
fn basic(c: &mut Country, ctx: &Ctx, raw: Option<&RawSimple>, start: Date) {
    let mut rng = ctx.rng("politics.simple", c.id.0 as u64);
    let voice = ctx.data.countries[c.id.i()].ind("voice");
    let regime = raw.map_or(if voice > 0.45 { Regime::Parliamentary } else { Regime::Autocracy }, |r| r.regime);
    let v = raw.map_or([0.0, 0.2, 0.2, 0.0], |r| r.views);
    let power = raw.map_or(0.5, |r| r.power).clamp(0.2, 0.96);
    let p = &mut c.politics;
    p.regime = regime;
    (p.pillars, p.pillar_power) = pillars(regime);
    p.fourth = if matches!(regime, Regime::Theocracy | Regime::AbsoluteMonarchy) || v[1] > 0.55 { "clergy" } else { "apparatus" }.into();
    p.chamber = Chamber { name_pl: "Parlament".into(), name_en: "Parliament".into(), voting: Voting::Mixed, threshold: 0.04, constitutional: 0.667 };
    p.term_months = raw.map_or(60, |r| r.term_months.max(36));
    p.next_election = raw.map_or(Some(start.plus(6 + rng.below(48) as i32)), |r| r.next_election.as_deref().and_then(date));
    let wing = |v: &Views| if v[0] < -0.15 { 0 } else if v[1] + v[2] > 0.3 { 1 } else { 2 };
    let near = |x: f64, d: f64| (x + d).clamp(-1.0, 1.0);
    let opp: Views = [near(-v[0] * 0.8, if v[0].abs() < 0.2 { -0.3 } else { 0.0 }), near(-v[1] * 0.4, -0.1), near(v[2] * -0.5, -0.15), near(-v[3] * 0.6, -0.1)];
    let third: Views = [near(v[0], 0.2), near(v[1], 0.3), near(v[2], -0.1), near(v[3], 0.25)];
    let sizes = [power, (1.0 - power) * 0.65, (1.0 - power) * 0.35];
    let boost = if regime.democratic() { 1.25 } else { 1.35 };
    let own = ((power * boost).min(0.97) * 100.0).round() as u32;
    let second = ((100 - own) as f64 * 0.65).round() as u32;
    let seats = [own, second, 100 - own - second];
    let mut used = vec![];
    p.seats_total = 100;
    p.parties = [v, opp, third].iter().enumerate().map(|(i, views)| {
        let pool = &NAMES[wing(views)];
        let mut k = rng.below(4);
        while used.contains(&pool[k].0) { k = (k + 1) % 4; }
        used.push(pool[k].0);
        Party { name_pl: pool[k].1.into(), name_en: pool[k].2.into(), short: pool[k].0.into(), color: pool[k].3.into(), views: *views, vote: sizes[i], polls: sizes[i], funds: sizes[i], seats: seats[i], cohesion: 0.85, core: *views, organisation: 1.0, origin: Origin { kind: "old".into(), ..Default::default() }, ..Default::default() }
    }).collect();
    p.government.coalition = if own <= 50 && regime.needs_majority() { vec![0, 2] } else { vec![0] };
    if regime == Regime::Presidential || regime == Regime::SemiPresidential {
        let next = p.next_election.unwrap_or(start.plus(48));
        p.presidency = Some(Presidency { party: Some(0), next, term_months: p.term_months, powers: if regime == Regime::Presidential { 0.75 } else { 0.5 }, veto_override: 0.667, ..Default::default() });
    }
    if !regime.democratic() { p.ruler = Some(Ruler { born: start.year() - 48 - rng.below(28) as i32, clarity: match regime { Regime::AbsoluteMonarchy => 0.85, Regime::OneParty => 0.55, Regime::Theocracy => 0.5, _ => 0.25 }, ..Default::default() }); }
}
