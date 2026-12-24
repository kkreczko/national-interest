use crate::{firms::{self, Env, Out, Remit}, money, net, shadow, stat::*, state::{self, SLOW}, trade, week};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;

fn env(w: &World) -> Env {
    let gdp: f64 = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum::<f64>().max(1e-9);
    let avg = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) * c.econ.m.gdp / c.econ.m.fx).sum::<f64>() / gdp;
    let know = avg(&|c| c.econ.x.score0);
    Env { date: w.date, world_price: avg(&|c| (c.econ.m.cpi / c.econ.x.ext_value.max(1e-12)).ln().clamp(-3.0, 3.0)), world_infl: avg(&|c| c.econ.m.inflation.min(0.3)), world_real: avg(&|c| c.econ.m.policy_rate.min(0.3) - c.econ.x.expected.min(0.3)), world_score: know.max(1e-6) }
}

pub fn weeks(st: &Stat, w: &mut World, ctx: &Ctx, frozen: bool) {
    let (d, date) = (ctx.data, w.date);
    let sky: Vec<Vec<ni_core::model::climate::Effects>> = w.countries.iter().map(|c| if frozen || w.climate.calm { vec![] } else { c.regions.iter().map(|r| w.climate.effect(r.id)).collect() }).collect();
    w.countries.par_iter_mut().zip(&sky).for_each(|(c, sky)| {
        let stock = (0..st.ng).map(|g| if st.storable[g] { c.regions.iter().map(|r| r.econ.stock[g]).sum() } else { 0.0 }).collect();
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
            let wealth = econ.ledger.balance(r.groups[k].acc);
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
        x.ext_value = 1.0;
        x.value = 1.0;
        x.part_wage = 1.0;
        let flow = c.econ.m.gdp * d.countries[c.id.i()].ind("priv_cons").clamp(0.3, 0.95) / 12.0;
        let n: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| r.groups.iter().map(|g| g.size)).sum::<f64>().max(1e-9);
        x.hh_ratio = x.hh_loans / (flow * 12.0 * 1.05);
        let loans = x.hh_loans;
        for r in &mut c.regions { if r.occupied_by.is_some() { continue; } for k in 0..10 { let g = &mut r.groups[k]; r.econ.plan[k] = flow * g.size / n / 4.0; g.debt = loans * g.size / n; } }
        state::spending(st, d, c, true);
        state::infrastructure(st, c, true);
    }
    const ROUNDS: usize = 9;
    let mut held: Vec<Vec<f64>> = vec![];
    for round in 0..ROUNDS {
        if round + 2 == ROUNDS { held = w.countries.iter().map(|c| c.econ.x.pool.clone()).collect(); }
        for k in 0..4 {
            weeks(st, w, ctx, true);
            if round == 0 && k < 2 { for c in &mut w.countries { let x = &mut c.econ.x; let fee = c.econ.price[st.id.freight]; let paid = x.import_freight.iter().sum::<f64>(); let limit = (0.45 * x.dem0[st.id.freight] * fee).min(0.2 * x.import_bill.iter().sum::<f64>()); let k = if paid > 0.0 { (limit / paid).min(1.0) } else { 1.0 }; x.haul *= k; x.freight_abroad = paid * k / fee; fit_freight(st, d, x, 1.0); x.logistics = x.logistics0; } }
            for c in &mut w.countries {
                let Country { regions, econ, .. } = c;
                for g in 0..st.ng { let mu = econ.x.mu[g]; econ.price[g] = ((1.0 - mu) * econ.x.pd[g] + mu * econ.x.landed[g]) * (1.0 + week::mark(&econ.x, g, econ.price[g])); for r in regions.iter_mut() { r.econ.price[g] = econ.price[g]; } }
            }
            debug(st, d, w);
        }
        let e = env(w);
        for c in &mut w.countries { c.econ.x.world_real0 = e.world_real; }
        let outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
            let def = &d.countries[c.id.i()];
            let mut out = Out::default();
            let mut rng = ctx.rng("economy.tune", c.id.0 as u64);
            if round + 1 < ROUNDS { fit_capacity(st, d, c, round); }
            if round > 0 { fit_jobs(d, c); }
            state::stats(st, c, true);
            let bank = c.econ.ledger.balance(c.econ.bank);
            firms::run(st, d, c, &mut out, true, &mut rng);
            state::households(st, c, true);
            state::budget(st, c, true, &mut out);
            state::bank_share(st, c, bank);
            let x = &mut c.econ.x;
            let gdp = if round < 4 { x.gdp0 } else { (x.va_month.iter().sum::<f64>() + x.product_tax) * 12.0 };
            let find = |v: &[BudgetItem], k: &str| v.iter().find(|i| i.key == k).map_or(0.0, |i| i.month);
            let rev: f64 = x.budget.revenue.iter().map(|i| i.month).sum::<f64>() * 12.0 - find(&x.budget.revenue, "fees") * 12.0;
            let target = def.ind("gov_rev_gdp") * gdp;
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
            let over = other + 0.01 * gdp - def.ind("gov_exp_gdp") * gdp;
            let interest = (find(&x.budget.spending, "bond_interest") + find(&x.budget.spending, "bond_interest_home")) * 12.0;
            if round >= 3 && over > 0.0 && interest > 0.0 { let k = (1.0 - over / interest).clamp(0.7, 1.0).max(0.2 / x.cheap[0].max(0.2)); x.cheap[0] *= k; x.avg_yield *= k; }
            let room = (def.ind("gov_exp_gdp") * gdp - other).max(0.01 * gdp);
            let cov = (x.welfare_cov * (room / paid.max(1e-9)).clamp(0.3, 3.0)).clamp(0.04, 1.6);
            x.other_exp = (room - paid * cov / x.welfare_cov.max(1e-9)).max(0.0) / gdp;
            x.welfare_cov = cov;
            let basic = def.ind("priv_cons").max(0.2) * x.gdp0 / 12.0;
            consumption_plan(c, basic);
            state::spending(st, d, c, true);
            out
        }).collect();
        settle(st, w, &e, &outs, true);
        if round + 1 < ROUNDS { for r in &mut w.trade.flow { r.fill(0.0); } } else { for r in &mut w.trade.flow { r.iter_mut().for_each(|v| *v *= 12.0); } }
        if round + 1 == ROUNDS { stock_pools(st, w, &held); finish(st, w, ctx); money::positions(st, w, e.world_real); }
        for c in &mut w.countries { state::reset(st, c); c.econ.ledger.close_month(); }
    }
    for c in &mut w.countries { c.explain = Default::default(); let gov = c.econ.gov; let held = c.econ.m.spending / 12.0 * 0.6; firms::level(&mut c.econ.ledger, gov, held); }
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
        let k = (mean / crate::init::uref(st, i)).powf(if round > 5 { 1.0 } else { 0.7 }).clamp(0.7, 1.35);
        if std::env::var("NI_CALIB").is_ok_and(|v| v == c.iso3) && d.industries[i].id == "oil_extraction" { eprintln!("RUNDA {round} mean {mean:.3} k {k:.3} load {:?} mix {:?} mu {:?} dem {:?} ex {:?}", outs.iter().map(|o| load[o.0.i()]).collect::<Vec<_>>(), x.mix[i], outs.iter().map(|o| x.mu[o.0.i()]).collect::<Vec<_>>(), outs.iter().map(|o| x.dem[o.0.i()]).collect::<Vec<_>>(), outs.iter().map(|o| x.dem_ex[o.0.i()]).collect::<Vec<_>>()); }
        for p in plants.iter_mut().filter(|p| p.industry.i() == i) { p.capacity *= k; p.workers *= k; }
        x.output0[i] *= k;
        x.output[i] *= k;
    }
}

fn fit_jobs(d: &GameData, c: &mut Country) {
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
    let k = x.labor_force * (1.0 - u) / all;
    for p in plants.iter_mut() { p.workers *= k; }
    x.crew.iter_mut().for_each(|v| *v *= k);
    x.pay.iter_mut().for_each(|v| *v /= k);
    let rich = |r: &Region| (r.econ.gdp_y / r.pop.total().max(1e-9)).max(1e-9);
    let free = |r: &Region| r.occupied_by.is_none();
    let heads: f64 = regions.iter().filter(|r| free(r)).map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    let mean = regions.iter().filter(|r| free(r)).map(|r| r.econ.gdp_y).sum::<f64>() / heads;
    let rate: Vec<f64> = regions.iter().map(|r| (u * (mean / rich(r)).powf(0.5).clamp(0.6, 1.9)).min(0.8)).collect();
    let labor: Vec<f64> = need.iter().zip(&rate).map(|(n, q)| n * k / (1.0 - q)).collect();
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
            let need = ((old[g] - x.pool[g]) / (8.0 * turn) + week::mark(x, g, price[g]) + state::yearly(x.expected) / WEEKS_PER_YEAR).clamp(0.0, 0.016);
            let to = 2.0 * turn * (1.0 - need / 0.02);
            let gap = to - x.pool[g];
            if gap > 0.0 { ledger.issue(merchant, gap, Flow::Other); } else { ledger.retire(merchant, -gap, Flow::Other); }
            x.pool[g] = to;
        }
    }
}

fn finish(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    for e in &mut w.network.edges { if e.load > 0.85 && net::usable(e) > 0.0 { let k = e.load / 0.85; e.capacity *= k; e.load /= k; } }
    for c in &mut w.countries { let x = &mut c.econ.x; x.lng_in = x.lng_need[0] * 1.3 + 1e-6 * x.dem[st.id.gas]; x.lng_out = x.lng_need[1] * 1.3; }
    let bans = trade::Bans::new(d, w);
    trade::anchor(st, d, w, &bans);
    let first = std::env::var("NI_TUNE").is_ok();
    for c in &mut w.countries {
        c.econ.x.score0 = state::score(st, c);
        let rules = week::Rules::new(st, d, c, w.date);
        let coef = week::coefs(st, d, &c.econ.x);
        let dealer = c.econ.fx_dealer;
        let Country { regions, econ, .. } = c;
        let Econ { ledger, x, price, m, .. } = econ;
        let shops = price.clone();
        let mut worth = [0.0; 4];
        for g in 0..st.ng {
            let mu = x.mu[g];
            price[g] = ((1.0 - mu) * x.pd[g] + mu * x.landed[g]) * (1.0 + week::mark(x, g, price[g]));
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
        for v in x.capex_plan.iter_mut().chain(x.gov_plan.iter_mut()) { *v *= ahead; }
        for r in regions.iter_mut() { r.econ.plan.iter_mut().for_each(|v| *v *= ahead); }
        if first { eprintln!("{} gdp {:.3} rev {:.3} exp {:.3} effort {:.2} fees {:.3} cov {:.2} other {:.3} X {:.3} M {:.3} C {:.3}", c.iso3, nominal * 12.0 / x.gdp0, m.revenue / x.gdp0, m.spending / x.gdp0, x.tax_effort, x.other_rev, x.welfare_cov, x.other_exp, x.month_exports * 12.0 / x.gdp0, x.month_imports * 12.0 / x.gdp0, x.final_use[0] * 12.0 / x.gdp0); }
        let k = nominal * 12.0 / x.gdp0;
        x.gdp_months.iter_mut().for_each(|v| *v *= k);
        x.gdp_real_months.iter_mut().for_each(|v| *v *= k);
        x.real_years.iter_mut().for_each(|v| *v *= k);
        m.gdp = x.gdp0 * k;
        m.gdp_real = m.gdp;
        x.ore = firms::digging(st, x, m.gdp);
        let split = firms::other_income(st, x, m.gdp);
        if split[1] > 0.0 && let Some(i) = x.budget.revenue.iter().position(|i| i.key == "fees") {
            let part = split[1] / (split[0] + split[1]);
            let (month, year) = (x.budget.revenue[i].month * part, x.budget.revenue[i].year * part);
            x.budget.revenue[i].month -= month;
            x.budget.revenue[i].year -= year;
            x.budget.revenue.push(BudgetItem { key: "resource_income".into(), month, year });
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
}

fn settle(st: &Stat, w: &mut World, env: &Env, outs: &[Out], frozen: bool) {
    let mut pay: BTreeMap<(u16, u32), f64> = BTreeMap::new();
    let mut aid = 0.0;
    for o in outs { aid += o.aid; for (t, v) in &o.remit { let k = match t { Remit::Firm(f) => (f.country().0, f.idx() as u32), Remit::Country(c) => (c.0, u32::MAX) }; *pay.entry(k).or_default() += v; } }
    for ((c, f), v) in pay {
        let c = &mut w.countries[c as usize];
        let to = if f == u32::MAX { c.econ.gov } else { match c.firms.get(f as usize) { Some(x) if !x.bankrupt => x.acc, _ => c.econ.bank } };
        let (dealer, fx) = (c.econ.fx_dealer, c.econ.m.fx);
        c.econ.ledger.pay(dealer, to, v * fx, Flow::Dividend);
    }
    let need: Vec<f64> = w.countries.iter().map(|c| { let n = c.population(); let pc = c.econ.m.gdp / c.econ.m.fx / n.max(1e-9); n.powf(0.85) * (6.0 / pc.max(0.3)).powf(1.3).min(20.0) * if pc < 13.0 { 1.0 } else { 0.0 } }).collect();
    let top: Vec<f64> = w.countries.iter().map(|c| c.econ.m.gdp.min(4.0 * c.econ.m.revenue.max(0.05 * c.econ.m.gdp)) / c.econ.m.fx * 0.09 / 12.0).collect();
    let mut give = vec![0.0; need.len()];
    for _ in 0..5 {
        let left = aid - give.iter().sum::<f64>();
        let sum: f64 = need.iter().zip(&give).zip(&top).filter(|((_, g), t)| g < t).map(|((n, _), _)| n).sum();
        if left <= 1e-9 || sum <= 0.0 { break; }
        for ((g, n), t) in give.iter_mut().zip(&need).zip(&top) { if *g < *t { *g = (*g + left * n / sum).min(*t); } }
    }
    for (c, n) in w.countries.iter_mut().zip(give) { let (dealer, gov, fx) = (c.econ.fx_dealer, c.econ.gov, c.econ.m.fx); let v = c.econ.ledger.pay(dealer, gov, n * fx, Flow::ForeignAid); if v > 0.0 { c.econ.x.month_budget.push(("aid_received".into(), v)); } }
    if frozen {
        for c in &mut w.countries {
            let b = c.econ.ledger.balance(c.econ.fx_dealer);
            let y = c.econ.x.gdp0 / 12.0;
            c.econ.x.capital_flow = b / y;
            capital(c, b, Flow::AssetSale);
            c.econ.x.foreign_assets = 0.0;
        }
        return;
    }
    money::exchange(st, w, env);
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

fn openness(st: &Stat, c: &mut Country) {
    let caps = capacity(st, c);
    let x = &mut c.econ.x;
    for g in 0..st.ng {
        let m0 = x.mu0[g];
        if m0 <= 0.0 || st.trad[g] <= 0.0 { continue; }
        let i = st.makers[g][0].0;
        let el = (st.sigma[g] - 0.6).max(0.6);
        let own = if caps[g] > 0.0 { 1.0 } else { 0.0 };
        let rel = (x.landed[g] / x.landed0[g].max(1e-9)) / x.pd[g].max(1e-9);
        let short = (1.0 - x.fill[g]).clamp(0.0, 0.9);
        let odds = m0.min(0.97) / (1.0 - m0.min(0.97)) * rel.clamp(0.05, 20.0).powf(-el) / x.knowhow[i].powf(1.2) * (x.rivals[g] / x.range.max(0.01)) * (1.0 + 2.0 * short) * (c.econ.imports[g] / (0.85 * x.order[g]).max(1e-12)).clamp(0.02, 1.0);
        let cover = caps[g] / (x.dem[g] + x.dem_ex[g]).max(1e-12);
        let to = if own == 0.0 { 1.0 } else { (odds / (1.0 + odds)).max(1.0 - cover) }.clamp(0.0, 1.0);
        let to = if m0 >= 0.999 && own == 0.0 { 1.0 } else { to };
        x.mu[g] += (to - x.mu[g]) * if st.sigma[g] >= 3.5 { 0.15 } else { 0.08 };
    }
}
pub fn capacity(st: &Stat, c: &Country) -> Vec<f64> {
    let mut v = vec![0.0; st.ng];
    for p in &c.econ.plants { let k = p.capacity * c.regions[p.region as usize].econ.eff; for (g, list) in st.makers.iter().enumerate() { for (i, o) in list { if *i == p.industry.i() { v[g] += k * c.econ.x.mix[*i].get(*o).copied().unwrap_or(0.0); } } } }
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
    let d = ctx.data;
    let e = env(w);
    w.trade.flow.par_iter_mut().for_each(|r| r.iter_mut().for_each(|v| *v *= 11.0 / 12.0));
    let names = crate::init::Names::load(d);
    crate::act::pending(st, w, ctx);
    money::havens(st, w);
    trade::variety(st, w);
    crate::effects::embargoes(d, w);
    crate::fiscal::union(d, w);
    crate::fiscal::access(d, w);
    if let Ok(k) = std::env::var("NI_LIVE") { live(st, d, w, &k); }
    let outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
        let mut out = Out { date: e.date, ..Default::default() };
        let mut rng = ctx.rng("economy.month", c.id.0 as u64);
        state::stats(st, c, false);
        crate::effects::track_policies(d, c);
        firms::run(st, d, c, &mut out, false, &mut rng);
        state::households(st, c, false);
        crate::housing::month(st, d, c, e.date, &mut out);
        shadow::country(st, d, c, &mut out);
        state::budget(st, c, false, &mut out);
        crate::fiscal::month(c, e.date, &mut out);
        state::finance(st, c, &e, &mut out);
        state::wages_and_growth(st, d, c, &e, &mut out);
        state::infrastructure(st, c, false);
        state::labor(st, d, c, e.date);
        openness(st, c);
        adapt(st, d, c);
        firms::entry(st, d, c, &names, &mut out, &mut rng);
        crate::housing::habits(st, d, c);
        state::plans(c);
        let recent = state::recent_gdp(c);
        let x = &mut c.econ.x;
        x.plan_gdp *= ((state::yearly(x.expected) + x.tfp_trend) / 12.0).exp();
        x.plan_gdp += (recent * x.plan_k - x.plan_gdp) * (0.07 + 0.6 * ((recent * x.plan_k / x.plan_gdp.max(1e-9)).ln().abs() - 0.08).clamp(0.0, 1.0));
        state::spending(st, d, c, false);
        crate::effects::watch(st, d, c, &e, &mut out);
        confidence(st, c);
        out
    }).collect();
    settle(st, w, &e, &outs, false);
    crate::effects::publish(w, outs);
    shadow::world(st, w, ctx);
    crate::act::projects(st, w, ctx);
    prices(st, w);
    net::expand(st, w);
    crate::money::reforms(st, w);
    for c in &mut w.countries { state::reset(st, c); c.econ.x.price_prev.clone_from(&c.econ.price); }
}

fn confidence(st: &Stat, c: &mut Country) {
    let m = &mut c.econ.m;
    let x = &c.econ.x;
    let cons = 0.8 * m.growth.clamp(-0.1, 0.08) - 1.2 * m.inflation.clamp(-0.01, 0.35) - 1.5 * m.unemployment.clamp(0.0, 0.4) - 0.3 * x.panic;
    let biz = 1.0 * m.growth.clamp(-0.1, 0.08) + 0.12 * c.politics.stability - x.spread.clamp(0.0, 0.2) - 0.8 * m.inflation.clamp(-0.01, 0.35) - 0.2 * c.policies[st.p.business_regulation] - 1.5 * x.access.max(0.0);
    let x = &mut c.econ.x;
    if x.mood0 == [0.0; 2] { x.mood0 = [cons, biz]; }
    let (cons, biz) = ((0.5 + cons - x.mood0[0]).clamp(0.05, 0.95), (0.5 + biz - x.mood0[1]).clamp(0.05, 0.95));
    for (k, v) in [cons, biz].into_iter().enumerate() { x.mood0[k] += (v - 0.5) / 96.0; }
    m.consumer_confidence += (cons - m.consumer_confidence) * 0.2;
    m.business_confidence += (biz - m.business_confidence) * 0.2;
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

fn debug(st: &Stat, d: &GameData, w: &World) {
    if std::env::var("NI_WORLD").is_ok() {
        let mut v: Vec<(f64, f64, f64, usize)> = (0..st.ng).map(|g| {
            let f = |h: &dyn Fn(&Country) -> f64| w.countries.iter().map(h).sum::<f64>();
            let (d0, d1) = (f(&|c| c.econ.x.dem0[g]), f(&|c| c.econ.x.dem[g]));
            let made = f(&|c| c.econ.x.book.made[g]);
            let ship = f(&|c| c.econ.x.ex_out[g]) / f(&|c| c.econ.x.ex_order[g]).max(1e-9);
            (made / d0.max(1e-9), d1 / d0.max(1e-9), ship, g)
        }).filter(|v| v.0 > 0.0).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let line = |v: &[(f64, f64, f64, usize)]| v.iter().map(|(a, b, s, g)| format!("{} {a:.2}/{b:.2}/{s:.2}", d.goods[*g].id)).collect::<Vec<_>>().join(", ");
        eprintln!("SWIAT {}", line(&v[..12]));
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        eprintln!("SWIAT+ {}", line(&v[..8]));
    }
    let Ok(iso) = std::env::var("NI_WEEK") else { return };
    let Some(c) = d.find_country(&iso) else { return };
    let c = w.country(c);
    let x = &c.econ.x;
    let y: f64 = x.output.iter().sum::<f64>() / x.output0.iter().sum::<f64>();
    let q: f64 = x.dem.iter().sum::<f64>() / x.dem0.iter().sum::<f64>();
    let hh: f64 = c.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() * 48.0 / x.gdp0;
    let dep: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum::<f64>() / x.gdp0;
    let small: f64 = c.regions.iter().filter_map(|r| r.econ.small_acc).map(|a| c.econ.ledger.balance(a)).sum::<f64>() / x.gdp0;
    let firms: f64 = c.firms.iter().map(|f| c.econ.ledger.balance(f.acc)).sum::<f64>() / x.gdp0;
    let pool: f64 = x.pool.iter().sum::<f64>() / x.gdp0;
    let mut worst: Vec<(f64, usize)> = (0..st.ng).filter(|g| x.dem[*g] > 0.0).map(|g| (x.fill[g], g)).collect();
    worst.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut lam: Vec<(f64, usize)> = (0..st.ng).filter(|g| x.dem[*g] > 0.0).map(|g| (x.payout[g], g)).collect();
    lam.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut low: Vec<(f64, usize)> = (0..st.ni).filter(|i| x.output0[*i] > 0.0).map(|i| (x.output[i] / x.output0[i], i)).collect();
    low.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (i, gv, cx) = (x.capex_plan.iter().sum::<f64>() * 48.0 / x.gdp0, x.gov_plan.iter().sum::<f64>() * 48.0 / x.gdp0, x.capex.map_or(0.0, |a| c.econ.ledger.balance(a)) / x.gdp0);
    let (mo, eo) = (x.order.iter().sum::<f64>() * 48.0 / x.gdp0, x.ex_order.iter().sum::<f64>() * 48.0 / x.gdp0);
    let fz: f64 = x.freight_abroad * 48.0 / x.gdp0;
    eprintln!("{iso} prod {y:.3} popyt {q:.3} C {hh:.3} I {i:.3} G {gv:.3} kasa I {cx:.3} zam {mo:.3} eks {eo:.3} fr {fz:.3} log {:.2} depozyty {dep:.3} małe {small:.3} firmy {firms:.3} pula {pool:.3} braki {:?} wypłata {:?} branże {:?}", x.logistics0, worst.iter().take(5).map(|v| format!("{} {:.2}", d.goods[v.1].id, v.0)).collect::<Vec<_>>(), lam.iter().take(4).map(|v| format!("{} {:.2}", d.goods[v.1].id, v.0)).collect::<Vec<_>>(), low.iter().take(5).map(|v| format!("{} {:.2}", d.industries[v.1].id, v.0)).collect::<Vec<_>>());
}

fn live(st: &Stat, d: &GameData, w: &World, iso: &str) {
    let Some(id) = d.find_country(iso) else { return };
    let c = w.country(id);
    if let Ok(good) = std::env::var("NI_GOOD") {
        let g = d.good(&good).i();
        let x = &c.econ.x;
        let caps = capacity(st, c);
        let dem = x.dem[g] + x.dem_ex[g];
        let stock: f64 = c.regions.iter().map(|r| r.econ.stock[g]).sum();
        let i = st.makers[g][0].0;
        let (mut wk, mut cap, mut run) = (0.0, 0.0, 0.0);
        for p in c.econ.plants.iter().filter(|p| p.industry.i() == i) { wk += p.workers * p.tfp / x.crew[i].max(1e-12); cap += p.capacity; run += p.capacity * p.utilization; }
        eprintln!("TOWAR {} pd {:.2} koszt {:.2} cena {:.2} land {:.2} pop {:.2} eks {:.2} zam {:.2} przyw {:.2} mu {:.2} zdoln {:.2} zapas {:.2} pokr {:.2} wyk {:.2} zał {:.2} zasil {:.2} miks {:.2}", w.date.months_since(Date::new(2027, 1)), x.pd[g] / c.econ.m.cpi, x.cost[i] / c.econ.m.cpi, c.econ.price[g] / x.price0[g] / c.econ.m.cpi, x.landed[g] / x.landed0[g].max(1e-9) / c.econ.m.cpi, x.dem[g] / x.dem0[g], x.dem_ex[g] / x.dem0[g], x.order[g] / x.dem0[g], x.import_qty[g] / x.dem0[g], x.mu[g], caps[g] / x.dem0[g], stock / (dem * (1.0 + st.cover[g]) * x.norm[g]).max(1e-12), x.fill[g], run / cap, wk / cap, x.infeed[i], x.mix[i][st.makers[g][0].1]);
    }
    {
        let mut worst: Vec<(f64, String)> = vec![];
        let (mut a, mut b, mut k) = (0.0, 0.0, 0.0);
        for g in 0..st.ng { for ((e, _), q) in w.trade.shares[id.i()][g].iter().zip(&w.trade.plan[id.i()][g]) {
            let y = trade::way(st, w, *e, id, g);
            let v = *q as f64 / y.open.max(0.01) * w.country(*e).econ.x.pd[g] / w.country(*e).econ.m.fx * c.econ.m.fx * 48.0 / c.econ.m.gdp;
            a += v; b += v * y.open; k += v * y.open * w.country(*e).econ.x.ex_fill[g];
            if y.open < 0.99 { worst.push((v * (1.0 - y.open), format!("{}<{} {:.2}", d.goods[g].id, w.country(*e).iso3, y.open))); }
            let f = w.country(*e).econ.x.ex_fill[g]; if f < 0.99 { worst.push((v * (1.0 - f), format!("{}<{} wyp {:.2}", d.goods[g].id, w.country(*e).iso3, f))); }
        } }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        let full: f64 = w.network.edges.iter().filter(|e| e.load > 1.4 * net::usable(e)).count() as f64;
        eprintln!("   import zamówiony {a:.3} otwarty {b:.3} wydany {k:.3} zatory {full} {:?}", worst.iter().take(7).map(|v| format!("{:.4} {}", v.0, v.1)).collect::<Vec<_>>());
        let x = &c.econ.x;
        let world = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) / c.econ.m.fx).sum::<f64>();
        let mut drop: Vec<(f64, String)> = (0..st.ng).map(|g| { let a = world(&|c| c.econ.x.mu0[g] * c.econ.x.dem0[g] * c.econ.x.price0[g]); let b = world(&|c| c.econ.x.import_qty[g] * c.econ.x.price0[g]); let dem = world(&|c| c.econ.x.dem[g] * c.econ.x.price0[g]) / world(&|c| c.econ.x.dem0[g] * c.econ.x.price0[g]); let mu = world(&|c| c.econ.x.mu[g] * c.econ.x.dem0[g] * c.econ.x.price0[g]) / a.max(1e-9); (a - b, format!("{} imp {:.2} popyt {:.2} mu {:.2}", d.goods[g].id, b / a.max(1e-9), dem, mu)) }).collect();
        drop.sort_by(|a, b| b.0.total_cmp(&a.0));
        let kw = 48.0 / world(&|c| c.econ.m.gdp);
        eprintln!("   świat import {:.3} plan {:.3}: {:?}", (0..st.ng).map(|g| world(&|c| c.econ.x.import_qty[g] * c.econ.x.price0[g])).sum::<f64>() * kw, (0..st.ng).map(|g| world(&|c| c.econ.x.mu0[g] * c.econ.x.dem0[g] * c.econ.x.price0[g])).sum::<f64>() * kw, drop.iter().take(8).map(|v| format!("{:.4} {}", v.0 * kw, v.1)).collect::<Vec<_>>());
        let _ = x;
        let l = &c.econ.ledger;
        let y = c.econ.m.gdp;
        let hh: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| l.balance(g.acc)).sum();
        let steady: f64 = c.regions.iter().map(|r| r.econ.steady.iter().sum::<f64>()).sum::<f64>() * 12.0;
        let firms: f64 = c.firms.iter().map(|f| l.balance(f.acc)).sum();
        let small: f64 = c.regions.iter().filter_map(|r| r.econ.small_acc).map(|a| l.balance(a)).sum();
        { let x = &c.econ.x; let need = c.policies[st.p.bank_capital].max(0.04) * (c.econ.loans + 0.15 * x.bonds.bank); eprintln!("   BANK zdrowie {:.3} panika {:.3} idle {:.4} depozyty {:.3} obligacje {:.3} rozpietosc {:.3} finans {:.3} strata {:.4} dlug {:.3} rezerwy {:.4}", l.balance(c.econ.bank) / need, x.panic, x.reserve_pay * 12.0 / y, hh / y, x.bonds.bank / y, x.spread, x.funding, c.econ.bad_loans / y, c.econ.m.debt / y, c.econ.m.reserves * c.econ.m.fx / y); }
        eprintln!("   stopa {:.4} kredyt {:.4} mood {:.3}/{:.3} credit {:.3} gosp {:.3} dochód {:.3} firmy {:.3} małe {:.3} pula {:.3} skarb {:.3} kred {:.3} zyski {:.3} dealer {:.3} nap {:.3} hh_loans {:.3}", c.econ.m.policy_rate, c.econ.m.loan_rate, c.econ.m.consumer_confidence, c.econ.m.business_confidence, c.econ.x.credit, hh / y, steady / y, firms / y, small / y, c.econ.x.pool.iter().sum::<f64>() / y, l.balance(c.econ.gov) / y, c.econ.loans / y, c.econ.x.profits * 12.0 / y, l.balance(c.econ.fx_dealer) / y, c.econ.x.capital_in * 12.0 / y, c.econ.x.hh_loans / y);
    }
    let (x, m) = (&c.econ.x, &c.econ.m);
    let k = 12.0 / m.gdp;
    let tot: f64 = (0..st.ng).map(|g| x.dem[g] * c.econ.price[g]).sum();
    let mean = |f: &dyn Fn(usize) -> f64| (0..st.ng).map(|g| f(g) * x.dem[g] * c.econ.price[g]).sum::<f64>() / tot;
    let caps = capacity(st, c);
    let serv = mean(&|g| if st.storable[g] { 0.0 } else { (x.dem[g] + x.dem_ex[g]) * (1.0 - x.mu[g]) / caps[g].max(1e-9) / x.norm[g] - 1.0 });
    let good = mean(&|g| if st.storable[g] { c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() / ((x.dem[g] + x.dem_ex[g]) * (1.0 + st.cover[g]) * x.norm[g]).max(1e-9) - 1.0 } else { 0.0 });
    {
        let gap = |g: usize| { let (mut a, mut b) = (0.0, 0.0); for (i, o) in &st.makers[g] { let y = x.output[*i] * x.mix[*i][*o] + 1e-9; a += y * x.cost[*i]; b += y; } ((a / b) / x.pd[g]).ln().clamp(-1.0, 1.0) * if st.sigma[g] >= 3.5 { 0.05 } else { 0.07 } };
        let tight = |g: usize| if st.storable[g] { -(c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() / ((x.dem[g] + x.dem_ex[g]) * (1.0 + st.cover[g]) * x.norm[g]).max(1e-12)).max(0.05).ln().clamp(-1.2, 3.0) * if st.sigma[g] >= 3.5 { 0.035 } else { 0.014 } } else { (((x.dem[g] + x.dem_ex[g]) * (1.0 - x.mu[g])) / caps[g].max(1e-9) / x.norm[g] - 1.0).clamp(-0.6, 0.6) * if g == st.id.electricity { 0.05 } else { 0.022 } };
        let q = 48.0;
        eprintln!("   CENY rocznie: oczekiwania {:.4} koszt {:.4} ciasno usł {:.4} ciasno tow {:.4} braki {:.4} | udział usług {:.2}", x.expected, q * mean(&gap), q * mean(&|g| if st.storable[g] { 0.0 } else { tight(g) }), q * mean(&|g| if st.storable[g] { tight(g) } else { 0.0 }), q * mean(&|g| 0.12 * (1.0 - x.fill[g])), mean(&|g| if st.storable[g] { 0.0 } else { 1.0 }));
        let mut top: Vec<(f64, usize)> = (0..st.ng).filter(|g| x.dem[*g] > 0.0).map(|g| (x.dem[g] * c.econ.price[g] / tot * (x.pd[g].ln()), g)).collect();
        top.sort_by(|a, b| b.0.total_cmp(&a.0));
        eprintln!("   CENY udziały {}", top.iter().take(12).map(|(v, g)| format!("{} {:.4} (pd {:.3} koszt {:.3} fill {:.3} ciasno {:.3} płaca/tfp)", d.goods[*g].id, v, x.pd[*g], x.cost[st.makers[*g][0].0], x.fill[*g], q * tight(*g))).collect::<Vec<_>>().join(", "));
        let hh: f64 = c.regions.iter().map(|r| r.econ.steady.iter().sum::<f64>()).sum();
        let earned: f64 = c.regions.iter().map(|r| r.econ.earned.iter().sum::<f64>()).sum();
        let other: f64 = c.regions.iter().map(|r| r.econ.other_income.iter().sum::<f64>()).sum();
        let plan: f64 = c.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() * 4.0;
        let q = 12.0 / x.gdp0;
        eprintln!("   NOMINALNIE C {:.4} plan {:.4} dochód stały {:.4} zarobki {:.4} inne {:.4} G {:.4} plan G {:.4} I {:.4} X {:.4} M {:.4} PKB {:.4} cpi {:.4} nadwyżka bud {:.4} rząd dochody {:.4}", x.final_use[0] * q, plan * q, hh * q, earned * q, other * q, x.final_use[1] * q, x.gov_plan.iter().sum::<f64>() * 4.0 * q, x.final_use[2] * q, x.month_exports * q, x.month_imports * q, (x.va_month.iter().sum::<f64>() + x.product_tax) * q, x.cpi_now, (m.revenue - m.spending) / x.gdp0, m.revenue / x.gdp0);
        let l = &c.econ.ledger;
        eprintln!("   PRZEPŁYWY {}", Flow::ALL.iter().filter(|f| l.flow_last(**f) * q > 0.0015).map(|f| format!("{} {:.4}", f.name(), l.flow_last(*f) * q)).collect::<Vec<_>>().join(" "));
        let base = x.gdp0 / 48.0;
        let mut v: Vec<(f64, usize)> = (0..st.ng).map(|g| ((x.import_qty[g] * x.landed0[g] - x.mu0[g] * (x.dem0[g] + 0.0) * x.landed0[g]) / base, g)).collect();
        v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        let yg = c.econ.m.gdp / 48.0; let mut e: Vec<(f64, usize)> = (0..st.ng).map(|g| (c.econ.exports[g] * c.econ.price[g] / yg, g)).collect(); e.sort_by(|a, b| b.0.total_cmp(&a.0));
        eprintln!("   EKSPORT zasięg {:.2} suma {:.3} {}", x.range, e.iter().map(|v| v.0).sum::<f64>(), e.iter().take(14).map(|(q, g)| format!("{} {:.4} (cena/cpi {:.2} zysk rywali {:.2} mu {:.3}->{:.3} import {:.4})", d.goods[*g].id, q, c.econ.price[*g] / x.price0[*g] / c.econ.m.cpi, x.rivals[*g], x.mu0[*g], x.mu[*g], c.econ.imports[*g] * c.econ.price[*g] / yg)).collect::<Vec<_>>().join(", "));
        eprintln!("   IMPORT zmiana {:.4} {}", v.iter().map(|v| v.0).sum::<f64>(), v.iter().take(14).map(|(q, g)| format!("{} {:+.4} (mu {:.3}->{:.3} popyt {:.3} eks/pop {:.2} landed {:.3} pd {:.3} fill {:.2} know {:.3})", d.goods[*g].id, q, x.mu0[*g], x.mu[*g], x.dem[*g] / x.dem0[*g].max(1e-12), x.dem_ex[*g] / x.dem[*g].max(1e-12), x.landed[*g] / x.landed0[*g].max(1e-12), x.pd[*g], x.fill[*g], x.knowhow[st.makers[*g][0].0])).collect::<Vec<_>>().join(", "));
        let ul: f64 = { let (mut a, mut b) = (0.0, 0.0); for p in &c.econ.plants { let i = p.industry.i(); let k = p.workers * x.pay[i]; a += k / p.tfp; b += k; } a / b };
        eprintln!("   PŁACE odwrotność tfp {:.4} indeks {:.4} capital {:.4} rate {:.4}", ul, x.tfp_index, 0.6 * c.econ.price[st.id.construction] / x.price0[st.id.construction] + 0.4 * c.econ.price[st.id.machinery] / x.price0[st.id.machinery], 1.0 + 1.5 * ((m.loan_rate - x.expected) - x.real_rate0));
    }
    { let t: f64 = c.regions.iter().map(|r| r.econ.gdp_y).sum(); let f = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(|r| f(r) * r.econ.gdp_y).sum::<f64>() / t; let s: Vec<f64> = c.econ.plants.iter().map(|p| p.capacity).collect(); eprintln!("   EFF {:.3} transport {:.3} prąd {:.3} cyfra {:.3} niepokój {:.3} szkody {:.3} strajki {:.3} zdolność {:.3} podatki {:.3}", f(&|r| r.econ.eff), f(&|r| r.econ.transport), f(&|r| r.econ.power), f(&|r| r.econ.digital), f(&|r| r.unrest), f(&|r| r.damage), c.society.strikes, s.iter().sum::<f64>(), m.revenue / m.gdp); }
    let workers: f64 = c.econ.plants.iter().map(|p| p.workers).sum();
    eprintln!("{iso} C {:.3} G {:.3} I {:.3} X {:.3} M {:.3} real {:.4} praca {:.4} u {:.3} usł {serv:.3} zapas {good:.3} koszt/pd {:.3} pd/p0 {:.3} landed {:.3} cena {:.3} fill {:.3} wage {:.3} oczek {:.3} tfp {:.3} plan {:.3} kasaI {:.3} vac {:.3}", x.final_use[0] * k, x.final_use[1] * k, x.final_use[2] * k, x.month_exports * k, x.month_imports * k, x.real_month * 12.0 / x.gdp0, workers / x.labor_force, m.unemployment,
        mean(&|g| x.cost[st.makers[g][0].0] / x.pd[g] - 1.0), mean(&|g| x.pd[g]), mean(&|g| if x.landed[g] > 0.0 { x.landed[g] / x.landed0[g].max(1e-9) } else { 1.0 }), mean(&|g| c.econ.price[g] / x.price0[g]), mean(&|g| x.fill[g]), x.wage.iter().sum::<f64>() / 3.0, x.expected, x.tfp_index, c.regions.iter().flat_map(|r| r.econ.plan.iter()).sum::<f64>() * 4.0 * k, x.capex.map_or(0.0, |a| c.econ.ledger.balance(a)) / m.gdp, x.vacancies);
}
