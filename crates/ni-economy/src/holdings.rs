use crate::{act::value, shares, stat::*};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

type Shares = BTreeMap<String, f64>;

#[derive(Deserialize)]
pub struct Start { pub held: BTreeMap<String, Shares>, pub spread: BTreeMap<String, Shares>, pub activity: BTreeMap<String, Shares> }
#[derive(Deserialize)]
pub struct Rules { pub stake_least: f64, pub listed_most: f64, pub control: f64, pub sweeps: usize, pub rounds: usize }
#[derive(Deserialize)]
pub struct Book { pub starts: BTreeMap<i32, Start>, pub groups: BTreeMap<String, Vec<String>>, pub rules: Rules }

pub fn book(d: &GameData) -> &'static Book { d.table(|d| crate::tables::read::<Book>(d, "holdings")) }

impl Book {
    pub fn start(&self, year: i32) -> &Start { self.starts.iter().min_by_key(|(y, _)| ((*y - year).abs(), **y)).expect("data/economy/holdings.json has no start").1 }
    fn group(&self, industry: &str) -> Option<usize> { self.groups.values().position(|v| v.iter().any(|i| i == industry)) }
}

pub struct Held { id: FirmId, industry: usize, size: f64, listed: bool, open: f64, taken: Vec<(FirmId, f64)> }
struct Parent { id: FirmId, industry: usize, left: f64 }

pub fn record(w: &World, d: &GameData) -> Vec<Vec<f64>> {
    let (n, start) = (w.countries.len(), book(d).start(d.start));
    w.countries.iter().map(|h| {
        let mut line = vec![0.0; n];
        if !h.alive() { return line; }
        let gdp = h.econ.m.gdp / h.econ.m.fx.max(1e-12);
        for (o, v) in start.held.get(&h.iso3).into_iter().chain(start.spread.get(&h.iso3)).flatten() {
            if let Some(o) = w.countries.iter().find(|c| c.iso3 == *o && c.alive() && c.id != h.id) { line[o.id.i()] = v * gdp; }
        }
        line
    }).collect()
}

pub fn through(table: &mut [Vec<f64>], room: &[f64], carry: &[f64], sweeps: usize) {
    let sums = |table: &[Vec<f64>], k: usize| (table[k].iter().sum::<f64>(), table.iter().map(|r| r[k]).sum::<f64>());
    for _ in 0..sweeps {
        let mut moved = false;
        for k in 0..table.len() {
            let (inward, outward) = sums(table, k);
            let fit = (room[k] / inward.max(1e-12)).min(carry[k] / outward.max(1e-12));
            if fit >= 1.0 - 1e-6 { continue; }
            moved = true;
            let from: Vec<f64> = table[k].iter().map(|v| v * (1.0 - fit)).collect();
            let to: Vec<f64> = table.iter().map(|r| r[k] * (1.0 - fit)).collect();
            let most = (inward.max(outward) * (1.0 - fit)).max(1e-12);
            for v in &mut table[k] { *v *= fit; }
            for (h, row) in table.iter_mut().enumerate() {
                row[k] -= to[h];
                for (o, v) in from.iter().enumerate() { if o != h { row[o] += to[h] * v / most; } }
            }
        }
        if !moved { break; }
    }
}

fn near(d: &GameData, groups: &[Option<usize>], finance: usize, child: usize, parent: usize) -> Option<usize> {
    let feeds = |a: usize, b: usize| { let main = d.industries[b].inputs.iter().max_by(|x, y| x.1.total_cmp(&y.1)); main.is_some_and(|m| d.industries[a].outputs.iter().any(|o| o.0 == m.0)) };
    if child == parent { Some(0) } else if groups[child].is_some() && groups[child] == groups[parent] { Some(1) } else if feeds(child, parent) || feeds(parent, child) { Some(2) } else if parent == finance { Some(3) } else { None }
}

fn closed(st: &Stat, d: &GameData, f: &Firm) -> bool { f.bankrupt || d.industries[f.industry.i()].sector == "public" || st.sec[f.industry.i()] == Sec::Illegal }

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

pub fn sizes(w: &World) -> Vec<Vec<f64>> {
    w.countries.iter().map(|c| {
        let listed: f64 = c.market.list.iter().filter_map(|l| c.firms.get(l.firm as usize)).filter(|f| !f.bankrupt).map(value).sum();
        let quoted = if c.market.size <= 0.0 || listed <= 0.0 { 1.0 } else { c.market.size * c.econ.m.gdp / listed };
        let quoted = if c.market.ready { quoted.min(1.0) } else { quoted };
        c.firms.iter().map(|f| value(f) / c.econ.m.fx.max(1e-12) * if c.market.at(f.id.idx()).is_some() { quoted } else { 1.0 }).collect()
    }).collect()
}

pub fn limits(st: &Stat, w: &World, d: &GameData, size: &[Vec<f64>]) -> (Vec<f64>, Vec<f64>) {
    let most = book(d).rules.listed_most;
    w.countries.iter().zip(size).map(|(c, size)| {
        c.firms.iter().zip(size).filter(|(f, _)| c.alive() && !closed(st, d, f)).fold((0.0, 0.0), |a, (f, v)| (a.0 + match f.ownership { Ownership::State => 0.0, Ownership::Listed => v * most, _ => *v }, a.1 + v))
    }).unzip()
}

fn clear(c: &mut Country) {
    let Country { id, firms, market, .. } = c;
    for f in firms.iter_mut().filter(|f| f.ownership != Ownership::State) {
        f.owners.retain(|o| foreign(*id, o).is_none());
        if f.ownership == Ownership::Foreign { f.ownership = Ownership::Private; }
        if let Some(n) = market.at(f.id.idx()) { shares::sync(f, &mut market.list[n]); }
    }
}

pub fn assign(st: &Stat, w: &mut World, d: &GameData) {
    let book = book(d);
    let rule = &book.rules;
    let groups: Vec<Option<usize>> = d.industries.iter().map(|i| book.group(&i.id)).collect();
    let finance = d.industry("finance_ind").i();
    for c in &mut w.countries { clear(c); }
    let sizes = sizes(w);
    let (room, carry) = limits(st, w, d, &sizes);
    let mut table = record(w, d);
    through(&mut table, &room, &carry, rule.sweeps);
    let size = |c: &Country, f: &Firm| sizes[c.id.i()][f.id.idx()];
    let mut parents: Vec<Vec<Parent>> = w.countries.iter().map(|c| c.firms.iter().filter(|f| c.alive() && !closed(st, d, f)).map(|f| Parent { id: f.id, industry: f.industry.i(), left: size(c, f) }).collect()).collect();
    let mut held: Vec<Vec<Held>> = w.countries.iter().map(|c| c.firms.iter().filter(|f| c.alive() && !closed(st, d, f) && matches!(f.ownership, Ownership::Private | Ownership::Listed)).map(|f| { let listed = f.ownership == Ownership::Listed; Held { id: f.id, industry: f.industry.i(), size: size(c, f), listed, open: if listed { rule.listed_most } else { 1.0 }, taken: vec![] } }).collect()).collect();
    let start = book.start(d.start);
    let mut want: Vec<Vec<f64>> = w.countries.iter().zip(&table).map(|(c, row)| { let all: f64 = row.iter().sum(); let part = start.activity.get(&c.iso3).or_else(|| start.activity.get("all")); book.groups.keys().map(|g| all * part.and_then(|p| p.get(g)).copied().unwrap_or(0.0)).collect() }).collect();
    let mut pairs: Vec<(f64, usize, usize)> = table.iter().enumerate().flat_map(|(h, row)| row.iter().enumerate().filter(|x| *x.1 > 0.0).map(move |(o, v)| (*v, h, o))).collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut above: BTreeMap<FirmId, Vec<FirmId>> = BTreeMap::new();
    for (all, h, o) in pairs {
        let mut due = all;
        while let Some((_, n, p, q)) = choose(d, rule, &groups, finance, due, &held[h], &parents[o], &want[h], &above) {
            let f = &mut held[h][n];
            f.open -= q / f.size;
            f.taken.push((parents[o][p].id, q / f.size));
            above.entry(f.id).or_default().push(parents[o][p].id);
            parents[o][p].left -= q;
            if let Some(g) = groups[f.industry] { want[h][g] -= q; }
            due -= q;
        }
    }
    for f in held.into_iter().flatten().filter(|f| !f.taken.is_empty()) {
        let c = w.country_mut(f.id.country());
        let firm = &mut c.firms[f.id.idx()];
        firm.owners.extend(f.taken.iter().map(|(p, s)| (EntityRef::Firm(*p), *s)));
        if f.listed { if let Some(n) = c.market.at(f.id.idx()) { shares::sync(&c.firms[f.id.idx()], &mut c.market.list[n]); } } else { firm.ownership = unlisted(rule, firm); }
    }
}

pub fn agree(st: &Stat, w: &mut World, d: &GameData) {
    let rule = &book(d).rules;
    let sizes = sizes(w);
    let (room, carry) = limits(st, w, d, &sizes);
    let mut table = record(w, d);
    through(&mut table, &room, &carry, rule.sweeps);
    let mut have = vec![vec![0.0; w.countries.len()]; w.countries.len()];
    for (c, line) in w.countries.iter().zip(&sizes) { for (f, v) in c.firms.iter().zip(line).filter(|(f, _)| !f.bankrupt) { for (o, s) in abroad(f) { have[c.id.i()][o.country().i()] += s * v; } } }
    for c in &mut w.countries {
        let Country { id, firms, market, .. } = c;
        let (table, have) = (&table[id.i()], &have[id.i()]);
        for f in firms.iter_mut().filter(|f| !f.bankrupt) {
            let was: f64 = abroad(f).map(|x| x.1).sum();
            if was <= 0.0 { continue; }
            let home = *id;
            let most = if f.ownership == Ownership::Listed { rule.listed_most } else { 1.0 - f.owners.iter().filter(|o| foreign(home, o).is_none()).map(|o| o.1).sum::<f64>() };
            for o in &mut f.owners { if let Some(p) = foreign(home, o) { o.1 *= table[p.country().i()] / have[p.country().i()].max(1e-12); } }
            let now: f64 = abroad(f).map(|x| x.1).sum();
            if now > most { for o in &mut f.owners { if foreign(home, o).is_some() { o.1 *= most / now; } } }
            match market.at(f.id.idx()) { Some(n) => shares::sync(f, &mut market.list[n]), None => f.ownership = unlisted(rule, f) }
        }
    }
}

fn foreign(home: CountryId, o: &(EntityRef, f64)) -> Option<FirmId> { match o.0 { EntityRef::Firm(p) if p.country() != home => Some(p), _ => None } }
pub fn abroad(f: &Firm) -> impl Iterator<Item = (FirmId, f64)> + '_ { f.owners.iter().filter_map(|o| Some((foreign(f.id.country(), o)?, o.1))) }

pub fn trim(w: &mut World, d: &GameData, turn: i32) -> bool {
    let worth: Vec<Vec<f64>> = w.countries.iter().map(|c| c.firms.iter().map(|f| value(f) / c.econ.m.fx.max(1e-12)).collect()).collect();
    let mut load: BTreeMap<FirmId, f64> = BTreeMap::new();
    for (c, line) in w.countries.iter().zip(&worth) { for (f, v) in c.firms.iter().zip(line).filter(|(f, _)| !f.bankrupt) { for (p, s) in abroad(f) { *load.entry(p).or_default() += v * s; } } }
    load.retain(|p, v| { let k = worth[p.country().i()][p.idx()] / v.max(1e-12); *v = k.powi(turn); k < 1.0 });
    if load.is_empty() { return false; }
    let rule = &book(d).rules;
    for c in &mut w.countries {
        let Country { id, firms, market, .. } = c;
        for f in firms.iter_mut() {
            let mut cut = false;
            for o in &mut f.owners { if let Some(k) = foreign(*id, o).and_then(|p| load.get(&p)) { o.1 *= k; cut = true; } }
            if !cut { continue; }
            match market.at(f.id.idx()) { Some(n) => shares::sync(f, &mut market.list[n]), None => f.ownership = unlisted(rule, f) }
        }
    }
    true
}

pub fn unlisted(rule: &Rules, f: &Firm) -> Ownership {
    if abroad(f).map(|o| o.1).sum::<f64>() > rule.control { Ownership::Foreign } else { Ownership::Private }
}

fn owned(above: &BTreeMap<FirmId, Vec<FirmId>>, firm: FirmId, by: FirmId) -> bool { above.get(&firm).is_some_and(|v| v.iter().any(|x| *x == by || owned(above, *x, by))) }

type Rank = (bool, usize, bool, f64, f64);
#[allow(clippy::too_many_arguments)]
fn choose(d: &GameData, rule: &Rules, groups: &[Option<usize>], finance: usize, due: f64, held: &[Held], parents: &[Parent], want: &[f64], above: &BTreeMap<FirmId, Vec<FirmId>>) -> Option<(Rank, usize, usize, f64)> {
    let mut best: Option<(Rank, usize, usize, f64)> = None;
    for (n, f) in held.iter().enumerate() {
        let most = due.min(f.open * f.size);
        if f.size <= 0.0 || most < rule.stake_least * f.size { continue; }
        let owner = parents.iter().enumerate().filter(|(_, p)| p.left >= rule.stake_least * f.size && !owned(above, p.id, f.id)).filter_map(|(k, p)| Some((near(d, groups, finance, f.industry, p.industry)?, k, p))).min_by(|a, b| a.0.cmp(&b.0).then(b.2.left.total_cmp(&a.2.left)).then(a.1.cmp(&b.1)));
        let Some((tier, k, p)) = owner else { continue };
        let q = most.min(p.left);
        let wish = groups[f.industry].map_or(0.0, |g| want[g].clamp(0.0, q));
        let rank = (q / f.size <= rule.control, tier, f.listed, -wish, -q);
        let better = best.as_ref().is_none_or(|b| rank.0.cmp(&b.0.0).then(rank.1.cmp(&b.0.1)).then(rank.2.cmp(&b.0.2)).then(rank.3.total_cmp(&b.0.3)).then(rank.4.total_cmp(&b.0.4)).is_lt());
        if better { best = Some((rank, n, k, q)); }
    }
    best
}
