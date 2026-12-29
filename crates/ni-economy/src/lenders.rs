use ni_core::model::EconX;
use ni_core::prelude::*;

pub fn premium(r: &LendRules, c: &Country) -> f64 { -r.law * c.bureaus.turned(r.law_span) }
pub fn pull(x: &EconX) -> f64 { if x.direct[0] > 0.0 { x.direct[1] / x.direct[0] } else { 1.0 } }
pub fn lead(x: &EconX) -> f64 { 1.0 + x.direct[2] * (pull(x) - 1.0) }

pub fn begin(d: &GameData, w: &mut World) {
    let r = lend_rules(d);
    let year = w.date.year();
    for c in &mut w.countries {
        if !c.alive() { continue; }
        let usual = r.starts.iter().filter_map(|(y, t)| Some(((y.parse::<i32>().ok()? - year).abs(), *t.get(&c.iso3)?))).min_by_key(|v| v.0).map_or(0.0, |v| v.1);
        let built = crate::growth::invest_share(c).max(0.02);
        c.econ.x.direct = [usual, usual, (r.built * usual / built).min(1.0)];
    }
}
pub fn month(r: &LendRules, c: &mut Country) {
    let turn = c.bureaus.turned(r.direct_span);
    let x = &mut c.econ.x;
    x.direct[1] = x.direct[0] * (r.direct * turn).exp();
}
