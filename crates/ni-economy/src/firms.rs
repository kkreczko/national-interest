use crate::{init::uref, stat::*};
use ni_core::{ledger::Ledger, prelude::*};

const EQUITY: f64 = 0.03;
const MARGIN: f64 = 0.06;
pub const WISH: [&str; 12] = ["why.invest.usual", "why.invest.demand", "why.invest.margins", "why.invest.crime", "why.invest.rates", "why.invest.confidence", "why.invest.rules", "why.invest.hands", "why.invest.inflation", "why.invest.shares", "why.invest.stability", "why.invest.laws"];
pub const HOLD_WEEKS: f64 = 7.0;
pub const STAGED: f64 = 12.0;

pub struct Env { pub date: Date, pub world_price: f64, pub world_infl: f64, pub world_real: f64, pub world_score: f64, pub frontier: f64, pub edge: f64, pub dollar: f64 }

#[derive(Default)]
pub struct Out { pub remit: Vec<(Remit, f64)>, pub notes: Vec<Note>, pub aid: f64, pub union: [f64; 2], pub date: Date, pub origins: Vec<CountryId>, pub paces: Vec<(usize, f64)>, pub stakes: Vec<f64> }
#[derive(Clone, Copy)]
pub enum Remit { Firm(FirmId), Sale(FirmId), Country(CountryId), People(CountryId) }
#[derive(Default)]
pub struct Note { pub cause: Option<CauseId>, pub key: String, pub args: Args, pub event: Option<Event>, pub impacts: Vec<(EntityRef, f64, f64)>, pub own: bool, pub mind: Option<u32> }

fn own(cash: f64, running: f64) -> f64 { (cash - 0.9 * running).max(0.0) * 0.8 }
fn room(f: &Firm, value: f64, credit: f64) -> f64 { let earn = (f.pnl_avg.profit() + f.pnl_avg.interest).max(0.0) * 12.0; ((earn * 4.0 + value * 0.15 - f.debt).max(0.0) * 0.1 + f.debt / 96.0) * credit }
pub fn plan(st: &Stat, d: &GameData, c: &Country, f: &Firm) -> (f64, f64) {
    let (x, avg) = (&c.econ.x, &f.pnl_avg);
    let (mut wish, mut value) = (0.0, 0.0);
    for p in c.econ.plants.iter().filter(|p| p.owner == Some(f.id)) {
        let i = p.industry.i();
        let cost = unit_cost(st, d, x, &c.econ.price, i);
        wish += p.building / if st.lag[i] > STAGED { st.lag[i] / 2.0 } else { st.lag[i] } * cost;
        value += p.capacity * cost;
    }
    (wish, own(c.econ.ledger.balance(f.acc), (avg.inputs + avg.energy + avg.wages) / 4.0 * HOLD_WEEKS) + room(f, value, x.credit))
}

pub fn digging(st: &Stat, x: &EconX, gdp: f64) -> f64 { x.ind_avg.iter().enumerate().filter(|(i, _)| st.sec[*i] == Sec::Mining).map(|(_, p)| p.revenue).sum::<f64>() * 12.0 / gdp.max(1e-9) }

pub fn other_income(st: &Stat, x: &EconX, gdp: f64) -> [f64; 3] {
    let more = (x.other_rev - 0.04).max(0.0);
    if x.ore < 0.08 { return [x.other_rev - more, 0.0, more]; }
    [x.other_rev - more, more * (digging(st, x, gdp) / x.ore).clamp(0.0, 4.0), 0.0]
}

pub struct Rates { pub corp: f64, pub audit_large: f64, pub audit_small: f64, pub royalty: f64, pub windfall: f64, pub capital: f64, pub effort: f64 }

pub fn unit_cost(st: &Stat, d: &GameData, x: &EconX, price: &[f64], i: usize) -> f64 {
    let mut p = 0.0;
    st.invest(i, |g, a| p += a * price[g]);
    d.industries[i].capital * WEEKS_PER_YEAR * x.cap_scale * uref(st, i) * p / if st.id.power.contains(&i) { crate::growth::boost(st, x, i) } else { 1.0 }
}

pub fn level(l: &mut Ledger, acc: Acc, to: f64) {
    let gap = to - l.balance(acc);
    if gap > 0.0 { l.issue(acc, gap, Flow::Other); } else { l.retire(acc, -gap, Flow::Other); }
}

pub fn standing(add: f64, lag: f64, long: bool, grow: f64) -> (f64, f64) {
    let stage = if long { lag / 2.0 } else { lag };
    let longer = 1.0 + grow * stage;
    (add * (stage - 1.0) / longer, if long { add * stage * (1.0 + grow) / (longer * longer) } else { 0.0 })
}

pub fn run(st: &Stat, d: &GameData, c: &mut Country, out: &mut Out, frozen: bool, rng: &mut Rng) {
    let p = |k: usize| c.policies[k];
    let effort = c.econ.x.tax_effort;
    let t = Rates { corp: p(st.p.corporate_tax), audit_large: p(st.p.audit_large), audit_small: p(st.p.audit_small), royalty: p(st.p.resource_royalty), windfall: p(st.p.windfall_tax), capital: p(st.p.capital_gains_tax), effort };
    let (regulation, green, nuclear_ok) = (p(st.p.business_regulation), p(st.p.environment_regulation), p(st.p.nuclear_power) > 0.5);
    let subs = [("agri", p(st.p.subsidy_farming)), ("heavy", p(st.p.subsidy_industry)), ("high", p(st.p.subsidy_hightech)), ("green", p(st.p.subsidy_renewables))];
    let calm = 0.82 + 0.18 * c.politics.stability;
    let law = crate::laws::read(st, d, c, out.date);
    let toll = crate::theft::Toll::new(d, c, frozen);
    let id = c.id;
    let regions_free: Vec<bool> = c.regions.iter().map(|r| r.occupied_by.is_none()).collect();
    let honest_tax = c.bureaus.honest(TAX);
    let Country { regions, firms, econ, market, why, .. } = c;
    let Econ { ledger, gov, bank, fx_dealer, plants, price, x, m, loans, bad_loans, .. } = econ;
    let (gov, bank, dealer) = (*gov, *bank, *fx_dealer);
    let Some(capex) = x.capex else { return };
    let (nf, nr) = (firms.len(), regions.len());
    let cost: Vec<f64> = (0..st.ni).map(|i| unit_cost(st, d, x, price, i)).collect();

    let class = |i: usize| -> Option<usize> { if st.sec[i] == Sec::Agr { Some(0) } else if i == st.id.power[3] { Some(3) } else { match d.industries[i].sector.as_str() { "heavy" | "light" | "mining" => Some(1), "high" => Some(2), _ if d.industries[i].id == "software_ind" => Some(2), _ => None } } };
    let mut base = [0.0; 4];
    for p in plants.iter() { if let Some(k) = class(p.industry.i()) { base[k] += p.capacity * p.utilization; } }
    if !frozen { for (i, v) in x.ind_pnl.iter().enumerate() { x.outlook[i] += ((v.revenue / m.cpi - x.sales_ref.get(i).copied().unwrap_or(0.0)) / v.revenue.max(1e-9) * m.cpi - x.outlook[i]) * 0.1; } }
    for p in plants.iter() {
        let i = p.industry.i();
        let Some(k) = class(i) else { continue };
        let v = subs[k].1 * m.gdp / 12.0 * crate::fiscal::paid(x) * p.capacity * p.utilization / base[k].max(1e-12);
        if v <= 0.0 { continue; }
        let Some(acc) = (match p.owner { Some(f) => Some(firms[f.idx()].acc), None => regions[p.region as usize].econ.small_acc }) else { continue };
        let v = ledger.pay(gov, acc, v, Flow::Subsidy);
        match p.owner { Some(f) => firms[f.idx()].pnl.subsidy += v, None => { let e = &mut regions[p.region as usize].econ; e.small_pnl.subsidy += v; e.small_by[st.sec[i] as usize] += v; } }
        x.ind_pnl[i].subsidy += v;
    }

    let rr = crate::state::fisher(m.loan_rate, x.expected);
    if !frozen { x.real_slow += (rr - x.real_rate0 - x.real_slow) / 36.0; }
    let mut run = vec![(0.0, 0.0); st.ni];
    for p in plants.iter().filter(|p| regions_free[p.region as usize]) { let v = &mut run[p.industry.i()]; v.0 += p.capacity * p.utilization; v.1 += p.capacity; }
    for (i, (made, all)) in run.into_iter().enumerate() { let now = if all > 0.0 && !frozen { made / all / x.run0[i] } else { 1.0 }; x.busy[i] += (now - x.busy[i]) * 0.12; if all > 0.0 && !frozen { x.run0[i] = (x.run0[i] + (made / all - x.run0[i]) / 120.0).clamp(0.15, 1.0); } }
    let drive = 0.08 * (m.business_confidence - 0.5) - 0.03 * (regulation - 0.45);
    if frozen { x.drive0 = drive; x.calm0 = calm; x.rate_gap = (x.growth_gap + x.crowd).clamp(0.0, 0.11); x.force1 = x.labor_force; } else {
        if x.force1 > 0.0 { x.crowd += (((x.labor_force / x.force1).max(0.5).ln() * 12.0).clamp(-0.05, 0.05) - x.crowd) / 24.0; }
        x.force1 = x.labor_force;
        x.rate_gap += ((x.tfp_trend + x.crowd).max(0.0) - x.rate_gap) / 24.0;
    }
    let pace = if frozen { 0.0 } else { crate::state::pace(x) };
    let ahead = 1.0 + 3.0 * pace;
    let grow = crate::state::pace(x).max(0.0);
    let after = (1.0 - t.corp * 0.8) / (1.0 - x.policy_ref_corporate * 0.8);
    if !frozen { let (p, q) = x.ind_pnl.iter().enumerate().fold((0.0, 0.0), |a, (i, v)| (a.0 + v.revenue.max(0.0) * (x.busy[i] - 1.0), a.1 + v.revenue.max(0.0))); if q > 0.0 { x.idle += (p / q - x.idle) / 36.0; } }
    let idle = x.idle;
    let hands = if frozen || x.u_base <= 0.0 { 0.0 } else { (0.25 * (m.unemployment - x.u_base + x.own.idle[0] - 0.02).clamp(0.0, 0.2) + 0.08 * (0.97 - x.part_wage).clamp(0.0, 0.4)) * (1.0 + idle / 0.04).clamp(0.0, 1.0) };
    let robbed: Vec<f64> = { let mut sum = vec![[0.0, 1e-12]; st.ni]; for p in plants.iter().filter(|p| regions_free[p.region as usize]) { let s = &mut sum[p.industry.i()]; s[0] += p.capacity * toll.at(p.region as usize); s[1] += p.capacity; } sum.iter().map(|s| s[0] / s[1]).collect() };
    let usual = d.countries[id.i()].ind("inflation").clamp(0.07, 0.6) + 0.05;
    let fog = if frozen { 0.0 } else { 0.15 * (m.inflation - usual).clamp(0.0, 0.6) };
    let mut reasons = vec![[0.0; WISH.len()]; st.ni];
    let rate: Vec<f64> = (0..st.ni).map(|i| {
        let trend = x.rate_gap;
        if frozen { return st.dep[i] + trend; }
        let margin = ((x.margin[i] * after - x.margin0[i]) / x.margin0[i].max(0.06)).clamp(-1.5, 1.5);
        let util = if i == st.id.i_real_estate && x.capped.get(st.id.housing) == Some(&true) { (x.busy[i] - 1.0).min(0.0) } else { x.busy[i] - 1.0 };
        let usual = st.dep[i] + trend;
        let dear = (rr - x.real_rate0).clamp(-0.05, 0.1);
        let dear = if dear < 0.0 { dear * (1.0 + idle / 0.04).clamp(0.0, 1.0) } else { dear };
        let lost = -MARGIN * robbed[i] / x.margin0[i].max(0.06);
        let shares = EQUITY * x.equity.get(i).copied().unwrap_or(0.0).clamp(-1.0, 0.7);
        let push = 0.125 * util + MARGIN * margin - 0.2 * dear + 0.2 * x.outlook[i].clamp(-0.2, 0.2) + drive - x.drive0 + hands - fog + shares + lost;
        let mut r = usual * (push / usual.max(0.01)).clamp(-3.0, 1.2).exp();
        if i == st.id.power[2] && !nuclear_ok { r = 0.0; }
        if i == st.id.power[0] { r -= 0.05 * green; }
        if i == st.id.power[3] { r += 0.02 * green + 1.5 * subs[3].1; }
        r *= 1.0 - 0.5 * law.staff - 0.25 * law.heirs - 0.25 * law.wary;
        let staff = 1.0 - 0.5 * law.staff - 0.25 * law.heirs - 0.25 * law.wary;
        let plain = usual * (push / usual.max(0.01)).clamp(-3.0, 1.2).exp() * staff * calm / x.calm0;
        let logs = [0.125 * util + 0.2 * x.outlook[i].clamp(-0.2, 0.2), MARGIN * margin, lost, -0.2 * dear, 0.08 * (m.business_confidence - 0.5) - x.drive0, -0.03 * (regulation - 0.45), hands, -fog, shares].map(|v| v / usual.max(0.01));
        let steady = (calm / x.calm0).ln();
        let whole = logs.iter().sum::<f64>() + steady + staff.max(1e-6).ln();
        let scale = if whole.abs() > 1e-9 { (plain - usual) / whole } else { usual };
        let why = &mut reasons[i];
        why[0] = usual;
        for (w, v) in why[1..].iter_mut().zip(logs) { *w = v * scale; }
        why[10] = steady * scale;
        why[11] = staff.max(1e-6).ln() * scale;
        r *= calm / x.calm0 * crate::growth::boost(st, x, i).powi(if st.id.power.contains(&i) { 3 } else { 0 });
        let r = r.clamp(0.0, 0.3);
        reasons[i][11] += r - plain;
        r
    }).collect();
    let harm: Vec<f64> = (0..st.ni).map(|i| if frozen { 0.0 } else { MARGIN / x.margin0[i].max(0.06) / (st.dep[i] + x.rate_gap).max(0.01) }).collect();
    let near = |r: u16, i: usize| (-harm[i] * (toll.at(r as usize) - robbed[i])).clamp(-1.0, 1.0).exp();

    let lure = |regions: &[Region], r: u16, i: usize| if frozen || i != st.id.i_real_estate { 1.0 } else { let h = &regions[r as usize].econ.home; (if h.count > 0.0 { h.pull } else { 1.0 }) * (1.0 - law.shell) };
    let mut firm_value = vec![0.0; nf];
    let mut small_value = vec![0.0; nr];
    let mut want_firm = vec![0.0; nf];
    let mut work = vec![0.0; nf];
    let sales: Vec<f64> = (0..st.ni).map(|i| d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * price[g.i()]).sum::<f64>() * x.run0[i]).collect();
    let mut want_small = vec![0.0; nr];
    let mut sites: Vec<Vec<(usize, f64)>> = vec![vec![]; nf];
    let (mut wished, mut worth) = ([0.0; WISH.len()], 0.0);
    for p in plants.iter() {
        let i = p.industry.i();
        if st.sec[i] == Sec::Illegal || !regions_free[p.region as usize] { continue; }
        let k = p.capacity * cost[i];
        let v = (k * rate[i] * lure(regions, p.region, i) * near(p.region, i) + p.broken * cost[i]) / 12.0 * ahead;
        for (w, v) in wished.iter_mut().zip(reasons[i]) { *w += k * v; }
        worth += k;
        if let Some(f) = p.owner { sites[f.idx()].push((p.region as usize, p.capacity * regions[p.region as usize].econ.eff * sales[i])); }
        match p.owner { Some(f) => { firm_value[f.idx()] += k; want_firm[f.idx()] += v; work[f.idx()] += p.capacity * regions[p.region as usize].econ.eff * sales[i]; } None => { small_value[p.region as usize] += k; want_small[p.region as usize] += v; } }
    }
    if !frozen && worth > 0.0 {
        x.wish = wished.iter().sum::<f64>() / worth;
        why.levels("investment", WISH.iter().zip(wished).map(|(k, v)| (*k, v / worth)));
    }
    x.lever.resize(nf, 0.25);
    let credit = x.credit;
    let leverage = (1.0 - 1.5 * (rr - x.real_rate0).clamp(-0.05, 0.15)).max(0.4);
    let refill = |goal: f64, debt: f64, paid: f64| (paid.min(debt / 96.0) + grow * debt + 0.05 * (goal * leverage - debt)).max(0.0) * credit;
    let fee = {
        let turnover: f64 = regions.iter().zip(&regions_free).filter(|v| *v.1).map(|(r, _)| r.econ.small_avg.revenue).chain(firms.iter().filter(|f| !f.bankrupt).map(|f| f.pnl_avg.revenue)).sum();
        other_income(st, x, m.gdp).iter().sum::<f64>() * m.gdp / 12.0 * 0.5 / turnover.max(1e-9)
    };
    let mut share_firm = vec![0.0; nf];
    for (f, k) in &out.paces { want_firm[*f] *= k; }
    let mut share_small = vec![0.0; nr];
    let mut bad = 0.0;
    let mut owners_pay: Vec<(usize, f64, f64)> = vec![];
    let dep = |v: f64| v * 0.055 / 12.0;
    let (mut profits, mut found) = (0.0, 0.0);
    let (mut tolls, mut sold_all) = ([0.0; 2], 0.0);

    for f in 0..nf {
        let fi = &mut firms[f];
        if fi.bankrupt { continue; }
        let i = fi.industry.i();
        let special = d.industries[i].sector == "public";
        let paid = ledger.pay(fi.acc, bank, fi.debt * m.loan_rate / 12.0, Flow::Interest);
        fi.pnl.interest = paid;
        fi.pnl.tax += ledger.pay(fi.acc, gov, fee * fi.pnl_avg.revenue, Flow::Fee) + law.push[i] * fi.pnl_avg.revenue;
        if !special && !frozen {
            let all = work[f].max(1e-12);
            let sold: Vec<(usize, f64)> = sites[f].iter().map(|(r, w)| (*r, fi.pnl.revenue * w / all)).collect();
            let got = toll.charge(ledger, regions, x.crime, fi.acc, &sold);
            fi.pnl.crime = got[0] + got[1];
            x.ind_pnl[i].crime += fi.pnl.crime;
            for (t, v) in tolls.iter_mut().zip(got) { *t += v; }
            sold_all += fi.pnl.revenue;
        }
        let gross = fi.pnl.profit();
        let running = (fi.pnl.inputs + fi.pnl.energy + fi.pnl.wages) / 4.0 * HOLD_WEEKS;
        if !special {
            let rent = if st.sec[i] == Sec::Mining && t.royalty > 0.0 { (gross - firm_value[f] * (0.055 + 0.07) / 12.0).max(0.0) } else { 0.0 };
            let royalty = ledger.pay(fi.acc, gov, rent * (t.royalty * t.effort * x.reach[5]).min(0.92), Flow::Royalty);
            fi.pnl.tax += royalty;
            let taxable = (gross - royalty - dep(firm_value[f])).max(0.0);
            let hide = taxable * fi.tax_evasion;
            fi.hidden = (fi.hidden + hide) * (1.0 - 1.0 / 36.0);
            let tax = ledger.pay(fi.acc, gov, (taxable - hide) * t.corp * t.effort * x.reach[4], Flow::CorporateTax);
            fi.pnl.tax += tax;
            if t.windfall > 0.0 { let usual = fi.pnl_avg.profit().max(dep(firm_value[f])) * 1.3; let v = ledger.pay(fi.acc, gov, (gross - usual).max(0.0) * t.windfall * t.effort, Flow::WindfallTax); fi.pnl.tax += v; }
            let burden = fi.pnl.revenue * 0.004 * t.audit_large.powi(2);
            let caught = fi.hidden * t.audit_large * 0.05;
            let fine = ledger.pay(fi.acc, gov, burden + caught * (t.corp + 0.12), Flow::AuditFines);
            fi.pnl.audit = fine;
            fi.hidden -= caught;
            found += caught;
            if !frozen && caught * t.corp > 0.0004 * m.gdp / 12.0 && rng.chance(0.02) {
                out.notes.push(Note { cause: x.policy_cause[st.p.audit_large], key: "cause.audit".into(), event: Some(Event::new("tax_fraud", 30.0).country(id).entity(EntityRef::Firm(fi.id)).args(args! {"firm" => EntityRef::Firm(fi.id), "amount" => (caught * (t.corp + 0.12)).round()})), impacts: vec![(EntityRef::Firm(fi.id), -0.25, -fine)], ..Default::default() });
            }
            if !frozen { let aim = (0.35 * (1.0 - honest_tax) * (1.2 - t.audit_large) * (0.6 + 1.6 * t.corp)).clamp(0.0, 0.6); fi.tax_evasion += (aim - fi.tax_evasion) * 0.03; }
        }
        let net = fi.pnl.profit();
        profits += net;
        x.ind_pnl[i].tax += fi.pnl.tax;
        x.ind_pnl[i].audit += fi.pnl.audit;
        x.ind_pnl[i].interest += fi.pnl.interest;
        if !frozen && fi.ownership == Ownership::State && ledger.balance(fi.acc) < 0.3 * work[f] {
            let aid = (work[f] - ledger.balance(fi.acc)).min(0.002 * m.gdp / 12.0).min(0.25 * ledger.balance(gov)).max(0.0);
            ledger.pay(gov, fi.acc, aid, Flow::Bailout);
            let gone = 0.1 * (fi.debt - 13.0 * work[f]).max(0.0);
            fi.debt -= gone;
            bad += gone;
        }
        let cash = ledger.balance(fi.acc);
        let due = (fi.debt / 96.0 + ((cash - 2.5 * running) * 0.1).max(0.0)).min(fi.debt).min((cash - 0.4 * running).max(0.0));
        let r = ledger.retire(fi.acc, due, Flow::Repayment);
        fi.debt -= r;
        *loans -= r;
        let cash = cash - r;
        let want = want_firm[f];
        let own = own(cash, running);
        let room = room(fi, firm_value[f], x.credit);
        let loan = (want - own).max(0.0).min(room) + if frozen { x.lever[f] = (fi.debt / firm_value[f].max(1e-9)).clamp(0.0, 0.9); (grow * fi.debt + r.min((fi.debt + r) / 96.0)) * x.credit } else { refill(x.lever[f] * firm_value[f], fi.debt + r, r) };
        let loan = ledger.issue(fi.acc, loan, Flow::Loan);
        fi.debt += loan;
        *loans += loan;
        x.new_loans += loan;
        let spent = ledger.pay(fi.acc, capex, want.min(own + loan), Flow::Other);
        share_firm[f] = if want > 0.0 { spent / want } else { 0.0 };
        x.capex_goal += want;
        if frozen { let flow = ((net + loan - r - spent * (1.0 + 3.0 * grow) - grow * 1.35 * running) / (1.0 + grow / 0.3)).max(0.0); level(ledger, fi.acc, 1.35 * running + flow / 0.3); }
        let cash = ledger.balance(fi.acc);
        let short = if frozen || want <= 0.0 { 1.0 } else { (0.1 + 0.9 * share_firm[f]).powi(2) };
        let extra = short * ((cash - 1.35 * running).max(0.0) * 0.3).min((net.max(0.0) + (cash - 3.0 * running).max(0.0)) * 1.0);
        if extra > 0.0 {
            let once = match market.at(f) {
                Some(n) if !frozen => { let l = &mut market.list[n]; l.once = l.once.min(cash).max(0.0); let v = extra * (l.once / (cash - 1.35 * running)).clamp(0.0, 1.0); l.once -= v; v }
                _ => 0.0,
            };
            owners_pay.push((f, extra, once));
        }
        fi.pnl.other = 0.0;
        let first = fi.profit_hist.is_empty();
        let done = fi.pnl;
        if first { fi.pnl_avg = done; } else { fi.pnl_avg.blend(&done, 1.0 / 12.0); }
        fi.profit_hist.push(net as f32);
        if fi.profit_hist.len() > 36 { fi.profit_hist.remove(0); }
        fi.revenue_y = fi.pnl_avg.revenue * 12.0;
        fi.profit_y = fi.pnl_avg.profit() * 12.0;
        let g = (x.tfp_trend + x.expected).clamp(0.0, 0.2);
        let disc = (m.bond_yield + 0.055 + 0.03 * (1.0 - calm) - g).max(0.03);
        let fair = ((fi.profit_y - st.dep[i].min(0.06) * firm_value[f]).max(fi.revenue_y * 0.01) / disc * 0.5 + firm_value[f] * 0.5 + cash - fi.debt + out.stakes.get(f).copied().unwrap_or(0.0)).max(firm_value[f] * 0.02) / fi.shares.max(1e-9);
        if let Some(n) = market.at(f) { market.list[n].capital = firm_value[f]; }
        if frozen || market.at(f).is_none() || !market.awake(out.date) { fi.share_price = if first || frozen { fair } else { fi.share_price + (fair - fi.share_price) * 0.12 }; }
        if !frozen && !special && fi.profit_hist.len() >= 9 {
            let recent = &fi.profit_hist[fi.profit_hist.len() - 9..];
            let sum: f64 = recent.iter().map(|v| *v as f64).sum();
            let usual = (fi.pnl_avg.inputs + fi.pnl_avg.energy + fi.pnl_avg.wages) / 4.0 * HOLD_WEEKS;
            let halted = done.revenue < 0.05 * fi.pnl_avg.revenue && cash < 0.12 * usual;
            let broke = halted || cash < 0.12 * running && sum < 0.0 && (fi.debt > firm_value[f] * 0.5 || recent.iter().filter(|v| **v < 0.0).count() >= 8);
            if broke && fi.ownership != Ownership::State {
                fi.bankrupt = true;
                bad += fi.debt;
                let lost = fi.debt;
                fi.debt = 0.0;
                let culprit = blame(st, x, &fi.pnl, &fi.pnl_avg);
                out.notes.push(Note { cause: culprit.1, key: culprit.0, event: Some(Event::new("bankruptcy", (20.0 + 25.0 * (fi.revenue_y / m.gdp * 200.0).min(1.0)).min(50.0)).country(id).entity(EntityRef::Firm(fi.id)).region(fi.hq).args(args! {"firm" => EntityRef::Firm(fi.id), "debt" => lost.round(), "workers" => (fi.workers * 1000.0).round() as i64})), impacts: vec![(EntityRef::Firm(fi.id), -1.0, -lost), (EntityRef::Industry(id, fi.industry), -0.15, -lost)], ..Default::default() });
            }
        }
    }

    for r in 0..nr {
        if let Some(acc) = regions[r].econ.small_acc.filter(|_| regions_free[r] && !frozen) {
            let sold = regions[r].econ.small_pnl.revenue;
            let got = toll.charge(ledger, regions, x.crime, acc, &[(r, sold)]);
            regions[r].econ.small_pnl.crime = got[0] + got[1];
            for (t, v) in tolls.iter_mut().zip(got) { *t += v; }
            sold_all += sold;
        }
        let home: Vec<Acc> = regions[r].groups.iter().map(|g| g.acc).collect();
        let e = &mut regions[r].econ;
        let Some(acc) = e.small_acc else { continue };
        if !regions_free[r] { continue; }
        let interest = ledger.pay(acc, bank, e.small_debt * m.loan_rate / 12.0, Flow::Interest);
        e.small_pnl.interest = interest;
        let due = ledger.pay(acc, gov, fee * e.small_avg.revenue, Flow::Fee);
        e.small_pnl.tax = due;
        let gross = e.small_pnl.profit();
        let running = (e.small_pnl.inputs + e.small_pnl.energy + e.small_pnl.wages) / 4.0 * HOLD_WEEKS;
        let taxable = (gross - dep(small_value[r])).max(0.0) * (1.0 - x.shadow.undeclared) * 0.5;
        let tax = ledger.pay(acc, gov, taxable * t.corp * t.effort * x.reach[4], Flow::CorporateTax);
        e.small_pnl.tax = due + tax;
        let burden = e.small_pnl.revenue * 0.006 * t.audit_small.powi(2) + gross.max(0.0) * x.shadow.undeclared * t.audit_small * 0.05;
        let fine = ledger.pay(acc, gov, burden, Flow::AuditFines);
        e.small_pnl.audit = fine;
        let net = e.small_pnl.profit();
        profits += net;
        let cash = ledger.balance(acc);
        let due = (e.small_debt / 96.0 + ((cash - 2.5 * running) * 0.1).max(0.0)).min(e.small_debt).min((cash - 0.4 * running).max(0.0));
        let rep = ledger.retire(acc, due, Flow::Repayment);
        e.small_debt -= rep;
        *loans -= rep;
        let earn = e.small_avg.profit().max(0.0) * 12.0;
        let want = want_small[r];
        let own = (cash - rep - 0.9 * running).max(0.0) * 0.8;
        let room = ((earn * 3.0 + small_value[r] * 0.12 - e.small_debt).max(0.0) * 0.1 + e.small_debt / 96.0) * x.credit;
        let loan = ledger.issue(acc, (want - own).max(0.0).min(room) + if frozen { e.small_lever = (e.small_debt / small_value[r].max(1e-9)).clamp(0.0, 0.9); (grow * e.small_debt + rep.min((e.small_debt + rep) / 96.0)) * x.credit } else { refill(e.small_lever * small_value[r], e.small_debt + rep, rep) }, Flow::Loan);
        e.small_debt += loan;
        *loans += loan;
        x.new_loans += loan;
        let spent = ledger.pay(acc, capex, want.min(own + loan), Flow::Other);
        share_small[r] = if want > 0.0 { spent / want } else { 0.0 };
        x.capex_goal += want;
        if frozen { let flow = ((net + loan - rep - spent * (1.0 + 3.0 * grow) - grow * 1.35 * running) / (1.0 + grow / 0.4)).max(0.0); level(ledger, acc, 1.35 * running + flow / 0.4); }
        let cash = ledger.balance(acc);
        let short = if frozen || want <= 0.0 { 1.0 } else { (0.1 + 0.9 * share_small[r]).powi(2) };
        let draw = short * ((cash - 1.35 * running).max(0.0) * 0.4).min(net.max(0.0) + (cash - 2.5 * running).max(0.0));
        let by: f64 = e.small_by.iter().map(|v| v.max(0.0)).sum();
        for (s, b) in e.small_by.iter().enumerate() {
            let part = if by > 0.0 { b.max(0.0) / by } else if s == Sec::Service as usize { 1.0 } else { 0.0 };
            if part <= 0.0 { continue; }
            for (k, o) in st.own_to[s].iter().enumerate() { if *o > 0.0 { let v = ledger.pay(acc, home[k], draw * part * o, Flow::Dividend); e.other_income[k] += v; } }
        }
        if gross < 0.0 && cash < 0.1 * running && e.small_debt > small_value[r] * 0.4 { let v = e.small_debt * 0.04; e.small_debt -= v; bad += v; }
        let done = e.small_pnl;
        if e.small_avg.revenue <= 0.0 { e.small_avg = done; } else { e.small_avg.blend(&done, 1.0 / 12.0); }
        e.small_pnl = Pnl::default();
        e.small_by = [0.0; 7];
    }

    if !frozen {
        x.toll = std::array::from_fn(|k| toll.usual[k] + tolls[k] / sold_all.max(1e-9));
        why.levels("crime_toll", [("why.toll.theft", x.toll[0]), ("why.toll.guards", x.toll[1])]);
    }
    let heads: Vec<f64> = (0..nr).map(|r| if regions_free[r] { regions[r].groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all: f64 = heads.iter().sum::<f64>().max(1e-9);
    let accs: Vec<Acc> = firms.iter().map(|f| f.acc).collect();
    let mut state_income = 0.0;
    let (tax, crew) = (t.capital * t.effort * 0.8, law.staff * f64::from(u8::from(!frozen)));
    let pot = market.pot.filter(|_| !frozen && market.awake(out.date));
    let origins = std::mem::take(&mut out.origins);
    for (f, v, once) in owners_pay {
        let fi = &firms[f];
        if let Some(n) = market.at(f) { if frozen { market.list[n].flow = v * 12.0; } else { market.list[n].got += v - once; market.list[n].due += once; } }
        if let (Some(pot), Some(n)) = (pot, market.at(f)) { market.list[n].pot += ledger.pay(fi.acc, pot, v, Flow::Dividend); continue; }
        state_income += crate::shares::hand_out(ledger, regions, &heads, all, fi, fi.acc, (id, gov, dealer, m.fx), &accs, market.of(f), &origins, v, tax, crew, out);
    }

    x.enter("dividends", state_income, Flow::Dividend);
    let inv_total = ledger.balance(capex);
    let mut mix = vec![0.0; st.ng];
    for e in regions.iter_mut() { e.econ.capex *= 0.5; }
    let mut started = vec![(0.0, 0.0); nr];
    for (f, k) in std::mem::take(&mut out.paces) { share_firm[f] *= k; }
    for p in plants.iter_mut() {
        let i = p.industry.i();
        let r = p.region as usize;
        if st.sec[i] == Sec::Illegal { p.capacity *= 1.0 + if frozen { 0.0 } else { ((x.outlook[i] * 0.5).clamp(-0.05, 0.05) + 0.2 * (p.utilization / x.run0[i] - 1.0)) / 12.0 }; continue; }
        if !regions_free[r] { if !frozen { p.capacity *= 1.0 - 0.02 / 12.0; } continue; }
        let k = match p.owner { Some(f) => share_firm[f.idx()], None => share_small[r] };
        let wish = rate[i] * lure(regions, p.region, i) * near(p.region, i);
        if i == st.id.i_real_estate { started[r].0 += p.capacity * wish * k; started[r].1 += p.capacity * (st.dep[i] + x.rate_gap); }
        let redo = p.broken / 12.0 * k;
        p.broken = (p.broken * (1.0 - st.dep[i] / 12.0) - redo).max(0.0);
        let add = p.capacity * wish / 12.0 * k + redo;
        let money = add * cost[i];
        regions[r].econ.capex += money;
        st.invest(i, |g, a| mix[g] += money * a);
        let (lag, long) = (st.lag[i], st.lag[i] > STAGED);
        if frozen { (p.building, p.fitting) = standing(add, lag, long, x.rate_gap / 12.0); continue; }
        p.building += add;
        let pace = x.capex_done.clamp(0.1, 1.0);
        let raised = p.building * pace / if long { lag / 2.0 } else { lag };
        p.building -= raised;
        let ready = if long { let v = p.fitting * pace / (lag / 2.0); p.fitting += raised - v; v } else { raised };
        p.capacity = p.capacity * (1.0 - (st.dep[i] - crate::growth::wells(x, i)) / 12.0) + ready;
    }
    if !frozen { for (r, (a, b)) in regions.iter_mut().zip(&started) { if *b > 0.0 { r.econ.home.built = a / b; } } }
    let plain: f64 = mix.iter().sum();
    for (m, t) in mix.iter_mut().zip(&x.invest_tilt) { *m *= t; }
    let tilted = mix.iter().sum::<f64>().max(1e-12);
    mix.iter_mut().for_each(|m| *m *= plain / tilted);
    let total: f64 = plain;
    if x.capex_mix.len() != st.ng { x.capex_mix = vec![0.0; st.ng]; x.capex_mix.copy_from_slice(&mix); if total > 0.0 { x.capex_mix.iter_mut().for_each(|v| *v /= total); } }
    if total > 0.0 { for (a, b) in x.capex_mix.iter_mut().zip(&mix) { *a += (b / total - *a) * 0.4; } }
    let weekly = inv_total / 12.0;
    let planned: f64 = x.capex_plan.iter().sum::<f64>() * 4.0;
    let got = x.final_use[2];
    if !frozen { x.capex_done += (if planned > 0.0 { (got / planned).min(1.0) } else { 1.0 } - x.capex_done) * 0.5; } else { x.capex_done = 1.0; }
    for g in 0..st.ng { x.capex_plan[g] = x.capex_mix[g] * weekly; }

    if bad > 0.0 { let v = ledger.retire(bank, bad, Flow::Repayment); *loans -= v; *bad_loans += v; }
    x.profits = profits;
    x.month_budget.push(("audit_found".into(), found));
    if frozen { firms.iter_mut().for_each(|f| f.pnl = Pnl::default()); return; }
    for f in firms.iter_mut().filter(|f| f.bankrupt) {
        let Some(acc) = regions.iter().find(|r| r.id == f.hq).and_then(|r| r.econ.small_acc) else { continue };
        let v = ledger.balance(f.acc);
        if v > 0.0 { ledger.pay(f.acc, acc, v, Flow::AssetSale); }
    }
    settle_plants(st, plants, firms);
}

pub fn spread_staff(l: &mut Ledger, regions: &mut [Region], heads: &[f64], all: f64, from: Acc, v: f64) {
    const WHO: [(usize, f64); 4] = [(0, 0.35), (2, 0.35), (3, 0.2), (4, 0.1)];
    for (r, h) in regions.iter_mut().zip(heads) { if *h > 0.0 { for (k, s) in WHO { let q = l.pay(from, r.groups[k].acc, v * h / all * s, Flow::Dividend); r.econ.other_income[k] += q; } } }
}

pub fn spread_owners(l: &mut Ledger, regions: &mut [Region], heads: &[f64], all: f64, from: Acc, v: f64, flow: Flow) -> f64 {
    crate::shares::to_people(l, regions, heads, all, from, v, flow, &crate::shares::OWNERS)
}

fn settle_plants(st: &Stat, plants: &mut Vec<Plant>, firms: &mut [Firm]) {
    let dead: Vec<bool> = firms.iter().map(|f| f.bankrupt).collect();
    for n in 0..plants.len() {
        let Some(o) = plants[n].owner else { continue };
        if !dead[o.idx()] { continue; }
        let i = plants[n].industry;
        let heir = plants.iter().filter(|p| p.industry == i && p.owner.is_some_and(|f| !dead[f.idx()] && firms[f.idx()].profit_y > 0.0)).max_by(|a, b| a.capacity.total_cmp(&b.capacity)).and_then(|p| p.owner);
        plants[n].capacity *= if st.id.power.contains(&i.i()) || st.sec[i.i()] == Sec::Mining { 0.97 } else { 0.8 };
        plants[n].building = 0.0;
        plants[n].fitting = 0.0;
        plants[n].owner = heir;
    }
    plants.sort_by_key(|p| (p.region, p.industry, p.owner.is_none(), p.owner));
    let mut out: Vec<Plant> = Vec::with_capacity(plants.len());
    for p in plants.drain(..) {
        match out.last_mut() {
            Some(q) if q.region == p.region && q.industry == p.industry && q.owner == p.owner => {
                let k = q.capacity + p.capacity;
                if k > 0.0 { q.tfp = (q.tfp * q.capacity + p.tfp * p.capacity) / k; q.utilization = (q.utilization * q.capacity + p.utilization * p.capacity) / k; }
                q.capacity = k; q.workers += p.workers; q.building += p.building; q.fitting += p.fitting; q.broken += p.broken; q.profit += p.profit;
            }
            _ => out.push(p),
        }
    }
    *plants = out;
    for f in firms.iter_mut() { f.workers = 0.0; }
    for p in plants.iter() { if let Some(f) = p.owner { firms[f.idx()].workers += p.workers; } }
}

pub fn blame(st: &Stat, x: &EconX, now: &Pnl, avg: &Pnl) -> (String, Option<CauseId>) {
    let k = |p: usize| x.policy_cause[p];
    let embargo = x.embargo;
    let sales = (avg.revenue - now.revenue).max(0.0);
    let kept = (avg.inputs - now.inputs).max(0.0) + (avg.energy - now.energy).max(0.0) + (avg.wages - now.wages).max(0.0);
    let list = [
        ("cause.audit", now.audit - avg.audit, k(st.p.audit_large)), ("cause.taxes", now.tax - avg.tax, k(st.p.corporate_tax)), ("cause.energy_cost", now.energy - avg.energy, k(st.p.carbon_tax)),
        ("cause.carbon_tax", now.carbon - avg.carbon, k(st.p.carbon_tax)), ("cause.input_cost", now.inputs - avg.inputs, embargo), ("cause.wage_cost", now.wages - avg.wages, k(st.p.minimum_wage)),
        ("cause.theft", now.crime - avg.crime, None), ("cause.interest_cost", now.interest - avg.interest, None), ("cause.lost_subsidy", avg.subsidy - now.subsidy, k(st.p.subsidy_industry)), ("cause.weak_sales", sales - kept, embargo),
    ];
    let best = list.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
    best.map_or(("cause.weak_sales".into(), None), |b| (b.0.to_string(), b.2))
}

pub fn entry(st: &Stat, d: &GameData, c: &mut Country, names: &crate::init::Names, out: &mut Out, rng: &mut Rng) {
    let alive = c.firms.iter().filter(|f| !f.bankrupt).count();
    let limit = if c.full() { 180 } else { 20 };
    if alive >= limit || c.firms.len() >= 60000 { return; }
    let law = crate::laws::read(st, d, c, out.date);
    let x = &c.econ.x;
    let cand = (0..st.ni).filter(|i| st.sec[*i] != Sec::Illegal && d.industries[*i].sector != "public").filter_map(|i| {
        let gain = x.margin[i] / x.margin0[i].max(0.05);
        let big = c.econ.plants.iter().enumerate().filter(|(_, p)| p.industry.i() == i && p.owner.is_none() && p.utilization > 0.6).max_by(|a, b| a.1.capacity.total_cmp(&b.1.capacity))?;
        let size = big.1.capacity * WEEKS_PER_YEAR * c.econ.price[d.industries[i].outputs[0].0.i()] / c.econ.m.gdp;
        let fast = (x.output[i] / x.output0[i].max(1e-9)).min(5.0);
        Some((i, big.0, gain * size.sqrt() * (0.5 + 0.5 * fast) * law.entry[i]))
    }).filter(|v| v.2 > 0.02).max_by(|a, b| a.2.total_cmp(&b.2));
    let Some((i, n, score)) = cand else { return };
    if !rng.chance((score * 0.6).min(0.35)) { return; }
    let foreign = rng.f() < c.policies[st.p.foreign_ownership] * 0.2;
    let name = names.make(st, d, &c.iso3, i, false, &c.firms, rng);
    let acc = c.econ.ledger.open(AccKind::Firm, false);
    let id = FirmId::new(c.id, c.firms.len());
    let p = &mut c.econ.plants[n];
    let part = rng.range(0.25, 0.5);
    let r = p.region as usize;
    let new = Plant { owner: Some(id), capacity: p.capacity * part, workers: p.workers * part, building: p.building * part, fitting: p.fitting * part, broken: p.broken * part, ..p.clone() };
    p.capacity -= new.capacity;
    p.workers -= new.workers;
    p.building -= new.building;
    p.fitting -= new.fitting;
    p.broken -= new.broken;
    let value = new.capacity * p.utilization * WEEKS_PER_YEAR;
    if let Some(a) = c.regions[r].econ.small_acc { let v = c.econ.ledger.balance(a) * (value / (c.regions[r].econ.small_avg.revenue * 12.0).max(1e-9)).min(0.3); c.econ.ledger.pay(a, acc, v, Flow::Investment); }
    let firm = Firm { id, name, industry: IndustryId(i as u16), hq: c.regions[r].id, ownership: if foreign { Ownership::Foreign } else { Ownership::Private }, acc, debt: 0.0, owners: vec![], ceo: None, share_price: 1.0, shares: 1.0, revenue_y: value, profit_y: value * 0.05, workers: new.workers, bankrupt: false, tax_evasion: 0.1, profit_hist: vec![], pnl: Pnl::default(), pnl_avg: Pnl::default(), hidden: 0.0, since: Some(out.date) };
    c.econ.plants.push(new);
    c.firms.push(firm);
    out.notes.push(Note { key: "cause.good_margins".into(), event: Some(Event::new("new_firm", 15.0).country(c.id).entity(EntityRef::Firm(id)).region(c.regions[r].id).args(args! {"firm" => EntityRef::Firm(id), "industry" => EntityRef::Industry(c.id, IndustryId(i as u16)), "region" => EntityRef::Region(c.regions[r].id)})), ..Default::default() });
}

pub fn capital_price(st: &Stat, d: &GameData, c: &Country, i: usize) -> f64 { unit_cost(st, d, &c.econ.x, &c.econ.price, i) }
