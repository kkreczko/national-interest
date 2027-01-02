use crate::{firms::{self, Env, Out, Remit}, money, net, shadow, stat::*, state::{self, SLOW}, trade, week};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;

fn env(b: &Debt, d: &GameData, w: &World) -> Env {
    let all: f64 = w.countries.iter().map(|c| c.econ.m.gdp_real).sum::<f64>().max(1e-9);
    let avg = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) * c.econ.m.gdp_real).sum::<f64>() / all;
    let top = crate::growth::frontier(d, w);
    let know = avg(&|c| c.econ.x.score0);
    Env { date: w.date, world_price: avg(&|c| (c.econ.m.cpi / c.econ.x.ext_value.max(1e-12)).ln().clamp(-3.0, 3.0)), world_infl: avg(&|c| c.econ.m.inflation.min(0.3)), world_real: avg(&|c| c.econ.m.policy_rate.min(0.3) - c.econ.x.expected.min(0.3)), world_score: know.max(1e-6), frontier: top.0, edge: top.1, dollar: money::dollar_yield(b, w) }
}

pub fn weeks(st: &Stat, w: &mut World, ctx: &Ctx, frozen: bool) {
    let (d, date) = (ctx.data, w.date);
    let sky: Vec<Vec<ni_core::model::climate::Effects>> = w.countries.iter().map(|c| if frozen || w.climate.calm { vec![] } else { c.regions.iter().map(|r| w.climate.effect(r.id)).collect() }).collect();
    if !frozen { trade::parity(st, w); }
    if w.week == 0 { for c in &mut w.countries { crate::army::open(&mut c.econ.x.army, st.ng); } }
    if !frozen { for c in &mut w.countries { let played = c.human(); crate::why::begin(&mut c.why, played); } }
    w.countries.par_iter_mut().zip(&sky).for_each(|(c, sky)| {
        let stock = (0..st.ng).map(|g| if st.storable[g] { c.regions.iter().map(|r| r.econ.stock[g]).sum() } else { 0.0 }).collect();
        if !frozen { state::freed(c); }
        c.econ.x.book = GoodsBook { stock, made: vec![0.0; st.ng], imported: vec![0.0; st.ng], used: vec![0.0; st.ng], exported: vec![0.0; st.ng], lost: vec![0.0; st.ng] };
        week::week(st, d, c, sky, date, frozen);
    });
    let bans = trade::Bans::new(d, w);
    trade::ship(st, d, w, &bans, frozen);
    trade::order(st, d, w, &bans, !frozen && w.week == 0);
}

fn consumption_plan(c: &mut Country, target_month: f64) {
    let Country { regions, econ, .. } = c;
    const SAVE: [f64; 10] = [0.8, 0.5, 0.5, 1.4, 1.9, 1.0, 2.4, 0.1, 0.5, 0.0];
    let (mut all, mut heavy) = (0.0, 0.0);
    for r in regions.iter().filter(|r| r.occupied_by.is_none()) { for k in 0..10 { let s = r.econ.steady[k].max(0.0); all += s; heavy += s * SAVE[k]; } }
    let rate = if heavy > 0.0 { ((all - target_month) / heavy).clamp(-0.8, 0.38) } else { 0.0 };
    let fit = target_month / (all - rate * heavy).max(1e-9);
    for r in regions.iter_mut() {
        if r.occupied_by.is_some() { r.econ.plan = [0.0; 10]; continue; }
        for k in 0..10 {
            let s = r.econ.steady[k].max(0.0);
            let want = s * (1.0 - rate * SAVE[k]) * fit;
            let wealth = econ.ledger.balance(r.groups[k].acc) + r.econ.bonds[k];
            r.econ.plan[k] = want / 4.0;
            r.econ.nest[k] = if s > 1e-12 { ((1.0 - want / s) / SLOW + wealth / s).clamp(-30.0, 60.0) } else { 0.0 };
        }
    }
}

pub fn tune(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    for c in &mut w.countries {
        let x = &mut c.econ.x;
        x.hh_rate = state::fisher(c.econ.m.loan_rate, x.expected);
        x.month_wages = c.econ.m.wage / 1000.0;
        x.friction = (0.65 * c.econ.m.unemployment).clamp(0.005, 0.04);
        let def = &d.countries[c.id.i()];
        let people = def.ind("birth_rate") - def.ind("death_rate") + def.ind("net_migration") / def.ind("population").max(1.0);
        x.growth_gap = def.ind("growth") - people.clamp(-0.01, 0.03);
        x.crowd = people.clamp(-0.01, 0.03);
        x.ext_value = 1.0;
        x.value = 1.0;
        x.part_wage = 1.0;
        let flow = c.econ.m.gdp * d.countries[c.id.i()].ind("priv_cons").clamp(0.3, 0.95) / 12.0;
        let n: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| r.groups.iter().map(|g| g.size)).sum::<f64>().max(1e-9);
        x.hh_ratio = x.hh_loans / (flow * 12.0 * 1.05);
        let loans = x.hh_loans;
        for r in &mut c.regions { if r.occupied_by.is_some() { continue; } for k in 0..10 { let g = &mut r.groups[k]; r.econ.plan[k] = flow * g.size / n / 4.0; g.debt = loans * g.size / n; } }
        state::spending(st, d, c, true);
        state::infrastructure(st, d, c, true);
    }
    const ROUNDS: usize = 9;
    const OWNERS: usize = 3;
    for round in 0..ROUNDS {
        let held: Vec<Vec<f64>> = w.countries.iter().map(|c| c.econ.x.pool.clone()).collect();
        for k in 0..4 {
            weeks(st, w, ctx, true);
            if round == 0 && k < 2 { for c in &mut w.countries { let x = &mut c.econ.x; let fee = c.econ.price[st.id.freight]; let paid = x.import_freight.iter().sum::<f64>(); let limit = (0.45 * x.dem0[st.id.freight] * fee).min(0.2 * x.import_bill.iter().sum::<f64>()); let k = if paid > 0.0 { (limit / paid).min(1.0) } else { 1.0 }; x.haul *= k; x.freight_abroad = paid * k / fee; fit_freight(st, d, x, 1.0); x.logistics = x.logistics0; } }
            for c in &mut w.countries {
                let Country { regions, econ, .. } = c;
                for g in 0..st.ng { let mu = econ.x.mu[g]; econ.price[g] = ((1.0 - mu) * econ.x.pd[g] + mu * econ.x.landed[g]) * week::ruled(st, &econ.x, g) * (1.0 + week::mark(&econ.x, g, econ.price[g])); for r in regions.iter_mut() { r.econ.price[g] = econ.price[g]; } }
            }
        }
        let e = env(&st.debt, d, w);
        for c in &mut w.countries { c.econ.x.world_real0 = e.world_real; }
        let origins = w.market.origins.clone();
        let stakes = crate::holdings::stakes(w);
        let mut outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
            let def = &d.countries[c.id.i()];
            let mut out = Out { origins: origins.clone(), stakes: stakes[c.id.i()].clone(), ..Default::default() };
            let mut rng = ctx.rng("economy.tune", c.id.0 as u64);
            if round + 1 < ROUNDS { fit_capacity(st, d, c, round); }
            if round > 0 { fit_jobs(st, d, c); }
            crate::books::settle(c);
            state::stats(st, c, true);
            let bank = c.econ.ledger.balance(c.econ.bank);
            firms::run(st, d, c, &mut out, true, &mut rng);
            state::households(st, c, true, 0.0);
            let home: f64 = c.regions.iter().map(|r| r.econ.own.cash[2]).sum();
            crate::own::month(st, d, c, true);
            if (1..6).contains(&round) { crate::own::fit(c); }
            state::budget(st, c, true, &mut out);
            state::bank_share(st, c, bank);
            let x = &mut c.econ.x;
            let gdp = if round < 4 { x.gdp0 } else { (x.va_month.iter().sum::<f64>() + x.product_tax) * 12.0 };
            let find = |v: &[BudgetItem], k: &str| v.iter().find(|i| i.key == k).map_or(0.0, |i| i.month);
            let rev: f64 = x.budget.revenue.iter().map(|i| i.month).sum::<f64>() * 12.0 - find(&x.budget.revenue, "fees") * 12.0 - find(&x.budget.revenue, "support_received") * 12.0;
            let target = crate::calib::budget(def)[0] * gdp;
            let taxes = rev - find(&x.budget.revenue, "dividends") * 12.0;
            let k = ((target - (rev - taxes)).max(0.1 * target) / taxes.max(1e-9)).clamp(0.4, 2.5);
            let want = x.tax_effort * k;
            x.tax_effort = want.clamp(0.02, 0.97);
            let more = (want / 0.97).clamp(0.9, 1.15);
            for (r, b) in x.reach.iter_mut().zip([1.5, 1.6, 1.5, 1.3]) { *r = (*r * more).clamp(b, 1.3 * b); }
            if round > 5 {} else if x.other_rev > 0.03 { x.reach[5] = (x.reach[5] * 1.3).min(6.0); } else if x.other_rev < 0.01 { x.reach[5] = (x.reach[5] * 0.9).max(1.0); }
            x.other_rev = ((target - rev - taxes * (k.min(1.0) - 1.0)) / gdp).max(0.0) * 0.7 + x.other_rev * 0.3;
            let paid: f64 = ["pensions", "unemployment", "children", "social"].iter().map(|k| find(&x.budget.spending, k)).sum::<f64>() * 12.0;
            let other: f64 = x.budget.spending.iter().map(|i| i.month).sum::<f64>() * 12.0 - paid - find(&x.budget.spending, "other_transfers") * 12.0;
            let over = other + 0.01 * gdp - crate::calib::budget(def)[1] * gdp;
            let interest = (find(&x.budget.spending, "bond_interest") + find(&x.budget.spending, "bond_interest_home") + find(&x.budget.spending, "bond_indexation")) * 12.0;
            if round >= 3 && over > 0.0 && interest > 0.0 { let k = (1.0 - over / interest).clamp(0.7, 1.0).max(0.2 / x.cheap[0].max(0.2)); x.cheap[0] *= k; x.avg_yield *= k; x.owing.hard *= k; }
            let room = (crate::calib::budget(def)[1] * gdp - other).max(0.01 * gdp);
            let cov = (x.welfare_cov * (room / paid.max(1e-9)).clamp(0.3, 3.0)).clamp(0.04, 1.6);
            x.other_exp = (room - paid * cov / x.welfare_cov.max(1e-9)).max(0.0) / gdp;
            x.welfare_cov = cov;
            let basic = def.ind("priv_cons").max(0.2) * x.gdp0 / 12.0;
            consumption_plan(c, (basic - home).max(0.2 * basic));
            state::spending(st, d, c, true);
            out
        }).collect();
        settle(st, w, ctx.data, &e, &mut outs, true);
        if round == OWNERS { crate::holdings::assign(st, w, d); }
        if round + 1 < ROUNDS { for r in &mut w.trade.flow { r.fill(0.0); } } else { for r in &mut w.trade.flow { r.iter_mut().for_each(|v| *v *= 12.0); } }
        if round > 3 { stock_pools(st, w, &held); }
        if round + 1 == ROUNDS { for c in &mut w.countries { crate::own::anchor(st, d, c); crate::supply::offered(st, d, c); crate::supply::floor(st, d, c); } finish(st, w, ctx); money::positions(st, w, e.world_real); }
        for c in &mut w.countries { state::reset(st, c); c.econ.ledger.close_month(); }
    }
    for c in &mut w.countries {
        c.explain = Default::default();
        c.why = ni_core::why::Why { off: c.why.off, ..Default::default() };
        let Econ { ledger, gov, m, x, .. } = &mut c.econ;
        let queued = ledger.take_treasury();
        firms::level(ledger, *gov, m.spending / 12.0 * st.debt.cash_target);
        ledger.take_treasury();
        ledger.put_treasury(&queued);
        let named = std::mem::take(&mut x.owing.named);
        x.owing.open(x.debt(m.fx), ledger.balance(*gov) - queued.iter().sum::<f64>());
        x.owing.named = named;
    }
}

fn fit_freight(st: &Stat, d: &GameData, x: &mut EconX, k: f64) {
    let fr = st.id.freight;
    let inside: f64 = (0..st.ni).map(|i| x.output0[i] * d.industries[i].inputs.iter().filter(|v| v.0.i() == fr).map(|v| v.1).sum::<f64>()).sum();
    let to = ((x.dem0[fr] - x.freight_abroad) / inside.max(1e-12)).clamp(0.15, 1.0);
    x.logistics0 += (to - x.logistics0) * k;
}
fn fit_capacity(st: &Stat, d: &GameData, c: &mut Country, round: usize) {
    let Country { regions, econ, .. } = c;
    let (x, plants) = (&mut econ.x, &mut econ.plants);
    if round < 6 { fit_freight(st, d, x, 0.5); }
    if round == 0 { return; }
    let mut cap = vec![0.0; st.ng];
    for p in plants.iter() { let i = p.industry.i(); let k = p.capacity * regions[p.region as usize].econ.eff; for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { cap[g.i()] += k * x.mix[i][o]; } }
    let load: Vec<f64> = (0..st.ng).map(|g| {
        let dem = x.dem[g] + x.dem_ex[g];
        let need = if st.storable[g] { dem * (1.0 + st.cover[g] * (1.0 - st.keep[g])) } else { dem / x.fill[g].max(0.3).min(1.0) } * (1.0 - x.mu[g]);
        let need = (need - x.own.out.get(g).copied().unwrap_or(0.0)).max(0.02 * need);
        if cap[g] > 1e-12 { (need / cap[g]).clamp(0.05, 5.0) } else { 1.0 }
    }).collect();
    for i in 0..st.ni {
        if st.id.power.contains(&i) || x.output0[i] <= 0.0 || st.sec[i] == Sec::Illegal || (round > 5 && st.sec[i] != Sec::Mining) { continue; }
        let outs = &d.industries[i].outputs;
        let all: f64 = x.mix[i].iter().sum::<f64>().max(1e-12);
        let mean = outs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * load[g.i()]).sum::<f64>() / all;
        if outs.len() > 1 && st.sec[i] != Sec::Mining {
            let goal: Vec<f64> = outs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * (load[g.i()] / mean.max(1e-9)).powf(0.7).clamp(0.5, 2.0)).collect();
            let sum: f64 = goal.iter().sum::<f64>().max(1e-12);
            for (m, v) in x.mix[i].iter_mut().zip(goal) { *m = v / sum * all; }
            x.mix0[i] = x.mix[i].clone();
        }
        let k = (mean / crate::init::uref(st, i)).powf(if round > 4 { 1.0 } else { 0.7 }).clamp(0.6, 1.7);
        for p in plants.iter_mut().filter(|p| p.industry.i() == i) { p.capacity *= k; p.workers *= k; }
        x.output0[i] *= k;
        x.output[i] *= k;
    }
}

fn fit_jobs(st: &Stat, d: &GameData, c: &mut Country) {
    let own: [f64; 2] = std::array::from_fn(|k| c.regions.iter().map(|r| r.econ.own.people[k]).sum());
    crate::own::settle_people(st, d, c, own[0], own[1]);
    let Country { regions, econ, id, .. } = c;
    let (x, plants) = (&mut econ.x, &mut econ.plants);
    let mut need = vec![0.0; regions.len()];
    for p in plants.iter_mut() {
        p.workers = p.capacity * p.utilization * x.crew[p.industry.i()] / p.tfp.max(1e-6);
        need[p.region as usize] += p.workers;
    }
    let all: f64 = need.iter().sum();
    if all <= 0.0 { return; }
    let u = d.countries[id.i()].ind("unemployment").clamp(0.002, 0.6);
    let k = (x.labor_force * (1.0 - u) - own[0] - own[1]).max(0.02 * x.labor_force) / all;
    for p in plants.iter_mut() { p.workers *= k; }
    x.crew.iter_mut().for_each(|v| *v *= k);
    x.pay.iter_mut().for_each(|v| *v /= k);
    let rich = |r: &Region| (r.econ.gdp_y / r.pop.total().max(1e-9)).max(1e-9);
    let free = |r: &Region| r.occupied_by.is_none();
    let heads: f64 = regions.iter().filter(|r| free(r)).map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    let mean = regions.iter().filter(|r| free(r)).map(|r| r.econ.gdp_y).sum::<f64>() / heads;
    let rate: Vec<f64> = regions.iter().map(|r| (u * (mean / rich(r)).powf(0.5).clamp(0.6, 1.9)).min(0.8)).collect();
    let labor: Vec<f64> = need.iter().zip(&rate).zip(regions.iter()).map(|((n, q), r)| (n * k + r.econ.own.people[0] + r.econ.own.people[1]) / (1.0 - q)).collect();
    let fit = x.labor_force / labor.iter().zip(regions.iter()).filter(|v| free(v.1)).map(|v| v.0).sum::<f64>().max(1e-9);
    for (r, l) in regions.iter_mut().zip(labor) { if free(r) { r.econ.labor = l * fit; r.econ.participation = l * fit / r.pop.aged(15, 65).max(1e-9); } }
}

fn stock_pools(st: &Stat, w: &mut World, held: &[Vec<f64>]) {
    for (c, old) in w.countries.iter_mut().zip(held) {
        let Econ { ledger, x, price, .. } = &mut c.econ;
        let Some(merchant) = x.merchant else { continue };
        for g in 0..st.ng {
            let turn = (x.dem[g] + x.dem_ex[g]) * price[g];
            if turn <= 1e-9 { continue; }
            let need = (old[g] - x.pool[g]) / (4.0 * turn) + week::mark(x, g, price[g]) + state::yearly(x.expected) / WEEKS_PER_YEAR;
            if need < 0.0 { continue; }
            let to = (2.0 * turn * (1.0 - need / 0.02)).max(x.dem_ex[g] * price[g]);
            let gap = to - x.pool[g];
            if gap > 0.0 { ledger.issue(merchant, gap, Flow::Other); } else { ledger.retire(merchant, -gap, Flow::Other); }
            x.pool[g] = to;
        }
    }
}

fn finish(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    net::fit(st, w, d.start);
    for e in &mut w.network.edges { if e.load > 0.85 && !e.narrow && net::usable(e) > 0.0 { let k = e.load / 0.85; e.capacity *= k; e.load /= k; } }
    net::tanks(w);
    crate::frontier::price(w, &[]);
    let bans = trade::Bans::new(d, w);
    trade::anchor(st, d, w, &bans);
    crate::growth::undervalued(d, w);
    for c in &mut w.countries {
        c.econ.x.score0 = state::score(st, c);
        crate::growth::epoch(d, st, &mut c.econ.x);
        let rules = week::Rules::new(st, d, c, w.date);
        let coef = week::coefs(st, d, &c.econ.x);
        let dealer = c.econ.fx_dealer;
        let Country { regions, econ, .. } = c;
        let Econ { ledger, x, price, m, .. } = econ;
        let shops = price.clone();
        let mut worth = [0.0; 4];
        for g in 0..st.ng {
            let mu = x.mu[g];
            price[g] = ((1.0 - mu) * x.pd[g] + mu * x.landed[g]) * week::ruled(st, x, g) * (1.0 + week::mark(x, g, price[g]));
            for r in regions.iter_mut() { r.econ.price[g] = price[g]; }
        }
        x.price0.clone_from(price);
        x.landed0.clone_from(&x.landed);
        for g in 0..st.ng { x.cpi_base[g] = week::consumer_price(st, &rules, price[g], price[st.id.retail], g, 0.0); }
        for i in 0..st.ni {
            let input: f64 = coef[i].iter().map(|(g, a)| a * price[*g] * (1.0 + rules.carbon * st.carbon(*g))).sum();
            let plain: f64 = coef[i].iter().map(|(g, a)| a * price[*g]).sum();
            let before: f64 = coef[i].iter().map(|(g, a)| a * shops[*g]).sum();
            let sold: f64 = d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * x.pd[g.i()]).sum();
            if st.sec[i] != Sec::Illegal { for (w, v) in worth.iter_mut().zip([sold - plain, sold - before, 1.0 - plain, x.va_base[i]]) { *w += v * x.output[i]; } }
            x.va_base[i] = 1.0 - plain;
            let wage = x.crew[i] * x.pay[i];
            x.margin[i] = 1.0 - input - wage;
            x.margin0[i] = x.margin[i].max(0.03);
            x.cost0[i] = (input + wage + x.margin0[i]) * (1.0 - rules.subsidy[i]);
            x.cost[i] = 1.0;
        }
        for k in 0..2 { let i = st.id.power[k]; x.fuel_ref[k] = coef[i].iter().map(|(g, a)| a * price[*g] * (1.0 + rules.carbon * st.carbon(*g))).sum::<f64>() / price[st.id.electricity]; }
        let nominal = x.va_month.iter().sum::<f64>() * worth[0] / worth[1].max(1e-9) + x.product_tax;
        x.value = nominal / (x.real_month * worth[2] / worth[3].max(1e-9)).max(1e-9);
        x.output0.clone_from(&x.output);
        x.force0 = 0.0;
        let ahead = 1.0 + state::pace(x);
        for v in x.capex_plan.iter_mut().chain(x.gov_plan.iter_mut()).chain(x.army.keep.plan.iter_mut()).chain(x.army.build.plan.iter_mut()) { *v *= ahead; }
        for r in regions.iter_mut() { r.econ.plan.iter_mut().for_each(|v| *v *= ahead); }
        let k = nominal * 12.0 / x.gdp0;
        x.gdp_months.iter_mut().for_each(|v| *v *= k);
        m.gdp = x.gdp0 * k;
        let now = nominal * (1.0 + 0.5 * m.growth.clamp(-0.1, 0.15) / 12.0);
        x.gdp_real_months = (0..25).rev().map(|n| now * (1.0 + m.growth.clamp(-0.1, 0.15)).powf(-(n as f64 + 1.0) / 12.0)).collect();
        m.gdp_real = x.gdp_real_months[13..].iter().sum();
        x.real_years = (0..25).rev().map(|n| m.gdp_real * (1.0 + m.growth.clamp(-0.1, 0.15)).powf(-n as f64 / 12.0)).collect();
        for g in 0..st.ng {
            if !st.storable[g] { continue; }
            let need = (x.dem[g] + x.dem_ex[g]) * (1.0 + st.cover[g]);
            let have: f64 = regions.iter().map(|r| r.econ.stock[g]).sum();
            let all: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.econ.demand[g]).sum();
            for r in regions.iter_mut().filter(|r| r.occupied_by.is_none()) { r.econ.stock[g] = if have > 0.2 * need { r.econ.stock[g] * need / have } else if all > 0.0 { need * r.econ.demand[g] / all } else { r.econ.stock[g] }; }
            x.norm[g] = 1.0;
            x.fill[g] = x.fill[g].max(0.97);
        }
        x.ore = firms::digging(st, x, m.gdp);
        let split = firms::other_income(st, x, m.gdp);
        if split[1] > 0.0 && let Some(i) = x.budget.revenue.iter().position(|i| i.key == "fees") {
            let part = split[1] / split.iter().sum::<f64>();
            let ore = x.budget.revenue[i].cede("resource_income", part);
            x.budget.revenue.push(ore);
        }
        x.plan_gdp = x.gdp0;
        x.plan_k = x.gdp0 / m.gdp;
        m.exports = x.month_exports * 12.0;
        m.imports = x.month_imports * 12.0;
        x.va_year = vec![x.va_month; 12];
        x.final_year = vec![x.final_use; 12];
        let bal = ledger.balance(dealer);
        if bal > 0.0 { ledger.retire(dealer, bal, Flow::Other); } else { ledger.issue(dealer, -bal, Flow::Other); }
        x.employed0 = regions.iter().map(|r| r.econ.employed).sum();
    }
    crate::upkeep::begin(st, d, w);
    crate::held::earnings(w);
    crate::needs::month(st, d, w);
}

fn settle(st: &Stat, w: &mut World, data: &GameData, env: &Env, outs: &mut [Out], frozen: bool) {
    let shut = crate::held::Shut::new(w, data);
    let mut stuck = vec![0.0; w.countries.len()];
    for (n, o) in outs.iter_mut().enumerate() {
        let by = CountryId(n as u16);
        if frozen { o.remit.retain(|(t, v)| { let stays = shut.between(by, crate::held::home(t)); if stays { stuck[n] += v; } !stays }); } else { crate::held::sift(w, by, &mut o.remit, &shut); }
    }
    let mut pay: BTreeMap<(u16, u32), f64> = BTreeMap::new();
    let mut aid = 0.0;
    for o in outs.iter() { aid += o.aid; for (t, v) in &o.remit { let k = match t { Remit::Firm(f) | Remit::Sale(f) => (f.country().0, f.idx() as u32), Remit::Country(c) => (c.0, u32::MAX), Remit::People(c) => (c.0, u32::MAX - 1) }; *pay.entry(k).or_default() += v; } }
    for ((c, f), v) in pay {
        let c = &mut w.countries[c as usize];
        if f == u32::MAX - 1 { crate::shares::inherit(c, v * c.econ.m.fx, Flow::Dividend); continue; }
        let to = if f == u32::MAX { c.econ.gov } else { match c.firms.get(f as usize) { Some(x) if !x.bankrupt => x.acc, _ => c.econ.bank } };
        let (dealer, fx) = (c.econ.fx_dealer, c.econ.m.fx);
        c.econ.ledger.pay(dealer, to, v * fx, Flow::Dividend);
    }
    support(st, w, frozen);
    share_out(w, outs);
    let need: Vec<f64> = w.countries.iter().map(|c| { let n = c.population(); let pc = c.econ.m.gdp / c.econ.m.fx / n.max(1e-9); n.powf(0.85) * (6.0 / pc.max(0.3)).powf(1.3).min(20.0) * if pc < 13.0 { 1.0 } else { 0.0 } }).collect();
    let top: Vec<f64> = w.countries.iter().map(|c| c.econ.m.gdp.min(4.0 * c.econ.m.revenue.max(0.05 * c.econ.m.gdp)) / c.econ.m.fx * 0.09 / 12.0).collect();
    let mut give = vec![0.0; need.len()];
    for _ in 0..5 {
        let left = aid - give.iter().sum::<f64>();
        let sum: f64 = need.iter().zip(&give).zip(&top).filter(|((_, g), t)| g < t).map(|((n, _), _)| n).sum();
        if left <= 1e-9 || sum <= 0.0 { break; }
        for ((g, n), t) in give.iter_mut().zip(&need).zip(&top) { if *g < *t { *g = (*g + left * n / sum).min(*t); } }
    }
    for (c, n) in w.countries.iter_mut().zip(give) { let (dealer, gov, fx) = (c.econ.fx_dealer, c.econ.gov, c.econ.m.fx); let v = c.econ.ledger.pay(dealer, gov, n * fx, Flow::ForeignAid); if v > 0.0 { c.econ.x.enter("aid_received", v, Flow::ForeignAid); } }
    crate::books::returns(data, w);
    if frozen {
        let year = w.date.year();
        let senders = crate::books::senders(data, w);
        let gifts: f64 = w.countries.iter().map(|c| (c.econ.ledger.balance(c.econ.fx_dealer) - 0.04 * c.econ.x.gdp0 / 12.0).max(0.0) / c.econ.m.fx).sum();
        for (c, part) in w.countries.iter_mut().zip(senders) {
            let b = c.econ.ledger.balance(c.econ.fx_dealer);
            let y = c.econ.x.gdp0 / 12.0;
            c.econ.x.books.drawn = crate::books::drawn(data, c, year) / y;
            let sent = -crate::books::income(c, -gifts * part, Flow::Remittance) * c.econ.m.fx;
            c.econ.x.books.passed = sent / y;
            let lack = (b + sent - stuck[c.id.i()] * c.econ.m.fx) / y - c.econ.x.books.drawn;
            steady(&mut c.econ.x, lack);
            c.econ.x.cur.transfers[1] = y / c.econ.m.fx.max(1e-12);
            capital(c, b + sent, Flow::AssetSale);
            c.econ.x.foreign_assets = 0.0;
        }
        return;
    }
    money::exchange(st, w, data, env);
}

fn support(st: &Stat, w: &mut World, frozen: bool) {
    let line = st.p.spend_foreign_aid;
    if frozen {
        let lines: Vec<f64> = w.countries.iter().map(|c| c.policies[line]).collect();
        for t in w.diplomacy.treaties.iter_mut() { if let (Some(from), Some(p)) = (t.members.first().copied(), &mut t.pays) { p.line = lines[from.i()]; } }
    }
    let due: Vec<(CountryId, CountryId, Pays)> = w.diplomacy.treaties.iter().filter_map(Treaty::support).collect();
    for (from, to, p) in due {
        if !w.country(from).alive() || !w.country(to).alive() { continue; }
        let c = w.country_mut(from);
        let kept = if p.line > 0.0 { (c.policies[line] / p.line).min(1.0) } else { 1.0 };
        let (gov, dealer, fx) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx);
        let y = if frozen { c.econ.x.gdp0 } else { c.econ.m.gdp };
        let sent = c.econ.ledger.pay(gov, dealer, p.share * kept * y / 12.0 * crate::fiscal::paid(&c.econ.x), Flow::ForeignAid);
        c.econ.x.enter("support_given", -sent, Flow::ForeignAid);
        let c = w.country_mut(to);
        let (gov, dealer) = (c.econ.gov, c.econ.fx_dealer);
        let got = c.econ.ledger.pay(dealer, gov, sent / fx * c.econ.m.fx, Flow::ForeignAid);
        c.econ.x.enter("support_received", got, Flow::ForeignAid);
        if !frozen { c.forces.aided += got; }
    }
}

fn share_out(w: &mut World, outs: &[Out]) {
    let clubs: [fn(&Country) -> bool; 2] = [crate::procedure::euro, crate::procedure::member];
    for (i, o) in outs.iter().enumerate() {
        for (sum, club) in o.union.into_iter().zip(clubs).filter(|x| x.0 > 0.0) {
            let size: Vec<f64> = w.countries.iter().map(|c| if c.id.i() != i && club(c) { c.econ.m.gdp / c.econ.m.fx.max(1e-9) } else { 0.0 }).collect();
            let all: f64 = size.iter().sum();
            for (c, s) in w.countries.iter_mut().zip(size).filter(|x| x.1 > 0.0) {
                let (dealer, gov, fx) = (c.econ.fx_dealer, c.econ.gov, c.econ.m.fx);
                let got = c.econ.ledger.pay(dealer, gov, sum * s / all * fx, Flow::ForeignAid);
                c.econ.x.enter("eu_funds", got, Flow::ForeignAid);
            }
        }
    }
}

pub fn steady(x: &mut EconX, lack: f64) {
    let gift = (lack - x.books.passed + x.books.drawn - 0.04).max(0.0);
    x.capital_flow = lack - gift;
    x.cur.transfers[0] = gift;
}

pub fn capital(c: &mut Country, v: f64, flow: Flow) -> f64 {
    let heads: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);
    let Country { regions, econ, .. } = c;
    let dealer = econ.fx_dealer;
    const WHO: [(usize, f64); 5] = [(6, 0.3), (3, 0.22), (4, 0.26), (8, 0.16), (0, 0.06)];
    let mut sum = 0.0;
    for (r, h) in regions.iter().zip(&heads) { for (k, s) in WHO { let a = r.groups[k].acc; let q = v.abs() * h / all * s; sum += if v > 0.0 { econ.ledger.pay(dealer, a, q, flow) } else { -econ.ledger.pay(a, dealer, q.min(econ.ledger.balance(a) * 0.15), flow) }; } }
    econ.x.foreign_assets -= sum / econ.m.fx;
    sum
}

fn openness(st: &Stat, d: &GameData, c: &mut Country, date: Date) {
    let home = crate::laws::read(st, d, c, date).home;
    let caps = capacity(st, c);
    let x = &mut c.econ.x;
    for g in 0..st.ng {
        let m0 = x.mu0[g];
        if m0 <= 0.0 || st.trad[g] <= 0.0 { continue; }
        let i = st.makers[g][0].0;
        let el = (st.sigma[g] - 0.6).max(0.6);
        let own = if caps[g] > 0.0 { 1.0 } else { 0.0 };
        let came = (c.econ.imports[g] / (0.85 * x.order[g]).max(1e-12)).clamp(0.02, 1.0);
        let rel = ((x.landed[g] / x.landed0[g].max(1e-9)) / x.pd[g].max(1e-9) * x.chase.worth.exp()).clamp(0.05, 20.0).powf(((came - 0.1) / 0.3).clamp(0.0, 1.0));
        let short = (1.0 - x.fill[g]).clamp(0.0, 0.9);
        let odds = m0.min(0.97) / (1.0 - m0.min(0.97)) * rel.clamp(0.05, 20.0).powf(-el) / x.knowhow[i].powf(1.2) * (x.rivals[g] / x.range.max(0.01)).powf(0.2) * (1.0 + 2.0 * short) * came;
        let cover = (caps[g] + x.own.out.get(g).copied().unwrap_or(0.0)) / (x.dem[g] + x.dem_ex[g]).max(1e-12);
        let to = if own == 0.0 { 1.0 } else { (odds / (1.0 + odds)).max(1.0 - cover) }.clamp(0.0, 1.0);
        let to = if m0 >= 0.999 && own == 0.0 { 1.0 } else { to };
        let to = if home > 0.0 && own > 0.0 && (st.food[g] || st.margin[g] > 0.3) { to * (1.0 - home) } else { to };
        let to = if g == st.id.electricity && own > 0.0 { to.min(0.01 + 1.3 * c.econ.imports[g] / (x.dem[g] + x.dem_ex[g]).max(1e-12)) } else { to };
        x.mu[g] += (to - x.mu[g]) * if st.sigma[g] >= 3.5 { 0.15 } else { 0.08 };
    }
}
pub fn capacity(st: &Stat, c: &Country) -> Vec<f64> {
    let mut v = vec![0.0; st.ng];
    for p in &c.econ.plants { let k = p.capacity * c.regions[p.region as usize].econ.eff * crate::growth::boost(st, &c.econ.x, p.industry.i()); for (g, list) in st.makers.iter().enumerate() { for (i, o) in list { if *i == p.industry.i() { v[g] += k * c.econ.x.mix[*i].get(*o).copied().unwrap_or(0.0); } } } }
    v
}

fn adapt(st: &Stat, d: &GameData, c: &mut Country) {
    let x = &mut c.econ.x;
    for g in 0..st.ng {
        let raw = st.sigma[g] >= 3.5 && !st.food[g] && !st.illegal[g];
        if !st.energy[g] && !raw { continue; }
        let rel = (c.econ.price[g] / x.price0[g] / c.econ.m.cpi).clamp(0.1, 10.0);
        let to = x.intensity0[g] * rel.powf(if st.energy[g] { -0.4 } else { -0.3 });
        x.intensity[g] += (to - x.intensity[g]) * if st.energy[g] { 0.02 } else { 0.04 };
    }
    for i in 0..st.ni {
        let outs = &d.industries[i].outputs;
        if outs.len() < 2 || st.sec[i] == Sec::Illegal { continue; }
        let (swing, retool) = if st.sec[i] == Sec::Mining { (0.1, 0.012) } else { (0.2, 0.025) };
        let load = |g: usize| x.load.get(g).copied().unwrap_or(1.0).clamp(0.05, 4.0);
        let all = x.mix[i].iter().sum::<f64>().max(1e-12);
        let busy = outs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * load(g.i())).sum::<f64>() / all;
        let wish: Vec<f64> = outs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * load(g.i()) / busy.max(1e-9)).collect();
        for (m, v) in x.mix0[i].iter_mut().zip(&wish) { *m += (v.clamp(0.5 * *m, 2.0 * *m) - *m) * retool; }
        let goal: Vec<f64> = wish.iter().zip(&x.mix0[i]).map(|(v, m)| v.clamp((1.0 - swing) * m, (1.0 + swing) * m)).collect();
        let sum: f64 = goal.iter().sum::<f64>().max(1e-12);
        for (m, v) in x.mix[i].iter_mut().zip(&goal) { *m += (v / sum - *m) * 0.7; }
    }
}
pub fn month(st: &Stat, w: &mut World, ctx: &Ctx) {
    for c in &mut w.countries { let l = w.info.lands.get(c.id.i()); c.econ.x.offline = l.map_or(0.0, |l| l.digital_loss.clamp(0.0, 1.0)); c.econ.x.rumour = l.map_or(0.0, |l| l.sway.deposit_confidence().clamp(-1.0, 1.0)); }
    let d = ctx.data;
    let e = env(&st.debt, d, w);
    w.trade.flow.par_iter_mut().for_each(|r| r.iter_mut().for_each(|v| *v *= 11.0 / 12.0));
    let names = crate::init::Names::load(d);
    crate::act::pending(st, w, ctx);
    money::havens(st, w);
    trade::variety(st, w);
    crate::effects::embargoes(d, w);
    crate::fiscal::union(d, w);
    crate::procedure::month(d, w);
    crate::fiscal::access(d, w);
    crate::lanes::mend(w);
    crate::lanes::collect(w);
    crate::havoc::month(st, d, w);
    let late = crate::credit::month(w);
    let origins = w.market.origins.clone();
    let stakes = crate::holdings::stakes(w);
    let minds = &w.minds;
    let mut outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
        let mut out = Out { date: e.date, origins: origins.clone(), paces: minds.paces(c.id, e.date), stakes: stakes[c.id.i()].clone(), ..Default::default() };
        if !c.alive() { return out; }
        let mut rng = ctx.rng("economy.month", c.id.0 as u64);
        crate::books::settle(c);
        state::stats(st, c, false);
        crate::why::office(st, c);
        crate::effects::track_policies(d, c);
        crate::why::stats(st, d, c);
        firms::run(st, d, c, &mut out, false, &mut rng);
        let heirs = crate::laws::read(st, d, c, e.date).heirs;
        state::households(st, c, false, heirs);
        crate::own::month(st, d, c, false);
        crate::housing::month(st, d, c, e.date, &mut out);
        shadow::country(st, d, c, &mut out);
        state::budget(st, c, false, &mut out);
        crate::books::close(c);
        crate::fiscal::month(st, d, c, e.date, &mut out);
        state::finance(st, c, &e, &mut out);
        state::wages_and_growth(st, d, c, &e, &mut out);
        state::infrastructure(st, d, c, false);
        crate::programmes::settle(st, c);
        state::labor(st, d, c, e.date);
        crate::programmes::hire(st, c);
        crate::growth::revalue(c, e.world_price);
        openness(st, d, c, e.date);
        adapt(st, d, c);
        firms::entry(st, d, c, &names, &mut out, &mut rng);
        crate::housing::habits(st, d, c);
        state::plans(c);
        let recent = state::recent_gdp(c);
        let x = &mut c.econ.x;
        x.plan_gdp *= ((state::yearly(x.expected) + x.tfp_trend) / 12.0).exp();
        x.plan_gdp += (recent * x.plan_k - x.plan_gdp) * (0.07 + 0.6 * ((recent * x.plan_k / x.plan_gdp.max(1e-9)).max(1e-6).ln().abs() - 0.08).clamp(0.0, 1.0));
        state::spending(st, d, c, false);
        crate::effects::watch(st, d, c, &e, &mut out);
        confidence(st, c, e.date);
        for days in &mut c.econ.x.halt { *days = (*days - 365.25 / 12.0).max(0.0); }
        out
    }).collect();
    for (i, n) in late { outs[i].notes.push(n); }
    settle(st, w, ctx.data, &e, &mut outs, false);
    crate::held::earnings(w);
    crate::needs::month(st, ctx.data, w);
    crate::effects::publish(w, outs);
    shadow::world(st, w, ctx);
    crate::act::projects(st, w, ctx);
    crate::arms::month(st, d, w);
    crate::ahead::month(w);
    prices(st, w);
    crate::why::month(st, d, w);
    crate::upkeep::month(st, d, w, ctx);
    net::expand(w);
    crate::money::reforms(st, w);
    for c in &mut w.countries { state::reset(st, c); c.econ.x.price_prev.clone_from(&c.econ.price); }
}

pub fn opening(st: &Stat, w: &mut World, ctx: &Ctx) {
    let e = env(&st.debt, ctx.data, w);
    let shown: Vec<Macro> = w.countries.iter().map(|c| c.econ.m.clone()).collect();
    crate::havoc::grid(w);
    w.countries.par_iter_mut().filter(|c| c.alive()).for_each(|c| {
        let mut out = Out { date: e.date, ..Default::default() };
        crate::housing::month(st, ctx.data, c, e.date, &mut out);
        shadow::country(st, ctx.data, c, &mut out);
        crate::fiscal::month(st, ctx.data, c, e.date, &mut out);
        state::finance(st, c, &e, &mut out);
        state::wages_and_growth(st, ctx.data, c, &e, &mut out);
    });
    crate::books::returns(ctx.data, w);
    money::exchange(st, w, ctx.data, &e);
    shadow::world(st, w, ctx);
    for (c, m) in w.countries.iter_mut().zip(shown) { c.econ.m = m; }
}

fn confidence(st: &Stat, c: &mut Country, date: Date) {
    let m = &mut c.econ.m;
    let x = &c.econ.x;
    let cons = 0.8 * m.growth.clamp(-0.1, 0.08) - 1.2 * m.inflation.clamp(-0.01, 0.35) - 1.5 * m.unemployment.clamp(0.0, 0.4) - 0.3 * x.panic;
    let biz = 1.0 * m.growth.clamp(-0.1, 0.08) + 0.12 * c.politics.stability - x.spread.clamp(0.0, 0.2) - 0.8 * m.inflation.clamp(-0.01, 0.35) - 0.2 * c.policies[st.p.business_regulation] - 1.5 * x.access.max(0.0) + 0.25 * m.energy_security;
    let parts = [
        ("why.mood.growth", m.growth.clamp(-0.1, 0.08)), ("why.mood.stability", 0.12 * c.politics.stability), ("why.mood.spread", -x.spread.clamp(0.0, 0.2)), ("why.mood.prices", -0.8 * m.inflation.clamp(-0.01, 0.35)),
        ("why.mood.rules", -0.2 * c.policies[st.p.business_regulation]), ("why.mood.markets", -1.5 * x.access.max(0.0)), ("why.mood.energy", 0.25 * m.energy_security), ("why.mood.habit", -x.mood0[1]),
    ];
    if x.mood0 != [0.0; 2] { c.why.follow("business", parts, 0.2, 1.0); }
    let x = &mut c.econ.x;
    if x.mood0 == [0.0; 2] { x.mood0 = [cons, biz]; }
    let (cons, biz) = ((0.5 + cons - x.mood0[0]).clamp(0.05, 0.95), (0.5 + biz - x.mood0[1]).clamp(0.05, 0.95));
    for (k, v) in [cons, biz].into_iter().enumerate() { x.mood0[k] += (v - 0.5) / 240.0; }
    m.consumer_confidence += (cons - m.consumer_confidence) * 0.2;
    m.business_confidence += (biz - m.business_confidence) * 0.2;
    if c.market.awake(date) {
        let k = (c.market.cap / m.gdp.max(1e-9)).min(1.5).sqrt() * (c.market.mind.year / 0.25).tanh();
        m.consumer_confidence = (m.consumer_confidence + 0.2 * 0.04 * k).clamp(0.05, 0.95);
        let before = m.business_confidence;
        m.business_confidence = (m.business_confidence + 0.2 * 0.05 * k).clamp(0.05, 0.95);
        let gain = m.business_confidence - before;
        c.why.add("business", "why.mood.shares", None, gain);
        return;
    }
    let cap: f64 = c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.share_price * f.shares).sum();
    if c.econ.x.index_base <= 0.0 { c.econ.x.index_base = cap.max(1e-9); }
    m.stock_index = 100.0 * cap / c.econ.x.index_base;
}
fn prices(st: &Stat, w: &mut World) {
    for g in 0..st.ng {
        let (q, v) = w.trade.world_value[g];
        if q > 0.0 { w.trade.world_price[g] += (v / q - w.trade.world_price[g]) * 0.7; }
        w.trade.world_value[g] = (0.0, 0.0);
    }
}


