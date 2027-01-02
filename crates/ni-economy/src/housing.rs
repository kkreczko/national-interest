use crate::{firms::{Note, Out}, stat::*, state::{fisher, pace, Quiet}};
use ni_core::prelude::*;

pub const DELAY: usize = 18;
const WEAR: f64 = 0.009;
const BUILD: f64 = 0.014;
const PEOPLE: f64 = 2.4;
const BUYERS: [f64; 10] = [0.9, 0.9, 0.5, 1.3, 1.8, 1.1, 1.9, 0.05, 0.35, 0.0];
const SELLERS: [f64; 10] = [0.4, 0.5, 0.6, 0.9, 1.2, 0.6, 2.0, 0.05, 2.0, 0.1];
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

pub fn start(w: &mut World, d: &GameData) {
    let table: Value = d.extra("economy/housing.json").unwrap_or(Value::Null);
    let pick = |k: &str, iso: &str| table[k][iso].as_f64().or(table["default"][k].as_f64()).unwrap_or(0.5);
    for c in &mut w.countries {
        let y = c.econ.m.gdp;
        let kusd = y / c.econ.m.fx / c.population().max(1e-9);
        let part = share_of_loans(kusd);
        let homes = &mut c.econ.x.homes;
        homes.fixed = pick("fixed", &c.iso3);
        homes.owners = pick("owners", &c.iso3);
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
        for r in &mut c.regions {
            let n = r.pop.total().max(1e-6);
            let income = r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / n;
            let output = if r.econ.gdp_y > 0.0 { r.econ.gdp_y } else { per * n };
            let h = &mut r.econ.home;
            h.count = n / PEOPLE;
            h.price = 1.0;
            h.base = 2.2 * output / h.count;
            h.pipeline = vec![h.count * BUILD / 12.0; DELAY];
            h.income0 = if income > 1e-9 { income } else { usual.max(1e-9) };
            h.step = trend;
            h.hope = (12.0 * trend).exp_m1();
            h.space0 = h.count / n;
            h.pull = 1.0;
            h.built = 1.0;
            h.contract = rate;
            for (k, g) in r.groups.iter_mut().enumerate() {
                let v = (g.debt * part * BUYERS[k]).min(0.9 * g.debt).max(0.0);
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
    let down = (p(st.p.down_payment) - 0.12 * p(st.p.down_payment_guarantee)).max(0.0);
    c.econ.x.credit.clamp(0.1, 1.0) * (-1.6 * (down - 0.15)).exp()
}
fn burden(c: &Country, rate: f64, price: f64, income: f64) -> f64 {
    let pay = |r: f64| { let m = (r / 12.0).max(1e-5); m / (1.0 - (1.0 + m).powf(-300.0)) };
    0.3 * price / income.max(1e-9) * pay(rate) / pay(c.econ.x.homes.first.max(0.01))
}

pub const AIMS: [&str; 7] = ["why.home.income", "why.home.supply", "why.home.credit", "why.home.hopes", "why.home.jobs", "why.home.rules", "why.home.crime"];
pub fn month(st: &Stat, d: &GameData, c: &mut Country, date: Date, out: &mut Out) {
    let p = |k: usize| c.policies[k];
    let rules = Rules { subsidy: p(st.p.mortgage_subsidy), down: p(st.p.down_payment), guarantee: p(st.p.down_payment_guarantee), limit: p(st.p.debt_service_limit), vacancy: p(st.p.vacancy_tax), public: p(st.p.spend_housing) - c.econ.x.named.taken[3] + crate::programmes::budget(c, "housing") - c.econ.x.infra0[1] };
    let id = c.id;
    let held = crate::laws::read(st, d, c, date).vacancy;
    let rules = Rules { vacancy: rules.vacancy + held, ..rules };
    let ease = ease(c, st);
    let rate = market_rate(c);
    let new_fixed = fixed_rate(c);
    let own_rate = (rate - rules.subsidy).max(0.0);
    let expected = c.econ.x.expected;
    let trend = pace(&c.econ.x);
    let usual = (12.0 * trend).exp_m1();
    let x = &c.econ.x;
    let real = (fisher(own_rate, expected) - x.homes.rate0).clamp(-0.08, 0.12);
    let mood = 1.0 + 0.8 * (c.econ.m.consumer_confidence - 0.5);
    let build_cost = c.econ.price[st.id.construction] / x.homes.cost0.max(1e-9);
    let worse = (c.econ.m.unemployment - x.homes.calm).max(0.0);
    let income_now: Vec<f64> = c.regions.iter().map(|r| r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / r.pop.total().max(1e-6) / r.econ.home.income0.max(1e-12)).collect();
    let squeeze: Vec<f64> = c.regions.iter().zip(&income_now).map(|(r, i)| { let b = burden(c, own_rate, r.econ.home.price, *i); (rules.limit / b.max(0.02)).clamp(0.25, 1.0) }).collect();
    let nation = c.population().max(1e-9);
    let fill = c.econ.x.fill[st.id.construction];
    let yield_gap = (c.econ.price[st.id.housing] / c.econ.x.price0[st.id.housing].max(1e-9) / c.econ.x.cost[st.id.i_real_estate].max(1e-9)).max(0.05).ln().clamp(-0.6, 0.15);
    let public = rules.public * c.econ.m.gdp * crate::fiscal::paid(&c.econ.x) / 12.0;
    let fear = crime_rules(d).flight.homes;
    let (mut aims, mut heft, mut speed) = ([0.0; AIMS.len()], 0.0, 0.0);
    let Country { regions, econ, why, .. } = c;
    let Econ { ledger, bank, gov, loans, bad_loans, x, .. } = econ;
    let (bank, gov) = (*bank, *gov);
    let (mut made, mut lost, mut helped, mut taxed, mut covered) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, r) in regions.iter_mut().enumerate() {
        if r.occupied_by.is_some() { continue; }
        let people = r.pop.total().max(1e-6);
        let damage = r.damage;
        let danger = r.pop.crime;
        let accs: Vec<Acc> = r.groups.iter().map(|g| g.acc).collect();
        let sizes: Vec<f64> = r.groups.iter().map(|g| g.size).collect();
        let e = &mut r.econ;
        let earned: f64 = e.steady.iter().map(|v| v.max(0.0)).sum::<f64>().max(1e-9);
        let mut given = [0.0; 10];
        let h = &mut e.home;
        let started = h.count * BUILD / 12.0 * h.built.max(0.0) * fill.clamp(0.0, 1.0) + public * people / nation / (0.7 * h.base * build_cost).max(1e-9);
        h.pipeline.push(started);
        let done = h.pipeline.remove(0);
        h.count = (h.count + done + h.extra - h.count * (WEAR / 12.0 + 0.01 * damage)).max(people * 0.05);
        h.extra = 0.0;
        h.started = started;
        h.done = done;
        let space = (h.count / people / h.space0.max(1e-9)).max(0.05) * (1.0 + 1.6 * rules.vacancy);
        let level = income_now[n].max(0.02);
        let gate = squeeze[n];
        h.strain = (h.price / level).max(1e-3).ln();
        let wish = level.ln() - 1.4 * (space.ln() - h.drift) - 3.5 * real + 0.6 * (ease * gate).max(0.05).ln() + 0.9 * (h.hope - usual).clamp(-0.12, 0.15) - 2.5 * worse - 5.0 * h.distress - 1.5 * rules.vacancy - x.homes.over - fear * danger.risen().ln();
        let parts = [level.ln(), -1.4 * (space.ln() - h.drift), -3.5 * real + 0.6 * (ease * gate).max(0.05).ln(), 0.9 * (h.hope - usual).clamp(-0.12, 0.15), -2.5 * worse - 5.0 * h.distress, -1.5 * rules.vacancy - x.homes.over, -fear * danger.risen().ln()];
        let size = h.count * h.base;
        for (a, v) in aims.iter_mut().zip(parts) { *a += size * v; }
        heft += size;
        h.drift += (BUILD - WEAR) / 12.0;
        let gap = wish - h.price.max(1e-9).ln();
        let push = 0.045 * gap.clamp(-0.6, 0.6);
        let loose = if push < 0.0 { (0.25 + 8.0 * h.distress + 4.0 * worse).min(1.0) } else { 1.0 };
        if gap.abs() > 1e-9 { speed += size * push * loose / gap; }
        let step = 0.55 * (h.step - trend) + trend + push * loose;
        h.step = step.clamp(-0.035, 0.05 + trend.max(0.0));
        h.price *= h.step.exp();
        h.hope += ((12.0 * h.step).exp_m1().clamp(-0.3, 0.6) - h.hope) * 0.08;
        let q = h.price / build_cost.max(1e-9);
        h.pull = (1.1 * q.max(0.05).ln() + 2.0 * yield_gap).clamp(-1.2, 0.8).exp();
        let total: f64 = h.loans.iter().sum();
        let value = h.count * h.price * h.base;
        let appetite = (-5.0 * real).exp() * mood.max(0.2) * ease * gate * (1.0 + 2.0 * (h.hope - usual).clamp(-0.2, 0.2));
        let fresh = h.loan0 * value * (1.0 / 300.0 + trend.max(0.0) + (BUILD - WEAR) / 12.0) * appetite.clamp(0.0, 3.0);
        let fixed = x.homes.fixed;
        let refinance = if new_fixed < h.contract - 0.0075 { 0.03 } else { 0.0 };
        h.contract += (new_fixed - h.contract) * (fresh / total.max(1e-9) + refinance).clamp(0.0, 0.2);
        let ltv = total / value.max(1e-9) / h.loan0.max(1e-9);
        let under = (ltv - 1.25).max(0.0).min(1.0);
        let due = (fixed * h.contract + (1.0 - fixed) * econ.m.loan_rate - x.homes.first).max(0.0) * total / earned / 12.0;
        let fail = ((0.12 * worse + 0.06 * due) * (1.0 + 2.5 * under)).clamp(0.0, 0.12) / 12.0;
        h.distress += (fail * 12.0 - h.distress) * 0.15;
        for k in 0..10 {
            let v = h.loans[k];
            let back = ledger.retire(accs[k], v / 300.0, Flow::Repayment);
            h.loans[k] -= back;
            *loans -= back;
            let gone = h.loans[k] * fail;
            if gone > 0.0 {
                let loss = gone * (0.25 + 0.5 * under);
                let state = loss * 0.5 * rules.guarantee.min(1.0) * f64::from(u8::from(rules.down > 0.0));
                h.loans[k] -= gone;
                let mut home = gone - loss;
                let all: f64 = (0..10).map(|s| sizes[s] * SELLERS[s]).sum::<f64>().max(1e-12);
                for s in 0..10 { let q = ledger.pay(accs[s], bank, (gone - loss) * sizes[s] * SELLERS[s] / all, Flow::AssetSale); home -= q; }
                let help = ledger.pay(gov, bank, state, Flow::Bailout);
                covered += help;
                let hit = ledger.retire(bank, gone, Flow::Repayment);
                *loans -= gone;
                x.books.run.unpaid -= gone - hit;
                *bad_loans += loss + home.max(0.0) + (gone - hit).max(0.0);
                lost += loss;
            }
            let lent = ledger.issue(accs[k], fresh * h.weight[k], Flow::Loan);
            h.loans[k] += lent;
            *loans += lent;
            made += lent;
            h.aided[k] = h.aided[k] * (1.0 - 1.0 / 300.0) + if rules.subsidy > 0.0 { lent } else { 0.0 };
            if h.aided[k] > 0.0 && rules.subsidy > 0.0 { given[k] = ledger.pay(gov, accs[k], h.aided[k].min(h.loans[k]) * rules.subsidy / 12.0, Flow::SocialAid); helped += given[k]; }
        }
        let swap = 0.75 * (fresh - total / 300.0 - total * trend.max(0.0)).max(0.0);
        if swap > 0.0 {
            let all: f64 = (0..10).map(|s| sizes[s] * SELLERS[s]).sum::<f64>().max(1e-12);
            let mut pot = 0.0;
            for k in 0..10 { let v = ledger.pay(accs[k], bank, swap * h.weight[k], Flow::AssetSale); pot += v; }
            for s in 0..10 { ledger.pay(bank, accs[s], pot * sizes[s] * SELLERS[s] / all, Flow::AssetSale); }
        }
        for k in 0..10 { e.other_income[k] += given[k]; }
        if rules.vacancy > 0.0 {
            let empty = value * 0.08 * (1.0 - 6.0 * rules.vacancy).max(0.2);
            for (k, s) in [(6usize, 0.5), (4, 0.25), (3, 0.15), (8, 0.1)] { taxed += ledger.pay(accs[k], gov, empty * rules.vacancy / 12.0 * s, Flow::PropertyTax); }
        }
    }
    if heft > 0.0 {
        let (all, flats) = regions.iter().filter(|r| r.econ.home.count > 0.0).fold((0.0, 1e-12), |a, r| (a.0 + worth(r), a.1 + r.econ.home.count));
        why.follow("home.price", AIMS.into_iter().zip(aims.map(|v| v / heft)), (speed / heft / 0.45).clamp(0.0, 1.0), all / flats);
    }
    x.new_loans += made;
    x.homes.lent = made;
    x.homes.lost += lost - x.homes.lost / 12.0;
    if helped > 0.0 { x.enter("mortgage_help", -helped, Flow::SocialAid); }
    x.homes.taxed = taxed;
    x.homes.covered = covered;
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

pub fn feeling(r: &Region, k: usize, x: &EconX) -> f64 {
    let h = &r.econ.home;
    if h.count <= 0.0 { return 0.0; }
    let all: f64 = r.groups.iter().enumerate().map(|(k, g)| g.size * SELLERS[k]).sum::<f64>().max(1e-12);
    let income = r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() / r.pop.total().max(1e-6) / h.income0.max(1e-12);
    let gap = h.count * h.base * (h.price - income);
    0.03 * gap * x.homes.owners * r.groups[k].size * SELLERS[k] / all / 12.0
}

pub fn fortune(r: &Region, k: usize, x: &EconX, cash: f64) -> f64 {
    let all: f64 = r.groups.iter().enumerate().map(|(k, g)| g.size * SELLERS[k]).sum::<f64>().max(1e-12);
    (cash + worth(r) * x.homes.owners * r.groups[k].size * SELLERS[k] / all - r.groups[k].debt - r.econ.home.loans[k]).max(0.0)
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
