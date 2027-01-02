use crate::stat::*;
use ni_core::{prelude::*, why::{Bill, Mix, Prices, SOURCES, Shelf, Why, mean}};

pub const SOURCE: [&str; SOURCES] = ["why.src.wages", "why.src.energy", "why.src.materials", "why.src.margin", "why.src.taxes", "why.src.abroad", "why.src.currency", "why.src.duty", "why.src.freight", "why.src.shortage", "why.src.expected", "why.src.skill", "why.rest"];
const WAGES: usize = 0;
const ENERGY: usize = 1;
const GOODS: usize = 2;
const MARGIN: usize = 3;
const TAXES: usize = 4;
const ABROAD: usize = 5;
const CURRENCY: usize = 6;
const DUTY: usize = 7;
const FREIGHT: usize = 8;
const SHORTAGE: usize = 9;
const EXPECTED: usize = 10;
const SKILL: usize = 11;
const REST: usize = 12;
pub const SECTORS: [&str; 7] = ["why.sector.farming", "why.sector.mining", "why.sector.industry", "why.sector.energy", "why.sector.construction", "why.sector.services", "why.rest"];
const USES: [&str; 6] = ["why.use.households", "why.use.government", "why.use.investment", "why.use.exports", "why.use.imports", "why.use.stocks"];
pub const SHELVES: [&str; 7] = ["why.shelf.energy", "why.shelf.food", "why.shelf.goods", "why.shelf.housing", "why.shelf.services", "why.shelf.basket", "why.rest"];
const BASKET: usize = 5;
const JOBS: [&str; 9] = ["why.jobs.farming", "why.jobs.mining", "why.jobs.industry", "why.jobs.energy", "why.jobs.construction", "why.jobs.services", "why.jobs.illegal", "why.jobs.own", "why.jobs.works"];
const RAISE: [&str; 6] = ["why.raise.prices", "why.raise.output", "why.raise.catch_up", "why.raise.shortage", "why.raise.skills", "why.raise.limit"];
const YIELD: [&str; 12] = ["why.yield.policy", "why.yield.term", "why.yield.burden", "why.yield.trust", "why.yield.default", "why.yield.debt", "why.yield.deficit", "why.yield.growth", "why.yield.base", "why.yield.bank", "why.yield.promise", "why.rest"];
const RATIO: [&str; 9] = ["why.debt.primary", "why.debt.interest", "why.debt.cash", "why.debt.currency", "why.debt.assets", "why.debt.assumed", "why.debt.relief", "why.debt.growth", "why.debt.prices"];
const YEAR: usize = 12;

pub fn shelf(st: &Stat, d: &GameData, g: usize) -> usize { if st.energy[g] { 0 } else if st.food[g] { 1 } else if d.goods[g].id == "housing" { 3 } else if d.goods[g].category == "service" { 4 } else { 2 } }

fn room<T: Clone + Default>(v: &mut Vec<T>, n: usize) { if v.len() != n { v.clear(); v.resize(n, T::default()); } }

pub fn begin(why: &mut Why, played: bool) {
    if why.off { return; }
    if played && why.prices.is_none() { why.prices = Some(Box::default()); }
    if !played && why.prices.is_some() {
        why.prices = None;
        why.trails.retain(|k, _| !k.starts_with("good.") && !k.starts_with("supply.") && !k.starts_with("shop.") && !k.starts_with("inflation:") && !k.starts_with("inflation.") && !k.starts_with("trade.out.") && !k.starts_with("trade.in."));
    }
}

pub fn shop(why: &mut Why, st: &Stat, rules: &crate::week::Rules, price: &[f64], street: &[(usize, f64)], sold: &[[f64; 2]]) {
    if why.off { return; }
    let all: f64 = sold.iter().map(|s| s[1]).sum();
    if all <= 0.0 { return; }
    why.book.basket = sold.iter().map(|s| if s[1] > 0.0 { [s[1] / all, s[0] / s[1]] } else { [0.0; 2] }).collect();
    let Some(p) = &mut why.prices else { return };
    p.seen.clone_from(&p.price);
    let retail = price[st.id.retail];
    p.till = (0..st.ng).map(|g| { let s = street.iter().find(|s| s.0 == g).map_or(0.0, |s| s.1); [(1.0 + s) * (1.0 + rules.vat[g]) + rules.excise[g], (1.0 + rules.vat[g]) * st.margin[g], price[g], retail] }).collect();
}

pub struct Made<'a> { pub coef: &'a [Vec<(usize, f64)>], pub price: &'a [f64], pub carbon: f64, pub wage: &'a [f64], pub crew: &'a [f64], pub tfp: &'a [f64], pub margin: &'a [f64], pub levy: &'a [f64], pub thrift: &'a [f64], pub ground: &'a [f64], pub rule: &'a [f64] }

pub fn bills(why: &mut Why, st: &Stat, x: &EconX, m: &Made) -> Vec<Mix> {
    let Some(p) = &mut why.prices else { return vec![] };
    let fresh = p.bills.len() != st.ni;
    room(&mut p.bills, st.ni);
    let mut out = vec![[0.0; SOURCES]; st.ni];
    for i in 0..st.ni {
        let mut b = Bill { wage: x.pay[i] * m.wage[i], skill: m.crew[i] / m.tfp[i].max(1e-9), margin: m.margin[i], levy: m.levy[i], thrift: m.thrift[i], ground: m.ground[i], rule: m.rule[i], ..Default::default() };
        for (g, a) in &m.coef[i] { let v = a * m.price[*g]; if st.energy[*g] { b.energy += v; } else { b.goods += v; } b.carbon += v * m.carbon * st.carbon(*g); }
        let old = std::mem::replace(&mut p.bills[i], b);
        if fresh { continue; }
        let sum = |b: &Bill| b.energy + b.goods + b.carbon + b.wage * b.skill + b.margin * b.levy * b.thrift;
        let all = mean(sum(&old), sum(&b));
        if all <= 0.0 { continue; }
        let s = &mut out[i];
        for (k, a, c) in [(ENERGY, old.energy, b.energy), (GOODS, old.goods, b.goods), (TAXES, old.carbon, b.carbon)] { s[k] += (c - a) / all; }
        let ln = |a: f64, c: f64| if a > 0.0 && c > 0.0 { (c / a).ln() } else { 0.0 };
        let pay = mean(old.wage * old.skill, b.wage * b.skill) / all;
        s[WAGES] += pay * ln(old.wage, b.wage);
        s[SKILL] += pay * ln(old.skill, b.skill);
        let keep = mean(old.margin * old.levy * old.thrift, b.margin * b.levy * b.thrift) / all;
        s[MARGIN] += keep * ln(old.margin, b.margin);
        s[TAXES] += keep * ln(old.levy, b.levy) + ln(old.rule, b.rule);
        s[SKILL] += keep * ln(old.thrift, b.thrift) + ln(old.ground, b.ground);
    }
    out
}

pub struct Tag { pub cost: f64, pub base: f64, pub next: f64, pub pull: f64, pub drift: f64, pub short: f64, pub rivals: f64, pub alone: bool, pub inland: f64, pub fade: f64, pub share: f64, pub lift: f64, pub rule: f64, pub mark: f64, pub goal: f64, pub price: f64, pub after: f64, pub weights: Vec<(usize, f64)> }

pub fn tag(p: &mut Prices, st: &Stat, g: usize, t: &Tag, bills: &[Mix]) {
    let n = st.ng;
    for v in [&mut p.cost, &mut p.base, &mut p.goal, &mut p.price, &mut p.was, &mut p.seen, &mut p.then] { room(v, n); }
    for v in [&mut p.landed, &mut p.abroad] { room(v, n); }
    room(&mut p.unit, n);
    room(&mut p.shelf, n);
    let home = |base: f64| if t.alone { t.inland } else { base };
    let old = p.shelf[g];
    if old.goal <= 0.0 {
        p.cost[g] = [0.0; SOURCES];
        p.base[g] = [0.0; SOURCES];
        p.cost[g][REST] = (t.cost / t.next).max(1e-12).ln();
        p.goal[g] = [0.0; SOURCES];
        p.goal[g][REST] = t.goal;
        p.price[g] = [0.0; SOURCES];
        p.price[g][REST] = t.after;
        p.was[g] = p.price[g];
        p.seen[g] = p.price[g];
        p.then[g] = p.price[g];
        p.abroad[g] = p.landed[g];
        p.shelf[g] = Shelf { home: home(t.next), inland: t.inland, share: t.share, lift: t.lift, rule: t.rule, mark: t.mark, goal: t.goal, fade: t.fade };
        return;
    }
    let all: f64 = t.weights.iter().map(|w| w.1).sum();
    let cost = &mut p.cost[g];
    if all > 0.0 && !bills.is_empty() { for (i, w) in &t.weights { for (c, b) in cost.iter_mut().zip(&bills[*i]) { *c += w / all * b; } } }
    let lost = (t.cost / t.base).max(1e-12).ln() - cost.iter().zip(&p.base[g]).map(|(c, b)| c - b).sum::<f64>();
    cost[REST] += lost;
    let mut step: Mix = std::array::from_fn(|k| t.pull * (cost[k] - p.base[g][k]));
    step[EXPECTED] += t.drift;
    step[SHORTAGE] += t.short;
    step[ABROAD] -= t.rivals;
    step[REST] += (t.next / t.base).max(1e-12).ln() - step.iter().sum::<f64>();
    for (b, s) in p.base[g].iter_mut().zip(&step) { *b += s; }

    let mut dear = [0.0; SOURCES];
    let land: f64 = p.landed[g].iter().sum();
    let fade = 0.5 * ((-old.fade).exp() + (-t.fade).exp());
    let (was, now) = (p.abroad[g], p.landed[g]);
    if land > 0.0 && was.iter().sum::<f64>() > 0.0 {
        for (k, i) in [(0, ABROAD), (1, CURRENCY), (2, DUTY), (3, FREIGHT), (4, REST)] { dear[i] += fade * (now[k] - was[k]); }
        dear[SHORTAGE] += 0.5 * (land + was.iter().sum::<f64>()) * ((-t.fade).exp() - (-old.fade).exp());
    }
    p.abroad[g] = now;
    dear[REST] += t.inland - old.inland - dear.iter().sum::<f64>();
    let next = home(t.next);
    let own: Mix = if t.alone { dear } else { let k = mean(old.home, next); let mut v = step.map(|s| s * k); v[REST] += next - old.home - v.iter().sum::<f64>(); v };
    let share = 0.5 * (old.share + t.share);
    let mut core: Mix = std::array::from_fn(|k| (1.0 - share) * own[k] + share * dear[k]);
    core[ABROAD] += (t.share - old.share) * 0.5 * (t.inland + old.inland - next - old.home);
    let blend = |h: f64, i: f64, m: f64| (1.0 - m) * h + m * i;
    let (a, b) = (blend(old.home, old.inland, old.share), blend(next, t.inland, t.share));
    let (whole, part) = (mean(old.goal, t.goal), mean(a, b));
    let mut aim = if part > 0.0 { core.map(|v| v / part * whole) } else { [0.0; SOURCES] };
    aim[SHORTAGE] += whole * (t.lift - old.lift);
    aim[TAXES] += whole * (t.rule / old.rule).max(1e-12).ln();
    aim[MARGIN] += whole * (t.mark / old.mark).max(1e-12).ln();
    aim[REST] += t.goal - old.goal - aim.iter().sum::<f64>();
    let ruled = t.price - p.price[g].iter().sum::<f64>();
    p.price[g][TAXES] += ruled;
    let k = crate::week::FOLLOW;
    let free = t.price * t.drift.exp() * (1.0 - k) + k * t.goal;
    for i in 0..SOURCES { p.goal[g][i] += aim[i]; p.price[g][i] += k * (p.goal[g][i] - p.price[g][i]); }
    p.price[g][EXPECTED] += (1.0 - k) * t.price * (t.drift.exp() - 1.0);
    p.price[g][TAXES] += t.after - free;
    let lost = t.after - p.price[g].iter().sum::<f64>();
    p.price[g][REST] += lost;
    p.shelf[g] = Shelf { home: next, inland: t.inland, share: t.share, lift: t.lift, rule: t.rule, mark: t.mark, goal: t.goal, fade: t.fade };
}

pub fn land(p: &mut Prices, st: &Stat, g: usize, coin: f64, bill: f64, duty: f64, freight: f64, landed: f64) {
    room(&mut p.unit, st.ng);
    for v in [&mut p.landed, &mut p.abroad] { room(v, st.ng); }
    let old = p.unit[g];
    let price = bill / coin.max(1e-12);
    if old[1] <= 0.0 { p.unit[g] = [price, coin, duty, freight, 0.0]; p.landed[g] = [bill, 0.0, duty, freight, landed - bill - duty - freight]; return; }
    let turn = old[4] + mean(old[0] * old[1], bill) * (coin / old[1]).max(1e-12).ln();
    p.unit[g] = [price, coin, duty, freight, turn];
    let was = p.landed[g];
    let goal = [bill - turn, turn, duty, freight, 0.0];
    let mut now: [f64; 5] = std::array::from_fn(|k| 0.5 * was[k] + 0.5 * goal[k]);
    now[4] += landed - now.iter().sum::<f64>();
    p.landed[g] = now;
}

pub fn flow(why: &mut Why, st: &Stat, g: usize, side: usize, v: f64) {
    if why.off || v == 0.0 { return; }
    room(&mut why.book.flows, st.ng);
    why.book.flows[g][side] += v;
}
pub fn came(p: &mut Prices, st: &Stat, by: &[(u16, u16, f64, f64, f64)]) {
    room(&mut p.from, st.ng);
    for (e, g, q, _, _) in by { if !st.illegal[*g as usize] { *p.from[*g as usize].entry(*e).or_default() += q; } }
}

fn blank<const N: usize>(v: &[f64; N]) -> bool { v.iter().all(|x| *x == 0.0) }

pub fn stats(st: &Stat, d: &GameData, c: &mut Country) {
    if c.why.off { return; }
    let played = c.human();
    let Country { regions, econ, why, .. } = c;
    begin(why, played);
    growth(why, econ);
    jobs(why, st, econ, regions);
    wages(why, st, econ);
    prices(why, st, d, econ);
}

fn growth(why: &mut Why, econ: &Econ) {
    let (x, m) = (&econ.x, &econ.m);
    let n = x.gdp_real_months.len();
    let (nominal, real) = (x.gdp_months.last().copied().unwrap_or(0.0), x.gdp_real_months.last().copied().unwrap_or(0.0));
    let mut made = std::mem::take(&mut why.book.made);
    if blank(&made) { made[6] = real; }
    let flat = [x.final_use[0], x.final_use[1], x.final_use[2], x.month_exports, -x.month_imports];
    let mut uses = [0.0; 6];
    uses[..5].copy_from_slice(&flat);
    uses[5] = nominal - flat.iter().sum::<f64>();
    let fresh = why.book.real.is_empty();
    for _ in 0..if fresh { n } else { 1 } { why.book.real.push_back(made); why.book.uses.push_back(uses); }
    while why.book.real.len() > n { why.book.real.pop_front(); why.book.uses.pop_front(); }
    fn fit<const N: usize>(list: &mut std::collections::VecDeque<[f64; N]>, to: &[f64]) {
        let skip = to.len() - list.len();
        for (v, t) in list.iter_mut().zip(&to[skip..]) { let s: f64 = v.iter().sum(); if s.abs() > 1e-12 { v.iter_mut().for_each(|x| *x *= t / s); } else { v[N - 1] = *t; } }
    }
    fit(&mut why.book.real, &x.gdp_real_months);
    fit(&mut why.book.uses, &x.gdp_real_months);
    fn split<const N: usize>(list: &std::collections::VecDeque<[f64; N]>) -> [f64; N] {
        let n = list.len();
        let base: f64 = list.range(n.saturating_sub(2 * YEAR)..n.saturating_sub(YEAR)).flatten().sum::<f64>().max(1e-9);
        std::array::from_fn(|k| (list.range(n.saturating_sub(YEAR)..).map(|v| v[k]).sum::<f64>() - list.range(n.saturating_sub(2 * YEAR)..n.saturating_sub(YEAR)).map(|v| v[k]).sum::<f64>()) / base)
    }
    if n < 2 * YEAR || !m.growth.is_finite() { return; }
    let (by, use_) = (split(&why.book.real), split(&why.book.uses));
    why.levels("growth", SECTORS.into_iter().zip(by));
    why.levels("growth:use", USES.into_iter().zip(use_));
}

pub fn office(st: &Stat, c: &mut Country) { let k = st.p.public_wages; let (old, now) = (c.econ.x.policy_prev[k], c.policies[k]); if old > 0.0 && now > 0.0 { c.why.book.office = (now / old).ln(); } }

fn jobs(why: &mut Why, st: &Stat, econ: &Econ, regions: &[Region]) {
    let mut now = vec![0.0; JOBS.len()];
    for p in &econ.plants { now[st.sec[p.industry.i()] as usize] += p.workers; }
    for r in regions { now[7] += r.econ.own.people[0] + r.econ.own.people[1]; now[8] += r.econ.works; }
    let people: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(15, 65)).sum();
    let hands = [people, econ.x.labor_force / people.max(1e-9)];
    let (old, was) = (std::mem::replace(&mut why.book.jobs, now.clone()), std::mem::replace(&mut why.book.hands, hands));
    if old.is_empty() || was[0] <= 0.0 { return; }
    let (a, b) = (was[0] * was[1], hands[0] * hands[1]);
    if a <= 0.0 || b <= 0.0 { return; }
    for (k, (o, n)) in old.iter().zip(&now).enumerate() { why.add("unemployment", JOBS[k], None, -(n - o) * 0.5 * (1.0 / a + 1.0 / b)); }
    let less = 0.5 * (old.iter().sum::<f64>() + now.iter().sum::<f64>()) * (1.0 / a - 1.0 / b);
    let ln = (b / a).ln();
    if ln.abs() < 1e-12 { return; }
    why.add("unemployment", "why.jobs.people", None, less * (hands[0] / was[0]).ln() / ln);
    why.add("unemployment", "why.jobs.seeking", None, less * (hands[1] / was[1]).ln() / ln);
}

fn wages(why: &mut Why, st: &Stat, econ: &Econ) {
    let pay = std::mem::take(&mut why.book.pay);
    let raise = std::mem::take(&mut why.book.raise);
    let mut staff = [0.0; 7];
    for p in &econ.plants { staff[st.sec[p.industry.i()] as usize] += p.workers; }
    let all: f64 = staff.iter().sum::<f64>().max(1e-9);
    let now: Vec<[f64; 2]> = (0..7).map(|k| [staff[k] / all, if staff[k] > 0.0 { pay[k] / staff[k] * 1000.0 } else { 0.0 }]).collect();
    let old = std::mem::replace(&mut why.book.wages, now.clone());
    let mean_of = |v: &[[f64; 2]]| v.iter().map(|x| x[0] * x[1]).sum::<f64>();
    let bill: f64 = pay[..7].iter().sum();
    let office = std::mem::replace(&mut why.book.office, 0.0);
    if old.len() != 7 || bill <= 0.0 { return; }
    let whole = mean(mean_of(&old), mean_of(&now));
    let mid = 0.5 * (mean_of(&old) + mean_of(&now));
    let moved: f64 = old.iter().zip(&now).map(|(o, n)| (n[0] - o[0]) * (0.5 * (n[1] + o[1]) - mid)).sum();
    why.add("wage", "why.raise.jobs", None, moved);
    for (k, v) in raise.iter().enumerate() { why.add("wage", RAISE[k], None, v * whole); }
    if office != 0.0 { why.add("wage", "why.raise.office", econ.x.policy_cause[st.p.public_wages], office * pay[7] / bill * whole); }
}

fn prices(why: &mut Why, st: &Stat, d: &GameData, econ: &Econ) {
    let x = &econ.x;
    let now = why.book.basket.clone();
    let old = std::mem::replace(&mut why.book.shelf, now.clone());
    let level = std::mem::replace(&mut why.book.level, x.cpi_now);
    let n = x.cpi_months.len();
    let past = x.cpi_months[n.saturating_sub(13)].max(1e-9);
    if now.is_empty() || old.len() != now.len() {
        why.levels("inflation", [("why.shelf.before", econ.m.inflation)]);
        if why.prices.is_some() { why.levels("inflation:source", [("why.shelf.before", econ.m.inflation)]); }
        if let Some(p) = &mut why.prices { p.then.clone_from(&p.seen); p.shop.clone_from(&p.till); for (g, v) in now.iter().enumerate().filter(|v| v.1[0] > 0.0) { why.say(&format!("shop.{}", d.goods[g].id), v[1]); } }
        return;
    }
    let mid = 0.5 * (level + x.cpi_now);
    let mut by = [0.0; 7];
    let mut rises = vec![0.0; st.ng];
    for g in 0..st.ng {
        let ([s0, r0], [s1, r1]) = (old[g], now[g]);
        let (r0, r1) = (if s0 > 0.0 { r0 } else { r1 }, if s1 > 0.0 { r1 } else { r0 });
        rises[g] = 0.5 * (s0 + s1) * (r1 - r0);
        by[shelf(st, d, g)] += rises[g];
        by[BASKET] += (0.5 * (r0 + r1) - mid) * (s1 - s0);
    }
    by[6] = x.cpi_now - level - by.iter().sum::<f64>();
    let last = &mut why.book.rises;
    last.push_back(by);
    while last.len() > YEAR { last.pop_front(); }
    let mut sums: [f64; 7] = std::array::from_fn(|k| last.iter().map(|v| v[k]).sum::<f64>() / past);
    let known: f64 = sums.iter().sum();
    let before = if last.len() < YEAR { econ.m.inflation - known } else { sums[6] += econ.m.inflation - known; 0.0 };
    why.levels("inflation", SHELVES.into_iter().zip(sums).chain([("why.shelf.before", before)]));
    let Some(p) = &mut why.prices else { return };
    let mut mix = [0.0; SOURCES];
    let mut shop: Vec<(usize, Mix)> = vec![];
    if p.seen.len() == st.ng && p.then.len() == st.ng && p.shop.len() == st.ng && p.till.len() == st.ng && x.cpi_base.len() == st.ng {
        let retail: Mix = std::array::from_fn(|k| p.seen[st.id.retail][k] - p.then[st.id.retail][k]);
        for g in 0..st.ng {
            let share = 0.5 * (old[g][0] + now[g][0]) / x.cpi_base[g].max(1e-9);
            if share <= 0.0 { continue; }
            let ([a0, b0, p0, q0], [a1, b1, p1, q1]) = (p.shop[g], p.till[g]);
            let mut part: Mix = std::array::from_fn(|k| share * (0.5 * (a0 + a1) * (p.seen[g][k] - p.then[g][k]) + 0.5 * (b0 + b1) * retail[k]));
            part[TAXES] += share * ((a1 - a0) * 0.5 * (p0 + p1) + (b1 - b0) * 0.5 * (q0 + q1));
            part[REST] += rises[g] - part.iter().sum::<f64>();
            for (m, v) in mix.iter_mut().zip(part) { *m += v; }
            let half = 0.5 * (old[g][0] + now[g][0]);
            shop.push((g, part.map(|v| v / half)));
        }
    } else { mix[REST] = rises.iter().sum(); }
    p.then.clone_from(&p.seen);
    p.shop.clone_from(&p.till);
    p.year.push_back(mix);
    p.goods.push_back(rises);
    while p.year.len() > YEAR { p.year.pop_front(); }
    while p.goods.len() > YEAR { p.goods.pop_front(); }
    let source: Mix = std::array::from_fn(|k| p.year.iter().map(|v| v[k]).sum::<f64>() / past);
    let goods: Vec<f64> = (0..st.ng).map(|g| p.goods.iter().map(|v| v[g]).sum::<f64>() / past).collect();
    let basket = (last_sum(&why.book.rises, BASKET)) / past;
    let gone = econ.m.inflation - source.iter().sum::<f64>() - basket;
    why.levels("inflation:source", SOURCE.into_iter().zip(source).chain([(SHELVES[BASKET], basket), ("why.shelf.before", gone)]));
    for (g, part) in shop {
        let name = format!("shop.{}", d.goods[g].id);
        for (k, v) in SOURCE.iter().zip(part) { why.add(&name, k, None, v); }
        why.say(&name, if now[g][0] > 0.0 { now[g][1] } else { old[g][1] });
    }
    for k in 0..5 {
        let list: Vec<(String, f64)> = (0..st.ng).filter(|g| shelf(st, d, *g) == k && goods[*g] != 0.0).map(|g| (format!("good.{}", d.goods[g].id), goods[g])).collect();
        let name = format!("inflation.{}", SHELVES[k].trim_start_matches("why.shelf."));
        why.say(&name, list.iter().map(|v| v.1).sum());
        why.levels(&name, list.iter().map(|v| (v.0.as_str(), v.1)));
    }
}
fn last_sum(v: &std::collections::VecDeque<[f64; 7]>, k: usize) -> f64 { v.iter().map(|x| x[k]).sum() }

pub fn raise(why: &mut Why, use_: &[f64; 3], wage: &[f64; 3], parts: [[f64; 6]; 3]) {
    if why.off { return; }
    let all: f64 = use_.iter().zip(wage).map(|(a, b)| a * b).sum::<f64>().max(1e-12);
    for (k, p) in parts.iter().enumerate() { for (r, v) in why.book.raise.iter_mut().zip(p) { *r += v * use_[k] * wage[k] / all; } }
}

pub fn bond(why: &mut Why, before: [f64; 2], after: [f64; 2], goal: [f64; 3], base: f64, risk: [f64; 3], since: [f64; 3], pace: [f64; 2], calm: f64) {
    if why.off { return; }
    let b = &mut why.book;
    let want = [risk[0], risk[1], risk[2], since[0], since[1], since[2], base];
    if b.spread.len() != want.len() + 1 { b.spread = want.to_vec(); b.spread.push(before[1] - want.iter().sum::<f64>()); }
    b.spread[7] += before[1] - b.spread.iter().sum::<f64>();
    for (v, w) in b.spread.iter_mut().zip(want.into_iter().chain([0.0])) { *v += pace[0] * (w - *v); }
    b.spread[7] += after[1] - b.spread.iter().sum::<f64>();
    let aim: Vec<f64> = [goal[0], goal[1]].into_iter().chain(b.spread[..7].iter().copied()).chain([goal[2], 0.0, b.spread[7]]).collect();
    if b.yields.len() != YIELD.len() { b.yields.clone_from(&aim); b.yields[11] += before[0] - aim.iter().sum::<f64>(); }
    b.yields[10] += before[0] - b.yields.iter().sum::<f64>();
    for (v, w) in b.yields.iter_mut().zip(&aim) { *v += pace[1] * (w - *v); }
    b.yields[11] += after[0] - b.yields.iter().sum::<f64>();
    let (spread, yields) = (b.spread.clone(), b.yields.clone());
    let split = |v: f64| [("why.yield.trust", v * calm), ("why.yield.faith", v * (1.0 - calm))];
    let (lent, held) = (split(spread[1]), split(yields[3]));
    let whole = |k: &&str| *k != YIELD[3];
    why.levels("spread", YIELD[2..9].iter().copied().chain([ni_core::why::REST]).zip(spread).filter(|x| whole(&x.0)).chain(lent));
    why.say("spread", after[1]);
    why.levels("bond_yield", YIELD.into_iter().zip(yields).filter(|x| whole(&x.0)).chain(held));
}

pub fn barrier(w: &World, from: CountryId, to: CountryId) -> Option<CauseId> {
    let of = |e: u16| w.region_loc.get(e as usize).map(|x| x.0);
    let shut = w.borders.shut.iter().filter_map(|(e, v)| {
        let e = w.network.edges.get(*e as usize)?;
        let ends = [of(e.a)?, of(e.b)?];
        (ends.contains(&from) || ends.contains(&to)).then_some(v)
    }).flatten().filter(|s| matches!(s.kind, ShutKind::Goods | ShutKind::Pipes | ShutKind::Crossing | ShutKind::Protest)).filter_map(|s| Some((s.since, s.cause?)));
    let orders = w.borders.live().filter(|o| matches!(o.matter, Lane::Goods | Lane::Pipes | Lane::Transit | Lane::Ports) && [(from, to), (to, from)].iter().any(|(a, b)| o.by == *a && o.on.is_none_or(|x| x == *b))).filter_map(|o| Some((o.since, o.cause?)));
    shut.chain(orders).max_by_key(|x| (x.0, x.1.0)).map(|x| x.1)
}
fn banned(d: &GameData, w: &World, from: CountryId, to: CountryId, g: usize) -> Option<CauseId> {
    let hits = |c: CountryId, o: CountryId| w.country(c).measures.iter().filter(move |m| match &m.op {
        LawOp::Embargo { country, good, on: true } => d.find_country(country) == Some(o) && good.as_ref().is_none_or(|k| d.find_good(k).is_some_and(|x| x.i() == g)),
        LawOp::ExportBan { good, on: true } => c == from && d.find_good(good).is_some_and(|x| x.i() == g),
        _ => false,
    }).map(|m| (m.since, m.cause));
    hits(from, to).chain(hits(to, from)).max_by_key(|x| (x.0, x.1.0)).map(|x| x.1)
}

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    let mut whys: Vec<Why> = w.countries.iter_mut().map(|c| std::mem::take(&mut c.why)).collect();
    let world = &*w;
    rayon::prelude::ParallelIterator::for_each(rayon::prelude::IndexedParallelIterator::zip(rayon::prelude::IntoParallelRefMutIterator::par_iter_mut(&mut whys), rayon::prelude::IntoParallelRefIterator::par_iter(&world.countries)), |(why, c)| {
        if why.off || !c.alive() { return; }
        public(why, c);
        trade(why, st, d, c);
        coin(why, c);
        supply(why, st, d, world, c);
    });
    for (c, y) in w.countries.iter_mut().zip(whys) { c.why = y; }
}

fn public(why: &mut Why, c: &Country) {
    let (m, x) = (&c.econ.m, &c.econ.x);
    let y = m.gdp.max(1e-9);
    let lines: Vec<(String, f64)> = x.budget.revenue.iter().map(|i| (format!("budget.{}", i.key), i.year)).chain(x.budget.spending.iter().map(|i| (format!("budget.{}", i.key), -i.year))).collect();
    why.levels("balance", lines.iter().map(|v| (v.0.as_str(), v.1)));
    why.levels("balance_gdp", lines.iter().map(|v| (v.0.as_str(), v.1 / y)));

    let o = &x.owing;
    let run = if o.known { let cash = c.econ.ledger.balance(c.econ.gov) - o.cash; let r = &o.run; let debt = m.debt - o.debt; [debt - cash - r.currency - r.assets - r.assumed + r.relief, 0.0, cash, r.currency, r.assets, r.assumed, -r.relief, 0.0] } else { [0.0; 8] };
    let old = std::mem::replace(&mut why.book.owed, run);
    let interest: f64 = x.budget.spending.iter().filter(|i| i.key.starts_with("bond_i")).map(|i| i.month).sum();
    let k = &o.month;
    let shut = [k.deficit - interest, interest, k.cash, k.currency, k.assets, k.assumed, -k.relief];
    let was = std::mem::replace(&mut why.book.scale, [m.debt, m.gdp_real, m.gdp]);
    if was[2] <= 0.0 || !o.known || o.past.is_empty() { return; }
    let moves: Vec<f64> = (0..7).map(|i| shut[i] + run[i] - old[i]).collect();
    for (key, v) in RATIO.iter().zip(&moves) { why.add("debt", key, None, *v); why.add("debt_gdp", key, None, v / y); }
    let (real, price) = ((m.gdp_real / was[1].max(1e-9)).max(1e-9).ln(), (m.gdp / m.gdp_real.max(1e-9) * was[1] / was[2]).max(1e-9).ln());
    let turn = if (real + price).abs() < 1e-12 { 1.0 } else { ((real + price).exp() - 1.0) / (real + price) };
    why.add("debt_gdp", RATIO[7], None, -was[0] / y * turn * real);
    why.add("debt_gdp", RATIO[8], None, -was[0] / y * turn * price);
    why.levels("policy_rate", x.cur.reasons.iter().map(|r| (r.0.as_str(), r.1)));
}

fn trade(why: &mut Why, st: &Stat, d: &GameData, c: &Country) {
    let m = &c.econ.m;
    let flows = std::mem::take(&mut why.book.flows);
    if flows.len() != st.ng { return; }
    let b = &mut why.book;
    let fresh = b.trade.len() != st.ng;
    if fresh { b.trade = flows.clone(); } else { for (t, f) in b.trade.iter_mut().zip(&flows) { for k in 0..2 { t[k] += f[k] - t[k] / 12.0; } } }
    for (k, to) in [m.exports, m.imports].into_iter().enumerate() { let s: f64 = b.trade.iter().map(|t| t[k]).sum(); if s > 0.0 { for t in &mut b.trade { t[k] *= to / s; } } }
    let year = b.trade.clone();
    let fx = m.fx.max(1e-12);
    let name = |g: usize, k: usize| format!("trade.{}.{}", ["out", "in"][k], d.goods[g].category);
    let list: Vec<(String, String, f64)> = (0..st.ng).flat_map(|g| (0..2).map(move |k| (g, k))).filter(|(g, k)| year[*g][*k] != 0.0).map(|(g, k)| (name(g, k), format!("good.{}", d.goods[g].id), year[g][k] / fx * [1.0, -1.0][k])).collect();
    why.levels("trade.balance", list.iter().map(|v| (v.0.as_str(), v.2)));
    let paid = year[st.id.hospitality][0] / fx;
    why.say("visitors", paid);
    why.follow("visitors", crate::visits::PULLS.into_iter().zip(c.econ.x.visit.draw), crate::trade::pace(d), paid);
    if why.prices.is_none() { return; }
    let mut names: Vec<&String> = list.iter().map(|v| &v.0).collect();
    names.sort();
    names.dedup();
    for n in names {
        why.say(n, list.iter().filter(|v| v.0 == *n).map(|v| v.2).sum());
        why.levels(n, list.iter().filter(|v| v.0 == *n).map(|v| (v.1.as_str(), v.2)));
    }
}

fn coin(why: &mut Why, c: &Country) {
    let steps = std::mem::take(&mut why.book.coin);
    let now = c.econ.m.fx;
    let Some(old) = why.trail("fx").value else { return };
    if (now - old).abs() < 1e-15 { return; }
    let k = mean(old, now);
    for (key, v) in &steps { why.add("fx", key, None, v * k); }
}

fn supply(why: &mut Why, st: &Stat, d: &GameData, w: &World, c: &Country) {
    let Some(p) = &mut why.prices else { return };
    if p.price.len() != st.ng { return; }
    let (now, was) = (p.price.clone(), std::mem::replace(&mut p.was, p.price.clone()));
    let from = std::mem::take(&mut p.from);
    for g in (0..st.ng).filter(|g| !st.illegal[*g]) {
        let id = &d.goods[g].id;
        let name = format!("good.{id}");
        why.say(&name, c.econ.price[g]);
        for k in 0..REST { why.add(&name, SOURCE[k], None, now[g][k] - was[g][k]); }
        let name = format!("supply.{id}");
        let map = from.get(g);
        if map.is_none_or(|m| m.is_empty()) && !why.trails.contains_key(&name) { continue; }
        let list: Vec<(String, f64)> = map.into_iter().flatten().map(|(k, v)| (EntityRef::Country(CountryId(*k)).to_string(), *v)).collect();
        why.say(&name, list.iter().map(|v| v.1).sum());
        why.levels(&name, list.iter().map(|v| (v.0.as_str(), v.1)));
        let t = why.trail(&name);
        let size: f64 = t.level.iter().sum::<f64>() + t.now.iter().map(|v| v.abs()).sum::<f64>();
        let hurt: Vec<(usize, CountryId)> = t.now.iter().enumerate().filter(|v| *v.1 < -0.005 * size).filter_map(|(i, _)| t.keys[i].1.is_none().then(|| t.keys[i].0.parse::<EntityRef>().ok()).flatten().and_then(|e| if let EntityRef::Country(k) = e { Some((i, k)) } else { None })).collect();
        for (i, k) in hurt {
            let Some(cause) = banned(d, w, k, c.id, g).or_else(|| barrier(w, k, c.id)) else { continue };
            let t = why.trail(&name);
            let (key, v) = (t.keys[i].0.clone(), std::mem::take(&mut t.now[i]));
            t.add(&key, Some(cause), v);
        }
    }
}
