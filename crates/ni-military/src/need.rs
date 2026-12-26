use crate::{arsenal, book::*};
use ni_core::{prelude::*, rayon::prelude::*};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const CLASSES: [&str; 14] = ["pay", "civilians", "pensions", "care", "kit", "support", "fuel", "upkeep", "ammunition", "missiles", "replacement", "losses", "estate", "research"];
pub const LASTING: [&str; 4] = ["replacement", "losses", "estate", "research"];
pub type Bill = [f64; 14];
const LITRE: f64 = 0.00084;

#[derive(Clone, Debug, Deserialize)]
pub struct People { pub civilians: f64, pub conscript: f64, pub front: f64, pub accrual: f64, pub support: f64, pub dead: f64, pub disabled: f64, pub hospital: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Land { pub upkeep: f64, pub goods: BTreeMap<String, f64>, pub litres: Gear, pub peace: Gear, pub war: Gear, pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Sky { pub upkeep: [f64; 8], pub goods: BTreeMap<String, f64>, pub tonnes: [f64; 8], pub peace: [f64; 8], pub war: [f64; 8], pub life: [f64; 8], pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Sail { pub upkeep: Hulls, pub goods: BTreeMap<String, f64>, pub tonnes: Hulls, pub peace: f64, pub war: f64, pub life: Hulls }
#[derive(Clone, Debug, Deserialize)]
pub struct Rounds { pub month: f64, pub drill: f64, pub price: f64, pub reserve: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Shelf { pub life: f64, pub lead: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Estate { pub per_head: f64, pub life: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Rates { pub people: People, pub kit: BTreeMap<String, f64>, pub land: Land, pub air: Sky, pub sea: Sail, pub rounds: Rounds, pub stores: Shelf, pub estate: Estate, pub research: BTreeMap<String, f64> }

#[derive(Clone, Debug, Default)]
pub struct Need { pub bill: Bill, pub goods: Vec<f64>, pub lasting: Vec<f64>, pub cash: f64, pub fuel: [f64; 3], pub rounds: f64 }
impl Need { pub fn total(&self) -> f64 { self.bill.iter().sum() } }

struct Desk<'a> { d: &'a GameData, price: &'a [f64], fx: f64, need: Need }
impl Desk<'_> {
    fn buy(&mut self, k: usize, g: usize, units: f64) {
        if units <= 0.0 || !units.is_finite() { return; }
        self.need.goods[g] += units;
        if LASTING.contains(&CLASSES[k]) { self.need.lasting[g] += units; }
        self.need.bill[k] += units * self.price[g] / self.fx;
    }
    fn split(&mut self, k: usize, list: &BTreeMap<String, f64>, units: f64) { for (g, s) in list { let g = self.d.good(g).i(); self.buy(k, g, units * s); } }
    fn hire(&mut self, k: usize, good: &str, local: f64) { let g = self.d.good(good).i(); let p = self.price[g].max(1e-9); self.buy(k, g, local / p); }
    fn pay(&mut self, k: usize, local: f64) { if local > 0.0 && local.is_finite() { self.need.cash += local; self.need.bill[k] += local / self.fx; } }
}

pub fn conscripts(c: &Country, d: &GameData) -> f64 { let p = c.policies[d.policy("conscription").i()]; 0.8 * p / (0.92 + 0.8 * p) }
fn ppp(c: &Country, d: &GameData) -> f64 { let q = &d.countries[c.id.i()]; (q.ind("gdp_pc_ppp") * q.ind("population") / (q.ind("gdp_musd") * 1e6)).clamp(1.0, 4.0) }

pub fn reckon(c: &Country, d: &GameData, b: &Book) -> Need {
    let (f, r) = (&c.forces, &b.rates);
    let mut t = Desk { d, price: &c.econ.price, fx: c.econ.m.fx.max(1e-9), need: Need { goods: vec![0.0; d.goods.len()], lasting: vec![0.0; d.goods.len()], ..Default::default() } };
    let men = c.military.personnel;
    if men <= 0.0 || c.econ.price.len() != d.goods.len() { return t.need; }
    let wage = c.econ.m.wage.max(0.0) / 1e6;
    let local = ppp(c, d);
    let calm = men.min(c.military.regular.max(1.0));
    let raw = calm * conscripts(c, d);
    let line: f64 = f.units.iter().filter(|u| u.duty == Duty::Front).map(|u| u.men).sum();
    let hired = men - raw;
    t.pay(0, wage * (hired + raw * r.people.conscript + line * (r.people.front - 1.0)));
    t.pay(1, wage * calm * r.people.civilians);
    t.pay(2, wage * (calm - raw) * r.people.accrual);
    t.pay(3, wage * (f.dead * r.people.dead + f.disabled * r.people.disabled));
    t.hire(3, "healthcare", wage * f.wounded * r.people.hospital);
    for (g, v) in &r.kit { let g = d.good(g).i(); t.buy(4, g, men * v / 12e6 / local); }
    t.hire(5, "business_services", wage * calm * r.people.support);
    let drill = (c.military.training / 0.8).clamp(0.2, 1.2);
    let motor = d.good("motor_fuels").i();
    let jet = d.good("aviation_fuel").i();

    let size: f64 = f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0;
    let mut burnt = [0.0; 3];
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
            t.split(7, &r.land.goods, q);
        }
        let (have, need): (f64, f64) = f.units.iter().fold((f.stock[i] + 0.65 * f.shop[i], 0.0), |a, u| (a.0 + u.gear[i], a.1 + u.need[i]));
        let old = have * g.wear;
        t.buy(10, b.goods[i], old * g.price);
        let level = f.level.get(i).copied().unwrap_or(0.0);
        t.buy(11, b.goods[i], (need * level - have).max(0.0) / r.land.lead * g.price);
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
        t.split(7, &r.air.goods, x.planes * dear.max(0.0) / local);
        let good = if x.craft == Craft::Drone { b.kit.drones } else { d.good("aircraft").i() };
        let price = b.kit.roles[i].price;
        t.buy(10, good, x.planes / r.air.life[i] / 12.0 * price);
        t.buy(11, good, (x.full - x.planes).max(0.0) / r.air.lead * price);
    }
    let yard = d.good("warships").i();
    for x in &f.fleets {
        let at = if x.sea.is_some() { r.sea.war } else { r.sea.peace * drill };
        for i in 0..6 {
            let use_ = at / r.sea.peace;
            let oil = r.sea.tonnes[i] / 12.0 * use_;
            burnt[2] += x.ships[i] * oil;
            t.split(7, &r.sea.goods, x.ships[i] * (r.sea.upkeep[i] / 12.0 * use_ - oil / d.goods[motor].tonnes).max(0.0) / local);
            let s = &b.kit.ships[i];
            t.buy(10, yard, x.ships[i] / r.sea.life[i] / 12.0 * s.price);
            t.buy(11, yard, (x.full[i] - x.ships[i]).max(0.0) / s.build as f64 * s.price);
        }
    }
    t.buy(6, motor, (fuel_land + burnt[2]) / d.goods[motor].tonnes);
    t.buy(6, jet, burnt[1] / d.goods[jet].tonnes);

    let price = r.rounds.price / local;
    let fired = f.ammo_used * r.rounds.month;
    let drilled = size * r.rounds.drill / 12.0 * drill;
    let hold = f.reserve.max(3.0 * f.ammo_used);
    let gap = (hold - f.ammo).max(0.0) * r.rounds.month / r.rounds.reserve;
    let rounds = if f.ammo_used > 0.0 { fired + gap } else { drilled + gap };
    t.buy(8, b.shells, rounds * price);
    let aim = arsenal::aim(b, c);
    for i in 0..5 {
        let s = &b.kit.stores[i];
        let n = f.used[i] + f.stores[i] / r.stores.life / 12.0 + (aim[i] - f.stores[i]).max(0.0) / r.stores.lead;
        t.buy(9, if i == 2 { b.kit.drones } else { b.missiles }, n * s.price);
    }
    let people = calm * (1.0 + r.people.civilians);
    let build = d.good("construction").i();
    t.buy(12, build, people * r.estate.per_head / r.estate.life / 12.0 / local);
    if let Some(k) = r.research.get(&c.iso3) { t.hire(13, "research", k * c.econ.m.gdp / 12.0); }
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
pub fn horizon(c: &Country) -> f64 { (1.0 / (c.econ.m.bond_yield - c.econ.x.expected).max(0.04)).min(25.0) }

pub fn stakes(w: &World, d: &GameData, me: CountryId) -> Vec<(u32, Stake)> {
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
        (i as u32, Stake { lose, win, against, beside, worth: (lose + win) * horizon(w.country(me)) })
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

pub fn month(w: &mut World, d: &GameData, b: &Book) {
    for c in &mut w.countries { begin(c); }
    let ids: Vec<CountryId> = w.country_ids().collect();
    let v: Vec<(Need, f64, f64, f64)> = ids.par_iter().map(|c| {
        let co = w.country(*c);
        let need = reckon(co, d, b);
        let asked = need.total();
        let top = ceiling(co, d);
        let more: f64 = stakes(w, d, *c).iter().map(|s| useful(&s.1)).sum::<f64>() / 12.0;
        let limit = if more > top { more.min(purse(co)).max(top) } else { top };
        let granted = if asked > 0.0 { (limit / asked).min(1.0) } else { 1.0 };
        let over = (asked * granted - top).max(0.0) * 12.0 / usd(co).max(1e-9);
        (need, asked, granted, over)
    }).collect();
    for (c, (need, asked, granted, over)) in ids.into_iter().zip(v) {
        let f = &mut w.country_mut(c).forces;
        f.bill = need.bill.to_vec();
        f.order = need.goods;
        f.lasting = need.lasting;
        f.cash = need.cash;
        f.asked = asked;
        f.granted = granted;
        f.stake = over;
        f.fired = f.ammo_used;
        f.paid = asked * granted;
    }
}

fn begin(c: &mut Country) {
    let f = &mut c.forces;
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
    json!({"asked": short(f.asked, 10.0), "ceiling": short(ceiling(c, d), 10.0), "granted": short(f.granted, 1000.0), "stake": short(f.stake, 10000.0), "classes": classes, "goods": goods})
}
