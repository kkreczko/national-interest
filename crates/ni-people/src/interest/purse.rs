use crate::rules::{Rules, rules};
use super::{lawless, strength};
use crate::{make::*, ops::fx};
use ni_core::prelude::*;
use rayon::prelude::*;
use AssetKind as K;
use EntityRef as E;

pub const HAVENS: [&str; 7] = ["CHE", "LUX", "ARE", "CYP", "MLT", "PAN", "SGP"];
pub fn haven(w: &World, d: &GameData, p: PersonId) -> Option<CountryId> {
    let home = w.person(p).country;
    let all: Vec<CountryId> = HAVENS.iter().filter_map(|k| d.find_country(k)).filter(|h| *h != home && w.country(*h).alive()).collect();
    if all.is_empty() { None } else { Some(all[p.i() % all.len()]) }
}

pub fn pay_of(p: &Person, rs: &'static Rules) -> f64 {
    let rule = &rs.purse;
    let post = match p.office { Some(Office::HeadOfState | Office::HeadOfGovernment) => rule.pay_office[0], Some(Office::OppositionLeader) => rule.pay_office[1], Some(Office::CentralBankGovernor) => rule.pay_office[2], Some(_) => rule.pay_office[3], None => 0.0 };
    let role = p.roles.first().map_or(1.0, |r| rule.pay_role[crate::make::role_id(*r)]);
    f64::max(post, role)
}
pub fn powerful(p: &Person) -> bool { p.office.is_some_and(|o| o != Office::OppositionLeader) || p.roles.iter().any(|r| matches!(r, Role::Mp | Role::Senator | Role::Governor | Role::Minister | Role::Judge)) }

pub fn holdings(w: &World, rs: &'static Rules) -> Vec<(f64, f64)> {
    let rule = &rs.purse;
    let mut v = vec![(0.0, 0.0); w.people.len()];
    for c in &w.countries {
        for f in c.firms.iter().filter(|f| !f.bankrupt) {
            for (e, s) in &f.owners {
                let E::Person(p) = e else { continue };
                let Some(x) = w.people.get(p.i()) else { continue };
                let k = if x.country == c.id { 1.0 } else { fx(w, c.id, x.country, 1.0) };
                v[p.i()].0 += f.share_price.max(0.0) * f.shares * s * k;
                v[p.i()].1 += f.profit_y.max(0.0) * rule.payout * s * k;
            }
        }
    }
    v
}

pub fn absorb(p: &mut Person, rs: &'static Rules) {
    let rule = &rs.purse;
    let gap = p.wealth - p.fortune.seen;
    if gap.abs() < 1e-12 { return; }
    let place = p.country;
    if gap > 0.0 { add(&mut p.fortune, Asset { kind: K::Cash, place, value: gap, declared: true, trace: rule.trace_cash as f32, dirty: 0.0, frozen: None }); } else { drain(&mut p.fortune, -gap, false); }
    settle(p);
}
pub fn settle(p: &mut Person) {
    p.fortune.assets.retain(|a| a.value > 1e-9);
    p.wealth = p.fortune.total();
    p.fortune.seen = p.wealth;
}
pub fn add(f: &mut Fortune, a: Asset) {
    if a.value <= 0.0 || !a.value.is_finite() { return; }
    match f.assets.iter_mut().find(|x| x.kind == a.kind && x.place == a.place && x.declared == a.declared && x.frozen == a.frozen) {
        Some(x) => {
            let (u, v) = ((x.value / (x.value + a.value)) as f32, (a.value / (x.value + a.value)) as f32);
            x.trace = x.trace * u + a.trace * v;
            x.dirty = x.dirty * u + a.dirty * v;
            x.value += a.value;
        }
        None => f.assets.push(a),
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Paid { pub sum: f64, pub dirty: f64, pub hidden: f64, pub trace: f64 }
pub fn drain(f: &mut Fortune, want: f64, quiet: bool) -> Paid {
    let mut out = Paid::default();
    let rank = |a: &Asset| (match a.kind { K::Cash => 0, K::Account => 1, K::Shell => 2, K::Crypto => 3, K::Property => 4 }) + if a.declared == quiet { 5 } else { 0 };
    let mut order: Vec<usize> = (0..f.assets.len()).filter(|i| f.assets[*i].frozen.is_none()).collect();
    order.sort_by_key(|i| rank(&f.assets[*i]));
    for i in order {
        let left = want - out.sum;
        if left <= 1e-12 { break; }
        let a = &mut f.assets[i];
        let x = left.min(a.value);
        a.value -= x;
        out.sum += x;
        out.dirty += x * a.dirty as f64;
        out.trace += x * a.trace as f64;
        if !a.declared { out.hidden += x; }
    }
    f.assets.retain(|a| a.value > 1e-9);
    if out.sum > 0.0 { out.trace /= out.sum; }
    out
}

pub fn spend(w: &mut World, p: PersonId, want: f64, quiet: bool, flow: usize, rs: &'static Rules) -> Paid {
    let x = w.person_mut(p);
    if x.fortune.ready { absorb(x, rs); } else { return if x.wealth >= want { x.wealth -= want; Paid { sum: want, ..Default::default() } } else { Paid::default() }; }
    let got = drain(&mut x.fortune, want, quiet);
    note(&mut x.fortune, flow, -got.sum);
    settle(x);
    got
}
pub fn can_pay(w: &World, p: PersonId, rs: &'static Rules) -> f64 { let rule = &rs.purse; let x = w.person(p); if x.fortune.ready { x.fortune.free() + (x.wealth - x.fortune.seen) } else { x.wealth * rule.unready } }
pub fn note(f: &mut Fortune, flow: usize, v: f64) { if let Some(x) = f.flow.get_mut(flow) { *x += v as f32; } }

pub fn dirty_place(w: &World, d: &GameData, p: PersonId, way: &str) -> Asset {
    let rule = &rules(d).purse;
    let x = w.person(p);
    let skill = 1.0 - rule.haven_cunning * x.traits.cunning;
    let (kind, place, trace) = match way {
        "account" => (K::Account, haven(w, d, p).unwrap_or(x.country), rule.trace[0]),
        "shell" => (K::Shell, haven(w, d, p).unwrap_or(x.country), rule.trace[1]),
        "crypto" => (K::Crypto, x.country, rule.trace[2]),
        "property" => (K::Property, x.country, rule.trace[3]),
        _ => (K::Cash, x.country, rule.trace[4]),
    };
    Asset { kind, place, value: 0.0, declared: false, trace: (trace * skill) as f32, dirty: 1.0, frozen: None }
}
pub fn receive(w: &mut World, d: &GameData, p: PersonId, amount: f64, way: &str) {
    let rs = rules(d);
    if amount <= 0.0 { return; }
    if !w.person(p).fortune.ready { w.person_mut(p).wealth += amount; return; }
    let a = dirty_place(w, d, p, way);
    let x = w.person_mut(p);
    absorb(x, rs);
    add(&mut x.fortune, Asset { value: amount, ..a });
    note(&mut x.fortune, 4, amount);
    settle(x);
}
pub fn bribe(w: &mut World, d: &GameData, p: PersonId, amount: f64) {
    let rule = &rules(d).purse;
    let way = if w.person(p).traits.cunning > rule.account_cunning { "account" } else { "cash" };
    receive(w, d, p, amount, way);
}

pub fn seed(w: &mut World, ctx: &Ctx, all: bool) {
    let rs = rules(ctx.data);
    let rule = &rs.purse;
    let hold = holdings(w, rs);
    let units: Vec<f64> = w.slots().map(|c| income_unit(w, c)).collect();
    let rot: Vec<f64> = w.slots().map(|c| lawless(w, ctx.data, c)).collect();
    let havens: Vec<Option<CountryId>> = (0..w.people.len()).map(|i| if w.people[i].fortune.ready { None } else { haven(w, ctx.data, PersonId(i as u32)) }).collect();
    let seed = w.seed;
    w.people.par_iter_mut().for_each(|p| {
        if p.fortune.ready || !all && p.status == LifeStatus::Dead { return; }
        let (u, r) = (units[p.country.i()], rot[p.country.i()]);
        let mut rng = Rng::derive(seed, 0, "people.interest.seed", p.id.0 as u64);
        let shares = hold[p.id.i()].0;
        let t = p.traits;
        let start = p.wealth.max(0.0);
        let mut rest = (start - shares).max(rule.seed_rest * start);
        let office = powerful(p) || p.roles.iter().any(|x| matches!(x, Role::Officer | Role::Spy | Role::Royal | Role::Criminal));
        let crooked = clamp01(r.powf(rule.crooked[0]) * (rule.crooked[1] + rule.crooked[2] * t.greed) * (rule.crooked[3] - rule.crooked[4] * t.integrity) * if office { 1.0 } else { rule.crooked[5] });
        if office { rest += rest.min(rule.gained[0] * u) * rule.gained[1] * crooked * rng.range(rule.gained[2], rule.gained[3]) * if p.office.is_some() { rule.gained[4] } else { 1.0 }; }
        let hidden = clamp01(crooked * rule.hidden[0] + rule.hidden[1] * r * (1.0 - t.integrity) * rule.hidden[2]);
        let rich = clamp01((rest / (u * rule.rich[0])).max(1.0).log10() / rule.rich[1]);
        let place = p.country;
        let mut put = |kind, place, share: f64, declared, trace: f64, dirty: f64| add(&mut p.fortune, Asset { kind, place, value: rest * share, declared, trace: trace as f32, dirty: dirty as f32, frozen: None });
        let open = 1.0 - hidden;
        let house = rule.house[0] + rule.house[1] * rich;
        put(K::Property, place, open * house, true, rule.seed_trace[0], 0.0);
        put(K::Cash, place, open * (1.0 - house), true, rule.trace_cash, 0.0);
        if hidden > rule.hidden_from {
            let away = if havens[p.id.i()].is_some() { (rule.away[0] + rule.away[1] * rich).min(rule.away[2]) } else { 0.0 };
            let shell = away * (rule.shell[0] + rule.shell[1] * t.cunning);
            let skill = 1.0 - rule.haven_cunning * t.cunning;
            let coin = if t.cunning > rule.coin[0] && rng.chance(rule.coin[1]) { rule.coin[2] } else { 0.0 };
            let abroad = havens[p.id.i()].unwrap_or(place);
            put(K::Account, abroad, hidden * (away - shell), false, rule.trace[0] * skill, crooked / hidden.max(rule.dirty_floor));
            put(K::Shell, abroad, hidden * shell, false, rule.trace[1] * skill, crooked / hidden.max(rule.dirty_floor));
            put(K::Crypto, place, hidden * coin, false, rule.trace[2] * skill, rule.seed_dirty[0]);
            let left = hidden * (1.0 - away - coin);
            put(K::Property, place, left * rule.left[0], false, rule.seed_trace[1], rule.seed_dirty[1]);
            put(K::Cash, place, left * rule.left[1], false, rule.trace[4] * skill, rule.seed_dirty[2]);
            for a in &mut p.fortune.assets { a.dirty = a.dirty.min(1.0); }
        }
        p.fortune.shares = shares;
        p.fortune.lawful = (rest * open) as f32;
        p.fortune.ready = true;
        settle(p);
    });
}

#[derive(Clone, Copy, Default)]
struct Land { unit: f64, grow: f64, fx: f64, tax: f64, rot: f64, reform: f64 }

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.purse;
    seed(w, ctx, false);
    let d = ctx.data;
    let hold = holdings(w, rs);
    let coin = w.crypto.first().map_or(0.0, |c| c.price);
    let turn = if w.interest.coin > 0.0 && coin > 0.0 { (coin / w.interest.coin).clamp(rule.coin_turn[0], rule.coin_turn[1]) } else { 1.0 };
    w.interest.coin = coin;
    let lands: Vec<Land> = w.slots().map(|c| {
        let m = &w.country(c).econ.m;
        let (was, before) = w.interest.lands.get(c.i()).map_or((0.0, 0.0), |l| (l.fx, l.unit));
        let step = if was > 0.0 && m.fx > 0.0 { m.fx / was } else { 1.0 };
        let reform = if step < rule.redenominated { step } else { 1.0 };
        let unit = income_unit(w, c);
        Land { unit, grow: if before > 0.0 { (unit / before / reform).clamp(rule.grow[0], rule.grow[1]) } else { 1.0 }, fx: if reform < 1.0 { 1.0 } else { step.clamp(rule.grow[2], rule.grow[3]) }, tax: rule.tax[0] + rule.tax[1] * policy(w, d, c, "income_tax_high"), rot: lawless(w, d, c), reform }
    }).collect();
    for c in w.slots() { let (fx, unit) = (w.country(c).econ.m.fx, income_unit(w, c)); if let Some(l) = w.interest.lands.get_mut(c.i()) { l.fx = fx; l.unit = unit; } }
    for x in &mut w.interest.deals { let k = lands[x.country.i()].reform; if k < 1.0 { x.amount *= k; x.rest *= k; } }
    for x in &mut w.interest.offers { let k = lands[x.country.i()].reform; if k < 1.0 { x.amount *= k; x.gain *= k; } }
    let levy: Vec<f64> = w.slots().map(|c| policy(w, d, c, "wealth_tax").clamp(0.0, rule.levy[0]) * (rule.levy[1] + rule.levy[2] * strength(w, d, c))).collect();
    let now = w.date.0;
    let havens: Vec<Option<CountryId>> = (0..w.people.len()).map(|i| haven(w, d, PersonId(i as u32))).collect();
    w.people.par_iter_mut().for_each(|p| {
        if p.status == LifeStatus::Dead { return; }
        let l = lands[p.country.i()];
        if l.reform < 1.0 { for a in &mut p.fortune.assets { a.value *= l.reform; } p.fortune.shares *= l.reform; p.wealth *= l.reform; p.fortune.seen *= l.reform; p.fortune.flow.iter_mut().for_each(|x| *x *= l.reform as f32); p.fortune.lawful *= l.reform as f32; }
        absorb(p, rs);
        p.fortune.flow.iter_mut().for_each(|x| *x *= 11.0 / 12.0);
        let (shares, div) = hold[p.id.i()];
        let working = matches!(p.status, LifeStatus::Active);
        let salary = if working { pay_of(p, rs) } else { rule.idle } * l.unit / 12.0;
        let home = p.country;
        let old = p.wealth;
        let (mut rent, mut biz) = (0.0, 0.0);
        for a in &mut p.fortune.assets {
            if a.place != home { a.value *= l.fx; }
            match a.kind {
                K::Property => { a.value *= if a.place == home { l.grow } else { rule.abroad[0] }; if a.frozen.is_none() { rent += a.value * rule.yields[0] / 12.0; } }
                K::Account => a.value *= 1.0 + rule.yields[1] / 12.0,
                K::Shell => { a.value *= if a.place == home { l.grow.sqrt() } else { rule.abroad[1] }; if a.frozen.is_none() { let g = a.value * rule.yields[2] / 12.0; a.value += g; biz += g; } }
                K::Crypto => a.value *= turn,
                K::Cash => {}
            }
        }
        let t = p.traits;
        let base = salary + div / 12.0 + rent;
        let tax = base * l.tax * (1.0 - rule.tax[2] * l.rot * (1.0 - t.integrity));
        let scale: f64 = (old / (l.unit * rule.scale)).max(1.0).log10();
        let keep = p.fortune.goods.iter().map(|g| g.paid * super::shop::upkeep(d, &g.id) / 12.0).sum::<f64>();
        let living = rule.living[0] * l.unit / 12.0 + rule.living[1] * (base - tax).max(0.0) + old * (rule.living[2] + rule.living[3] * t.greed + rule.living[4] * scale) / 12.0 + old * levy[home.i()] / 12.0;
        let f = &mut p.fortune;
        note(f, 0, salary);
        note(f, 1, div / 12.0);
        note(f, 2, rent);
        note(f, 3, biz);
        note(f, 6, -(living + tax));
        note(f, 7, -keep);
        f.lawful += (base - tax) as f32;
        let net = base - tax - living - keep;
        if net > 0.0 { add(f, Asset { kind: K::Cash, place: home, value: net, declared: true, trace: rule.trace_cash as f32, dirty: 0.0, frozen: None }); } else { drain(f, -net, false); }
        f.shares = shares;
        if (p.id.0 as i32 + now) % rule.invest_months == 0 { invest(p, l.unit, havens[p.id.i()], rs); }
        settle(p);
    });
}

fn invest(p: &mut Person, unit: f64, haven: Option<CountryId>, rs: &'static Rules) {
    let rule = &rs.purse;
    let t = p.traits;
    let home = p.country;
    let f = &mut p.fortune;
    let spare = |f: &Fortune, declared: bool| f.assets.iter().find(|a| a.kind == K::Cash && a.declared == declared && a.frozen.is_none()).map_or(0.0, |a| a.value);
    let open = spare(f, true) - rule.invest[0] * unit;
    if open > unit { move_cash(f, true, open * rule.invest[1], Asset { kind: K::Property, place: home, value: 0.0, declared: true, trace: rule.seed_trace[0] as f32, dirty: 0.0, frozen: None }); }
    let dark = spare(f, false) - rule.stash[0] * unit;
    if dark > rule.stash[1] * unit && t.cunning > rule.stash[2] {
        let (kind, place, trace) = match haven { Some(h) if t.cunning > rule.stash[3] => (K::Shell, h, rule.trace[1]), Some(h) => (K::Account, h, rule.trace[0]), None => (K::Shell, home, rule.stash[4]) };
        move_cash(f, false, dark * rule.stash[5], Asset { kind, place, value: 0.0, declared: false, trace: (trace * (1.0 - rule.haven_cunning * t.cunning)) as f32, dirty: 0.0, frozen: None });
    }
}
fn move_cash(f: &mut Fortune, declared: bool, v: f64, to: Asset) {
    let Some(a) = f.assets.iter_mut().find(|a| a.kind == K::Cash && a.declared == declared && a.frozen.is_none()) else { return };
    let v = v.min(a.value);
    a.value -= v;
    let dirty = a.dirty;
    add(f, Asset { value: v, dirty, ..to });
}

pub fn found(w: &World, p: PersonId, power: f64, rs: &'static Rules) -> f64 { let rule = &rs.purse; w.person(p).fortune.assets.iter().filter(|a| !a.declared).map(|a| a.value * (a.trace as f64 * (rule.found + power)).min(1.0)).sum() }
pub fn seize(w: &mut World, p: PersonId, amount: f64, by: CountryId, rs: &'static Rules) -> f64 {
    let c = w.person(p).country;
    let got = { let x = w.person_mut(p); absorb(x, rs); let q = drain(&mut x.fortune, amount, true); settle(x); q.sum };
    if c == by && got > 0.0 {
        let co = w.country_mut(c);
        let gov = co.econ.gov;
        if let Some(acc) = co.regions.iter().find(|r| r.id == co.capital).or(co.regions.first()).map(|r| r.groups[GroupKind::MiddleClass.i()].acc) { co.econ.ledger.pay(acc, gov, got, Flow::Seizure); }
    }
    got
}
