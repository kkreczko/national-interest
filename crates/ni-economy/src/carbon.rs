use crate::{fleet, stat::*, week};
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
pub struct Carbon { coal: f64, gas: f64, oil: f64, stored: [f64; 2], cement: BTreeMap<String, f64>, flaring: BTreeMap<String, f64> }
pub fn table(d: &GameData) -> &'static Carbon { d.table(|d| crate::tables::read::<Carbon>(d, "carbon")) }

#[derive(serde::Deserialize)]
pub struct Grid { pub fed: f64, pub dark: f64, pub fuel: f64, pub sown: f64, pub land: f64 }
pub fn grid(d: &GameData) -> &'static Grid { d.table(|d| crate::tables::read::<Grid>(d, "power")) }

pub fn green(st: &Stat, d: &GameData, c: CountryId, x: &EconX) -> [f64; 4] {
    let mix = &d.countries[c.i()].production.mix;
    let part = |k: &str| mix.get(k).copied().unwrap_or(0.0).max(0.0);
    let (water, wind, sun, other) = (part("hydro"), part("wind"), part("solar"), part("other"));
    let all = water + wind + sun + other;
    if all <= 0.0 { return [0.0, 0.5, 0.5, 0.0]; }
    let grown = x.output.get(st.id.power[3]).copied().unwrap_or(0.0) / x.output0.get(st.id.power[3]).copied().unwrap_or(0.0).max(1e-12);
    let old = 1.0 / grown.max(1.0);
    let (water, other) = (water / all * old, other / all * old);
    let (new, breeze) = (1.0 - water - other, if wind + sun > 0.0 { wind / (wind + sun) } else { 0.5 });
    [water, new * breeze, new * (1.0 - breeze), other]
}

pub const SECTORS: [&str; 6] = ["power", "industry", "transport", "buildings", "other", "process"];
const MT_PER_GWH: f64 = 3.6e-6;

struct Ids { refinery: usize, petro: usize, cement: usize, travel: usize, freight: usize }
fn ids(d: &GameData) -> Ids { let i = |k: &str| d.industry(k).i(); Ids { refinery: i("oil_refining"), petro: i("petrochemicals"), cement: d.good("cement").i(), travel: i("passenger_ind"), freight: i("freight_ind") } }
fn dated(d: &GameData, v: &BTreeMap<String, f64>) -> f64 { v.get(&d.start.to_string()).or(v.values().last()).copied().unwrap_or(0.0) }

pub fn open(st: &Stat, d: &GameData, w: &mut World) -> Fuels {
    if w.trade.fuels.known { return w.trade.fuels; }
    let (t, k) = (table(d), ids(d));
    let made = |g: usize| w.countries.iter().map(|c| c.econ.x.book.made.get(g).copied().unwrap_or(0.0)).sum::<f64>().max(1e-9) * WEEKS_PER_YEAR;
    let dug = |f: &dyn Fn(&CountryDef) -> f64| d.countries.iter().map(f).sum::<f64>() * 1000.0;
    let coal = dug(&|c| c.production.coal_twh) / made(st.id.coal);
    let gas = dug(&|c| c.production.natural_gas_twh) / made(st.id.gas);
    let crude = dug(&|c| c.production.crude_oil_twh) / made(st.id.crude);
    let (mut fed, mut out) = (0.0, 1e-9);
    for c in &w.countries {
        let x = &c.econ.x;
        let y = x.output.get(k.refinery).copied().unwrap_or(0.0);
        fed += y * st.recipe(d, k.refinery, &x.intensity, x.gasless).iter().filter(|v| v.0 == st.id.crude).map(|v| v.1).sum::<f64>();
        out += y;
    }
    let refined = crude * fed / out;
    let gwh = [coal, gas, refined, refined];
    let mt = [coal * t.coal, gas * t.gas, refined * t.oil, refined * t.oil].map(|v| v * MT_PER_GWH);
    let feed = [crude * t.oil * MT_PER_GWH * (1.0 - t.stored[0]), gas * t.gas * MT_PER_GWH * (1.0 - t.stored[1])];
    let mut f = Fuels { known: true, gwh, mt, feed, cement: dated(d, &t.cement) / made(k.cement), flare: dated(d, &t.flaring) / made(st.id.crude), ..Default::default() };
    fleet::cells(d, w, &mut f);
    w.trade.fuels = f;
    f
}

pub fn burn(st: &Stat, d: &GameData, x: &EconX, homes: [f64; 3], f: &Fuels) -> [f64; 6] {
    let k = ids(d);
    let goods = [st.id.coal, st.id.gas, st.id.motor, st.id.aviation];
    let mut v = [0.0; 6];
    let mut used = [0.0; 4];
    for (i, recipe) in week::coefs(st, d, x).iter().enumerate() {
        let y = x.output[i] * WEEKS_PER_YEAR;
        if y <= 0.0 { continue; }
        for (g, a) in recipe {
            let q = a * y;
            if *g == st.id.crude && i == k.petro { v[1] += q * f.feed[0]; }
            let Some(n) = goods.iter().position(|k| k == g) else { continue };
            used[n] += q;
            let to = if st.id.power.contains(&i) { 0 } else if n >= 2 && (i == k.travel || i == k.freight) { 2 } else if st.sec[i] == Sec::Service && n < 2 { 3 } else if st.sec[i] == Sec::Service { 2 } else { 1 };
            v[to] += q * if i == k.petro && *g == st.id.gas { f.feed[1] } else { f.mt[n] };
        }
    }
    for (n, g) in goods.iter().enumerate() {
        let all = (x.dem[*g] * x.fill[*g]).max(0.0) * WEEKS_PER_YEAR;
        let home = match n { 0 => homes[2], 1 => homes[1], 2 => homes[0], _ => 0.0 } * x.fill[*g] * WEEKS_PER_YEAR;
        v[if n >= 2 { 2 } else { 3 }] += home * f.mt[n];
        v[4] += (all - home - used[n]).max(0.0) * f.mt[n];
    }
    let made = |g: usize| x.book.made.get(g).copied().unwrap_or(0.0) * WEEKS_PER_YEAR;
    v[5] = made(k.cement) * f.cement + made(st.id.crude) * f.flare;
    v
}
