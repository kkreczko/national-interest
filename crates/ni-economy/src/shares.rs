use crate::{firms::{Out, Remit}, stat::*};
use ni_core::{ledger::Ledger, model::market::{BOOKS, Holder, Listing}, prelude::*};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Row { pub listed: f64, pub size: f64, pub turnover: f64, pub foreign: f64, pub pl: Option<String>, pub en: Option<String> }

pub const ORIGINS: usize = 16;
pub const OWNERS: [(usize, f64); 5] = [(6, 0.3), (3, 0.22), (4, 0.26), (8, 0.16), (0, 0.06)];
const DIRECT: [(usize, f64); 5] = [(6, 0.18), (3, 0.24), (4, 0.33), (8, 0.18), (0, 0.07)];
const FUNDED: [(usize, f64); 4] = [(6, 0.72), (3, 0.13), (8, 0.1), (4, 0.05)];

pub fn rows(d: &GameData) -> BTreeMap<String, Row> {
    let v = d.extra("economy/exchanges.json").unwrap_or(Value::Null);
    let pick = |y: i32| v.get(y.to_string()).cloned();
    let near = v.as_object().and_then(|o| o.keys().filter_map(|k| k.parse::<i32>().ok()).min_by_key(|y| ((y - d.start).abs(), *y)));
    pick(d.start).or_else(|| near.and_then(pick)).and_then(|x| serde_json::from_value(x).ok()).unwrap_or_default()
}

fn rich(c: &Country) -> f64 { (c.econ.m.gdp / c.econ.m.fx.max(1e-12) / c.population().max(1e-9) / 50.0).clamp(0.0, 1.0) }

pub fn holders(c: &Country, year: i32) -> [f64; BOOKS] {
    let u = rich(c);
    let passive = (0.03 + 0.17 * ((year - 1998) as f64 / 28.0).clamp(0.0, 1.0)) * (0.2 + 0.8 * u);
    let mut v = [0.0, 0.16 + 0.06 * u, passive, 0.05 + 0.15 * u, 0.04 + 0.03 * u, 0.04, 0.0];
    v[0] = 1.0 - v.iter().sum::<f64>();
    v
}

pub fn origins(st: &Stat, d: &GameData, w: &World) -> Vec<CountryId> {
    let mut v: Vec<(f64, CountryId)> = w.countries.iter().filter(|c| c.alive()).map(|c| (weight(st, d, c), c.id)).filter(|x| x.0 > 0.0).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    v.truncate(ORIGINS);
    v.into_iter().map(|x| x.1).collect()
}
pub fn weight(st: &Stat, d: &GameData, c: &Country) -> f64 {
    let Some(def) = d.countries.get(c.id.i()) else { return 0.0 };
    let u = rich(c);
    c.econ.m.gdp / c.econ.m.fx.max(1e-12) * def.ind.get("mktcap_gdp").copied().unwrap_or(0.2).min(2.5).sqrt() * (1.0 - c.policies[st.p.capital_controls]).max(0.0).powi(2) * u * u
}

pub fn spread(pull: &[f64], to: CountryId, origins: &[CountryId], share: f64) -> Vec<f64> {
    let w: Vec<f64> = origins.iter().zip(pull).map(|(o, k)| if *o == to { 0.0 } else { k.max(0.0).sqrt() }).collect();
    let sum: f64 = w.iter().sum::<f64>().max(1e-12);
    w.iter().map(|v| v / sum * share).collect()
}

pub fn open_line(l: &mut Listing, home: &[f64; BOOKS], away: &[f64], free: f64) {
    let gone: f64 = away.iter().sum::<f64>().min(0.95);
    l.own = home.map(|v| v * (1.0 - gone) * free);
    l.abroad = away.iter().map(|v| v * free).collect();
    l.base = l.own;
    l.abase = l.abroad.clone();
}

pub fn blocks(f: &Firm) -> f64 { f.owners.iter().map(|o| o.1.max(0.0)).sum::<f64>().min(1.0) }

pub fn sync(f: &Firm, l: &mut Listing) {
    let free = 1.0 - blocks(f);
    let now = l.lines();
    if (now - free).abs() < 1e-12 { return; }
    if now > 1e-6 { l.scale(free / now); } else { l.own = [0.0; BOOKS]; l.own[0] = free; l.base = l.own; l.abroad.iter_mut().for_each(|v| *v = 0.0); l.abase = l.abroad.clone(); }
}

pub fn seed(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let table = rows(d);
    w.market.origins = origins(st, d, w);
    let pull: Vec<f64> = w.market.origins.iter().map(|o| weight(st, d, w.country(*o))).collect();
    let origins = w.market.origins.clone();
    for c in &mut w.countries {
        let mut rng = ctx.rng("market.seed", c.id.0 as u64);
        let row = table.get(&c.iso3).cloned();
        let home = holders(c, d.start);
        let f = &mut c.market;
        *f = Floor::default();
        let home_row = row.is_some();
        let row = row.unwrap_or_default();
        f.turnover = row.turnover;
        f.foreign = row.foreign;
        f.size = row.size;
        if home_row {
            let r = &d.regions[c.capital.i()];
            let name = |own: &Option<String>, city: &str, other: &str| own.clone().unwrap_or(if city.is_empty() { other.to_string() } else { city.to_string() });
            f.city = [name(&row.pl, &r.city_pl, &r.name_pl), name(&row.en, &r.city_en, &r.name_en)];
        }
        if !home_row {
            for x in c.firms.iter_mut().filter(|x| x.ownership == Ownership::Listed) { x.ownership = Ownership::Private; }
            continue;
        }
        let away = spread(&pull, c.id, &origins, f.foreign);
        for x in &mut c.firms {
            if x.bankrupt { continue; }
            let held = blocks(x);
            let state = x.ownership == Ownership::State && held < 0.9;
            if x.ownership != Ownership::Listed && !state { continue; }
            let mut l = Listing { firm: x.id.idx() as u32, since: w.date.plus(-(rng.range(24.0, 400.0) as i32)), ..Default::default() };
            open_line(&mut l, &home, &away, 1.0 - held);
            f.add(l);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hand_out(l: &mut Ledger, regions: &mut [Region], heads: &[f64], all: f64, fi: &Firm, from: Acc, own: (CountryId, Acc, Acc, f64), accs: &[Acc], line: Option<&Listing>, origins: &[CountryId], v: f64, tax: f64, crew: f64, out: &mut Out) -> f64 {
    let (id, gov, dealer, fx) = own;
    let mut free = 1.0;
    let mut state = 0.0;
    for (e, s) in &fi.owners {
        let s = s.clamp(0.0, free);
        match e {
            EntityRef::Country(k) if *k == id => { state += l.pay(from, gov, v * s, Flow::Dividend); }
            EntityRef::Country(k) => { let q = l.pay(from, dealer, v * s, Flow::Dividend); out.remit.push((Remit::Country(*k), q / fx)); }
            EntityRef::Firm(o) if o.country() != id => { let q = l.pay(from, dealer, v * s, Flow::Dividend); out.remit.push((Remit::Firm(*o), q / fx)); }
            EntityRef::Firm(o) if *o != fi.id && o.idx() < accs.len() => { l.pay(from, accs[o.idx()], v * s, Flow::Dividend); }
            _ => continue,
        }
        free -= s;
    }
    let mut who = OWNERS.to_vec();
    if let Some(x) = line {
        let now = x.lines();
        if now > 1e-9 {
            let fit = (1.0 - blocks(fi)) / now;
            for (o, s) in origins.iter().zip(&x.abroad) {
                let s = (s * fit).clamp(0.0, free);
                if s <= 0.0 { continue; }
                let q = l.pay(from, dealer, v * s, Flow::Dividend);
                out.remit.push((Remit::People(*o), q / fx));
                free -= s;
            }
            let crown = (x.own[Holder::Sovereign.i()] * fit).clamp(0.0, free);
            if crown > 0.0 { state += l.pay(from, gov, v * crown, Flow::Dividend); free -= crown; }
            let pooled = ((x.own[Holder::Pension.i()] + x.own[Holder::Insurer.i()]) * fit / free.max(1e-9)).clamp(0.0, 1.0);
            who = DIRECT.iter().map(|(k, s)| (*k, s * (1.0 - pooled))).chain(FUNDED.iter().map(|(k, s)| (*k, s * pooled))).collect();
        }
    }
    let rest = v * free;
    let due = l.pay(from, gov, rest * tax, Flow::CapitalTax);
    let crew = (rest - due) * crew;
    if crew > 0.0 { crate::firms::spread_staff(l, regions, heads, all, from, crew); }
    to_people(l, regions, heads, all, from, rest - due - crew, Flow::Dividend, &who);
    state
}

#[allow(clippy::too_many_arguments)]
pub fn to_people(l: &mut Ledger, regions: &mut [Region], heads: &[f64], all: f64, from: Acc, v: f64, flow: Flow, who: &[(usize, f64)]) -> f64 {
    let mut sum = 0.0;
    for (r, h) in regions.iter_mut().zip(heads) {
        if *h <= 0.0 { continue; }
        for (k, s) in who { let q = l.pay(from, r.groups[*k].acc, v * h / all * s, flow); r.econ.other_income[*k] += q; sum += q; }
    }
    sum
}

pub fn inherit(c: &mut Country, v: f64, flow: Flow) -> f64 {
    let heads: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);
    let dealer = c.econ.fx_dealer;
    to_people(&mut c.econ.ledger, &mut c.regions, &heads, all, dealer, v, flow, &OWNERS)
}

pub fn feeling(r: &Region, k: usize, stake: f64, all: f64) -> f64 {
    if stake == 0.0 { return 0.0; }
    let heads: f64 = r.groups.iter().map(|g| g.size).sum();
    OWNERS.iter().find(|o| o.0 == k).map_or(0.0, |o| stake * o.1 * heads / all)
}
