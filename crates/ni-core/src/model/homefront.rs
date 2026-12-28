use crate::{data::GameData, model::*};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Rally { pub attacked: f64, pub ally: f64, pub attacker: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Grief { pub fade: f64, pub approval: f64, pub mood: f64, pub few: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct HomeRules {
    pub ages: [f64; AGE_BANDS], pub poor: f64, pub idle: f64, pub away: f64, pub prime: f64, pub young: f64,
    pub per_decade: f64, pub few: f64, pub pass: f64, pub just: f64, pub success: f64,
    pub rally: Rally, pub hold: f64, pub fade: f64, pub after: f64, pub grief: Grief,
}
pub fn home_rules(d: &GameData) -> &'static HomeRules { d.table(|d| serde_json::from_value(d.extra("society/homefront.json").expect("data/society/homefront.json is missing")).expect("data/society/homefront.json does not hold every rule of the home front")) }

impl Country {
    fn givers(&self, h: &HomeRules) -> Vec<f64> {
        let (all, made) = self.regions.iter().fold((0.0, 0.0), |a, r| (a.0 + r.pop.total(), a.1 + r.econ.gdp_y));
        let mean = made / f64::max(all, 1e-9);
        let raw: Vec<f64> = self.regions.iter().map(|r| {
            if r.occupied_by.is_some() { return 0.0; }
            let men: f64 = r.pop.ages.iter().zip(h.ages).map(|(a, k)| a.iter().sum::<f64>() * k).sum();
            let rich = r.econ.gdp_y / r.pop.total().max(1e-9) / mean.max(1e-9);
            men * if mean > 0.0 && rich > 0.0 { rich.powf(-h.poor).clamp(0.5, 2.0) } else { 1.0 }
        }).collect();
        let sum: f64 = raw.iter().sum();
        if sum > 0.0 { raw.iter().map(|x| x / sum).collect() } else { vec![0.0; raw.len()] }
    }
    pub fn mourn(&mut self, h: &HomeRules, dead: f64) {
        if dead <= 0.0 { return; }
        let share = self.givers(h);
        let lost = &mut self.society.folk.fallen;
        lost.resize(AGE_BANDS, 0.0);
        for (r, s) in self.regions.iter_mut().zip(share) {
            let n = dead / 1000.0 * s;
            let men: f64 = r.pop.ages.iter().zip(h.ages).map(|(a, k)| a.iter().sum::<f64>() * k).sum();
            if n <= 0.0 || men <= 0.0 { continue; }
            for ((a, k), gone) in r.pop.ages.iter_mut().zip(h.ages).zip(lost.iter_mut()) { let cut = (n * k / men).min(0.2); *gone += cut * a.iter().sum::<f64>(); for e in a { *e *= 1.0 - cut; } }
            r.pop.fallen += n;
            r.pop.grief += n;
        }
        self.forces.dead += dead;
    }
    pub fn maim(&mut self, h: &HomeRules, n: f64) {
        if n <= 0.0 { return; }
        let share = self.givers(h);
        for (r, s) in self.regions.iter_mut().zip(share) {
            r.pop.maimed.resize(AGE_BANDS, 0.0);
            let men: f64 = r.pop.ages.iter().zip(h.ages).map(|(a, k)| a.iter().sum::<f64>() * k).sum::<f64>().max(1e-9);
            for ((x, a), k) in r.pop.maimed.iter_mut().zip(&r.pop.ages).zip(h.ages) { *x += n / 1000.0 * s * a.iter().sum::<f64>() * k / men; }
        }
        self.forces.disabled += n;
    }
}
impl Population {
    pub fn lame(&self) -> f64 { self.maimed.iter().take(13).skip(3).sum() }
}
