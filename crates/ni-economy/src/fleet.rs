use crate::{firms::{Note, Out}, growth::{self, Gain}, stat::*, week::{self, Rules}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
struct Car { most: f64, shape: f64, bend: f64, slow: f64, scrap: f64, distance: f64, burn: f64, draw: f64, price: f64, engine: f64, pack: f64, pack_at: f64, pack_bend: f64, pack_span: [f64; 2], years: f64, cheap: f64, cheap_at: f64, cheap_span: [f64; 2] }
#[derive(serde::Deserialize)]
struct Lorry { scrap: f64, distance: f64, burn: f64, draw: f64, price: f64, engine: f64, pack: f64, years: f64, base: f64 }
#[derive(serde::Deserialize)]
struct Heat { life: f64, need: f64, boiler: f64, cop: f64, price: [f64; 2], years: f64, grown: f64, leave_coal: f64, pumps: f64, sold: f64, known: BTreeMap<String, f64> }
#[derive(serde::Deserialize)]
struct Choice { net: f64, base: f64, slope: f64, pace: f64, seed: f64, room: f64, most: f64 }
#[derive(serde::Deserialize)]
struct Thrift { pace: f64, price: f64, plant: f64, life: f64, payback: f64 }
impl Thrift { fn paid(&self) -> f64 { (self.payback / self.life).min(1.0) } }
#[derive(serde::Deserialize)]
struct Answer { motor: f64, gas: f64, coal: f64 }
#[derive(serde::Deserialize)]
struct Ban { wait: f64, sweep: f64 }
#[derive(serde::Deserialize)]
struct Cells { spare: f64, ahead: f64, add: f64, most: f64 }
#[derive(serde::Deserialize)]
struct Begin { cost: f64, made: f64, portable: f64 }
#[derive(serde::Deserialize)]
struct Pack { floor: f64, learning: f64, yearly: f64, portable_growth: f64, portable_most: f64, start: BTreeMap<String, Begin> }
#[derive(serde::Deserialize)]
struct Known { rest: [f64; 2], known: BTreeMap<String, [f64; 2]> }
#[derive(serde::Deserialize)]
struct Table { car: Car, lorry: Lorry, heat: Heat, choice: Choice, thrift: Thrift, answer: Answer, ban: Ban, cells: Cells, pack: Pack, dollar: BTreeMap<String, f64>, start: BTreeMap<String, Known> }

fn table(d: &GameData) -> &'static Table { d.table(|d| crate::tables::read::<Table>(d, "fleet")) }
fn at<'a, T>(d: &GameData, m: &'a BTreeMap<String, T>) -> &'a T { m.get(&d.start.to_string()).unwrap_or_else(|| m.values().last().expect("a start")) }
pub fn dollar(d: &GameData) -> f64 { *at(d, &table(d).dollar) }

pub fn cells(d: &GameData, w: &World, f: &mut Fuels) {
    let t = table(d);
    let b = at(d, &t.pack.start);
    (f.pack, f.pack0, f.cells, f.cells0, f.portable) = (b.cost, b.cost, b.made, b.made, b.portable);
    f.edge0 = growth::frontier(d, w).1;
    let k = at(d, &t.start);
    let of = |c: &Country| k.known.get(&c.iso3).copied().unwrap_or(k.rest)[0];
    let (mut a, mut b) = (0.0, 1e-9);
    for c in &w.countries { let n = c.econ.m.gdp / c.econ.m.fx.max(1e-12); a += of(c) * n; b += n; }
    (f.share, f.share0) = (a / b, a / b);
}

pub fn world(d: &GameData, w: &mut World) {
    if !w.trade.fuels.known { return; }
    let t = table(d);
    let (mut plugs, mut all) = (0.0, 1e-9);
    for c in w.countries.iter().filter(|c| c.alive()) { let (v, n) = (&c.econ.x.fleet, c.population()); plugs += v.sold[1] * n; all += (v.sold[0] + v.sold[1]) * n; }
    let edge = growth::frontier(d, w).1;
    let f = &mut w.trade.fuels;
    let year = plugs * size(t, f.pack) * 1e-6;
    f.portable += f.portable * t.pack.portable_growth * (1.0 - f.portable / t.pack.portable_most).max(0.0) / 12.0;
    f.share = plugs / all;
    if f.cells <= f.cells0 { f.share0 = f.share; }
    f.cells += (year + f.portable) / 12.0;
    let left = (f.pack0 - t.pack.floor).max(0.0) * (f.cells / f.cells0.max(1e-9)).max(1.0).powf(-t.pack.learning) * (-t.pack.yearly * (edge - f.edge0).max(0.0)).exp();
    f.pack = t.pack.floor + left;
    let worth = f.pack * size(t, f.pack) / (f.pack0 * size(t, f.pack0)).max(1e-9);
    let order = ((f.share * worth - f.share0) * t.cells.add).max(-0.9);
    f.pull += (12.0 * (order - f.order) / (1.0 + order) - f.pull) / 12.0;
    f.order = order;
}

fn size(t: &Table, pack: f64) -> f64 { (t.car.pack * (t.car.pack_at / pack.max(1.0)).powf(t.car.pack_bend)).clamp(t.car.pack_span[0], t.car.pack_span[1]) }
fn logistic(v: f64) -> f64 { 1.0 / (1.0 + (-v).exp()) }
fn odds(p: f64) -> f64 { let p = p.clamp(1e-6, 1.0 - 1e-6); (p / (1.0 - p)).ln() }
fn wanted(t: &Table, level: f64) -> f64 { t.car.most * (-t.car.shape * (-t.car.bend * level / 1000.0).exp()).exp() }
fn spread(c: &Choice, share: f64, goal: f64) -> f64 { (share + c.pace / 12.0 * (share + c.seed) * (1.0 - share / goal.max(c.seed))).clamp(0.0, c.most) }

pub fn les(st: &Stat, r: &Rules, c: &Country) -> (Vec<f64>, Vec<f64>) {
    let x = &c.econ.x;
    let p = &c.econ.price;
    let pc: Vec<f64> = (0..st.ng).map(|g| week::consumer_price(st, r, p[g], p[st.id.retail], g, if st.illegal[g] && !r.legal[g] { x.shadow.markup.get(g).copied().unwrap_or(0.0) } else { 0.0 })).collect();
    let buys: Vec<usize> = (0..st.ng).filter(|g| x.beta[*g] > 0.0 || x.gamma[*g] > 0.0).collect();
    let least: f64 = buys.iter().map(|g| x.gamma[*g] * pc[*g]).sum();
    let food: f64 = buys.iter().filter(|g| st.food[**g]).map(|g| x.gamma[*g] * pc[*g]).sum();
    let mut v = vec![0.0; st.ng];
    for reg in c.regions.iter().filter(|r| r.occupied_by.is_none()) {
        for k in 0..10 {
            let n = reg.groups[k].size;
            if n <= 1e-9 { continue; }
            let per = reg.econ.plan[k].min(c.econ.ledger.balance(reg.groups[k].acc)).max(0.0) / n;
            for g in &buys {
                let need = x.gamma[*g];
                let one = if per >= least { need + x.beta[*g] * (per - least) / pc[*g].max(1e-9) } else if st.food[*g] { need * (per / food.max(1e-12)).min(1.0) } else { need * (per - food).max(0.0) / (least - food).max(1e-12) };
                v[*g] += one * n;
            }
        }
    }
    (v, pc)
}

pub fn month(st: &Stat, d: &GameData, c: &mut Country, f: &Fuels, date: Date, out: &mut Out) {
    let t = table(d);
    let rules = Rules::new(st, d, c, date);
    let heads = c.regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
    let (home, pc) = les(st, &rules, c);
    let id = &st.id;
    let fuels = [id.motor, id.gas, id.coal, id.electricity];
    let real = fuels.map(|g| pc[g] / c.econ.m.cpi.max(1e-9));
    let dollar = dollar(d);
    let chased = if c.econ.x.chase.level > 0.0 { c.econ.x.chase.level } else { d.countries[c.id.i()].ind("gdp_pc_ppp").max(100.0) } / dollar;
    if !c.econ.x.fleet.known {
        let k = at(d, &t.start);
        let [sold, held] = k.known.get(&c.iso3).copied().unwrap_or(k.rest);
        let pumps = t.heat.known.get(&c.iso3).copied().unwrap_or(t.heat.pumps);
        let cars = wanted(t, chased);
        let (gas, coal) = (home[id.gas] * f.gwh[1], home[id.coal] * f.gwh[0]);
        let burnt = (gas + coal).max(1e-12);
        let heat = [(1.0 - pumps) * coal / burnt, (1.0 - pumps) * gas / burnt, pumps];
        let two = [cars * (1.0 - held), cars * held];
        c.econ.x.fleet = Motors { known: true, money: c.econ.m.fx / c.econ.m.cpi.max(1e-9), cars: two, cars0: two, sold: [cars * t.car.scrap * (1.0 - sold), cars * t.car.scrap * sold], share: sold, thirst: 1.0, heat, heat0: heat, warm: [pumps.max(t.heat.sold), 0.0, 0.0], frugal: 1.0, school: growth::learned(c), base: [home[id.motor] / heads, home[id.gas] / heads, home[id.coal] / heads], cost0: real, cost: real, swap: [1.0; 3], ..Default::default() };
    }
    let mut v = c.econ.x.fleet;
    let bill = bill(st, d, &c.econ.x);
    let first = v.goal <= 0.0;
    let per = [f.gwh[2], f.gwh[1], f.gwh[0], c.econ.x.gwh];
    let usd: [f64; 4] = std::array::from_fn(|k| real[k] / v.money.max(1e-12) / dollar / per[k].max(1e-9));
    let shop: [f64; 2] = [c.econ.price[id.motor] * (1.0 + rules.excise[id.motor]), c.econ.price[id.electricity]].map(|p| p / c.econ.m.cpi.max(1e-9) / v.money.max(1e-12) / dollar);
    let shop = [shop[0] / per[0].max(1e-9), shop[1] / per[3].max(1e-9)];
    let g_pack = d.good("batteries").i();
    let local = (c.econ.price[g_pack] / c.econ.x.price0[g_pack].max(1e-12) / c.econ.m.cpi.max(1e-9)).clamp(0.5, 3.0);
    let pack = f.pack * local;
    let cost = t.car.price * (t.car.cheap * (chased / t.car.cheap_at).ln()).exp().clamp(t.car.cheap_span[0], t.car.cheap_span[1]);
    let kwh = size(t, pack);
    let help = [c.policies[st.p.support_electric_cars], c.policies[st.p.support_heat_pumps]].map(|v| v * crate::fiscal::paid(&c.econ.x));
    let dark = 1.0 - c.econ.x.fill[id.electricity].clamp(0.0, 1.0);
    let saved = t.car.distance * (t.car.burn * v.thirst * usd[0] - t.car.draw * usd[3]) * t.car.years / cost;
    let dear = -(kwh * pack - t.car.engine) / cost;
    let odd = |a: f64, base: f64| logistic(base + t.choice.slope * a).min(t.choice.most);
    let net = t.choice.net * v.cars[1] / (v.cars[0] + v.cars[1]).max(1e-9);
    let plain = saved + dear + help[0] + net - dark;
    if first { let to = (v.share * t.choice.room).min(t.choice.most); v.bonus = if v.share > 0.0 { ((odds(to) - t.choice.base) / t.choice.slope - plain).max(0.0) } else { 0.0 }; }
    v.goal = odd(plain + v.bonus, t.choice.base);
    v.worth = [saved, dear, help[0], v.bonus + net - dark];
    let [ban_car, ban_coal, ban_gas, ban_lorry] = rules.law.machine;
    v.share = spread(&t.choice, v.share, v.goal);
    let share = v.share + (1.0 - v.share) * ban_car;
    let people = wanted(t, chased);
    let held = v.cars[0] + v.cars[1];
    let turn = (v.cars[0] + v.cars[1]) * t.car.scrap;
    let calm = if first { 1.0 } else { c.econ.x.homes.tilt.get(d.good("cars").i()).copied().unwrap_or(1.0) };
    let shut = ban_car * (1.0 - v.share) * (1.0 - v.goal) * t.ban.wait;
    let bought = (turn + t.car.slow * (people - held)).max(0.3 * turn) * calm * (1.0 - shut);
    v.sold = [bought * (1.0 - share), bought * share];
    let kept = 1.0 - (turn * (1.0 - shut) / held.max(1e-9)) / 12.0;
    let sip = (-t.thrift.pace * date.months_since(Date::new(d.start, 1)) as f64 / 12.0).exp() * (v.cost[0] / v.cost0[0].max(1e-12)).clamp(0.2, 5.0).powf(-t.thrift.price);
    let fresh = (v.sold[0] / 12.0 / (v.cars[0] * kept + v.sold[0] / 12.0).max(1e-9)).clamp(0.0, 1.0);
    v.thirst += (sip - v.thirst) * fresh;
    for k in 0..2 { v.cars[k] = v.cars[k] * kept + v.sold[k] / 12.0; }

    let truck = (t.lorry.distance * (t.lorry.burn * shop[0] - t.lorry.draw * shop[1]) * t.lorry.years - (t.lorry.pack * pack - t.lorry.engine)) / t.lorry.price;
    v.lorry[2] = odd(truck - dark, t.lorry.base);
    if first { v.lorry = [0.0, 0.2 * v.share, v.lorry[2]]; v.lorry0 = 0.0; }
    v.lorry[1] = spread(&t.choice, v.lorry[1], v.lorry[2]);
    let new = v.lorry[1] + (1.0 - v.lorry[1]) * ban_lorry;
    v.lorry[0] += (new - v.lorry[0]) * t.lorry.scrap / 12.0;

    let burnt = (v.heat[0] + v.heat[1]).max(1e-9);
    let flame = (v.heat[0] * usd[2] + v.heat[1] * usd[1]) / burnt;
    let gain = (t.heat.need * (flame / t.heat.boiler - usd[3] / t.heat.cop) * t.heat.years - (t.heat.price[1] * (1.0 - help[1]) - t.heat.price[0])) / t.heat.price[1];
    if first { v.warm[2] = ((odds((v.warm[0] * t.choice.room).min(t.choice.most)) - t.choice.base) / t.choice.slope - gain + help[1]).max(0.0); }
    v.warm[1] = odd(gain + v.warm[2] - dark, t.choice.base);
    v.warm[0] = spread(&t.choice, v.warm[0], v.warm[1]);
    let leave = (1.0 - chased / t.heat.leave_coal).clamp(0.0, 1.0);
    let rate = 1.0 / t.heat.life;
    let (old, dry) = (v.heat[0], v.heat[1]);
    let gone = [old * (rate + (1.0 - rate) * t.ban.sweep * rules.law.policed) / 12.0, dry * rate / 12.0, v.heat[2] * rate / 12.0];
    let new: f64 = gone.iter().sum();
    let to_pump = v.warm[0];
    let rest = new * (1.0 - to_pump);
    let mut coal = rest * old / burnt * leave * (1.0 - ban_coal);
    let mut gas = rest - coal;
    let turned = gas * ban_gas;
    gas -= turned;
    if v.base[1] <= 1e-12 { coal += gas * (1.0 - ban_coal); gas = 0.0; }
    v.heat = [old - gone[0] + coal, dry - gone[1] + gas, v.heat[2] - gone[2] + new - coal - gas];

    let newest = (-t.thrift.plant * (t.thrift.life + (growth::learned(c) - v.school).max(0.0))).exp();
    let less = (v.frugal - newest.min(v.frugal)) / (12.0 * t.thrift.life);
    v.frugal -= less;
    v.held[1] = less * (1.0 - t.thrift.paid()) * bill;
    v.held[0] += v.held[1];
    for k in 0..4 { v.cost[k] += (real[k] - v.cost[k]) * if first { 1.0 } else { 0.25 }; }
    let dear = |k: usize, e: f64| (v.cost[k] / v.cost0[k].max(1e-12)).clamp(0.1, 10.0).powf(-e);
    let thrift = growth::gain(&c.econ.x, Gain::Thrift);
    let room = (c.econ.x.chase.level / c.econ.x.chase.level0.max(1e-9)).clamp(0.1, 20.0).powf(t.heat.grown);
    let room = if c.econ.x.chase.level0 > 0.0 { room } else { 1.0 };
    let fire = (v.base[1] * f.gwh[1] + v.base[2] * f.gwh[0]) / (1.0 - v.heat0[2]).max(1e-6);
    let motor = v.base[0] * heads * v.cars[0] / v.cars0[0].max(1e-9) * v.thirst * dear(0, t.answer.motor);
    let gas = fire * v.heat[1] / f.gwh[1].max(1e-9) * heads * room * dear(1, t.answer.gas) * v.frugal;
    let coal = fire * v.heat[0] / f.gwh[0].max(1e-9) * heads * room * dear(2, t.answer.coal) * v.frugal;
    let gwh = c.econ.x.gwh.max(1e-9);
    let plugs = (v.cars[1] - v.cars0[1]) * heads * t.car.distance * t.car.draw * 1e-6 / WEEKS_PER_YEAR / gwh;
    let pumps = fire * (v.heat[2] - v.heat0[2]) * heads * room * t.heat.boiler / t.heat.cop / gwh / thrift * v.frugal;
    v.load = (plugs + pumps) * gwh * WEEKS_PER_YEAR / 1000.0;
    let swap_car = (v.cars[0] / (v.cars[0] + v.cars[1]).max(1e-9)) / (v.cars0[0] / (v.cars0[0] + v.cars0[1]).max(1e-9)).max(1e-9);
    v.swap = [swap_car, (1.0 - v.lorry[0]) / (1.0 - v.lorry0), ((1.0 - v.heat[2]) / (1.0 - v.heat0[2]).max(1e-9)).clamp(0.0, 1.5)];
    v.feed = [f.gwh[2] * t.car.draw / t.car.burn / gwh, f.gwh[1] * t.heat.boiler / t.heat.cop / gwh];
    v.cells = f.order;

    let x = &mut c.econ.x;
    let g_cars = d.good("cars").i();
    let mut freed = 0.0;
    let mut other = 1e-12;
    let mut aim = |g: usize, to: f64| if home[g] > 1e-12 && x.homes.tilt.len() == st.ng { let k = (to / home[g]).clamp(0.0, 50.0); freed += home[g] * (1.0 - k) * pc[g]; x.homes.tilt[g] *= k; };
    aim(id.motor, motor);
    aim(id.gas, gas);
    aim(id.coal, coal);
    aim(id.electricity, home[id.electricity] * v.frugal + (plugs + pumps).max(-0.5 * home[id.electricity]));
    aim(g_cars, home[g_cars] * (1.0 - shut));
    if x.homes.tilt.len() == st.ng {
        let open: Vec<usize> = (0..st.ng).filter(|g| home[*g] > 0.0 && !st.energy[*g] && !st.food[*g] && !st.illegal[*g] && *g != g_cars).collect();
        for g in &open { other += home[*g] * pc[*g]; }
        let k = (1.0 + freed / other).clamp(0.8, 1.3);
        for g in open { x.homes.tilt[g] *= k; }
    }
    if !first { for i in ["critical_minerals", "battery_materials_ind", "battery_ind"] { if let Some(o) = x.outlook.get_mut(d.industry(i).i()) { *o += t.cells.ahead * f.pull; } } }
    let was = x.fleet.share;
    x.burn = crate::carbon::burn(st, d, x, [motor / thrift, gas / thrift, coal / thrift], f);

    let lcu = v.money * c.econ.m.cpi * dollar * 1e-6;
    let due = [v.sold[1] * heads * cost * help[0], new * heads * 1000.0 / 2.5 * to_pump * 12.0 * t.heat.price[1] * help[1]].map(|q| q * lcu / 12.0);
    v.paid = [0.0; 2];
    if due[0] + due[1] > 0.0 {
        let Country { regions, econ, .. } = c;
        let Econ { ledger, gov, .. } = econ;
        let all: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| r.groups.iter().zip(&r.econ.plan)).map(|(g, p)| if g.size > 0.0 { *p } else { 0.0 }).sum::<f64>().max(1e-12);
        for r in regions.iter().filter(|r| r.occupied_by.is_none()) { for (g, p) in r.groups.iter().zip(&r.econ.plan) { if g.size > 0.0 && *p > 0.0 { for k in 0..2 { v.paid[k] += ledger.pay(*gov, g.acc, due[k] * p / all, Flow::Program); } } } }
    }
    let help = v.paid[0] + v.paid[1];
    if help > 0.0 { c.econ.x.enter("clean_support", -help, Flow::Program); }
    if was < 0.5 && v.share >= 0.5 && !first {
        out.notes.push(Note { key: "cause.electric_cars".into(), event: Some(Event::new("electric_majority", 44.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "part" => (100.0 * v.share).round() as i64, "stock" => (100.0 * v.cars[1] / (v.cars[0] + v.cars[1]).max(1e-9)).round() as i64})), ..Default::default() });
    }
    c.econ.x.fleet = v;
}

fn spends(st: &Stat, d: &GameData, i: usize) -> bool { !d.industries[i].outputs.iter().any(|o| st.energy[o.0.i()]) }

fn bill(st: &Stat, d: &GameData, x: &EconX) -> f64 {
    let (fuel, pay) = d.industries.iter().enumerate().fold((0.0, 0.0), |s, (i, n)| {
        let fuel: f64 = if spends(st, d, i) { st.recipe(d, i, &x.intensity, x.gasless).iter().filter(|e| st.energy[e.0]).map(|e| e.1).sum() } else { 0.0 };
        (s.0 + x.output[i] * fuel, s.1 + x.output[i] * n.labor)
    });
    if pay > 0.0 { fuel / pay } else { 0.0 }
}

pub fn mend(st: &Stat, d: &GameData, x: &EconX, i: usize, recipe: &mut Vec<(usize, f64)>) {
    let v = &x.fleet;
    if !v.known { return; }
    let t = table(d);
    let id = &st.id;
    let maker = !spends(st, d, i);
    let service = st.sec[i] == Sec::Service;
    let name = d.industries[i].id.as_str();
    let wheels = if service && name != "freight_ind" { v.swap[0] } else { v.swap[1] };
    let mut more = 0.0;
    if !maker {
        let mut saved = 0.0;
        for e in recipe.iter_mut().filter(|e| st.energy[e.0]) { saved += e.1 * (1.0 - v.frugal); e.1 *= v.frugal; }
        saved *= t.thrift.paid();
        let gear = d.good("machinery").i();
        if saved > 0.0 { match recipe.iter_mut().find(|e| e.0 == gear) { Some(e) => e.1 += saved, None => recipe.push((gear, saved)) } }
    }
    for e in recipe.iter_mut() {
        if e.0 == id.motor { more += e.1 * (1.0 - wheels) * v.feed[0]; e.1 *= wheels; }
        else if service && !maker && (e.0 == id.gas || e.0 == id.coal) { more += e.1 * (1.0 - v.swap[2]) * v.feed[1]; e.1 *= v.swap[2]; }
    }
    if name == "battery_materials_ind" && x.cpi_now > 0.0 {
        let mut left = 0.0;
        for g in ["lithium", "cobalt"].map(|g| d.good(g).i()) {
            let dear = (x.pd[g] / (x.price0[g] * x.cpi_now).max(1e-12)).max(1.0);
            for e in recipe.iter_mut().filter(|e| e.0 == g) { let k = e.1 * (1.0 - dear.powf(-t.cells.spare)); e.1 -= k; left += k; }
        }
        let salts = d.good("basic_chemicals").i();
        if let Some(e) = recipe.iter_mut().find(|e| e.0 == salts) { e.1 += left; }
    }
    if name == "car_ind" && v.cells != 0.0 {
        let (cell, part) = (d.good("batteries").i(), d.good("vehicle_parts").i());
        if let (Some(a), Some(b)) = (recipe.iter().position(|e| e.0 == cell), recipe.iter().position(|e| e.0 == part)) {
            let k = (recipe[a].1 * (1.0 + v.cells)).min(t.cells.most) - recipe[a].1;
            let k = k.min(0.8 * recipe[b].1);
            recipe[a].1 += k;
            recipe[b].1 -= k;
        }
    }
    if more != 0.0 { match recipe.iter_mut().find(|e| e.0 == id.electricity) { Some(e) => e.1 = (e.1 + more).max(0.0), None if more > 0.0 => recipe.push((id.electricity, more)), None => {} } }
}
