use ni_core::prelude::*;

pub struct Month { pub heat: f64, pub aid: f64, pub men: f64, pub hurt: f64, pub approval: f64, pub home: bool }

pub fn month(k: &Wear, m: &Month) -> f64 {
    let all = k.cost * m.heat * (1.0 - m.aid) + k.losses * m.hurt.min(k.most) * m.heat * (1.0 - m.men) + k.disliked * (k.liked - m.approval).max(0.0);
    if m.home { all * k.home } else { all }
}
pub fn struck(k: &Wear, target: Target, x: f64) -> f64 {
    let s = &k.struck;
    x * match target { Target::Energy => s.energy, Target::Cities => s.cities, Target::Firms => s.firms, Target::Fuel => s.fuel, _ => s.other }
}
