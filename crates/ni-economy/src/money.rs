use crate::{firms::Env, month::capital, stat::*, state::{yearly, Quiet}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const ASSETS: [&str; 5] = ["usd", "eur", "cny", "gold", "crypto"];
pub const CODES: [&str; 8] = ["USD", "EUR", "CNY", "GBP", "JPY", "CHF", "INR", "ZAR"];
pub const REGIMES: [&str; 6] = ["float", "managed", "peg", "board", "adopted", "union"];
pub const HARD: f64 = 0.1;
const UNIONS: [&str; 3] = ["XOF", "XAF", "XCD"];
const PEGS: [(&str, &str, FxRegime); 23] = [
    ("KWT", "USD", FxRegime::Peg),
    ("SAU", "USD", FxRegime::Peg), ("ARE", "USD", FxRegime::Peg), ("QAT", "USD", FxRegime::Peg), ("BHR", "USD", FxRegime::Peg), ("OMN", "USD", FxRegime::Peg), ("JOR", "USD", FxRegime::Peg), ("BHS", "USD", FxRegime::Peg), ("BRB", "USD", FxRegime::Peg), ("BLZ", "USD", FxRegime::Peg),
    ("DJI", "USD", FxRegime::Board), ("XCD", "USD", FxRegime::Board), ("BIH", "EUR", FxRegime::Board), ("DNK", "EUR", FxRegime::Peg), ("XOF", "EUR", FxRegime::Peg), ("XAF", "EUR", FxRegime::Peg), ("CPV", "EUR", FxRegime::Peg), ("COM", "EUR", FxRegime::Peg),
    ("NPL", "INR", FxRegime::Peg), ("BTN", "INR", FxRegime::Board), ("LSO", "ZAR", FxRegime::Board), ("SWZ", "ZAR", FxRegime::Board), ("NAM", "ZAR", FxRegime::Board),
];

const OLD: [(&str, &str, FxRegime, i32); 9] = [
    ("BGR", "EUR", FxRegime::Board, 2026), ("EST", "EUR", FxRegime::Board, 2011), ("LTU", "EUR", FxRegime::Board, 2015), ("LVA", "EUR", FxRegime::Peg, 2014), ("ARG", "USD", FxRegime::Board, 2002),
    ("CHN", "USD", FxRegime::Peg, 2006), ("MYS", "USD", FxRegime::Peg, 2006), ("MLT", "EUR", FxRegime::Peg, 2008), ("CYP", "EUR", FxRegime::Peg, 2008),
];
fn pegged(iso: &str, code: &str, year: i32) -> Option<(&'static str, FxRegime)> { OLD.iter().find(|p| p.0 == iso && year < p.3).map(|p| (p.1, p.2)).or_else(|| PEGS.iter().find(|p| p.0 == iso || p.0 == code).map(|p| (p.1, p.2))) }

pub fn regime_id(r: FxRegime) -> &'static str { REGIMES[r as usize] }
pub fn parse_regime(s: &str) -> Option<FxRegime> { [FxRegime::Float, FxRegime::Managed, FxRegime::Peg, FxRegime::Board, FxRegime::Adopted, FxRegime::Union].into_iter().find(|r| regime_id(*r) == s) }
pub fn leader(w: &World, code: &str) -> Option<CountryId> {
    w.countries.iter().filter(|c| c.alive() && c.currency.code == code && c.econ.x.cur.regime != FxRegime::Adopted).max_by(|a, b| a.econ.m.gdp.total_cmp(&b.econ.m.gdp).then(b.id.cmp(&a.id))).map(|c| c.id)
}
fn shared(anchor: &str) -> bool { matches!(anchor, "ZAR" | "INR") }
pub fn fixed(r: FxRegime) -> bool { matches!(r, FxRegime::Peg | FxRegime::Board) }
pub fn months_of_imports(c: &Country) -> f64 { usable(c) / (c.econ.m.imports / c.econ.m.fx / 12.0).max(1e-9) }
pub fn usable(c: &Country) -> f64 { (c.econ.m.reserves - c.econ.x.cur.frozen).max(0.0) }
pub fn governor(w: &World, c: CountryId) -> Option<PersonId> { w.country(c).politics.holder(Office::CentralBankGovernor).filter(|p| w.people.get(p.i()).is_some_and(|p| p.active())) }
pub const SURGE: f64 = 0.05;
pub fn deposits(c: &Country) -> f64 { c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum() }
pub fn effective_independence(st: &Stat, c: &Country) -> f64 { (c.policies[st.p.cb_independence] * (1.0 - 0.5 * c.econ.x.cur.loyal)).clamp(0.0, 1.0) }
pub fn coverage(c: &Country) -> f64 {
    let e = &c.econ;
    usable(c) / (0.25 * e.m.imports / e.m.fx + 0.12 * deposits(c) / e.m.fx).max(1e-9)
}
pub fn open(st: &Stat, c: &Country) -> f64 { 1.0 - st.cash.door * c.policies[st.p.capital_controls] }
fn street(blocked: f64, offered: f64, patience: f64) -> f64 {
    if blocked <= 1e-9 { return 0.0; }
    let (mut lo, mut hi) = (0.0, 20.0);
    for _ in 0..40 { let p = 0.5 * (lo + hi); if blocked * (1.0f64 + p).powf(-patience) > offered * p { lo = p; } else { hi = p; } }
    0.5 * (lo + hi)
}
fn dollar_goal(st: &Stat, c: &Country) -> f64 { let x = &c.econ.x; (-0.06 * c.policies[st.p.digital_currency] + 1.3 * (x.expected - 0.07).max(0.0) + 0.5 * (0.35 - x.cur.credibility).max(0.0) + 0.4 * (0.6 - x.trust_bank).max(0.0)).clamp(0.0, 0.7) }
fn person_stance(w: &World, id: CountryId, p: PersonId) -> (f64, f64) {
    let c = w.country(id);
    let q = w.person(p);
    let hawk = (0.7 * q.views[0] + 0.8 * (q.traits.integrity - 0.5) - 0.5 * (q.traits.empathy - 0.5) + 0.6 * q.misjudges(q.ability(Office::CentralBankGovernor), w.date.0 as u64 / 6)).clamp(-1.0, 1.0);
    let boss = c.politics.leader();
    let party = q.party.is_some_and(|k| c.politics.governing(k));
    let loyal = (0.25 + 0.35 * q.opinion_of(EntityRef::Person(boss)) + 0.25 * q.opinion_of(EntityRef::Country(id)) + if party { 0.25 } else { 0.0 } + 0.3 * (q.traits.loyalty - 0.5) - 0.3 * (q.traits.courage - 0.5)).clamp(0.0, 1.0);
    (hawk, loyal)
}
pub fn abroad(d: &GameData, id: CountryId, code: &str) -> f64 {
    if STRONG.contains(&code) { return 0.0; }
    let world: f64 = d.countries.iter().map(|c| c.ind("gdp_musd")).sum();
    let c = &d.countries[id.i()];
    let size = c.ind("gdp_musd") / world.max(1e-9) / 0.00043;
    (0.55 - 0.1 * size.max(1e-3).ln() + 0.8 * (c.ind("inflation") - 0.05).clamp(0.0, 0.25)).clamp(0.1, 0.75)
}

const STRONG: [&str; 13] = ["USD", "EUR", "GBP", "JPY", "CHF", "CNY", "CAD", "AUD", "SEK", "NOK", "DKK", "SGD", "KRW"];

pub fn strong(c: &Country) -> bool { STRONG.contains(&c.currency.code.as_str()) }
pub fn debt_share(d: &GameData, c: &Country) -> f64 {
    let code = c.currency.code.as_str();
    if STRONG.contains(&code) { return 0.05; }
    let b = &c.econ.x.bonds;
    (abroad(d, c.id, code) * b.total() / b.foreign.max(1e-9)).clamp(0.1, 0.9)
}

pub fn start(st: &Stat, d: &GameData, w: &mut World) {
    let hit: Vec<[bool; 5]> = w.countries.iter().map(|c| blocked(w, c.id)).collect();
    let mut set: Vec<Monetary> = vec![];
    for c in &w.countries {
        let code = c.currency.code.as_str();
        let peg = pegged(&c.iso3, code, w.date.year());
        let big = w.countries.iter().filter(|o| o.currency.code == code).max_by(|a, b| a.econ.m.gdp.total_cmp(&b.econ.m.gdp)).map_or(c.id, |o| o.id);
        let regime = if code == "EUR" { if c.in_bloc("EU") { FxRegime::Union } else { FxRegime::Adopted } } else if UNIONS.contains(&code) { FxRegime::Union } else if big != c.id { FxRegime::Adopted } else if let Some(p) = peg { p.1 } else if c.policies[st.p.fx_intervention] >= 0.5 { FxRegime::Managed } else { FxRegime::Float };
        let anchor = if regime == FxRegime::Adopted { code.to_string() } else { peg.map_or("USD", |p| p.0).to_string() };
        let mut mix = [0.58, 0.2, 0.04, 0.18, 0.0];
        if code == "EUR" { mix = [0.35, 0.0, 0.03, 0.62, 0.0]; }
        if code == "USD" { mix = [0.0, 0.25, 0.0, 0.75, 0.0]; }
        if code == "CNY" { mix = [0.62, 0.22, 0.0, 0.16, 0.0]; }
        for k in 0..5 { if hit[c.id.i()][k] { mix[k] = 0.0; } }
        let sum: f64 = mix.iter().sum::<f64>().max(1e-9);
        let target = c.policies[st.p.inflation_target];
        let path = target.max(0.6 * c.econ.m.inflation);
        let gap = (c.econ.m.inflation - path).abs();
        let mut m = Monetary { path, regime, anchor, parity: 1.0, band: if regime == FxRegime::Managed { 0.15 } else if regime == FxRegime::Peg { 0.01 } else { 0.0 }, credibility: credible(c.policies[st.p.cb_independence], gap, 0.0), assets: mix.map(|v| v / sum * c.econ.m.reserves), fx_debt: debt_share(d, c), loyal: 0.3, central0: c.econ.x.bonds.central / c.econ.m.gdp.max(1e-9), open0: open(st, c), cover0: coverage(c), transfers: c.econ.x.cur.transfers, ..Default::default() };
        if let Some(p) = governor(w, c.id) { let (h, l) = person_stance(w, c.id, p); m.governor = Some(p); m.hawk = h; m.loyal = l; }
        set.push(m);
    }
    let year = w.date.year();
    for (c, m) in w.countries.iter_mut().zip(set) { c.econ.x.cur = m; c.econ.x.cur.dollar = dollar_goal(st, c); let k = deposits(c) / c.econ.m.gdp.max(1e-9); (c.econ.x.cur.hoard, c.econ.x.cur.nest) = (k, k); crate::books::begin(d, c, year); }
}

fn credible(indep: f64, gap: f64, lean: f64) -> f64 { (0.32 + 0.55 * indep - 2.0 * (gap - 0.01).max(0.0) - 0.5 * lean).clamp(0.03, 0.97) }

pub fn blocked(w: &World, me: CountryId) -> [bool; 5] {
    let iso = &w.country(me).iso3;
    let cut = |code: &str| w.countries.iter().filter(|c| c.currency.code == code).max_by(|a, b| a.econ.m.gdp.total_cmp(&b.econ.m.gdp)).is_some_and(|c| c.id != me && c.measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, good: None, on: true } if country == iso)));
    [cut("USD"), cut("EUR"), cut("CNY"), false, false]
}

fn ways(w: &World) -> [f64; 5] {
    let fx = |code: &str| leader(w, code).map_or(1.0, |c| w.country(c).econ.m.fx);
    let gold = w.countries.iter().find(|c| c.currency.code == "USD" && c.econ.x.cur.regime != FxRegime::Adopted).map_or(1.0, |c| c.econ.x.cur.gold);
    [1.0, 1.0 / fx("EUR"), 1.0 / fx("CNY"), gold.max(0.05), w.crypto.iter().find(|c| c.code == "VRD").map_or(1.0, |c| c.price).max(1e-6)]
}

fn sync(c: &mut Country) {
    let sum: f64 = c.econ.x.cur.assets.iter().sum();
    let k = if sum > 1e-9 { c.econ.m.reserves.max(0.0) / sum } else { 0.0 };
    if sum <= 1e-9 { c.econ.x.cur.assets = [c.econ.m.reserves.max(0.0), 0.0, 0.0, 0.0, 0.0]; } else { c.econ.x.cur.assets.iter_mut().for_each(|v| *v *= k); }
}
pub fn change_reserves(c: &mut Country, usd: f64) {
    let stop = c.econ.x.cur.blocked;
    let a = &mut c.econ.x.cur.assets;
    let free: f64 = (0..5).filter(|k| !stop[*k]).map(|k| a[k]).sum();
    if usd >= 0.0 {
        if free > 1e-9 { for k in 0..5 { if !stop[k] { a[k] *= 1.0 + usd / free; } } } else { a[if stop[0] { 3 } else { 0 }] += usd; }
    } else if free > 0.0 { let k = (1.0 + usd / free).max(0.0); for i in 0..5 { if !stop[i] { a[i] *= k; } } }
    c.econ.m.reserves = a.iter().sum();
    c.econ.x.cur.frozen = (0..5).filter(|k| stop[*k]).map(|k| a[k]).sum();
}

fn revalue(st: &Stat, w: &mut World) {
    let usa = leader(w, "USD");
    if let Some(u) = usa { let g = st.id.precious; let e = &mut w.country_mut(u).econ; let to = e.price[g] / e.x.price0[g].max(1e-9); e.x.cur.gold = to; }
    let now = ways(w);
    let old = w.trade.asset_price;
    w.trade.asset_price = now;
    let stop: Vec<[bool; 5]> = w.countries.iter().map(|c| blocked(w, c.id)).collect();
    let mut frozen = vec![];
    for (c, s) in w.countries.iter_mut().zip(stop) {
        let had = c.econ.m.reserves;
        sync(c);
        let before = c.econ.x.cur.blocked;
        if old[0] > 0.0 { for k in 1..5 { c.econ.x.cur.assets[k] *= (now[k] / old[k].max(1e-9)).clamp(0.3, 3.0); } }
        c.econ.x.cur.blocked = s;
        change_reserves(c, 0.0);
        c.econ.x.books.run.assets += (c.econ.m.reserves - had) * c.econ.m.fx;
        let hit: f64 = (0..5).filter(|k| s[*k] && !before[*k]).map(|k| c.econ.x.cur.assets[k]).sum();
        if old[0] > 0.0 && hit > 0.02 * c.econ.m.reserves && hit > 0.0 { frozen.push((c.id, hit)); }
    }
    for (id, usd) in frozen {
        let cause = w.country(id).econ.x.embargo.unwrap_or_else(|| w.cause(None, "cause.reserves_frozen", args! {"country" => EntityRef::Country(id)}, false));
        w.emit(Event::new("reserves_frozen", 55.0).country(id).cause(cause).args(args! {"country" => EntityRef::Country(id), "amount_usd" => usd.round() as i64}));
        w.country_mut(id).econ.x.cur.jolt += 0.06;
    }
}

fn follow(c: &mut Country, world: f64) {
    let fx = c.econ.m.fx;
    let drift = ((yearly(c.econ.x.expected) - world).clamp(-0.05, 5.0) / 12.0).exp();
    for (v, k) in c.econ.x.cur.invoice.iter_mut().zip([0.08, 0.3]) { *v = if *v <= 0.0 { fx } else { let to = *v * drift; to + (fx - to) * k }; }
}

pub fn invoice(e: &Econ, raw: bool) -> f64 { let v = e.x.cur.invoice[usize::from(raw)]; if v > 0.0 { v } else { e.m.fx } }

pub fn aim(st: &Stat, c: &Country) -> f64 { c.policies[st.p.inflation_target].max(c.econ.x.cur.path) }

fn descend(st: &Stat, c: &mut Country) {
    let target = c.policies[st.p.inflation_target];
    let e = effective_independence(st, c);
    let p = &mut c.econ.x.cur.path;
    if *p > target { *p = (*p - (0.01 + 0.15 * (*p - target)) / 12.0 * (0.4 + 0.6 * e)).max(target); }
}

fn lure(c: &Country, open: f64, world: f64) -> f64 { let x = &c.econ.x; 1.2 * open * ((c.econ.m.policy_rate - x.expected - world) - (x.neutral - x.world_real0)).clamp(-0.05, 0.05) }

pub fn positions(st: &Stat, w: &mut World, world: f64) {
    for c in &mut w.countries { c.econ.x.cur.carry = lure(c, open(st, c), world); }
}

fn settle_neutral(x: &mut EconX, aim: f64, infl: f64) {
    x.lesson += (0.5 * (infl + x.expected) - aim).clamp(-0.02, 0.02) / 120.0 - x.lesson / 150.0;
    let step = (0.008 + 0.3 * x.tfp_trend - x.neutral) / 150.0 + 0.05 * (-0.01 - 0.5 * x.expected.max(0.0) - x.neutral).max(0.0);
    x.neutral += step;
    x.real_rate0 += step;
    x.hh_rate += step;
}

pub fn havens(st: &Stat, w: &mut World) {
    for c in &mut w.countries {
        let (bank, dealer) = (c.econ.bank, c.econ.fx_dealer);
        let need = c.policies[st.p.bank_capital].max(0.04) * (c.econ.loans + 0.15 * c.econ.x.bonds.bank);
        let spare = (c.econ.ledger.balance(bank) - (1.2 + c.econ.x.bank_float) * need).min(-c.econ.ledger.balance(dealer));
        if spare > 0.0 { let usd = c.econ.ledger.pay(bank, dealer, spare, Flow::AssetSale) / c.econ.m.fx; c.econ.x.foreign_assets += usd; c.econ.x.books.abroad += usd; }
    }
}

const CAPITAL: [&str; 10] = ["why.capital.usual", "why.capital.rates", "why.capital.stability", "why.capital.spread", "why.capital.panic", "why.capital.dollars", "why.capital.attack", "why.capital.street", "why.capital.exporters", "why.capital.market"];
fn flows(st: &Stat, w: &mut World, env: &Env, d: &GameData) {
    let mut gifts = 0.0;
    for c in &mut w.countries {
        let p = |k: usize| c.policies[k];
        let locked = c.econ.x.cur.freeze > 0;
        let open = open(st, c) * if locked { 0.15 } else { 1.0 };
        let convert = p(st.p.export_conversion);
        let y = c.econ.m.gdp / 12.0;
        let x = &c.econ.x;
        let safe = if matches!(c.currency.code.as_str(), "USD" | "EUR" | "CHF" | "JPY") { 0.5 } else { 1.0 };
        let shy = x.cur.shy + ((1.0 - open / x.cur.open0.max(0.05)).clamp(0.0, 1.0) - x.cur.shy) * st.cash.shy;
        let lure = lure(c, open.max(x.cur.open0) * (1.0 - shy), env.world_real);
        let fear = safe * (0.6 * (x.spread - (x.spread_base + x.risk0).max(0.05)).max(0.0) + 0.05 * x.panic + 0.04 * c.services.pressure.capital_flight + 0.05 * (0.35 - c.politics.stability).max(0.0));
        let scared = [safe * 0.05 * (0.35 - c.politics.stability).max(0.0), safe * 0.6 * (x.spread - (x.spread_base + x.risk0).max(0.05)).max(0.0), safe * (0.05 * x.panic + 0.04 * c.services.pressure.capital_flight)];
        let goal = dollar_goal(st, c);
        let held = deposits(c);
        let shift = (goal - x.cur.dollar) * if goal > x.cur.dollar { 0.08 } else { 0.03 };
        let shift = if locked { shift.min(0.0) } else { shift * (0.3 + 0.7 * open) };
        let ratio = held / (12.0 * y).max(1e-9);
        let (known, nest) = if x.cur.nest > 0.0 { (x.cur.hoard, x.cur.nest) } else { (ratio, ratio) };
        let surge = 0.2 * (ratio - known - SURGE).max(0.0);
        let hedge = surge * 12.0 * y * x.cur.dollar * if locked { 0.0 } else { 0.3 + 0.7 * open };
        let marks = (known + surge + 0.02 * (ratio - known), nest + 0.02 * (ratio - nest));
        let run = x.cur.threat * match x.cur.regime { FxRegime::Board | FxRegime::Union => 0.15, FxRegime::Peg => 0.5, _ => 1.3 } * y * open;
        let gift = x.cur.transfers[0] * (y / c.econ.m.fx * x.cur.transfers[1] * env.world_price.exp()).max(0.0).sqrt() * c.econ.m.fx;
        let ease = if fixed(x.cur.regime) && x.capital_flow < 0.0 { ((coverage(c) - 0.4) / 0.6).clamp(0.0, 1.0) } else { 1.0 };
        let sold = convert * 0.06 * c.econ.m.exports / 12.0 * f64::from(u8::from(x.cur.threat > 0.0 || x.cur.jolt > 0.02 || shift > 0.0));
        let extra = x.cur.foreign_flow * c.econ.m.fx / 3.0;
        let pull = (lure - x.cur.carry) * 0.1;
        let want = 12.0 * (-pull).max(0.0) * y + fear * y + (shift * held).max(0.0) / (0.3 + 0.7 * open) + hedge / (0.3 + 0.7 * open) + run / open.max(1e-9);
        let pull = if pull < 0.0 { pull * open } else { pull };
        let passed = 12.0 * (-pull).max(0.0) * y + fear * open * y + (shift * held).max(0.0) + hedge + run;
        let sales = (c.econ.m.exports / 12.0 + gift) * st.cash.diverted;
        let price = street((want - passed).max(0.0), sales, st.cash.patience);
        let price = x.cur.street + (price - x.cur.street) * 0.5;
        let smuggled = sales * price;
        let base = x.capital_flow * ease * y * if x.capital_flow > 0.0 { 1.0 - shy } else { (open / x.cur.open0.max(0.05)).min(1.0) };
        let flow = base - smuggled + 12.0 * pull * y - fear * open * y - shift * held - hedge - run + sold + extra;
        (c.econ.x.cur.hoard, c.econ.x.cur.nest) = marks;
        (c.econ.x.cur.street, c.econ.x.cur.shy) = (price, shy);
        c.econ.x.cur.dollar += shift;
        c.econ.x.cur.carry += pull;
        follow(c, env.world_infl);
        c.econ.x.cur.foreign_flow *= 2.0 / 3.0;
        c.econ.x.cur.flight = (shift * held + hedge + run) / y;
        c.econ.x.cur.transfers[1] *= 1.0 + 0.02 / 12.0;
        gifts += crate::books::income(c, gift / c.econ.m.fx, Flow::Remittance);
        capital(c, flow, Flow::AssetSale);
        let (bank, dealer) = (c.econ.bank, c.econ.fx_dealer);
        c.econ.x.capital_flow *= 1.0 - 1.0 / 400.0;
        c.econ.x.capital_in = flow;
        let year = 12.0 / c.econ.m.fx.max(1e-12);
        c.why.levels("capital_inflow", CAPITAL.into_iter().zip([base, 12.0 * pull * y, -scared[0] * open * y, -scared[1] * open * y, -scared[2] * open * y, -shift * held - hedge, -run, -smuggled, sold, extra]).map(|(k, v)| (k, v * year)));
        let need = c.policies[st.p.bank_capital].max(0.04) * (c.econ.loans + 0.15 * c.econ.x.bonds.bank);
        let spare = ((c.econ.ledger.balance(bank) - (1.3 + c.econ.x.bank_float) * need) * 0.6).min(-c.econ.ledger.balance(dealer)) * open;
        if spare > 0.0 { let q = c.econ.ledger.pay(bank, dealer, spare, Flow::AssetSale); c.econ.x.foreign_assets += q / c.econ.m.fx; c.econ.x.books.abroad += q / c.econ.m.fx; }
    }
    let senders = crate::books::senders(d, w);
    for (c, part) in w.countries.iter_mut().zip(senders) { crate::books::income(c, -gifts * part, Flow::Remittance); }
}

const ANCHOR: &str = "why.fx.anchor";
const FORCES: [&str; 5] = ["why.fx.trade", "why.fx.prices", "why.fx.rates", "why.fx.level", "why.fx.trust"];

struct Zone { parts: [f64; 5], ids: Vec<usize>, regime: FxRegime, anchor: String, rate: f64, rate0: f64, push: f64, step: f64, hold: f64, crawl: f64, slide: f64, done: bool }

pub fn exchange(st: &Stat, w: &mut World, data: &GameData, env: &Env) {
    transitions(st, w, data);
    revalue(st, w);
    governors(st, w);
    loans(w);
    program(st, w);
    for c in w.countries.iter_mut().filter(|c| c.alive()) { crate::books::lend(st, c); }
    flows(st, w, env, data);
    let dollar = leader(w, "USD").map_or(1.0, |c| w.country(c).econ.x.ext_value);
    let mut map: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, c) in w.countries.iter().enumerate() { if c.econ.x.cur.regime != FxRegime::Adopted { map.entry(c.currency.code.clone()).or_default().push(i); } }
    let mut zones: BTreeMap<String, Zone> = BTreeMap::new();
    for (code, ids) in map {
        let big = ids.iter().copied().max_by(|a, b| w.countries[*a].econ.m.gdp.total_cmp(&w.countries[*b].econ.m.gdp).then(b.cmp(a))).unwrap_or(0);
        let gdp = |i: &usize| w.countries[*i].econ.m.gdp.max(1e-9) / w.countries[*i].econ.m.fx;
        let y: f64 = ids.iter().map(gdp).sum();
        let mean = |f: &dyn Fn(&Country) -> f64| ids.iter().map(|i| f(&w.countries[*i]) * gdp(i)).sum::<f64>() / y;
        let b = ids.iter().map(|i| { let c = &w.countries[*i]; c.econ.ledger.balance(c.econ.fx_dealer) / c.econ.m.fx }).sum::<f64>() / (y / 12.0);
        let (infl, exp, target) = (mean(&|c| crate::state::core(&c.econ.x, c.econ.m.inflation)), mean(&|c| c.econ.x.expected), mean(&|c| aim(st, c)));
        let (year, ahead) = (mean(&|c| c.econ.m.inflation), mean(&|c| grown(&c.econ.x).unwrap_or(c.econ.m.growth) - usual(c)));
        let slack = mean(&|c| c.econ.x.u_natural - c.econ.m.unemployment - crate::own::slack(&c.econ.x));
        let still = mean(&|c| c.econ.x.neutral);
        let neutral = still + mean(&|c| c.econ.x.lesson);
        let rate = mean(&|c| c.econ.m.policy_rate);
        let m = &w.countries[big].econ.x.cur;
        let regime = if m.regime == FxRegime::Union { PEGS.iter().find(|p| p.0 == code).map_or(FxRegime::Float, |p| p.2) } else { m.regime };
        let hold = if fixed(regime) { 1.0 } else { mean(&|c| c.policies[st.p.fx_intervention]).max(if regime == FxRegime::Managed { 0.5 } else { 0.0 }) };
        let recent = mean(&|c| { let k = crate::state::core(&c.econ.x, c.econ.m.inflation); crate::state::fresh(&c.econ.x, c.econ.m.inflation).clamp(k - 0.05, k + 0.05) });
        let lode = mean(&|c| (1.5 * c.econ.x.ore).min(0.6));
        let guard = if b < 0.0 { (((target - infl - 0.01) / 0.02).clamp(0.0, 1.0) * ((0.012 - rate) / 0.012).clamp(0.0, 1.0) * 0.95).max(0.9 * ((target.min(0.04) - recent - 0.02) / 0.04).clamp(0.0, 1.0)).max(lode) } else { 0.0 };
        let hold = hold.max(guard);
        let e = mean(&|c| effective_independence(st, c));
        let hawk = mean(&|c| c.econ.x.cur.hawk);
        let lean = mean(&|c| c.econ.x.cur.lean);
        let rule = &st.bank;
        let gap = year - target;
        let stance = hawk * (0.0025 + 0.2 * gap.abs().min(0.1));
        let (jobs, pulse) = (rule.work * slack.clamp(rule.work_seen[0], rule.work_seen[1]), rule.growth * ahead.clamp(rule.growth_seen[0], rule.growth_seen[1]));
        let bite = (rule.prices - 1.0) * if gap > 0.0 { (0.3 + 1.2 * e).min(1.0) } else { 1.0 };
        let raw = neutral + year + bite * gap + jobs + pulse + 0.02 * b.clamp(-1.0, 2.0) * hold + stance;
        let political = -(1.0 - e) * 0.45 * (raw - rate).max(0.0) - lean * 0.03;
        let mut why: Vec<(String, f64)> = vec![("why.rate_neutral".into(), neutral), ("why.rate_prices".into(), year), ("why.rate_inflation".into(), bite * gap), ("why.rate_jobs".into(), jobs), ("why.rate_growth".into(), pulse), ("why.rate_currency".into(), 0.02 * b.clamp(-1.0, 2.0) * hold), ("why.rate_governor".into(), stance), ("why.rate_politics".into(), political)];
        let guide = if w.date < m.guide_until.unwrap_or(w.date) { m.guide } else { 0.0 };
        if guide != 0.0 { why.push(("why.rate_promise".into(), guide)); }
        let own = raw + political + guide;
        let level = mean(&|c| (c.econ.m.cpi / c.econ.x.ext_value.max(1e-12)).ln() - c.econ.x.chase.worth) - env.world_price;
        let (hot, race) = (mean(&|c| crate::state::near(&c.econ.x)), mean(&|c| race(&c.econ.x, c.econ.m.inflation)));
        let left = ids.iter().map(|i| usable(&w.countries[*i])).sum::<f64>() / ids.iter().map(|i| { let c = &w.countries[*i]; c.econ.m.imports / c.econ.m.fx / 12.0 }).sum::<f64>().max(1e-9);
        let hold = if b > 0.0 && !fixed(regime) { hold * left.clamp(0.0, 1.0) } else { hold };
        let slide = (race - env.world_infl).max(0.0);
        let far = 0.03 * level.max(-1.5) + 0.1 * (level - 1.0).max(0.0);
        let parts = [0.05 * b.clamp(-3.0, 4.0), (race - env.world_infl) / 12.0, -(0.25 * ((rate - exp) - still).clamp(-0.1, 0.1) / 12.0), far, 0.5 * (1.0 - hot) * ((yearly(infl) - yearly(exp)) / 12.0).clamp(-0.02, 0.2)];
        let push: f64 = parts[0] + parts[1] + parts[2] + parts[3] + parts[4];
        let crawl = slide / 12.0 * (hold - hold / (1.0 + 10.0 * slide));
        let zone = Zone { parts, regime, anchor: m.anchor.clone(), rate: own, rate0: rate, push, step: 0.0, hold, crawl, slide: slide / 12.0, done: false, ids };
        for i in &zone.ids {
            let c = &mut w.countries[*i];
            c.econ.x.cur.reasons = why.clone();
            c.explain.add("fx", "why.trade_balance", 0.05 * b, None);
            c.explain.add("fx", "why.inflation_gap", (race - env.world_infl) / 12.0, None);
            c.explain.add("fx", "why.price_level", 0.03 * level, None);
            c.explain.add("fx", "why.central_bank", -0.25 * ((rate - exp) - still).clamp(-0.1, 0.1) / 12.0, None);
        }
        zones.insert(code, zone);
    }
    let order: Vec<String> = zones.keys().cloned().collect();
    for round in 0..3 {
        for code in &order {
            let z = &zones[code];
            if z.done { continue; }
            let free = !fixed(z.regime);
            let base = if free { None } else { match zones.get(&z.anchor) { Some(a) if a.done => Some((a.step, a.rate, a.push)), Some(_) if round < 2 => continue, _ => None } };
            let out = settle(st, w, env, z, base);
            if let Some(z) = zones.get_mut(code) { z.step = out.0; z.rate = out.1; z.done = true; }
        }
    }
    let followers: Vec<(usize, f64, f64)> = w.countries.iter().enumerate().filter(|c| c.1.econ.x.cur.regime == FxRegime::Adopted).filter_map(|(i, c)| zones.get(&c.currency.code).map(|z| (i, z.step, z.rate))).collect();
    for (i, step, rate) in followers {
        let c = &mut w.countries[i];
        c.econ.x.ext_value = (c.econ.x.ext_value * step.exp()).clamp(1e-15, 1e15);
        if c.why.on() { c.why.book.coin = vec![(ANCHOR.into(), step)]; }
        c.econ.m.policy_rate = rate;
        c.econ.x.cur.next = rate;
        c.econ.x.cur.reasons = vec![("why.rate_foreign".into(), rate)];
        reserve_step(st, c, 0.0, 0.15);
        let (goal, infl) = (aim(st, c), c.econ.m.inflation);
        settle_neutral(&mut c.econ.x, goal, infl);
    }
    let usd = leader(w, "USD").map_or(1.0, |c| w.country(c).econ.x.ext_value);
    let slip = (usd / dollar).max(1e-12).ln();
    for c in &mut w.countries {
        let before = usual(c);
        c.econ.x.cur.usual = Some(before + (grown(&c.econ.x).unwrap_or(before) - before) / st.bank.usual_months);
        let old = c.econ.m.fx;
        let now = c.econ.x.ext_value / usd;
        c.econ.m.fx = now;
        if c.why.on() { let coin = &mut c.why.book.coin; match coin.iter_mut().find(|v| v.0 == ANCHOR) { Some(v) => v.1 -= slip, None => coin.push(("why.fx.dollar".into(), -slip)) } }
        crate::books::turn(&mut c.econ, old);
        burden(c, now / old.max(1e-12));
        let e = &mut c.econ;
        let (r, m) = (e.m.reserves, &e.m);
        let row = [m.fx, m.policy_rate, m.inflation, r];
        e.x.cur.history.push(row);
        if e.x.cur.history.len() > 25 { e.x.cur.history.remove(0); }
    }
    consequences(st, w);
}

fn settle(st: &Stat, w: &mut World, env: &Env, z: &Zone, base: Option<(f64, f64, f64)>) -> (f64, f64) {
    let big = z.ids.iter().copied().max_by(|a, b| w.countries[*a].econ.m.gdp.total_cmp(&w.countries[*b].econ.m.gdp).then(b.cmp(a))).unwrap_or(0);
    let sum = |f: &dyn Fn(&Country) -> f64| z.ids.iter().map(|i| f(&w.countries[*i])).sum::<f64>();
    let y_usd = sum(&|c| c.econ.m.gdp / c.econ.m.fx).max(1e-9);
    let cover = sum(&|c| coverage(c) * c.econ.m.gdp / c.econ.m.fx) / y_usd;
    let controls = sum(&|c| c.policies[st.p.capital_controls] * c.econ.m.gdp / c.econ.m.fx) / y_usd;
    let c = &w.countries[big];
    let cur = c.econ.x.cur.clone();
    let release = cur.jolt * 0.4;
    let bought = if cur.intervene_left > 0 { cur.intervene } else { 0.0 };
    let loud = if cur.quiet { 1.0 } else { 1.0 + 0.5 * cur.credibility };
    let felt = -0.9 * bought / (y_usd / 12.0) * loud;
    let push = z.push + release + felt;
    let mut threat = 0.0;
    let mut broken = false;
    let mut gap = cur.gap;
    let step;
    let mut goal = z.rate;
    let mut told: Vec<(&str, f64)>;
    if let Some((a_step, a_rate, a_push)) = base {
        let rel = push - a_push;
        gap += rel;
        gap *= 0.985;
        let over = (gap - 0.03).max(0.0);
        let premium = ((z.rate0 - a_rate) - cur.premium0).max(0.0);
        let board = z.regime == FxRegime::Board || cur.regime == FxRegime::Union;
        let firm = if board { 0.4 } else { 1.0 };
        threat = (over * 5.0 * (1.35 - cover).clamp(0.0, 1.35) * firm - 2.0 * premium - 0.03 * cur.credibility).clamp(0.0, 1.0);
        let auto = (0.75 * controls).min(0.7);
        let bound = a_rate + cur.premium0 + 0.06 * (0.9 - cover).clamp(0.0, 0.9) + 0.12 * gap.clamp(0.0, 0.25) + 0.8 * threat * 0.25;
        goal = auto * z.rate + (1.0 - auto) * bound;
        let left = sum(&|c| usable(c)) / sum(&|c| c.econ.m.imports / c.econ.m.fx / 12.0).max(1e-9);
        let settled = cur.broke.is_none_or(|d| w.date.months_since(d) >= 12);
        let costly = threat > 0.35 && c.econ.x.u_base > 0.0 && c.econ.m.unemployment > c.econ.x.u_base + 0.06;
        broken = settled && over > 0.02 && if board { left < 0.4 && (!shared(&z.anchor) || gap > 0.2) } else { left < 1.0 || costly || threat > 0.35 && cover < 0.3 };
        step = if broken { a_step + 0.55 * gap.max(0.05) } else { a_step };
        told = vec![(ANCHOR, a_step)];
        if broken { told.push(("why.fx.break", step - a_step)); }
    } else {
        gap *= 0.9;
        let natural = push * (1.0 - z.hold) + z.crawl;
        let want = if z.regime == FxRegime::Managed && cur.parity > 0.0 {
            let fx = (c.econ.m.fx / cur.parity).max(1e-9).ln() - z.slide;
            let to = (fx + natural).clamp(fx.min(-cur.band), fx.max(cur.band));
            gap += natural - (to - fx);
            to - fx - z.slide
        } else { natural };
        gap += push - natural;
        if z.regime == FxRegime::Managed && cur.parity > 0.0 && gap > 0.06 { threat = ((gap - 0.05) * 3.0 * (1.2 - cover).clamp(0.0, 1.2)).clamp(0.0, 1.0); }
        let left = sum(&|c| usable(c)) / sum(&|c| c.econ.m.imports / c.econ.m.fx / 12.0).max(1e-9);
        if z.regime == FxRegime::Managed && cur.band < 0.14 && gap > 0.05 && (left < 1.0 || threat > 0.4 && cover < 0.3) { broken = true; }
        step = want.max(-0.06) + if broken { 0.5 * gap } else { 0.0 };
        told = FORCES.into_iter().zip(z.parts).chain([("why.fx.shock", release), ("why.fx.bought", felt)]).map(|(k, v)| (k, v * (1.0 - z.hold))).collect();
        told.push(("why.fx.crawl", z.crawl));
        told.push(("why.fx.band", want.max(-0.06) - natural));
        if broken { told.push(("why.fx.break", 0.5 * gap)); }
        goal += 0.15 * threat;
    }
    let _ = env;
    let wish = goal + cur.basis;
    let served = if cur.yields > 0 { (c.econ.x.expected * 0.7).max(0.0) - wish } else { 0.0 }.min(0.0);
    let wish = wish + served;
    let goal = wish.clamp(0.0, 2.0);
    let infl = c.econ.m.inflation - aim(st, c);
    let auto = if cur.forced.is_some() || cur.yields > 0 || fixed(z.regime) && base.is_some() { 0.0 } else if infl < 0.005 && z.rate0 < 0.004 { (3.0 * (-wish).max(0.0)).min(0.12) } else if c.econ.x.bonds.central > cur.central0 * c.econ.m.gdp + 0.001 * c.econ.m.gdp && z.rate0 > 0.015 { -0.02 } else { 0.0 };
    let led = base.is_some() || threat > 0.0;
    let mine = z.rate0 + (goal - z.rate0) * st.bank.pace(goal - z.rate0, led);
    let vote = if fixed(z.regime) { None } else { w.minds.rate(c.id, w.date) };
    let next = cur.forced.or(vote).unwrap_or(mine);
    let hold = if broken { 0.0 } else { z.hold };
    if fixed(z.regime) && z.ids.len() > 1 { pool(w, &z.ids); }
    for i in &z.ids {
        let c = &mut w.countries[*i];
        let (target, now) = (aim(st, c), c.econ.m.inflation);
        c.econ.x.ext_value = (c.econ.x.ext_value * step.exp()).clamp(1e-15, 1e15);
        if c.why.on() { c.why.book.coin = told.iter().map(|(k, v)| (k.to_string(), *v)).collect(); }
        c.econ.m.policy_rate = next;
        if z.regime == FxRegime::Managed { c.econ.x.cur.parity *= z.slide.exp(); }
        let share = c.econ.m.gdp / c.econ.m.fx / y_usd;
        reserve_step(st, c, bought * share, hold);
        let x = &mut c.econ.x;
        settle_neutral(x, target, now);
        x.cur.gap = if broken { gap * if fixed(z.regime) { 0.1 } else { 0.45 } } else { gap };
        x.cur.threat = if broken { 0.0 } else { threat };
        x.cur.cover = cover;
        x.cur.jolt -= release;
        x.cur.basis *= 1.0 - 1.0 / 84.0;
        x.cur.auto = auto;
        x.cur.next = cur.forced.unwrap_or(next + (goal - next) * st.bank.pace(goal - next, led));
        if x.cur.forced.is_some() { x.cur.forced_left -= 1; if x.cur.forced_left <= 0 { x.cur.forced = None; } }
        if base.is_some() { x.cur.reasons.push(("why.rate_anchor".into(), goal - z.rate)); }
        x.cur.yields = (x.cur.yields - 1).max(0);
        if served < -1e-4 { x.cur.reasons.push(("why.rate_debt".into(), served)); }
        if x.cur.basis.abs() > 1e-4 { x.cur.reasons.push(("why.rate_habit".into(), x.cur.basis)); }
        if cur.forced.is_some() { x.cur.reasons.push(("why.rate_order".into(), next - goal)); } else if (next - goal).abs() > 1e-4 { x.cur.reasons.push((if vote.is_some() { "why.rate_vote" } else { "why.rate_pace" }.into(), next - goal)); }
        if x.cur.intervene_left > 0 { x.cur.intervene_left -= 1; if x.cur.intervene_left == 0 { x.cur.intervene = 0.0; } }
    }
    if !fixed(z.regime) { w.minds.ruled(w.countries[big].id, w.date, mine); }
    if broken { collapse(w, big, &z.ids, step); }
    (step, next)
}

fn pool(w: &mut World, ids: &[usize]) {
    let state: Vec<(f64, f64)> = ids.iter().map(|i| { let c = &w.countries[*i]; let month = (c.econ.m.imports / c.econ.m.fx / 12.0).max(1e-9); let owed = (c.econ.ledger.balance(c.econ.fx_dealer) / c.econ.m.fx).max(0.0); ((owed + 1.5 * month - usable(c)).max(0.0), (usable(c) - owed - 3.0 * month).max(0.0)) }).collect();
    let (short, spare) = state.iter().fold((0.0, 0.0), |a, s| (a.0 + s.0, a.1 + s.1));
    let moved = (0.5 * short).min(0.2 * spare);
    if moved <= 1e-9 { return; }
    for (i, (need, extra)) in ids.iter().zip(state) {
        let v = moved * (need / short - extra / spare);
        let c = &mut w.countries[*i];
        change_reserves(c, v);
        c.econ.x.books.union -= v;
    }
}

fn race(x: &EconX, year: f64) -> f64 { let n = crate::state::near(x); let e = yearly(x.expected); e + n * (yearly(crate::state::fresh(x, year)) - e) }
fn grown(x: &EconX) -> Option<f64> { let v = &x.gdp_real_months; let n = v.len(); (n > 15).then(|| v[n - 3..].iter().sum::<f64>() / v[n - 15..n - 12].iter().sum::<f64>().max(1e-9) - 1.0) }
fn usual(c: &Country) -> f64 { c.econ.x.cur.usual.unwrap_or(c.econ.m.growth) }

fn rebuild(st: &Stat, c: &Country) -> f64 {
    let (m, cur) = (&c.econ.m, &c.econ.x.cur);
    if cur.regime == FxRegime::Adopted || c.currency.code == "EUR" || cur.threat > 0.0 || cur.cover0 <= 0.0 { return 0.0; }
    st.cash.rebuild * (cur.cover0 - coverage(c)).max(0.0) * (0.25 * m.imports + 0.12 * deposits(c)) / m.fx
}

fn reserve_step(st: &Stat, c: &mut Country, bought: f64, hold: f64) {
    let bought = if bought > 0.0 { bought } else { bought - rebuild(st, c) };
    let fx = c.econ.m.fx;
    let (cb, dealer) = (c.econ.central_bank, c.econ.fx_dealer);
    if bought > 0.0 {
        let q = bought.min(usable(c) * 0.5);
        let sent = c.econ.ledger.retire(dealer, q * fx, Flow::AssetSale);
        change_reserves(c, -sent / fx);
    } else if bought < 0.0 { let paid = c.econ.ledger.issue(dealer, -bought * fx, Flow::AssetSale); change_reserves(c, paid / fx); }
    let bal = c.econ.ledger.balance(dealer);
    let pegged = fixed(c.econ.x.cur.regime) || c.econ.x.cur.regime == FxRegime::Union && hold >= 1.0;
    let spare = if pegged { 1.0 } else { ((months_of_imports(c) - 2.0) / 3.0).clamp(0.0, 1.0) * ((coverage(c) - 0.35) / 0.4).clamp(0.0, 1.0) * if c.econ.x.cur.cover0 > 0.0 { (coverage(c) / c.econ.x.cur.cover0).min(1.0) } else { 1.0 } };
    let v = bal * (0.05 + 0.5 * hold) * if bal > 0.0 { spare } else { 1.0 };
    if v > 0.0 {
        let v = v.min(usable(c) * fx * if hold > 0.9 { 0.3 } else { 0.08 });
        let q = c.econ.ledger.pay(dealer, cb, v, Flow::AssetSale);
        c.econ.ledger.retire(cb, q, Flow::AssetSale);
        change_reserves(c, -q / fx);
    } else { let q = c.econ.ledger.issue(dealer, -v, Flow::AssetSale); change_reserves(c, q / fx); }
    let bal = c.econ.ledger.balance(dealer);
    capital(c, bal * 0.07, Flow::AssetSale);
}

fn collapse(w: &mut World, big: usize, ids: &[usize], step: f64) {
    let id = CountryId(big as u16);
    let date = w.date;
    let old = w.countries[big].econ.x.cur.regime;
    let again = w.countries[big].econ.x.cur.broke.is_some_and(|d| date.months_since(d) < 60);
    let ruin = { let x = &w.countries[big].econ.x; again && x.default_months > 60 && !shared(&x.cur.anchor) };
    let kept = old == FxRegime::Union || old == FxRegime::Board && !ruin || old == FxRegime::Peg && !again;
    let cause = w.cause(None, if kept { "cause.peg_moved" } else { "cause.peg_broken" }, args! {"country" => EntityRef::Country(id)}, false);
    let drop = (1.0 - (-step).exp()) * 100.0;
    let hard = if kept { 0.4 } else { 1.0 };
    for i in ids {
        let c = &mut w.countries[*i];
        let cur = &mut c.econ.x.cur;
        if !kept { cur.regime = FxRegime::Float; cur.anchor = "USD".into(); }
        cur.broke = Some(date);
        cur.credibility *= 1.0 - 0.45 * hard;
        cur.jolt += 0.12 * hard;
        cur.cause = Some(cause);
        c.econ.x.panic = (c.econ.x.panic + 0.15 * hard).min(1.0);
        c.econ.x.expected += 0.15 * hard * step.max(0.0);
        c.econ.m.business_confidence *= 1.0 - 0.2 * hard;
    }
    w.emit(Event::new(if kept { "peg_moved" } else { "peg_broken" }, if kept { 48.0 } else { 66.0 }).country(id).cause(cause).args(args! {"country" => EntityRef::Country(id), "drop" => drop.round() as i64}));
}

pub fn dollar_yield(b: &Debt, w: &World) -> f64 { leader(w, "USD").map_or(b.dollar_yield, |c| w.country(c).econ.m.bond_yield) }

pub fn debt_terms(b: &Debt, r: &Yields, d: &GameData, w: &mut World) {
    let dollar = dollar_yield(b, w);
    for c in &mut w.countries {
        let hard = debt_share(d, c);
        let def = &d.countries[c.id.i()];
        let (m, x) = (&c.econ.m, &mut c.econ.x);
        x.cur.fx_debt = hard;
        let dear = (m.bond_yield - m.policy_rate - crate::state::term(r, x.expected, m.policy_rate)).max(0.0);
        x.owing.hard = (dollar + dear).min(m.bond_yield.max(dollar)) * b.seasoned * x.cheap[0];
        let paying = x.bonds.total().max(1e-9);
        let abroad = x.bonds.foreign * hard / paying;
        if let Some(rate) = def.ind.get("debt_rate") {
            let part = (rate / (abroad * x.owing.hard + (1.0 - abroad) * x.avg_yield).max(1e-6)).min(1.0);
            x.owing.hard *= part;
            x.avg_yield = (rate - abroad * x.owing.hard).max(0.0) / (1.0 - abroad).max(1e-6);
        }
    }
}

fn burden(c: &mut Country, ratio: f64) {
    let up = (ratio - 1.0).clamp(-0.5, 3.0);
    let phi = c.econ.x.cur.fx_debt;
    let part = c.econ.x.bonds.foreign * phi;
    let add = part * up;
    c.econ.x.bonds.foreign += add;
    c.econ.x.owing.run.currency += add + c.econ.x.owed_abroad() * c.econ.m.fx * (1.0 - 1.0 / ratio.max(1e-9));
    let more = crate::books::dearer(c, up);
    let x = &mut c.econ.x;
    x.cur.debt_gain = x.cur.debt_gain * 11.0 / 12.0 + add + more;
    x.expected += (ratio.ln().clamp(-0.1, 0.5)) * (0.08 + 0.12 * (1.0 - x.cur.credibility) + 0.2 * x.cur.dollar) * 0.5;
}

fn governors(st: &Stat, w: &mut World) {
    let now: Vec<Option<(PersonId, f64, f64)>> = w.countries.iter().map(|c| governor(w, c.id).map(|p| { let (h, l) = person_stance(w, c.id, p); (p, h, l) })).collect();
    for (c, g) in w.countries.iter_mut().zip(now) {
        let indep = c.policies[st.p.cb_independence];
        descend(st, c);
        let target = aim(st, c);
        let gap = (c.econ.m.inflation - target).abs();
        let up = c.econ.m.inflation > target;
        let cur = &mut c.econ.x.cur;
        match g {
            Some((p, h, l)) => {
                if cur.governor.is_some_and(|q| q != p) {
                    let worse = (l - cur.loyal).max(0.0);
                    cur.credibility *= 1.0 - 0.35 * indep * worse;
                    cur.jolt += 0.08 * worse;
                    cur.lean *= 0.5;
                }
                cur.governor = Some(p);
                cur.hawk = h;
                cur.loyal = l;
            }
            None => { cur.governor = None; cur.hawk *= 0.95; cur.loyal += (0.3 - cur.loyal) * 0.1; }
        }
        let e = (indep * (1.0 - 0.5 * cur.loyal)).max(0.0);
        let to = credible(e / 0.85, gap * if up { 1.0 } else { 0.5 }, cur.lean.abs()) - if cur.forced.is_some() { 0.12 } else { 0.0 };
        cur.credibility += (to.max(0.03) - cur.credibility) * 0.035;
        cur.lean *= 0.92;
        if let Some(until) = cur.guide_until && w.date >= until {
            let went = c.econ.m.policy_rate - cur.guide_from;
            let kept = if cur.guide == 0.0 { went.abs() < 0.004 } else { went * cur.guide.signum() > 0.0015 };
            cur.credibility = (cur.credibility + if kept { 0.03 } else { -0.08 }).clamp(0.03, 0.97);
            cur.guide_until = None;
            cur.guide = 0.0;
        }
    }
}

fn loans(w: &mut World) {
    let date = w.date;
    let mut back: Vec<(CountryId, f64, f64)> = vec![];
    for c in &mut w.countries {
        let due: Vec<Swap> = c.econ.x.cur.swaps.iter().filter(|s| s.until <= date).cloned().collect();
        c.econ.x.cur.swaps.retain(|s| s.until > date);
        for s in due {
            let owed = s.usd * 1.03;
            let paid = owed.min(usable(c));
            change_reserves(c, -paid);
            back.push((s.from, paid, s.usd));
            let fx = c.econ.m.fx;
            c.econ.x.books.swaps += s.usd;
            c.econ.x.books.run.swaps += (s.usd - paid) * fx;
            if paid < owed { c.econ.x.bonds.foreign += (owed - paid) * fx; c.econ.x.owing.run.assumed += (owed - paid) * fx; c.econ.x.cur.credibility *= 0.8; }
        }
    }
    for (id, paid, lent) in back {
        let c = w.country_mut(id);
        change_reserves(c, paid);
        c.econ.x.books.swaps -= lent;
        c.econ.x.books.run.swaps += (paid - lent) * c.econ.m.fx;
    }
}

fn program(st: &Stat, w: &mut World) {
    for c in &mut w.countries {
        if c.econ.x.cur.freeze > 0 { c.econ.x.cur.freeze -= 1; }
        let ordered = c.econ.x.cur.qe_left > 0;
        if ordered { c.econ.x.cur.qe_left -= 1; }
        let v = if ordered { c.econ.x.cur.qe } else { c.econ.x.cur.auto } / 12.0 * c.econ.m.gdp;
        if v == 0.0 { continue; }
        let dealer = c.econ.fx_dealer;
        let stakes = crate::books::stakes(&c.regions);
        let Country { regions, econ, .. } = c;
        let part = crate::books::shared_out(&econ.x.bonds, st.debt.buyers);
        let b = &mut econ.x.bonds;
        if v > 0.0 {
            let (a, f, h) = ((part[0] * v).min(b.bank), (part[1] * v).min(b.foreign), (part[2] * v).min(b.domestic));
            let mut got = 0.0;
            for (r, stake) in regions.iter_mut().zip(&stakes) { for (k, s) in stake.iter().enumerate() { let q = econ.ledger.issue(r.groups[k].acc, h * s, Flow::AssetSale); r.econ.bonds[k] -= q; got += q; } }
            let out = econ.ledger.issue(dealer, f, Flow::AssetSale);
            b.bank -= a;
            b.domestic -= got;
            b.foreign -= out;
            b.central += a + got + out;
        } else {
            let v = (-v).min(b.central);
            let mut got = 0.0;
            for (r, stake) in regions.iter_mut().zip(&stakes) { for (k, s) in stake.iter().enumerate() { let acc = r.groups[k].acc; let q = econ.ledger.retire(acc, (part[2] * v * s).min(econ.ledger.balance(acc) * st.debt.savers_sold), Flow::AssetSale); r.econ.bonds[k] += q; got += q; } }
            b.domestic += got;
            b.bank += v - got;
            b.central -= v;
        }
        if econ.m.inflation > 0.03 && v > 0.0 { econ.x.expected += 0.12 * v / econ.m.gdp.max(1e-9); }
        if ordered && econ.x.cur.qe_left == 0 { econ.x.cur.qe = 0.0; }
    }
}
pub fn yield_shift(x: &EconX, gdp: f64) -> f64 { (-0.045 * (x.bonds.central / gdp.max(1e-9) - x.cur.central0)).clamp(-0.02, 0.03) }

fn transitions(st: &Stat, w: &mut World, data: &GameData) {
    let date = w.date;
    let ready: Vec<CountryId> = w.countries.iter().filter(|c| c.econ.x.cur.moving.as_ref().is_some_and(|m| m.ready <= date)).map(|c| c.id).collect();
    for id in ready {
        let Some(m) = w.country_mut(id).econ.x.cur.moving.take() else { continue };
        switch(st, w, data, id, &m);
    }
}

pub fn switch(st: &Stat, w: &mut World, data: &GameData, id: CountryId, m: &Move) {
    let date = w.date;
    let old = w.country(id).econ.x.cur.regime;
    let leaving = matches!(old, FxRegime::Union | FxRegime::Adopted);
    let joins = matches!(m.to, FxRegime::Union | FxRegime::Adopted);
    let other = leader(w, &m.anchor).map(|k| { let c = w.country(k); (c.currency.clone(), c.econ.m.fx) });
    let c = w.country_mut(id);
    if leaving && !joins {
        let short: String = c.iso3.chars().take(2).chain("N".chars()).collect();
        c.currency = CurrencyDef { code: short, name_pl: data.text("pl", "currency.new").into(), name_en: data.text("en", "currency.new").into(), per_usd: c.currency.per_usd };
        let x = &mut c.econ.x;
        x.cur.fx_debt = 0.75;
        x.cur.jolt += 0.28;
        x.cur.credibility *= 0.5;
        x.panic = (x.panic + 0.3).min(1.0);
        x.cur.dollar = (x.cur.dollar - 0.12).max(-0.12);
        crate::books::renamed(st, c);
    }
    if joins && let Some((cur, fx)) = &other {
        c.currency = CurrencyDef { per_usd: cur.per_usd * fx / c.econ.m.fx.max(1e-12), ..cur.clone() };
        let x = &mut c.econ.x;
        x.cur.fx_debt = 0.05;
        x.books.part = 0.0;
        x.cur.gap = 0.0;
        x.cur.jolt = 0.0;
        x.cur.forced = None;
        x.cur.credibility = x.cur.credibility.max(0.6);
    }
    let anchor = other.as_ref().map_or(1.0, |o| o.1);
    let (rate, mine) = (c.econ.m.policy_rate, c.econ.m.fx);
    let cur = &mut c.econ.x.cur;
    cur.regime = m.to;
    cur.anchor = m.anchor.clone();
    cur.band = m.band;
    cur.parity = if m.to == FxRegime::Managed { mine } else { mine / anchor };
    cur.since = Some(date);
    cur.cause = Some(m.cause);
    cur.basis *= 0.5;
    if fixed(m.to) { cur.forced = None; }
    let base = leader(w, &m.anchor).map_or(rate, |k| w.country(k).econ.m.policy_rate);
    w.country_mut(id).econ.x.cur.premium0 = (rate - base).clamp(0.0, 0.05);
    let key = if joins { "currency_joined" } else if leaving { "currency_left" } else { "regime_changed" };
    w.emit(Event::new(key, if joins || leaving { 62.0 } else { 38.0 }).country(id).cause(m.cause).args(args! {"country" => EntityRef::Country(id), "regime" => format!("#regime.{}", regime_id(m.to)), "currency" => m.anchor.clone()}));
}

pub fn trade_weight(st: &Stat, c: &Country, f: &Firm) -> f64 {
    let x = &c.econ.x;
    let i = f.industry.i();
    let (mut out, mut all) = (0.0, 0.0);
    for g in 0..st.ng { if let Some((_, o)) = st.makers[g].iter().find(|m| m.0 == i) { let k = x.mix[i][*o]; let q = c.econ.exports[g] / (c.econ.supply[g] - c.econ.imports[g] + 1e-12).max(1e-9); out += k * q.clamp(0.0, 1.0) * st.trad[g]; all += k; } }
    let sold = if all > 0.0 { out / all } else { 0.0 };
    let inputs: f64 = st.inputs[i].iter().map(|(g, a)| a * x.mu[*g]).sum();
    let debt = (f.debt / f.revenue_y.max(1e-9)).min(3.0) * x.books.part;
    sold - inputs - 0.35 * debt
}

pub fn touched(st: &Stat, c: &Country, weaker: f64, limit: usize) -> Vec<(EntityRef, f64, &'static str)> {
    let mut v: Vec<(f64, EntityRef, f64)> = c.firms.iter().filter(|f| !f.bankrupt && f.revenue_y > 0.0).map(|f| { let k = trade_weight(st, c, f); (k.abs() * f.revenue_y, EntityRef::Firm(f.id), k) }).filter(|v| v.2.abs() > 0.08).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<(EntityRef, f64, &'static str)> = v.into_iter().take(limit).map(|(_, e, k)| { let m = (k * weaker * 2.5).clamp(-0.8, 0.8); (e, m, if m > 0.0 { if k > 0.0 { "why.export_gain" } else { "why.import_relief" } } else if k > 0.0 { "why.export_loss" } else { "why.import_cost" }) }).collect();
    let open = (c.econ.m.imports / c.econ.m.gdp.max(1e-9)).min(1.0);
    for g in [8u8, 0, 9] { out.push((EntityRef::Group(c.id, g), (-weaker * open * 1.2).clamp(-0.5, 0.5), if weaker > 0.0 { "why.dearer_imports" } else { "why.cheaper_imports" })); }
    out
}

fn consequences(st: &Stat, w: &mut World) {
    let date = w.date;
    let mut list = vec![];
    for c in &mut w.countries {
        let h = &c.econ.x.cur.history;
        if h.len() < 4 { continue; }
        let move_ = (c.econ.m.fx / h[h.len() - 4][0].max(1e-12)).ln();
        if move_.abs() < 0.07 || !c.econ.x.quiet_ok("fx", date) { continue; }
        c.econ.x.quiet.push(("fx".into(), date.plus(7)));
        let cause = c.econ.x.cur.cause.filter(|_| c.econ.x.cur.since.is_some_and(|s| date.months_since(s) < 8) || move_ > 0.15);
        list.push((c.id, move_, cause));
    }
    for (id, v, cause) in list {
        let cause = cause.unwrap_or_else(|| w.cause(None, if v > 0.0 { "cause.currency_fall" } else { "cause.currency_rise" }, args! {"country" => EntityRef::Country(id)}, false));
        let hits = touched(st, w.country(id), v, if w.country(id).full() { 24 } else { 4 });
        for (e, m, _) in hits { w.impact(e, m, 0.0, cause); }
        let size = ((v.abs().exp() - 1.0) * 100.0).round() as i64;
        w.emit(Event::new(if v > 0.0 { "currency_fall" } else { "currency_rise" }, (24.0 + 90.0 * v.abs()).min(60.0)).country(id).cause(cause).args(args! {"country" => EntityRef::Country(id), "change" => size}));
    }
}

fn shrink(p: &mut Pnl, k: f64) { for v in [&mut p.revenue, &mut p.inputs, &mut p.energy, &mut p.wages, &mut p.tax, &mut p.audit, &mut p.subsidy, &mut p.interest, &mut p.carbon, &mut p.other, &mut p.crime] { *v /= k; } }

pub fn rescale(w: &mut World, id: CountryId, k: f64) {
    if !(k.is_finite() && k > 0.0) || k == 1.0 { return; }
    for p in w.network.projects.iter_mut().filter(|p| p.owner == id) { for v in [&mut p.cost, &mut p.spent, &mut p.price] { *v /= k; } }
    let Country { regions, firms, econ, history, market, why, .. } = w.country_mut(id);
    market.money(1.0 / k);
    why.reform(k);
    econ.x.stake /= k;
    for key in ["gdp", "cpi", "wage", "fx", "exports", "imports", "revenue", "spending", "debt"] { if let Some(v) = history.get_mut(key) { v.iter_mut().for_each(|q| *q = (*q as f64 / k) as f32); } }
    econ.x.cur.history.iter_mut().for_each(|h| h[0] /= k);
    econ.x.homes.history.iter_mut().for_each(|h| h[1] *= k);
    let Econ { gov, ledger, bank, plants, price, loans, bad_loans, bank_equity, m, x, .. } = econ;
    let moved: Vec<f64> = ledger.take_treasury().iter().map(|v| v / k).collect();
    let exact = ledger.balance(*gov) / k;
    let last = ledger.open(AccKind::Bank, false);
    for n in 0..last.0 {
        let a = Acc(n);
        let gap = ledger.balance(a) * (1.0 / k - 1.0);
        if gap > 0.0 { ledger.issue(a, gap, Flow::Other); } else { ledger.retire(a, -gap, Flow::Other); }
    }
    ledger.take_treasury();
    ledger.put_treasury(&moved);
    let rounding = ledger.balance(*gov) - exact;
    let _ = bank;
    let cut = |v: &mut [f64]| v.iter_mut().for_each(|q| *q /= k);
    cut(price);
    for v in [loans, bad_loans, bank_equity, &mut m.gdp, &mut m.cpi, &mut m.wage, &mut m.fx, &mut m.exports, &mut m.imports, &mut m.revenue, &mut m.spending, &mut m.debt] { *v /= k; }
    for v in [&mut x.pd, &mut x.landed, &mut x.pool, &mut x.import_bill, &mut x.import_duty, &mut x.import_freight, &mut x.ex_paid, &mut x.cost, &mut x.capex_plan, &mut x.gov_plan, &mut x.program_goods, &mut x.army.keep.plan, &mut x.army.build.plan, &mut x.army.rest.plan, &mut x.price_prev, &mut x.gdp_months, &mut x.cpi_months, &mut x.core_months] { cut(v); }
    if let Some(p) = &mut x.fiscal.procedure { for v in [&mut p.base, &mut p.path, &mut p.raised] { *v /= k; } }
    for v in [&mut x.ahead.owed, &mut x.ahead.monthly] { *v /= k; }
    cut(&mut x.wage);
    cut(&mut x.cur.invoice);
    cut(&mut x.va_month);
    cut(&mut x.final_use);
    x.va_year.iter_mut().for_each(|v| cut(v));
    x.final_year.iter_mut().for_each(|v| cut(v));
    for v in [&mut x.army.keep.paid, &mut x.army.build.paid, &mut x.army.rest.paid, &mut x.month_imports, &mut x.month_exports, &mut x.hh_loans, &mut x.capital_in, &mut x.printed, &mut x.plan_gdp, &mut x.new_loans, &mut x.product_tax, &mut x.cpi_now, &mut x.core_now, &mut x.month_wages, &mut x.profits, &mut x.index_base, &mut x.capex_goal, &mut x.vat_due, &mut x.excise_due, &mut x.ext_value, &mut x.cb_loss, &mut x.homes.cost0, &mut x.homes.lent, &mut x.homes.lost, &mut x.books.owed, &mut x.books.seen, &mut x.books.shares, &mut x.books.capital, &mut x.books.rest] { *v /= k; }
    x.freight_fill *= k;
    for v in [&mut x.bonds.bank, &mut x.bonds.central, &mut x.bonds.foreign, &mut x.bonds.domestic, &mut x.owing.debt, &mut x.owing.cash] { *v /= k; }
    x.owing.cash += rounding;
    cut(&mut x.owing.named);
    cut(&mut x.books.held);
    cut(&mut x.books.parts);
    for v in x.books.coupon.cells().into_iter().chain(x.books.paid.iter_mut().flat_map(|b| b.cells())) { *v /= k; }
    for v in x.books.run.cells().into_iter().chain(x.books.month.cells()) { *v /= k; }
    for v in [&mut x.books.balance, &mut x.books.revalued, &mut x.books.traded].into_iter().chain(x.books.past.iter_mut()) { for v in v.cells() { *v /= k; } }
    for v in [&mut x.owing.run, &mut x.owing.month, &mut x.owing.year].into_iter().chain(x.owing.past.iter_mut()) { for v in v.cells() { *v /= k; } }
    for v in [&mut x.shadow.revenue, &mut x.shadow.laundered, &mut x.shadow.bribes, &mut x.shadow.seized, &mut x.shadow.value_added] { *v /= k; }
    cut(&mut x.own.year);
    cut(&mut x.own.value);
    for v in x.ind_pnl.iter_mut().chain(x.ind_avg.iter_mut()) { shrink(v, k); }
    for i in x.budget.revenue.iter_mut().chain(x.budget.spending.iter_mut()) { for v in i.cells() { *v /= k; } }
    for v in x.month_budget.iter_mut().chain(x.gov_keys.iter_mut()) { v.1 /= k; }
    for p in &mut x.month_parts { cut(&mut p.1); }
    for r in regions.iter_mut() {
        let e = &mut r.econ;
        cut(&mut e.price);
        for v in [&mut e.plan, &mut e.earned, &mut e.other_income, &mut e.steady, &mut e.spent] { cut(v); }
        cut(&mut e.own.cash);
        cut(&mut e.small_by);
        for v in [&mut e.gdp_y, &mut e.gdp_m, &mut e.small_debt, &mut e.capex] { *v /= k; }
        cut(&mut e.home.loans);
        cut(&mut e.home.aided);
        cut(&mut e.bonds);
        for v in [&mut e.home.base, &mut e.home.income0] { *v /= k; }
        shrink(&mut e.small_pnl, k);
        shrink(&mut e.small_avg, k);
        for g in &mut r.groups { g.debt /= k; }
    }
    for f in firms.iter_mut() {
        for v in [&mut f.debt, &mut f.share_price, &mut f.revenue_y, &mut f.profit_y, &mut f.hidden] { *v /= k; }
        f.profit_hist.iter_mut().for_each(|v| *v /= k as f32);
        shrink(&mut f.pnl, k);
        shrink(&mut f.pnl_avg, k);
    }
    for p in plants.iter_mut() { p.profit /= k; }
}

pub fn reforms(_st: &Stat, w: &mut World) {
    for n in 0..w.countries.len() {
        let id = CountryId(n as u16);
        let cpi = w.countries[n].econ.m.cpi;
        if cpi < 1000.0 || matches!(w.countries[n].econ.x.cur.regime, FxRegime::Union | FxRegime::Adopted) { continue; }
        let zeros = cpi.log10().floor() as i32;
        redenominate(w, id, zeros, None);
    }
}

pub fn redenominate(w: &mut World, id: CountryId, zeros: i32, cause: Option<CauseId>) {
    let c = w.country_mut(id);
    let grown = (c.econ.m.cpi.max(1e-9).log10().floor() as i32).clamp(0, zeros);
    c.currency.per_usd /= 10f64.powi(zeros - grown);
    rescale(w, id, 10f64.powi(grown));
    let cause = cause.unwrap_or_else(|| w.cause(Some(id), "cause.price_spiral", args! {}, false));
    let x = &mut w.country_mut(id).econ.x;
    x.expected = 0.7 * x.expected;
    w.emit(Event::new("redenomination", 45.0).country(id).cause(cause).args(args! {"country" => EntityRef::Country(id), "zeros" => zeros}));
}
