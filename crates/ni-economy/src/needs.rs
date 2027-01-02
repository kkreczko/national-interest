use crate::{held, net, stat::Stat, trade::{self, Bans}};
use ni_core::prelude::*;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Rules { pub felt: f64, pub weeks: f64, pub anger: f64, pub least: f64, pub shown: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| crate::tables::read(d, "needs")) }

pub fn users(st: &Stat, c: &Country, g: usize) -> f64 {
    let added = |p: &Pnl| (p.revenue - p.inputs - p.energy).max(0.0);
    let (mut uses, mut all) = (0.0, 0.0);
    for (i, p) in c.econ.x.ind_avg.iter().enumerate() { let v = added(p); all += v; if st.inputs[i].iter().any(|x| x.0 == g && x.1 > 1e-6) { uses += v; } }
    if all > 0.0 { uses / all } else { 0.0 }
}
pub fn dark(st: &Stat, c: &Country, g: usize, gap: f64) -> f64 {
    let x = &c.econ.x;
    let e = st.id.electricity;
    let need = x.dem[e];
    if need <= 0.0 || g == e { return 0.0; }
    let (mut lost, mut room) = (0.0f64, 0.0f64);
    for (k, i) in st.id.power.iter().enumerate() {
        let made = x.ind_avg[*i].revenue / WEEKS_PER_MONTH as f64 / x.pd[e].max(1e-12);
        if st.inputs[*i].iter().any(|v| v.0 == g && v.1 > 1e-6) { lost += made * gap * st.crit[g]; }
        else if k < 2 { room += (c.econ.plants.iter().filter(|p| p.industry.i() == *i).map(|p| p.capacity * c.regions[p.region as usize].econ.eff).sum::<f64>() * crate::growth::boost(st, x, *i) * 0.95 - made).max(0.0); }
    }
    ((lost - room).max(0.0) / need).min(1.0)
}

pub fn harm(st: &Stat, c: &Country, g: usize, gap: f64) -> f64 { let e = st.id.electricity; gap * st.crit[g] * users(st, c, g) + dark(st, c, g, gap) * st.crit[e] * users(st, c, e) }

struct Other { from: Option<CountryId>, room: f64, price: f64, ship: f64, road: Option<usize> }

fn others(st: &Stat, d: &GameData, w: &World, bans: &Bans, spare: &[Vec<f64>], c: usize, g: usize) -> Vec<Other> {
    let me = &w.countries[c];
    let t = me.policy(d.policy("tariff_general"));
    let mut v: Vec<Other> = w.countries.iter().enumerate().filter(|(o, x)| *o != c && x.alive() && spare[*o][g] > 0.0 && !bans.banned(c, *o, g) && !held::fight(w, me.id, x.id)).filter_map(|(o, x)| {
        let way = trade::way(st, w, x.id, me.id, g);
        if way.open <= 0.0 { return None; }
        let ship = if g == st.id.gas { way.lng } else { 0.0 };
        let port = if ship > 0.0 { ((x.econ.x.lng_out - x.econ.x.lng_need[1]).max(0.0) / ship).min(f64::INFINITY) } else { f64::INFINITY };
        let (fob, duty, freight) = trade::landed(st, w, bans, t, c, o, g, way.cost, false);
        Some(Other { from: Some(x.id), room: (spare[o][g] * way.open).min(port) * (1.0 - doubt(w, d, me.id, x.id)), price: fob * (1.0 + way.toll + way.risk) + duty + freight, ship, road: if ship > 0.5 { way.alt } else { way.main } })
    }).collect();
    if spare[c][g] > 0.0 { v.push(Other { from: None, room: spare[c][g], price: me.econ.x.pd[g], ship: 0.0, road: None }); }
    v.sort_by(|a, b| a.price.total_cmp(&b.price).then(a.from.cmp(&b.from)));
    v
}

fn lanes(w: &World, r: &Route) -> Vec<(usize, f64)> { r.edges.iter().filter(|e| { let e = &w.network.edges[**e as usize]; e.mode != Mode::Sea || e.narrow }).map(|e| (net::slot(w, r.cargo, *e), net::freight(w, r.cargo, 1.0, *e))).collect() }
fn heavy(st: &Stat, w: &World, from: CountryId, g: usize) -> f64 { if g == st.id.electricity { w.country(from).econ.x.gwh } else { st.tonnes[g] / 1000.0 } }

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    let k = rules(d);
    let bans = Bans::new(d, w);
    let wr = &*w;
    let spare: Vec<Vec<f64>> = wr.countries.par_iter().map(|c| if !c.alive() || c.econ.x.dem.is_empty() { vec![0.0; st.ng] } else { trade::able(st, c).iter().zip(&c.econ.x.ex_out).map(|(a, b)| (a - b).max(0.0)).collect() }).collect();
    let free = net::spare(wr);
    let goods: Vec<usize> = (0..st.ng).filter(|g| st.energy[*g]).collect();
    let all: Vec<Vec<Need>> = (0..wr.countries.len()).into_par_iter().map(|c| {
        let me = &wr.countries[c];
        let (x, e) = (&me.econ.x, &me.econ);
        let mut out = vec![];
        if !me.alive() || x.dem.is_empty() { return out; }
        for g in &goods {
            let g = *g;
            let (need, mu) = (x.dem[g], x.mu[g]);
            let list: Vec<(CountryId, f64)> = wr.trade.shares[c][g].iter().map(|s| (s.0, s.1 as f64 * mu)).filter(|s| s.1 >= k.least).collect();
            if need <= 0.0 || list.is_empty() { continue; }
            let rest = others(st, d, wr, &bans, &spare, c, g);
            let weeks = if st.storable[g] { (me.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() + e.reserves[g]) / need } else { 0.0 };
            for (from, share) in list {
                let now = rest.iter().find(|o| o.from == Some(from)).map_or(e.price[g], |o| o.price);
                let mut taken: BTreeMap<usize, f64> = BTreeMap::new();
                let way = trade::way(st, wr, from, me.id, g);
                if let Some(r) = if way.lng > 0.5 { way.alt } else { way.main } { for (k, one) in lanes(wr, &wr.trade.routes[r]) { *taken.entry(k).or_default() -= share * need * heavy(st, wr, from, g) * one; } }
                let (mut left, mut port, mut dearer, mut next) = (share * need, (x.lng_in - x.lng_need[0]).max(0.0), 0.0, None);
                for o in rest.iter().filter(|o| o.from != Some(from)) {
                    if left <= 0.0 { break; }
                    let most = if o.ship > 0.0 { o.room.min(port / o.ship) } else { o.room };
                    let road = o.road.map_or(vec![], |r| lanes(wr, &wr.trade.routes[r]));
                    let kt = o.from.map_or(0.0, |f| heavy(st, wr, f, g));
                    let wide = road.iter().map(|(k, one)| (free[*k] - taken.get(k).copied().unwrap_or(0.0)).max(0.0) / (one * kt).max(1e-12)).fold(f64::INFINITY, f64::min);
                    let take = most.min(wide).min(left);
                    if take <= 1e-6 * need { continue; }
                    for (k, one) in road { *taken.entry(k).or_default() += take * kt * one; }
                    left -= take;
                    port -= take * o.ship;
                    dearer += take * (o.price - now).max(0.0);
                    if next.is_none() { next = o.from.map(|f| (f, (take / need) as f32)); }
                }
                let gap = left.max(0.0) / need;
                let year = |gap: f64| (gap - weeks / k.weeks).max(0.0);
                let bill = dearer * WEEKS_PER_YEAR / e.m.gdp.max(1e-9);
                out.push(Need { from, good: GoodId(g as u16), share: share as f32, gap: gap as f32, weeks: weeks as f32, loss: (k.felt * harm(st, me, g, year(gap)) + bill).min(1.0) as f32, bare: (k.felt * harm(st, me, g, year(share))).min(1.0) as f32, next });
            }
        }
        out
    }).collect();
    w.trade.needs = all;
}

pub fn of(w: &World, buyer: CountryId, seller: CountryId) -> impl Iterator<Item = &Need> { w.trade.needs.get(buyer.i()).into_iter().flatten().filter(move |n| n.from == seller) }
pub fn loss(w: &World, buyer: CountryId, seller: CountryId) -> f64 { of(w, buyer, seller).map(|n| n.loss as f64).sum::<f64>().min(1.0) }
pub fn doubt(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { (-w.diplomacy.score(me, x) / rules(d).anger).clamp(0.0, 1.0) }
pub fn risk(w: &World, d: &GameData, me: CountryId, g: usize) -> f64 { w.trade.needs.get(me.i()).into_iter().flatten().filter(|n| n.good.i() == g).map(|n| n.gap as f64 * doubt(w, d, me, n.from)).sum() }
