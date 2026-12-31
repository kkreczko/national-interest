use crate::{book::*, raise};
use ni_core::prelude::*;

pub const SHELL: f64 = 15.0;

pub struct Around { pub fighting: bool, pub year: i32, pub date: Date }

fn snapshot(m: &Military) -> Vec<f64> { vec![m.personnel, m.equipment, m.training, m.morale, m.readiness, m.supplies, m.reserves] }

pub fn absorb(c: &mut Country) {
    crate::nuclear::absorb(c);
    let f = &mut c.forces;
    if !f.ready || f.seen.len() != 7 { return; }
    let now = snapshot(&c.military);
    let was = std::mem::replace(&mut f.seen, now.clone());
    let d = |i: usize| now[i] - was[i];
    if now == was { return; }
    if d(0).abs() > 0.5 { let k = (now[0] / was[0].max(1.0)).clamp(0.0, 20.0); for u in &mut f.units { u.men *= k; } f.other *= k; }
    if d(1).abs() > 1e-6 {
        let k = (now[1] / was[1].max(1e-6)).clamp(0.0, 20.0);
        if k <= 1.0 { for u in &mut f.units { for g in &mut u.gear { *g *= k; } } for g in &mut f.stock { *g *= k; } f.other_gear *= k; }
        else { f.other_gear *= 1.0 + (k - 1.0) * 0.5; for u in &mut f.units { for (g, n) in u.gear.iter_mut().zip(&u.need) { *g += (*g).max(n * 0.3) * (k - 1.0); } } }
    }
    for u in &mut f.units {
        u.training = (u.training + d(2)).clamp(0.05, 0.98);
        u.morale = (u.morale + d(3)).clamp(0.05, 1.0);
        u.org = (u.org + d(4)).clamp(0.05, 1.0);
        u.supply = (u.supply + d(5)).clamp(0.0, 1.0);
    }
    f.ammo *= (1.0 + d(5) / was[5].max(0.1)).clamp(0.1, 3.0);
    f.reservists = (f.reservists + d(6)).max(0.0);
}

pub fn publish(c: &mut Country, b: &Book, away: f64) {
    let f = &mut c.forces;
    if !f.ready { return; }
    let m = &mut c.military;
    let men: f64 = f.units.iter().map(|u| u.men).sum();
    m.personnel = (men + f.other + f.pool + f.school.iter().sum::<f64>()).max(0.0);
    m.equipment = (f.other_gear + f.scale * (f.units.iter().map(|u| worth(b, &u.gear, &u.year)).sum::<f64>() + 0.3 * worth(b, &f.stock, &f.stock_year))).max(0.0);
    if men > 0.0 {
        m.training = mean(f.units.iter(), |u| (u.training + 0.25 * u.experience).min(1.0) - 0.03).clamp(0.05, 1.0);
        m.morale = mean(f.units.iter(), |u| u.morale);
        m.readiness = (mean(f.units.iter(), |u| u.org * (0.35 + 0.65 * (u.men / u.full.max(1.0)).min(1.0))) * 0.72 - 0.4 * away / m.personnel.max(1.0)).clamp(0.05, 1.0);
        let days = f.ammo / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1);
        m.supplies = (0.55 * mean(f.units.iter(), |u| u.supply.min(0.4 + u.ammo)) + 0.35 * (days / 1.6).min(1.0) + 0.1 * f.fuel).clamp(0.02, 1.0);
    }
    m.reserves = f.reservists;
    f.seen = snapshot(m);
}

pub fn level(funding: f64) -> f64 { ((funding - 0.55) / 0.45).clamp(0.0, 1.0) }

pub fn salary(c: &Country) -> f64 { if c.forces.salary > 0.0 { c.forces.salary } else { 1.0 } }

pub fn wanted(c: &Country, d: &GameData) -> f64 {
    let m = &c.military;
    let share = c.policies[d.policy("spend_military").i()];
    let draft = c.policies[d.policy("conscription").i()];
    let people = c.population() * 1000.0;
    let pay = (share / m.spend0.max(1e-4)).clamp(0.1, 6.0);
    let k = m.mobilization.min(2) as usize;
    let peace = m.regular * pay.powf(0.5) * (0.92 + 0.8 * draft * (1.0 - m.regular / people.max(1.0) * 40.0).clamp(0.0, 1.0));
    let norm = if c.forces.norm > 0.0 { c.forces.norm } else { 1.0 };
    (peace * norm * [1.0, 1.4, 2.6][k]).min(people * c.society.folk.ranks() * f64::max([0.02, 0.03, 0.05][k], m.regular / people.max(1.0)))
}

pub const HURT: f64 = 0.58;
const HEALED: f64 = 0.12;
const STAY: f64 = 0.8;
pub fn intake(f: &mut Forces, lost: f64, joined: f64) {
    f.wounded = (HURT * lost / (1.0 - STAY)).min(f.other / 2.0);
    f.other -= f.wounded;
    let new = (joined - HEALED * f.wounded).max(0.0).min(f.other / 3.0);
    f.school = vec![new, new, new, 0.0];
    f.other -= 3.0 * new;
}

fn manpower(c: &mut Country, d: &GameData, b: &Book, a: &Around) {
    c.maim(b.home, c.forces.wounded * 0.08);
    let want = wanted(c, d);
    let k = c.military.mobilization.min(2) as usize;
    let draft = c.policies[d.policy("conscription").i()];
    let people = c.population() * 1000.0 * c.society.folk.ranks();
    let spirit = 0.4 + 0.6 * (0.5 * c.politics.approval + 0.5 * c.society.cohesion);
    let iso = c.iso3.clone();
    let fit = c.society.ills.body.fitness();
    let rewarded = salary(c);
    let f = &mut c.forces;
    while f.school.len() < 4 { f.school.push(0.0); }
    f.joined = f.school.remove(0) + f.wounded * HEALED;
    f.pool += f.joined;
    f.returned += f.wounded * HEALED;
    f.wounded *= STAY;
    f.school.push(0.0);
    let units: f64 = f.units.iter().map(|u| u.men).sum();
    let have = units + f.other + f.pool + f.school.iter().sum::<f64>();
    let leave = have * if a.fighting { 0.001 } else { 0.006 * rewarded.powf(-b.rates.people.norm.leave) };
    f.other -= leave * f.other / have.max(1.0);
    for u in &mut f.units { u.men -= leave * u.men / have.max(1.0); }
    f.reservists += leave * 0.8;
    let have = have - leave;
    f.called = 0.0;
    if want > have {
        let gap = want - have;
        let old = gap.min(f.reservists * [0.01, 0.14, 0.3][k]);
        let new = (gap - old).min(people * [0.0004, 0.0008, 0.0022][k] * (0.5 + draft) * spirit * fit * 1.6);
        f.reservists -= old;
        f.school[0] += old;
        f.school[if k > 0 { 2 } else { 3 }] += new;
        f.called = old + new;
    } else if have > want * 1.02 {
        let mut out = (have - want) * 0.08;
        let q = out.min(f.pool);
        f.pool -= q;
        out -= q;
        f.reservists += q;
        if !a.fighting {
            let spare = f.units.iter().rposition(|u| u.wartime && u.battle.is_none());
            if let Some(i) = spare.filter(|_| have > want * 1.06) { let u = f.units.remove(i); f.reservists += u.men; for g in 0..8 { store(f, g, u.gear[g], u.year[g]); } }
            else { let k = out / have.max(1.0); for u in &mut f.units { u.men *= 1.0 - k; } f.other *= 1.0 - k; f.reservists += out; }
        }
    }
    let part = b.orders.get(&iso).map_or(0.62, |o| o.land) * 0.78;
    let rear = have * (1.0 - part);
    let q = (rear - f.other).clamp(0.0, f.pool * 0.35);
    f.other += q;
    f.pool -= q;
    let mut order: Vec<usize> = (0..f.units.len()).collect();
    order.sort_by_key(|i| (match f.units[*i].duty { Duty::Front => 0, Duty::Forming => 1, _ => 2 }, *i));
    let hole: f64 = f.units.iter().filter(|u| u.battle.is_none()).map(|u| (u.full - u.men).max(0.0)).sum();
    let give = (f.pool / hole.max(1.0)).min(1.0);
    for i in order {
        let u = &mut f.units[i];
        if u.battle.is_some() { continue; }
        let first = if u.duty == Duty::Front { 1.0 } else { give };
        let q = ((u.full - u.men).max(0.0) * first.max(give) * 0.7).min(f.pool);
        if q > 0.0 { u.experience *= 1.0 - q / (u.men + q).max(1.0) * 0.8; u.training += (0.35 - u.training).min(0.0) * q / (u.men + q).max(1.0) * 0.5; u.men += q; f.pool -= q; }
    }
}

pub fn store(f: &mut Forces, i: usize, n: f64, year: f64) {
    if n <= 0.0 { return; }
    f.stock_year[i] = (f.stock_year[i] * f.stock[i] + year * n) / (f.stock[i] + n).max(1e-9);
    f.stock[i] += n;
}

pub fn budget(c: &Country, d: &GameData) -> f64 {
    let def = &d.countries[c.id.i()];
    let ppp = (def.ind("gdp_pc_ppp") * def.ind("population") / (def.ind("gdp_musd") * 1e6)).clamp(0.8, 4.0).sqrt();
    c.econ.m.gdp / c.econ.m.fx.max(1e-9) * c.policies[d.policy("spend_military").i()] / 12.0 * ppp
}
pub fn deliveries(c: &Country, d: &GameData, b: &Book) -> (Gear, f64) {
    let money = budget(c, d);
    let fill = |g: usize| c.econ.x.fill.get(g).copied().unwrap_or(1.0).clamp(0.0, 1.0);
    let parts = [("military_vehicles", 0.06), ("advanced_weapons", 0.11), ("drones", 0.04)];
    let gear = std::array::from_fn(|i| { let g = &b.gear[i]; let part = parts.iter().find(|p| p.0 == g.good).map_or(0.0, |p| p.1); money * part * g.share * 0.55 * fill(b.goods[i]) / (g.price * if i == 5 { 1.6 } else { 1.0 }) });
    (gear, money * (0.03 * fill(b.shells) + 0.11 * 0.3 * fill(b.missiles)) / SHELL)
}

fn gear(c: &mut Country, d: &GameData, b: &Book, a: &Around) {
    let (mut made, shells) = deliveries(c, d, b);
    let whole = 1.0 - c.forces.ruin;
    for x in &mut made { *x *= whole; }
    let shells = shells * whole;
    if a.year < 2012 { made[5] = 0.0; }
    let arrived = c.econ.x.collect_arms();
    let years: Gear = std::array::from_fn(|i| raise::era(c, i));
    let fuel = c.econ.x.fill.get(b.fuel).copied().unwrap_or(1.0).clamp(0.0, 1.0);
    let f = &mut c.forces;
    for (class, n) in arrived {
        match class.split_once('.') {
            Some(("air", k)) => if let Some(x) = Craft::parse(k) { f.yard.push(Build { naval: false, kind: x.i() as u8, n, due: Date::default() }); },
            Some(("navy", k)) => if let Some(x) = Ship::parse(k) { f.yard.push(Build { naval: true, kind: x.i() as u8, n, due: Date::default() }); },
            Some(("store", k)) => if let Some(x) = Store::parse(k) { f.stores[x.i()] += n; },
            _ => if let Some(i) = b.gear.iter().position(|g| g.id == class) { made[i] += n; },
        }
    }
    f.delivered = made;
    for i in 0..8 {
        for u in &mut f.units { u.gear[i] *= 1.0 - b.gear[i].wear; }
        let need: f64 = f.units.iter().map(|u| u.need[i]).sum();
        f.stock[i] *= 1.0 - b.gear[i].wear * 0.6 - if f.stock[i] > need { 0.02 } else { 0.0 };
        let back = f.shop[i] * 0.3;
        f.shop[i] *= 0.65;
        store(f, i, back, years[i] - 12.0);
        let mut order: Vec<usize> = (0..f.units.len()).filter(|k| f.units[*k].battle.is_none() && f.units[*k].need[i] > f.units[*k].gear[i] + 1e-6).collect();
        order.sort_by_key(|k| (match f.units[*k].duty { Duty::Front => 0, Duty::Forming => 1, _ => 2 }, *k));
        for (mut left, year, new) in [(made[i], years[i], true), (f.stock[i], f.stock_year[i], false)] {
            for k in &order {
                if left <= 1e-6 { break; }
                let u = &mut f.units[*k];
                let q = (u.need[i] - u.gear[i]).clamp(0.0, left).min(if new { f64::MAX } else { u.need[i] * 0.4 });
                if q <= 0.0 { continue; }
                u.year[i] = (u.year[i] * u.gear[i] + year * q) / (u.gear[i] + q).max(1e-9);
                u.gear[i] += q;
                left -= q;
            }
            if new {
                let mut swap = left;
                let mut out = vec![];
                let mut by_age: Vec<usize> = (0..f.units.len()).filter(|k| f.units[*k].battle.is_none() && f.units[*k].gear[i] > 0.0 && f.units[*k].year[i] < year - 3.0).collect();
                by_age.sort_by(|x, y| f.units[*x].year[i].total_cmp(&f.units[*y].year[i]).then(x.cmp(y)));
                for k in by_age { let u = &mut f.units[k]; let q = (u.gear[i] * 0.5).min(swap); if q <= 0.0 { break; } out.push((q, u.year[i])); u.year[i] += (year - u.year[i]) * q / u.gear[i].max(1e-9); swap -= q; }
                for (q, y) in out { store(f, i, q, y); }
                store(f, i, swap, year);
            } else { f.stock[i] = left; }
        }
    }
    let size: f64 = f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0;
    f.ammo_made = shells;
    let cap = (size * 6.0).max(f.ammo);
    f.ammo = (f.ammo + shells - f.ammo_used).clamp(0.0, cap) * if a.fighting { 1.0 } else { 0.997 };
    f.ammo_used = 0.0;
    f.fuel += ((0.25 + 0.65 * fuel) - f.fuel) * 0.15;
    let old = f.other_gear;
    f.other_gear = old * (1.0 - 0.0114);
}

fn spirit(c: &mut Country, d: &GameData, a: &Around) {
    let share = c.policies[d.policy("spend_military").i()];
    let pay = share / c.military.spend0.max(1e-4) * salary(c);
    let (approval, cohesion) = (c.politics.approval, c.society.cohesion);
    let mood = (0.25 + 0.35 * approval + 0.3 * cohesion + 0.1 * pay.min(1.5)).clamp(0.05, 0.95);
    let gdp = c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    let train = (0.2 + 0.13 * (gdp * share * 1e6 / c.military.personnel.max(100.0) / 3000.0).max(1.0).ln()).clamp(0.12, 0.88);
    let modern = budget(c, d) * 0.3 * c.forces.other_gear / c.military.equipment.max(1.0);
    let f = &mut c.forces;
    f.other_gear += modern;
    let stock = (f.ammo / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1)).min(1.0);
    for u in &mut f.units {
        if u.duty == Duty::Forming { u.travel -= 1.0; u.training += (train * 0.8 - u.training).max(0.0) * 0.25; if u.travel <= 0.0 && u.men > 0.55 * u.full { u.duty = Duty::Reserve; u.org = 0.7; } continue; }
        if u.battle.is_some() { continue; }
        let line = u.duty == Duty::Front;
        let goal = train.max(if a.fighting { 0.6 } else { 0.0 }) + if matches!(u.arm, Arm::Airborne | Arm::Marine | Arm::Special) { 0.12 } else { 0.0 };
        u.training += (goal.min(0.95) - u.training) * if line { 0.006 } else { 0.02 };
        if !a.fighting { u.experience *= 0.994; }
        u.morale += (mood - 0.12 * (1.0 - u.supply) - u.morale) * 0.06;
        let top = (0.45 + 0.35 * u.supply + 0.15 * pay.min(1.2)).min(0.95);
        u.org = (u.org + (top - u.org) * if line { 0.3 } else { 0.5 }).clamp(0.05, 1.0);
        if !line { u.supply += (0.6 + 0.35 * stock - u.supply) * 0.4; u.ammo += (stock - u.ammo) * 0.5; }
        u.fuel += (f.fuel - u.fuel) * 0.5;
        u.dug = if line { (u.dug + 0.12).min(1.0) } else { 0.0 };
    }
}

fn pay(c: &mut Country, d: &GameData) {
    let spend = c.policies[d.policy("spend_military").i()];
    let share = spend / c.military.spend0.max(1e-4);
    let growth = c.econ.m.gdp_real / (d.countries[c.id.i()].ind("gdp_musd")).max(1e-9);
    let paid = if spend <= 0.0 && c.military.spend0 <= 0.0 { c.forces.funded } else { c.forces.funded * share * growth.max(0.5) };
    let extra = (c.military.personnel - paid * 1.05).max(0.0);
    let cost = extra * c.econ.m.wage.max(0.0) * 1.5 / 1e6;
    c.forces.extra_cost = 0.0;
    if cost <= 0.0 || !cost.is_finite() { return; }
    let cap = c.regions.iter().position(|r| r.id == c.capital).unwrap_or(0);
    let gov = c.econ.gov;
    let heads: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    let list: Vec<(Acc, f64)> = c.regions.iter().filter(|r| r.occupied_by.is_none()).filter_map(|r| r.groups.first().map(|g| (g.acc, r.pop.total() / heads))).collect();
    let mut sum = 0.0;
    for (acc, k) in list { sum += c.econ.ledger.pay(gov, acc, cost * 0.7 * k, Flow::MilitarySpend); }
    if let Some(a) = c.regions[cap].econ.small_acc { sum += c.econ.ledger.pay(gov, a, cost * 0.3, Flow::MilitarySpend); }
    c.forces.extra_cost = sum;
}

fn grow(c: &mut Country, d: &GameData, b: &Book, a: &Around) {
    let spend = c.policies[d.policy("spend_military").i()];
    let Some(plan) = c.forces.plan.clone() else { return };
    let size = plan.funded(spend).max(plan.grown).min(plan.grown + b.plans.monthly);
    let k = size / plan.grown.max(1e-9);
    let kitted = plan.equipped(a.date, spend).max(plan.kitted).min(plan.kitted + 3.0 * b.plans.monthly);
    let more = kitted / plan.kitted.max(1e-9);
    for u in &mut c.forces.units { for n in &mut u.need { *n *= more; } }
    let k = k * more;
    for x in &mut c.forces.wings { x.full *= k; }
    for x in &mut c.forces.fleets { for n in &mut x.full { *n *= k; } }
    if let Some(p) = &mut c.forces.plan { p.grown = size; p.kitted = kitted; }
    let full: f64 = c.forces.units.iter().map(|u| u.full).sum();
    let Some(typical) = c.forces.units.first().map(|u| u.full / b.arms[u.arm.i()].men) else { return };
    let short = plan.line * size - full;
    let mix = raise::shares(b, &c.iso3);
    let held = |arm: Arm| c.forces.units.iter().filter(|u| u.arm == arm).map(|u| u.full).sum::<f64>();
    let all: f64 = Arm::ALL.iter().map(|q| mix[q.i()] * b.arms[q.i()].men).sum::<f64>().max(1e-9);
    let lack = |arm: Arm| mix[arm.i()] * b.arms[arm.i()].men / all * plan.line * size - held(arm);
    let Some(arm) = Arm::ALL.into_iter().filter(|q| mix[q.i()] > 0.0).max_by(|x, y| lack(*x).total_cmp(&lack(*y))) else { return };
    let men = b.arms[arm.i()].men * typical;
    if short < 0.5 * men || c.forces.pool < 0.4 * men || c.forces.units.len() >= 160 { return; }
    let crowd = |r: RegionId| c.forces.units.iter().filter(|u| u.region == r).count();
    let home = c.regions.iter().filter(|r| r.occupied_by.is_none()).min_by(|x, y| crowd(x.id).cmp(&crowd(y.id)).then(y.pop.total().total_cmp(&x.pop.total()))).map_or(c.capital, |r| r.id);
    let id = raise_new(c, b, arm, home, false, a.year);
    if let Some(u) = c.forces.units.iter_mut().find(|u| u.id == id) { for n in &mut u.need { *n *= kitted; } }
}

pub fn raise_new(c: &mut Country, b: &Book, arm: Arm, home: RegionId, wartime: bool, year: i32) -> u32 {
    let scale = c.forces.units.iter().filter(|u| u.arm == arm).map(|u| u.full / b.arms[arm.i()].men).fold(0.0, f64::max);
    let scale = if scale > 0.0 { scale } else { c.forces.units.first().map_or(1.0, |u| u.full / b.arms[u.arm.i()].men) };
    let mut u = raise::blank(b, c, arm, scale, home, year);
    let q = (u.full * 0.6).min(c.forces.pool);
    c.forces.pool -= q;
    u.men = q;
    u.duty = Duty::Forming;
    u.travel = 4.0;
    u.training = 0.3;
    u.experience = 0.05;
    u.org = 0.3;
    u.wartime = wartime;
    u.morale = c.military.morale;
    let id = u.id;
    c.forces.units.push(u);
    raise::organize(c);
    id
}

pub fn country(c: &mut Country, d: &GameData, b: &Book, a: &Around) {
    if !c.forces.ready { return; }
    manpower(c, d, b, a);
    if !a.fighting { grow(c, d, b, a); }
    gear(c, d, b, a);
    spirit(c, d, a);
    let f = &c.forces;
    let short: f64 = f.units.iter().map(|u| (u.full - u.men).max(0.0)).sum();
    let size = f.units.iter().map(|u| u.full).sum::<f64>() / f.units.len().max(1) as f64;
    let most = if c.full() { 130 } else { 18 };
    if a.fighting && c.military.mobilization > 0 && f.pool > size * 0.8 && short < f.pool * 0.5 && f.units.len() < most {
        let mix = raise::shares(b, &c.iso3);
        let arm = raise::split(f.units.len() + 1, &mix).pop().unwrap_or_default();
        let home = c.capital;
        raise_new(c, b, arm, home, true, a.year);
    }
    let gone: Vec<usize> = c.forces.units.iter().enumerate().filter(|(_, u)| u.battle.is_none() && u.duty != Duty::Forming && u.men < 0.12 * u.full).map(|x| x.0).collect();
    for i in gone.into_iter().rev() { let u = c.forces.units.remove(i); c.forces.pool += u.men; for g in 0..8 { store(&mut c.forces, g, u.gear[g], u.year[g]); } }
    pay(c, d);
}
