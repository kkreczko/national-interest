use crate::{rules::TheftRules, stat::*};
use ni_core::prelude::*;

pub fn lead(w: &World, who: CountryId, from: CountryId, name: &str) -> f64 { w.country(from).tech.year(name) - w.country(who).tech.year(name) }
pub fn output(w: &World, who: CountryId) -> f64 { w.country(who).econ.m.gdp.max(1e-9) / N as f64 }

pub fn cost(rule: &TheftRules, output: f64, inflow: f64) -> f64 { inflow * rule.piece * output }
pub fn inflow(rule: &TheftRules, output: f64, budget: f64) -> f64 { (budget.max(0.0) / (rule.piece * output)).min(most(rule)) }
pub fn most(rule: &TheftRules) -> f64 { rule.inflow[0] + 2.0 * rule.inflow[1] }

pub fn usual_cost(w: &World, d: &GameData, who: CountryId) -> f64 { let rule = &crate::stat(d).r.theft; cost(rule, output(w, who), rule.inflow[0]) }
pub fn most_cost(w: &World, d: &GameData, who: CountryId) -> f64 { let rule = &crate::stat(d).r.theft; cost(rule, output(w, who), most(rule)) }

fn use_at(rule: &TheftRules, gap: f64) -> f64 {
    let v = &rule.near;
    if gap <= v[0][0] { return v[0][1]; }
    v.windows(2).find(|p| gap <= p[1][0]).map_or(v[v.len() - 1][1], |p| p[0][1] + (p[1][1] - p[0][1]) * (gap - p[0][0]) / (p[1][0] - p[0][0]))
}
fn fading(rule: &TheftRules) -> f64 { 1.0 - (1.0 - rule.fade).powf(1.0 / rule.months as f64) }
pub fn monthly(rule: &TheftRules, gap: f64, inflow: f64) -> f64 { taken(rule, gap, inflow, fading(rule)) }
fn taken(rule: &TheftRules, gap: f64, inflow: f64, fading: f64) -> f64 {
    if gap <= 0.0 || inflow <= 0.0 { return 0.0; }
    let whole = rule.share * inflow / rule.inflow[1] * use_at(rule, gap / rule.gap) * rule.gap;
    (whole * fading / rule.fade).min(gap)
}
pub fn expected(w: &World, d: &GameData, who: CountryId, from: CountryId, name: &str, budget: f64) -> f64 {
    let rule = &crate::stat(d).r.theft;
    let (start, inflow, fading) = (lead(w, who, from, name).max(0.0), inflow(rule, output(w, who), budget), fading(rule));
    (0..rule.months).fold(0.0, |got, _| got * (1.0 - fading) + taken(rule, start - got, inflow, fading))
}

pub fn send(w: &mut World, d: &GameData, who: CountryId, from: CountryId, name: &str, budget: f64, op: Option<OpId>) {
    let rule = &crate::stat(d).r.theft;
    let (since, inflow) = (w.date, inflow(rule, output(w, who), budget));
    if field(name).is_none() || who == from || inflow <= 0.0 { return; }
    w.country_mut(who).tech.spying.push(Spying { from, field: name.into(), since, until: since.plus(rule.months), inflow, gained: 0.0, op });
}
pub fn found_out(w: &World, h: &Spying) -> bool { h.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.detected_by.contains(&h.from)) }
pub fn shown(w: &World, who: CountryId, holder: CountryId, needs: &[(usize, f64)]) -> bool { w.country(who).tech.spying.iter().any(|h| h.from == holder && needs.iter().any(|(f, _)| TECH_FIELDS[*f] == h.field)) }

pub struct Taken { pub gain: [f64; N], pub faded: [f64; N] }

pub fn gather(w: &mut World, d: &GameData) -> Vec<Taken> {
    let rule = &crate::stat(d).r.theft;
    let now = w.date;
    let mut all: Vec<Taken> = w.countries.iter().map(|_| Taken { gain: [0.0; N], faded: [0.0; N] }).collect();
    for who in w.country_ids() {
        for (name, kept) in &mut w.country_mut(who).tech.stolen {
            let Some(f) = field(name) else { continue };
            all[who.i()].faded[f] = *kept * fading(rule);
            *kept -= all[who.i()].faded[f];
        }
        if w.country(who).tech.spying.is_empty() { continue; }
        let mut list = std::mem::take(&mut w.country_mut(who).tech.spying);
        list.retain(|h| h.until >= now && !found_out(w, h));
        let streams: Vec<(usize, f64)> = list.iter().filter_map(|h| Some((field(&h.field)?, h.inflow))).collect();
        for h in &mut list {
            let Some(f) = field(&h.field) else { continue };
            let total: f64 = streams.iter().filter(|x| x.0 == f).map(|x| x.1).sum();
            let gain = monthly(rule, lead(w, who, h.from, &h.field), h.inflow * (most(rule) / total).min(1.0));
            h.gained += gain;
            all[who.i()].gain[f] += gain;
            *w.country_mut(who).tech.stolen.entry(h.field.clone()).or_default() += gain;
        }
        w.country_mut(who).tech.spying = list;
    }
    all
}
