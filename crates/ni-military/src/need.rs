use crate::{arsenal, book::*, raise};
use ni_core::{prelude::*, rayon::prelude::*};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const CLASSES: [&str; 18] = ["pay", "reserves", "civilians", "pensions", "care", "kit", "support", "signals", "fuel", "upkeep", "ammunition", "missiles", "replacement", "losses", "programmes", "estate", "research", "warheads"];
pub const LASTING: [&str; 6] = ["replacement", "losses", "programmes", "estate", "research", "warheads"];
pub type Bill = [f64; 18];
type ByState<T> = BTreeMap<String, T>;
fn of<T: Copy + Default>(m: &ByState<T>, iso: &str) -> T { m.get(iso).or_else(|| m.get("_")).copied().unwrap_or_default() }
const LITRE: f64 = 0.00084;

#[derive(Clone, Debug, Deserialize)]
pub struct People {
    pub soldier: ByState<f64>, pub drafted: ByState<f64>, pub conscript: f64, pub wartime: ByState<f64>, pub front: ByState<f64>, pub bounty: ByState<f64>,
    pub grave: ByState<[f64; 2]>, pub maimed: ByState<f64>, pub spread: f64, pub dead: f64, pub disabled: f64, pub hospital: f64,
    pub reserves: ByState<f64>, pub civilians: ByState<f64>, pub pensions: ByState<f64>, pub support: ByState<f64>, pub signals: f64, pub duty: f64, pub norm: Norm,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Norm { pub least: f64, pub pace: f64, pub leave: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Ranks { pub active: BTreeMap<String, f64>, pub service: BTreeMap<String, u8>, pub labour: BTreeMap<String, ByState<f64>> }
#[derive(Clone, Debug, Deserialize)]
pub struct Land { pub upkeep: f64, pub goods: BTreeMap<String, f64>, pub litres: Gear, pub peace: Gear, pub war: Gear, pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Sky { pub upkeep: [f64; 8], pub goods: BTreeMap<String, f64>, pub tonnes: [f64; 8], pub peace: [f64; 8], pub war: [f64; 8], pub life: [f64; 8], pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Sail { pub upkeep: Hulls, pub goods: BTreeMap<String, f64>, pub tonnes: Hulls, pub peace: f64, pub war: f64, pub life: Hulls }
#[derive(Clone, Debug, Deserialize)]
pub struct Rounds { pub month: f64, pub drill: f64, pub price: f64, pub reserve: f64, pub hold: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Shelf { pub life: f64, pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Warheads { pub cost: ByState<f64>, pub goods: BTreeMap<String, f64> }
#[derive(Clone, Debug, Deserialize)]
pub struct Worn { pub ages: f64, pub shop: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Level { pub least: f64, pub most: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Drill { pub full: f64, pub least: f64, pub most: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Sight { pub years: f64, #[serde(rename = "yield")] pub least: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Rates { pub people: People, pub kit: BTreeMap<String, f64>, pub land: Land, pub air: Sky, pub sea: Sail, pub rounds: Rounds, pub stores: Shelf, pub estate: ByState<f64>, pub research: ByState<f64>, pub warheads: Warheads, pub wear: Worn, pub level: Level, pub drill: Drill, pub stake: Sight }

#[derive(Clone, Debug, Default)]
pub struct Need { pub bill: Bill, pub goods: Vec<f64>, pub lasting: Vec<f64>, pub wearing: Vec<f64>, pub cash: f64, pub fuel: [f64; 3], pub rounds: f64 }
impl Need { pub fn total(&self) -> f64 { self.bill.iter().sum() } }

fn place(k: &str) -> usize { CLASSES.iter().position(|x| *x == k).unwrap_or(0) }

struct Desk<'a> { d: &'a GameData, price: &'a [f64], fx: f64, need: Need }
impl Desk<'_> {
    fn buy(&mut self, k: &str, g: usize, units: f64) {
        if units <= 0.0 || !units.is_finite() { return; }
        self.need.goods[g] += units;
        if LASTING.contains(&k) { self.need.lasting[g] += units; }
        self.need.bill[place(k)] += units * self.price[g] / self.fx;
    }
    fn split(&mut self, k: &str, list: &BTreeMap<String, f64>, units: f64) { for (g, s) in list { let g = self.d.good(g).i(); self.buy(k, g, units * s); } }
    fn hire(&mut self, k: &str, good: &str, local: f64) { let g = self.d.good(good).i(); let p = self.price[g].max(1e-9); self.buy(k, g, local / p); }
    fn pay(&mut self, k: &str, local: f64) { if local > 0.0 && local.is_finite() { self.need.cash += local; self.need.bill[place(k)] += local / self.fx; } }
}

pub fn conscripts(c: &Country, d: &GameData, b: &Book) -> f64 {
    let p = c.policies[d.policy("conscription").i()];
    let part = |p: f64| 0.8 * p / (0.92 + 0.8 * p);
    let was = part(c.forces.draft);
    let known = b.rates.people.drafted.get(&c.iso3).copied().or_else(|| b.ranks.service.get(&c.iso3).map(|x| *x as f64 * b.rates.people.duty));
    match known { Some(k) if k > 0.0 && was > 0.0 => (k * part(p) / was).min(0.9), Some(k) if k <= 0.0 => (part(p) - was).max(0.0), _ => part(p) }
}
pub fn active(c: &Country, b: &Book) -> f64 { b.ranks.active.get(&c.iso3).copied().unwrap_or(1.0) }
fn income(c: &Country, d: &GameData, b: &Book) -> f64 {
    let labour = b.ranks.labour.get(&d.start.to_string()).map(|t| of(t, &c.iso3)).unwrap_or_else(|| panic!("no labour shares for {} in data/military/people.json", d.start));
    let jobs = c.econ.x.labor_force * (1.0 - c.econ.m.unemployment);
    if jobs > 0.0 && c.econ.m.wage > 0.0 { labour * c.econ.m.gdp * 1000.0 / 12.0 / jobs / c.econ.m.wage } else { 1.0 }
}
pub fn ppp(c: &Country, d: &GameData, b: &Book) -> f64 { let q = &d.countries[c.id.i()]; (q.ind("gdp_pc_ppp") * q.ind("population") / (q.ind("gdp_musd") * 1e6)).clamp(b.rates.level.least, b.rates.level.most) }

pub fn reckon(c: &Country, d: &GameData, b: &Book, now: Date, war: bool) -> Need {
    let (f, r) = (&c.forces, &b.rates);
    let mut t = Desk { d, price: &c.econ.price, fx: c.econ.m.fx.max(1e-9), need: Need { goods: vec![0.0; d.goods.len()], lasting: vec![0.0; d.goods.len()], ..Default::default() } };
    let men = c.military.personnel;
    if men <= 0.0 || c.econ.price.len() != d.goods.len() { return t.need; }
    let wage = c.econ.m.wage.max(0.0) / 1e6;
    let local = ppp(c, d, b);
    let (iso, p) = (&c.iso3, &r.people);
    let ours = active(c, b);
    let paid = wage * if f.rate > 0.0 { f.rate } else { income(c, d, b) } * if f.salary > 0.0 { f.salary } else { 1.0 };
    let top = ceiling(c, d) * t.fx;
    let men = men * ours;
    let calm = men.min(c.military.regular.max(1.0) * ours);
    let front = of(&p.front, iso);
    let base = if war { p.wartime.get(iso).map(|k| k * wage) } else { None }.unwrap_or(of(&p.soldier, iso) * paid);
    let raw = if war && p.wartime.contains_key(iso) { 0.0 } else { calm * conscripts(c, d, b) };
    let line: f64 = f.units.iter().filter(|u| u.duty == Duty::Front).map(|u| u.men).sum();
    let hired = base * (men - raw);
    let staff = paid * of(&p.soldier, iso) * calm * (1.0 - conscripts(c, d, b));
    let force = staff + wage * (calm * conscripts(c, d, b)).min(calm) * p.conscript;
    t.pay("pay", hired + wage * raw * p.conscript + line * (front * wage - base).max(0.0));
    t.pay("pay", wage * if war { of(&p.bounty, iso) * f.called } else { 0.0 });
    t.pay("reserves", staff * of(&p.reserves, iso));
    let share = |m: &ByState<f64>| of(m, iso) * force;
    t.pay("civilians", share(&p.civilians));
    t.pay("pensions", share(&p.pensions));
    let (dead, maimed) = match f.mourned[..] { [a, b] => ((f.dead - a).max(0.0), (f.disabled - b).max(0.0)), _ => (0.0, 0.0) };
    t.pay("care", wage * (dead * of(&p.grave, iso)[0] + maimed * of(&p.maimed, iso)) + wage * f.owed / p.spread);
    t.pay("care", wage * (f.dead * p.dead + f.disabled * p.disabled));
    t.hire("care", "healthcare", wage * f.wounded * p.hospital);
    for (g, v) in &r.kit { let g = d.good(g).i(); t.buy("kit", g, men * v / 12e6 / local); }
    t.hire("support", "business_services", of(&p.support, iso) * top);
    t.hire("signals", "telecom_equipment", force * p.signals);
    let year = now.year() as f64;
    let fresh = |era: f64| (age(era) / age(year)).min(1.0);
    let pace = |wear: f64, made: f64| wear.min(1.0 / (12.0 * r.wear.ages * (year - made).max(1.0)));
    let drill = (c.military.training / r.drill.full).clamp(r.drill.least, r.drill.most);
    let motor = d.good("motor_fuels").i();
    let jet = d.good("aviation_fuel").i();

    let size: f64 = f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0;
    let mut burnt = [0.0; 3];
    let mut due = vec![0.0; d.goods.len()];
    for i in 0..8 {
        let g = &b.gear[i];
        let mut worn = 0.0;
        for u in &f.units {
            let k = match u.duty { Duty::Front | Duty::Moving => r.land.war[i], _ => r.land.peace[i] / 12.0 * drill };
            burnt[0] += u.gear[i] * k * r.land.litres[i] * LITRE;
            worn += u.gear[i] * if r.land.peace[i] > 0.0 { k * 12.0 / r.land.peace[i] } else { 1.0 };
        }
        if i != 5 {
            let q = worn * g.price * r.land.upkeep / 12.0 / local;
            t.split("upkeep", &r.land.goods, q);
        }
        let (have, need): (f64, f64) = f.units.iter().fold((f.stock[i] + r.wear.shop * f.shop[i], 0.0), |a, u| (a.0 + u.gear[i], a.1 + u.need[i]));
        let made = f.units.iter().map(|u| u.gear[i] * u.year[i] as f64).sum::<f64>() / f.units.iter().map(|u| u.gear[i]).sum::<f64>().max(1e-9);
        let new = fresh(raise::era(c, i));
        due[b.goods[i]] += have * pace(g.wear, made) * g.price * new;
        let level = f.level.get(i).copied().unwrap_or(0.0);
        t.buy("losses", b.goods[i], (need * level - have).max(0.0) / r.land.lead * g.price * new);
    }
    let fuel_land = burnt[0];

    for x in &f.wings {
        let i = x.craft.i();
        let busy = x.war.is_some() && x.task != Sortie::Rest;
        let calm = r.air.peace[i] / 12.0 * drill;
        let hours = if busy { r.air.war[i] * x.ready + calm * (1.0 - x.ready) } else { calm };
        burnt[1] += x.planes * hours * r.air.tonnes[i];
        let usual = r.air.peace[i] / 12.0;
        let dear = r.air.upkeep[i] / 12.0 * hours / usual - hours * r.air.tonnes[i] / d.goods[jet].tonnes;
        t.split("upkeep", &r.air.goods, x.planes * dear.max(0.0) / local);
        let good = if x.craft == Craft::Drone { b.kit.drones } else { d.good("aircraft").i() };
        let price = b.kit.roles[i].price * fresh(arsenal::era(c, x.craft));
        due[good] += x.planes * pace(1.0 / r.air.life[i] / 12.0, x.year) * price;
        t.buy("losses", good, (x.full - x.planes).max(0.0) / r.air.lead * price);
    }
    let yard = d.good("warships").i();
    for x in &f.fleets {
        let at = if x.sea.is_some() { r.sea.war } else { r.sea.peace * drill };
        for i in 0..6 {
            let use_ = at / r.sea.peace;
            let oil = r.sea.tonnes[i] / 12.0 * use_;
            burnt[2] += x.ships[i] * oil;
            t.split("upkeep", &r.sea.goods, x.ships[i] * (r.sea.upkeep[i] / 12.0 * use_ - oil / d.goods[motor].tonnes).max(0.0) / local);
            let s = &b.kit.ships[i];
            let price = s.price * fresh(c.tech.year("naval"));
            due[yard] += x.ships[i] * pace(1.0 / r.sea.life[i] / 12.0, x.year) * price;
            t.buy("losses", yard, (x.full[i] - x.ships[i]).max(0.0) / s.build as f64 * price);
        }
    }
    t.buy("fuel", motor, (fuel_land + burnt[2]) / d.goods[motor].tonnes);
    t.buy("fuel", jet, burnt[1] / d.goods[jet].tonnes);

    let price = r.rounds.price / local;
    let fired = f.ammo_used * r.rounds.month;
    let drilled = size * r.rounds.drill / 12.0 * drill;
    let hold = (f.reserve * f.plan.as_ref().map_or(1.0, |p| p.size())).max(r.rounds.hold * f.ammo_used);
    let gap = (hold - f.ammo).max(0.0) * r.rounds.month / r.rounds.reserve;
    let rounds = if f.ammo_used > 0.0 { fired + gap } else { drilled + gap };
    t.buy("ammunition", b.shells, rounds * price);
    let aim = arsenal::aim(b, c);
    for i in 0..5 {
        let s = &b.kit.stores[i];
        let n = f.used[i] + f.stores[i] / r.stores.life / 12.0 + (aim[i] - f.stores[i]).max(0.0) / r.stores.lead;
        t.buy("missiles", if i == 2 { b.kit.drones } else { b.missiles }, n * s.price);
    }
    for o in c.econ.x.arms.orders.iter().filter(|o| o.state == OrderState::Open) { t.buy("programmes", o.good.i(), o.rate * o.unit); }
    for (g, n) in due.iter().enumerate() { let bought: f64 = c.econ.x.arms.orders.iter().filter(|o| o.state == OrderState::Open && o.good.i() == g).map(|o| o.rate * o.unit).sum(); t.buy("replacement", g, n - bought); }
    t.need.wearing = due;
    t.hire("estate", "construction", of(&r.estate, iso) * top);
    if let Some(k) = r.research.get(iso) { t.hire("research", "research", k * c.econ.m.gdp / 12.0); }
    for (g, s) in &r.warheads.goods { t.buy("warheads", d.good(g).i(), c.military.nukes as f64 * of(&r.warheads.cost, iso) / 12.0 * s); }
    t.need.fuel = burnt;
    t.need.rounds = rounds;
    t.need
}

pub fn ceiling(c: &Country, d: &GameData) -> f64 { c.econ.m.gdp / c.econ.m.fx.max(1e-9) * c.policies[d.policy("spend_military").i()] / 12.0 }
fn usd(c: &Country) -> f64 { c.econ.m.gdp / c.econ.m.fx.max(1e-9) }

#[derive(Clone, Debug, Default)]
pub struct Stake { pub lose: f64, pub win: f64, pub against: f64, pub beside: f64, pub worth: f64 }

fn part(w: &World, r: RegionId) -> f64 {
    let (o, _) = w.region_loc[r.i()];
    let c = w.country(o);
    let all: f64 = c.regions.iter().map(|x| x.econ.gdp_y).sum::<f64>().max(1e-9);
    usd(c) * w.region(r).econ.gdp_y / all
}
fn effort(w: &World, d: &GameData, c: CountryId) -> f64 {
    let co = w.country(c);
    let n = fights(w, c).count().max(1) as f64;
    12.0 * if co.forces.paid > 0.0 { co.forces.paid } else { ceiling(co, d) } / n
}
pub fn horizon(c: &Country, b: &Book) -> f64 { let s = &b.rates.stake; (1.0 / (c.econ.m.bond_yield - c.econ.x.expected).max(s.least)).min(s.years) }

pub fn stakes(w: &World, d: &GameData, b: &Book, me: CountryId) -> Vec<(u32, Stake)> {
    fights(w, me).map(|(i, x)| {
        let s = side_of(x, me).unwrap_or(0);
        let (ours, foes) = (members(x, s), members(x, 1 - s));
        let owner = |r: RegionId| w.region_loc[r.i()].0;
        let edge = beside(w, foes);
        let (mut lose, mut win) = (0.0, 0.0);
        for c in &w.countries {
            for r in &c.regions {
                let held = holder(w, r.id);
                if c.id == me && (foes.contains(&held) || x.targets.contains(&r.id) || edge.contains(&r.id)) { lose += part(w, r.id); }
                if foes.contains(&c.id) && (held == me || (ours[0] == me && owner(r.id) != me && x.targets.contains(&r.id))) { win += part(w, r.id); }
            }
        }
        let sum = |v: &mut dyn Iterator<Item = &CountryId>| v.fold(0.0, |a, q| a + effort(w, d, *q));
        let against = sum(&mut foes.iter());
        let beside = sum(&mut ours.iter().filter(|q| **q != me));
        (i as u32, Stake { lose, win, against, beside, worth: (lose + win) * horizon(w.country(me), b) })
    }).collect()
}
fn beside(w: &World, foes: &[CountryId]) -> BTreeSet<RegionId> {
    let n = w.network.regions;
    w.network.edges.iter().filter(|e| matches!(e.mode, Mode::Road | Mode::Rail) && e.a < n && e.b < n).flat_map(|e| [(e.a, e.b), (e.b, e.a)])
        .map(|(a, b)| (RegionId(a), RegionId(b))).filter(|(_, b)| foes.contains(&holder(w, *b))).map(|x| x.0).collect()
}
pub fn useful(s: &Stake) -> f64 { ((s.worth * s.against).max(0.0).sqrt() - s.against - s.beside).max(0.0) }

pub fn purse(c: &Country) -> f64 {
    let owed: f64 = c.econ.x.budget.spending.iter().filter(|i| i.key.starts_with("bond_interest")).map(|i| i.month).sum();
    ((c.econ.m.revenue / 12.0 - owed) / c.econ.m.fx.max(1e-9)).max(0.0) * crate::upkeep::level(c.econ.x.funding)
}

fn with(c: &Country, salary: f64) -> Country { let mut c = c.clone(); c.forces.salary = salary; c }
pub fn afforded(c: &Country, d: &GameData, b: &Book, now: Date) -> f64 {
    let least = b.rates.people.norm.least;
    let ask = |k: f64| reckon(&with(c, k), d, b, now, false).total();
    let (full, low) = (ask(1.0), ask(least));
    if full <= ceiling(c, d) || full <= low { 1.0 } else { (least + (1.0 - least) * (ceiling(c, d) - low) / (full - low)).clamp(least, 1.0) }
}
fn salary(c: &Country, d: &GameData, b: &Book, now: Date, war: bool) -> f64 {
    let had = c.forces.salary;
    if had >= 1.0 || war { return if had > 0.0 { had } else { 1.0 }; }
    let can = afforded(c, d, b, now);
    if had <= 0.0 { can } else { had + (can - had).max(0.0) / b.rates.people.norm.pace }
}

pub fn month(w: &mut World, d: &GameData, b: &Book) {
    let draft = d.policy("conscription").i();
    for c in &mut w.countries { begin(c, draft); if c.forces.rate <= 0.0 { c.forces.rate = income(c, d, b); } }
    let ids: Vec<CountryId> = w.country_ids().collect();
    let v: Vec<(Need, f64, f64, f64, f64, f64)> = ids.par_iter().map(|c| {
        let co = w.country(*c);
        let war = fights(w, *c).next().is_some();
        let salary = salary(co, d, b, w.date, war);
        let need = if salary != co.forces.salary { reckon(&with(co, salary), d, b, w.date, war) } else { reckon(co, d, b, w.date, war) };
        let asked = need.total();
        let top = ceiling(co, d);
        let more: f64 = stakes(w, d, b, *c).iter().map(|s| useful(&s.1)).sum::<f64>() / 12.0;
        let limit = if more > top { more.min(purse(co)).max(top) } else { top };
        let granted = if asked > 0.0 { (limit / asked).min(1.0) } else { 1.0 };
        let over = (asked * granted - top).max(0.0) * 12.0 / usd(co).max(1e-9);
        (need, asked, granted, over, co.military.personnel.min(co.military.regular.max(1.0)) * conscripts(co, d, b), salary)
    }).collect();
    for (c, (need, asked, granted, over, raw, salary)) in ids.into_iter().zip(v) {
        let co = w.country_mut(c);
        let iso = co.iso3.clone();
        let f = &mut co.forces;
        let (dead, first) = match f.mourned[..] { [a, _] => ((f.dead - a).max(0.0), of(&b.rates.people.grave, &iso)[1]), _ => (0.0, 0.0) };
        f.owed += dead * first - f.owed / b.rates.people.spread;
        f.mourned = vec![f.dead, f.disabled];
        if f.bill.is_empty() { f.raw[1] = raw; }
        f.raw[0] = raw;
        f.salary = salary;
        f.bill = need.bill.to_vec();
        f.order = need.goods;
        f.lasting = need.lasting;
        f.wearing = need.wearing;
        f.cash = need.cash;
        f.asked = asked;
        f.granted = granted;
        f.stake = over;
        f.fired = f.ammo_used;
        f.paid = asked * granted;
    }
}

fn begin(c: &mut Country, draft: usize) {
    let p = c.policies[draft];
    let f = &mut c.forces;
    if f.mourned.is_empty() { f.mourned = vec![f.dead, f.disabled]; f.draft = p; }
    if !f.level.is_empty() || !f.ready { return; }
    f.level = (0..8).map(|i| { let (have, need) = f.units.iter().fold((f.stock[i], 0.0), |a, u| (a.0 + u.gear[i], a.1 + u.need[i])); if need > 0.0 { have / need } else { 0.0 } }).collect();
    f.reserve = f.ammo;
}

pub fn shown(c: &Country, d: &GameData, lang: &str) -> Value {
    let f = &c.forces;
    let short = |x: f64, k: f64| (x * k).round() / k;
    let mut list: Vec<(usize, f64)> = f.order.iter().copied().enumerate().filter(|x| x.1 > 0.0).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    let goods: Vec<Value> = list.into_iter().map(|(g, n)| json!({"good": d.goods[g].id, "units": short(n, 100.0), "lasting": short(f.lasting[g], 100.0)})).collect();
    let classes: Vec<Value> = CLASSES.iter().zip(&f.bill).map(|(k, x)| json!({"id": k, "text": d.text(lang, &format!("army.need.{k}")), "musd": short(*x, 10.0), "lasting": LASTING.contains(k)})).collect();
    json!({"asked": short(f.asked, 10.0), "ceiling": short(ceiling(c, d), 10.0), "granted": short(f.granted, 1000.0), "stake": short(f.stake, 10000.0), "salary": short(f.salary, 100.0), "classes": classes, "goods": goods})
}
