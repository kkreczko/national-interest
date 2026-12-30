use super::Date;
use crate::{data::GameData, ids::CountryId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MEDICAL: [&str; 2] = ["doctors", "nurses"];
pub const HARM: [&str; 4] = ["war", "disaster", "accident", "epidemic"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HospitalRules {
    pub full: [f64; 2],
    pub triage: f64,
    pub swap: f64,
    pub doctor_part: f64,
    pub first: f64,
    pub urgent_hands: f64,
    pub urgent_beds: f64,
    pub effect: [f64; 9],
    pub urgent_part: [f64; 9],
    pub drugs: [f64; 9],
    pub timed: [f64; 9],
    pub thrift: f64,
    pub golden: f64,
    pub burden: f64,
    pub reference: [f64; 2],
    pub usual: [f64; 8],
    pub stay_beds: f64,
    pub surge: f64,
    pub transfer_km: f64,
    pub transfer: f64,
    pub damage: f64,
    pub tilt: [f64; 2],
    pub moving: f64,
    pub harmed_stay: [f64; 4],
    pub wounded: f64,
    pub civil_hurt: f64,
    pub germ_beds: f64,
    pub money: f64,
    pub service: f64,
    pub money_bounds: [f64; 2],
    pub service_bounds: [f64; 2],
    pub reach_least: f64,
    pub old_age: usize,
    pub work_pace: f64,
    pub follow: f64,
    pub vacant: f64,
    pub study: [f64; 2],
    pub study_training: [f64; 2],
    pub flight: [f64; 2],
    pub barrier: f64,
    pub free: Vec<String>,
    pub lure: [f64; 2],
    pub quit: f64,
    pub raise: f64,
    pub habit: f64,
    pub grudge: [f64; 2],
    pub overwork: f64,
    pub strain_pace: f64,
    pub calm: f64,
    pub strike: [f64; 2],
    pub strike_ease: f64,
    pub crews: f64,
    pub crews_station: f64,
    pub dispatch: f64,
    pub detour: f64,
    pub speed: [f64; 2],
    pub city: [f64; 2],
    pub calls: f64,
    pub job: f64,
    pub on_duty: f64,
    pub busiest: f64,
    pub rescue_bound: [f64; 2],
    pub referred: f64,
    pub quickest: f64,
    pub patience: f64,
    pub longest: f64,
    pub idle: f64,
    pub affordable: f64,
    pub insured: f64,
    pub private_policy: f64,
    pub care_bound: [f64; 2],
    pub smooth: f64,
    pub felt: [f64; 2],
    pub issue: [f64; 2],
    pub news_full: [f64; 3],
    pub news_strike: [f64; 2],
    pub news_flight: [f64; 3],
    pub news_drugs: [f64; 3],
    pub news_wait: [f64; 3],
}
pub fn hospital_rules(d: &GameData) -> &'static HospitalRules {
    d.table(|d| {
        let mut v = d.extra("society/hospital_rules.json").expect("data/society/hospital_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/hospital_rules.json does not hold every rule of the hospitals")
    })
}
impl HospitalRules {
    pub fn worth(&self, share: f64) -> f64 { 1.0 - (1.0 - share.clamp(0.0, 1.0)).powf(self.triage) }
    pub fn urgent(&self, share: f64) -> f64 { 1.0 - (1.0 - share.clamp(0.0, 1.0)).powf(self.first) }
    pub fn hands(&self, doctors: f64, nurses: f64, people: f64) -> f64 { let (a, b) = ((doctors / people.max(1e-9) / self.full[0]).max(1e-6), (nurses / people.max(1e-9) / self.full[1]).max(1e-6)); (self.doctor_part * a.powf(self.swap) + (1.0 - self.doctor_part) * b.powf(self.swap)).powf(1.0 / self.swap) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ward {
    pub beds: f64,
    pub plan: f64,
    pub seat: [f64; 2],
    pub staff: [f64; 2],
    pub harmed: [f64; 4],
    pub inside: [f64; 4],
    pub need: f64,
    pub share: [f64; 2],
    pub load: f64,
    pub queue: f64,
    pub wait: f64,
    pub minutes: f64,
    pub minutes0: f64,
    pub help: f64,
    pub sent: f64,
    pub taken: f64,
    pub lost: f64,
    pub toll: f64,
    pub told: Option<Date>,
}
impl Ward {
    pub fn admit(&mut self, harm: usize, people: f64) { if harm < HARM.len() && people > 0.0 && people.is_finite() { self.harmed[harm] += people; } }
    pub fn rescue(&self) -> f64 { if self.help > 0.0 { self.help } else { 1.0 } }
    pub fn deaths(&self) -> f64 { if self.toll > 0.0 { self.toll } else { 1.0 } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Hospitals {
    pub ready: bool,
    pub start: BTreeMap<String, f64>,
    pub pool: [f64; 2],
    pub posts: [f64; 2],
    pub working: [f64; 2],
    pub study: [f64; 2],
    pub left: [f64; 2],
    pub came: [f64; 2],
    pub gone: Vec<(CountryId, f64)>,
    pub work: f64,
    pub pay: f64,
    pub hope: f64,
    pub strain: f64,
    pub strike: f64,
    pub upset: f64,
    pub strikes: u32,
    pub private: f64,
    pub covered: [f64; 10],
    pub open: f64,
    pub pays: [f64; 10],
    pub care: [f64; 10],
    pub served: [f64; 9],
    pub first: [f64; 9],
    pub reach: [f64; 2],
    pub served_age: [[f64; 9]; 2],
    pub first_age: [[f64; 9]; 2],
    pub avoidable: [f64; 9],
    pub drugs: f64,
    pub load: f64,
    pub queue: f64,
    pub wait: f64,
    pub minutes: f64,
    pub idle: f64,
    pub told: BTreeMap<String, Date>,
}
impl Hospitals {
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn vacant(&self, k: usize) -> f64 { if self.posts[k] > 1e-9 { (1.0 - self.pool[k] / self.posts[k]).max(-1.0) } else { 0.0 } }
    pub fn lost(&self) -> f64 { self.avoidable.iter().sum() }
    pub fn blend(&mut self, o: &Hospitals, k: f64) {
        let mix = |x: &mut f64, y: f64| *x += (y - *x) * k;
        for (x, y) in [(&mut self.work, o.work), (&mut self.pay, o.pay), (&mut self.hope, o.hope), (&mut self.strain, o.strain), (&mut self.private, o.private), (&mut self.drugs, o.drugs), (&mut self.upset, o.upset)] { mix(x, y); }
        for (x, y) in self.served.iter_mut().chain(&mut self.first).zip(o.served.iter().chain(&o.first)) { mix(x, *y); }
        for (x, y) in self.served_age.iter_mut().chain(&mut self.first_age).flatten().zip(o.served_age.iter().chain(&o.first_age).flatten()) { mix(x, *y); }
        for (key, x) in &mut self.start { if let Some(y) = o.start.get(key) { mix(x, *y); } }
    }
    pub fn split(&mut self, share: f64) -> Hospitals {
        let mut part = self.clone();
        for (a, b) in [(&mut self.pool, &mut part.pool), (&mut self.posts, &mut part.posts), (&mut self.working, &mut part.working), (&mut self.study, &mut part.study)] { for k in 0..2 { b[k] = a[k] * share; a[k] -= b[k]; } }
        part
    }
    pub fn join(&mut self, part: &Hospitals) { for (a, b) in [(&mut self.pool, &part.pool), (&mut self.posts, &part.posts), (&mut self.working, &part.working), (&mut self.study, &part.study)] { for k in 0..2 { a[k] += b[k]; } } }
}
