use crate::act::value;
use ni_core::prelude::*;

pub fn stakes(w: &World) -> Vec<Vec<f64>> {
    let mut v: Vec<Vec<f64>> = w.countries.iter().map(|c| vec![0.0; c.firms.len()]).collect();
    for c in w.countries.iter().filter(|c| c.alive()) {
        for f in c.firms.iter().filter(|f| !f.bankrupt) {
            for (o, s) in &f.owners { if let EntityRef::Firm(p) = o && *p != f.id && let Some(x) = v[p.country().i()].get_mut(p.idx()) { *x += s * value(f) / c.econ.m.fx.max(1e-12); } }
        }
    }
    for (c, line) in w.countries.iter().zip(&mut v) { for x in line { *x *= c.econ.m.fx; } }
    v
}
