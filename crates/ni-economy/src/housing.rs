use crate::{firms::{Note, Out}, homes, stat::*, state::{fisher, pace, Quiet}};
use ni_core::prelude::*;

const DURABLE: [&str; 5] = ["cars", "furniture", "appliances", "consumer_electronics", "computers"];
const PANTRY: [&str; 7] = ["processed_food", "meat_dairy", "cereals", "pharmaceuticals", "household_chemicals", "motor_fuels", "sugar"];

pub fn share_of_loans(per_head_usd: f64) -> f64 { 0.35 + 0.4 * (per_head_usd / 45.0).clamp(0.0, 1.0) }

fn mean(c: &Country, f: impl Fn(&Region) -> f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for r in c.regions.iter().filter(|r| r.occupied_by.is_none()) { let n = r.econ.home.count; a += f(r) * n; b += n; }
    if b > 0.0 { a / b } else { 1.0 }
}
pub fn price(c: &Country) -> f64 { mean(c, |r| r.econ.home.price) }
pub fn mortgages(c: &Country) -> f64 { c.regions.iter().map(|r| r.econ.home.loans.iter().sum::<f64>()).sum() }
pub fn worth(r: &Region) -> f64 { let h = &r.econ.home; h.count * h.price * h.base }
pub fn fixed_rate(c: &Country) -> f64 { (c.econ.m.bond_yield + c.econ.x.homes.margin).max(0.005) }
pub fn market_rate(c: &Country) -> f64 { let f = c.econ.x.homes.fixed; f * fixed_rate(c) + (1.0 - f) * c.econ.m.loan_rate }

pub fn start(st: &Stat, w: &mut World, d: &GameData) {
    let b = &st.homes;
    for c in &mut w.countries {
        homes::settle(st, d, c);
        let y = c.econ.m.gdp;
        let kusd = y / c.econ.m.fx / c.population().max(1e-9);
        let part = share_of_loans(kusd);
        let homes = &mut c.econ.x.homes;
        homes.fixed = b.pick("fixed", &c.iso3);
        homes.margin = c.econ.m.loan_rate - c.econ.m.bond_yield;
        homes.rate0 = c.econ.x.real_rate0;
        homes.first = c.econ.m.loan_rate;
        homes.calm = c.econ.m.unemployment;
        let rate = c.econ.m.loan_rate;
        let cost = c.econ.price[d.good("construction").i()];
        c.econ.x.homes.cost0 = cost;
        let trend = pace(&c.econ.x);
        let usual: f64 = c.regions.iter().flat_map(|r| r.econ.steady.iter()).map(|v| v.max(0.0)).sum::<f64>() / c.population().max(1e-9);
        let per = y / c.population().max(1e-9);
        let worth = b.pick("worth", &c.iso3);
        for r in &mut c.regions {
            let n = r.pop.total().max(1e-6);
            let income = r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / n;
            let output = if r.econ.gdp_y > 0.0 { r.econ.gdp_y } else { per * n };
            let h = &mut r.econ.home;
            h.price = 1.0;
            h.base = worth * output / h.count;
            h.pipeline = vec![h.count * homes::need(b, h) / 12.0; b.delay];
            h.income0 = if income > 1e-9 { income } else { usual.max(1e-9) };
            h.step = trend;
            h.hope = (12.0 * trend).exp_m1();
            h.space0 = h.count / n;
            h.pull = 1.0;
            h.built = 1.0;
            h.contract = rate;
            for (k, g) in r.groups.iter_mut().enumerate() {
                let v = (g.debt * part * b.groups.buyers[k]).min(0.9 * g.debt).max(0.0);
                h.plain[k] = 1.0 - v / g.debt.max(1e-12);
                h.loans[k] = v;
                g.debt -= v;
            }
            h.loan0 = h.loans.iter().sum::<f64>() / (h.count * h.base).max(1e-9);
            h.weight = h.loans.map(|v| v / h.loans.iter().sum::<f64>().max(1e-12));
        }
    }
}

struct Rules { subsidy: f64, down: f64, guarantee: f64, limit: f64, vacancy: f64, public: f64 }

pub fn ease(c: &Country, st: &Stat) -> f64 {
    let p = |k: usize| c.policies[k];
    let b = &st.homes.loan;
    let down = (p(st.p.down_payment) - b.guarantee * p(st.p.down_payment_guarantee)).max(0.0);
    c.econ.x.credit.clamp(0.1, 1.0) * (-b.down * (down - b.down_usual)).exp()
}
fn burden(b: &homes::Loan, c: &Country, rate: f64, price: f64, income: f64) -> f64 {
    let pay = |r: f64| { let m = (r / 12.0).max(1e-5); m / (1.0 - (1.0 + m).powf(-b.months)) };
    b.limit * price / income.max(1e-9) * pay(rate) / pay(c.econ.x.homes.first.max(0.01))
}

pub fn month(st: &Stat, d: &GameData, c: &mut Country, date: Date, out: &mut Out) {
    if c.regions.iter().any(|r| r.occupied_by.is_none() && r.econ.home.count > 0.0 && r.econ.home.head <= 0.0) { homes::settle(st, d, c); }
    let (b, f, q) = (&st.homes, &st.homes.price, &st.homes.loan);
    let p = |k: usize| c.policies[k];
    let rules = Rules { subsidy: p(st.p.mortgage_subsidy), down: p(st.p.down_payment), guarantee: p(st.p.down_payment_guarantee), limit: p(st.p.debt_service_limit), vacancy: p(st.p.vacancy_tax), public: p(st.p.spend_housing) + crate::programmes::budget(c, "housing") - c.econ.x.infra0[1] };
    let id = c.id;
    let held = crate::laws::read(st, d, c, date).vacancy;
    let rules = Rules { vacancy: rules.vacancy + held, ..rules };
    homes::month(st, c, rules.vacancy);
    let dodged = homes::under_the_table(st, c);
    let ease = ease(c, st);
    let rate = market_rate(c);
    let new_fixed = fixed_rate(c);
    let own_rate = (rate - rules.subsidy).max(0.0);
    let expected = c.econ.x.expected;
    let trend = pace(&c.econ.x);
    let usual = (12.0 * trend).exp_m1();
    let x = &c.econ.x;
    let real = (fisher(own_rate, expected) - x.homes.rate0).clamp(f.real_low, f.real_high);
    let mood = 1.0 + q.mood * (c.econ.m.consumer_confidence - 0.5);
    let build_cost = c.econ.price[st.id.construction] / x.homes.cost0.max(1e-9);
    let worse = (c.econ.m.unemployment - x.homes.calm).max(0.0);
    let income_now: Vec<f64> = c.regions.iter().map(|r| r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / r.pop.total().max(1e-6) / r.econ.home.income0.max(1e-12)).collect();
    let squeeze: Vec<f64> = c.regions.iter().zip(&income_now).map(|(r, i)| { let v = burden(q, c, own_rate, r.econ.home.price, *i); (rules.limit / v.max(0.02)).clamp(q.gate, 1.0) }).collect();
    let nation = c.population().max(1e-9);
    let fill = c.econ.x.fill[st.id.construction];
    let public = rules.public * c.econ.m.gdp * crate::fiscal::paid(&c.econ.x) / 12.0;
    let Country { regions, econ, .. } = c;
    let Econ { ledger, bank, gov, loans, bad_loans, x, .. } = econ;
    let (bank, gov) = (*bank, *gov);
    let (mut made, mut lost, mut helped, mut taxed, mut covered) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, r) in regions.iter_mut().enumerate() {
        if r.occupied_by.is_some() { continue; }
        let people = r.pop.total().max(1e-6);
        let damage = r.damage;
        let accs: Vec<Acc> = r.groups.iter().map(|g| g.acc).collect();
        let sizes: Vec<f64> = r.groups.iter().map(|g| g.size).collect();
        let e = &mut r.econ;
        let earned: f64 = e.steady.iter().map(|v| v.max(0.0)).sum::<f64>().max(1e-9);
        let mut given = [0.0; 10];
        let h = &mut e.home;
        let started = (h.count * homes::need(b, h) / 12.0 * h.built.max(0.0) + h.order + public * people / nation / (b.build.public * h.base * build_cost).max(1e-9)).max(0.0) * fill.clamp(0.0, 1.0);
        h.order = 0.0;
        h.pipeline.push(started);
        let done = h.pipeline.remove(0);
        h.count = (h.count + done + h.extra - h.count * (homes::wear(b, h) / 12.0 + b.build.damage * damage)).max(people * 0.05);
        h.extra = 0.0;
        h.started = started;
        h.done = done;
        let level = income_now[n].max(0.02);
        let gate = squeeze[n];
        h.strain = (h.price / level).max(1e-3).ln();
        let wish = level.ln() + f.stock * h.ask * b.rent.people - f.real * (real + rules.vacancy * h.away) + f.credit * (ease * gate).max(0.05).ln() + f.hope * (h.hope - usual).clamp(f.hope_low, f.hope_high) - f.jobs * worse - f.distress * h.distress - x.homes.tenants() * h.gap - x.homes.over;
        let gap = wish - h.price.max(1e-9).ln();
        let push = f.pace * gap.clamp(-f.bound, f.bound);
        let step = f.carry * (h.step - trend) + trend + push * if push < 0.0 { (f.down + f.down_distress * (h.distress + h.forced) + f.down_jobs * worse).min(1.0) } else { 1.0 };
        h.step = step.clamp(f.least, f.most + trend.max(0.0));
        h.price *= h.step.exp();
        h.hope += ((12.0 * h.step).exp_m1().clamp(f.belief_low, f.belief_high) - h.hope) * f.belief;
        let dear = (h.price / build_cost.max(1e-9)).max(0.05).ln();
        h.pull = homes::pull(st, x, h, dear);
        h.ground += (dear - h.ground) / b.build.land;
        let total: f64 = h.loans.iter().sum();
        let value = h.count * h.price * h.base;
        let appetite = (-q.real * real).exp() * mood.max(0.2) * ease * gate * (1.0 + q.hope * (h.hope - usual).clamp(-q.hope_bound, q.hope_bound));
        let fresh = h.loan0 * value * (1.0 / q.months + trend.max(0.0) + h.growth.max(0.0) / 12.0) * appetite.clamp(0.0, q.most);
        let fixed = x.homes.fixed;
        let refinance = if new_fixed < h.contract - q.refinance_at { q.refinance } else { 0.0 };
        h.contract += (new_fixed - h.contract) * (fresh / total.max(1e-9) + refinance).clamp(0.0, 0.2);
        let ltv = total / value.max(1e-9) / h.loan0.max(1e-9);
        let under = (ltv - q.under).max(0.0).min(1.0);
        let due = (fixed * h.contract + (1.0 - fixed) * econ.m.loan_rate - x.homes.first).max(0.0) * total / earned / 12.0;
        let fail = ((q.jobs * worse + q.due * due) * (1.0 + q.under_k * under)).clamp(0.0, q.fail_most) / 12.0;
        h.distress += (fail * 12.0 - h.distress) * q.memory;
        for k in 0..10 {
            let v = h.loans[k];
            let back = ledger.retire(accs[k], v / q.months, Flow::Repayment);
            h.loans[k] -= back;
            *loans -= back;
            let gone = h.loans[k] * fail;
            if gone > 0.0 {
                let loss = gone * (q.loss + q.loss_under * under);
                let state = loss * q.shared * rules.guarantee.min(1.0) * f64::from(u8::from(rules.down > 0.0));
                h.loans[k] -= gone;
                let mut home = gone - loss;
                let all: f64 = (0..10).map(|s| sizes[s] * b.groups.sellers[s]).sum::<f64>().max(1e-12);
                for s in 0..10 { let paid = ledger.pay(accs[s], bank, (gone - loss) * sizes[s] * b.groups.sellers[s] / all, Flow::AssetSale); home -= paid; }
                let help = ledger.pay(gov, bank, state, Flow::Bailout);
                covered += help;
                let hit = ledger.retire(bank, gone, Flow::Repayment);
                *loans -= gone;
                *bad_loans += loss + home.max(0.0) + (gone - hit).max(0.0);
                lost += loss;
            }
            let lent = ledger.issue(accs[k], fresh * h.weight[k], Flow::Loan);
            h.loans[k] += lent;
            *loans += lent;
            made += lent;
            h.aided[k] = h.aided[k] * (1.0 - 1.0 / q.months) + if rules.subsidy > 0.0 { lent } else { 0.0 };
            if h.aided[k] > 0.0 && rules.subsidy > 0.0 { given[k] = ledger.pay(gov, accs[k], h.aided[k].min(h.loans[k]) * rules.subsidy / 12.0, Flow::SocialAid); helped += given[k]; }
        }
        let swap = q.swap * (fresh - total / q.months - total * trend.max(0.0)).max(0.0);
        if swap > 0.0 {
            let all: f64 = (0..10).map(|s| sizes[s] * b.groups.sellers[s]).sum::<f64>().max(1e-12);
            let mut pot = 0.0;
            for k in 0..10 { let v = ledger.pay(accs[k], bank, swap * h.weight[k], Flow::AssetSale); pot += v; }
            for s in 0..10 { ledger.pay(bank, accs[s], pot * sizes[s] * b.groups.sellers[s] / all, Flow::AssetSale); }
        }
        for k in 0..10 { e.other_income[k] += given[k]; }
        if rules.vacancy > 0.0 {
            let empty = value * (h.away + h.held / h.count.max(1e-9) * (1.0 - b.freeze.sold)) * (1.0 - b.vacancy.tax_cut * rules.vacancy).max(b.vacancy.tax_floor);
            for (k, s) in b.vacancy.shares.iter().enumerate().filter(|v| *v.1 > 0.0) { taxed += ledger.pay(accs[k], gov, empty * rules.vacancy / 12.0 * s, Flow::PropertyTax); }
        }
    }
    x.new_loans += made;
    x.homes.lent = made;
    x.homes.lost += lost - x.homes.lost / 12.0;
    if helped > 0.0 { x.enter("mortgage_help", -helped, Flow::SocialAid); }
    x.homes.taxed = taxed;
    x.homes.covered = covered;
    x.homes.side = dodged;
    let homes = &mut x.homes;
    homes.fear += (worse - homes.fear) * 0.2;
    homes.calm += (econ.m.unemployment - homes.calm) / 24.0;
    let now = price(c);
    let squeezed = regions_due(c);
    let x = &mut c.econ.x;
    if squeezed > 0.012 && x.quiet_ok("mortgage_squeeze", date) {
        x.quiet.push(("mortgage_squeeze".into(), date.plus(18)));
        let k = -(squeezed * 12.0).min(0.6) * x.homes.owners;
        out.notes.push(Note { key: "cause.mortgage_squeeze".into(), event: Some(Event::new("mortgage_squeeze", 42.0).country(id).args(args! {"country" => EntityRef::Country(id), "part" => (squeezed * 1000.0).round() / 10.0})), impacts: vec![(EntityRef::Group(id, 0), k, 0.0), (EntityRef::Group(id, 1), 0.7 * k, 0.0), (EntityRef::Group(id, 3), k, 0.0), (EntityRef::Industry(id, IndustryId(st.id.i_finance as u16)), 0.15, 0.0)], ..Default::default() });
    }
    let real_now = now / c.econ.m.cpi.max(1e-9);
    x.homes.history.push([now, real_now]);
    if x.homes.history.len() > 37 { x.homes.history.remove(0); }
    let h = &x.homes.history;
    let past = h[h.len().saturating_sub(13)][1];
    let year = real_now / past.max(1e-9) - 1.0;
    if h.len() > 12 && year < -0.1 && x.quiet_ok("housing_crash", date) {
        x.quiet.push(("housing_crash".into(), date.plus(18)));
        out.notes.push(Note { key: "cause.housing_crash".into(), event: Some(Event::new("housing_crash", 52.0).country(id).args(args! {"country" => EntityRef::Country(id), "drop" => (-100.0 * year).round() as i64})), impacts: vec![(EntityRef::Group(id, 3), -0.3, 0.0), (EntityRef::Group(id, 6), -0.3, 0.0), (EntityRef::Industry(id, IndustryId(st.id.i_construction as u16)), -0.5, 0.0), (EntityRef::Industry(id, IndustryId(st.id.i_finance as u16)), -0.35, 0.0)], ..Default::default() });
    } else if h.len() > 12 && year > 0.12 && x.quiet_ok("housing_boom", date) {
        x.quiet.push(("housing_boom".into(), date.plus(18)));
        out.notes.push(Note { key: "cause.housing_boom".into(), event: Some(Event::new("housing_boom", 40.0).country(id).args(args! {"country" => EntityRef::Country(id), "rise" => (100.0 * year).round() as i64})), impacts: vec![(EntityRef::Group(id, 7), -0.3, 0.0), (EntityRef::Group(id, 0), -0.15, 0.0), (EntityRef::Group(id, 6), 0.25, 0.0), (EntityRef::Industry(id, IndustryId(st.id.i_construction as u16)), 0.4, 0.0)], ..Default::default() });
    }
}

fn regions_due(c: &Country) -> f64 {
    let x = &c.econ.x;
    let (mut a, mut b) = (0.0, 0.0);
    for r in &c.regions {
        let h = &r.econ.home;
        a += h.loans.iter().sum::<f64>() * (x.homes.fixed * h.contract + (1.0 - x.homes.fixed) * c.econ.m.loan_rate - x.homes.first) / 12.0;
        b += r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>();
    }
    a / b.max(1e-9)
}

pub fn interest(r: &Region, k: usize, x: &EconX, loan_rate: f64) -> f64 {
    let h = &r.econ.home;
    h.loans[k] * (x.homes.fixed * h.contract + (1.0 - x.homes.fixed) * loan_rate) / 12.0
}

pub fn feeling(b: &homes::Book, r: &Region, k: usize, x: &EconX) -> f64 {
    let h = &r.econ.home;
    if h.count <= 0.0 { return 0.0; }
    let income = r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / r.pop.total().max(1e-6) / h.income0.max(1e-12);
    let gap = h.count * h.base * (h.price - income);
    b.mood.wealth * gap * x.homes.owners * homes::owns(b, r, k) / 12.0
}

pub fn fortune(b: &homes::Book, r: &Region, k: usize, x: &EconX, cash: f64) -> f64 {
    (cash + worth(r) * x.homes.owners * homes::owns(b, r, k) - r.groups[k].debt - r.econ.home.loans[k]).max(0.0)
}

pub fn habits(st: &Stat, d: &GameData, c: &mut Country) {
    let x = &c.econ.x;
    let real = fisher(c.econ.m.loan_rate, x.expected) - x.hh_rate;
    let mood = (1.0 - 1.5 * real.clamp(-0.05, 0.1) - 2.5 * x.homes.fear).clamp(0.7, 1.15);
    let mut tilt = vec![1.0; st.ng];
    for k in DURABLE { if let Some(g) = d.find_good(k) { tilt[g.i()] = mood; } }
    let scare = (1.5 * (c.econ.m.inflation - 1.3 * x.expected.max(0.0) - 0.04)).clamp(0.0, 1.0);
    let mut pantry = x.homes.pantry.clone();
    pantry.resize(PANTRY.len(), 0.0);
    for (n, k) in PANTRY.iter().enumerate() {
        let Some(g) = d.find_good(k).map(|g| g.i()) else { continue };
        let lack = (0.97 - x.fill[g]).clamp(0.0, 0.3);
        let goal = 2.5 * (scare + 3.0 * lack).min(1.0);
        let more = ((goal - pantry[n]) * 0.12).clamp(-0.15, 0.3);
        pantry[n] += more * 4.0 * x.fill[g].min(1.0);
        tilt[g] *= 1.0 + more;
    }
    let x = &mut c.econ.x;
    x.homes.pantry = pantry;
    x.homes.tilt = tilt;
}
