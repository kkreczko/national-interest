use super::{Country, Region};
use crate::data::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Offence { pub now: f64, pub first: f64, pub used: f64 }
impl Offence {
    pub fn risen(&self) -> f64 { if self.first > 0.0 && self.now > 0.0 { self.now / self.first } else { 1.0 } }
    pub fn fresh(&self) -> f64 { if self.used > 0.0 && self.now > 0.0 { (self.now / self.used).ln() } else { 0.0 } }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CrimeMake {
    pub base: f64, pub income: f64, pub jobless: [f64; 2], pub inequality: [f64; 2], pub shadow: f64, pub police: [f64; 2], pub honesty: f64, pub powers: f64,
    pub focus: f64, pub drug_help: f64, pub guns: f64, pub damage: f64, pub months: f64,
}
#[derive(Clone, Debug, Deserialize)]
pub struct SchoolMake { pub taught: f64, pub full: f64, pub money: [f64; 3], pub months: f64 }

#[derive(Clone, Debug, Deserialize)]
pub struct CrimeRules { pub make: CrimeMake, pub school: SchoolMake, pub flight: CrimeFlight, pub taught: Taught, pub leave: [f64; 3] }
#[derive(Clone, Debug, Deserialize)]
pub struct Taught { pub years: [f64; 3], pub crime: f64, pub ages: [usize; 2] }
impl Taught {
    pub fn mean(&self, c: &Country) -> f64 {
        let (mut s, mut n) = (0.0, 1e-12);
        for b in c.regions.iter().flat_map(|r| &r.pop.ages[self.ages[0]..self.ages[1]]) { for (v, y) in b.iter().zip(self.years) { s += v * y; n += v; } }
        s / n
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct CrimeFlight { pub leave: f64, pub apart: f64, pub months: f64, pub homes: f64 }

pub fn crime_rules(d: &GameData) -> &'static CrimeRules {
    d.table(|d| serde_json::from_value(d.extra("society/crime.json").expect("data/society/crime.json is missing")).expect("data/society/crime.json does not hold every rule of crime"))
}

fn mean(c: &Country, f: impl Fn(&Region) -> f64) -> f64 {
    let (s, n) = c.regions.iter().fold((0.0, 1e-9), |a, r| { let n = r.pop.total(); (a.0 + f(r) * n, a.1 + n) });
    s / n
}

pub fn spread_crime(c: &mut Country, d: &GameData, bound: [f64; 2]) {
    let (k, t) = (&crime_rules(d).make, super::towns::town_rules(d));
    let own = |r: &Region| k.jobless[0] * r.econ.unemployment + k.damage * r.damage + t.slum_crime * r.pop.slums() + t.town_crime * r.pop.urban();
    let all = mean(c, own);
    let months = crime_rules(d).flight.months;
    for r in &mut c.regions {
        let now = (c.society.crime + own(r) - all).clamp(bound[0], bound[1]);
        let p = &mut r.pop.crime;
        if p.first <= 0.0 { *p = Offence { now, first: now, used: now }; }
        p.now = now;
        p.used += (now - p.used) / months;
    }
}
