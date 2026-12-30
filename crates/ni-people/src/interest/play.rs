use crate::rules::rules;
use super::{deals::{self, New}, giving, lawless, leader, offers::{self, Want}, purse, strength};
use crate::{attitude::*, make::*};
use ni_core::{model::market::{Fill, Order}, prelude::*};
use EntityRef as E;

fn takes(w: &World, d: &GameData, c: CountryId, p: PersonId, x: &Want, amount: f64) -> bool { offers::agrees(w, d, c, p, amount, x.what) > 0.0 }
fn dares(w: &World, d: &GameData, c: CountryId, x: &Want) -> bool {
    let t = &w.person(x.by).traits;
    let grave = 0.5;
    0.02 + 0.55 * lawless(w, d, c) + 0.2 * t.greed + 0.12 * t.courage - 0.6 * t.integrity - grave * strength(w, d, c) * (1.1 - 0.5 * t.cunning) * 0.45 + 0.02 * (1.0 + x.gain / income_unit(w, c)).ln() > 0.2
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let d = ctx.data;
    let mut rng = ctx.rng("people.interest.play", c.0 as u64);
    let rot = lawless(w, d, c);
    let boss = leader(w, c);
    let meets = 1 + usize::from(rot > 0.45) + usize::from(rot > 0.7 && w.date.0 % 2 == 0);
    let crowd: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && Some(p.id) != boss && purse::powerful(p)).map(|p| p.id).collect();
    if crowd.is_empty() { return; }
    for _ in 0..meets {
        let pick = rng.next_u64() >> 8;
        match pick % 6 {
            0 | 1 => business(w, ctx, c, &crowd, pick, &mut rng),
            2 => votes(w, ctx, c, &crowd, pick, &mut rng),
            3 => verdicts(w, ctx, c, &crowd, pick, &mut rng),
            4 => insiders(w, ctx, c, &crowd, pick),
            _ => circle(w, ctx, c, pick, rot),
        }
    }
}
fn business(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId], pick: u64, rng: &mut Rng) {
    let list = offers::firm_wants(w, ctx.data, c, pick / 6);
    let Some(x) = rng.pick(&list).cloned() else { return };
    if !dares(w, ctx.data, c, &x) { return; }
    let desk = |p: &&PersonId| w.person(**p).office.is_some_and(|o| match x.what { "permit" => matches!(o, Office::Finance | Office::Economy | Office::Justice), _ => matches!(o, Office::Economy | Office::Energy | Office::Defense | Office::Health | Office::Education) }) || x.what == "contract" && w.person(**p).roles.contains(&Role::Governor);
    let gates: Vec<PersonId> = crowd.iter().filter(desk).copied().filter(|p| *p != x.by).collect();
    let Some(p) = rng.pick(&gates).copied() else { return };
    let amount = x.amount * if x.what == "contract" { 0.6 } else { 0.8 };
    if !takes(w, ctx.data, c, p, &x, amount) { spurn(w, ctx, c, p, x.by); return; }
    let got = deals::fund(w, ctx.data, x.from, Some(x.by), c, amount);
    if got <= 0.0 { return; }
    purse::bribe(w, ctx.data, p, got);
    if let (Some(f), "permit") = (x.firm, x.what) { let f = w.firm_mut(f); f.tax_evasion = (f.tax_evasion + 0.12).min(0.7); }
    let state = if x.what == "contract" { DealState::Pending } else { DealState::Done };
    let via = friend(w, c, p, x.by);
    deals::record(w, New { country: c, what: x.what, payer: x.from, by: Some(x.by), taker: p, via, matter: x.matter, firm: x.firm, amount: got, rest: 0.0, months: 18, state, knows: vec![] });
}
fn spurn(w: &mut World, ctx: &Ctx, c: CountryId, p: PersonId, by: PersonId) {
    let rs = rules(ctx.data);
    let t = w.person(p).traits;
    deals::sour(w, by, p, -0.08, "memory.interest_refused", rs);
    if t.integrity * (0.5 + t.courage) * strength(w, ctx.data, c) > 0.42 { super::risk::open(w, ctx, c, by, "reported", 0.4); }
}
fn friend(w: &World, c: CountryId, a: PersonId, b: PersonId) -> Option<PersonId> {
    if w.person(b).traits.cunning < 0.45 { return None; }
    w.ties.of(E::Person(a)).filter(|t| matches!(t.kind, TieKind::Friend | TieKind::Family) && t.strength > 0.35).filter_map(|t| if let E::Person(q) = t.to { Some(q) } else { None }).find(|q| *q != b && w.person(*q).active() && w.person(*q).country == c && !matches!(w.person(*q).roles[0], Role::Journalist | Role::Editor))
}
fn votes(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId], pick: u64, rng: &mut Rng) {
    let list = offers::law_wants(w, ctx, c, 1);
    let Some(x) = list.first().cloned() else { return };
    if !dares(w, ctx.data, c, &x) { return; }
    let (Some(id), want) = deals::parse_law(&x.matter) else { return };
    let mps: Vec<PersonId> = crowd.iter().copied().filter(|p| w.person(*p).roles.contains(&Role::Mp)).collect();
    let n = 1 + (pick / 6 % 3) as usize;
    for _ in 0..n {
        let Some(p) = rng.pick(&mps).copied() else { return };
        let amount = (x.gain * 0.02).clamp(0.5 * income_unit(w, c), 12.0 * income_unit(w, c));
        if !takes(w, ctx.data, c, p, &Want { what: "vote", ..x.clone() }, amount) { continue; }
        let got = deals::fund(w, ctx.data, x.from, Some(x.by), c, amount);
        if got <= 0.0 { return; }
        let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) else { return };
        if b.promises.iter().any(|q| q.0 == p) { continue; }
        b.promises.push((p, if want { 0.25 } else { -0.25 }));
        purse::bribe(w, ctx.data, p, got);
        deals::record(w, New { country: c, what: "vote", payer: x.from, by: Some(x.by), taker: p, via: None, matter: x.matter.clone(), firm: x.firm, amount: got, rest: 0.0, months: 24, state: DealState::Pending, knows: vec![] });
    }
}
fn verdicts(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId], pick: u64, rng: &mut Rng) {
    let probe = w.interest.probes.iter().position(|p| p.country == c && p.stage == ProbeStage::Charged && purse::can_pay(w, p.who) > 6.0 * income_unit(w, c));
    let judges: Vec<PersonId> = crowd.iter().copied().filter(|p| w.person(*p).roles.contains(&Role::Judge)).collect();
    let (Some(i), Some(j)) = (probe, rng.pick(&judges).copied()) else { return business(w, ctx, c, crowd, pick, rng) };
    let who = w.interest.probes[i].who;
    if who == j { return; }
    let amount = (purse::can_pay(w, who) * 0.12).min(80.0 * income_unit(w, c));
    let x = Want { what: "verdict", matter: String::new(), firm: None, from: E::Person(who), by: who, gain: amount * 5.0, amount };
    if !dares(w, ctx.data, c, &x) || !takes(w, ctx.data, c, j, &x, amount) { return; }
    let got = deals::fund(w, ctx.data, x.from, Some(who), c, amount);
    purse::bribe(w, ctx.data, j, got);
    w.interest.probes[i].evidence -= 0.35;
    deals::record(w, New { country: c, what: "verdict", payer: x.from, by: Some(who), taker: j, via: None, matter: String::new(), firm: None, amount: got, rest: 0.0, months: 12, state: DealState::Done, knows: vec![] });
}
pub fn news_on(w: &World, ctx: &Ctx, c: CountryId) -> Option<(FirmId, f64)> { offers::law_wants(w, ctx, c, 1).into_iter().next().map(|x| (x.firm, deals::parse_law(&x.matter).1)).and_then(|(f, up)| f.map(|f| (f, if up { 1.0 } else { -1.0 }))) }
fn insiders(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId], pick: u64) {
    let ministers: Vec<PersonId> = crowd.iter().copied().filter(|p| w.person(*p).office.is_some_and(|o| Office::CABINET.contains(&o))).collect();
    let Some(p) = ministers.get(pick as usize / 6 % ministers.len().max(1)).copied() else { return };
    let t = w.person(p).traits;
    if 0.5 * t.greed + 0.35 * lawless(w, ctx.data, c) - 0.6 * t.integrity - 0.25 * strength(w, ctx.data, c) < 0.12 { return; }
    let Some((f, side)) = news_on(w, ctx, c) else { return };
    let own = w.firm(f).owners.iter().find(|o| o.0 == E::Person(p)).map_or(0.0, |o| o.1 * w.firm(f).share_price * w.firm(f).shares);
    let sum = if side > 0.0 { purse::can_pay(w, p) * 0.15 } else { -0.8 * own };
    if sum != 0.0 { let _ = trade(w, ctx, p, f, sum, true); }
}
pub fn broker(w: &World, c: CountryId, not: PersonId) -> Option<PersonId> { w.people.iter().filter(|p| p.country == c && p.active() && p.id != not && p.roles[0] == Role::Banker).max_by(|a, b| (a.traits.cunning - a.traits.integrity).total_cmp(&(b.traits.cunning - b.traits.integrity)).then(b.id.cmp(&a.id))).map(|p| p.id) }

pub fn trade(w: &mut World, _ctx: &Ctx, p: PersonId, f: FirmId, amount: f64, inside: bool) -> Result<f64, String> {
    let c = w.person(p).country;
    let firm = w.firm(f);
    if firm.bankrupt || f.country() != c { return Err("these shares cannot be traded here".into()); }
    let worth = (firm.share_price * firm.shares).max(1e-9);
    let me = E::Person(p);
    let floor = &w.country(c).market;
    if floor.awake(w.date) && let Some(line) = floor.of(f.idx()) {
        let buy = amount > 0.0;
        let inside = inside && floor.code.insiders > 0.0;
        let have = firm.owners.iter().find(|o| o.0 == me).map_or(0.0, |o| o.1);
        let share = if buy { (amount.min(purse::can_pay(w, p)) / worth).min(0.4 * line.lines()) } else { (-amount / worth).min(have) };
        if buy && share <= 0.0 { return Err("you do not have that much at hand".into()); }
        if share <= 0.0 { return Err("you own no shares of this company".into()); }
        let limit = firm.share_price * if buy { 1.12 } else { 0.88 };
        let until = w.date.plus(3);
        w.country_mut(c).market.order(f.idx(), Order { who: Some(me), buy, share, limit, until, weeks: 8, inside, ..Default::default() });
        return Ok(if buy { share * worth } else { -share * worth });
    }
    if amount > 0.0 {
        let free = 1.0 - firm.owners.iter().map(|o| o.1).sum::<f64>();
        let want = amount.min(free.max(0.0) * worth * 0.5);
        if want < 1e-9 { return Err("there are no free shares of this company".into()); }
        let got = purse::spend(w, p, want, false, 8).sum;
        if got <= 0.0 { return Err("you do not have that much at hand".into()); }
        let s = got / worth;
        let o = &mut w.firm_mut(f).owners;
        match o.iter_mut().find(|x| x.0 == me) { Some(x) => x.1 += s, None => o.push((me, s)) }
        let x = w.person_mut(p);
        if x.fortune.ready { x.fortune.shares += got; purse::settle(x); } else { x.wealth += got; }
        if inside { let b = broker(w, c, p); let sum = got; offers::ongoing(w, c, "insider", E::Firm(f), None, p, sum, b.into_iter().collect()); }
        return Ok(got);
    }
    let have = firm.owners.iter().find(|o| o.0 == me).map_or(0.0, |o| o.1);
    let s = (-amount / worth).min(have);
    if s <= 0.0 { return Err("you own no shares of this company".into()); }
    let got = s * worth;
    let o = &mut w.firm_mut(f).owners;
    if let Some(x) = o.iter_mut().find(|x| x.0 == me) { x.1 -= s; }
    o.retain(|x| x.1 > 1e-9);
    let x = w.person_mut(p);
    if x.fortune.ready {
        purse::absorb(x);
        x.fortune.shares = (x.fortune.shares - got).max(0.0);
        let place = x.country;
        purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place, value: got, declared: true, trace: 0.2, dirty: if inside { 0.5 } else { 0.0 }, frozen: None });
        purse::note(&mut x.fortune, 8, got);
        purse::settle(x);
    }
    if inside { let b = broker(w, c, p); offers::ongoing(w, c, "insider", E::Firm(f), None, p, got, b.into_iter().collect()); }
    Ok(-got)
}

pub fn fills(w: &mut World) {
    let (mine, rest): (Vec<Fill>, Vec<Fill>) = std::mem::take(&mut w.market.fills).into_iter().partition(|x| matches!(x.who, E::Person(_)));
    w.market.fills = rest;
    let mut sums: std::collections::BTreeMap<(PersonId, FirmId, bool), (f64, bool)> = Default::default();
    for x in mine { if let E::Person(p) = x.who { let e = sums.entry((p, x.firm, x.share > 0.0)).or_default(); e.0 += x.money; e.1 |= x.inside; } }
    for ((p, f, buy), (sum, inside)) in sums {
        if p.i() >= w.people.len() { continue; }
        if buy { purse::spend(w, p, sum, false, 8); }
        let x = w.person_mut(p);
        let place = x.country;
        if x.fortune.ready {
            purse::absorb(x);
            if buy { x.fortune.shares += sum; } else {
                x.fortune.shares = (x.fortune.shares - sum).max(0.0);
                purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place, value: sum, declared: true, trace: 0.2, dirty: if inside { 0.5 } else { 0.0 }, frozen: None });
                purse::note(&mut x.fortune, 8, sum);
            }
            purse::settle(x);
        }
        if inside { let b = broker(w, place, p); offers::ongoing(w, place, "insider", E::Firm(f), None, p, sum, b.into_iter().collect()); }
    }
}

fn circle(w: &mut World, ctx: &Ctx, c: CountryId, pick: u64, rot: f64) {
    let rs = rules(ctx.data);
    if super::played(w, c) { return; }
    let Some(boss) = leader(w, c) else { return };
    let t = w.person(boss).traits;
    if rot * (0.4 + t.cunning) - 0.5 * t.integrity < 0.1 { return; }
    let list: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.id != boss && (matches!(p.office, Some(Office::ArmyChief | Office::IntelligenceChief | Office::Interior)) || p.roles.contains(&Role::Governor)) && feeling(w, p.id, rs) < 0.25).map(|p| p.id).collect();
    if list.is_empty() { return; }
    let p = list[pick as usize / 6 % list.len()];
    let amount = (purse::can_pay(w, boss) * 0.06).min(40.0 * income_unit(w, c));
    if amount < 0.8 * income_unit(w, c) { return; }
    let _ = giving::give(w, ctx, c, giving::Gift { to: p, what: "loyalty", matter: String::new(), against: false, amount, source: "purse", via: None, about: None });
}
