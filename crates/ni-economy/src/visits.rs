use crate::stat::*;
use ni_core::prelude::*;

#[derive(serde::Deserialize)]
struct Rules { crime: f64, stability: f64 }

pub const PULLS: [&str; 3] = ["why.visits.crime", "why.visits.stability", "why.visits.price"];

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    let k = d.table(|d| crate::tables::read::<Rules>(d, "visits"));
    let g = st.id.hospitality;
    let price = |c: &Country| (c.econ.x.pd[g] / c.econ.m.fx).max(1e-9).ln();
    let (sum, all) = w.countries.iter().map(|c| (c.econ.x.ex_out[g] * price(c), c.econ.x.ex_out[g])).fold((0.0, 1e-12), |a, b| (a.0 + b.0, a.1 + b.1));
    let usual = sum / all;
    for c in &mut w.countries {
        let now = [c.society.crime.max(1e-3), c.politics.stability];
        let dear = price(c) - usual;
        let v = &mut c.econ.x.visit;
        let first = *v.first.get_or_insert(now);
        v.draw = [k.crime * (now[0] / first[0]).ln(), k.stability * (now[1] - first[1]), -st.sigma[g] * dear];
    }
}
