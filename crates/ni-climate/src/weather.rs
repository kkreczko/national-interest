use crate::stat::*;
use ni_core::{model::climate::*, prelude::*, rayon::prelude::*};

const TRACKS: usize = 40;

pub fn dev(c: &Country, d: &GameData, care: &Care) -> f64 {
    let i = &d.countries[c.id.i()];
    let grown = (c.econ.m.gdp_real / c.population().max(1e-9) / care.income0.max(1e-12)).clamp(0.2, 8.0);
    let pc = i.ind("gdp_pc_ppp").max(400.0) * grown;
    (0.6 * ((pc / 1500.0).ln() / (60000.0_f64 / 1500.0).ln()).clamp(0.0, 1.0) + 0.25 * i.ind("gov_eff").clamp(0.0, 1.0) + 0.15 * c.politics.stability).clamp(0.0, 1.0)
}
pub fn probability(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let p = 0.398_942_28 * (-z * z / 2.0).exp() * t * (0.319_381_53 + t * (-0.356_563_782 + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    if z >= 0.0 { p } else { 1.0 - p }
}

fn storms(st: &Stat, o: &[Weather], m: usize, rng: &mut Rng) -> Vec<f64> {
    let waves: Vec<([f64; 3], f64)> = (0..TRACKS).map(|_| ([rng.normal() * 9.0, rng.normal() * 9.0, rng.normal() * 9.0], rng.range(0.0, std::f64::consts::TAU))).collect();
    st.zones.par_iter().zip(o).map(|(z, w)| {
        let sea = (1.0 + 0.18 * (w.temp - w.temp_norm) as f64).clamp(0.5, 1.8);
        let odds = (z.storm * z.season[m] * sea).min(0.9);
        if odds < 1e-5 { return 0.0; }
        let x = (2.0 / TRACKS as f64).sqrt() * waves.iter().map(|(k, f)| (k[0] * z.dir[0] + k[1] * z.dir[1] + k[2] * z.dir[2] + f).cos()).sum::<f64>();
        let over = probability(x);
        if over < odds { 64.0 + (z.storm_kt * -(over / odds).max(1e-4).ln()).min(105.0) } else { 0.0 }
    }).collect()
}

pub fn advance(st: &Stat, seed: u64, date: Date, modes: &mut [f32], rest: &mut [[f32; 2]], o: &[Weather], warming: f64) -> Vec<Weather> {
    let m = date.month() as usize - 1;
    let mut rng = Rng::derive(seed, date.0 as u64, "climate.modes", 0);
    let mut x: Vec<f64> = modes.iter().map(|v| *v as f64).collect();
    drift(&mut x, &st.lag, &mut rng);
    for (a, b) in modes.iter_mut().zip(&x) { *a = *b as f32; }
    let raw: Vec<[f64; 4]> = (0..st.zones.len()).map(|_| std::array::from_fn(|_| rng.normal())).collect();
    let storm = storms(st, o, m, &mut Rng::derive(seed, date.0 as u64, "climate.storms", 0));
    let modes = &*modes;
    rest.par_iter_mut().enumerate().zip(&st.zones).zip(o).map(|(((i, r), z), old)| {
        let near: Vec<&(usize, f64)> = z.near.iter().take(3).filter(|n| n.1 < 900.0).collect();
        let size = (1.0 + 0.16 * near.len() as f64).sqrt();
        for k in 0..2 { let e = (raw[i][k] + 0.4 * near.iter().map(|n| raw[n.0][k]).sum::<f64>()) / size; r[k] = (st.rest[k] * r[k] as f64 + (1.0 - st.rest[k] * st.rest[k]).sqrt() * e) as f32; }
        let v = z.pull(modes.iter().copied(), [r[0] as f64, r[1] as f64]);
        z.step(old, m, &Push { temp: v[0], rain: v[1], wind: raw[i][2], sun: raw[i][3], storm: storm[i], warming })
    }).collect()
}

pub fn effects(st: &Stat, w: &World, now: &[Weather], month: u32) -> Vec<Effects> {
    let m = month as usize - 1;
    let mut out: Vec<Effects> = st.zones.par_iter().zip(now).zip(&w.climate.works).map(|((z, x), works)| {
        let water = 1.0 - 0.45 * works.reservoirs.level;
        let bad = |v: f64| if v < 1.0 { 1.0 - (1.0 - v) * water } else { v };
        let [h, c] = degrees(x.temp as f64);
        let low = 1.0 - (x.flow as f64 + 3.0) / (z.flow[m] + 3.0);
        let warm = (x.temp as f64 - z.t.iter().copied().fold(f64::MIN, f64::max).max(24.0)).max(0.0);
        let sea = if z.coastal { 0.5 } else { 1.0 };
        let demand = |now: f64, norm: &[f64; 12]| { let year = norm.iter().sum::<f64>() / 12.0; 1.0 + (now - norm[m]) / year.max(40.0) };
        Effects {
            crops: bad(x.crop as f64 / z.crop.max(0.3)).clamp(0.15, 1.2) as f32,
            pasture: bad(1.0 + 0.35 * (x.crop as f64 / z.crop.max(0.3) - 1.0) - 0.05 * (x.dry as f64 - 1.0).max(0.0) - 0.02 * x.heat.max(0.0) as f64).clamp(0.4, 1.1) as f32,
            hydro: bad(x.hydro as f64 / z.hydro.max(0.3)).clamp(0.25, 1.35) as f32,
            cooling: (1.0 - sea * (0.35 * (low - 0.35).max(0.0) + 0.05 * warm)).clamp(0.5, 1.0) as f32,
            wind: (x.wind as f64).clamp(0.5, 1.5) as f32, solar: x.sun.clamp(0.5, 1.4),
            heating: demand(h, &z.hdd).clamp(0.3, 3.0) as f32, air_con: demand(c, &z.cdd).clamp(0.3, 3.0) as f32,
            river: (1.0 - 1.1 * (low - 0.45).max(0.0) - 0.15 * (x.flood as f64 - 1.0).max(0.0)).clamp(0.2, 1.0) as f32,
            infra: 1.0,
        }
    }).collect();
    for s in w.climate.active().flat_map(|d| d.sites.iter().map(move |s| (d.kind, s))) {
        let e = &mut out[s.1.region.i()];
        let hit = match s.0 { DisasterKind::Flood | DisasterKind::Hurricane | DisasterKind::Earthquake => 0.12 * s.1.force.min(4.0) * (s.1.exposed / w.region(s.1.region).pop.total().max(1e-9)).min(1.0).sqrt(), DisasterKind::Accident => 0.02 * s.1.force.min(3.0), _ => 0.0 };
        e.infra = (e.infra * (1.0 - hit as f32)).max(0.3);
        if matches!(s.0, DisasterKind::Flood | DisasterKind::Hurricane) { e.crops = (e.crops * (1.0 - s.1.crops as f32)).max(0.1); }
    }
    out
}

pub fn fuels(w: &World, d: &GameData) -> [f64; 3] {
    let g = ["coal", "crude_oil", "natural_gas"].map(|k| d.good(k).i());
    g.map(|g| w.countries.iter().map(|c| c.econ.x.book.made.get(g).copied().unwrap_or(0.0)).sum())
}

pub const CARBON: [f64; 3] = [15.6, 12.4, 7.9];
pub const DEFAULT_CARBON: f64 = 38.0;
pub fn emissions(w: &mut World, d: &GameData) {
    let now = fuels(w, d);
    let c = &mut w.climate;
    if c.fuel0.iter().any(|x| *x <= 0.0) && now.iter().all(|x| *x > 0.0) { c.fuel0 = now; }
    let year = if c.fuel0.iter().all(|x| *x > 0.0) { 2.0 + (0..3).map(|k| CARBON[k] * (now[k] / c.fuel0[k]).clamp(0.0, 3.0)).sum::<f64>() } else { DEFAULT_CARBON };
    c.emissions += (year - c.emissions) * if c.emissions > 0.0 { 0.2 } else { 1.0 };
    c.emitted += c.emissions / 12.0;
    c.warming += (c.emissions * 0.00045 + 0.006) / 12.0;
}
