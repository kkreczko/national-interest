use crate::{firms::{self, Env, Out, Remit}, net, shadow, stat::*, state::{self, SLOW}, trade, week};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;

fn env(w: &World) -> Env {
    let gdp: f64 = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum::<f64>().max(1e-9);
    let avg = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) * c.econ.m.gdp / c.econ.m.fx).sum::<f64>() / gdp;
    let know = avg(&|c| c.econ.x.score0);
    Env { date: w.date, world_infl: avg(&|c| c.econ.m.inflation.min(0.3)), world_real: avg(&|c| c.econ.m.policy_rate.min(0.3) - c.econ.x.expected.min(0.3)), world_score: know.max(1e-6) }
}

pub fn weeks(st: &Stat, w: &mut World, ctx: &Ctx, frozen: bool) {
    let d = ctx.data;
    w.countries.par_iter_mut().for_each(|c| {
        let stock = (0..st.ng).map(|g| if st.storable[g] { c.regions.iter().map(|r| r.econ.stock[g]).sum() } else { 0.0 }).collect();
        c.econ.x.book = GoodsBook { stock, made: vec![0.0; st.ng], imported: vec![0.0; st.ng], used: vec![0.0; st.ng], exported: vec![0.0; st.ng], lost: vec![0.0; st.ng] };
        week::week(st, d, c, frozen);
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
        x.hh_rate = c.econ.m.loan_rate - x.expected;
        x.month_wages = c.econ.m.wage / 1000.0;
        x.growth_gap = d.countries[c.id.i()].ind("growth");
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
    for round in 0..ROUNDS {
        for k in 0..4 {
            weeks(st, w, ctx, true);
            if round == 0 && k < 2 { for c in &mut w.countries { let x = &mut c.econ.x; x.freight_abroad = x.import_freight.iter().sum::<f64>() / c.econ.price[st.id.freight]; fit_freight(st, d, x, 1.0); x.logistics = x.logistics0; } }
            for c in &mut w.countries {
                let Country { regions, econ, .. } = c;
                for g in 0..st.ng { let mu = econ.x.mu[g]; econ.price[g] = (1.0 - mu) * econ.x.pd[g] + mu * econ.x.landed[g]; for r in regions.iter_mut() { r.econ.price[g] = econ.price[g]; } }
            }
            debug(st, d, w);
        }
        let e = env(w);
        for c in &mut w.countries { c.econ.x.world_real0 = e.world_real; }
        let outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
            let def = &d.countries[c.id.i()];
            let mut out = Out::default();
            let mut rng = ctx.rng("economy.tune", c.id.0 as u64);
            if round < 6 { fit_capacity(st, d, c, round); }
            state::stats(st, c, true);
            firms::run(st, d, c, &mut out, true, &mut rng);
            state::households(st, c, true);
            state::budget(st, c, true, &mut out);
            let gdp = c.econ.x.gdp0;
            let x = &mut c.econ.x;
            let find = |v: &[BudgetItem], k: &str| v.iter().find(|i| i.key == k).map_or(0.0, |i| i.month);
            let rev: f64 = x.budget.revenue.iter().map(|i| i.month).sum::<f64>() * 12.0 - find(&x.budget.revenue, "fees") * 12.0;
            let target = def.ind("gov_rev_gdp") * gdp;
            let taxes = rev - find(&x.budget.revenue, "dividends") * 12.0;
            let k = ((target - (rev - taxes)).max(0.1 * target) / taxes.max(1e-9)).clamp(0.4, 2.5);
            x.tax_effort = (x.tax_effort * k).clamp(0.12, 0.97);
            x.other_rev = ((target - rev - taxes * (k.min(1.0) - 1.0)) / gdp).max(0.0) * 0.5 + x.other_rev * 0.5;
            let paid: f64 = ["pensions", "unemployment", "children", "social"].iter().map(|k| find(&x.budget.spending, k)).sum::<f64>() * 12.0;
            let other: f64 = x.budget.spending.iter().map(|i| i.month).sum::<f64>() * 12.0 - paid - find(&x.budget.spending, "other_transfers") * 12.0;
            let room = (def.ind("gov_exp_gdp") * gdp - other).max(0.01 * gdp);
            let cov = (x.welfare_cov * (room / paid.max(1e-9)).clamp(0.3, 3.0)).clamp(0.12, 1.6);
            x.other_exp = (room - paid * cov / x.welfare_cov.max(1e-9)).max(0.0) / gdp;
            x.welfare_cov = cov;
            let basic = def.ind("priv_cons").max(0.2) * gdp / 12.0;
            consumption_plan(c, basic);
            state::spending(st, d, c, true);
            out
        }).collect();
        settle(st, w, &e, &outs, true);
        if round + 1 < ROUNDS { for r in &mut w.trade.flow { r.fill(0.0); } } else { for r in &mut w.trade.flow { r.iter_mut().for_each(|v| *v *= 12.0); } }
        if round + 1 == ROUNDS { finish(st, w, ctx); }
        for c in &mut w.countries { state::reset(st, c); c.econ.ledger.close_month(); }
    }
    for c in &mut w.countries { c.explain = Default::default(); }
}

fn fit_freight(st: &Stat, d: &GameData, x: &mut EconX, k: f64) {
    let fr = st.id.freight;
    let inside: f64 = (0..st.ni).map(|i| x.output0[i] * d.industries[i].inputs.iter().filter(|v| v.0.i() == fr).map(|v| v.1).sum::<f64>()).sum();
    let to = ((x.dem0[fr] - x.freight_abroad) / inside.max(1e-12)).clamp(0.15, 1.0);
    x.logistics0 += (to - x.logistics0) * k;
}
fn fit_capacity(st: &Stat, d: &GameData, c: &mut Country, round: usize) {
    let x = &mut c.econ.x;
    fit_freight(st, d, x, 0.5);
    if round == 0 { return; }
    for i in 0..st.ni {
        let g = d.industries[i].outputs[0].0.i();
        if st.storable[g] || st.id.power.contains(&i) || x.fill[g] > 0.995 { continue; }
        let k = (1.0 / x.fill[g].max(0.3)).min(1.35);
        for p in c.econ.plants.iter_mut().filter(|p| p.industry.i() == i) { p.capacity *= k; p.workers *= k; }
        x.output0[i] *= k;
        x.output[i] *= k;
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
        let rules = week::Rules::new(st, d, c);
        let coef = week::coefs(st, d, &c.econ.x);
        let dealer = c.econ.fx_dealer;
        let Country { regions, econ, .. } = c;
        let Econ { ledger, x, price, m, .. } = econ;
        for g in 0..st.ng {
            let mu = x.mu[g];
            price[g] = (1.0 - mu) * x.pd[g] + mu * x.landed[g];
            for r in regions.iter_mut() { r.econ.price[g] = price[g]; }
        }
        x.price0.clone_from(price);
        x.landed0.clone_from(&x.landed);
        for g in 0..st.ng { x.cpi_base[g] = week::consumer_price(st, &rules, price[g], price[st.id.retail], g, 0.0); }
        for i in 0..st.ni {
            let input: f64 = coef[i].iter().map(|(g, a)| a * price[*g] * (1.0 + rules.carbon * st.carbon(*g))).sum();
            let plain: f64 = coef[i].iter().map(|(g, a)| a * price[*g]).sum();
            x.va_base[i] = 1.0 - plain;
            let wage = x.crew[i] * x.pay[i];
            x.margin[i] = 1.0 - input - wage;
            x.margin0[i] = x.margin[i].max(0.03);
            x.cost0[i] = (input + wage + x.margin0[i]) * (1.0 - rules.subsidy[i]);
            x.cost[i] = 1.0;
        }
        for k in 0..2 { let i = st.id.power[k]; x.fuel_ref[k] = coef[i].iter().map(|(g, a)| a * price[*g] * (1.0 + rules.carbon * st.carbon(*g))).sum::<f64>() / price[st.id.electricity]; }
        let nominal = x.va_month.iter().sum::<f64>() + x.product_tax;
        x.value = nominal / x.real_month.max(1e-9);
        if first { eprintln!("{} gdp {:.3} rev {:.3} exp {:.3} effort {:.2} fees {:.3} cov {:.2} other {:.3} X {:.3} M {:.3} C {:.3}", c.iso3, nominal * 12.0 / x.gdp0, m.revenue / x.gdp0, m.spending / x.gdp0, x.tax_effort, x.other_rev, x.welfare_cov, x.other_exp, x.month_exports * 12.0 / x.gdp0, x.month_imports * 12.0 / x.gdp0, x.final_use[0] * 12.0 / x.gdp0); }
        let k = nominal * 12.0 / x.gdp0;
        x.gdp_months.iter_mut().for_each(|v| *v *= k);
        x.gdp_real_months.iter_mut().for_each(|v| *v *= k);
        m.gdp = x.gdp0 * k;
        m.gdp_real = m.gdp;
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
    let need: Vec<f64> = w.countries.iter().map(|c| { let n = c.population(); let pc = c.econ.m.gdp / c.econ.m.fx / n.max(1e-9); n.powf(0.7) * (6.0 / pc.max(0.3)).powf(1.3).min(20.0) * if pc < 13.0 { 1.0 } else { 0.0 } }).collect();
    let sum: f64 = need.iter().sum::<f64>().max(1e-9);
    for (c, n) in w.countries.iter_mut().zip(need) { let (dealer, gov, fx) = (c.econ.fx_dealer, c.econ.gov, c.econ.m.fx); let v = c.econ.ledger.pay(dealer, gov, aid * n / sum * fx, Flow::ForeignAid); if v > 0.0 { c.econ.x.month_budget.push(("aid_received".into(), v)); } }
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
    exchange(st, w, env);
}

fn capital(c: &mut Country, v: f64, flow: Flow) -> f64 {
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

fn exchange(st: &Stat, w: &mut World, env: &Env) {
    let mut zones: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, c) in w.countries.iter().enumerate() { zones.entry(c.currency.code.clone()).or_default().push(i); }
    for c in &mut w.countries {
        let p = |k: usize| c.policies[k];
        let open = 1.0 - 0.85 * p(st.p.capital_controls);
        let y = c.econ.m.gdp / 12.0;
        let x = &c.econ.x;
        let real = c.econ.m.policy_rate - x.expected;
        let pull = 1.5 * ((real - env.world_real) - (x.neutral - x.world_real0)).clamp(-0.05, 0.05);
        let fear = 0.6 * (x.spread - 0.05).max(0.0) + 0.5 * x.panic * 0.1 + 0.08 * c.services.pressure.capital_flight + 0.1 * (0.35 - c.politics.stability).max(0.0);
        let flow = x.capital_flow * y + (pull - fear) * open * y;
        let (r, nfa, fx) = (c.econ.m.bond_yield.min(0.12) * 0.5, x.foreign_assets, c.econ.m.fx);
        capital(c, flow, Flow::AssetSale);
        let i = nfa * r / 12.0 * fx;
        let bank = c.econ.bank;
        let dealer = c.econ.fx_dealer;
        if i > 0.0 { capital(c, i, Flow::Interest); c.econ.x.foreign_assets += i / fx; } else { c.econ.ledger.pay(bank, dealer, -i, Flow::Interest); }
        c.econ.x.capital_flow *= 1.0 - 1.0 / 400.0;
        c.econ.x.capital_in = flow;
    }
    let mut values: Vec<(Vec<usize>, f64)> = vec![];
    for ids in zones.into_values() {
        let gdp = |i: &usize| w.countries[*i].econ.m.gdp.max(1e-9);
        let y: f64 = ids.iter().map(gdp).sum();
        let mean = |f: &dyn Fn(&Country) -> f64| ids.iter().map(|i| f(&w.countries[*i]) * gdp(i)).sum::<f64>() / y;
        let b: f64 = ids.iter().map(|i| { let c = &w.countries[*i]; c.econ.ledger.balance(c.econ.fx_dealer) }).sum::<f64>() / (y / 12.0);
        let (infl, exp, target) = (mean(&|c| c.econ.m.inflation), mean(&|c| c.econ.x.expected), mean(&|c| c.policies[st.p.inflation_target]));
        let indep = mean(&|c| c.policies[st.p.cb_independence]);
        let hold = mean(&|c| c.policies[st.p.fx_intervention]);
        let slack = mean(&|c| c.econ.x.u_natural - c.econ.m.unemployment);
        let neutral = mean(&|c| c.econ.x.neutral);
        let rate = mean(&|c| c.econ.m.policy_rate);
        let reserves: f64 = ids.iter().map(|i| w.countries[*i].econ.m.reserves).sum();
        let room = (reserves / (y / w.countries[ids[0]].econ.m.fx * 0.04)).clamp(0.0, 1.0);
        let peg = hold * if b > 0.0 { room } else { 1.0 };
        let rule = neutral + exp + 0.5 * (infl - target) + 0.6 * slack.clamp(-0.1, 0.05) + 0.02 * b.clamp(-1.0, 2.0) * hold;
        let soft = rule - (1.0 - indep) * (0.45 * (rule - 0.03).max(0.0));
        let goal = soft.clamp(-0.005, 1.5);
        let next = rate + (goal - rate) * 0.12;
        let push = 0.05 * b.clamp(-3.0, 4.0) + (exp - env.world_infl) / 12.0 - 0.25 * ((rate - exp) - env.world_real - (neutral - env.world_real)).clamp(-0.1, 0.1) / 12.0;
        let step = (push * (1.0 - peg)).clamp(-0.06, 0.25);
        for i in &ids {
            let c = &mut w.countries[*i];
            if ids.len() > 1 || peg > 0.0 { c.explain.add("fx", "why.central_bank", -push * peg, None); }
            c.explain.add("fx", "why.trade_balance", 0.05 * b, None);
            c.explain.add("fx", "why.inflation_gap", (exp - env.world_infl) / 12.0, None);
            let x = &mut c.econ.x;
            x.neutral += (0.008 + 0.3 * x.tfp_trend - x.neutral) / 240.0;
            c.econ.m.policy_rate = next;
            let bal = c.econ.ledger.balance(c.econ.fx_dealer);
            let (cb, dealer, fx) = (c.econ.central_bank, c.econ.fx_dealer, c.econ.m.fx);
            let v = bal * (0.05 + 0.5 * hold);
            if v > 0.0 {
                let v = v.min(c.econ.m.reserves.max(0.0) * fx * 0.08);
                let q = c.econ.ledger.pay(dealer, cb, v, Flow::AssetSale);
                c.econ.ledger.retire(cb, q, Flow::AssetSale);
                c.econ.m.reserves -= q / fx;
            } else { let q = c.econ.ledger.issue(dealer, -v, Flow::AssetSale); c.econ.m.reserves += q / fx; }
            let bal = c.econ.ledger.balance(dealer);
            capital(c, bal * 0.07, Flow::AssetSale);
        }
        values.push((ids, step));
    }
    for (ids, s) in values { for i in ids { let x = &mut w.countries[i].econ.x; x.ext_value = (x.ext_value * s.exp()).clamp(1e-6, 1e12); } }
    let usd = w.countries.iter().find(|c| c.iso3 == "USA").map_or(1.0, |c| c.econ.x.ext_value);
    for c in &mut w.countries { c.econ.m.fx = c.econ.x.ext_value / usd; }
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
        let odds = m0.min(0.97) / (1.0 - m0.min(0.97)) * rel.clamp(0.05, 20.0).powf(-el) / x.knowhow[i].powf(1.2) * (1.0 + 2.0 * short);
        let cover = caps[g] / (x.dem[g] + x.dem_ex[g]).max(1e-12);
        let to = if own == 0.0 { 1.0 } else { (odds / (1.0 + odds)).max(1.0 - cover) }.clamp(0.0, 1.0);
        let to = if m0 >= 0.999 && own == 0.0 { 1.0 } else { to };
        x.mu[g] += (to - x.mu[g]) * if st.sigma[g] >= 3.5 { 0.15 } else { 0.08 };
    }
}
fn capacity(st: &Stat, c: &Country) -> Vec<f64> {
    let mut v = vec![0.0; st.ng];
    for p in &c.econ.plants { let k = p.capacity * c.regions[p.region as usize].econ.eff; for (g, list) in st.makers.iter().enumerate() { for (i, o) in list { if *i == p.industry.i() { v[g] += k * c.econ.x.mix[*i].get(*o).copied().unwrap_or(0.0); } } } }
    v
}

fn adapt(st: &Stat, d: &GameData, c: &mut Country) {
    let x = &mut c.econ.x;
    for g in 0..st.ng {
        if !st.energy[g] { continue; }
        let rel = (c.econ.price[g] / x.price0[g] / c.econ.m.cpi).clamp(0.1, 10.0);
        let to = x.intensity0[g] * rel.powf(-0.4);
        x.intensity[g] += (to - x.intensity[g]) * 0.02;
    }
    for i in 0..st.ni {
        let n = d.industries[i].outputs.len();
        if n < 2 || st.sec[i] == Sec::Illegal { continue; }
        let score: Vec<f64> = d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| { let g = g.i(); let tight = ((x.dem[g] + x.dem_ex[g]) * (1.0 - x.mu[g]) / x.supply_ref(g, &c.econ.supply)).clamp(0.5, 2.0); x.mix[i][o] * (1.0 + 0.04 * ((x.pd[g] / x.cost[i].max(1e-9)).ln().clamp(-0.5, 0.5) + 0.5 * (tight - 1.0))) }).collect();
        let sum: f64 = score.iter().sum::<f64>().max(1e-12);
        x.mix[i] = score.into_iter().map(|v| v / sum).collect();
    }
}
trait Supply { fn supply_ref(&self, g: usize, s: &[f64]) -> f64; }
impl Supply for EconX { fn supply_ref(&self, g: usize, s: &[f64]) -> f64 { (s[g] - self.import_qty[g]).max(1e-9) } }

pub fn month(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let e = env(w);
    w.trade.flow.par_iter_mut().for_each(|r| r.iter_mut().for_each(|v| *v *= 11.0 / 12.0));
    let names = crate::init::Names::load(d);
    crate::act::pending(st, w, ctx);
    crate::effects::embargoes(d, w);
    let outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
        let mut out = Out { date: e.date, ..Default::default() };
        let mut rng = ctx.rng("economy.month", c.id.0 as u64);
        state::stats(st, c, false);
        crate::effects::track_policies(d, c);
        firms::run(st, d, c, &mut out, false, &mut rng);
        state::households(st, c, false);
        shadow::country(st, d, c, &mut out);
        state::budget(st, c, false, &mut out);
        state::finance(st, c, &e, &mut out);
        state::wages_and_growth(st, d, c, &e, &mut out);
        state::infrastructure(st, c, false);
        state::labor(st, c);
        openness(st, c);
        adapt(st, d, c);
        firms::entry(st, d, c, &names, &mut out, &mut rng);
        state::plans(c);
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
    for c in &mut w.countries { state::reset(st, c); c.econ.x.price_prev.clone_from(&c.econ.price); }
}

fn confidence(st: &Stat, c: &mut Country) {
    let m = &mut c.econ.m;
    let x = &c.econ.x;
    let cons = (0.5 + 2.0 * (m.growth - 0.015).clamp(-0.1, 0.05) - 1.2 * (m.inflation - 0.03).clamp(-0.02, 0.3) - 1.5 * (m.unemployment - x.u_natural).clamp(-0.05, 0.15) - 0.3 * x.panic).clamp(0.05, 0.95);
    let biz = (0.5 + 2.5 * (m.growth - 0.015).clamp(-0.1, 0.05) + 0.25 * (c.politics.stability - 0.6) - 1.0 * (x.spread - 0.02).clamp(0.0, 0.2) - 0.8 * (m.inflation - 0.03).clamp(-0.01, 0.3) - 0.2 * (c.policies[st.p.business_regulation] - 0.45)).clamp(0.05, 0.95);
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
