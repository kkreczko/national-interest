use crate::stat::*;
use ni_core::prelude::*;

pub const REORDER: f64 = 12.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Loss { pub here: f64, pub world: f64, pub cost: f64, pub months: f64, pub workers: f64 }

pub fn weigh(st: &Stat, d: &GameData, w: &World, regions: &[RegionId], ids: &[usize], share: f64) -> Loss {
    let mut v = Loss::default();
    let all: f64 = w.countries.iter().flat_map(|c| ids.iter().map(|i| c.econ.x.output[*i])).sum();
    for r in regions {
        let (c, slot) = w.region_loc[r.i()];
        let c = w.country(c);
        for p in c.econ.plants.iter().filter(|p| p.region == slot && ids.contains(&p.industry.i())) {
            let i = p.industry.i();
            let lost = p.capacity * share;
            v.here += lost;
            v.world += lost * p.utilization / all.max(1e-12);
            v.cost += lost * crate::firms::unit_cost(st, d, &c.econ.x, &c.econ.price, i) / c.econ.m.fx.max(1e-12);
            v.months = v.months.max(REORDER + st.lag[i]);
            v.workers += p.workers * share;
        }
    }
    v
}

pub fn wreck(w: &mut World, regions: &[RegionId], ids: &[usize], share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    let mut lost = 0.0;
    for r in regions {
        let (c, slot) = w.region_loc[r.i()];
        for p in w.country_mut(c).econ.plants.iter_mut().filter(|p| p.region == slot && ids.contains(&p.industry.i())) {
            let gone = p.capacity * share;
            p.capacity -= gone;
            p.broken += gone + (p.building + p.fitting) * share;
            p.building *= 1.0 - share;
            p.fitting *= 1.0 - share;
            lost += gone;
        }
    }
    lost
}

pub fn foes(w: &World, c: CountryId) -> Vec<CountryId> {
    let mut v: Vec<CountryId> = w.wars.iter().filter(|x| x.until.is_none()).flat_map(|x| if x.attackers.contains(&c) { x.defenders.clone() } else if x.defenders.contains(&c) { x.attackers.clone() } else { vec![] }).collect();
    v.sort();
    v.dedup();
    v
}

pub fn allowed(w: &World, me: CountryId, r: RegionId) -> Result<CountryId, String> {
    let owner = w.owner(r);
    if w.region(r).occupied_by.is_some() { return Err("this region is already in enemy hands".into()); }
    let theirs = foes(w, owner);
    if theirs.is_empty() { return Err("plants can be disabled only in a country at war".into()); }
    if owner == me { return Ok(owner); }
    let ours = foes(w, me);
    let sworn = w.diplomacy.treaty(me, owner, TreatyKind::Alliance) || w.diplomacy.treaty(me, owner, TreatyKind::DefensePact);
    if !sworn && !ours.iter().any(|c| theirs.contains(c)) { return Err("only the owner or its ally can disable these plants".into()); }
    Ok(owner)
}
