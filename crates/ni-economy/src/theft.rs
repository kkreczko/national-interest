use ni_core::{ledger::Ledger, prelude::*};
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
struct Rules { grows: [f64; 2], start: BTreeMap<String, [f64; 2]> }
fn rules(d: &GameData) -> &'static Rules { d.table(|d| crate::tables::read(d, "theft")) }

fn usual(d: &GameData, c: &Country) -> [f64; 2] {
    let t = &rules(d).start;
    let kin = || d.countries.get(c.id.i()).and_then(|x| x.kin.as_deref()).and_then(|k| t.get(k));
    t.get(&c.iso3).or_else(kin).copied().unwrap_or_else(|| [0, 1].map(|k| t.values().map(|v| v[k]).sum::<f64>() / t.len().max(1) as f64))
}

#[derive(Default)]
pub struct Toll { pub usual: [f64; 2], pub more: Vec<[f64; 2]> }
impl Toll {
    pub fn new(d: &GameData, c: &Country, frozen: bool) -> Self {
        let first = usual(d, c);
        let grows = rules(d).grows;
        Toll { usual: first, more: c.regions.iter().map(|r| if frozen { [0.0; 2] } else { [0, 1].map(|k| first[k] * (r.pop.crime.risen().powf(grows[k]) - 1.0)) }).collect() }
    }
    pub fn at(&self, r: usize) -> f64 { self.more[r][0] + self.more[r][1] }
    pub fn charge(&self, l: &mut Ledger, regions: &mut [Region], gang: Option<Acc>, from: Acc, sales: &[(usize, f64)]) -> [f64; 2] {
        let mut sum = [0.0; 2];
        for &(r, v) in sales.iter().filter(|x| x.1 > 0.0) {
            let [gone, kept] = self.more[r].map(|k| k * v);
            if let Some(gang) = gang { sum[0] += if gone > 0.0 { l.pay(from, gang, gone, Flow::Crime) } else { -l.pay(gang, from, -gone, Flow::Crime) }; }
            let guards = GroupKind::ServiceWorkers.i();
            let acc = regions[r].groups[guards].acc;
            let paid = if kept > 0.0 { l.pay(from, acc, kept, Flow::Wages) } else { -l.pay(acc, from, -kept, Flow::Wages) };
            regions[r].econ.other_income[guards] += paid;
            sum[1] += paid;
        }
        sum
    }
}
