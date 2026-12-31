use crate::stat::Stat;
use ni_core::prelude::*;
use rayon::prelude::*;
use EntityRef as E;

fn index(st: &Stat, c: &Country) -> f64 { (c.econ.price[st.id.construction] / c.econ.x.upkeep.price.max(1e-9)).clamp(0.05, 1e6) }
fn yearly(st: &Stat, c: &Country) -> f64 {
    let x = &c.econ.x;
    x.plan_gdp * c.policies[st.p.spend_infrastructure] * crate::fiscal::paid(x) * x.fill[st.id.construction].clamp(0.0, 1.0) / index(st, c) / x.upkeep.unit.max(1e-12)
}
fn ages(r: &UpkeepRules, k: usize) -> [f64; 2] { r.ages.map(|v| r.life[ROADS] / r.life[k] / v) }
pub fn usage(st: &Stat, c: &Country) -> [f64; 5] {
    let (x, n) = (&c.econ.x, c.population());
    [x.dem[st.id.freight], x.dem[st.id.freight], x.dem[st.id.electricity], n, n]
}

pub fn settle(r: &UpkeepRules, k: usize, new: f64, aim: f64) -> (f64, [f64; 2]) {
    let [a, b] = ages(r, k);
    let both = r.timely + (1.0 - r.timely) / r.dear;
    let shares = |m: f64| { let g = (both * m + new) / (a + new); [g, ((a * g - r.timely * m) / (b + new)).max(0.0)] };
    let worth = |m: f64| { let [g, f] = shares(m); g + 0.5 * f };
    let (low, slope) = (worth(0.0), worth(1.0) - worth(0.0));
    let sum = |m: f64| shares(m).iter().sum::<f64>();
    let most = (0.98 - sum(0.0)) / (sum(1.0) - sum(0.0)).max(1e-9);
    let m = ((aim - low) / slope.max(1e-9)).clamp(0.005, most.max(0.005));
    (m, shares(m))
}

fn odds(r: &UpkeepRules, k: usize, a: &Built, people: f64) -> f64 { r.fail[k] * people / 1000.0 * a.mix(r.risk) }
fn first(p: &(f64, [f64; 2]), stock: f64) -> Built { let [good, fair] = p.1; Built { stock, good, fair, broken: 0.0, start: good + 0.5 * fair } }
fn trouble(r: &UpkeepRules, k: usize, a: &Built, people: f64) -> f64 { odds(r, k, a, people) * r.bill[k] * a.stock * (0.5 * r.deadly * r.deadly).exp() }

pub fn begin(st: &Stat, d: &GameData, w: &mut World) {
    let r = upkeep_rules(d);
    let book = upkeep_start(d);
    let year = w.date.year();
    let row = |iso: &str| book.starts.iter().filter_map(|(y, t)| Some(((y.parse::<i32>().ok()? - year).abs(), *t.get(iso)?))).min_by_key(|v| v.0).map(|v| v.1);
    for c in &mut w.countries {
        if !c.alive() || c.econ.x.plan_gdp <= 0.0 { continue; }
        let [roads, loss, water, dark] = row(&c.iso3).unwrap_or([0.45, 0.12, 0.65, 0.005]);
        let grid = (1.0 - (loss - r.loss[0]) / (r.loss[1] - r.loss[0])).clamp(0.05, 0.95);
        let aim = [roads, roads, grid, water, (2.0 * roads + grid + water) / 4.0].map(|v| v.clamp(0.05, 0.95));
        let share = c.policies[d.policy("upkeep_share").i()];
        c.econ.x.upkeep = Upkeep { unit: c.econ.m.fx, price: c.econ.price[st.id.construction], loss0: loss, dark0: dark, ..Default::default() };
        let money = yearly(st, c).max(1e-9);
        let (gdp, people) = (c.regions.iter().map(|x| x.econ.gdp_y).sum::<f64>().max(1e-9), c.population().max(1e-9));
        let part = |x: &Region| r.spread[0] * x.econ.gdp_y / gdp + r.spread[1] * x.pop.total() / people;
        let crowd: f64 = c.regions.iter().map(|x| part(x) * x.pop.total()).sum();
        let mut all = money / 0.03;
        let mut plan = [(0.0, [0.0; 2]); 5];
        for _ in 0..40 {
            let new = money * (1.0 - share) / all;
            plan = std::array::from_fn(|k| settle(r, k, new, aim[k]));
            let want = money * share / (0..5).map(|k| r.share[k] * r.restore * plan[k].0 + trouble(r, k, &first(&plan[k], r.share[k]), crowd)).sum::<f64>().max(1e-9);
            all += (want - all) * 0.5;
        }
        for x in &mut c.regions {
            let part = part(x);
            x.econ.assets = std::array::from_fn(|k| first(&plan[k], all * r.share[k] * part));
        }
        let used = usage(st, c);
        let real = c.econ.x.plan_gdp.max(1e-9) / c.econ.m.cpi.max(1e-9);
        let u = &mut c.econ.x.upkeep;
        u.plan = std::array::from_fn(|k| plan[k].0);
        u.stock0 = r.share.map(|v| v * all);
        (u.used, u.used0) = (used, used);
        u.fresh0 = (money * (1.0 - share)).max(1e-9) / real;
        u.haul0 = hauled(&std::array::from_fn(|k| first(&plan[k], 1.0)), r);
        (u.fresh, u.money, u.bought, u.paid, u.built, u.bill, u.ready) = (1.0, money, money * share, money * share, money * (1.0 - share), money * share, true);
    }
}

pub fn month(st: &Stat, d: &GameData, w: &mut World, ctx: &Ctx) {
    let r = upkeep_rules(d);
    let br = bureau_rules(d);
    let share = d.policy("upkeep_share").i();
    let date = w.date;
    let (effects, now) = if w.climate.calm { Default::default() } else { (&w.climate.effects[..], &w.climate.now[..]) };
    let events: Vec<Vec<Event>> = w.countries.par_iter_mut().map(|c| {
        if !c.alive() || !c.econ.x.upkeep.ready { return vec![]; }
        care(st, r, br, c, share, effects, now);
        breakdowns(r, c, ctx, date)
    }).collect();
    for e in events.into_iter().flatten() { w.emit(e); }
}

pub struct Done { pub timely: f64, pub late: f64, pub left: f64 }
pub fn turn(r: &UpkeepRules, a: &mut Built, k: usize, strain: f64, plan: f64, level: f64) -> Done {
    let [age, turn] = ages(r, k).map(|v| (v * strain / 12.0).min(1.0));
    let m = plan * level / 12.0;
    let plan = plan / 12.0;
    let soon = (r.timely * m * (m / plan.max(1e-9)).powf(r.first - 1.0)).min(m).min(a.fair);
    let late = ((m - soon) / r.dear).min(a.poor());
    let left = (m - soon - r.dear * late).max(0.0);
    let more = left.min(a.fair - soon).max(0.0);
    let (worn, lost) = (a.good * age, a.fair * turn);
    a.good = (a.good - worn + soon + more + late).clamp(0.0, 1.0);
    a.fair = (a.fair + worn - lost - soon - more).clamp(0.0, 1.0 - a.good);
    Done { timely: soon + more, late: r.dear * late, left: left - more }
}

pub fn ahead(d: &GameData, c: &Country) -> [f64; 5] {
    let (r, u) = (upkeep_rules(d), &c.econ.x.upkeep);
    let list: [Built; 5] = std::array::from_fn(|k| c.asset(k));
    let need: f64 = (0..5).map(|k| list[k].stock * r.restore * u.plan[k]).sum::<f64>().max(1e-12);
    let total: f64 = list.iter().map(|a| a.stock).sum::<f64>().max(1e-12);
    let level = (u.bought - c.regions.iter().flat_map(|x| (0..5).map(|k| trouble(r, k, &x.econ.assets[k], x.pop.total()))).sum::<f64>()).max(0.0) / need;
    std::array::from_fn(|k| {
        let mut a = list[k];
        let strain = u.strain(k, a.stock, r);
        for _ in 0..60 {
            turn(r, &mut a, k, strain, u.plan[k], level);
            a.stock *= 1.0 - r.scrap / 12.0;
            a.grow(u.built / 12.0 * a.stock / total);
        }
        a.condition()
    })
}

pub struct Buys { pub skill: f64, pub honest: f64 }
pub fn buys(r: &UpkeepRules, br: &BureauRules, c: &Country) -> Buys {
    let b = &c.bureaus;
    let graft = if b.ready { (1.0 + b.at("graft")) / (1.0 + b.overprice(br)) } else { 1.0 };
    Buys { skill: b.work(REGIONS).max(0.05).powf(r.skill), honest: graft }
}

fn care(st: &Stat, r: &UpkeepRules, br: &BureauRules, c: &mut Country, share: usize, effects: &[ni_core::model::climate::Effects], now: &[ni_core::model::climate::Weather]) {
    let share = c.policies[share].clamp(0.0, 1.0);
    let b = buys(r, br, c);
    let money = yearly(st, c);
    let fresh_part = (1.0 - share - c.econ.x.named.taken[0] / c.policies[st.p.spend_infrastructure].max(1e-9)).max(0.0);
    let used = usage(st, c);
    let gdp = c.econ.x.plan_gdp.max(1e-9) / c.econ.m.cpi.max(1e-9);
    let Country { regions, econ, .. } = c;
    let u = &mut econ.x.upkeep;
    for (x, v) in u.used.iter_mut().zip(used) { *x += (v - *x) / r.smooth; }
    let all: [f64; 5] = std::array::from_fn(|k| regions.iter().map(|x| x.econ.assets[k].stock).sum());
    let strain: [f64; 5] = std::array::from_fn(|k| u.strain(k, all[k], r));
    let real = b.skill * b.honest;
    let worth = money * share * real / 12.0;
    let urgent = u.urgent.min(0.5 * worth);
    u.urgent -= urgent;
    let mine = |x: &Region| x.occupied_by.is_none();
    let need: f64 = regions.iter().filter(|x| mine(x)).flat_map(|x| (0..5).map(|k| x.econ.assets[k].stock * r.restore * u.plan[k])).sum::<f64>().max(1e-12);
    let level = (worth - urgent) * 12.0 / need;
    let fresh = money * fresh_part * real;
    let total: f64 = regions.iter().filter(|x| mine(x)).flat_map(|x| x.econ.assets.iter().map(|x| x.stock)).sum::<f64>().max(1e-12);
    let (mut spare, mut timely, mut late) = (0.0, 0.0, 0.0);
    let before: Vec<(f64, f64)> = regions.iter().map(|x| (hauled(&x.econ.assets, r), u.wired(&x.econ.assets[GRID], r))).collect();
    for x in regions.iter_mut() {
        let i = x.id.i();
        let hit = 1.0 - f64::from(effects.get(i).map_or(1.0, |e| e.infra)).clamp(0.0, 1.0);
        let heat = f64::from(now.get(i).map_or(0.0, |e| e.heat)).clamp(0.0, 10.0);
        let held = !mine(x);
        for k in 0..5 {
            let a = &mut x.econ.assets[k];
            let worth = a.stock * r.restore;
            let done = turn(r, a, k, strain[k] * (1.0 + r.heat[k] * heat), u.plan[k], if held { 0.0 } else { level });
            spare += done.left * worth;
            timely += done.timely * worth;
            late += done.late * worth;
            let hit = (hit * r.flood[k]).clamp(0.0, 1.0);
            a.good *= 1.0 - hit;
            a.fair *= 1.0 - hit;
            a.broken = if a.broken < 1e-4 { 0.0 } else { a.broken * (1.0 - 1.0 / r.mend[k]) };
            a.stock *= 1.0 - r.scrap / 12.0;
        }
    }
    let built = fresh / 12.0 + spare;
    for x in regions.iter_mut().filter(|x| x.occupied_by.is_none()) { for a in &mut x.econ.assets { a.grow(built * a.stock / total); } }
    u.fresh = (fresh + 12.0 * spare) / gdp / u.fresh0.max(1e-15);
    (u.money, u.paid, u.built) = (money, money * share, money * fresh_part);
    u.bought = worth * 12.0;
    (u.timely, u.late) = (timely * 12.0, late * 12.0);
    u.bill = regions.iter().flat_map(|x| (0..5).map(|k| x.econ.assets[k].stock * r.restore * u.plan[k] * strain[k] + trouble(r, k, &x.econ.assets[k], x.pop.total()))).sum::<f64>();
    let more = (u.fresh - 1.0).clamp(0.0, 2.5);
    for (x, (haul, wire)) in regions.iter_mut().zip(before) {
        let whole = 1.0 - x.damage;
        let e = &mut x.econ;
        e.transport = ((e.transport + r.extend[0] * more / 12.0 * whole) * haul / hauled(&e.assets, r)).clamp(0.2, 2.0);
        e.power = ((e.power + r.extend[1] * more.min(1.0) / 12.0 * whole) * u.wired(&e.assets[GRID], r) / wire.max(1e-6)).clamp(0.2, 2.0);
    }
}

fn breakdowns(r: &UpkeepRules, c: &mut Country, ctx: &Ctx, date: Date) -> Vec<Event> {
    let mut rng = ctx.rng("economy.upkeep", c.id.0 as u64);
    let mut out = vec![];
    let full = c.full();
    let u = &mut c.econ.x.upkeep;
    u.list.retain(|x| date.months_since(x.date) < 24);
    for x in &mut c.regions {
        for k in 0..5 {
            let people = x.pop.total() / 1000.0;
            let a = x.econ.assets[k];
            if !rng.chance(1.0 - (-odds(r, k, &a, x.pop.total()) / 12.0).exp()) { continue; }
            let force = (r.deadly * rng.normal()).exp().min(8.0);
            let before = (hauled(&x.econ.assets, r), u.wired(&a, r));
            x.econ.assets[k].broken = (a.broken + r.hit[k] * force / people.sqrt().max(1.0)).min(r.hit_top);
            let e = &mut x.econ;
            if k == ROADS || k == RAIL { e.transport = (e.transport * before.0 / hauled(&e.assets, r)).clamp(0.2, 2.0); }
            if k == GRID { e.power = (e.power * u.wired(&e.assets[GRID], r) / before.1.max(1e-6)).clamp(0.2, 2.0); }
            let (dead, hurt) = ((r.dead[k] * force).round(), (r.hurt[k] * force).round());
            bury(x, dead);
            if hurt > 0.0 { x.ward.admit(if k == WATER { 3 } else { 2 }, hurt); }
            if k == BUILDINGS { x.ward.beds *= 1.0 - (r.hit[k] * force / people.sqrt().max(1.0)).min(0.3); }
            let cost = r.bill[k] * a.stock * force;
            u.urgent += cost;
            let id = x.id;
            u.list.push(Breakdown { date, region: id, kind: k as u8, dead, hurt, cost });
            if full { out.push(Event::new(&format!("upkeep.{}", WORKS[k]), (r.news[0] + r.news[1] * dead + 4.0 * force).min(60.0)).country(c.id).region(id).entity(E::Region(id)).args(args! {"country" => E::Country(c.id), "region" => E::Region(id), "dead" => dead, "hurt" => hurt, "poor" => a.poor()})); }
        }
    }
    let n = u.list.len();
    if n > 80 { u.list.drain(..n - 80); }
    out
}

fn bury(x: &mut Region, dead: f64) {
    if dead <= 0.0 { return; }
    let k = (dead / 1000.0 / x.pop.total().max(1e-6)).clamp(0.0, 0.01);
    for b in &mut x.pop.ages { for e in b { *e *= 1.0 - k; } }
}

pub fn ends(st: &Stat, c: &mut Country, slot: usize, kind: usize, spent: f64) {
    let u = &c.econ.x.upkeep;
    if !u.ready || spent <= 0.0 { return; }
    let worth = spent / index(st, c) / u.unit.max(1e-12);
    c.regions[slot].econ.assets[kind].grow(worth);
}
