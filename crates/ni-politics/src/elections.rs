use crate::{government, night, parties, support, trail};
use ni_core::prelude::*;

fn limit(c: &Country, id: &str) -> Option<f64> { c.measures.iter().find_map(|m| match &m.op { LawOp::Limit { matter, min, max, on: true, .. } if matter == id => Some(min.or(*max).unwrap_or(1.0)), _ => None }) }
pub fn turnout(c: &Country, g: &Group, k: usize) -> f64 {
    let p = &c.politics;
    let age = match GroupKind::ALL[k] { GroupKind::Retirees => 0.1, GroupKind::Students | GroupKind::Jobless => -0.1, GroupKind::Professionals | GroupKind::PublicServants => 0.06, _ => 0.0 };
    let free = (0.36 + 0.3 * p.legitimacy + 0.25 * g.radicalism + 0.35 * (g.approval - 0.5).abs() + age).clamp(0.15, 0.95);
    let young = if k == GroupKind::Students.i() { limit(c, "voting_age").map_or(1.0, |v| (1.0 + (18.0 - v) * 0.09).clamp(0.4, 1.4)) } else { 1.0 };
    if limit(c, "compulsory_voting").is_some() { free + (0.92 - free).max(0.0) * 0.85 } else { free * young }
}
fn regional_votes(c: &Country, data: &GameData) -> (Vec<Vec<f64>>, f64) { votes_with(c, trail::lifts(c, data).as_deref()) }
pub fn votes_with(c: &Country, lifts: Option<&[Vec<[f64; 10]>]>) -> (Vec<Vec<f64>>, f64) {
    let n = c.politics.parties.len();
    let (mut size, mut voted) = (0.0, 0.0);
    let v = c.regions.iter().enumerate().map(|(at, r)| {
        let mut s = vec![0.0; n];
        for (k, g) in r.groups.iter().enumerate().take(10) {
            let t = turnout(c, g, k);
            size += g.size;
            voted += g.size * t;
            for (a, x) in s.iter_mut().zip(support::cast(c, g, at, k, lifts)) { *a += g.size * t * x; }
        }
        s
    }).collect();
    (v, if size > 0.0 { voted / size } else { 0.0 })
}

fn fraud(c: &Country, data: &GameData, own: f64, ordered: f64) -> f64 {
    let p = &c.politics;
    let integrity = 0.75 * c.policy(data.policy("election_fairness")) + 0.25 * c.policy(data.policy("judicial_independence"));
    let reach = 0.35 + 0.65 * p.pillars[1];
    let room = ((0.48 - integrity).max(0.0) * 0.95 + ordered * (1.1 - integrity)) * reach;
    let goal: f64 = if p.regime.democratic() { 0.51 + 0.2 * ordered } else { 0.72 };
    room.min((goal - own).max(0.0)).min(0.6)
}

pub const BIAS: f64 = 2.6;
pub fn largest_remainder(quota: &[f64], total: u32) -> Vec<u32> {
    let s: f64 = quota.iter().sum();
    if s <= 0.0 { return vec![0; quota.len()]; }
    let q: Vec<f64> = quota.iter().map(|x| x / s * total as f64).collect();
    let mut out: Vec<u32> = q.iter().map(|x| x.floor() as u32).collect();
    let mut left = total - out.iter().sum::<u32>().min(total);
    let mut order: Vec<usize> = (0..q.len()).filter(|i| q[*i] > 0.0).collect();
    order.sort_by(|a, b| (q[*b] - q[*b].floor()).total_cmp(&(q[*a] - q[*a].floor())).then(a.cmp(b)));
    for i in order { if left == 0 { break; } out[i] += 1; left -= 1; }
    out
}
pub fn dhondt(votes: &[f64], total: u32) -> Vec<u32> {
    let mut out = vec![0u32; votes.len()];
    if votes.iter().sum::<f64>() <= 0.0 { return out; }
    for _ in 0..total { let i = (0..votes.len()).max_by(|a, b| (votes[*a] / (out[*a] + 1) as f64).total_cmp(&(votes[*b] / (out[*b] + 1) as f64)).then(b.cmp(a))).unwrap(); out[i] += 1; }
    out
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry { Over, Region(usize), Below }
pub fn entry(ch: &Chamber, regions: &[Vec<f64>], i: usize) -> Entry {
    let all: f64 = regions.iter().flatten().sum::<f64>().max(1e-9);
    let share = regions.iter().map(|r| r[i]).sum::<f64>() / all;
    if share >= ch.threshold { return Entry::Over; }
    let Some([part, least]) = ch.door else { return Entry::Below };
    let there = |r: &Vec<f64>| { let s: f64 = r.iter().sum(); if s > 0.0 { r[i] / s } else { 0.0 } };
    let best = (0..regions.len()).max_by(|a, b| there(&regions[*a]).total_cmp(&there(&regions[*b])).then(b.cmp(a)));
    best.filter(|r| there(&regions[*r]) >= part && share >= ch.threshold * least).map_or(Entry::Below, Entry::Region)
}
pub fn allocate(ch: &Chamber, regions: &[Vec<f64>], total: u32) -> Vec<u32> {
    let n = regions.first().map_or(0, Vec::len);
    let mut nation = vec![0.0; n];
    for r in regions { for i in 0..n { nation[i] += r[i]; } }
    let enters = |i: usize| entry(ch, regions, i) != Entry::Below;
    let list = |seats: u32| -> Vec<u32> { let v: Vec<f64> = (0..n).map(|i| if enters(i) { nation[i] } else { 0.0 }).collect(); if v.iter().sum::<f64>() > 0.0 { dhondt(&v, seats) } else { dhondt(&nation, seats) } };
    let districts = |seats: u32| -> Vec<u32> {
        let sizes: Vec<f64> = regions.iter().map(|r| r.iter().sum()).collect();
        let per = largest_remainder(&sizes, seats);
        let mut out = vec![0; n];
        for (r, k) in regions.iter().zip(per) { let q: Vec<f64> = r.iter().map(|x| (x / r.iter().sum::<f64>().max(1e-9)).powf(BIAS)).collect(); for (i, x) in largest_remainder(&q, k).into_iter().enumerate() { out[i] += x; } }
        out
    };
    let local = total - (total as f64 * (1.0 - ch.district_part())).floor() as u32;
    if local == 0 { return list(total); }
    if local == total { return districts(total); }
    districts(local).iter().zip(list(total - local)).map(|(x, y)| x + y).collect()
}

fn scandal(w: &mut World, ctx: &Ctx, c: CountryId, stolen: f64) {
    if stolen < 0.01 { return; }
    let press = w.country(c).policy(ctx.data.policy("press_freedom"));
    let cause = w.cause(Some(c), "cause.election_fraud", args! {"country" => EntityRef::Country(c)}, false);
    let co = w.country_mut(c);
    let seen = stolen * (0.25 + 0.75 * press);
    let hit = (seen * 1.3).min(0.35);
    co.politics.legitimacy = (co.politics.legitimacy - hit).max(0.0);
    co.politics.revolt = (co.politics.revolt + seen * 1.4).min(0.98);
    co.explain.add("legitimacy", "why.legitimacy.fraud", -hit, Some(cause));
    let opposed: Vec<(u8, f64)> = (0..10u8).map(|k| (k, co.regions.iter().map(|r| r.groups.get(k as usize).map_or(0.0, |g| g.size * (1.0 - g.approval))).sum::<f64>() / co.regions.iter().map(|r| r.groups.get(k as usize).map_or(0.0, |g| g.size)).sum::<f64>().max(1e-9))).collect();
    for (k, a) in &opposed { co.politics.grievances[*k as usize] = (co.politics.grievances[*k as usize] + seen * a).min(1.0); }
    let weight = government::weight(co);
    for (k, a) in opposed { w.impact(EntityRef::Group(c, k), -seen * a, 0.0, cause); }
    if seen > 0.02 { w.emit(Event::new("politics.election_fraud", (45.0 + seen * 150.0).min(75.0) * weight).country(c).args(args! {"country" => EntityRef::Country(c), "share" => (stolen * 100.0).round()}).cause(cause)); }
}
fn take_order(c: &mut Country) -> f64 { c.politics.anchors.remove("rig").unwrap_or(0.0) }
fn apply_fraud(shares: &mut [f64], own: &[usize], stolen: f64) {
    let gov: f64 = own.iter().map(|i| shares[*i]).sum();
    if stolen <= 0.0 || gov <= 0.0 || gov >= 1.0 { return; }
    for i in 0..shares.len() { shares[i] *= if own.contains(&i) { (gov + stolen) / gov } else { (1.0 - gov - stolen).max(0.0) / (1.0 - gov) }; }
}

fn weights(co: &Country, data: &GameData, but: Option<usize>, extra: Option<(usize, f64)>, side: f64) -> Vec<f64> {
    let own = campaign_money(data, co);
    (0..own.len()).map(|i| {
        let more = extra.filter(|x| x.0 == i).map_or(0.0, |x| x.1);
        if but == Some(i) { return 1.0; }
        campaign_weight(data, co, own[i], co.politics.given(i as u8) + more, if extra.is_some_and(|x| x.0 == i) { side } else { 0.0 })
    }).collect()
}
fn moved(reg: &[Vec<f64>], k: &[f64]) -> Vec<Vec<f64>> {
    if k.iter().all(|x| *x == 1.0) { return reg.to_vec(); }
    reg.iter().map(|r| {
        let (was, now): (f64, f64) = (r.iter().sum(), r.iter().zip(k).map(|(v, k)| v * k).sum());
        if now <= 0.0 { return r.clone(); }
        r.iter().zip(k).map(|(v, k)| v * k * was / now).collect()
    }).collect()
}
struct Tally { shares: Vec<f64>, seats: Vec<u32>, stolen: f64, told: Vec<Vec<f64>> }
fn tally(co: &Country, data: &GameData, reg: &[Vec<f64>], ordered: f64) -> Tally {
    let mut reg = reg.to_vec();
    let n = co.politics.parties.len();
    let all: f64 = reg.iter().flatten().sum::<f64>().max(1e-12);
    let own: Vec<usize> = co.politics.government.coalition.iter().take(if co.politics.regime.democratic() { 1 } else { n }).map(|x| *x as usize).collect();
    let mut shares: Vec<f64> = (0..n).map(|i| reg.iter().map(|r| r[i]).sum::<f64>() / all).collect();
    let stolen = fraud(co, data, own.iter().map(|i| shares[*i]).sum(), ordered);
    if stolen > 0.0 { apply_fraud(&mut shares, &own, stolen); for r in &mut reg { let s: f64 = r.iter().sum(); if s > 0.0 { let mut x: Vec<f64> = r.iter().map(|v| v / s).collect(); apply_fraud(&mut x, &own, stolen); *r = x.iter().map(|v| v * s).collect(); } } }
    let mut seats = allocate(&co.politics.chamber, &parties::pooled(&co.politics, data, &reg), co.politics.seats_total);
    parties::share_out(&co.politics, &shares, &mut seats);
    Tally { shares, seats, stolen, told: reg }
}
fn effect(co: &Country, data: &GameData, reg: &[Vec<f64>], i: usize, extra: f64, run: &dyn Fn(&[Vec<f64>]) -> (Vec<f64>, Vec<u32>)) -> ([f64; 3], [i32; 3]) {
    let had = extra > 0.0;
    let base = run(&moved(reg, &weights(co, data, if had { None } else { Some(i) }, None, 0.0)));
    let (mut votes, mut seats) = ([0.0; 3], [0; 3]);
    for (k, side) in [0.0, -1.0, 1.0].into_iter().enumerate() {
        let x = run(&moved(reg, &weights(co, data, None, Some((i, extra)), side)));
        votes[k] = x.0[i] - base.0[i];
        seats[k] = x.1.get(i).copied().unwrap_or(0) as i32 - base.1.get(i).copied().unwrap_or(0) as i32;
    }
    (votes, seats)
}
fn chests(co: &Country, data: &GameData, reg: &[Vec<f64>], run: &dyn Fn(&[Vec<f64>]) -> (Vec<f64>, Vec<u32>)) -> Vec<Chest> {
    let own = campaign_money(data, co);
    co.politics.parties.iter().enumerate().filter(|x| !x.1.chest.is_empty()).map(|(i, q)| {
        let (votes, seats) = effect(co, data, reg, i, 0.0, run);
        Chest { party: i as u8, own: own[i], gifts: q.chest.clone(), votes, seats, audited: false }
    }).collect()
}
pub fn seats_under(co: &Country, data: &GameData, districts: f64, threshold: f64) -> Vec<u32> {
    let (reg, _) = regional_votes(co, data);
    let p = &co.politics;
    let ch = Chamber { districts: Some(districts), threshold, ..p.chamber.clone() };
    let mut seats = allocate(&ch, &parties::pooled(p, data, &reg), p.seats_total);
    let all: f64 = reg.iter().flatten().sum::<f64>().max(1e-12);
    let shares: Vec<f64> = (0..p.parties.len()).map(|i| reg.iter().map(|r| r[i]).sum::<f64>() / all).collect();
    parties::share_out(p, &shares, &mut seats);
    seats
}
pub fn law_gain(co: &Country, data: &GameData, ops: &[LawOp]) -> Option<Vec<f64>> {
    let of = |k: &str, was: f64| ops.iter().rev().find_map(|o| match o { LawOp::SetPolicy { policy, value } if policy == k => Some(*value), _ => None }).unwrap_or(was);
    let ch = &co.politics.chamber;
    let (d, t) = (ch.district_part(), ch.threshold);
    let (nd, nt) = (of("district_seats", d), of("election_threshold", t));
    if co.politics.parties.is_empty() || (nd - d).abs() < 1e-9 && (nt - t).abs() < 1e-9 { return None; }
    let (was, now) = (seats_under(co, data, d, t), seats_under(co, data, nd, nt));
    Some(was.iter().zip(&now).map(|(a, b)| (*b as f64 - *a as f64) / co.politics.seats_total.max(1) as f64).collect())
}
pub struct Forecast { pub votes: Vec<f64>, pub seats: Vec<u32>, pub turnout: f64 }
pub fn forecast(w: &World, data: &GameData, c: CountryId, kind: ElectionKind) -> Option<Forecast> {
    let co = w.country(c);
    let (reg, turnout) = regional_votes(co, data);
    if reg.iter().flatten().sum::<f64>() <= 0.0 { return None; }
    let reg = moved(&reg, &weights(co, data, None, None, 0.0));
    let x = if kind == ElectionKind::President { (runoff(w, data, c, &reg, 0.0).fin, vec![]) } else { let t = tally(co, data, &reg, 0.0); (t.shares, t.seats) };
    Some(Forecast { votes: x.0, seats: x.1, turnout })
}
pub fn gift_effect(w: &World, data: &GameData, c: CountryId, kind: ElectionKind, party: u8, sum: f64) -> ([f64; 3], [i32; 3]) {
    let co = w.country(c);
    let (reg, _) = regional_votes(co, data);
    if sum <= 0.0 || co.politics.parties.get(party as usize).is_none() || reg.iter().flatten().sum::<f64>() <= 0.0 { return Default::default(); }
    if kind == ElectionKind::President { effect(co, data, &reg, party as usize, sum, &|r| (runoff(w, data, c, r, 0.0).fin, vec![])) } else { effect(co, data, &reg, party as usize, sum, &|r| { let t = tally(co, data, r, 0.0); (t.shares, t.seats) }) }
}

pub fn parliament(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    trail::close(w, ctx.data, c);
    let ordered = take_order(w.country_mut(c));
    let co = w.country_mut(c);
    let usual = co.politics.anchors.get("seats/usual").copied();
    match (limit(co, "seats"), usual) {
        (Some(n), _) => { let old = co.politics.seats_total; co.politics.anchors.entry("seats/usual".into()).or_insert(old as f64); co.politics.seats_total = (n.round() as u32).clamp(11, 1000); }
        (None, Some(n)) => { co.politics.seats_total = n as u32; co.politics.anchors.remove("seats/usual"); }
        _ => {}
    }
    let co = w.country(c);
    let (reg, turnout) = regional_votes(co, ctx.data);
    let n = co.politics.parties.len();
    let all: f64 = reg.iter().flatten().sum();
    if all <= 0.0 { let p = &mut w.country_mut(c).politics; p.next_election = Some(date.plus(p.term_months.max(12))); return; }
    let purses = chests(co, ctx.data, &reg, &|r| { let t = tally(co, ctx.data, r, ordered); (t.shares, t.seats) });
    let real = moved(&reg, &weights(co, ctx.data, None, None, 0.0));
    let Tally { shares, seats, stolen, told } = tally(co, ctx.data, &real, ordered);
    let part = |to: &Vec<Vec<f64>>, r: usize, v: &[f64]| v.iter().enumerate().map(|(i, x)| if reg[r][i] > 0.0 { x * to[r][i] / reg[r][i] } else { 0.0 }).collect::<Vec<f64>>();
    let night = night::record(ctx, co, ElectionKind::Parliament, vec![], &shares, co.politics.seats_total, &|r, v| (part(&real, r, v), part(&told, r, v)));
    let before: Vec<(f64, bool)> = co.politics.parties.iter().enumerate().map(|(i, q)| (q.vote, co.politics.governing(i as u8))).collect();
    let democratic = co.politics.regime.democratic();
    let p = &mut w.country_mut(c).politics;
    for i in 0..n { p.parties[i].vote = shares[i]; p.parties[i].seats = seats[i]; p.parties[i].chest.clear(); }
    parties::counted(w, ctx.data, c, &before);
    let p = &mut w.country_mut(c).politics;
    let winner = (0..n).max_by(|a, b| (seats[*a], shares[*a]).partial_cmp(&(seats[*b], shares[*b])).unwrap()).map(|i| i as u8);
    p.elections.push(Election { date, kind: ElectionKind::Parliament, votes: shares.clone(), seats: seats.clone(), turnout, fraud: stolen, winner, chests: purses, night: Some(night) });
    night::keep(p, ctx.data);
    if p.elections.len() > 40 { p.elections.remove(0); }
    p.next_election = Some(date.plus(p.term_months.max(12)));
    if democratic { p.legitimacy = (p.legitimacy + 0.03 * turnout).min(1.0); }
    if p.regime.needs_majority() { p.forming = Some(date); p.tenure.passed.clear(); p.tenure.bid = None; p.anchors.remove("fall"); p.anchors.remove("fallen"); }
    else if p.regime == Regime::Presidential { allies(p); }
    let k = government::weight(w.country(c));
    if let Some(i) = winner {
        let second = (0..n).filter(|x| *x != i as usize).max_by(|a, b| shares[*a].total_cmp(&shares[*b])).unwrap_or(0);
        w.emit(Event::new("politics.election", 60.0 * k).country(c).entity(EntityRef::Party(c, i)).args(args! {"country" => EntityRef::Country(c), "winner" => EntityRef::Party(c, i), "share" => (shares[i as usize] * 1000.0).round() / 10.0, "seats" => seats[i as usize], "second" => EntityRef::Party(c, second as u8), "second_share" => (shares[second] * 1000.0).round() / 10.0, "turnout" => (turnout * 100.0).round()}));
    }
    scandal(w, ctx, c, stolen);
    government::pledges(w, ctx, c);
    trail::counted(&mut w.country_mut(c).politics, date);
}
pub fn allies(p: &mut Politics) {
    let Some(l) = p.presidency.as_ref().and_then(|x| x.party) else { return };
    let v = p.parties[l as usize].views;
    let mut co: Vec<u8> = (0..p.parties.len() as u8).filter(|i| *i != l && { let q = &p.parties[*i as usize]; q.seats > 0 && !q.outcast && view_distance(&q.views, &v) < 0.2 }).collect();
    co.sort_by_key(|i| std::cmp::Reverse(p.parties[*i as usize].seats));
    co.insert(0, l);
    p.government.coalition = co;
    government::share_portfolio(p);
}

struct Runoff { first: Vec<f64>, fin: Vec<f64>, stolen: f64, goes: Vec<Vec<(usize, f64)>>, raised: Vec<f64> }
impl Runoff {
    fn of(&self, v: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut real = vec![0.0; v.len()];
        for (x, to) in v.iter().zip(&self.goes) { for (j, k) in to { real[*j] += x * k; } }
        let told = real.iter().zip(&self.raised).map(|(x, k)| x * k).collect();
        (real, told)
    }
}
fn runoff(w: &World, data: &GameData, c: CountryId, reg: &[Vec<f64>], ordered: f64) -> Runoff {
    let co = w.country(c);
    let p = &co.politics;
    let n = p.parties.len();
    let all: f64 = reg.iter().flatten().sum::<f64>().max(1e-12);
    let lead_view = |i: usize| p.parties[i].leader.and_then(|x| w.people.get(x.i())).map_or(p.parties[i].views, |x| x.views);
    let star: Vec<f64> = (0..n).map(|i| 1.0 + p.parties[i].leader.and_then(|x| w.people.get(x.i())).map_or(0.0, |x| x.influence * 0.3 + x.skill(Skill::Speech) * 0.1 - 0.2)).collect();
    let first: Vec<f64> = (0..n).map(|i| reg.iter().map(|r| r[i]).sum::<f64>() / all * star[i]).collect();
    let s: f64 = first.iter().sum();
    let first: Vec<f64> = first.iter().map(|x| x / s).collect();
    let mut order: Vec<usize> = (0..n).filter(|i| p.parties[*i].live()).collect();
    order.sort_by(|a, b| first[*b].total_cmp(&first[*a]).then(a.cmp(b)));
    let (a, b) = (order[0], *order.get(1).unwrap_or(&order[0]));
    let mut fin = vec![0.0; n];
    let mut goes: Vec<Vec<(usize, f64)>> = (0..n).map(|i| vec![(i, star[i] / s)]).collect();
    if first[a] > 0.5 || a == b { fin.clone_from(&first); } else {
        let (va, vb) = (lead_view(a), lead_view(b));
        for i in 0..n {
            let (da, db) = (view_distance(&p.parties[i].views, &va) + if p.parties[a].outcast { 0.08 } else { 0.0 }, view_distance(&p.parties[i].views, &vb) + if p.parties[b].outcast { 0.08 } else { 0.0 });
            let to_a = if i == a { 1.0 } else if i == b { 0.0 } else { 1.0 / (1.0 + ((da - db) * 14.0).exp()) };
            let comes = if i == a || i == b { 1.0 } else { (1.2 - da.min(db) * 1.5).clamp(0.3, 1.0) };
            fin[a] += first[i] * to_a * comes;
            fin[b] += first[i] * (1.0 - to_a) * comes;
            goes[i] = vec![(a, star[i] / s * to_a * comes), (b, star[i] / s * (1.0 - to_a) * comes)];
        }
        let s = fin[a] + fin[b];
        fin[a] /= s; fin[b] /= s;
        for x in goes.iter_mut().flatten() { x.1 /= s; }
    }
    let own: Vec<usize> = p.presidency.iter().filter_map(|x| x.party).map(|x| x as usize).collect();
    let stolen = fraud(co, data, own.iter().map(|i| fin[*i]).sum(), ordered);
    let real = fin.clone();
    apply_fraud(&mut fin, &own, stolen);
    let raised = real.iter().zip(&fin).map(|(x, y)| if *x > 0.0 { y / x } else { 1.0 }).collect();
    Runoff { first, fin, stolen, goes, raised }
}

pub fn president(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    trail::close(w, ctx.data, c);
    let ordered = take_order(w.country_mut(c));
    let co = w.country(c);
    let p = &co.politics;
    let Some(pr) = p.presidency.clone() else { return };
    let (reg, turnout) = regional_votes(co, ctx.data);
    let n = p.parties.len();
    let all: f64 = reg.iter().flatten().sum();
    if all <= 0.0 { if let Some(x) = &mut w.country_mut(c).politics.presidency { x.next = date.plus(x.term_months.max(24)); } return; }
    let purses = chests(co, ctx.data, &reg, &|r| (runoff(w, ctx.data, c, r, ordered).fin, vec![]));
    let real = moved(&reg, &weights(co, ctx.data, None, None, 0.0));
    let last = runoff(w, ctx.data, c, &real, ordered);
    let night = night::record(ctx, co, ElectionKind::President, last.first.clone(), &last.fin, 0, &|r, v| last.of(&v.iter().enumerate().map(|(i, x)| if reg[r][i] > 0.0 { x * real[r][i] / reg[r][i] } else { 0.0 }).collect::<Vec<f64>>()));
    let Runoff { fin, stolen, .. } = last;
    let win = (0..n).max_by(|a, b| fin[*a].total_cmp(&fin[*b]).then(b.cmp(a))).unwrap() as u8;
    let terms = p.elections.iter().rev().take_while(|e| e.kind != ElectionKind::President || e.winner == pr.party).filter(|e| e.kind == ElectionKind::President).count();
    let same = Some(win) == pr.party && (terms < 1 || !p.regime.democratic());
    let auto = !p.regime.democratic();
    let k = government::weight(co);
    let name = if same { (pr.person, pr.name.clone(), pr.female) } else {
        let q = &p.parties[win as usize];
        let premier = p.regime.needs_majority() && government::lead(p) == Some(win);
        if !premier { (q.leader, q.leader_name.clone(), q.leader_female) } else {
            w.people.iter().filter(|x| x.country == c && x.active() && x.party == Some(win) && Some(x.id) != q.leader && x.id != p.government.leader && x.age(date) >= 35 && x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Minister | Role::Mp))).max_by(|a, b| (a.influence + 0.4 * a.traits.ambition).total_cmp(&(b.influence + 0.4 * b.traits.ambition)).then(b.id.cmp(&a.id))).map_or((None, String::new(), false), |x| (Some(x.id), x.name(), x.female))
        }
    };
    let pol = &mut w.country_mut(c).politics;
    if let Some(x) = &mut pol.presidency { x.party = Some(win); x.person = name.0; x.name = name.1.clone(); x.female = name.2; x.next = date.plus(x.term_months.max(24)); }
    pol.elections.push(Election { date, kind: ElectionKind::President, votes: fin.clone(), seats: vec![], turnout, fraud: stolen, winner: Some(win), chests: purses, night: Some(night) });
    night::keep(pol, ctx.data);
    for q in &mut pol.parties { q.chest.clear(); }
    let shown = if name.1.is_empty() { json!(EntityRef::Party(c, win)) } else { json!(name.1) };
    w.emit(Event::new("politics.election_president", 62.0 * k).country(c).entity(EntityRef::Party(c, win)).args(args! {"country" => EntityRef::Country(c), "winner" => shown, "party" => EntityRef::Party(c, win), "share" => (fin[win as usize] * 1000.0).round() / 10.0, "turnout" => (turnout * 100.0).round()}));
    scandal(w, ctx, c, stolen);
    trail::counted(&mut w.country_mut(c).politics, date);
    if auto && Some(win) == pr.party { let p = &mut w.country_mut(c).politics; p.legitimacy = (p.legitimacy + 0.02).min(1.0); return; }
    match w.country(c).politics.regime {
        Regime::Presidential => { let mut p = w.country(c).politics.clone(); allies(&mut p); let co = p.government.coalition; government::change(w, ctx, c, co, Some((name.0, name.1)), "election", None); }
        r if !r.democratic() => {
            let ops = vec![LawOp::ChangeRegime { regime: Regime::Presidential }, LawOp::SetPolicy { policy: "election_fairness".into(), value: 0.6 }];
            let title = ctx.data.text(&w.settings.lang, "law.title.transition").to_string();
            crate::parliament::enact(w, ctx, c, &title, ops, EntityRef::Country(c), vec![], true, 0.0);
            government::change(w, ctx, c, vec![win], Some((name.0, name.1)), "election", None);
        }
        _ => {
            let p = &mut w.country_mut(c).politics;
            if p.presidency.as_ref().is_some_and(|x| x.powers >= 0.6) && !p.governing(win) && p.next_election.is_some_and(|n| n.months_since(date) > 12) { p.next_election = Some(date.plus(2)); }
        }
    }
}

pub fn congress(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let co = w.country_mut(c);
    let p = &mut co.politics;
    p.next_election = Some(date.plus(p.term_months.max(36)));
    p.elections.push(Election { date, kind: ElectionKind::Congress, votes: vec![], seats: vec![], turnout: 1.0, fraud: 0.0, winner: government::lead(p), chests: vec![], night: None });
    let stays = p.pillars[3] > 0.45;
    let k = government::weight(co);
    if stays { w.emit(Event::new("politics.congress", 50.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "leader" => government::leader_name(w, c)})); }
    else { crate::power::inner_ouster(w, ctx, c); }
}

pub fn held_back(w: &World, data: &GameData, c: CountryId) -> bool {
    let p = &w.country(c).politics;
    let under = |e: Date| crate::power::invaded(w, c, false) || p.waiting[0] && e >= w.date || p.next_election.is_some_and(|n| e >= n);
    crate::tenure::rules(data, w.country(c)).wartime == "waits" && p.emergency.is_some_and(under)
}

pub fn monthly(w: &mut World, ctx: &Ctx, c: CountryId) {
    crate::power::demobilise(w, ctx, c);
    let date = w.date;
    let p = &w.country(c).politics;
    let waits = crate::tenure::rules(ctx.data, w.country(c)).wartime == "waits";
    let emergency = waits && p.emergency.is_some_and(|e| e > date || e == date && crate::power::invaded(w, c, false));
    let pres = p.presidency.as_ref().is_some_and(|x| x.next <= date);
    let parl = p.next_election.is_some_and(|n| n <= date);
    let soon = p.next_election.is_some_and(|n| n.months_since(date) == 2 && !(waits && p.emergency.is_some_and(|e| e >= n))) && p.regime.democratic();
    if emergency && (pres || parl) {
        let campaign = crate::tenure::book(ctx.data).w.campaign;
        let p = &mut w.country_mut(c).politics;
        let next = p.emergency.unwrap().plus(campaign);
        p.waiting = [p.waiting[0] || parl, p.waiting[1] || pres];
        if parl { p.next_election = Some(next); }
        if let Some(x) = p.presidency.as_mut().filter(|x| x.next <= date) { x.next = next; }
        let k = government::weight(w.country(c));
        w.emit(Event::new("politics.election_postponed", 55.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "year" => next.year(), "month" => next.month()}));
        return;
    }
    if soon { let p = &w.country(c).politics; let i = (0..p.parties.len()).max_by(|a, b| p.parties[*a].polls.total_cmp(&p.parties[*b].polls)).unwrap_or(0) as u8; let k = government::weight(w.country(c)); w.emit(Event::new("politics.election_campaign", 42.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "party" => EntityRef::Party(c, i), "share" => (w.country(c).politics.parties[i as usize].polls * 1000.0).round() / 10.0})); }
    if pres { w.country_mut(c).politics.waiting[1] = false; support::polls(w.country_mut(c)); president(w, ctx, c); }
    if w.country(c).politics.next_election.is_some_and(|n| n <= date) {
        w.country_mut(c).politics.waiting[0] = false;
        match w.country(c).politics.regime { Regime::OneParty => congress(w, ctx, c), Regime::Junta => crate::power::junta_deadline(w, ctx, c), _ => parliament(w, ctx, c) }
    }
}
