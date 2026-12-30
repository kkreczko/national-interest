use crate::stat::*;
use ni_core::prelude::*;

#[derive(serde::Deserialize)]
struct Supply { gain: f64, free: f64, late: f64, pace: f64 }
#[derive(serde::Deserialize)]
struct Floor { low: f64, spread: f64, spill: f64, jobs: f64 }
#[derive(serde::Deserialize)]
struct Usual { level: f64, pace: f64 }
#[derive(serde::Deserialize)]
pub struct Hours { worth: f64, pub pace: f64 }
#[derive(serde::Deserialize)]
struct Book { supply: Supply, floor: Floor, usual: Usual, hours: Hours }
fn book(d: &GameData) -> &'static Book { d.table(|d| crate::tables::read(d, "labour")) }

pub fn hours(d: &GameData) -> &'static Hours { &book(d).hours }
impl Hours { pub fn made(&self, week: f64, usual: f64) -> f64 { (week / usual.max(1.0)).powf(self.worth) } }

pub fn heal(d: &GameData, base: f64) -> f64 { let u = &book(d).usual; base + (u.level - base) * u.pace / 12.0 }

fn normal(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let tail = 0.398_942_28 * (-0.5 * z * z).exp() * t * (0.319_381_53 + t * (-0.356_563_78 + t * (1.781_477_94 + t * (-1.821_255_98 + t * 1.330_274_43))));
    if z >= 0.0 { 1.0 - tail } else { tail }
}
pub fn raised(mean: f64, floor: f64, spread: f64) -> f64 {
    if floor <= 1e-9 || mean <= 1e-9 { return 1.0; }
    let mid = mean.ln() - 0.5 * spread * spread;
    let z = (floor.ln() - mid) / spread;
    (floor * normal(z) + mean * normal(spread - z)) / mean
}

pub fn offered(st: &Stat, d: &GameData, c: &mut Country) -> (f64, f64) {
    let b = &book(d).supply;
    let p = |k: usize| c.policies[k];
    let adults: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(15, 65)).sum::<f64>().max(1e-9);
    let out = (adults - c.econ.x.labor_force).max(0.05 * adults);
    let wage = c.econ.x.month_wages.max(1e-12);
    let paid = |keys: &[&str]| c.econ.x.budget.spending.iter().filter(|i| keys.contains(&i.key.as_str())).map(|i| i.month).sum::<f64>();
    let tax = crate::state::tax_rate(1.0, p(st.p.income_tax_low), p(st.p.income_tax_mid), p(st.p.income_tax_high)) + 0.82 * p(st.p.social_contributions);
    let gain = (1.0 - tax - (paid(&["social"]) / out / wage).min(0.5)).max(0.05);
    let free = paid(&["children", "law_benefits"]) / adults / wage;
    let old = p(st.p.pension_level) * crate::fiscal::paid(&c.econ.x);
    let s = &mut c.econ.x.supply;
    if s.gain0 <= 0.0 { (s.gain0, s.free0, s.old0, s.will, s.late) = (gain, free, old, 1.0, 0.0); }
    let to = ((gain / s.gain0).ln() * b.gain - b.free * (free - s.free0)).clamp(-0.6, 0.3).exp();
    s.will += (to - s.will) * b.pace;
    let late = if s.old0 > 1e-6 { b.late * (1.0 - old / s.old0).clamp(-0.5, 1.0) } else { 0.0 };
    s.late += (late - s.late) * b.pace;
    (s.will, s.late)
}

fn floors(st: &Stat, d: &GameData, x: &EconX, plants: &[Plant], least: f64) -> Option<Vec<f64>> {
    let b = &book(d).floor;
    let pay = |i: usize| { let s = &d.industries[i].skills; (s[0] * x.wage[0] + s[1] * x.wage[1] + s[2] * x.wage[2]) * x.pay[i] };
    let (sum, all) = plants.iter().filter(|p| st.sec[p.industry.i()] != Sec::Illegal).fold((0.0, 0.0), |a, p| (a.0 + p.workers * pay(p.industry.i()), a.1 + p.workers));
    if all <= 1e-9 || sum <= 1e-12 { return None; }
    let mean = sum / all;
    let kept = (1.0 - x.shadow.undeclared).clamp(0.0, 1.0);
    Some((0..st.ni).map(|i| if st.sec[i] == Sec::Illegal { 1.0 } else { 1.0 + kept * (raised(b.low * x.pay[i] * x.wage[0] / mean, least, b.spread) - 1.0) / (1.0 - b.spill) }).collect())
}
fn beside(now: &[f64], first: &[f64]) -> Vec<f64> { now.iter().zip(first).map(|(a, b)| (a / b).clamp(0.5, 2.5)).collect() }

pub fn floor(st: &Stat, d: &GameData, c: &mut Country) {
    let least = c.policies[st.p.minimum_wage];
    let Econ { x, plants, .. } = &mut c.econ;
    let Some(now) = floors(st, d, x, plants, least) else { return };
    if x.supply.floor0.len() != st.ni { x.supply.floor0.clone_from(&now); }
    x.supply.lift = beside(&now, &x.supply.floor0);
    let jobs = book(d).floor.jobs;
    x.supply.staff = (0..st.ni).map(|i| 1.0 - d.industries[i].skills[0] * (1.0 - x.supply.lift[i].powf(-jobs))).collect();
    let (a, n) = plants.iter().fold((0.0, 0.0), |s, p| { let i = p.industry.i(); let w = p.workers * d.industries[i].skills[0]; (s.0 + w * x.supply.lift[i], s.1 + w) });
    x.supply.low = if n > 1e-9 { a / n } else { 1.0 };
}

pub fn bill(st: &Stat, d: &GameData, c: &Country, from: f64, to: f64) -> Vec<f64> {
    let x = &c.econ.x;
    let look = |least: f64| floors(st, d, x, &c.econ.plants, least).map(|v| if x.supply.floor0.len() == st.ni { beside(&v, &x.supply.floor0) } else { v });
    let (Some(a), Some(b)) = (look(from), look(to)) else { return vec![0.0; st.ni] };
    let jobs = book(d).floor.jobs;
    (0..st.ni).map(|i| {
        let s = &d.industries[i].skills;
        let low = s[0] * x.wage[0] * a[i];
        low / (low + s[1] * x.wage[1] + s[2] * x.wage[2]).max(1e-12) * ((b[i] / a[i]).powf(1.0 - jobs) - 1.0)
    }).collect()
}

pub fn lowest(x: &EconX) -> f64 { x.wage[0] * if x.supply.low > 0.0 { x.supply.low } else { 1.0 } }
