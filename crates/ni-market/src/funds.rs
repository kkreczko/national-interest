use crate::{rules::Rules, belief, exchange};
use ni_core::{ledger::Ledger, model::market::*, prelude::*};
use ni_economy::{shares, stat::Stat};


pub fn heads(c: &Country) -> (Vec<f64>, f64) {
    let v: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all = v.iter().sum::<f64>().max(1e-9);
    (v, all)
}

pub fn call(rule: &Rules, l: &mut Ledger, regions: &[Region], heads: &[f64], all: f64, to: Acc, want: f64) -> f64 {
    let mut got = 0.0;
    for (r, h) in regions.iter().zip(heads) {
        if *h <= 0.0 { continue; }
        for (k, s) in shares::OWNERS { let a = r.groups[k].acc; let v = (want * h / all * s).min(rule.funds.call_most * l.balance(a).max(0.0)); got += l.pay(a, to, v, Flow::AssetSale); }
    }
    got
}
pub fn give(l: &mut Ledger, regions: &[Region], heads: &[f64], all: f64, from: Acc, v: f64) -> f64 {
    let mut sum = 0.0;
    for (r, h) in regions.iter().zip(heads) { if *h > 0.0 { for (k, s) in shares::OWNERS { sum += l.pay(from, r.groups[k].acc, v * h / all * s, Flow::AssetSale); } } }
    sum
}

pub fn month(rule: &Rules, st: &Stat, c: &mut Country) {
    let (h, all) = heads(c);
    let open = (1.0 - c.policies[st.p.capital_controls]).clamp(0.0, 1.0);
    let risk = (c.econ.x.spread - c.econ.x.spread_base.max(0.0)).clamp(0.0, rule.funds.risk_most);
    let Country { regions, econ, market, .. } = c;
    let Econ { ledger, bank, gov, m, x, .. } = econ;
    let (bank, gov) = (*bank, *gov);
    let Floor { list, books, world, mind, month, lent, aid, lost, .. } = market;
    let rate = m.loan_rate + rule.funds.broker;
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
            if v > 0.0 { if aid.bank { let q = ledger.retire(acc, v, Flow::Other); x.printed -= q; x.books.shares -= q; } else { let q = ledger.pay(acc, gov, v, Flow::AssetSale); x.enter("shares", q, Flow::AssetSale); } }
            else if cash < 0.0 { if aid.bank { let q = ledger.issue(acc, -cash, Flow::Other); x.printed += q; x.books.shares += q; } else { let q = ledger.pay(gov, acc, -cash, Flow::AssetSale); x.enter("shares", -q, Flow::AssetSale); } }
            continue;
        }
        let keep = if k == 0 { 0.0 } else { rule.funds.cash * wealth[k] };
        let step = if k == 0 { 1.0 } else { rule.funds.cash_pace };
        let v = (cash - keep) * step;
        if v > 0.0 { give(ledger, regions, &h, all, acc, v); } else { call(rule, ledger, regions, &h, all, acc, -v); }
        let short = (-ledger.balance(acc) / wealth[k].max(1e-9)).clamp(0.0, rule.funds.short_most);
        let aim = rule.funds.chase[k] * (year / rule.funds.chase_unit).tanh() - rule.funds.short_tilt * short;
        b.tilt += (aim - b.tilt) * rule.funds.tilt_pace;
    }
    if let Some(acc) = world.acc {
        let v = ledger.balance(acc);
        if v > 0.0 { give(ledger, regions, &h, all, acc, rule.funds.world_pace * v); } else { call(rule, ledger, regions, &h, all, acc, -rule.funds.world_pace * v); }
    }
    mind.shut = st.cash.door * (1.0 - open);
    mind.pull = (1.0 - x.cur.shy + (open / x.cheap[1].max(rule.funds.open_least) - 1.0).clamp(0.0, rule.funds.open_more)).ln() - rule.funds.risk * risk;
    margin(rule, ledger, &mut books[Holder::Hedge.i()], list, mind, regions, &h, all, bank, month, lost);
    let debt: f64 = books.iter().filter_map(|b| b.acc).map(|a| (-ledger.balance(a)).max(0.0)).sum();
    *lent = debt;
    let homes: f64 = wealth[..Holder::Sovereign.i()].iter().sum();
    let pace = ni_economy::state::pace(x);
    if mind.stake <= 0.0 { mind.stake = homes; }
    mind.stake = mind.stake * (1.0 + pace) + (homes - mind.stake) / rule.funds.stake_months;
    let most = rule.funds.most * m.gdp / 12.0;
    x.stake = most * (rule.funds.feel / 12.0 * (homes - mind.stake) / most.max(1e-9)).tanh();
}

#[allow(clippy::too_many_arguments)]
fn margin(rule: &Rules, ledger: &mut Ledger, b: &mut Book, list: &mut [Listing], mind: &Mind, regions: &[Region], h: &[f64], all: f64, bank: Acc, month: &mut Counts, lost: &mut f64) {
    let k = Holder::Hedge.i();
    let Some(acc) = b.acc else { return };
    let cash = ledger.balance(acc);
    let (mut net, mut gross, mut total) = (0.0, 0.0, 0.0);
    for l in list.iter() { net += l.own[k] * l.last; gross += l.own[k].abs() * l.last; total += l.last; }
    let equity = net + cash;
    b.wealth = equity;
    b.reach = 0.0;
    if total <= 0.0 { return; }
    if equity <= rule.funds.ruin[0] * total {
        if equity < 0.0 { let v = ledger.pay(bank, acc, -equity, Flow::Bailout); month.calls += 1.0; *lost += v; }
        call(rule, ledger, regions, h, all, acc, rule.funds.ruin[1] * total);
        b.reach = if gross > 0.0 { rule.funds.ruin_sale } else { 0.0 };
        for l in list.iter_mut() { l.base[k] = l.base[k].max(rule.funds.ruin[2]); }
        return;
    }
    let calm = 1.0 / exchange::attention(rule, mind.quick, belief::usual_var(rule, mind));
    let limit = (rule.funds.lever * calm).clamp(rule.funds.lever_range[0], rule.funds.lever_range[1]);
    let owed = equity / gross.max(1e-9);
    if gross > 0.0 && owed < rule.funds.keep { b.reach = -(1.0 - gross.recip() * equity / (rule.funds.keep * rule.funds.keep_spare)).clamp(0.0, rule.funds.forced_most); month.calls += 1.0; }
    let aim = limit * equity;
    let base: f64 = list.iter().map(|l| l.base[k] * l.last).sum();
    let s = (aim / base.max(1e-9)).clamp(rule.funds.base_step[0], rule.funds.base_step[1]).powf(rule.funds.base_step[2]);
    let even = rule.funds.base_even[0] * aim / total;
    for l in list.iter_mut() { l.base[k] = l.base[k] * s * rule.funds.base_even[1] + even; }
    if equity > rule.funds.hedge_rich[0] * total { let v = rule.funds.hedge_rich[1] * (equity - rule.funds.hedge_rich[0] * total); give(ledger, regions, h, all, acc, v.min(cash.max(0.0) + rule.funds.hedge_rich[1] * equity)); }
}

pub fn gains(rule: &Rules, st: &Stat, c: &mut Country) {
    let rate = c.market.code.gains * c.econ.x.tax_effort * rule.funds.gains_part;
    let Country { econ, market, .. } = c;
    let Econ { ledger, gov, x, .. } = econ;
    let _ = st;
    let turn = (market.month.traded / market.cap.max(1e-9)).clamp(0.0, rule.funds.turn_most);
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
    if sum > 0.0 { x.enter("capital_gains_tax", sum, Flow::CapitalTax); market.month.tax += sum; }
}

pub fn minds(rule: &Rules, c: &mut Country) {
    let real = belief::real_yield(rule, c);
    let (growth, panic, calm) = (c.econ.m.growth, c.econ.x.panic, c.politics.stability);
    let m = &mut c.market.mind;
    m.real += (real - m.real) * rule.funds.real_pace;
    m.usual += (real - m.usual) / rule.funds.usual_months;
    m.growth += (growth.clamp(rule.funds.growth_range[0], rule.funds.growth_range[1]) - m.growth) / rule.funds.usual_months;
    let surprise = rule.funds.surprise[0] * (growth - m.real_gdp).clamp(rule.funds.surprise[1], rule.funds.surprise[2]) / 12.0;
    m.real_gdp += (growth - m.real_gdp) / rule.funds.outlook_months;
    let worry = rule.funds.worry[0] * (panic - m.seen[0]) + rule.funds.worry[1] * (calm - m.seen[1]);
    m.seen[0] = panic;
    m.seen[1] = calm;
    m.news += surprise + worry;
}
