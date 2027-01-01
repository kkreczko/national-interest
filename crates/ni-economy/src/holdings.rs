use crate::{act::value, shares, stat::*};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

type Shares = BTreeMap<String, f64>;

#[derive(Deserialize)]
pub struct Start { pub held: BTreeMap<String, Shares>, pub spread: BTreeMap<String, Shares>, pub activity: BTreeMap<String, Shares>, pub returns: BTreeMap<String, [f64; 2]> }
#[derive(Deserialize)]
pub struct Rules { pub stake_least: f64, pub listed_most: f64, pub control: f64, pub sweeps: usize, pub rounds: usize }
#[derive(Deserialize)]
pub struct Book { pub starts: BTreeMap<i32, Start>, pub groups: BTreeMap<String, Vec<String>>, pub rules: Rules }

pub fn book(d: &GameData) -> &'static Book { d.table(|d| crate::tables::read::<Book>(d, "holdings")) }

impl Book {
    pub fn start(&self, year: i32) -> &Start { self.starts.iter().min_by_key(|(y, _)| ((*y - year).abs(), **y)).expect("data/economy/holdings.json has no start").1 }
    fn group(&self, industry: &str) -> Option<usize> { self.groups.values().position(|v| v.iter().any(|i| i == industry)) }
}

pub struct Held { id: FirmId, industry: usize, size: f64, rate: f64, listed: bool, open: f64, taken: Vec<(FirmId, f64)> }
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
    let (sizes, earned) = (sizes(w), earnings(w, d));
    let (room, carry) = limits(st, w, d, &sizes);
    let mut table = record(w, d);
    through(&mut table, &room, &carry, rule.sweeps);
    let size = |c: &Country, f: &Firm| sizes[c.id.i()][f.id.idx()];
    let mut parents: Vec<Vec<Parent>> = w.countries.iter().map(|c| c.firms.iter().filter(|f| c.alive() && !closed(st, d, f)).map(|f| Parent { id: f.id, industry: f.industry.i(), left: size(c, f) }).collect()).collect();
    let mut held: Vec<Vec<Held>> = w.countries.iter().map(|c| c.firms.iter().filter(|f| c.alive() && !closed(st, d, f) && matches!(f.ownership, Ownership::Private | Ownership::Listed)).map(|f| { let listed = f.ownership == Ownership::Listed; Held { id: f.id, industry: f.industry.i(), size: size(c, f), rate: earned[c.id.i()][f.id.idx()] / size(c, f).max(1e-12), listed, open: if listed { rule.listed_most } else { 1.0 }, taken: vec![] } }).collect()).collect();
    let start = book.start(d.start);
    let mut want: Vec<Vec<f64>> = w.countries.iter().zip(&table).map(|(c, row)| { let all: f64 = row.iter().sum(); let part = start.activity.get(&c.iso3).or_else(|| start.activity.get("all")); book.groups.keys().map(|g| all * part.and_then(|p| p.get(g)).copied().unwrap_or(0.0)).collect() }).collect();
    let mut pairs: Vec<(f64, usize, usize)> = table.iter().enumerate().flat_map(|(h, row)| row.iter().enumerate().filter(|x| *x.1 > 0.0).map(move |(o, v)| (*v, h, o))).collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut above: BTreeMap<FirmId, Vec<FirmId>> = BTreeMap::new();
    let spread: Vec<f64> = held.iter().map(|v| { let (n, mean) = (v.len().max(1) as f64, v.iter().map(|f| f.rate).sum::<f64>() / v.len().max(1) as f64); (v.iter().map(|f| (f.rate - mean).abs()).sum::<f64>() / n).max(1e-6) }).collect();
    let [home, host] = wanted(st, w, d, &table, &sizes, &earned);
    let mut inward: Vec<Option<[f64; 2]>> = host.iter().enumerate().map(|(h, r)| r.map(|r| { let v: f64 = table[h].iter().sum(); [v, v * r] })).collect();
    let mut out: Vec<Option<[f64; 2]>> = home.iter().enumerate().map(|(o, r)| r.map(|r| { let v: f64 = table.iter().map(|l| l[o]).sum(); [v, v * r] })).collect();
    for (all, h, o) in pairs {
        let mut due = all;
        while let Some((_, n, p, q)) = choose(d, rule, &groups, finance, due, &held[h], &parents[o], &want[h], &above, (due_rate(&inward[h], &out[o]), spread[h])) {
            for left in [&mut inward[h], &mut out[o]].into_iter().flatten() { left[0] -= q; left[1] -= q * held[h][n].rate; }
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

fn earnings(w: &World, d: &GameData) -> Vec<Vec<f64>> {
    let wear = d.extra("market/rules.json").and_then(|v| v["month"]["wear"].as_f64()).expect("month.wear in data/market/rules.json");
    let mut own: Vec<Vec<f64>> = w.countries.iter().map(|c| {
        let fx = c.econ.m.fx.max(1e-12);
        let mut line: Vec<f64> = c.firms.iter().map(|f| if f.bankrupt { 0.0 } else { f.profit_y / fx }).collect();
        for p in &c.econ.plants { if let Some(v) = p.owner.and_then(|f| line.get_mut(f.idx())) { *v -= wear * d.industries[p.industry.i()].capital * c.econ.x.cap_scale * p.capacity * p.utilization * WEEKS_PER_YEAR / fx; } }
        line
    }).collect();
    let first = own.clone();
    for _ in 0..book(d).rules.sweeps {
        let mut new = first.clone();
        for c in &w.countries { for f in c.firms.iter().filter(|f| !f.bankrupt) { for (o, s) in &f.owners { if let EntityRef::Firm(p) = o && *p != f.id { new[p.country().i()][p.idx()] += s * own[c.id.i()][f.id.idx()]; } } } }
        let same = new.iter().flatten().zip(own.iter().flatten()).all(|(a, b)| (a - b).abs() <= 1e-9 * a.abs());
        own = new;
        if same { break; }
    }
    own
}

struct Stake { host: usize, firm: usize, at: usize, owner: usize, worth: f64, rate: f64, first: f64, part: f64 }

fn lean(stakes: &[Stake], of: impl Fn(&Stake) -> usize, want: &[Option<f64>], mean: &[f64], pull: &mut [f64]) {
    let mut sums = vec![[0.0; 3]; want.len()];
    for s in stakes { let (v, x) = (s.part * s.worth, &mut sums[of(s)]); x[0] += v; x[1] += v * s.rate; x[2] += v * (s.rate - mean[s.host * want.len() + s.owner]).powi(2); }
    for ((pull, want), x) in pull.iter_mut().zip(want).zip(&sums) { if let Some(r) = want && x[2] > 0.0 { *pull += 0.5 * (r * x[0] - x[1]) / x[2]; } }
}

pub fn agree(st: &Stat, w: &mut World, d: &GameData) {
    let (rule, n) = (&book(d).rules, w.countries.len());
    let (sizes, earned) = (sizes(w), earnings(w, d));
    let (room, carry) = limits(st, w, d, &sizes);
    let mut table = record(w, d);
    through(&mut table, &room, &carry, rule.sweeps);
    let [out, inward] = wanted(st, w, d, &table, &sizes, &earned);
    let mut stakes: Vec<Stake> = vec![];
    for (c, line) in w.countries.iter().zip(&sizes) {
        for (f, v) in c.firms.iter().zip(line).filter(|(f, v)| !f.bankrupt && **v > 0.0) {
            for (at, o) in f.owners.iter().enumerate() { if let Some(p) = foreign(c.id, o) { stakes.push(Stake { host: c.id.i(), firm: f.id.idx(), at, owner: p.country().i(), worth: *v, rate: earned[c.id.i()][f.id.idx()] / v, first: o.1, part: o.1 }); } }
        }
    }
    let most = |s: &Stake| { let c = &w.countries[s.host]; let f = &c.firms[s.firm]; if f.ownership == Ownership::Listed { rule.listed_most } else { 1.0 - f.owners.iter().filter(|o| foreign(c.id, o).is_none()).map(|o| o.1).sum::<f64>() } };
    let most: Vec<f64> = stakes.iter().map(most).collect();
    let far = (1.0 / rule.stake_least).ln();
    let (mut level, mut host, mut home) = (vec![0.0_f64; n * n], vec![0.0; n], vec![0.0; n]);
    for turn in 0..2 * rule.sweeps {
        let was: Vec<f64> = stakes.iter().map(|s| s.part).collect();
        let (mut held, mut gain) = (vec![0.0; n * n], vec![0.0; n * n]);
        for s in &stakes { let k = s.host * n + s.owner; held[k] += s.part * s.worth; gain[k] += s.part * s.worth * s.rate; }
        let mean: Vec<f64> = held.iter().zip(&gain).map(|(v, g)| g / v.max(1e-12)).collect();
        if turn < rule.sweeps { lean(&stakes, |s| s.host, &inward, &mean, &mut host); lean(&stakes, |s| s.owner, &out, &mean, &mut home); }
        for (k, v) in held.iter().enumerate().filter(|x| *x.1 > 0.0) { level[k] = (level[k] + (table[k / n][k % n].max(1e-12) / v).ln()).clamp(-far, far); }
        let mut whole: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for s in &mut stakes {
            let k = s.host * n + s.owner;
            s.part = (s.first * (level[k] + ((host[s.host] + home[s.owner]) * (s.rate - mean[k])).clamp(-far, far)).exp()).clamp(rule.stake_least, 1.0);
            *whole.entry((s.host, s.firm)).or_default() += s.part;
        }
        for (s, most) in stakes.iter_mut().zip(&most) { s.part *= (most / whole[&(s.host, s.firm)]).min(1.0); }
        if turn >= rule.sweeps && stakes.iter().zip(&was).all(|(s, was)| (s.part - was).abs() <= 1e-6) { break; }
    }
    for s in &stakes { w.countries[s.host].firms[s.firm].owners[s.at].1 = s.part; }
    for c in &mut w.countries {
        let Country { firms, market, .. } = c;
        for f in firms.iter_mut().filter(|f| !f.bankrupt && abroad(f).next().is_some()) { match market.at(f.id.idx()) { Some(n) => shares::sync(f, &mut market.list[n]), None => f.ownership = unlisted(rule, f) } }
    }
}

fn wanted(st: &Stat, w: &World, d: &GameData, table: &[Vec<f64>], sizes: &[Vec<f64>], earned: &[Vec<f64>]) -> [Vec<Option<f64>>; 2] {
    let start = book(d).start(d.start);
    let told = |side: usize| -> Vec<Option<f64>> { w.countries.iter().map(|c| start.returns.get(&c.iso3).map(|r| r[side]).filter(|r| *r > 0.0)).collect() };
    let (out, inward) = (told(0), told(1));
    let (mut game, mut record) = (0.0, 0.0);
    for (c, r) in w.countries.iter().zip(&inward).filter_map(|(c, r)| Some((c, (*r)?))) {
        let h = c.id.i();
        let open = || c.firms.iter().filter(|f| c.alive() && !closed(st, d, f) && f.ownership != Ownership::State).map(|f| (sizes[h][f.id.idx()], earned[h][f.id.idx()]));
        let (worth, all) = (open().map(|x| x.0).sum::<f64>(), table[h].iter().sum::<f64>());
        if worth > 0.0 { game += all * open().map(|x| x.1).sum::<f64>() / worth; record += all * r; }
    }
    let level = if game > 0.0 && record > 0.0 { game / record } else { 1.0 };
    [out, inward].map(|v| v.into_iter().map(|r| r.map(|r| r * level)).collect())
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

fn due_rate(host: &Option<[f64; 2]>, home: &Option<[f64; 2]>) -> Option<f64> {
    let v: Vec<f64> = [host, home].into_iter().flatten().filter(|x| x[0] > 0.0).map(|x| x[1] / x[0]).collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

type Rank = (bool, usize, bool, f64, f64);
#[allow(clippy::too_many_arguments)]
fn choose(d: &GameData, rule: &Rules, groups: &[Option<usize>], finance: usize, due: f64, held: &[Held], parents: &[Parent], want: &[f64], above: &BTreeMap<FirmId, Vec<FirmId>>, (rate, spread): (Option<f64>, f64)) -> Option<(Rank, usize, usize, f64)> {
    let mut best: Option<(Rank, usize, usize, f64)> = None;
    for (n, f) in held.iter().enumerate() {
        let most = due.min(f.open * f.size);
        if f.size <= 0.0 || most < rule.stake_least * f.size { continue; }
        let owner = parents.iter().enumerate().filter(|(_, p)| p.left >= rule.stake_least * f.size && !owned(above, p.id, f.id)).filter_map(|(k, p)| Some((near(d, groups, finance, f.industry, p.industry)?, k, p))).min_by(|a, b| a.0.cmp(&b.0).then(b.2.left.total_cmp(&a.2.left)).then(a.1.cmp(&b.1)));
        let Some((tier, k, p)) = owner else { continue };
        let q = most.min(p.left);
        let wish = groups[f.industry].map_or(0.0, |g| want[g].clamp(0.0, q));
        let fit = rate.map_or(1.0, |r| (-(f.rate - r).abs() / spread).exp());
        let rank = (q / f.size <= rule.control, tier, rate.is_none() && f.listed, -wish * fit, -q * fit);
        let better = best.as_ref().is_none_or(|b| rank.0.cmp(&b.0.0).then(rank.1.cmp(&b.0.1)).then(rank.2.cmp(&b.0.2)).then(rank.3.total_cmp(&b.0.3)).then(rank.4.total_cmp(&b.0.4)).is_lt());
        if better { best = Some((rank, n, k, q)); }
    }
    best
}
