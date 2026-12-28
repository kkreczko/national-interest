use crate::{belief, exchange};
use ni_core::{ledger::Ledger, model::market::*, prelude::*};
use ni_economy::{shares, stat::Stat};

const CHASE: [f64; BOOKS] = [0.12, 0.14, 0.04, -0.04, -0.03, 0.0, 0.0];
const LEVER: f64 = 1.7;
const KEEP: f64 = 0.27;
pub const FEEL: f64 = 0.035;
const MOST: f64 = 0.025;

pub fn heads(c: &Country) -> (Vec<f64>, f64) {
    let v: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all = v.iter().sum::<f64>().max(1e-9);
    (v, all)
}

pub fn call(l: &mut Ledger, regions: &[Region], heads: &[f64], all: f64, to: Acc, want: f64) -> f64 {
    let mut got = 0.0;
    for (r, h) in regions.iter().zip(heads) {
        if *h <= 0.0 { continue; }
        for (k, s) in shares::OWNERS { let a = r.groups[k].acc; let v = (want * h / all * s).min(0.12 * l.balance(a).max(0.0)); got += l.pay(a, to, v, Flow::AssetSale); }
    }
    got
}
pub fn give(l: &mut Ledger, regions: &[Region], heads: &[f64], all: f64, from: Acc, v: f64) -> f64 {
    let mut sum = 0.0;
    for (r, h) in regions.iter().zip(heads) { if *h > 0.0 { for (k, s) in shares::OWNERS { sum += l.pay(from, r.groups[k].acc, v * h / all * s, Flow::AssetSale); } } }
    sum
}

pub fn month(st: &Stat, c: &mut Country) {
    let (h, all) = heads(c);
    let open = (1.0 - c.policies[st.p.capital_controls]).clamp(0.0, 1.0);
    let risk = (c.econ.x.spread - c.econ.x.spread_base.max(0.0)).clamp(0.0, 0.3);
    let Country { regions, econ, market, .. } = c;
    let Econ { ledger, bank, gov, m, x, .. } = econ;
    let (bank, gov) = (*bank, *gov);
    let Floor { list, books, world, mind, month, lent, aid, lost, .. } = market;
    let rate = m.loan_rate + 0.015;
    let year = mind.year;
    let mut wealth = [0.0; BOOKS];
    for l in list.iter() { for (v, o) in wealth.iter_mut().zip(&l.own) { *v += o * l.last; } }
    for (k, b) in books.iter_mut().enumerate() {
        let Some(acc) = b.acc else { continue };
        let cash = ledger.balance(acc);
        if cash < 0.0 { ledger.pay(acc, bank, -cash * rate / 12.0, Flow::Interest); } else { ledger.pay(bank, acc, cash * ni_economy::state::saver_rate(m.policy_rate) / 12.0, Flow::Interest); }
        let cash = ledger.balance(acc);
        b.wealth = wealth[k] + cash;
        if k == Holder::Hedge.i() { continue; }
        if k == Holder::Sovereign.i() {
            let due: f64 = if aid.left > 0 && aid.monthly > 0.0 { list.iter().map(|l| (l.base[k] - l.own[k]).max(0.0) * l.last).sum() } else { 0.0 };
            let v = cash - due;
            if v > 0.0 { if aid.bank { let q = ledger.retire(acc, v, Flow::Other); x.printed -= q; } else { let q = ledger.pay(acc, gov, v, Flow::AssetSale); x.month_budget.push(("shares".into(), q)); } }
            else if cash < 0.0 { if aid.bank { x.printed += ledger.issue(acc, -cash, Flow::Other); } else { let q = ledger.pay(gov, acc, -cash, Flow::AssetSale); x.month_budget.push(("shares".into(), -q)); } }
            continue;
        }
        let keep = if k == 0 { 0.0 } else { 0.02 * wealth[k] };
        let step = if k == 0 { 1.0 } else { 0.25 };
        let v = (cash - keep) * step;
        if v > 0.0 { give(ledger, regions, &h, all, acc, v); } else { call(ledger, regions, &h, all, acc, -v); }
        let short = (-ledger.balance(acc) / wealth[k].max(1e-9)).clamp(0.0, 0.3);
        let aim = CHASE[k] * (year / 0.2).tanh() - 1.5 * short;
        b.tilt += (aim - b.tilt) * 0.15;
    }
    if let Some(acc) = world.acc {
        let v = ledger.balance(acc);
        if v > 0.0 { give(ledger, regions, &h, all, acc, 0.5 * v); } else { call(ledger, regions, &h, all, acc, -0.5 * v); }
    }
    mind.shut = st.cash.door * (1.0 - open);
    mind.pull = (1.0 - x.cur.shy + (open / x.cheap[1].max(0.05) - 1.0).clamp(0.0, 0.5)).ln() - 3.0 * risk;
    margin(ledger, &mut books[Holder::Hedge.i()], list, mind, regions, &h, all, bank, month, lost);
    let debt: f64 = books.iter().filter_map(|b| b.acc).map(|a| (-ledger.balance(a)).max(0.0)).sum();
    *lent = debt;
    let homes: f64 = wealth[..Holder::Sovereign.i()].iter().sum();
    let pace = ni_economy::state::pace(x);
    if mind.stake <= 0.0 { mind.stake = homes; }
    mind.stake = mind.stake * (1.0 + pace) + (homes - mind.stake) / 36.0;
    let most = MOST * m.gdp / 12.0;
    x.stake = most * (FEEL / 12.0 * (homes - mind.stake) / most.max(1e-9)).tanh();
}

#[allow(clippy::too_many_arguments)]
fn margin(ledger: &mut Ledger, b: &mut Book, list: &mut [Listing], mind: &Mind, regions: &[Region], h: &[f64], all: f64, bank: Acc, month: &mut Counts, lost: &mut f64) {
    let k = Holder::Hedge.i();
    let Some(acc) = b.acc else { return };
    let cash = ledger.balance(acc);
    let (mut net, mut gross, mut total) = (0.0, 0.0, 0.0);
    for l in list.iter() { net += l.own[k] * l.last; gross += l.own[k].abs() * l.last; total += l.last; }
    let equity = net + cash;
    b.wealth = equity;
    b.reach = 0.0;
    if total <= 0.0 { return; }
    if equity <= 0.002 * total {
        if equity < 0.0 { let v = ledger.pay(bank, acc, -equity, Flow::Bailout); month.calls += 1.0; *lost += v; }
        call(ledger, regions, h, all, acc, 0.004 * total);
        b.reach = if gross > 0.0 { -0.5 } else { 0.0 };
        for l in list.iter_mut() { l.base[k] = l.base[k].max(0.004); }
        return;
    }
    let calm = 1.0 / exchange::attention(mind.quick, belief::usual_var(mind));
    let limit = (LEVER * calm).clamp(0.6, 2.4);
    let owed = equity / gross.max(1e-9);
    if gross > 0.0 && owed < KEEP { b.reach = -(1.0 - gross.recip() * equity / (KEEP * 1.4)).clamp(0.0, 0.8); month.calls += 1.0; }
    let aim = limit * equity;
    let base: f64 = list.iter().map(|l| l.base[k] * l.last).sum();
    let s = (aim / base.max(1e-9)).clamp(0.5, 1.6).powf(0.3);
    let even = 0.02 * aim / total;
    for l in list.iter_mut() { l.base[k] = l.base[k] * s * 0.98 + even; }
    if equity > 0.09 * total { let v = 0.1 * (equity - 0.09 * total); give(ledger, regions, h, all, acc, v.min(cash.max(0.0) + 0.1 * equity)); }
}

pub fn gains(st: &Stat, c: &mut Country) {
    let rate = c.market.code.gains * c.econ.x.tax_effort * 0.8;
    let Country { econ, market, .. } = c;
    let Econ { ledger, gov, x, .. } = econ;
    let _ = st;
    let turn = (market.month.traded / market.cap.max(1e-9)).clamp(0.0, 0.3);
    let mut sum = 0.0;
    for k in [Holder::Retail, Holder::Active, Holder::Hedge] {
        let now: f64 = market.list.iter().map(|l| l.own[k.i()].max(0.0) * l.last).sum();
        let b = &mut market.books[k.i()];
        let Some(acc) = b.acc else { continue };
        if b.paid <= 0.0 { b.paid = now; continue; }
        let done = turn * (now - b.paid);
        b.paid += done;
        if done > 0.0 && rate > 0.0 { sum += ledger.pay(acc, *gov, done * rate, Flow::CapitalTax); }
    }
    if sum > 0.0 { x.month_budget.push(("capital_gains_tax".into(), sum)); market.month.tax += sum; }
}

pub fn minds(c: &mut Country) {
    let real = belief::real_yield(c);
    let (growth, panic, calm) = (c.econ.m.growth, c.econ.x.panic, c.politics.stability);
    let m = &mut c.market.mind;
    m.real += (real - m.real) * 0.5;
    m.usual += (real - m.usual) / 120.0;
    m.growth += (growth.clamp(-0.1, 0.12) - m.growth) / 120.0;
    let surprise = 2.0 * (growth - m.real_gdp).clamp(-0.12, 0.08) / 12.0;
    m.real_gdp += (growth - m.real_gdp) / 36.0;
    let worry = -0.25 * (panic - m.seen[0]) + 0.3 * (calm - m.seen[1]);
    m.seen[0] = panic;
    m.seen[1] = calm;
    m.news += surprise + worry;
}
