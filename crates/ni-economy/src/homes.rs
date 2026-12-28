use crate::{housing, stat::*};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Vacancy { pub natural: [f64; 2], pub floor: [f64; 2], pub tax: f64, pub pace: f64, pub tax_cut: f64, pub tax_floor: f64, pub shares: [f64; 10] }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Form { pub young: f64, pub older: f64, pub idle: f64, pub bound: f64, pub smaller: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Rent { pub people: f64, pub ask: f64, pub bound: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Street { pub base: f64, pub doubled: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Build { pub land: f64, pub low: f64, pub high: f64, pub learn: f64, pub bound: [f64; 2], pub public: f64, pub damage: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Price { pub stock: f64, pub real: f64, pub credit: f64, pub hope: f64, pub hope_low: f64, pub hope_high: f64, pub jobs: f64, pub distress: f64, pub pace: f64, pub bound: f64, pub carry: f64, pub down: f64, pub down_distress: f64, pub down_jobs: f64, pub least: f64, pub most: f64, pub belief: f64, pub belief_low: f64, pub belief_high: f64, pub real_low: f64, pub real_high: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Loan { pub months: f64, pub down: f64, pub down_usual: f64, pub guarantee: f64, pub limit: f64, pub gate: f64, pub real: f64, pub mood: f64, pub hope: f64, pub hope_bound: f64, pub most: f64, pub refinance_at: f64, pub refinance: f64, pub under: f64, pub jobs: f64, pub due: f64, pub under_k: f64, pub fail_most: f64, pub loss: f64, pub loss_under: f64, pub shared: f64, pub memory: f64, pub swap: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Freeze { pub supply: f64, pub sold: f64, pub stay: f64, pub repair: f64, pub dodge: f64, pub least: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Mood { pub wealth: f64, pub loss: f64, pub gain: f64, pub memory: f64, pub press: [f64; 2], pub pull: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Births { pub owner: f64, pub tenant: f64, pub memory: f64, pub bound: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sides { pub buyers: [f64; 10], pub sellers: [f64; 10], pub line: f64, pub own: [f64; 2] }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Book { pub delay: usize, pub vacancy: Vacancy, pub form: Form, pub rent: Rent, pub crowd: f64, pub street: Street, pub build: Build, pub price: Price, pub loan: Loan, pub freeze: Freeze, pub mood: Mood, pub births: Births, pub groups: Sides, #[serde(skip)] pub table: Value }

impl Book {
    pub fn load(d: &GameData) -> Self {
        let mut b: Book = d.extra("economy/homes.json").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        b.table = d.extra("economy/housing.json").unwrap_or(Value::Null);
        b
    }
    pub fn pick(&self, k: &str, iso: &str) -> f64 { [&self.table[k][iso], &self.table["hand"][k][iso], &self.table["default"][k]].iter().find_map(|v| v.as_f64()).unwrap_or(0.0) }
    fn fit(&self, k: &str) -> f64 { self.table["fit"][k].as_f64().unwrap_or(0.0) }
    fn size(&self, iso: &str, start: i32) -> (f64, f64) {
        let years: Vec<f64> = self.table["starts"].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).collect();
        let sizes: Vec<f64> = self.table["size"][iso].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).collect();
        if sizes.is_empty() || sizes.len() != years.len() { return (2.6, 0.0); }
        let k = years.iter().rposition(|y| *y <= f64::from(start)).unwrap_or(0);
        let (a, b) = if k + 1 < years.len() { (k, k + 1) } else { (k.saturating_sub(1), k) };
        (sizes[k], ((sizes[b] / sizes[a]).ln() / (years[b] - years[a]).max(1.0)).clamp(-0.02, 0.0))
    }
    pub fn normal(&self, x: &Homes) -> f64 { self.vacancy.natural[0] * (1.0 - x.owners) + self.vacancy.natural[1] * x.owners }
    pub fn floor(&self, x: &Homes) -> f64 { self.vacancy.floor[0] * (1.0 - x.owners) + self.vacancy.floor[1] * x.owners }
}

fn housed(r: &Region) -> f64 { r.pop.housed_share() / (1.0 - r.pop.slum0).max(0.05) }
fn people(r: &Region) -> f64 { (r.pop.total() * housed(r)).max(1e-6) }
fn heads(r: &Region) -> (f64, f64) { let all = |a: usize, b: usize| r.pop.ages[a..b].iter().flatten().sum::<f64>() * housed(r); (all(4, 7), all(7, AGE_BANDS)) }
fn seek(h: &Home, (young, old): (f64, f64), apart: f64, less: f64) -> f64 { h.head * ((1.0 - apart) * young + (1.0 - less) * old) }

pub fn settle(st: &Stat, d: &GameData, c: &mut Country) {
    let b = &st.homes;
    let (size, shrink) = b.size(&c.iso3, d.start);
    let def = &d.countries[c.id.i()];
    let more = def.ind("net_migration") / def.ind("population").max(1.0);
    let x = &mut c.econ.x.homes;
    x.owners = b.pick("owners", &c.iso3);
    x.social = b.pick("social", &c.iso3).min(1.0 - x.owners);
    x.elastic = b.pick("elastic", &c.iso3);
    x.lease = 1.0 - (1.0 - b.pick("moved", &c.iso3)).max(0.01).powf(0.2);
    x.share = b.fit("rent");
    x.upkeep = b.fit("upkeep");
    x.cpi0 = c.econ.m.cpi;
    x.free = c.econ.price[st.id.housing];
    let (normal, empty, apart) = (b.normal(x), b.pick("empty", &c.iso3), b.pick("parents", &c.iso3));
    let crowded = b.pick("crowded", &c.iso3);
    let social = x.social;
    for r in &mut c.regions {
        let people = people(r);
        let (young, old) = heads(r);
        let entering = r.pop.aged(15, 20) / 5.0 * (1.0 - apart) + r.pop.aged(30, 35) / 5.0 * apart;
        let h = &mut r.econ.home;
        let lived = people / size;
        h.size0 = size;
        h.people = size;
        h.head = lived / ((1.0 - apart) * young + old).max(1e-9);
        (h.wanted, h.seekers, h.lived) = (lived, lived, lived);
        (h.apart, h.apart0) = (apart, apart);
        h.usual = normal;
        h.vacant = normal;
        h.away = (1.0 - (1.0 - empty) / (1.0 - normal)).max(0.0);
        h.away0 = h.away;
        let grown = lived / ((1.0 - h.away) * (1.0 - normal));
        if h.count > 0.0 { h.base *= h.count / grown; }
        h.count = grown;
        let aged = h.head * (entering / lived - def.ind("death_rate") * size) + more;
        h.shrink = (shrink + aged - def.ind("birth_rate") + def.ind("death_rate") - more).min(0.0);
        h.growth = (aged - h.shrink).clamp(b.build.bound[0], b.build.bound[1]);
        (h.crowded, h.crowded0) = (crowded, crowded);
        h.street = b.street.base;
        h.repair = 1.0;
        h.rent = 1.0;
        h.rent_ref = 1.0;
        h.price_ref = 1.0;
        h.ease = 0.0;
        h.social = social;
    }
}

pub fn need(b: &Book, h: &Home) -> f64 { b.table["fit"]["wear"].as_f64().unwrap_or(0.0) + h.growth.max(0.0) }
pub fn wear(b: &Book, h: &Home) -> f64 { b.table["fit"]["wear"].as_f64().unwrap_or(0.0) / h.repair.clamp(0.3, 1.0) }

pub fn month(st: &Stat, c: &mut Country, tax: f64) {
    let b = &st.homes;
    let capped = c.econ.x.capped.get(st.id.housing) == Some(&true);
    let m = &c.econ.m;
    let x = &mut c.econ.x;
    let now = c.econ.price[st.id.housing];
    if !capped || x.homes.free <= 0.0 { x.homes.free = now; }
    let gap = if capped { (x.homes.free / now.max(1e-12)).max(1.0).ln() } else { 0.0 };
    let gap = if gap > b.freeze.least { gap } else { 0.0 };
    let level = m.cpi / x.homes.cpi0.max(1e-12);
    let base = x.price0[st.id.housing] * x.homes.cpi0;
    let worse = m.unemployment - x.homes.calm;
    let (normal, floor, tenants, lease) = (b.normal(&x.homes), b.floor(&x.homes), x.homes.tenants(), x.homes.lease);
    let (mut all, mut lifted) = (0.0, 0.0);
    for r in &mut c.regions {
        if r.occupied_by.is_some() { continue; }
        let (people, all_people) = (people(r), r.pop.total().max(1e-6));
        let ages = heads(r);
        let e = &mut r.econ;
        let h = &mut e.home;
        let earned = e.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / all_people / h.income0.max(1e-12) / level.max(1e-12);
        h.rent = e.price[st.id.housing] / (base * level).max(1e-12);
        let dear = (h.rent.max(0.05) / earned.max(0.05)).ln().clamp(-b.form.bound, b.form.bound);
        h.ease += (dear - h.ease) * b.rent.ask;
        h.head *= (-h.shrink / 12.0).exp();
        h.shrink *= b.form.smaller.powf(1.0 / 12.0);
        h.apart = (h.apart0 + b.form.young * h.ease + b.form.idle * worse).clamp(0.02, 0.98);
        let was = h.wanted;
        h.wanted = seek(h, ages, h.apart0, 0.0);
        h.seekers = seek(h, ages, h.apart, b.form.older * h.ease);
        let pace = 12.0 * (h.wanted / was.max(1e-9)).ln();
        h.growth += (pace.clamp(b.build.bound[0], b.build.bound[1]) - h.growth) / b.build.learn;
        let back = (h.away0 * (-b.vacancy.tax * tax).exp() - h.away) * b.vacancy.pace;
        h.away += back;
        h.forced = 12.0 * (-back).max(0.0);
        let let_out = tenants * h.count * (1.0 - h.away);
        h.gap = gap;
        h.locked = 1.0 - (-b.freeze.stay * gap).exp();
        let turn = lease * (1.0 - h.locked) / 12.0;
        let leave = 1.0 - (-b.freeze.supply * gap).exp();
        h.held += (let_out * leave - h.held) * turn;
        h.sold = b.freeze.sold * h.held;
        h.repair += (1.0 - (tenants * (1.0 - (-gap).exp())) - h.repair) * b.freeze.repair / 12.0;
        h.black += ((if gap > 0.0 { b.freeze.dodge } else { 0.0 }) - h.black) * turn;
        let stock = (h.count * (1.0 - h.away) - h.held + h.sold).max(1e-9);
        h.lived = h.seekers.min(stock * (1.0 - floor));
        h.vacant = 1.0 - h.lived / stock;
        h.people = people / h.lived.max(1e-9);
        h.doubled = 1.0 - h.lived / h.seekers.max(1e-9);
        h.crowded = (h.crowded0 * (people / h.lived.max(1e-9) / h.size0).max(0.1).powf(b.crowd)).clamp(0.0, 0.98);
        h.street = b.street.base + b.street.doubled * h.doubled;
        let movers = tenants * h.lived * lease;
        h.queue = h.doubled * h.seekers + movers * h.locked;
        h.wait = if gap > 0.0 || h.doubled > 0.0 { 12.0 * h.queue / (movers * (1.0 - h.locked)).max(1e-9) } else { 0.0 };
        let short = (h.wanted / (stock * (1.0 - normal))).max(1e-3).ln() / b.rent.people.max(1e-3);
        h.ask += (short.clamp(-b.rent.bound, b.rent.bound) - h.ask) * b.rent.ask;
        h.scarce += (h.ask - h.scarce) * lease / 12.0;
        if gap <= 0.0 { h.shown = h.scarce; }
        h.rent_ref += (h.rent - h.rent_ref) / b.mood.memory;
        h.price_ref += (h.price / (earned * level).max(1e-9) - h.price_ref) / b.births.memory;
        speak(b, &x.homes, h, &r.groups, tenants, earned * level, people);
        all += h.lived;
        lifted += h.lived * h.scarce.exp();
    }
    if all > 0.0 { x.homes.scarce = (lifted / all).ln(); }
}

fn speak(b: &Book, x: &Homes, h: &mut Home, groups: &[Group], tenants: f64, earned: f64, people: f64) {
    let income = earned * h.income0 * people * 12.0;
    let m = &b.mood;
    let felt = |v: f64| if v < 0.0 { m.loss * v } else { m.gain * v };
    let dear = (h.rent.max(0.05) / h.rent_ref.max(0.05)).ln();
    let risen = (h.price / earned.max(1e-9) / h.price_ref.max(0.05)).max(0.05).ln().clamp(-b.births.bound * 2.0, b.births.bound * 2.0);
    let without = h.doubled + tenants * x.lease * h.locked;
    let wealth = m.wealth * h.count * h.price * h.base / income.max(1e-9) * risen;
    h.feel = [felt(-x.share * (1.0 - tenants) * dear) - m.gain * x.share * (1.0 - h.repair) - m.loss * x.share * without, felt(x.share * tenants * dear + wealth) - m.loss * x.share * h.doubled];
    let (all, sum) = groups.iter().fold((0.0, 0.0), |v, g| (v.0 + g.size, v.1 + g.size * g.income));
    let line = b.groups.line * sum / f64::max(all, 1e-9);
    h.owner = std::array::from_fn(|k| (x.owners * b.groups.own[usize::from(groups.get(k).is_none_or(|g| g.income >= line))]).clamp(0.0, 0.98));
    let own = x.owners * (1.0 - h.apart);
    h.births = ((b.births.owner * own + b.births.tenant * (1.0 - own)) * risen).clamp(-b.births.bound, b.births.bound).exp() * (1.0 - h.doubled);
    h.pressing = m.press[0] + m.press[1] * (tenants * x.share * h.ease.exp() + x.share * h.crowded + without);
    h.appeal = -m.pull * x.share * h.ease - h.doubled;
    h.stuck = tenants * h.locked;
}

pub fn under_the_table(st: &Stat, c: &mut Country) -> f64 {
    let b = &st.homes;
    let (tenants, share) = (c.econ.x.homes.tenants(), c.econ.x.homes.share);
    let Country { regions, econ, .. } = c;
    let mut sum = 0.0;
    for r in regions.iter_mut() {
        let h = &mut r.econ.home;
        h.side = 0.0;
        if h.gap <= 0.0 || h.black <= 0.0 || r.occupied_by.is_some() { continue; }
        let more = share * tenants * h.black * h.gap.exp_m1();
        let mut pot = [0.0; 10];
        for (v, i) in pot.iter_mut().zip(&r.econ.steady) { *v = more * i.max(0.0); }
        let sizes: Vec<f64> = r.groups.iter().map(|g| g.size).collect();
        let all: f64 = sizes.iter().zip(&b.groups.sellers).map(|(n, k)| n * k).sum::<f64>().max(1e-12);
        for (k, v) in pot.iter().enumerate() {
            for (s, n) in sizes.iter().enumerate() {
                if s == k { continue; }
                let q = econ.ledger.pay(r.groups[k].acc, r.groups[s].acc, v * n * b.groups.sellers[s] / all, Flow::Fee);
                r.econ.other_income[k] -= q;
                r.econ.other_income[s] += q;
                h.side += q;
            }
        }
        sum += h.side;
    }
    sum
}

pub fn cost(st: &Stat, c: &Country, r: &Region) -> f64 { (st.homes.build.public * r.econ.home.base * c.econ.price[st.id.construction] / c.econ.x.homes.cost0.max(1e-9)).max(1e-9) }

pub fn commission(st: &Stat, c: &mut Country, money: f64, region: Option<usize>) -> f64 {
    let weight: Vec<f64> = c.regions.iter().enumerate().map(|(n, r)| if r.occupied_by.is_some() || region.is_some_and(|k| k != n) { 0.0 } else { r.pop.total() * (0.2 + r.econ.home.doubled + r.econ.home.ask.max(0.0)) }).collect();
    let sum: f64 = weight.iter().sum();
    if sum <= 0.0 || money <= 0.0 { return 0.0; }
    let homes: Vec<f64> = c.regions.iter().zip(&weight).map(|(r, k)| money * k / sum / cost(st, c, r)).collect();
    for (r, n) in c.regions.iter_mut().zip(&homes) { r.econ.home.order += n; }
    homes.iter().sum()
}

pub fn pull(st: &Stat, x: &EconX, h: &Home, dear: f64) -> f64 {
    let b = &st.homes.build;
    (x.homes.elastic * (dear - h.ground - x.homes.tenants() * h.gap)).clamp(b.low, b.high).exp()
}
pub fn owns(b: &Book, r: &Region, k: usize) -> f64 {
    let all: f64 = r.groups.iter().zip(&b.groups.sellers).map(|(g, s)| g.size * s).sum::<f64>().max(1e-12);
    r.groups[k].size * b.groups.sellers[k] / all
}
pub fn strain(c: &Country) -> f64 { let (a, n) = c.regions.iter().filter(|r| r.econ.home.known()).fold((0.0, 0.0), |v, r| (v.0 + r.econ.home.doubled * r.econ.home.seekers, v.1 + r.econ.home.seekers)); a / f64::max(n, 1e-9) }
pub fn worth(c: &Country) -> f64 { c.regions.iter().map(housing::worth).sum() }
