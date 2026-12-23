use crate::stat::Zone;
use ni_core::{model::climate::*, prelude::*};
use DisasterKind::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Toll { pub dead: f64, pub hurt: f64, pub displaced: f64, pub damage: f64, pub exposed: f64, pub crops: f64 }
#[derive(Clone, Copy, Debug)]
pub struct Place { pub pop: f64, pub old: f64, pub dev: f64, pub levees: f64, pub reservoirs: f64, pub rescue: f64, pub evacuated: f64, pub rural: f64 }

impl Place {
    pub fn weak(&self) -> f64 { 1.0 - self.dev }
    pub fn care(&self) -> f64 { (0.1 + 0.25 * self.dev + 0.6 * self.rescue).min(0.95) }
}
pub fn guard(p: &Place) -> f64 { 0.75 + 2.2 * p.levees + 0.5 * p.reservoirs }
pub fn quake_share(z: &Zone, magnitude: f64) -> f64 { (std::f64::consts::PI * 10f64.powf(2.0 * (0.5 * magnitude - 1.85)) / z.area).min(0.9) }

pub fn toll(kind: DisasterKind, force: f64, aim: f64, z: &Zone, p: &Place) -> Toll {
    let f = force.max(0.0);
    let v = p.weak();
    let spread = |km2: f64, k: f64| (km2 / z.area).powf(k);
    let out = 1.0 - 0.9 * p.evacuated;
    let help = 1.0 - 0.5 * p.care();
    let mut t = match kind {
        Flood => {
            let share = (0.016 * (1.0 + 0.6 * f) * (0.45 + z.river + 1.5 * z.low) * spread(30000.0, 0.25)).min(0.35);
            let e = p.pop * share;
            Toll { dead: e * 1000.0 * 8e-5 * (1.0 + f).powf(1.5) * (0.12 + 2.5 * v * v) * out * help, displaced: e * (0.2 + 0.1 * f).min(0.7), damage: share * (0.065 + 0.035 * f), exposed: e, crops: (share * 2.5).min(0.6), ..Default::default() }
        }
        Hurricane => {
            let share = (0.28 * spread(50000.0, 0.5) * (0.7 + 0.15 * f)).min(0.75);
            let e = p.pop * share;
            Toll { dead: e * 1000.0 * 1.1e-5 * (1.0 + f).powi(2) * (0.12 + 6.0 * v.powi(3)) * (1.0 + 5.0 * z.low * f) * out * help, displaced: e * (0.03 + 0.05 * f).min(0.5), damage: share * (0.004 + 0.012 * f.powf(1.4)) * (0.6 + 0.8 * v), exposed: e, crops: (share * (0.3 + 0.1 * f)).min(0.6), ..Default::default() }
        }
        Earthquake => {
            let share = (quake_share(z, force) * aim).min(0.45);
            let e = p.pop * share;
            let hard = ((force - 5.5) / 1.5).clamp(0.1, 1.7).powi(2);
            Toll { dead: e * 1000.0 * (0.0006 + 0.032 * v.powf(2.2)) * hard * help, displaced: e * (0.05 + 0.4 * v) * hard.sqrt(), damage: share * (0.16 + 0.4 * v) * hard.sqrt(), exposed: e, ..Default::default() }
        }
        Wildfire => {
            let share = (0.0035 * (1.0 + f) * spread(40000.0, 0.4)).min(0.08);
            let e = p.pop * share;
            Toll { dead: e * 1000.0 * 1.6e-4 * (1.0 + f) * (0.3 + v) * out * help, displaced: e * 0.45, damage: share * 0.12 * (1.0 + 0.3 * f), exposed: e, crops: (share * 2.0).min(0.1), ..Default::default() }
        }
        HeatWave => Toll { dead: p.old * 1000.0 * 5e-4 * f.powf(1.2) * (0.3 + 0.9 * v) * (1.0 - 0.6 * p.care()), exposed: p.pop, ..Default::default() },
        ColdWave => Toll { dead: p.old * 1000.0 * 3e-4 * f * (0.25 + 1.4 * v) * (1.0 - 0.6 * p.care()), exposed: p.pop, ..Default::default() },
        Drought => Toll { exposed: p.pop * (p.rural + 0.25 * v).min(0.9) * (0.35 + 0.15 * f).min(0.9), ..Default::default() },
        Accident => {
            let e = p.pop * (0.0015 * (1.0 + f) * spread(20000.0, 0.5)).min(0.2) * aim;
            Toll { dead: 6.0 * f.exp() * (0.5 + 1.5 * v) * help, displaced: e * 0.5, damage: (0.0001 * (1.0 + f) * aim).min(0.1), exposed: e, ..Default::default() }
        }
        Epidemic => Toll { exposed: p.pop, ..Default::default() },
    };
    if matches!(kind, Flood | Hurricane | Wildfire) { t.displaced = t.displaced.max(t.exposed * p.evacuated * 0.8); }
    t.damage = t.damage.clamp(0.0, 0.6);
    if matches!(kind, Flood | Hurricane | Earthquake | Wildfire | Accident) { t.hurt = t.dead * if kind == Earthquake { 2.5 } else { 1.5 }; }
    t
}
pub fn size(dead: f64, displaced: f64, loss_share: f64) -> f64 { (8.0 + 11.0 * (1.0 + dead.max(0.0)).log10() + 6.0 * (1.0 + displaced.max(0.0)).log10() + 500.0 * loss_share.max(0.0)).min(82.0) }
pub fn whole(x: f64) -> Value { if x.fract() == 0.0 && x.abs() < 1e15 { json!(x as i64) } else { json!(x) } }
pub fn tidy(x: f64) -> f64 { if x < 100.0 { x.round() } else { let k = 10f64.powf(x.log10().floor() - 1.0); (x / k).round() * k } }
pub fn kill(r: &mut Region, dead: f64, old: bool) {
    let from = if old { 13 } else { 0 };
    let base: f64 = r.pop.ages.iter().skip(from).flatten().sum::<f64>().max(1e-9);
    let k = (dead / 1000.0 / base).clamp(0.0, 0.3);
    for b in r.pop.ages.iter_mut().skip(from) { for e in b { *e *= 1.0 - k; } }
}
