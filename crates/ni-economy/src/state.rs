use crate::{calib, firms::{self, Env, Note, Out}, stat::*};
use ni_core::prelude::*;

use ni_core::tail::RICH;
pub const SLOW: f64 = 0.02;
const WINDFALL: f64 = 0.035;

pub fn tax_rate(rel: f64, lo: f64, mid: f64, hi: f64) -> f64 {
    let one = |r: f64| { let r = r.max(1e-6); ((r.min(0.8) - 0.25).max(0.0) * lo + (r.min(1.8) - 0.8).max(0.0) * mid + (r - 1.8).max(0.0) * hi) / r };
    0.3 * one(rel * 0.55) + 0.45 * one(rel) + 0.25 * one(rel * 1.9)
}

pub struct Benefit { pub key: &'static str, pub flow: Flow, pub region: usize, pub group: usize, pub money: f64 }
pub fn benefits(st: &Stat, c: &Country, wage: f64) -> Vec<Benefit> {
    let p = |k: usize| c.policies[k];
    let cov = c.econ.x.welfare_cov;
    let mut v = vec![];
    let late = ((c.econ.x.retire0 - p(st.p.retirement_age)) / 5.0).clamp(-2.0, 2.0);
    for (r, reg) in c.regions.iter().enumerate() {
        if reg.occupied_by.is_some() { continue; }
        let mut add = |key, flow, group: usize, money: f64| if money > 0.0 { v.push(Benefit { key, flow, region: r, group, money: money * cov }) };
        let old = (reg.pop.aged(65, 85) + late * reg.pop.aged(60, 65)).max(0.0);
        add("pensions", Flow::Pension, 8, old * p(st.p.pension_level) * wage);
        let idle = (reg.econ.labor - reg.econ.employed).max(0.0);
        let long = if reg.econ.idle0 > 0.0 { idle.min(reg.econ.idle0) } else { idle };
        let each = 0.6 * p(st.p.unemployment_benefit) * wage;
        add("unemployment", Flow::UnemploymentBenefit, 9, long * each);
        for (k, s) in [(0, 0.45), (1, 0.45), (2, 0.1)] { add("unemployment", Flow::UnemploymentBenefit, k, (idle - long) * each * s); }
        let kids = reg.pop.aged(0, 15);
        let share = [0.24, 0.12, 0.24, 0.12, 0.1, 0.1, 0.04, 0.0, 0.0, 0.04];
        let sum: f64 = reg.groups.iter().zip(share).map(|(g, s)| if g.size > 0.0 { s } else { 0.0 }).sum();
        for (k, s) in share.into_iter().enumerate() { if reg.groups[k].size > 0.0 && sum > 0.0 { add("children", Flow::FamilyBenefit, k, kids * p(st.p.child_benefit) * wage * s / sum); } }
        for (k, s) in [(9, 0.5), (8, 0.08), (2, 0.06), (1, 0.08), (7, 0.05)] { add("social", Flow::SocialAid, k, reg.groups[k].size * s * p(st.p.social_assistance) * wage); }
    }
    v
}

pub const DRAWN: f64 = 0.12;

pub fn labor(st: &Stat, d: &GameData, c: &mut Country, date: Date) {
    let law = crate::laws::read(st, d, c, date).labor * (1.0 - c.econ.x.unfit).clamp(0.5, 1.1);
    let ret = c.policies[st.p.retirement_age];
    let (will, late) = crate::supply::offered(st, d, c);
    crate::supply::floor(st, d, c);
    let h = home_rules(d);
    let raw = (c.forces.raw[0] - c.forces.raw[1]) / 1000.0;
    let old = (c.military.personnel - c.econ.x.mil0) / 1000.0 - raw;
    let x = &c.econ.x;
    let pull = 1.0 + DRAWN * (x.part_wage - 1.0).clamp(-0.5, 0.5);
    let older = (ret - x.retire0) / 5.0;
    let sum = |lo: usize, hi: usize| c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(lo, hi)).sum::<f64>().max(1e-9);
    let (grown, fresh) = (sum(20, 60), sum(20, 25));
    let total: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(15, 65)).sum::<f64>().max(1e-9);
    let settled = crate::programmes::apart(st, c);
    let mut all = 0.0;
    for r in &mut c.regions {
        if r.occupied_by.is_some() { r.econ.labor = 0.0; continue; }
        let n = r.pop.aged(15, 65);
        let extra = if older >= 0.0 { older * r.pop.aged(65, 70) * 0.55 } else { older * r.pop.aged(60, 65) * 0.5 };
        let rate = r.econ.participation * pull * will;
        let gone = old * (rate * h.prime).min(1.0) * r.pop.aged(20, 60) / grown + raw * (rate * h.young).min(1.0) * r.pop.aged(20, 25) / fresh + r.pop.lame() * h.idle * rate;
        r.econ.labor = (n * rate + late * r.pop.aged(65, 75) + extra + settled * n / total - gone).max(0.01 * n) * law;
        all += r.econ.labor;
    }
    c.econ.x.labor_force = all;
}

pub fn fisher(rate: f64, expected: f64) -> f64 { (1.0 + rate) / (1.0 + expected.max(-0.5)) - 1.0 }
pub fn near(x: &EconX) -> f64 { (4.0 * (x.expected - 0.06)).clamp(0.0, 0.8) }
pub fn yearly(rate: f64) -> f64 { rate.max(-0.5).ln_1p() }

pub fn pace(x: &EconX) -> f64 { ((yearly(x.expected) + x.tfp_trend) / 12.0).exp_m1().clamp(-0.004, 0.5) }

struct Tops { wealth: (f64, f64, f64), incomes: (f64, f64, f64), leaving: f64 }
fn tops(st: &Stat, c: &mut Country, frozen: bool) -> Tops {
    let t = &st.tails;
    let (rate, usual) = (c.policies[st.p.wealth_tax], c.policies[st.p.income_tax_high]);
    let named = ni_core::tail::named(c, "incomes");
    let gdp = c.econ.m.gdp;
    let people: f64 = c.regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
    let weigh = |alpha: f64| c.regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| r.groups.iter().enumerate()).map(|(k, g)| g.size * RICH[k].powf(alpha)).sum::<f64>().max(1e-9);
    let rich = t.wealth(gdp, people, t.wealth_floor(c, gdp, people));
    let high = t.incomes(gdp, people, c.econ.m.gini, t.income_floor(named.map_or(0.0, |x| x.1), gdp, people));
    let (wealth, incomes) = (weigh(rich.alpha), weigh(high.alpha));
    let top = named.map_or(0.0, |x| x.0);
    let x = &mut c.econ.x;
    let goal = [t.wealth_lost(rate), t.income_lost(top, usual, high.alpha)];
    let old = x.fled;
    for (i, months) in [t.wealth.months, t.incomes.months].into_iter().enumerate() { if frozen { x.fled[i] = goal[i]; } else { x.fled[i] += (goal[i] - x.fled[i]) / months; } }
    let effort = x.tax_effort / 12.0;
    let leaving = t.wealth.leave * (x.fled[0] - old[0]).max(0.0) * if rate > 0.0 { rich.money } else { 0.0 } + t.incomes.leave * (x.fled[1] - old[1]).max(0.0) * high.money;
    Tops { wealth: (rate * rich.money * (1.0 - x.fled[0]) * effort, rich.alpha, wealth), incomes: ((top - usual).max(0.0) * high.money * (1.0 - x.fled[1]) * effort, high.alpha, incomes), leaving: if frozen { 0.0 } else { leaving } }
}

pub fn households(st: &Stat, c: &mut Country, frozen: bool, heirs: f64) {
    let p = |k: usize| c.policies[k];
    let (lo, mid, hi, soc) = (p(st.p.income_tax_low), p(st.p.income_tax_mid), p(st.p.income_tax_high), p(st.p.social_contributions));
    let prop = p(st.p.property_tax);
    let funding = crate::fiscal::paid(&c.econ.x);
    let wage = c.econ.x.month_wages;
    let mut list = benefits(st, c, wage * 0.75);
    crate::ahead::turn(&mut c.econ.x, &mut list, funding, frozen);
    let aid = crate::programmes::pay(st, c, c.econ.m.gdp / 12.0);
    let top = tops(st, c, frozen);
    let Country { regions, econ, .. } = c;
    let Econ { ledger, gov, bank, fx_dealer, x, m, loans, .. } = econ;
    let (gov, bank, dealer) = (*gov, *bank, *fx_dealer);
    let effort = x.tax_effort;
    let hidden = 0.7 * x.shadow.undeclared;
    let y = m.gdp / 12.0;
    let heads: Vec<f64> = regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);
    let mut keys: std::collections::BTreeMap<&str, (f64, Flow, [f64; 10])> = Default::default();
    let (mut bands, mut dues) = ([0.0; 3], [0.0; 10]);
    for b in list { let r = &mut regions[b.region]; let v = ledger.pay(gov, r.groups[b.group].acc, b.money * funding, b.flow); r.econ.other_income[b.group] += v; let e = keys.entry(b.key).or_insert((0.0, b.flow, [0.0; 10])); e.0 += v; e.2[b.group] += v; }
    let (mut helped, mut hired) = ((0.0, [0.0; 10]), 0.0);
    for (r, k, money, flow) in aid { let v = ledger.pay(gov, regions[r].groups[k].acc, if flow == Flow::Program { money * funding } else { money }, flow); regions[r].econ.other_income[k] += v; helped.0 += v; helped.1[k] += v; if flow == Flow::PublicWages { hired += v; } }
    if helped.0 > 0.0 { x.settle(-hired, Flow::PublicWages); x.settle(hired - helped.0, Flow::Program); x.month_budget.push(("programs".into(), -helped.0)); x.split("programs", &helped.1); }
    for (k, (v, f, who)) in keys { x.enter(k, -v, f); x.split(k, &who); }
    if x.other_exp > 0.0 { let mut sum = 0.0; for (r, h) in regions.iter_mut().zip(&heads) { if *h > 0.0 { for g in &r.groups { sum += ledger.pay(gov, g.acc, x.other_exp * y * funding * g.size / all, Flow::SocialAid); } for (k, g) in r.groups.iter().enumerate() { r.econ.other_income[k] += x.other_exp * y * funding * g.size / all; } } } x.enter("other_transfers", -sum, Flow::SocialAid); }
    let gdp_pc = m.gdp / 12.0 / all;
    let rich_all: f64 = regions.iter().zip(&heads).filter(|h| *h.1 > 0.0).flat_map(|(r, _)| r.groups.iter().enumerate().map(|(k, g)| g.size * RICH[k])).sum::<f64>().max(1e-9);
    let [fees, rent, more] = firms::other_income(st, x, m.gdp);
    let taken_in = |r: &Region, k: usize| (r.econ.earned[k] + r.econ.other_income[k]).max(0.0);
    let takings = regions.iter().zip(&heads).filter(|h| *h.1 > 0.0).flat_map(|(r, _)| (0..10).map(|k| taken_in(r, k))).sum::<f64>().max(1e-9);
    let deposit_rate = saver_rate(m.policy_rate) / 12.0;
    let mut bond_paid = 0.0;
    let stakes = crate::books::stakes(regions);
    let bond_income = x.bonds.domestic * coupon(&st.debt, x.avg_yield) / 12.0;
    let target_debt = x.hh_ratio * (1.0 - 1.5 * (fisher(m.loan_rate, x.expected) - x.hh_rate).clamp(-0.1, 0.15)).max(0.2) * (0.5 + 0.5 * x.credit);
    let (mut debt_now, mut taken) = (0.0, 0.0);
    let k_smooth = if frozen { 0.5 } else { 0.12 };
    let pace = if frozen { 0.0 } else { pace(x) };
    let eaten = yearly(x.expected.max(0.0)) / 12.0;
    for ((r, h), stake) in regions.iter_mut().zip(&heads).zip(&stakes) {
        if *h <= 0.0 { r.groups.iter_mut().for_each(|g| { g.income = 0.0; g.spending = 0.0; }); r.econ.earned = [0.0; 10]; r.econ.other_income = [0.0; 10]; r.econ.spent = [0.0; 10]; continue; }
        let mortgage: [f64; 10] = std::array::from_fn(|k| crate::housing::interest(r, k, x, m.loan_rate));
        let homes = r.econ.home.count > 0.0;
        for k in 0..10 {
            let part = taken_in(r, k) / takings;
            let g = &mut r.groups[k];
            let e = &mut r.econ;
            let share = g.size * RICH[k] / rich_all;
            let earned = e.earned[k];
            let mut income = earned + e.other_income[k];
            let kind = if k == crate::own::WHO[0] { e.own.cash[2] } else { 0.0 };
            for j in 0..2 { if k == crate::own::WHO[j] { income += e.own.cash[j]; } }
            income -= kind;
            let base = earned * (1.0 - hidden) + if matches!(k, 6 | 1 | 3 | 4) { e.other_income[k] * 0.5 * (1.0 - hidden) } else { 0.0 };
            if base > 0.0 && g.size > 0.0 {
                let rel = base / g.size / gdp_pc / 0.75;
                let t = ledger.pay(g.acc, gov, base * tax_rate(rel, lo, mid, hi) * effort * x.reach[2], Flow::IncomeTax);
                let s = ledger.pay(g.acc, gov, earned * (1.0 - hidden) * soc * 0.82 * effort * x.reach[3], Flow::SocialContrib);
                let band = [tax_rate(rel, lo, 0.0, 0.0), tax_rate(rel, 0.0, mid, 0.0), tax_rate(rel, 0.0, 0.0, hi)];
                let whole = band.iter().sum::<f64>().max(1e-12);
                for (a, b) in bands.iter_mut().zip(band) { *a += t * b / whole; }
                dues[k] += s;
                income -= t + s;
            }
            let dep = ledger.balance(g.acc);
            let t = ledger.pay(g.acc, gov, prop * m.gdp * 2.2 / 12.0 * share * effort, Flow::PropertyTax) + ledger.pay(g.acc, gov, y * 0.5 * (fees * g.size / all + rent * share + more * part), Flow::Fee);
            income -= t;
            for (due, flow) in [(&top.wealth, Flow::WealthTax), (&top.incomes, Flow::IncomeTax)] { if due.0 > 0.0 { taken += ledger.pay(g.acc, gov, due.0 * g.size * RICH[k].powf(due.1) / due.2, flow); } }
            if top.leaving > 0.0 { ledger.pay(g.acc, dealer, (top.leaving * g.size * RICH[k].powf(st.tails.wealth.alpha) / top.wealth.2).min(0.2 * dep.max(0.0)), Flow::Other); }
            if heirs > 0.0 { ledger.pay(g.acc, gov, heirs * dep.max(0.0) * 0.022 / 12.0, Flow::WealthTax); }
            let i = ledger.pay(bank, g.acc, dep * deposit_rate, Flow::Interest);
            let b = ledger.pay(gov, g.acc, bond_income * stake[k], Flow::Interest);
            bond_paid += b;
            income += i + b;
            let loss = eaten * (dep + e.bonds[k] - g.debt - e.home.loans[k]);
            let steady = e.steady[k] + loss;
            let goal = target_debt * steady.max(0.0) * 12.0 * if homes { e.home.plain[k] } else { 1.0 };
            let pay = ledger.pay(g.acc, bank, g.debt * m.loan_rate / 12.0 + mortgage[k], Flow::Interest);
            income -= pay;
            let gap = goal - g.debt;
            let gap = gap + 30.0 * pace * g.debt * x.credit;
            if gap > 0.0 { let v = ledger.issue(g.acc, gap / 30.0, Flow::Loan); g.debt += v; *loans += v; x.new_loans += v; } else { let v = ledger.retire(g.acc, (-gap / 30.0).min(g.debt), Flow::Repayment); g.debt -= v; *loans -= v; }
            debt_now += g.debt + e.home.loans[k];
            let income = income - loss;
            if e.steady[k] == 0.0 { e.steady[k] = income; } else { let s = e.steady[k] * (1.0 + pace); e.steady[k] = s + (income - s) * k_smooth; }
            g.income = if g.size > 0.0 { ((e.steady[k] + loss + kind) / g.size / m.cpi * 1000.0).max(0.0) } else { 0.0 };
            g.spending = if g.size > 0.0 { (e.spent[k] + kind) / g.size / m.cpi * 1000.0 } else { 0.0 };
            e.earned[k] = 0.0;
            e.other_income[k] = 0.0;
            e.spent[k] = 0.0;
        }
    }
    x.hh_loans = debt_now;
    x.split("income_tax", &bands);
    x.split("social_contributions", &dues);
    x.top_taken = taken * 12.0 / (st.tails.incomes.personal * m.gdp).max(1e-9);
    if frozen { x.top_taken0 = x.top_taken; }
    x.enter("bond_interest_home", -bond_paid, Flow::Interest);
    x.books.coupon.domestic = bond_paid;
}

pub fn bank_share(st: &Stat, c: &mut Country, before: f64) {
    let heads: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);
    let need = c.policies[st.p.bank_capital].max(0.04) * (c.econ.loans + 0.15 * c.econ.x.bonds.bank);
    let Country { regions, econ, .. } = c;
    let gain = (econ.ledger.balance(econ.bank) - before).max(0.0);
    econ.x.bank_float = gain / 0.15 / need.max(1e-9);
    firms::level(&mut econ.ledger, econ.bank, 1.15 * need + gain / 0.15);
    firms::spread_owners(&mut econ.ledger, regions, &heads, all, econ.bank, gain, Flow::Dividend);
    econ.bank_equity = econ.ledger.balance(econ.bank);
}

pub fn interest(b: &Debt, x: &EconX) -> [f64; 2] {
    let (own, abroad) = (x.bonds.bank + x.bonds.central + x.bonds.domestic, x.cur.fx_debt.clamp(0.0, 1.0));
    let home = own + x.bonds.foreign * (1.0 - abroad);
    [home * coupon(b, x.avg_yield) + x.bonds.foreign * abroad * x.owing.hard, home * (x.avg_yield - coupon(b, x.avg_yield)).max(0.0)]
}

pub fn debt_rate(b: &Debt, x: &EconX) -> f64 { interest(b, x).iter().sum::<f64>() / x.bonds.total().max(1e-9) }

pub fn coupon(b: &Debt, rate: f64) -> f64 { rate.min(b.paid_whole + b.paid_beyond * (rate - b.paid_whole).max(0.0)) }

pub fn saver_rate(policy: f64) -> f64 { ((policy - 0.01) * 0.65).max(0.0) }

pub fn plans(c: &mut Country) {
    for r in c.regions.iter_mut().filter(|r| r.occupied_by.is_some()) { r.econ.plan = [0.0; 10]; }
    planned(c, |_| true);
}

pub fn freed(c: &mut Country) {
    let idle = |r: &Region| r.econ.plan.iter().all(|v| *v == 0.0);
    if c.regions.iter().any(|r| r.occupied_by.is_none() && idle(r)) { planned(c, idle); }
}

fn planned(c: &mut Country, who: impl Fn(&Region) -> bool) {
    let Country { regions, econ, .. } = c;
    let x = &econ.x;
    let mood = (1.0 + 0.06 * (econ.m.consumer_confidence - 0.5)) * (1.0 + pace(x));
    let keep = (-2.0 * (x.expected - saver_rate(econ.m.policy_rate)).clamp(0.0, 1.0)).exp();
    let careful = 1.0 - (0.8 * x.homes.fear).clamp(0.0, 0.05);
    let held = regions.iter().flat_map(|r| &r.groups).map(|g| econ.ledger.balance(g.acc)).sum::<f64>().max(1e-9);
    let sudden = if x.cur.nest > 0.0 { WINDFALL * (1.0 - (x.cur.nest + crate::money::SURGE) * econ.m.gdp / held).max(0.0) } else { 0.0 };
    let heads: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
    for r in regions.iter_mut().filter(|r| r.occupied_by.is_none() && who(r)) {
        let rich: [f64; 10] = std::array::from_fn(|k| crate::housing::feeling(r, k, x) + crate::shares::feeling(r, k, x.stake, heads));
        for k in 0..10 {
            let e = &mut r.econ;
            let steady = e.steady[k].max(0.0);
            let wealth = econ.ledger.balance(r.groups[k].acc);
            let worth = wealth + e.bonds[k];
            if e.nest0[k] == 0.0 { e.nest0[k] = if e.nest[k] > 0.0 { e.nest[k] / keep } else { e.nest[k] }; }
            let want = e.nest0[k] * if e.nest0[k] > 0.0 { keep } else { 1.0 };
            if e.nest[k] > want && steady > 0.0 {
                let melt = ((pace(x) - yearly(x.expected.max(0.0)) / 12.0).max(0.0) * worth.max(0.0) / steady - SLOW * (e.nest[k] - worth / steady)).max(0.0);
                e.nest[k] = (e.nest[k] - melt).max(want);
            } else { e.nest[k] += (want - e.nest[k]) * 0.015; }
            let real = 1.0 - 0.6 * (fisher(econ.m.loan_rate, x.expected) - x.hh_rate).clamp(-0.1, 0.15);
            e.plan[k] = ((steady - SLOW * (e.nest[k] * steady - worth) + sudden * wealth.max(0.0)) * mood * real * careful + rich[k]).clamp(0.02 * wealth.max(0.0), 0.6 * wealth.max(0.0) + steady) / 4.0;
        }
    }
}

pub fn spending(st: &Stat, d: &GameData, c: &mut Country, frozen: bool) {
    let y = if frozen { c.econ.x.gdp0 } else { c.econ.x.plan_gdp };
    let pw = c.policies[st.p.public_wages] / c.econ.x.pw0.max(0.1);
    let ordered = crate::army::ordered(&c.econ.x.army);
    let basket = if ordered { Default::default() } else { crate::army::initial(st, d, c.id, &c.policies) };
    let kept = crate::works::share(st, d, c, &basket, 0.35 + 0.65 * pw);
    let x = &c.econ.x;
    let mut plan = vec![0.0; st.ng];
    let mut keys: std::collections::BTreeMap<&'static str, f64> = Default::default();
    let public = [st.id.education, st.id.healthcare, st.id.public, st.id.research];
    {
        let (p1, k1) = (std::cell::RefCell::new(&mut plan), std::cell::RefCell::new(&mut keys));
        let add = |g: usize, v: f64, key: &'static str| { let v = v * if public.contains(&g) { 0.35 + 0.65 * pw } else { 1.0 } * kept.of(st, &basket, key, g); p1.borrow_mut()[g] += v; *k1.borrow_mut().entry(key).or_default() += v; };
        calib::gov_demand(st, d, &c.policies, &basket, add, add);
    }
    let mut extra = 0.0;
    for m in &c.measures {
        let LawOp::Program { kind, target, budget, .. } = &m.op else { continue };
        let mut goods = 0.0;
        for (g, a) in st.programmes.goods(kind) { plan[d.good(g).i()] += budget * a; goods += a; }
        if let Some(i) = d.find_industry(target) { let g = d.industries[i.i()].outputs[0].0.i(); plan[g] += budget * 0.3; extra += budget * 0.3; }
        extra += budget * goods;
    }
    if extra > 0.0 { keys.insert("programs", extra); }
    let k = y / WEEKS_PER_YEAR * crate::fiscal::paid(x);
    let build: f64 = x.program_goods.iter().sum::<f64>() * 12.0 / y;
    let arms = x.named.arms.min(build);
    if arms > 0.0 { *keys.entry("military").or_default() += arms; }
    if build > arms { keys.insert("projects", build - arms); }
    let (price, x) = (&c.econ.price, &mut c.econ.x);
    if ordered { crate::army::plan(st, &mut x.army, price, x.funding, y / WEEKS_PER_YEAR); } else { crate::army::follow(&mut x.army, st.ng, &basket, |g| if public.contains(&g) { 0.35 + 0.65 * pw } else { 1.0 } * kept.of(st, &basket, "military", g) * k); }
    for g in 0..st.ng { x.gov_plan[g] = plan[g] * k + x.program_goods[g] / 4.0 * crate::fiscal::paid(x) + if ordered { x.army.keep.plan[g] + x.army.build.plan[g] + x.army.rest.plan[g] } else { 0.0 }; }
    x.army.ordered = ordered;
    x.gov_keys = keys.into_iter().map(|(a, b)| (a.to_string(), b)).collect();
}

pub fn recent_gdp(c: &Country) -> f64 { let v = &c.econ.x.gdp_months; let n = v.len(); if n < 3 { c.econ.m.gdp } else { v[n - 3..].iter().sum::<f64>() * 4.0 } }

fn line(f: Flow, gained: bool) -> Option<&'static str> {
    Some(match f {
        Flow::Vat => "vat", Flow::Excise => "excise", Flow::Tariff => "customs", Flow::IncomeTax => "income_tax", Flow::SocialContrib => "social_contributions", Flow::CorporateTax => "corporate_tax",
        Flow::PropertyTax => "property_tax", Flow::WealthTax => "wealth_tax", Flow::CapitalTax => "capital_gains_tax", Flow::BankLevy => "bank_levy", Flow::Royalty => "royalties", Flow::CarbonTax => "carbon_tax",
        Flow::WindfallTax => "windfall_tax", Flow::AuditFines => "audit_fines", Flow::Fee => "fees", Flow::Seizure => "seizures", Flow::Subsidy => "subsidies", Flow::MilitarySpend => "military_extra",
        Flow::Bailout => "bailouts", Flow::GovInvestment => "investments", Flow::Pension | Flow::UnemploymentBenefit | Flow::FamilyBenefit | Flow::SocialAid => "social", Flow::Dividend => "dividends",
        Flow::ForeignAid => if gained { "aid_received" } else { "foreign_aid" }, Flow::Interest => if gained { "loan_income" } else { "bond_interest" }, Flow::AssetSale | Flow::Shares | Flow::CryptoTrade => "shares",
        Flow::Loan | Flow::Repayment | Flow::BondSale | Flow::BondRedemption => return None,
        _ => "one_off",
    })
}

pub fn budget(st: &Stat, c: &mut Country, frozen: bool, out: &mut Out) {
    let Econ { ledger, gov, fx_dealer, bank, central_bank, x, m, loans, .. } = &mut c.econ;
    let (gov, dealer, bank, vault) = (*gov, *fx_dealer, *bank, *central_bank);
    let y = m.gdp / 12.0;
    let other = firms::other_income(st, x, m.gdp);
    let aid = ledger.pay(gov, dealer, c.policies[st.p.spend_foreign_aid] * y * crate::fiscal::paid(x), Flow::ForeignAid);
    out.aid = aid / m.fx;
    if x.union.abs() > 1e-6 {
        let v = if x.union > 0.0 { ledger.pay(dealer, gov, x.union * y, Flow::ForeignAid) } else { -ledger.pay(gov, dealer, -x.union * y, Flow::ForeignAid) };
        x.enter("eu_funds", v, Flow::ForeignAid);
    }
    let price = x.fiscal.procedure.as_ref().map_or([0.0; 2], |p| p.paying);
    for ((v, key), sent) in price.into_iter().zip(["union_fine", "union_held"]).zip(&mut out.union) {
        if v <= 0.0 { continue; }
        let paid = ledger.pay(gov, dealer, v * y, Flow::ForeignAid);
        *sent = paid / m.fx;
        x.enter(key, -paid, Flow::ForeignAid);
        if let Some(p) = &mut x.fiscal.procedure { p.paid += paid; }
    }
    x.enter("foreign_aid", -aid, Flow::ForeignAid);
    ledger.pay(bank, gov, c.policies[st.p.bank_levy] * (*loans + x.bonds.bank) / 12.0, Flow::BankLevy);
    let (r, hard, abroad) = (coupon(&st.debt, x.avg_yield) / 12.0, x.owing.hard / 12.0, x.cur.fx_debt.clamp(0.0, 1.0));
    let roll = (x.avg_yield / 12.0 - r).max(0.0);
    let i_bank = ledger.pay(gov, bank, x.bonds.bank * r, Flow::Interest);
    let i_out = ledger.pay(gov, dealer, x.bonds.foreign * ((1.0 - abroad) * r + abroad * hard), Flow::Interest);
    let i_own = ledger.pay(gov, vault, x.bonds.central * r, Flow::Interest);
    x.enter("bond_interest_home", -i_bank - i_own, Flow::Interest);
    x.enter("bond_interest", -i_out, Flow::Interest);
    let grown = [ledger.issue(bank, x.bonds.bank * roll, Flow::Interest), x.bonds.foreign * (1.0 - abroad) * roll, x.bonds.domestic * roll, x.bonds.central * roll];
    x.books.run.coupons += i_own + if frozen { 0.0 } else { grown[3] };
    x.books.sent = i_out;
    x.books.coupon = Bonds { bank: i_bank + grown[0], central: i_own + grown[3], foreign: i_out + grown[1], domestic: x.books.coupon.domestic + grown[2] };
    x.month_budget.push(("bond_indexation".into(), -grown.iter().sum::<f64>()));
    if !frozen {
        for (v, g) in [&mut x.bonds.bank, &mut x.bonds.foreign, &mut x.bonds.domestic, &mut x.bonds.central].into_iter().zip(grown) { *v += g; }
    }
    crate::books::bank_of_issue(st, &c.regions, &mut c.econ, frozen);
    let Econ { ledger, gov, x, m, .. } = &mut c.econ;
    let gov = *gov;
    let forces = if x.army.ordered { crate::army::paid(&x.army).min(x.final_use[1]) } else { 0.0 };
    if forces > 0.0 { x.enter("military", -forces, Flow::GovPurchase); }
    let bought = x.final_use[1] - forces;
    let plan: f64 = x.gov_keys.iter().map(|k| k.1).sum::<f64>().max(1e-12);
    let keys = std::mem::take(&mut x.gov_keys);
    for (k, v) in &keys { x.enter(k, -bought * v / plan, Flow::GovPurchase); }
    x.gov_keys = keys;
    let (named, moved) = (std::mem::take(&mut x.owing.named), ledger.take_treasury());
    for f in Flow::ALL {
        let v = moved[*f as usize] - named.get(*f as usize).copied().unwrap_or(0.0);
        let Some(key) = line(*f, v > 0.0) else { continue };
        let ore = if *f == Flow::Fee && other[1] > 0.0 { v.clamp(0.0, other[1] * m.gdp / 12.0) } else { 0.0 };
        if ore > 0.0 { x.month_budget.push(("resource_income".into(), ore)); }
        x.month_budget.push((key.into(), v - ore));
    }
    let list = std::mem::take(&mut x.month_budget);
    let first = x.budget.revenue.is_empty();
    let played = x.budget.revenue.iter().chain(&x.budget.spending).map(|i| i.past.len()).max().unwrap_or(0);
    let split = std::mem::take(&mut x.month_parts);
    let (mut rev, mut exp) = (0.0, 0.0);
    for i in x.budget.revenue.iter_mut().chain(x.budget.spending.iter_mut()) { i.month = 0.0; }
    for (key, v) in list {
        if key == "audit_found" || v == 0.0 { continue; }
        let side = if v > 0.0 { rev += v; &mut x.budget.revenue } else { exp -= v; &mut x.budget.spending };
        match side.iter_mut().find(|i| i.key == key) { Some(i) => i.month += v.abs(), None => side.push(BudgetItem { key, month: v.abs(), year: if first || frozen { v.abs() * 12.0 } else { 0.0 }, parts: vec![], past: vec![0.0; played], ..Default::default() }) }
    }
    for i in x.budget.revenue.iter_mut().chain(x.budget.spending.iter_mut()) { let parts = split.iter().find(|p| p.0 == i.key).map(|p| &p.1[..]); i.close(parts, frozen); }
    let year = |v: &[BudgetItem]| v.iter().map(|i| i.year).sum::<f64>();
    (m.revenue, m.spending) = (year(&x.budget.revenue), year(&x.budget.spending));
    m.debt = x.debt(m.fx);
    if !frozen { x.owing.close(m.debt, ledger.balance(gov), exp - rev); }
}

pub fn indexed(b: &Budget) -> BudgetItem { b.spending.iter().find(|i| i.key == "bond_indexation").cloned().unwrap_or(BudgetItem::default()) }

pub fn term(r: &Yields, expected: f64, rate: f64) -> f64 { r.term + (1.0 - r.follows) * (expected - rate + r.usual).clamp(r.reach[0], r.reach[1]) }

pub fn shared(x: &EconX) -> bool { matches!(x.cur.regime, FxRegime::Union | FxRegime::Adopted) }
pub fn lent(r: &Yields, m: &Macro, x: &EconX) -> [f64; 3] {
    let k = if shared(x) { &r.shared } else { &r.own };
    let y = m.gdp.max(1e-6);
    let abroad = x.bonds.foreign + x.owed_abroad() * m.fx;
    [k.abroad * abroad / y + k.home * (x.bonds.bank + x.bonds.domestic) / y, k.deficit * (m.spending - m.revenue) / y, k.growth * m.growth.clamp(-0.1, 0.1)]
}
pub fn risk(st: &Stat, m: &Macro, x: &EconX, trust: f64) -> [f64; 3] {
    let r = &st.yields;
    let burden = burden(&st.debt, m, x);
    [r.burden.weight * (burden - r.burden.from).max(0.0).powf(r.burden.power), r.trust.weight * (r.trust.below - trust).max(0.0), r.default.weight * (f64::from(x.default_months) / r.default.months).min(1.0)]
}
pub fn burden(b: &Debt, m: &Macro, x: &EconX) -> f64 { (m.debt - x.bonds.central) * (debt_rate(b, x) - b.real_part * x.expected.clamp(0.0, x.avg_yield.max(0.0))) / m.revenue.max(1e-6) }

const LAG: f64 = 0.3;
pub fn finance(st: &Stat, c: &mut Country, env: &Env, out: &mut Out) {
    let p = |k: usize| c.policies[k];
    let (indep, capital, guarantee, openness) = (p(st.p.cb_independence), p(st.p.bank_capital), p(st.p.deposit_guarantee), 1.0 - p(st.p.capital_controls));
    let trust = 0.5 * c.politics.stability + 0.5 * c.society.trust;
    let calm = { let [a, b] = [c.politics.stability, c.society.trust].map(|v| (st.yields.trust.below - v).max(0.0)); if a + b > 0.0 { a / (a + b) } else { 0.5 } };
    let regions = &mut c.regions;
    let Econ { ledger, gov, bank, fx_dealer, x, m, loans, bad_loans, bank_equity, .. } = &mut c.econ;
    let (gov, bank, dealer) = (*gov, *bank, *fx_dealer);
    let y = m.gdp.max(1e-6);
    let heads: Vec<f64> = regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);

    let cash = ledger.balance(gov);
    let bills = (m.spending - indexed(&x.budget).year) / 12.0;
    let want = bills * st.debt.cash_target - cash;
    if want > 0.0 {
        let sold = want * x.funding.clamp(0.0, 1.0);
        let part = crate::books::shared_out(&x.bonds, st.debt.buyers);
        let b = ledger.issue(gov, sold * part[0], Flow::BondSale);
        x.bonds.bank += b;
        let f = ledger.pay(dealer, gov, sold * part[1] * (1.0 - x.cur.shy) * x.cur.open0.max(1.0 - st.cash.door * (1.0 - openness)), Flow::BondSale);
        x.bonds.foreign += f;
        let mut h = 0.0;
        let stakes = crate::books::stakes(regions);
        for (r, stake) in regions.iter_mut().zip(&stakes) { for (k, s) in stake.iter().enumerate() { let acc = r.groups[k].acc; let v = ledger.pay(acc, gov, ((sold - b - f) * s).min(ledger.balance(acc) * st.debt.savers_most), Flow::BondSale); r.econ.bonds[k] += v; h += v; } }
        x.bonds.domestic += h;
        let left = want - b - f - h;
        if left > 0.0 { let q = ledger.issue(gov, left, Flow::BondSale); let sane = (sold - b - f - h).clamp(0.0, q); x.bonds.bank += sane; x.bonds.central += q - sane; x.printed += q - sane; }
    } else {
        let extra = -want - bills;
        let total = x.bonds.total();
        if extra > 0.0 && total > 0.0 {
            let v = (extra * 0.5).min(total * 0.05);
            let (bank_has, vault_has) = (x.bonds.bank.max(0.0), x.bonds.central.max(0.0));
            let (a, b) = (v * (bank_has + vault_has) / total, v * x.bonds.foreign / total);
            let r = ledger.retire(gov, a, Flow::BondRedemption);
            let k = bank_has / (bank_has + vault_has).max(1e-9);
            x.bonds.bank -= r * k;
            x.bonds.central -= r * (1.0 - k);
            x.bonds.foreign -= ledger.pay(gov, dealer, b, Flow::BondRedemption);
            let h = v * x.bonds.domestic / total;
            let stakes = crate::books::stakes(regions);
            for (r, stake) in regions.iter_mut().zip(&stakes) { for (k, s) in stake.iter().enumerate() { let v = ledger.pay(gov, r.groups[k].acc, h * s, Flow::BondRedemption); r.econ.bonds[k] -= v; x.bonds.domestic -= v; } }
        }
    }
    if m.debt < 0.02 * y && !regions.is_empty() {
        let idle = ledger.balance(gov) - 2.0 * bills;
        let home = if x.u_base > 0.0 { ((m.unemployment - x.u_base - 0.03) / 0.05).clamp(0.0, 1.0) } else { 0.0 };
        if idle > 0.0 {
            let bought = ledger.pay(gov, dealer, idle * st.debt.fund_build * (1.0 - home), Flow::AssetSale);
            x.owing.run.assets += bought;
            x.settle(-bought, Flow::AssetSale);
            x.fund += bought / m.fx;
            let gift = idle * st.debt.fund_build * home;
            if gift > 0.0 { let mut given = 0.0; for (r, n) in regions.iter().zip(&heads) { if *n <= 0.0 { continue; } let size: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9); for g in &r.groups { given += ledger.pay(gov, g.acc, gift * n / all * g.size / size, Flow::SocialAid); } } x.enter("social", -given, Flow::SocialAid); }
        }
    }
    if x.fund > 0.0 {
        let lack = (st.debt.cash_low * bills - ledger.balance(gov)).max(0.0) / m.fx;
        let back = x.fund * st.debt.fund_return / 12.0 + lack.min(x.fund * st.debt.fund_draw);
        let got = ledger.pay(dealer, gov, back * m.fx, Flow::AssetSale) / m.fx;
        let gain = got.min(x.fund * st.debt.fund_return / 12.0);
        x.settle(got * m.fx, Flow::AssetSale);
        x.month_budget.push(("fund_income".into(), gain * m.fx));
        x.owing.run.assets -= (got - gain) * m.fx;
        x.fund -= got - gain;
    }
    m.debt = x.debt(m.fx);
    let hard = (x.bonds.foreign * x.cur.fx_debt + x.owed_abroad() * m.fx) / m.debt.max(1e-9);
    let prints = hard < 0.15 && !matches!(x.cur.regime, FxRegime::Union | FxRegime::Adopted | FxRegime::Board);
    let rules = &st.yields;
    let burden = burden(&st.debt, m, x);
    let level = lent(rules, m, x);
    let coin = shared(x);
    let mut book = x.lent.unwrap_or(Lent { shared: coin, first: level, since: [0.0; 3] });
    if book.shared != coin { book = Lent { shared: coin, first: std::array::from_fn(|i| level[i] - book.since[i]), since: book.since }; }
    book.since = std::array::from_fn(|i| level[i] - book.first[i]);
    x.lent = Some(book);
    let doubts = risk(st, m, x, trust);
    let risk = doubts.iter().sum::<f64>() + book.since.iter().sum::<f64>();
    if x.risk0 <= 0.0 { x.risk0 = risk + 1e-9; }
    let term = term(rules, x.expected, m.policy_rate);
    let base = (m.bond_yield - m.policy_rate - term).max(0.0);
    if x.spread <= 0.0 { x.spread = base.max(1e-4); x.spread_base = x.spread - risk; }
    x.spread_base += (x.spread_base.max(rules.base_least) - x.spread_base) / rules.base_months;
    let spread = (risk + x.spread_base).clamp(rules.least, rules.most);
    let before = [m.bond_yield, x.spread];
    x.spread += (spread - x.spread) * rules.pace;
    let shift = crate::money::yield_shift(x, y);
    m.bond_yield += ((m.policy_rate + term + x.spread + shift).max(0.002) - m.bond_yield) * LAG;
    crate::why::bond(&mut c.why, before, [m.bond_yield, x.spread], [m.policy_rate, term, shift], x.spread_base, doubts, book.since, [rules.pace, LAG], calm);
    let freer = (openness - x.cheap[1]).max(0.0) + (indep - x.cheap[2]).max(0.0);
    x.cheap[0] += (1.0 - x.cheap[0]) * (freer / 18.0).min(0.1);
    let aid = (0.025 + x.expected.clamp(0.0, 1.0)).min(m.bond_yield);
    let sold = if x.default_months > 0 { 0.0 } else { ((x.funding - 0.55) / 0.45).clamp(0.0, 1.0) };
    x.avg_yield += ((aid + (m.bond_yield - aid) * sold) * x.cheap[0] - x.avg_yield) / st.debt.turnover;
    let dollars = (env.dollar + x.spread).min(m.bond_yield.max(env.dollar));
    x.owing.hard += ((aid.min(dollars) + (dollars - aid.min(dollars)) * sold) * x.cheap[0] - x.owing.hard) / st.debt.turnover;
    let limit = 0.09 + 0.05 * (1.0 - indep);
    let market = (1.0 - (x.spread - limit).max(0.0) * 7.0).clamp(0.55, 1.0);
    x.funding += (if prints { market.max(0.94) } else { market } - x.funding) * 0.3;
    if x.funding > 0.995 { x.funding = 1.0; }
    if x.default_months > 0 { x.default_months -= 1; }
    x.buyout = (x.buyout - 0.02 / 12.0).max(0.0);
    let quiet = x.default_months == 0 || x.default_months < 100 && burden > 1.2;
    if quiet && prints && x.cur.qe_left == 0 && (burden > 0.42 && market < 0.8 || burden > 0.7) {
        x.alarm += 1.0;
        if x.alarm > 5.0 {
            x.alarm = 0.0;
            x.cur.qe = 0.08;
            x.cur.qe_left = 12;
            x.cur.yields = 36;
            x.cur.credibility *= 0.85;
            x.cur.jolt += 0.1;
            x.expected += 0.03;
            m.business_confidence *= 0.9;
            out.notes.push(Note { key: "cause.debt_monetised".into(), own: true, event: Some(Event::new("debt_monetised", 60.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "debt" => (m.debt / y * 100.0).round() as i64, "burden" => (burden * 100.0).round() as i64})), ..Default::default() });
        }
    } else if quiet && !prints && (burden > 0.42 && x.funding < 0.8 || burden > 0.7) {
        x.alarm += 1.0;
        if x.alarm > 5.0 {
            x.alarm = 0.0;
            x.default_months = 120;
            let cut = (1.0 - 0.22 / burden).clamp(0.3, 0.85);
            x.avg_yield = x.avg_yield.min(0.03 + x.expected.clamp(0.0, 1.0));
            x.owing.hard = x.owing.hard.min(st.debt.restructured);
            let hit = ledger.retire(bank, x.bonds.bank * cut, Flow::Repayment);
            x.books.run.unpaid -= x.bonds.bank * cut - hit;
            x.books.run.relief -= x.bonds.central * cut;
            let lost = m.debt * cut;
            let before = m.debt;
            let owed = [m.debt / y, hard, burden, m.inflation].map(|v| (v * 100.0).round() as i64);
            for b in [&mut x.bonds.bank, &mut x.bonds.central, &mut x.bonds.foreign, &mut x.bonds.domestic] { *b *= 1.0 - cut; }
            crate::credit::restructure(x, cut);
            m.debt = x.debt(m.fx);
            x.owing.run.relief += before - m.debt;
            x.panic = (x.panic + 0.4).min(1.0);
            m.business_confidence *= 0.6;
            x.inflows.clear();
            out.notes.push(Note { key: "cause.default".into(), own: true, event: Some(Event::new("default", 70.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "cut" => (cut * 100.0).round() as i64, "loss" => lost.round(), "debt" => owed[0], "foreign" => owed[1], "burden" => owed[2], "inflation" => owed[3]})), impacts: vec![(EntityRef::Group(c.id, 3), -0.3, 0.0), (EntityRef::Group(c.id, 8), -0.35, 0.0), (EntityRef::Group(c.id, 6), -0.3, 0.0)], ..Default::default() });
        }
    } else { x.alarm = (x.alarm - 0.5).max(0.0); }

    let saved: f64 = regions.iter().flat_map(|r| r.groups.iter()).map(|g| ledger.balance(g.acc)).sum();
    let assets = *loans + 0.15 * x.bonds.bank;
    let need = (capital.max(0.04) * assets).max(1e-6);
    x.weak_bank = if ledger.balance(bank) < 0.05 * need { x.weak_bank + 1 } else { 0 };
    if x.weak_bank >= WEAK {
        x.weak_bank = 0;
        let gap = 0.9 * need - ledger.balance(bank);
        let mut lost = 0.0;
        for r in regions.iter_mut() { for g in &r.groups { let v = ledger.balance(g.acc).max(0.0) / saved.max(1e-9) * gap * (1.0 - guarantee) * 0.6; lost += ledger.pay(g.acc, bank, v.min(ledger.balance(g.acc).max(0.0) * 0.25), Flow::Bailout); } }
        let own = ledger.issue(bank, (gap - lost).max(0.0), Flow::BondSale);
        x.owing.run.assumed += own;
        if x.funding > 0.8 { x.bonds.bank += own; } else { x.bonds.central += own; x.printed += own; }
        m.debt = x.debt(m.fx);
        let args = args! {"country" => EntityRef::Country(c.id), "amount" => own.round(), "lost" => lost.round()};
        out.notes.push(Note { key: "cause.bad_loans".into(), event: Some(Event::new("bank_resolution", 58.0).country(c.id).args(args)), impacts: vec![(EntityRef::Group(c.id, 3), -0.15 - 0.6 * (1.0 - guarantee), -lost * 0.2), (EntityRef::Group(c.id, 6), -0.2 - 0.5 * (1.0 - guarantee), -lost * 0.3), (EntityRef::Group(c.id, 0), -0.15, -lost * 0.1)], ..Default::default() });
    }
    let equity = ledger.balance(bank);
    let health = equity / need;
    if health > 1.15 && equity > 0.0 {
        let v = (equity - 1.15 * need) * 0.15;
        firms::spread_owners(ledger, regions, &heads, all, bank, v, Flow::Dividend);
    }
    if health < 0.95 && x.panic < 0.3 {
        let raise = (0.95 - health.max(0.0)) * need * 0.04;
        let own = &st.own_to[Sec::Service as usize];
        for (r, n) in regions.iter().zip(&heads) { for (g, k) in r.groups.iter().zip(own) { let v = (raise * k * n / all).min(0.01 * ledger.balance(g.acc).max(0.0)); if v > 0.0 { ledger.pay(g.acc, bank, v, Flow::Shares); } } }
    }
    let fear = ((0.55 - health).max(0.0) * 0.5 + 0.25 * (0.3 - trust).max(0.0) + 0.6 * (m.inflation - 1.2 * x.expected - 0.3).clamp(0.0, 1.0) + 1.2 * (-x.rumour).max(0.0)) * (1.0 - 0.5 * x.rumour.max(0.0)) * (1.2 - guarantee) * (1.0 - 0.5 * p(st.p.reserve_requirement)) * if x.cur.freeze > 0 { 0.3 } else { 1.0 };
    x.panic += (fear.min(1.0) - x.panic) * 0.2;
    let locked = (p(st.p.reserve_requirement) - 0.02).max(0.0) + 0.1 * p(st.p.digital_currency);
    let backing = if crate::money::fixed(x.cur.regime) && x.cur.cover > 0.0 { (0.4 + x.cur.cover).clamp(0.5, 1.0) } else { 1.0 };
    let want = backing * (health.max(0.0) / 1.15).min(1.0) * (1.0 - 0.6 * x.panic) * (1.0 - 0.5 * locked);
    x.credit += (want.clamp(0.25, 1.0) - x.credit) * 0.15;
    if health < 0.1 && x.quiet_ok("bank_crisis", env.date) {
        x.quiet.push(("bank_crisis".into(), env.date.plus(24)));
        out.notes.push(Note { key: "cause.bad_loans".into(), event: Some(Event::new("bank_crisis", 60.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "loss" => (*bad_loans).round()})), impacts: vec![(EntityRef::Industry(c.id, IndustryId(st.id.i_finance as u16)), -0.5, equity.min(0.0))], ..Default::default() });
    } else if x.panic > 0.45 && x.quiet_ok("bank_run", env.date) {
        x.quiet.push(("bank_run".into(), env.date.plus(12)));
        out.notes.push(Note { key: "cause.bank_fear".into(), event: Some(Event::new("bank_run", 55.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id)})), ..Default::default() });
    }
    *bank_equity = equity;
    *bad_loans *= 0.97;
    x.trust_bank += ((1.0 - x.panic) - x.trust_bank) * 0.1;
    m.loan_rate += ((m.policy_rate + 0.02 + 0.6 * (x.spread_base + x.risk0) + 0.35 * (x.spread - x.spread_base - x.risk0) + 0.05 * (1.0 - x.credit).max(0.0) + 0.6 * shift + locked * (0.01 + 0.6 * m.policy_rate.max(0.0))).max(0.004) - m.loan_rate) * 0.3;
}

pub const WEAK: i32 = 4;
pub fn score(st: &Stat, c: &Country) -> f64 {
    let p = |k: usize| c.policies[k];
    let (anti, regulation, cyber, engineering) = (c.honesty(), p(st.p.business_regulation), p(st.p.cyber_defense), p(st.p.engineering_focus));
    let research = p(st.p.spend_research) + p(st.p.subsidy_hightech) * 0.5;
    let open = p(st.p.foreign_ownership);
    let nr = c.regions.len().max(1) as f64;
    let mean = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>() / nr;
    let (digital, transport, power) = (mean(&|r| r.econ.digital), mean(&|r| r.econ.transport), mean(&|r| r.econ.power));
    let (edu, health, stab) = (c.society.education, c.society.health, c.politics.stability);
    0.3 * edu + 0.1 * health + 0.2 * stab + 0.12 * anti + 0.12 * (1.0 - regulation) + 0.12 * digital + 0.08 * transport.min(1.5) + 0.06 * power.min(1.5) + 4.0 * research + 0.03 * cyber + 0.05 * open + 0.03 * engineering
}

pub fn wages_and_growth(st: &Stat, d: &GameData, c: &mut Country, env: &Env, out: &mut Out) {
    let score = score(st, c);
    let base = crate::growth::potential(st, d, c, env);
    crate::own::wait(c);
    let draw = crate::own::draw(d, c);
    crate::growth::adopt(c);
    crate::growth::deplete(&mut c.econ.x);
    let p = |k: usize| c.policies[k];
    let (indep, target, union, protect) = (p(st.p.cb_independence), p(st.p.inflation_target), p(st.p.union_rights), p(st.p.labor_protection));
    let research = p(st.p.spend_research) + p(st.p.subsidy_hightech) * 0.5;
    let stable = c.politics.stability;
    let skill: Vec<f64> = d.industries.iter().map(|i| c.tech.effect(&format!("industry.{}", i.id))).collect();
    let path = crate::money::aim(st, c);
    let played = c.played();
    let rules = ni_core::bargain::Bargain::of(d);
    let clout = rules.clout(c, union);
    let x = &mut c.econ.x;
    if x.pull0 <= 0.0 { x.pull0 = 1.0 + clout; }
    let due = 1.0 + rules.premium * (1.0 + clout - x.pull0);
    let m = &mut c.econ.m;
    if x.score0 <= 0.0 { x.score0 = score; }
    let formula = base + 0.05 * (score - x.score0);
    if x.tfp_index <= 0.0 {
        x.tfp_index = 1.0;
        let slump = (0.5 * formula - x.growth_gap).max(0.0);
        x.chase.rebound = (4.0 * (1.0 + 2.5 * x.chase.under) * slump).min(0.3);
        x.growth_gap -= formula;
        if slump > 0.0 && m.unemployment > 0.07 { x.u_natural = m.unemployment - (m.unemployment - 0.055) * (slump / 0.04).min(1.0); }
    }
    let heal = if x.growth_gap < 0.0 { 24.0 + 156.0 * (1.0 - 1.4 * stable).clamp(0.0, 1.0) } else { 36.0 + 60.0 * x.chase.gap.min(1.0) };
    x.growth_gap -= x.growth_gap / heal + (x.growth_gap - x.growth_gap.clamp(-0.03, 0.035)) / 9.0;
    let spring = x.chase.rebound * (stable / 0.45).clamp(0.0, 1.0) / 36.0;
    x.chase.rebound -= spring;
    x.tfp_trend = (formula + x.growth_gap + 12.0 * spring).clamp(-0.03, 0.12);
    let idle = if x.u_base > 0.0 { (m.unemployment - x.u_base.max(0.05) + x.own.idle[0] - 0.03).clamp(0.0, 0.3) } else { 0.0 };
    let free = x.tfp_trend;
    if x.tfp_trend > 0.0 { x.tfp_trend *= 1.0 - 3.0 * idle; }
    let part = x.chase.due;
    let (taught, calm) = (0.05 * 0.3 * c.society.education, 0.05 * 0.2 * stable);
    c.why.levels("productivity", [("why.tfp.distance", part[0]), ("why.tfp.investment", part[1]), ("why.tfp.trade", part[2]), ("why.tfp.education", part[3] + taught), ("why.tfp.stability", part[4] + calm), ("why.tfp.quality", 0.05 * score - taught - calm), ("why.tfp.recovery", x.growth_gap + 12.0 * spring), ("why.tfp.idle", x.tfp_trend - free)]);
    x.tfp_index *= 1.0 + x.tfp_trend / 12.0;
    let rule = crate::supply::hours(d);
    let hours = rule.made(p(st.p.working_week), x.hours0);
    let saving = x.tfp_trend * (1.0 - draw);
    x.own.drawn += x.tfp_trend * draw / 12.0;
    let k = 1.0 + saving / 12.0;
    let step = x.tfp_index * (-x.own.drawn).exp() * hours * c.society.folk.taught_output(d);
    for q in &mut c.econ.plants { q.tfp *= k; let to = step * skill[q.industry.i()]; q.tfp += (to - q.tfp) * rule.pace; }
    for i in 0..st.ni {
        if x.outlook.is_empty() { break; }
        let skilled = d.industries[i].skills[2];
        let learn = 0.012 * (score / env.world_score - 1.0) * (0.3 + 2.0 * skilled) + 0.004 * ((x.output[i] / x.output0[i].max(1e-9)).ln()).clamp(-1.0, 1.0) + 0.02 * research * skilled;
        x.knowhow[i] = (x.knowhow[i] * (1.0 + learn / 12.0)).clamp(0.3, 4.0);
    }

    let u = m.unemployment;
    x.u_base = if x.u_base <= 0.0 { x.u_natural.max(0.02) } else { crate::supply::heal(d, x.u_base) };
    x.u_natural += ((0.35 * u + 0.65 * x.u_base).clamp(0.02, 0.5) - x.u_natural) / 60.0;
    let short = (x.u_natural - u - crate::own::slack(x)).clamp(-0.45, 0.05);
    let slack = if short < -0.06 { -0.06 + 0.5 * (short + 0.06) } else { short } * (1.0 + 2.0 * x.expected.clamp(0.0, 1.0));
    let prod = saving;
    let (craft, crew) = c.econ.plants.iter().fold((0.0, 0.0), |a, q| (a.0 + q.workers * skill[q.industry.i()], a.1 + q.workers));
    let craft = if crew > 0.0 { craft / crew } else { 1.0 };
    let real = x.wage.iter().sum::<f64>() / 3.0 / (m.cpi * x.tfp_index * (-x.own.drawn).exp() * craft);
    x.part_wage = real;
    let catch = (0.10 + 0.12 * union + if real > due { 0.14 * (1.0 - union) } else { 0.1 }) * (due - real).clamp(-2.0, 0.3) * (1.0 + 4.0 * x.expected.clamp(0.0, 5.0));
    let heat = slack * (0.5 + 0.2 * union) * if slack < 0.0 { 0.7 - 0.25 * protect } else { 1.8 } + (x.vacancies - 0.002).clamp(0.0, 0.03) * 0.8;
    let labor: f64 = c.econ.plants.iter().map(|p| p.workers).sum::<f64>().max(1e-9);
    let mut use_ = [0.0; 3];
    for q in &c.econ.plants { for k in 0..3 { use_[k] += q.workers * d.industries[q.industry.i()].skills[k] / labor; } }
    let sup = { let mut a = [0.0; 3]; for r in &c.regions { for b in r.pop.ages.iter().skip(4).take(9) { for k in 0..3 { a[k] += b[k]; } } } let t: f64 = a.iter().sum::<f64>().max(1e-9); a.map(|v| (v / t).max(0.01)) };
    let ratio = [0, 1, 2].map(|k| use_[k] / sup[k]);
    if x.skill0[0] <= 0.0 { x.skill0 = ratio; }
    let avg = x.wage.iter().sum::<f64>() / 3.0;
    let give = 0.18 + (2.5 * (u + crate::own::slack(x) - x.u_natural - 0.04)).clamp(0.0, 0.3);
    let mut grown = [[0.0; 6]; 3];
    for k in 0..3 {
        let scarce = (ratio[k] / x.skill0[k].max(1e-6)).clamp(0.3, 3.0).powf(0.7);
        let goal = scarce;
        let relative = 0.1 * (goal - x.wage[k] / avg).clamp(-0.3, 0.3);
        let dear = yearly(x.expected.max(if x.cur.pact > 0 { 0.4 } else { 0.9 } * m.inflation.min(5.0) - 0.07));
        let g = dear + prod + catch + heat + relative;
        let whole = g;
        let g = if g < 0.0 { g * give } else { g };
        let step = (g / 12.0).clamp(-0.02, 0.4);
        grown[k] = [dear / 12.0, prod / 12.0, catch / 12.0, heat / 12.0, relative / 12.0, step - whole / 12.0];
        x.wage[k] = (x.wage[k] * step.exp()).max(1e-6);
    }
    crate::why::raise(&mut c.why, &use_, &x.wage, grown);
    let target = target.max(path);
    x.cur.pact = (x.cur.pact - 1).max(0);
    if !played && m.inflation > 0.35 && x.expected > 0.25 && x.fiscal.now < 0.08 && x.quiet_ok("stabilisation", env.date) {
        x.cur.pact = 24;
        x.quiet.push(("stabilisation".into(), env.date.plus(48)));
        out.notes.push(Note { key: "cause.stabilisation".into(), own: true, event: Some(Event::new("stabilisation", 58.0).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "rate" => (m.inflation * 100.0).round(), "target" => (target * 1000.0).round() / 10.0})), ..Default::default() });
    }
    let tied = match x.cur.regime { FxRegime::Board | FxRegime::Adopted | FxRegime::Union => 0.75, FxRegime::Peg => 0.55, _ => 0.0 };
    let anchor = if m.inflation < target { 0.9 } else if x.cur.pact > 0 { 0.7 + 0.2 * indep } else { (indep * 0.6 + 0.1).max(tied) };
    let fresh = fresh(x, m.inflation);
    let near = near(x);
    let seen = 0.5 * (m.inflation + core(x, m.inflation)) * (1.0 - near) + fresh.clamp(-0.1, 10.0) * near;
    let seen = if seen < 0.0 { 0.35 * seen } else { seen };
    let goal = anchor * target + (1.0 - anchor) * seen;
    let mix = goal * 0.75 + 0.25 * seen;
    x.expected += (mix - x.expected) * (0.06 + 0.25 * (seen - x.expected).abs().min(1.0) + 0.4 * x.expected.clamp(0.0, 0.5));
    x.expected = x.expected.clamp(-0.03, 5.0);
    let leap = match x.cpi_months[..] { [.., a, b] if a > 0.0 => b / a - 1.0, _ => 0.0 };
    let kind = if leap >= st.cash.leap { "hyperinflation" } else { "inflation_crisis" };
    if (leap >= st.cash.leap || m.inflation > st.cash.dear) && x.quiet_ok(kind, env.date) {
        for k in ["inflation_crisis", kind] { if x.quiet_ok(k, env.date) { x.quiet.push((k.into(), env.date.plus(24))); } }
        let key = if x.printed > 0.0 { "cause.money_printing" } else { "cause.price_spiral" };
        out.notes.push(Note { key: key.into(), own: x.printed > 0.0, event: Some(Event::new(kind, if leap >= st.cash.leap { 75.0 } else { 60.0 }).country(c.id).args(args! {"country" => EntityRef::Country(c.id), "rate" => (if leap >= st.cash.leap { leap } else { m.inflation } * 100.0).round()})), ..Default::default() });
    }
    x.printed *= 0.95;
}

pub fn infrastructure(st: &Stat, d: &GameData, c: &mut Country, frozen: bool) {
    let rules = upkeep_rules(d);
    let p = |k: usize| c.policies[k];
    let taken = c.econ.x.named.taken;
    let (infra, housing) = (p(st.p.spend_infrastructure) - taken[0] + crate::programmes::roads(st, c), p(st.p.spend_housing) - taken[3] + crate::programmes::budget(c, "housing"));
    let real = crate::fiscal::paid(&c.econ.x) / (c.econ.price[st.id.construction] / c.econ.m.cpi).clamp(0.5, 2.0) * c.econ.x.fill[st.id.construction];
    if frozen { c.econ.x.infra0 = [infra, housing]; }
    let base = (c.econ.x.infra0[0], c.econ.x.infra0[1]);
    let grow = (infra * real / base.0.max(0.004) - 1.0).clamp(-1.0, 2.5);
    let build = c.econ.x.output[st.id.i_real_estate] / c.econ.x.output0[st.id.i_real_estate].max(1e-9);
    for r in &mut c.regions {
        let e = &mut r.econ;
        if !frozen {
            e.digital += (0.985 - e.digital).max(0.0) * (0.05 + 0.03 * grow.max(0.0)) / 12.0;
            e.housing += (0.4 * (build.clamp(0.3, 3.0).powf(0.5) - 1.0).clamp(-0.4, 0.5) + 4.0 * (housing - base.1) * real - 0.12 * e.home.strain.clamp(-0.5, 1.0) - 0.3 * (e.housing - 1.0)) / 24.0;
            e.housing = e.housing.clamp(0.3, 1.6);
        }
        let q = e.quality;
        let soft = |v: f64, v0: f64, k: f64| (v / v0.max(0.05)).clamp(0.3, 2.0).powf(k);
        e.eff = if r.occupied_by.is_some() { 0.0 } else { (1.0 - 0.8 * r.damage) / (1.0 - 0.8 * e.damage0) * soft(e.transport, q[0], 0.15) * soft(e.power, q[1], 0.1) * soft(e.digital, q[2], 0.06) * (1.0 - 0.12 * r.unrest.max(0.0).powi(2)) * (1.0 - e.cut) };
    }
    let n = c.regions.len().max(1) as f64;
    let u = &c.econ.x.upkeep;
    let dear: Vec<f64> = c.regions.iter().map(|r| if u.ready { hauled(&r.econ.assets, rules) / u.haul0.max(0.1) } else { 1.0 }).collect();
    let reach = n / c.regions.iter().zip(&dear).map(|(r, k)| r.econ.transport / r.econ.quality[0].max(0.05) * k).sum::<f64>().max(1e-6);
    c.econ.x.logistics = reach.clamp(0.6, 2.5).powf(0.5) * dear.iter().sum::<f64>() / n * c.econ.x.logistics0;
}

pub fn stats(st: &Stat, c: &mut Country, frozen: bool) {
    let free: Vec<bool> = c.regions.iter().map(|r| r.occupied_by.is_none()).collect();
    let mut emp = vec![0.0; c.regions.len()];
    for p in &c.econ.plants { emp[p.region as usize] += p.workers; }
    let hired: f64 = emp.iter().sum::<f64>().max(1e-9);
    for (e, r) in emp.iter_mut().zip(&c.regions) { *e += r.econ.own.people[0] + r.econ.own.people[1] + r.econ.works; }
    let bill: f64 = c.regions.iter().map(|r| r.econ.earned.iter().sum::<f64>()).sum();
    let Country { regions, econ, explain, .. } = c;
    let Econ { x, m, ledger, .. } = econ;
    let total: f64 = emp.iter().sum::<f64>().max(1e-9);
    for (r, e) in regions.iter_mut().zip(&emp) { r.econ.employed = *e; r.econ.unemployment = if r.econ.labor > 0.0 { (1.0 - e / r.econ.labor).clamp(0.0, 0.95) } else { 0.0 }; }
    let u = (1.0 - total / x.labor_force.max(1e-9)).clamp(0.0, 0.95);
    if !frozen { explain.add("unemployment", if u > m.unemployment { "why.layoffs" } else { "why.hiring" }, u - m.unemployment, None); m.unemployment = u; }
    if frozen { for r in regions.iter_mut() { r.econ.idle0 = (r.econ.labor - r.econ.employed).max(0.0); } }
    x.month_wages = bill / hired;
    m.wage = x.month_wages * 1000.0;
    let nominal = x.va_month.iter().sum::<f64>() + x.product_tax;
    let real = x.real_month;
    if frozen { return; }
    let last = x.gdp_months.last().copied().unwrap_or(nominal);
    let past = x.gdp_real_months.last().copied().unwrap_or(real * x.value);
    let nominal = nominal.max(0.6 * bill).max(0.3 * last);
    x.gdp_months.push(nominal);
    x.gdp_real_months.push((real * x.value).max(0.5 * past));
    x.cpi_months.push(x.cpi_now);
    x.core_months.push(x.core_now);
    if x.core_months.len() > 13 { x.core_months.remove(0); }
    for v in [&mut x.gdp_months, &mut x.gdp_real_months, &mut x.cpi_months] { if v.len() > 25 { v.remove(0); } }
    let sum = |v: &[f64], back: usize| -> f64 { let n = v.len(); v[n.saturating_sub(back + 12)..n - back].iter().sum() };
    m.gdp = sum(&x.gdp_months, 0);
    m.gdp_real = sum(&x.gdp_real_months, 0);
    x.real_years.push(m.gdp_real);
    if x.real_years.len() > 25 { x.real_years.remove(0); }
    m.growth = m.gdp_real / sum(&x.gdp_real_months, 12).max(1e-9) - 1.0;
    const SECTORS: [&str; 6] = ["why.farming", "why.mining", "why.industry", "why.energy", "why.construction", "why.services"];
    if let Some(prev) = x.va_year.last() { for k in 0..6 { explain.add("gdp", SECTORS[k], (x.va_month[k] - prev[k]) / last.max(1e-9), None); } }
    x.va_year.push(x.va_month);
    if x.va_year.len() > 12 { x.va_year.remove(0); }
    x.final_year.push(x.final_use);
    if x.final_year.len() > 12 { x.final_year.remove(0); }
    m.cpi = x.cpi_now;
    let n = x.cpi_months.len();
    m.inflation = m.cpi / x.cpi_months[n.saturating_sub(13)].max(1e-9) - 1.0;
    m.imports += x.month_imports - m.imports / 12.0;
    m.exports += x.month_exports - m.exports / 12.0;
    m.shadow_share = (x.shadow.undeclared / 0.9 + x.own.year[1] / m.gdp.max(1e-9) + x.shadow.value_added * 12.0 / m.gdp.max(1e-9) * 0.5).clamp(0.0, 0.9);
    let gas = &x.fill;
    m.energy_security = ((gas[st.id.electricity] + gas[st.id.gas] + gas[st.id.motor]) / 3.0 * (1.0 - 0.5 * (x.mu[st.id.gas] * 0.4 + x.mu[st.id.crude] * 0.4 + x.mu[st.id.coal] * 0.2))).clamp(0.0, 1.0);
    let inc = incomes(regions.iter().zip(&free).filter(|v| *v.1).map(|v| v.0), x, ledger, m.cpi);
    let (n, s): (f64, f64) = inc.iter().fold((0.0, 0.0), |a, v| (a.0 + v.1, a.1 + v.0 * v.1));
    if n > 0.0 && s > 0.0 { let (mut cum, mut area) = (0.0, 0.0); for (i, k) in &inc { let next = cum + i * k / s; area += (cum + next) * 0.5 * k / n; cum = next; } let g = 1.0 - 2.0 * area; if !x.gini_known { x.index0 = if g > 0.0 { m.gini / g } else { 1.0 }; x.gini_known = !frozen; } let s = (x.top_taken - x.top_taken0).clamp(-0.05, 0.1); m.gini = ((g * x.index0 - s) / (1.0 - s)).clamp(0.15, 0.75); }
}

pub fn incomes<'a>(regions: impl Iterator<Item = &'a Region>, x: &EconX, ledger: &Ledger, cpi: f64) -> Vec<(f64, f64)> {
    let mut inc: Vec<(f64, f64)> = regions.flat_map(|r| r.groups.iter().enumerate().map(move |(k, g)| (g.income + crate::housing::fortune(r, k, x, ledger.balance(g.acc)) / g.size.max(1e-9) / cpi * 1000.0 * 0.04 / 12.0, g.size))).filter(|v| v.1 > 0.0).collect();
    inc.sort_by(|a, b| a.0.total_cmp(&b.0));
    inc
}

pub fn explain(st: &Stat, d: &GameData, c: &mut Country, price_before: &[f64]) {
    let Country { econ, explain, policies, .. } = c;
    let x = &econ.x;
    let rules_vat = policies[st.p.vat];
    let mut parts = [0.0; 5];
    let mut total = 0.0;
    for g in 0..st.ng { total += x.cpi_base[g] * (x.gamma[g] + x.beta[g]); }
    for g in 0..st.ng {
        let w = x.cpi_base[g] * (x.gamma[g] + x.beta[g]) / total.max(1e-9);
        if w <= 0.0 { continue; }
        let dp = (econ.price[g] / price_before[g].max(1e-9)).ln() * w;
        let k = if st.energy[g] { 0 } else if st.food[g] { 1 } else if x.mu[g] > 0.4 { 2 } else if d.industries[st.makers[g][0].0].labor > 0.3 { 3 } else { 4 };
        parts[k] += dp;
    }
    for (k, v) in ["why.energy_prices", "why.food_prices", "why.import_prices", "why.wages", "why.other_prices"].into_iter().zip(parts) { explain.add("inflation", k, v, None); }
    let old = x.policy_prev.get(st.p.vat).copied().unwrap_or(rules_vat);
    if (rules_vat - old).abs() > 1e-6 { explain.add("inflation", "why.vat", (rules_vat - old) * 0.7, x.policy_cause[st.p.vat]); }
    for i in x.budget.spending.iter() { explain.add("debt", &format!("budget.{}", i.key), i.month / econ.m.gdp.max(1e-9), None); }
    for i in x.budget.revenue.iter() { explain.add("debt", &format!("budget.{}", i.key), -i.month / econ.m.gdp.max(1e-9), None); }
}

pub fn reset(st: &Stat, c: &mut Country) {
    let x = &mut c.econ.x;
    x.va_month = [0.0; 6];
    x.real_month = 0.0;
    x.product_tax = 0.0;
    x.final_use = [0.0; 5];
    x.month_imports = 0.0;
    x.month_exports = 0.0;
    x.new_loans = 0.0;
    x.sales_ref = x.ind_pnl.iter().map(|p| p.revenue / c.econ.m.cpi).collect();
    for i in 0..st.ni { let v = x.ind_pnl[i]; if x.ind_avg[i].revenue <= 0.0 { x.ind_avg[i] = v; } else { x.ind_avg[i].blend(&v, 1.0 / 12.0); } x.ind_pnl[i] = Pnl::default(); }
    for f in &mut c.firms { f.pnl = Pnl::default(); }
    x.shadow.revenue = 0.0;
    x.shadow.value_added = 0.0;
    x.shadow.seized = 0.0;
}

pub trait Quiet { fn quiet_ok(&self, key: &str, now: Date) -> bool; }
impl Quiet for EconX { fn quiet_ok(&self, key: &str, now: Date) -> bool { !self.quiet.iter().any(|q| q.0 == key && q.1 > now) } }

pub fn core(x: &EconX, yearly: f64) -> f64 { let v = &x.core_months; let n = v.len(); if n < 7 || v[0] <= 0.0 || yearly > 0.4 { return yearly; } let k = 12.0 / (n - 1) as f64; (0.5 * yearly + 0.5 * ((v[n - 1] / v[0]).max(1e-9).powf(k) - 1.0)).clamp(yearly - 0.15, yearly + 0.04) }
pub fn fresh(x: &EconX, yearly: f64) -> f64 { let v = &x.cpi_months; if v.len() > 3 { (v[v.len() - 1] / v[v.len() - 4].max(1e-12)).powi(4) - 1.0 } else { yearly } }
