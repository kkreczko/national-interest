use crate::rules::Rules;
use ni_core::{model::market::*, prelude::*};


pub fn premium(rule: &Rules, vol: f64) -> f64 { rule.belief.sharpe * vol }
pub fn first_vol(rule: &Rules, rich: f64) -> f64 { rule.belief.first_vol[0] + rule.belief.first_vol[1] * (1.0 - rich.clamp(0.0, 1.0)) }
pub fn usual_var(rule: &Rules, m: &Mind) -> f64 { rule.belief.usual_mix[0] * m.long + rule.belief.usual_mix[1] * m.calm }
pub fn nerves(rule: &Rules, m: &mut Mind) {
    let long = premium(rule, (usual_var(rule, m) * WEEKS_PER_YEAR).sqrt());
    let now = premium(rule, (m.mid.max(1e-9) * WEEKS_PER_YEAR).sqrt().clamp(rule.belief.vol[0], rule.belief.vol[1]));
    m.normal += (long - m.normal) / rule.belief.normal_weeks;
    m.premium = m.normal + rule.belief.nerves * (now - long);
}
pub fn real_yield(rule: &Rules, c: &Country) -> f64 { ((1.0 + c.econ.m.bond_yield) / (1.0 + c.econ.x.expected.max(rule.belief.expected_least)) - 1.0).clamp(rule.belief.real[0], rule.belief.real[1]) }
pub fn growth(rule: &Rules, c: &Country) -> f64 { (rule.belief.growth_share * c.market.mind.growth).clamp(rule.belief.growth[0], rule.belief.growth[1]) }

pub fn payout(rule: &Rules, l: &Listing) -> f64 { (rule.belief.payout[0] * l.flow + rule.belief.payout[1] * rule.belief.payout[2] * l.earn).max(rule.belief.payout[3] * l.earn).max(rule.belief.payout[4] * l.capital) }

pub fn normal_yield(rule: &Rules, c: &Country) -> f64 {
    let m = &c.market.mind;
    (m.usual + m.normal - growth(rule, c)).clamp(rule.belief.normal_yield[0], rule.belief.normal_yield[1])
}

pub const PART: [&str; PARTS] = ["profits", "rates", "risk", "outlook", "firm", "flows"];
pub fn parts(rule: &Rules, c: &Country) -> [f64; 3] {
    let m = &c.market.mind;
    [-rule.belief.rate_years * (m.real - m.usual).clamp(rule.belief.rate_gap[0], rule.belief.rate_gap[1]), -rule.belief.fear_years * (m.premium - m.normal).clamp(rule.belief.fear_gap[0], rule.belief.fear_gap[1]), m.news]
}
pub fn shift(rule: &Rules, c: &Country) -> f64 { parts(rule, c).iter().sum() }
pub fn split(c: &[f64; 3], l: &Listing) -> [f64; PARTS] {
    let fair = l.fair.max(1e-9).ln();
    [fair, c[0], c[1], c[2], l.belief, l.last.max(1e-9).ln() - fair - c.iter().sum::<f64>() - l.belief]
}

pub fn fair(rule: &Rules, c: &Country, l: &Listing, f: &Firm) -> f64 {
    let base = payout(rule, l).max(1e-9);
    let weak = (f.debt / (l.last.max(1e-9))).clamp(0.0, rule.belief.debt[0]);
    let y = normal_yield(rule, c) + rule.belief.debt_yield * weak.min(rule.belief.debt[1]);
    ((base / y).max(rule.belief.least * l.capital) + l.once + l.due.min(l.pot)).max(1e-9)
}
