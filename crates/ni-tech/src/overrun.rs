use ni_core::prelude::*;

const HALF_OVER: f64 = 1.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct Spread { pub least: f64, pub middle: f64, pub width: f64 }

fn below(z: f64) -> f64 {
    let (mut term, mut sum) = (z, z);
    for n in 1..200 {
        term *= z * z / (2 * n + 1) as f64;
        sum += term;
    }
    0.5 + sum * (-z * z / 2.0).exp() / std::f64::consts::TAU.sqrt()
}
fn quantile(p: f64) -> f64 {
    let (mut low, mut high) = (-4.0, 4.0);
    for _ in 0..60 {
        let z = (low + high) / 2.0;
        if below(z) < p { low = z } else { high = z }
    }
    (low + high) / 2.0
}

impl Spread {
    pub fn fit([mean, far]: [f64; 2]) -> Spread {
        let half_over = quantile(1.0 - far);
        let room = |width: f64| mean / ((1.5 * width * width).exp() - 1.0);
        let (mut low, mut high) = (((1.0 + mean).ln() / 1.5).sqrt(), 4.0);
        for _ in 0..60 {
            let width = (low + high) / 2.0;
            if ((HALF_OVER - 1.0) / room(width)).ln_1p() < width * (width + half_over) { low = width } else { high = width }
        }
        Spread { least: 1.0 - room(low), middle: low * low + room(low).ln(), width: low }
    }
    pub fn at(&self, z: f64) -> f64 { self.least + (self.middle + self.width * z).exp() }
    pub fn mean(&self, shift: f64) -> f64 { self.at(shift + self.width / 2.0) }
    pub fn beyond(&self, ratio: f64, shift: f64) -> f64 { 1.0 - below((((ratio - self.least).ln() - self.middle) / self.width - shift).clamp(-4.0, 4.0)) }
    pub fn half_over(&self, shift: f64) -> f64 { self.beyond(HALF_OVER, shift) }
}

pub fn shift(st: &crate::stat::Stat, c: &Country) -> f64 {
    let rule = &st.r.act;
    let waste = 1.0 - rule.waste[0] * c.politics.stability.clamp(0.0, 1.0) - rule.waste[1] * c.honesty();
    rule.overrun_waste * (waste - rule.overrun_usual)
}
