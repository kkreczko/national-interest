use ni_core::{model::market::*, prelude::*};

pub const SHARPE: f64 = 0.28;
pub const WORLD_VOL: f64 = 0.12;
const RATE_YEARS: f64 = 8.0;
const FEAR_YEARS: f64 = 1.0;
const SHARE_OF_GROWTH: f64 = 0.6;

pub fn premium(vol: f64) -> f64 { SHARPE * vol }
pub fn first_vol(rich: f64) -> f64 { 0.16 + 0.12 * (1.0 - rich.clamp(0.0, 1.0)) }
pub fn usual_var(m: &Mind) -> f64 { 0.4 * m.long + 0.6 * m.calm }
pub fn nerves(m: &mut Mind) {
    let long = premium((usual_var(m) * WEEKS_PER_YEAR).sqrt());
    let now = premium((m.mid.max(1e-9) * WEEKS_PER_YEAR).sqrt().clamp(0.04, 0.9));
    m.normal += (long - m.normal) / 240.0;
    m.premium = m.normal + 0.6 * (now - long);
}
pub fn real_yield(c: &Country) -> f64 { ((1.0 + c.econ.m.bond_yield) / (1.0 + c.econ.x.expected.max(-0.2)) - 1.0).clamp(-0.04, 0.12) }
pub fn growth(c: &Country) -> f64 { (SHARE_OF_GROWTH * c.market.mind.growth).clamp(-0.005, 0.035) }

pub fn payout(l: &Listing) -> f64 { (0.5 * l.flow + 0.5 * 0.85 * l.earn).max(0.2 * l.earn).max(0.006 * l.capital) }

pub fn normal_yield(c: &Country) -> f64 {
    let m = &c.market.mind;
    (m.usual + m.normal - growth(c)).clamp(0.022, 0.25)
}

pub const PART: [&str; PARTS] = ["profits", "rates", "risk", "outlook", "firm", "flows"];
pub fn parts(c: &Country) -> [f64; 3] {
    let m = &c.market.mind;
    [-RATE_YEARS * (m.real - m.usual).clamp(-0.05, 0.08), -FEAR_YEARS * (m.premium - m.normal).clamp(-0.05, 0.15), m.news]
}
pub fn shift(c: &Country) -> f64 { parts(c).iter().sum() }
pub fn split(c: &[f64; 3], l: &Listing) -> [f64; PARTS] {
    let fair = l.fair.max(1e-9).ln();
    [fair, c[0], c[1], c[2], l.belief, l.last.max(1e-9).ln() - fair - c.iter().sum::<f64>() - l.belief]
}

pub fn fair(c: &Country, l: &Listing, f: &Firm) -> f64 {
    let base = payout(l).max(1e-9);
    let weak = (f.debt / (l.last.max(1e-9))).clamp(0.0, 3.0);
    let y = normal_yield(c) + 0.008 * weak.min(1.5);
    ((base / y).max(0.03 * l.capital) + l.once + l.due.min(l.pot)).max(1e-9)
}
