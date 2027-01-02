use crate::{growth::{self, Gain}, laws::{self, Law}, own::{self, FARM, TRADE}, stat::*};
use ni_core::{bargain::Bargain, prelude::*};

pub const U0: f64 = 0.82;

pub const STREET: f64 = 1.6;
const AHEAD: f64 = 26.0;
const SLACK: f64 = 0.015;
const PUMP: f64 = 0.08;
pub const FOLLOW: f64 = 0.35;
const DEAR: f64 = 2.1;

pub struct Rules { pub law: Law, pub vat: Vec<f64>, pub excise: Vec<f64>, pub cap: Vec<f64>, pub subsidy: Vec<f64>, pub legal: Vec<bool>, pub carbon: f64 }
impl Rules {
    pub fn new(st: &Stat, d: &GameData, c: &Country, date: Date) -> Self {
        let p = |k: usize| c.policies[k];
        let s = &c.econ.x.shadow;
        let effort = c.econ.x.tax_effort * (1.0 - 0.6 * s.undeclared) / (1.0 - 0.6 * s.undeclared0);
        let reach = c.econ.x.reach;
        let mut r = Rules { law: laws::read(st, d, c, date), vat: vec![0.0; st.ng], excise: vec![0.0; st.ng], cap: vec![f64::INFINITY; st.ng], subsidy: vec![0.0; st.ni], legal: st.illegal.iter().map(|x| !x).collect(), carbon: p(st.p.carbon_tax) * growth::gain(&c.econ.x, Gain::Clean) };
        if p(st.p.cannabis_legal) > 0.5 { r.legal[st.id.cannabis] = true; }
        for m in &c.measures {
            match &m.op {
                LawOp::PriceControl { good, max_price: Some(x) } => if let Some(g) = d.find_good(good) { r.cap[g.i()] = *x; },
                LawOp::Subsidy { industry, rate } => if let Some(i) = d.find_industry(industry) { r.subsidy[i.i()] = *rate; },
                _ => {}
            }
        }
        for (g, legal) in &r.law.legal { r.legal[*g] = *legal; }
        let exempt = [st.id.housing, st.id.education, st.id.healthcare, st.id.public, st.id.research, st.id.finance];
        for g in 0..st.ng {
            if !r.legal[g] || exempt.contains(&g) { continue; }
            r.vat[g] = if st.food[g] { p(st.p.vat_food) } else { p(st.p.vat) } * effort * reach[0];
            r.vat[g] *= (1.0 - c.econ.x.own.part.get(g).copied().unwrap_or(0.0)) / (1.0 - c.econ.x.own.part0.get(g).copied().unwrap_or(0.0));
            if g == st.id.motor { r.excise[g] = p(st.p.excise_fuel) * effort * reach[1]; }
            if g == st.id.alcohol || g == st.id.cigarettes || g == st.id.cannabis { r.excise[g] = p(st.p.excise_alcohol_tobacco) * effort * reach[1]; }
        }
        r
    }
}

#[inline]
pub fn consumer_price(st: &Stat, r: &Rules, price: f64, retail: f64, g: usize, street: f64) -> f64 { (price * (1.0 + street) + st.margin[g] * retail) * (1.0 + r.vat[g]) + price * r.excise[g] }

pub fn coefs(st: &Stat, d: &GameData, x: &EconX) -> Vec<Vec<(usize, f64)>> {
    (0..st.ni).map(|i| { let (land, maker) = (if st.sec[i] == Sec::Agr { growth::gain(x, Gain::Yield).sqrt() } else { 1.0 }, d.industries[i].outputs.iter().any(|o| st.energy[o.0.i()])); st.recipe(d, i, &x.intensity, x.gasless).into_iter().map(|(g, a)| (g, a / land * if g == st.id.freight { x.logistics * growth::gain(x, Gain::Haul) } else if st.energy[g] && !maker { 1.0 / growth::gain(x, Gain::Thrift) } else { 1.0 })).collect() }).collect()
}

pub fn owner_acc(st: &Stat, p: &Plant, regions: &[Region], firms: &[Firm], crime: Acc) -> Acc {
    match p.owner { Some(f) => firms[f.idx()].acc, None if st.sec[p.industry.i()] == Sec::Illegal => crime, None => regions[p.region as usize].econ.small_acc.unwrap_or(crime) }
}

pub fn counter(st: &Stat, x: &EconX) -> f64 {
    let sold = |vital: bool| (0..st.ng).filter(|g| st.margin[*g] > 0.0 && st.need[*g] > 0.0 && (!vital || st.vital[*g])).map(|g| x.gamma[g] / st.need[g] * st.margin[g]).sum::<f64>();
    let all = sold(false);
    if all > 0.0 { sold(true) / all } else { 0.0 }
}
fn shops(vital: f64, closed: f64, fill: f64, room: f64) -> [f64; 2] {
    if closed <= 0.0 || vital <= 0.0 || vital >= 1.0 { return [fill; 2]; }
    let kept = (fill / (vital + (1.0 - vital) * (1.0 - closed))).min(1.0);
    [kept, ((fill - vital * kept) / (1.0 - vital)).clamp(0.0, ((1.0 - closed) * room).min(1.0))]
}
pub fn curbed(st: &Stat, x: &EconX, k: &Curb, i: usize) -> f64 {
    if k.calm() || st.sec[i] == Sec::Illegal { return 0.0; }
    let part = if i == st.makers[st.id.retail][0].0 { k.contact * (1.0 - counter(st, x)) } else if st.contact[i] { k.contact } else if st.sec[i] == Sec::Service { k.other } else if matches!(st.sec[i], Sec::Agr | Sec::Utility) || i == st.id.i_health { 0.0 } else { k.industry };
    1.0 - (1.0 - part) * (1.0 - k.absent)
}
pub fn wired(id: &str) -> f64 { match id { "telecom_ind" | "software_ind" => 0.9, "media_ind" => 0.7, "finance_ind" => 0.5, "business_ind" => 0.4, "retail_ind" | "public_ind" | "passenger_ind" => 0.15, _ => 0.0 } }
fn shy(st: &Stat, d: &GameData, k: &Curb, g: usize) -> f64 {
    if k.calm() { return 1.0; }
    let _ = d;
    if st.makers[g].iter().any(|m| st.contact[m.0]) { 1.0 - 0.8 * k.contact } else if st.makers[g].iter().any(|m| st.sec[m.0] == Sec::Service) { 1.0 - 0.6 * k.other } else { 1.0 }
}

struct Demand { ind: Vec<f64>, own: Vec<f64>, home: Vec<f64>, publ: Vec<f64> }
struct Fills { ind: Vec<f64>, own: Vec<f64>, home: Vec<f64>, publ: Vec<f64> }

fn ration(st: &Stat, g: usize, have: f64, ind: f64, home: f64, publ: f64) -> (f64, f64, f64) {
    let total = ind + home + publ;
    if total <= 0.0 || have >= total { return (1.0, 1.0, 1.0); }
    if st.food[g] || g == st.id.gas || g == st.id.electricity {
        let k = (have / (ind + publ + 1.5 * home).max(1e-12)).max(0.0);
        let fh = (1.5 * k).min(1.0);
        let rest = if ind + publ > 0.0 { ((have - fh * home) / (ind + publ)).clamp(0.0, 1.0) } else { 1.0 };
        (rest, fh, rest)
    } else {
        let k = (have / (1.6 * ind + home + publ).max(1e-12)).max(0.0);
        let fi = (1.6 * k).min(1.0);
        let rest = if home + publ > 0.0 { ((have - fi * ind) / (home + publ)).clamp(0.0, 1.0) } else { 1.0 };
        (fi, rest, rest)
    }
}

pub fn ruled(st: &Stat, x: &EconX, g: usize) -> f64 { if g == st.id.motor && x.fuel_rule > 0.0 { x.fuel_rule } else { 1.0 } }

pub fn mark(x: &EconX, g: usize, price: f64) -> f64 { (0.02 * (1.0 - x.pool[g] / (2.0 * (x.dem[g] + x.dem_ex[g]) * price).max(1e-9))).clamp(-0.02, 0.04) }

pub fn week(st: &Stat, d: &GameData, c: &mut Country, sky: &[ni_core::model::climate::Effects], date: Date, frozen: bool) {
    let rules = Rules::new(st, d, c, date);
    let law = &rules.law;
    let fire_guard = c.policies[st.p.labor_protection];
    let pw = c.policies[st.p.public_wages];
    let strikes = 1.0 - Bargain::of(d).lost(c.society.strikes);
    let energy_sub = c.policies[st.p.subsidy_energy];
    let fuel_rule = c.policies[st.p.fuel_price];
    let kr = c.policies[st.p.corporate_tax];
    let Country { regions, firms, econ, why, .. } = c;
    let trace = why.on() && !frozen;
    let Econ { ledger, gov, fx_dealer, plants, price, x, m, supply, demand, imports, exports, loans, .. } = econ;
    let (gov, dealer) = (*gov, *fx_dealer);
    let (Some(merchant), Some(crime), Some(capex)) = (x.merchant, x.crime, x.capex) else { return };
    let (nr, ng, ni) = (regions.len(), st.ng, st.ni);
    let id = &st.id;
    if fuel_rule != ruled(st, x, id.motor) {
        let k = fuel_rule / ruled(st, x, id.motor);
        price[id.motor] *= k;
        for r in regions.iter_mut() { r.econ.price[id.motor] *= k; }
    }
    x.fuel_rule = fuel_rule;
    x.capped = rules.cap.iter().map(|v| v.is_finite()).collect();

    let mut coef = coefs(st, d, x);
    for (i, g, k) in &law.uses { for (n, v) in coef.iter_mut().enumerate() { if i.is_none_or(|i| i == n) { for e in v.iter_mut().filter(|e| e.0 == *g) { e.1 *= k; } } } }
    if !frozen { let level = 3.0 * x.cpi_now.max(1e-9); for e in coef.iter_mut().flatten().filter(|e| price[e.0] > level * x.price0[e.0]) { e.1 *= (level * x.price0[e.0] / price[e.0]).powf(0.4).max(0.25); } }
    let boost: Vec<f64> = (0..ni).map(|i| growth::boost(st, x, i)).collect();
    let curb = x.felt();
    let open: Vec<f64> = (0..ni).map(|i| (1.0 - curbed(st, x, &curb, i)) * (1.0 - x.offline * wired(&d.industries[i].id)) * (1.0 - (x.halt.get(i).copied().unwrap_or(0.0) * 12.0 / 365.25).min(1.0)) * if st.sec[i] == Sec::Illegal { 1.0 } else { 1.0 - x.sick }).collect();
    let crew: Vec<f64> = x.crew.iter().zip(&law.crew).zip(&boost).enumerate().map(|(i, ((a, b), k))| a * b / k * x.supply.staff.get(i).copied().unwrap_or(1.0)).collect();
    let lift = |i: usize| x.supply.lift.get(i).copied().unwrap_or(1.0);
    let inner: Vec<Vec<usize>> = (0..ni).map(|i| coef[i].iter().map(|c| c.0).filter(|g| d.industries[i].outputs.iter().any(|o| o.0.i() == *g)).collect()).collect();
    let public: Vec<bool> = d.industries.iter().map(|i| i.sector == "public").collect();
    let wage_ix: Vec<f64> = (0..ni).map(|i| { let s = &d.industries[i].skills; (s[0] * x.wage[0] * lift(i) + s[1] * x.wage[1] + s[2] * x.wage[2]) * if public[i] { pw } else { 1.0 } }).collect();
    let mut cap_g = vec![0.0; ng];
    let mut cap_i = vec![0.0; ni];
    let mut tfp_i = vec![0.0; ni];
    let calm = ni_core::model::climate::Effects::default();
    let air = |r: usize| sky.get(r).unwrap_or(&calm);
    let run = |p: &Plant| { let e = air(p.region as usize); law.run[p.industry.i()] * boost[p.industry.i()] * open[p.industry.i()] * match st.sky[p.industry.i()] { 3 => 0.5 + 0.5 * e.cooling as f64, 4 => e.cooling as f64, 5 => 0.35 * e.hydro as f64 + 0.4 * e.wind as f64 + 0.25 * e.solar as f64, _ => 1.0 } };
    let field = |r: usize, i: usize| { let e = air(r); match st.sky[i] { 1 => e.crops as f64, 2 => e.pasture as f64, _ => 1.0 } };
    let crop = |p: &Plant| field(p.region as usize, p.industry.i());
    let thrift = growth::gain(x, Gain::Thrift);
    let warm = |r: usize, g: usize| { let e = air(r); let (h, c) = (e.heating as f64 - 1.0, e.air_con as f64 - 1.0); let v: f64 = if g == st.id.gas { 1.0 + 0.7 * h } else if g == st.id.coal { 1.0 + 0.8 * h } else if g == st.id.electricity { 1.0 + 0.15 * h + 0.1 * c } else { 1.0 }; v.clamp(0.5, 2.5) / if st.energy[g] { thrift } else { 1.0 } };
    for p in plants.iter() {
        let i = p.industry.i();
        let k = p.capacity * regions[p.region as usize].econ.eff * run(p);
        cap_i[i] += k;
        tfp_i[i] += k * p.tfp;
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { cap_g[g.i()] += k * x.mix[i][o]; }
    }
    for i in 0..ni { tfp_i[i] = if cap_i[i] > 0.0 { tfp_i[i] / cap_i[i] } else { 1.0 }; }
    let mut need_dom = vec![0.0; ng];
    let sent_for = x.order.clone();
    let stock_g: Vec<f64> = (0..ng).map(|g| regions.iter().map(|r| r.econ.stock[g]).sum()).collect();
    for g in 0..ng {
        let dem = x.dem[g] + x.dem_ex[g];
        let (rebuild, rush) = if st.storable[g] {
            let gap = if frozen { 0.0 } else { (dem * (1.0 + st.cover[g]) - stock_g[g]) / pace(st, g) };
            let calm = gap.clamp(-0.6 * dem, 0.15 * x.dem[g]);
            let gain = (x.pd[g] / x.cost[st.makers[g][0].0].max(1e-9) - 0.9).clamp(0.0, 1.0);
            (dem * st.cover[g] * (1.0 - st.keep[g]) + calm, ((gap - calm).max(0.0) * gain).min(0.6 * dem))
        } else { (0.0, 0.0) };
        let want = (dem + rebuild).max(0.0);
        let dom = want * (1.0 - x.mu[g]) + if frozen { 0.0 } else { rush };
        let dom = if g == id.electricity && !frozen { dom.max(want - 1.2 * imports[g]) } else { dom };
        let limit = cap_g[g] * 0.97 + x.own.out.get(g).copied().unwrap_or(0.0);
        let spill = if dom > limit && x.mu[g] > 0.0 { ((dom - limit) * 0.5).min(0.3 * x.dem[g]) } else { 0.0 };
        x.order[g] = if x.mu[g] > 0.0 { want * x.mu[g] + spill } else { 0.0 };
        need_dom[g] = dom;
    }
    let work = own::plan(st, d, x, regions, &need_dom, &cap_g, &open, &field, frozen);
    let market: Vec<f64> = (0..ng).map(|g| (work.out[g] - regions.iter().map(|r| r.econ.own.eaten.get(g).copied().unwrap_or(0.0)).sum::<f64>()).max(0.0)).collect();
    for (_, i) in own::list(d).filter(|v| v.0 == TRADE) { let g = d.industries[i].outputs[0].0.i(); if let Some(v) = x.own.part.get_mut(g) { *v += ((work.out[g] / need_dom[g].max(1e-12)).min(0.95) - *v) * 0.25; } }
    for (n, m) in need_dom.iter_mut().zip(&market) { *n = (*n - m).max(0.0); }
    if x.load.len() != ng { x.load = vec![1.0; ng]; }
    for g in 0..ng { let now = if cap_g[g] > 1e-12 { need_dom[g] / cap_g[g] } else { 1.0 }; x.load[g] += (now.clamp(0.0, 5.0) - x.load[g]) * if frozen { 1.0 } else { 0.25 }; }
    let unit_in: Vec<f64> = (0..ni).map(|i| coef[i].iter().map(|(g, a)| a * price[*g] * (1.0 + rules.carbon * st.carbon(*g))).sum()).collect();

    let mut util = vec![0.0; ni];
    {
        let need = need_dom[id.electricity];
        let real: [f64; 4] = std::array::from_fn(|k| cap_i[id.power[k]] * x.grip[k].clamp(0.2, 1.0));
        let base: f64 = (2..4).map(|k| real[k] * x.dispatch[k]).sum();
        let left = (need - base).max(0.0);
        let w: Vec<f64> = (0..2).map(|k| real[k] * x.dispatch[k] * (-(unit_in[id.power[k]] / price[id.electricity].max(1e-6) - x.fuel_ref[k]) * 3.0).exp()).collect();
        let sum: f64 = w.iter().sum();
        let mut over = 0.0;
        for k in 0..2 { let i = id.power[k]; if real[k] > 0.0 && sum > 0.0 { let u = left * w[k] / sum / real[k]; util[i] = u.min(0.95); over += (u - util[i]) * real[k]; } }
        for k in 0..2 { let i = id.power[k]; if over > 0.0 && real[k] > 0.0 { let add = over.min((0.95 - util[i]) * real[k]); util[i] += add / real[k]; over -= add; } }
        let stretch = if over > 1e-12 || sum <= 0.0 { 1.08 } else { 1.0 };
        for k in 2..4 { let i = id.power[k]; util[i] = if need > 0.0 { (x.dispatch[k] * (need / base.max(1e-9)).min(1.0) * stretch).min(1.0) } else { 0.0 }; }
    }
    for i in 0..ni {
        if id.power.contains(&i) || cap_i[i] <= 0.0 { continue; }
        let (mut u, mut all) = (0.0, 0.0);
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { if cap_g[g.i()] > 0.0 { let w = x.mix[i][o] * x.pd[g.i()].powi(2); u += w * need_dom[g.i()] / cap_g[g.i()]; all += w; } }
        let u = if all > 0.0 { u / all } else { 0.0 };
        let var = unit_in[i] + crew[i] * x.pay[i] * wage_ix[i] / tfp_i[i].max(1e-9);
        let income: f64 = d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| x.mix[i][o] * x.pd[g.i()] * (0.5 + 0.5 * x.payout[g.i()])).sum::<f64>() * (1.0 + rules.subsidy[i]);
        let gate = if public[i] { 1.0 } else { (1.0 + ((income - var) / income.max(1e-9)) * 4.0).clamp(0.15, 1.0) };
        util[i] = u.clamp(0.0, 1.0) * gate;
        if !frozen && st.wells.contains(&i) && let Some(usual) = x.run0.get(i) {
            let g = st.makers.iter().position(|m| m.first().is_some_and(|m| m.0 == i)).unwrap_or(id.crude);
            let dear = (x.pd[g] / (x.price0[g] * if x.cpi_now > 0.0 { x.cpi_now } else { m.cpi })).max(1.0);
            util[i] = util[i].min(usual * (1.0 + x.swing) * dear.powf(PUMP));
        }
    }

    let mut employed = vec![0.0; nr];
    for p in plants.iter() { employed[p.region as usize] += p.workers; }
    for (e, r) in employed.iter_mut().zip(regions.iter()) { *e += r.econ.works; }
    let mut want_hire = vec![0.0; nr];
    let mut plan: Vec<f64> = Vec::with_capacity(plants.len());
    for p in plants.iter() {
        let i = p.industry.i();
        let q = p.capacity * regions[p.region as usize].econ.eff * run(p) * util[i];
        plan.push(q);
        let need = q * crew[i] / p.tfp.max(1e-6);
        if need > p.workers { want_hire[p.region as usize] += (need - p.workers).min(p.workers * 0.05 + need * 0.05); }
    }
    let friction = x.friction.max(0.005);
    let ready: Vec<[f64; 3]> = (0..nr).map(|r| { let e = &regions[r].econ; let idle = e.labor - employed[r] - e.own.people[0] - e.own.people[1]; own::hires(d, &regions[r], x.month_wages * e.wage_rel.max(0.1) / m.cpi.max(1e-9), want_hire[r], idle, 0.25 * (idle - friction * e.labor)) }).collect();
    let hire: Vec<f64> = (0..nr).map(|r| { let free = ready[r].iter().sum::<f64>(); if want_hire[r] > free && want_hire[r] > 0.0 { free / want_hire[r] } else { 1.0 } }).collect();
    let hire = if frozen { vec![1.0; nr] } else { hire };
    x.vacancies = x.vacancies * 0.9 + 0.1 * want_hire.iter().zip(&hire).map(|(w, h)| w * (1.0 - h)).sum::<f64>() / employed.iter().sum::<f64>().max(1e-9);
    let mut need_firm = vec![0.0; firms.len()];
    let mut need_small = vec![0.0; nr];
    let mut wages: Vec<f64> = Vec::with_capacity(plants.len());
    for (p, q) in plants.iter_mut().zip(plan.iter_mut()) {
        let (i, r) = (p.industry.i(), p.region as usize);
        let need = *q * crew[i] / p.tfp.max(1e-6);
        if need > p.workers { p.workers += (need - p.workers).min(p.workers * 0.03 + need * 0.03) * hire[r]; } else { p.workers -= (p.workers - need) * if regions[r].econ.eff <= 0.0 { 1.0 } else { (0.035 - 0.025 * fire_guard) * (1.0 - 0.9 * x.shield[0] * f64::from(u8::from(open[i] < 0.999))) }; }
        *q = q.min(p.workers * p.tfp / crew[i].max(1e-12) * 1.12 * strikes);
        let w = p.workers * x.pay[i] * wage_ix[i] * regions[r].econ.wage_rel;
        wages.push(w);
        if open[i] < 0.999 && x.shield != [0.0; 2] && regions[r].econ.eff > 0.0 && st.sec[i] != Sec::Illegal {
            let idle = if p.workers > 0.0 { (1.0 - need / p.workers).clamp(0.0, 1.0 - open[i]) } else { 0.0 };
            let lost = p.capacity * (1.0 - open[i]) * x.run0.get(i).copied().unwrap_or(0.8) * x.margin0[i].max(0.0) * m.cpi;
            let acc = match p.owner { Some(f) => Some(firms[f.idx()].acc), None => regions[r].econ.small_acc };
            if let Some(a) = acc { ledger.pay(gov, a, w * idle * x.shield[0] + lost * x.shield[1], Flow::Bailout); }
        }
        let cost = w + *q * unit_in[i];
        match p.owner { Some(f) => need_firm[f.idx()] += cost, None if st.sec[i] != Sec::Illegal => need_small[r] += cost, _ => {} }
    }
    if !frozen {
        let mut now = vec![0.0; nr];
        for p in plants.iter() { now[p.region as usize] += p.workers; }
        for r in 0..nr {
            let (more, pool) = ((now[r] - employed[r]).max(0.0), ready[r].iter().sum::<f64>().max(1e-12));
            if regions[r].occupied_by.is_some() { own::hold(&mut regions[r].econ.own); continue; }
            let e = &mut regions[r].econ;
            for k in 0..2 { e.own.people[k] = (e.own.people[k] - more * ready[r][k + 1] / pool).max(0.0); }
            let (room, held) = ((e.labor - now[r]).max(0.0), e.own.people[0] + e.own.people[1]);
            if held > room { e.own.people.iter_mut().for_each(|v| *v *= room / held); }
        }
    }
    let credit = x.credit;
    let mut new_loans = 0.0;
    let mut lack = |acc: Acc, need: f64, profit: f64, debt: &mut f64, ledger: &mut Ledger| -> f64 {
        let have = ledger.balance(acc);
        if need <= have || need <= 0.0 { return 1.0; }
        let room = ((need * 26.0 + 4.0 * profit.max(0.0)) * credit - *debt).max(0.0);
        let got = ledger.issue(acc, (need - have).min(room), Flow::Loan);
        *debt += got;
        new_loans += got;
        ((have + got) / need).clamp(0.0, 1.0)
    };
    let ok_firm: Vec<f64> = firms.iter_mut().zip(&need_firm).map(|(f, n)| if f.bankrupt { 0.0 } else { lack(f.acc, *n, f.profit_y, &mut f.debt, ledger) }).collect();
    let ok_small: Vec<f64> = regions.iter_mut().zip(&need_small).map(|(r, n)| match r.econ.small_acc { Some(a) => lack(a, *n, r.econ.small_avg.profit() * 12.0, &mut r.econ.small_debt, ledger), None => 1.0 }).collect();
    x.new_loans += new_loans;
    *loans += new_loans;
    let mut called = [0.0; 4];
    for p in plants.iter() { if let Some(k) = id.power.iter().position(|v| *v == p.industry.i()) { called[k] += p.capacity * regions[p.region as usize].econ.eff * run(p) * util[p.industry.i()]; } }
    for (p, q) in plants.iter().zip(plan.iter_mut()) { *q *= match p.owner { Some(f) => ok_firm[f.idx()], None => if st.sec[p.industry.i()] == Sec::Illegal { 1.0 } else { ok_small[p.region as usize] } }; }
    if !frozen {
        let mut sent = [0.0; 4];
        for (p, q) in plants.iter().zip(&plan) { if let Some(k) = id.power.iter().position(|v| *v == p.industry.i()) { sent[k] += q; } }
        for k in 0..4 { if called[k] > 1e-12 { x.grip[k] += ((sent[k] / called[k]).clamp(0.0, 1.0) - x.grip[k]) * 0.3; } }
    }

    let mut dm = Demand { ind: vec![0.0; nr * ng], own: vec![0.0; nr * ng], home: vec![0.0; nr * ng], publ: vec![0.0; nr * ng] };
    let mut offer = vec![0.0; ng];
    let mut service_top: Vec<f64> = vec![0.0; plants.len()];
    for (n, (p, q)) in plants.iter().zip(&plan).enumerate() {
        let (i, r) = (p.industry.i(), p.region as usize);
        for (g, a) in &coef[i] { dm.ind[r * ng + g] += a * q; if inner[i].contains(g) { dm.own[r * ng + g] += a * q; } }
        if st.storable[d.industries[i].outputs[0].0.i()] { continue; }
        let top = if id.power.contains(&i) { *q * 1.06 } else { (p.capacity * regions[r].econ.eff).min(p.workers * p.tfp / crew[i].max(1e-12) * 1.2 * strikes) } * x.infeed[i];
        service_top[n] = top;
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { offer[g.i()] += top * x.mix[i][o]; }
    }
    for r in 0..nr { for (_, i) in own::list(d) {
        let y = work.made[r * ni + i];
        if y <= 0.0 { continue; }
        for (g, a) in &coef[i] { dm.ind[r * ng + g] += a * y * own::inputs(d, i); }
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { if !st.storable[g.i()] { offer[g.i()] += y * x.mix[i][o]; } }
    } }
    let mut barn = vec![0.0; nr * ng];
    let mut eaten = vec![0.0; nr * ng];
    for r in 0..nr { for (_, i) in own::list(d).filter(|v| v.0 == FARM) { let y = work.made[r * ni + i]; if y > 0.0 { for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { barn[r * ng + g.i()] += y * x.mix[i][o]; } } } }
    let free: Vec<bool> = regions.iter().map(|r| r.occupied_by.is_none()).collect();
    let pop: Vec<f64> = regions.iter().zip(&free).map(|(r, f)| if *f { r.pop.total() } else { 0.0 }).collect();
    let pop_all: f64 = pop.iter().sum::<f64>().max(1e-9);
    let capex_all: f64 = regions.iter().map(|r| r.econ.capex).sum();
    let mut inv_units = vec![0.0; ng];
    for g in 0..ng {
        inv_units[g] = x.capex_plan[g] / price[g].max(1e-6);
        let (k, v) = (inv_units[g], x.gov_plan[g] / price[g].max(1e-6));
        if k > 0.0 || v > 0.0 { for r in 0..nr { dm.publ[r * ng + g] += v * pop[r] / pop_all + k * if capex_all > 0.0 { regions[r].econ.capex / capex_all } else { pop[r] / pop_all }; } }
    }
    for (g, u) in &x.extra_use { dm.publ[*g as usize] += u; }
    let haul_price = price[id.freight].max(0.2 * x.price0[id.freight] * m.cpi).max(1e-6);
    let freight_abroad: f64 = x.import_freight.iter().sum::<f64>() / haul_price;
    x.freight_abroad += (freight_abroad - x.freight_abroad) * 0.4;
    for r in 0..nr { dm.publ[r * ng + id.freight] += freight_abroad * pop[r] / pop_all; }

    let beta = own::tastes(st, d, x);
    let buys: Vec<usize> = (0..ng).filter(|g| x.beta[*g] > 0.0 || x.gamma[*g] > 0.0).collect();
    let nb = buys.len();
    let street: Vec<f64> = buys.iter().map(|g| if st.illegal[*g] && !rules.legal[*g] { x.shadow.markup[*g] } else { 0.0 }).collect();
    let mut want_hh: Vec<f64> = vec![0.0; nr * 10 * nb];
    let mut pc = vec![0.0; nr * nb];
    let mut secret: Vec<f64> = if law.hidden.iter().any(|v| *v > 0.0) { vec![0.0; nr * 10 * nb] } else { vec![] };
    for r in 0..nr {
        if !free[r] { continue; }
        let rp = &regions[r].econ.price;
        let (mut gamma_cost, mut food_cost) = (0.0, 0.0);
        for (b, g) in buys.iter().enumerate() {
            let q = consumer_price(st, &rules, rp[*g], rp[id.retail], *g, street[b]);
            pc[r * nb + b] = q;
            gamma_cost += x.gamma[*g] * warm(r, *g) * q;
            if st.food[*g] { food_cost += x.gamma[*g] * q; }
        }
        for k in 0..10 {
            let n = regions[r].groups[k].size;
            if n <= 1e-9 { continue; }
            let own_table = |g: usize| if k == own::WHO[FARM] && st.food[g] { barn[r * ng + g] / n } else { 0.0 };
            let gift: f64 = buys.iter().enumerate().map(|(b, g)| own_table(*g).min(x.gamma[*g]) * pc[r * nb + b]).sum();
            let per = regions[r].econ.plan[k].min(ledger.balance(regions[r].groups[k].acc)).max(0.0) / n + gift;
            let mut dish: Vec<[f64; 2]> = Vec::with_capacity(nb);
            for (b, g) in buys.iter().enumerate() {
                let habit = x.homes.tilt.get(*g).copied().unwrap_or(1.0);
                let need = x.gamma[*g] * warm(r, *g);
                let one = if per >= gamma_cost { need + beta[*g] * (per - gamma_cost) / pc[r * nb + b].max(1e-9) }
                    else if st.food[*g] { need * (per / food_cost.max(1e-12)).min(1.0) }
                    else { need * ((per - food_cost).max(0.0) / (gamma_cost - food_cost).max(1e-12)) };
                let whole = one * habit;
                let home = whole.min(own_table(*g));
                dish.push([whole - home, home]);
            }
            if !frozen { table(st, d, &buys, &pc[r * nb..(r + 1) * nb], &x.gamma, regions[r].econ.fed0[k], &own_table, &mut dish); }
            for (b, g) in buys.iter().enumerate() {
                eaten[r * ng + g] += dish[b][1] * n;
                let full = dish[b][0] * n;
                let q = full * law.want[*g] * shy(st, d, &curb, *g);
                if law.hidden[*g] > 0.0 { let v = full * law.hidden[*g]; secret[(r * 10 + k) * nb + b] = v; }
                want_hh[(r * 10 + k) * nb + b] = q;
                dm.home[r * ng + g] += q;
                dm.home[r * ng + id.retail] += q * st.margin[*g];
            }
        }
    }

    let mut fl = Fills { ind: vec![1.0; nr * ng], own: vec![1.0; nr * ng], home: vec![1.0; nr * ng], publ: vec![1.0; nr * ng] };
    let mut out_t = vec![0.0; nr];
    let mut in_t = vec![0.0; nr];
    for g in 0..ng {
        let claim: Vec<f64> = (0..nr).map(|r| dm.ind[r * ng + g] + dm.home[r * ng + g] + dm.publ[r * ng + g]).collect();
        let total: f64 = claim.iter().sum();
        let ex_want = x.ex_order[g];
        let ex;
        if st.storable[g] {
            let s: f64 = stock_g[g];
            if nr > 1 && s > 0.0 {
                let want: Vec<f64> = (0..nr).map(|r| claim[r] + regions[r].econ.demand[g] * st.cover[g].max(0.3) + 1e-12).collect();
                let k = s / want.iter().sum::<f64>();
                let mut up = 0.0;
                let mut down = 0.0;
                let gap: Vec<f64> = (0..nr).map(|r| {
                    let reach = if free[r] { (0.85 * regions[r].econ.transport.min(1.0) * (1.0 - 0.8 * regions[r].damage) * (0.85 + 0.15 * air(r).river as f64)).clamp(0.02, 1.0) } else { 0.0 };
                    let v = (want[r] * k - regions[r].econ.stock[g]) * reach;
                    if v > 0.0 { up += v } else { down -= v }
                    v
                }).collect();
                let mv = up.min(down);
                if mv > 0.0 {
                    let mut taken = 0.0;
                    for r in 0..nr { if gap[r] < 0.0 { let v = (-gap[r] * mv / down).min(regions[r].econ.stock[g]); regions[r].econ.stock[g] -= v; out_t[r] += v * st.tonnes[g]; taken += v; } }
                    for r in 0..nr { if gap[r] > 0.0 { let v = gap[r] / up * taken; regions[r].econ.stock[g] += v; in_t[r] += v * st.tonnes[g]; } }
                }
            }
            let fill = if total + ex_want > 0.0 { (s / (total + ex_want)).min(1.0) } else { 1.0 };
            ex = ex_want * fill;
            let after = if s > 0.0 { ((s - ex) / s).max(0.0) } else { 0.0 };
            for r in 0..nr {
                let have = regions[r].econ.stock[g] * after;
                regions[r].econ.stock[g] = have;
                let k = r * ng + g;
                (fl.ind[k], fl.home[k], fl.publ[k]) = ration(st, g, have, dm.ind[k], dm.home[k], dm.publ[k]);
            }
        } else {
            let have = offer[g] + x.import_qty[g];
            let fill = if total + ex_want > 0.0 { (have / (total + ex_want)).min(1.0) } else { 1.0 };
            ex = ex_want * fill;
            let sum = |v: &[f64]| (0..nr).map(|r| v[r * ng + g]).sum::<f64>();
            let (fi, fh, fp) = ration(st, g, have - ex, sum(&dm.ind), sum(&dm.home), sum(&dm.publ));
            for r in 0..nr {
                let e = &regions[r];
                let grid = if g == id.electricity { (e.econ.power * (1.0 - 0.7 * e.damage) / (1.0 - 0.7 * e.econ.damage0) * crate::havoc::wired(x, r)).clamp(0.0, 1.0) } else { 1.0 };
                let k = r * ng + g;
                (fl.ind[k], fl.home[k], fl.publ[k]) = (fi * grid, fh * grid, fp * grid);
            }
        }
        x.ex_out[g] = ex;
        x.book.exported[g] += ex;
        x.ex_fill[g] = if ex_want > 0.0 { ex / ex_want } else { 1.0 };
    }
    for g in 0..ng {
        for r in 0..nr {
            let k = r * ng + g;
            if dm.own[k] <= 0.0 { fl.own[k] = fl.ind[k]; continue; }
            let have = fl.ind[k] * dm.ind[k];
            fl.own[k] = (have / dm.own[k]).min(1.0);
        }
    }
    let rest: Vec<f64> = (0..nr * ng).map(|k| { let other = dm.ind[k] - dm.own[k]; if dm.own[k] > 0.0 && other > 1e-12 { ((fl.ind[k] * dm.ind[k] - fl.own[k] * dm.own[k]) / other).clamp(0.0, 1.0) } else { fl.ind[k] } }).collect();
    for r in 0..nr { regions[r].econ.shipped = [out_t[r] / 1000.0, in_t[r] / 1000.0]; }

    let mut used = vec![0.0; nr * ng];
    let mut feed = vec![(0.0, 0.0); ni];
    let mut out_plan: Vec<f64> = Vec::with_capacity(plants.len());
    let mut costs: Vec<(f64, f64, f64)> = Vec::with_capacity(plants.len());
    for (n, p) in plants.iter_mut().enumerate() {
        let (i, r) = (p.industry.i(), p.region as usize);
        let q = plan[n];
        let part = |g: usize| if inner[i].contains(&g) { fl.own[r * ng + g] } else { rest[r * ng + g] };
        let mut f = 1.0f64;
        for (g, a) in &coef[i] { let v = part(*g); if *a > 1e-6 && v < 0.9999 { f = f.min(1.0 - (1.0 - v) * st.crit[*g]); } }
        feed[i].0 += q * f;
        feed[i].1 += q;
        let (mut cost, mut fuel, mut co2) = (0.0, 0.0, 0.0);
        let acc = owner_acc(st, p, regions, firms, crime);
        let total: f64 = coef[i].iter().map(|(g, a)| a * q * f.min(part(*g)) * regions[r].econ.price[*g]).sum();
        let paid = ledger.pay(acc, merchant, total, Flow::Intermediate);
        let pr = if total > 0.0 { paid / total } else { 0.0 };
        for (g, a) in &coef[i] {
            let u = a * q * f.min(part(*g));
            if u <= 0.0 { continue; }
            used[r * ng + g] += u;
            let v = u * regions[r].econ.price[*g] * pr;
            x.pool[*g] += v;
            if st.energy[*g] { fuel += v; co2 += u * st.carbon(*g) * price[*g] * rules.carbon; } else { cost += v; }
        }
        if co2 > 0.0 { co2 = ledger.pay(acc, gov, co2, Flow::CarbonTax); }
        costs.push((cost, fuel, co2));
        out_plan.push(q * f * crop(p));
        let s = &d.industries[i].skills;
        let low = x.supply.lift.get(i).copied().unwrap_or(1.0);
        let sum = s[0] * x.wage[0] * low + s[1] * x.wage[1] + s[2] * x.wage[2];
        let mut done = 0.0;
        for k in 0..3 {
            let part = wages[n] * s[k] * x.wage[k] * if k == 0 { low } else { 1.0 } / sum * if k == 2 && !public[i] { 1.0 - law.top } else { 1.0 };
            for (gk, share) in st.pay_to[i][k].iter().enumerate() { if *share > 0.0 { let v = ledger.pay(acc, regions[r].groups[gk].acc, part * share, Flow::Wages); regions[r].econ.earned[gk] += v; done += v; } }
        }
        wages[n] = done;
        p.utilization = if p.capacity > 0.0 { q * f / p.capacity / boost[i] } else { 0.0 };
    }
    let mut own_cost = vec![0.0; nr * ni];
    let mut fed_in = vec![(0.0, 0.0); ni];
    for r in 0..nr { for (k, i) in own::list(d) {
        let (y, part) = (work.made[r * ni + i], own::inputs(d, i));
        if y <= 0.0 { continue; }
        let mut f = 1.0f64;
        for (g, a) in &coef[i] { let v = rest[r * ng + g]; if *a > 1e-6 && v < 0.9999 { f = f.min(1.0 - (1.0 - v) * st.crit[*g]); } }
        let acc = regions[r].groups[own::WHO[k]].acc;
        let total: f64 = coef[i].iter().map(|(g, a)| a * y * part * f.min(rest[r * ng + g]) * regions[r].econ.price[*g]).sum();
        let paid = ledger.pay(acc, merchant, total, Flow::Intermediate);
        let pr = if total > 0.0 { paid / total } else { 0.0 };
        for (g, a) in &coef[i] { let u = a * y * part * f.min(rest[r * ng + g]); used[r * ng + g] += u; x.pool[*g] += u * regions[r].econ.price[*g] * pr; }
        own_cost[r * ni + i] = paid;
        fed_in[i].0 += y * (1.0 - (1.0 - f) * part);
        fed_in[i].1 += y;
    } }
    if x.own.feed.len() != ni { x.own.feed = vec![1.0; ni]; }
    if !frozen { for i in 0..ni { if fed_in[i].1 > 0.0 { x.own.feed[i] += (fed_in[i].0 / fed_in[i].1 - x.own.feed[i]) * 0.6; } } }
    for i in 0..ni { if feed[i].1 > 0.0 { x.infeed[i] += (feed[i].0 / feed[i].1 - x.infeed[i]) * 0.6; } }

    let vital: Vec<f64> = (0..nr).map(|r| { let (mut a, mut n) = (0.0, 0.0); for k in 0..10 { for (b, g) in buys.iter().enumerate() { let q = want_hh[(r * 10 + k) * nb + b] * st.margin[*g]; n += q; if st.vital[*g] { a += q; } } } if n > 0.0 { a / n } else { 0.0 } }).collect();
    let room = { let asked: f64 = (0..nr).map(|r| dm.ind[r * ng + id.retail] + dm.home[r * ng + id.retail] + dm.publ[r * ng + id.retail]).sum(); (cap_g[id.retail] + work.out[id.retail]) / (1.0 - curb.contact * (1.0 - counter(st, x))) / asked.max(1e-12) };
    let (mut cpi_num, mut cpi_den, mut street_money, mut core) = (0.0, 0.0, 0.0, (0.0, 0.0));
    let mut hidden_money = 0.0;
    let mut sold_g = vec![[0.0; 2]; if trace { ng } else { 0 }];
    let mut units = vec![0.0; if secret.is_empty() { 0 } else { ng }];
    for r in 0..nr {
        let pr = regions[r].econ.price[id.retail];
        let [kept, other] = shops(vital[r], curb.contact, fl.home[r * ng + id.retail], room);
        for k in 0..10 {
            let acc = regions[r].groups[k].acc;
            let (mut goods, mut vat, mut exc, mut cut, mut food) = (0.0, 0.0, 0.0, 0.0, 0.0);
            let row = (r * 10 + k) * nb;
            if k == own::WHO[FARM] && free[r] {
                food += buys.iter().map(|g| eaten[r * ng + g] * st.kcal[*g]).sum::<f64>();
                let (n, e) = (regions[r].groups[k].size, &mut regions[r].econ);
                let now = if n > 1e-9 { food / n } else { 0.0 };
                e.own.fed += (now - e.own.fed) * if frozen || e.own.fed <= 0.0 { 1.0 } else { 0.15 };
            }
            for (b, g) in buys.iter().enumerate() {
                let q = want_hh[row + b] * fl.home[r * ng + g] * if st.margin[*g] <= 0.0 || *g == id.retail { 1.0 } else if st.vital[*g] { kept } else { other };
                if q <= 0.0 { want_hh[row + b] = 0.0; continue; }
                want_hh[row + b] = q;
                food += q * st.kcal[*g];
                let (v, s) = (q * regions[r].econ.price[*g], q * st.margin[*g] * pr);
                goods += v + s;
                cut += v * street[b];
                vat += (v + s) * rules.vat[*g];
                exc += v * rules.excise[*g];
                if trace && !st.illegal[*g] { sold_g[*g][0] += q * pc[r * nb + b]; sold_g[*g][1] += q * x.cpi_base[*g]; }
                if !st.illegal[*g] { cpi_num += q * pc[r * nb + b]; cpi_den += q * x.cpi_base[*g]; if !st.food[*g] && !st.energy[*g] { core.0 += q * pc[r * nb + b]; core.1 += q * x.cpi_base[*g]; } }
            }
            let (n, e) = (regions[r].groups[k].size, &mut regions[r].econ);
            if n > 1e-9 && free[r] { let now = food / n; e.fed[k] += (now - e.fed[k]) * if frozen || e.fed[k] <= 0.0 { 1.0 } else { 0.15 }; }
            if !secret.is_empty() {
                let mut sold = 0.0;
                for (b, g) in buys.iter().enumerate() { let q = secret[row + b]; if q > 0.0 { sold += q * regions[r].econ.price[*g] * STREET; units[*g] += q; } }
                let paid = ledger.pay(acc, crime, sold, Flow::Crime);
                regions[r].econ.spent[k] += paid;
                hidden_money += paid;
            }
            if goods <= 0.0 { continue; }
            let a = ledger.pay(acc, merchant, goods, Flow::Consumption);
            let part = a / goods;
            for (b, g) in buys.iter().enumerate() {
                let q = want_hh[row + b];
                if q <= 0.0 { continue; }
                used[r * ng + g] += q;
                used[r * ng + id.retail] += q * st.margin[*g];
                let (v, s) = (q * regions[r].econ.price[*g] * part, q * st.margin[*g] * pr * part);
                x.pool[*g] += v;
                x.pool[id.retail] += s;
                if !st.illegal[*g] { x.final_use[0] += v + s; }
            }
            let tax = ledger.pay(acc, gov, vat, Flow::Vat) + ledger.pay(acc, gov, exc, Flow::Excise);
            let s = ledger.pay(acc, crime, cut, Flow::Crime);
            x.final_use[0] += tax;
            x.product_tax += tax;
            street_money += s;
            regions[r].econ.spent[k] += a + tax + s;
        }
    }
    if trace { let premium: Vec<(usize, f64)> = buys.iter().copied().zip(street.iter().copied()).collect(); crate::why::shop(why, st, &rules, price, &premium, &sold_g); }
    x.shadow.revenue += street_money + hidden_money;
    x.shadow.banned += (hidden_money * 4.0 - x.shadow.banned) * 0.25;
    if x.shadow.black_market.len() == ng { for (g, q) in units.iter().enumerate() { if law.hidden[g] > 0.0 { x.shadow.black_market[g] = *q; } } }
    let powered = [id.electricity, id.gas, id.motor];
    let relief = if frozen { 1.0 } else { (1.0 - x.energy_sub) / (1.0 - x.energy_sub0) };
    let turnover: f64 = powered.iter().map(|g| x.dem[*g] * price[*g]).sum::<f64>() / relief;
    x.energy_sub = 0.0;
    if energy_sub > 0.0 && turnover > 0.0 {
        let v = energy_sub * m.gdp / WEEKS_PER_YEAR * crate::fiscal::paid(x);
        for g in powered { let q = ledger.pay(gov, merchant, v * x.dem[g] * price[g] / relief / turnover, Flow::Subsidy); x.pool[g] += q; x.product_tax -= q; }
        x.energy_sub = (v / turnover).min(0.8);
    }
    if frozen { x.energy_sub0 = x.energy_sub; }
    x.fuel_gap = [0.0; 2];
    if fuel_rule < 1.0 {
        let gap = x.dem[id.motor] * price[id.motor] * (1.0 / fuel_rule - 1.0);
        let wells = d.industry("oil_extraction").i();
        let own = (x.output[wells] / (x.dem[id.motor] + x.dem_ex[id.motor]).max(1e-12)).min(1.0);
        let all: f64 = plants.iter().filter(|p| p.industry.i() == wells).map(|p| p.capacity * p.utilization).sum();
        for p in plants.iter().filter(|p| p.industry.i() == wells && all > 0.0) {
            let paid = ledger.pay(owner_acc(st, p, regions, firms, crime), merchant, gap * own * p.capacity * p.utilization / all, Flow::Subsidy);
            match p.owner { Some(f) => firms[f.idx()].pnl.other += paid, None => { let e = &mut regions[p.region as usize].econ; e.small_pnl.other += paid; e.small_by[st.sec[wells] as usize] -= paid; } }
            x.ind_pnl[wells].other += paid;
            x.fuel_gap[0] += paid;
        }
        x.fuel_gap[1] = ledger.pay(gov, merchant, gap * (1.0 - own), Flow::Subsidy);
        let paid = x.fuel_gap[0] + x.fuel_gap[1];
        x.pool[id.motor] += paid;
        x.product_tax -= paid;
    }
    x.freight_fill = 0.0;
    for g in 0..ng {
        let all: f64 = (0..nr).map(|r| dm.publ[r * ng + g]).sum();
        if all <= 0.0 { continue; }
        let (mut val, mut units) = (0.0, 0.0);
        for r in 0..nr { let u = dm.publ[r * ng + g] * fl.publ[r * ng + g]; used[r * ng + g] += u; units += u; val += u * regions[r].econ.price[g]; }
        let k = val / all;
        let a = ledger.pay(gov, merchant, x.gov_plan[g] / price[g].max(1e-6) * k, Flow::GovPurchase);
        if val > 0.0 { crate::army::receive(&mut x.army, g, x.gov_plan[g], a, a * units / val); }
        x.final_use[1] += a;
        let b = ledger.pay(capex, merchant, inv_units[g] * k, Flow::Investment);
        x.final_use[2] += b;
        x.pool[g] += a + b;
        let ex: f64 = x.extra_use.iter().filter(|e| e.0 as usize == g).map(|e| e.1).sum();
        if ex > 0.0 { for (r, part) in portions(regions, |r| r.pop.total()).into_iter().enumerate() { x.pool[g] += ledger.pay(regions[r].econ.small_acc.unwrap_or(crime), merchant, ex * k * part, Flow::Intermediate); } }
        if g == id.freight { x.freight_fill = k / haul_price; x.pool[g] += freight_abroad * k; }
    }
    let mut unmet = vec![0.0; ng];
    let mut used_g = vec![0.0; ng];
    let mut sold = vec![0.0; ng];
    for g in 0..ng {
        let mut asked = 0.0;
        for r in 0..nr {
            let k = r * ng + g;
            used_g[g] += used[k];
            asked += dm.ind[k] + dm.home[k] + dm.publ[k];
            unmet[g] += dm.ind[k] * (1.0 - fl.ind[k]) + dm.home[k] * (1.0 - fl.home[k]) + dm.publ[k] * (1.0 - fl.publ[k]);
            let q = dm.ind[k] + dm.home[k] + dm.publ[k];
            let e = &mut regions[r].econ;
            e.demand[g] += (q - e.demand[g]) * 0.25;
            if st.storable[g] { e.stock[g] = (e.stock[g] - used[k]).max(0.0); }
        }
        x.book.used[g] += used_g[g];
        if st.storable[g] {
            if st.keep[g] < 1.0 { let mut lost = 0.0; for r in regions.iter_mut() { let l = r.econ.stock[g] * (1.0 - st.keep[g]); r.econ.stock[g] -= l; lost += l; } x.book.lost[g] += lost; }
        } else {
            let have = offer[g] + x.import_qty[g];
            let k = if have > 0.0 { ((used_g[g] + x.ex_out[g]) / have).min(1.0) } else { 0.0 };
            sold[g] = k;
            x.book.imported[g] += x.import_qty[g] * k;
        }
        x.dem[g] += (asked - x.dem[g]) * 0.25;
        x.dem_ex[g] += (x.ex_order[g] - x.dem_ex[g]) * 0.25;
        let fill = if asked > 0.0 { 1.0 - unmet[g] / asked } else { 1.0 };
        x.fill[g] += (fill - x.fill[g]) * 0.3;
        demand[g] += (asked + x.ex_order[g] - demand[g]) * 0.25;
    }
    let mut made_g = vec![0.0; ng];
    let mut output: Vec<f64> = Vec::with_capacity(plants.len());
    for (n, p) in plants.iter().enumerate() {
        let (i, r) = (p.industry.i(), p.region as usize);
        let mut y = 0.0;
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() {
            let g = g.i();
            let q = if st.storable[g] { let q = out_plan[n] * x.mix[i][o]; regions[r].econ.stock[g] += q; q } else { service_top[n] * x.mix[i][o] * sold[g] };
            x.book.made[g] += q;
            made_g[g] += q;
            y += q;
        }
        output.push(y);
    }

    for r in 0..nr {
        for g in 0..ng {
            let (q, e) = (barn[r * ng + g], eaten[r * ng + g]);
            if q <= 0.0 { continue; }
            regions[r].econ.stock[g] += q - e;
            x.book.made[g] += q;
            x.book.used[g] += e;
            made_g[g] += q - e;
        }
        for (_, i) in own::list(d).filter(|v| v.0 == TRADE) {
            let y = work.made[r * ni + i];
            if y <= 0.0 { continue; }
            for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() { let g = g.i(); let q = y * x.mix[i][o] * if st.storable[g] { 1.0 } else { sold[g] }; if st.storable[g] { regions[r].econ.stock[g] += q; } x.book.made[g] += q; made_g[g] += q; }
        }
        regions[r].econ.own.eaten = eaten[r * ng..(r + 1) * ng].to_vec();
    }
    x.own.out.clone_from(&market);

    let ban: Vec<f64> = (0..ng).map(|g| if rules.legal[g] || st.illegal[g] { 1.0 } else { 0.3 }).collect();
    let mut lambda = vec![1.0; ng];
    for g in 0..ng {
        let freight = x.import_freight[g] * x.freight_fill;
        let claims = x.import_bill[g] + x.import_duty[g] + freight + made_g[g] * x.pd[g] * ban[g];
        if claims <= 0.0 { continue; }
        x.pool[g] -= freight;
        let owed = claims - freight;
        let have = x.pool[g].max(0.0);
        let l = if owed <= 0.0 { 1.0 } else if have < owed { have / owed } else { 1.0 + ((have - 3.0 * owed) / owed).max(0.0) * 0.12 };
        lambda[g] = l;
        let a = ledger.pay(merchant, dealer, x.import_bill[g] * l, Flow::Import);
        let b = ledger.pay(merchant, gov, x.import_duty[g] * l, Flow::Tariff);
        x.product_tax += b;
        x.pool[g] -= a + b;
        x.payout[g] += (l - x.payout[g]) * 0.3;
    }
    x.import_bill.fill(0.0);
    x.import_duty.fill(0.0);
    x.import_freight.fill(0.0);
    let mut va = [0.0; 7];
    let (mut out_i, mut rev_i, mut var_i) = (vec![0.0; ni], vec![0.0; ni], vec![0.0; ni]);
    for (n, p) in plants.iter_mut().enumerate() {
        let (i, r) = (p.industry.i(), p.region as usize);
        let acc = owner_acc(st, p, regions, firms, crime);
        let (mut rev, mut at_price) = (0.0, 0.0);
        for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() {
            let g = g.i();
            let q = if st.storable[g] { out_plan[n] * x.mix[i][o] } else { service_top[n] * x.mix[i][o] * sold[g] };
            let v = q * x.pd[g] * ban[g];
            at_price += v;
            let paid = ledger.pay(merchant, acc, v * lambda[g], if st.illegal[g] { Flow::Crime } else { Flow::Intermediate });
            x.pool[g] -= paid;
            rev += paid;
        }
        let (cost, fuel, co2) = costs[n];
        let sub = if rules.subsidy[i] > 0.0 { ledger.pay(gov, acc, rev * rules.subsidy[i] * crate::fiscal::paid(x), Flow::Subsidy) } else if rules.subsidy[i] < 0.0 { -ledger.pay(acc, gov, -rev * rules.subsidy[i], Flow::Excise) } else { 0.0 };
        let pnl = Pnl { revenue: rev, inputs: cost, energy: fuel, wages: wages[n], carbon: co2, subsidy: sub, ..Default::default() };
        p.profit = pnl.profit();
        x.ind_pnl[i].add(&pnl);
        let sec = st.sec[i];
        match p.owner {
            Some(f) => firms[f.idx()].pnl.add(&pnl),
            None if sec != Sec::Illegal => { regions[r].econ.small_pnl.add(&pnl); regions[r].econ.small_by[sec as usize] += p.profit; }
            None => x.shadow.revenue += rev,
        }
        let add = at_price - cost - fuel;
        va[sec as usize] += add;
        if sec != Sec::Illegal { regions[r].econ.gdp_m += add; x.real_month += output[n] * x.va_base[i]; }
        if trace { if sec != Sec::Illegal { why.book.made[sec as usize] += output[n] * x.va_base[i]; } why.book.pay[sec as usize] += wages[n]; if public[i] { why.book.pay[7] += wages[n]; } }
        out_i[i] += output[n];
        rev_i[i] += at_price;
        var_i[i] += cost + fuel + wages[n] + co2;
    }
    for r in 0..nr {
        let acc = own::WHO.map(|k| regions[r].groups[k].acc);
        let (mut net, mut add) = ([0.0; 2], [0.0; 7]);
        for g in 0..ng {
            let (q, e) = (barn[r * ng + g], eaten[r * ng + g]);
            if q <= 0.0 { continue; }
            let paid = ledger.pay(merchant, acc[FARM], (q - e) * x.pd[g] * ban[g] * lambda[g], Flow::Intermediate);
            x.pool[g] -= paid;
            let kind = e * x.pd[g];
            net[FARM] += paid + kind;
            regions[r].econ.own.cash[2] += kind;
            x.final_use[0] += kind;
            add[Sec::Agr as usize] += q * x.pd[g] * ban[g];
        }
        for (k, i) in own::list(d) {
            let y = work.made[r * ni + i];
            if y <= 0.0 { continue; }
            net[k] -= own_cost[r * ni + i];
            let mut real = y;
            if k == TRADE {
                real = 0.0;
                for (o, (g, _)) in d.industries[i].outputs.iter().enumerate() {
                    let g = g.i();
                    let q = y * x.mix[i][o] * if st.storable[g] { 1.0 } else { sold[g] };
                    let v = q * x.pd[g] * ban[g];
                    let paid = ledger.pay(merchant, acc[TRADE], v * lambda[g], Flow::Intermediate);
                    x.pool[g] -= paid;
                    net[TRADE] += paid;
                    add[st.sec[i] as usize] += v;
                    real += q;
                }
            }
            add[st.sec[i] as usize] -= own_cost[r * ni + i];
            x.real_month += real * (1.0 - (1.0 - x.va_base[i]) * own::inputs(d, i));
            if trace { why.book.made[st.sec[i] as usize] += real * (1.0 - (1.0 - x.va_base[i]) * own::inputs(d, i)); }
        }
        for k in 0..2 { regions[r].econ.own.cash[k] += net[k]; }
        for (a, v) in va.iter_mut().zip(&add) { *a += v; }
        regions[r].econ.gdp_m += add.iter().sum::<f64>();
    }
    for s in 0..6 { x.va_month[s] += va[s]; }
    x.shadow.value_added += va[6] + street_money;
    let held = ledger.balance(merchant);
    let sum: f64 = x.pool.iter().sum();
    if let Some(g) = (0..ng).max_by(|a, b| x.pool[*a].total_cmp(&x.pool[*b])) { x.pool[g] += held - sum; }

    for g in 0..ng {
        supply[g] += (made_g[g] + x.import_qty[g] - supply[g]) * 0.25;
        imports[g] += (x.import_qty[g] - imports[g]) * 0.25;
        exports[g] += (x.ex_out[g] - exports[g]) * 0.25;
    }
    for i in 0..ni { x.output[i] += (out_i[i] - x.output[i]) * 0.2; if rev_i[i] > 0.0 { let mg = 1.0 - var_i[i] / rev_i[i]; x.margin[i] += (mg - x.margin[i]) * 0.1; } }
    if cpi_den > 0.0 { x.cpi_now = cpi_num / cpi_den; }
    if core.1 > 0.0 { x.core_now = core.0 / core.1; }
    if frozen {
        x.norm = (0..ng).map(|g| {
            let dem = x.dem[g] + x.dem_ex[g];
            let v = if st.storable[g] { shelf(regions, x, g) / (dem * (1.0 + st.cover[g])).max(1e-12) } else if cap_g[g] > 0.0 { need_dom[g] / cap_g[g] } else { U0 };
            v.clamp(0.01, 30.0)
        }).collect();
        x.run0 = (0..ni).map(|i| { let made: f64 = plants.iter().filter(|p| p.industry.i() == i).map(|p| p.capacity * p.utilization * regions[p.region as usize].econ.eff.min(1.0)).sum(); if cap_i[i] > 0.0 && made > 0.0 { (made / cap_i[i]).clamp(0.2, 1.0) } else { crate::init::uref(st, i) } }).collect();
    }
    if frozen { return; }

    let drift = crate::state::yearly(x.expected) / WEEKS_PER_YEAR;
    let lean: Vec<f64> = x.busy.iter().map(|b| 1.0 + 0.6 * (b - 1.0).clamp(-0.2, 0.0)).collect();
    let kprice = 0.6 * price[id.construction] / x.price0[id.construction] + 0.4 * price[id.machinery] / x.price0[id.machinery];
    let rate = 1.0 + 0.3 * x.real_slow.clamp(-0.1, 0.3);
    let tax_push = ((1.0 - x.policy_ref_corporate) / (1.0 - kr).max(0.1)).powf(0.12);
    for i in 0..ni {
        let c = unit_in[i] + crew[i] * x.pay[i] * wage_ix[i] / tfp_i[i].max(1e-9) + x.margin0[i] * kprice * rate * tax_push * law.fat[i] * lean[i] / boost[i].powi(if st.sec[i] == Sec::Agr { 1 } else { 2 });
        x.cost[i] = c * growth::ground(x, i) * (1.0 + law.push[i]) * (1.0 - rules.subsidy[i]) / x.cost0[i].max(1e-9);
    }
    let bills = if trace && why.prices.is_some() {
        let levy: Vec<f64> = law.fat.iter().map(|f| tax_push * f).collect();
        let margin: Vec<f64> = (0..ni).map(|i| x.margin0[i] * kprice * rate * lean[i]).collect();
        let thrift: Vec<f64> = (0..ni).map(|i| 1.0 / boost[i].powi(if st.sec[i] == Sec::Agr { 1 } else { 2 })).collect();
        let ground: Vec<f64> = (0..ni).map(|i| growth::ground(x, i)).collect();
        let rule: Vec<f64> = (0..ni).map(|i| (1.0 + law.push[i]) * (1.0 - rules.subsidy[i])).collect();
        crate::why::bills(why, st, x, &crate::why::Made { coef: &coef, price, carbon: rules.carbon, wage: &wage_ix, crew: &crew, tfp: &tfp_i, margin: &margin, levy: &levy, thrift: &thrift, ground: &ground, rule: &rule })
    } else { vec![] };
    if !frozen { let asked: Vec<f64> = need_dom.iter().zip(&sent_for).zip(&market).map(|((a, b), c)| a + b + c).collect(); let held: Vec<f64> = (0..ng).map(|g| shelf(regions, x, g)).collect(); scarcity(st, x, &asked, supply, &held); }
    for g in 0..ng {
        let (was_lift, rise) = (x.lift.get(g).copied().unwrap_or(0.0), x.rise.get(g).copied().unwrap_or(0.0));
        let base = x.pd[g] * (-was_lift).exp();
        let first = base;
        let inland = x.landed[g] * (-rise).exp();
        let cost = if g == id.electricity {
            let (mut a, mut b, mut top) = (0.0, 0.0, 0.0f64);
            for i in id.power { let y = x.output[i]; a += y * x.cost[i]; b += y; if y > 0.04 * x.dem[g] { top = top.max(x.cost[i]); } }
            if b > 0.0 { 0.5 * a / b + 0.5 * top.max(a / b) } else { 1.0 }
        } else { let (mut a, mut b) = (0.0, 0.0); for (i, o) in &st.makers[g] { let y = x.output[*i] * x.mix[*i][*o] + 1e-9; a += y * x.cost[*i]; b += y; } a / b };
        let gap = (cost / base).ln().clamp(-1.0, 1.0);
        let dem = x.dem[g] + x.dem_ex[g];
        let raw = st.sigma[g] >= 3.5;
        let tight = if dem <= 1e-9 { 0.0 } else if st.storable[g] {
            let s = shelf(regions, x, g);
            -(s / (dem * (1.0 + st.cover[g]) * x.norm[g])).max(0.05).ln().clamp(-1.2, 3.0) * if raw { 0.035 } else { 0.014 }
        } else { let u = if cap_g[g] > 0.0 { need_dom[g] / cap_g[g] } else { 1.0 }; (u / x.norm[g] - 1.0).clamp(-0.6, 0.6) * if g == id.electricity { 0.05 } else { 0.022 } };
        let tight = if tight < 0.0 && !raw && g != id.electricity { tight / (1.0 - tight / 0.0012) } else { tight };
        let pull = if raw { 0.05 } else { 0.07 };
        let step = drift + gap * pull + tight + 0.12 * (1.0 - x.fill[g]);
        let ceiling = if x.landed[g] > 0.0 && imports[g] > 0.05 * x.order[g] && x.mu[g] > 0.02 && st.trad[g] > 0.0 { 0.25 * (base / (1.25 * inland)).ln().max(0.0) } else { 0.0 };
        let step = step - ceiling;
        let rent = x.parity.get(g).copied().filter(|v| *v >= 0.0).unwrap_or_else(|| premium(st, x, g));
        let lift = was_lift + (rent - was_lift) * if rent > was_lift { 0.35 } else { 0.2 };
        if let Some(v) = x.lift.get_mut(g) { *v = if lift < 1e-4 { 0.0 } else { lift }; }
        let base = (base * step.clamp(-0.12, 0.2).exp()).max(1e-4 * x.price0[g] * m.cpi);
        x.pd[g] = base * lift.exp();
        if cap_g[g] <= 1e-9 * dem && x.landed[g] > 0.0 { x.pd[g] = x.landed[g]; }
        let mu = if x.landed[g] > 0.0 && imports[g] > 1e-12 { (imports[g] / supply[g].max(1e-12)).min(1.0) } else { 0.0 };
        let mut to = ((1.0 - mu) * if cap_g[g] <= 1e-9 * dem { inland } else { base } + mu * inland) * lift.max(mu * rise + (1.0 - mu) * lift).exp();
        if powered.contains(&g) { to *= (1.0 - x.energy_sub) / (1.0 - x.energy_sub0); }
        let (state, shelf) = (ruled(st, x, g), 1.0 + mark(x, g, price[g]));
        to *= state * shelf;
        let before = price[g];
        let was = price[g] * drift.exp();
        price[g] = (was + (to - was) * FOLLOW).min(rules.cap[g]).max(1e-5 * x.price0[g] * m.cpi);
        if let Some(p) = why.prices.as_mut().filter(|_| trace && !st.illegal[g]) {
            let weights = if g == id.electricity { id.power.iter().map(|i| (*i, x.output[*i] * x.cost[*i])).collect() } else { st.makers[g].iter().map(|(i, o)| (*i, (x.output[*i] * x.mix[*i][*o] + 1e-9) * x.cost[*i])).collect() };
            let relief = if powered.contains(&g) { (1.0 - x.energy_sub) / (1.0 - x.energy_sub0) } else { 1.0 };
            let tag = crate::why::Tag { cost, base: first, next: base, pull, drift, short: tight + 0.12 * (1.0 - x.fill[g]), rivals: ceiling, alone: cap_g[g] <= 1e-9 * dem, inland, fade: rise, share: mu, lift: lift.max(mu * rise + (1.0 - mu) * lift), rule: relief * state, mark: shelf, goal: to, price: before, after: price[g], weights };
            crate::why::tag(p, st, g, &tag, &bills);
        }
    }
    for g in 0..ng {
        if nr == 1 { regions[0].econ.price[g] = price[g]; continue; }
        let far = if st.storable[g] { (st.tonnes[g] * 15.0 / 1e6).min(0.25) } else { 0.02 };
        let (mut a, mut b) = (0.0, 0.0);
        let rel: Vec<f64> = (0..nr).map(|r| {
            let e = &regions[r].econ;
            let short = 1.0 - (fl.home[r * ng + g] + fl.ind[r * ng + g]) * 0.5;
            let k = 1.0 + far * (1.0 / e.transport.max(0.2) - 0.8).clamp(0.0, 4.0) + short * 0.6;
            a += k * e.demand[g];
            b += e.demand[g];
            k
        }).collect();
        let avg = if a > 0.0 { a / b } else { 1.0 };
        for r in 0..nr { let t = price[g] * rel[r] / avg; let e = &mut regions[r].econ.price[g]; *e += (t - *e) * 0.5; }
    }
}

fn table(st: &Stat, d: &GameData, buys: &[usize], price: &[f64], gamma: &[f64], usual: f64, own: &dyn Fn(usize) -> f64, dish: &mut [[f64; 2]]) {
    let have: f64 = buys.iter().zip(dish.iter()).map(|(g, q)| (q[0] + q[1]) * st.kcal[*g]).sum();
    if usual <= 0.0 || have >= usual { return; }
    let [swap, least] = own::swap(d);
    let mut lack = (have + swap * (usual - have)).max(least * usual) - have;
    let spare: f64 = buys.iter().zip(dish.iter()).map(|(g, q)| (own(*g) - q[1]).max(0.0) * st.kcal[*g]).sum();
    if spare > 0.0 { let k = (lack / spare).min(1.0); for (g, q) in buys.iter().zip(dish.iter_mut()) { q[1] += (own(*g) - q[1]).max(0.0) * k; } lack -= spare * k; }
    if lack <= 1e-12 { return; }
    let (mut money, mut food, mut cost, mut grain) = (0.0, 0.0, 0.0, 0.0);
    for (b, g) in buys.iter().enumerate() { if st.food[*g] { money += dish[b][0] * price[b]; food += dish[b][0] * st.kcal[*g]; } if st.staple.contains(g) { cost += gamma[*g] * price[b]; grain += gamma[*g] * st.kcal[*g]; } }
    if money <= 0.0 || cost <= 0.0 || money * grain / cost <= food { return; }
    let k = (lack / (money * grain / cost - food)).min(1.0);
    for (b, g) in buys.iter().enumerate() { if st.food[*g] { dish[b][0] *= 1.0 - k; } if st.staple.contains(g) { dish[b][0] += k * money / cost * gamma[*g]; } }
}

fn shelf(regions: &[Region], x: &EconX, g: usize) -> f64 { regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() + x.import_qty[g] }

pub fn premium(st: &Stat, x: &EconX, g: usize) -> f64 { x.short.get(g).map_or(0.0, |s| ((s - SLACK).max(0.0) / (1.0 - SLACK) / st.flex[g]).min(DEAR)) }

fn pace(st: &Stat, g: usize) -> f64 { if st.cover[g] < 1.0 { 2.0 } else { 6.0 } }

fn scarcity(st: &Stat, x: &mut EconX, asked: &[f64], supply: &[f64], stock: &[f64]) {
    if x.short.len() != st.ng { x.short = vec![0.0; st.ng]; x.lift = vec![0.0; st.ng]; }
    for g in 0..st.ng {
        if !st.storable[g] || st.illegal[g] { continue; }
        let dem = x.dem[g] + x.dem_ex[g];
        let need = dem * (1.0 + st.cover[g] * (1.0 - st.keep[g]));
        if need <= 1e-9 { x.short[g] = 0.0; continue; }
        let spare = ((stock[g] - dem * (1.0 + st.cover[g]) * x.norm[g]) / AHEAD).max(0.0);
        let gap = ((asked[g].min(need) - supply[g] - spare) / need).clamp(-0.9, 0.9);
        x.short[g] = (x.short[g] + (gap - x.short[g]) * 0.25).max(-0.15);
    }
}

pub fn check_goods(st: &Stat, c: &Country) -> Result<(), String> {
    let b = &c.econ.x.book;
    for g in 0..st.ng {
        let now: f64 = if st.storable[g] { c.regions.iter().map(|r| r.econ.stock[g]).sum() } else { 0.0 };
        let want = b.stock[g] + b.made[g] + b.imported[g] - b.used[g] - b.exported[g] - b.lost[g];
        let size = 1e-9 + b.made[g] + b.used[g] + b.stock[g] + b.imported[g];
        if (now - want).abs() > 1e-6 * size { return Err(format!("{}: good {g}: stock {now} instead of {want}", c.iso3)); }
    }
    Ok(())
}
