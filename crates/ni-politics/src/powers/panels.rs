use crate::{agenda, government, laws, parliament::{self, Sponsor}, powers::rules::rules};
use ni_core::prelude::*;
use std::collections::BTreeSet;

pub const FIELDS: [&str; 6] = ["budget", "justice", "foreign", "security", "social", "economy"];

fn field_of(o: Office) -> &'static str { match o { Office::Finance => "budget", Office::Foreign => "foreign", Office::Defense | Office::IntelligenceChief | Office::ArmyChief => "security", Office::Education | Office::Health => "social", Office::Economy | Office::Energy => "economy", _ => "justice" } }
fn desk_of(field: &str) -> Office { match field { "budget" => Office::Finance, "foreign" => Office::Foreign, "security" => Office::Defense, "social" => Office::Health, "economy" => Office::Economy, _ => Office::Justice } }

pub fn split(p: &Politics, size: u32) -> Vec<(u8, u32)> {
    let all: u32 = p.parties.iter().filter(|q| !q.banned).map(|q| q.seats).sum();
    if all == 0 { return vec![]; }
    let mut v: Vec<(u8, u32, f64)> = p.parties.iter().enumerate().filter(|x| x.1.seats > 0 && !x.1.banned).map(|(i, q)| { let x = size as f64 * q.seats as f64 / all as f64; (i as u8, x as u32, x.fract()) }).collect();
    let mut left = size.saturating_sub(v.iter().map(|x| x.1).sum());
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|a, b| v[*b].2.total_cmp(&v[*a].2).then(a.cmp(b)));
    for i in order { if left == 0 { break; } v[i].1 += 1; left -= 1; }
    v.into_iter().filter(|x| x.1 > 0).map(|x| (x.0, x.1)).collect()
}
pub fn pick(w: &World, data: &GameData, c: CountryId, seats: &[(u8, u32)], o: Office, not: &BTreeSet<PersonId>) -> Vec<PersonId> {
    let mut mps: Vec<(u8, f64, PersonId)> = w.people.iter().filter(|x| x.country == c && x.active() && x.office.is_none() && x.roles.contains(&Role::Mp)).filter_map(|x| x.party.map(|i| (i, x.fitness(o) + rules(data).panels.influence * x.influence - if not.contains(&x.id) { 1.0 } else { 0.0 }, x.id))).collect();
    mps.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    seats.iter().flat_map(|(i, n)| mps.iter().filter(|x| x.0 == *i).take(*n as usize).map(|x| x.2).collect::<Vec<_>>()).collect()
}
fn chairs(p: &Politics) -> Vec<u8> {
    let mut held = vec![0u32; p.parties.len()];
    FIELDS.iter().filter_map(|_| {
        let i = (0..p.parties.len()).filter(|i| p.parties[*i].seats > 0 && !p.parties[*i].banned).max_by(|a, b| { let f = |i: &usize| p.parties[*i].seats as f64 / (held[*i] + 1) as f64; f(a).total_cmp(&f(b)).then(b.cmp(a)) })?;
        held[i] += 1;
        Some(i as u8)
    }).collect()
}

pub fn month(w: &mut World, data: &GameData, c: CountryId) {
    let set = &rules(data).panels;
    let co = w.country(c);
    let p = &co.politics;
    if !p.regime.democratic() { if !p.powers.panels.is_empty() { w.country_mut(c).politics.powers.panels.clear(); } return; }
    let voted = p.elections.last().map_or(Date(0), |e| e.date);
    let old = p.powers.panels.first().map(|x| x.since);
    let gone = p.powers.panels.iter().any(|x| x.chair.is_none_or(|q| !w.person(q).active() || w.person(q).office.is_some()));
    if p.seats_total == 0 || old.is_some_and(|d| d >= voted && !gone && w.date.months_since(d) < set.lasts) { return; }
    let seats = split(p, set.size);
    if seats.is_empty() { return; }
    let fresh = old.is_none_or(|d| d < voted);
    let kept: Vec<(u32, u32, u32)> = if fresh { vec![] } else { p.powers.panels.iter().map(|x| (x.amended, x.delayed, x.buried)).collect() };
    let (order, date) = (chairs(p), w.date);
    let mut not = BTreeSet::new();
    let mut out = vec![];
    for (n, f) in FIELDS.iter().enumerate() {
        let members = pick(w, data, c, &seats, desk_of(f), &not);
        not.extend(members.iter().copied());
        let chair = order.get(n).and_then(|i| members.iter().copied().find(|x| w.person(*x).party == Some(*i))).or(members.first().copied());
        let (amended, delayed, buried) = kept.get(n).copied().unwrap_or_default();
        out.push(Panel { field: f.to_string(), chair, members, seats: seats.clone(), since: date, amended, delayed, buried });
    }
    w.country_mut(c).politics.powers.panels = out;
}

fn soften(co: &Country, data: &GameData, ops: &[LawOp], k: f64) -> Vec<LawOp> {
    ops.iter().map(|o| match o {
        LawOp::SetPolicy { policy, value } => match data.find_policy(policy) {
            Some(i) if data.policies[i.i()].unit != "bool" => { let now = co.enacted(data, i); LawOp::SetPolicy { policy: policy.clone(), value: now + (value - now) * k } }
            _ => o.clone(),
        },
        LawOp::Program { budget, .. } => { let mut x = o.clone(); if let LawOp::Program { budget: b, .. } = &mut x { *b = budget * k; } x }
        _ => o.clone(),
    }).collect()
}
pub fn poll(w: &World, ctx: &Ctx, c: CountryId, panel: &Panel, ops: &[LawOp], b: &Bill) -> (u32, u32) {
    let ex = ctx.exposure(w, c, ops);
    let who = Sponsor::of(b);
    let f = parliament::forecast(w, ctx.data, c, ops, who.clone(), &b.support, &ex);
    let (mut yes, mut all) = (0, 0);
    for (i, n) in &panel.seats {
        let line = parliament::Line::of(w, ctx.data, c, ops, Some(*i), &f.parties);
        let own: Vec<&Person> = panel.members.iter().map(|x| w.person(*x)).filter(|x| x.active() && x.party == Some(*i)).take(*n as usize).collect();
        all += n;
        yes += own.iter().filter(|x| parliament::voice(w, ctx.data, c, ops, &who, &ex, x, &line).score > 0.0).count() as u32;
        if line.score > 0.0 { yes += n - own.len() as u32; }
    }
    (yes, all)
}
pub fn panel_for<'a>(w: &'a World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Option<&'a Panel> { let f = field_of(agenda::desk(data, ops)); w.country(c).politics.powers.panels.iter().find(|x| x.field == f) }

fn review(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Option<(Reading, Option<Vec<LawOp>>)> {
    if b.path.step != Step::Lower || b.path.reading.is_some() || b.vote_on <= b.introduced { return None; }
    let panel = panel_for(w, ctx.data, c, &b.ops)?;
    let chair = panel.chair.filter(|x| w.person(*x).active())?;
    let own = b.government >= 1.0;
    let (yes, all) = poll(w, ctx, c, panel, &b.ops, b);
    let short = |y: u32, n: u32| y * 2 <= n;
    let mut reading = Reading { field: panel.field.clone(), chair: Some(chair), yes, all, ..Default::default() };
    let mut better = None;
    if short(yes, all) {
        for k in rules(ctx.data).panels.soft {
            let ops = soften(w.country(c), ctx.data, &b.ops, k);
            if ops == b.ops || ni_core::laws::validate(w, ctx.data, c, &ops).is_err() { continue; }
            let (y, n) = poll(w, ctx, c, panel, &ops, b);
            if !short(y, n) { (reading.yes, reading.all) = (y, n); better = Some(ops); break; }
        }
        reading.advice = if better.is_some() { Advice::Amended } else if own { Advice::Against } else { Advice::Buried };
    } else {
        let p = &w.country(c).politics;
        let x = w.person(chair);
        let other = x.party.is_none_or(|i| p.governing(i) != own);
        if other && parliament::ideology(w, ctx.data, c, &b.ops, &x.views, x.party) < rules(ctx.data).panels.cold { reading.advice = Advice::Delayed; }
    }
    Some((reading, better))
}
pub fn expected(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Option<(Vec<LawOp>, bool)> {
    match review(w, ctx, c, b) { Some((r, _)) if r.advice == Advice::Buried => None, Some((_, Some(ops))) => Some((ops, true)), _ => Some((b.ops.clone(), false)) }
}

pub fn read(w: &mut World, ctx: &Ctx, c: CountryId, id: u32) -> bool {
    let Some(b) = w.country(c).politics.bills.iter().find(|b| b.id == id).cloned() else { return true };
    let Some((mut reading, better)) = review(w, ctx, c, &b) else { return true };
    let Some(chair) = reading.chair else { return true };
    let own = b.government >= 1.0;
    let advice = reading.advice;
    let set = &rules(ctx.data).panels;
    let (date, k) = (w.date, government::weight(w.country(c)));
    let size = laws::size(w.country(c), ctx.data, &b.ops);
    let who = EntityRef::Person(chair);
    let p = &mut w.country_mut(c).politics;
    if let Some(q) = p.powers.panels.iter_mut().find(|q| q.field == reading.field) { match advice { Advice::Amended => q.amended += 1, Advice::Delayed => q.delayed += 1, Advice::Buried => q.buried += 1, _ => {} } }
    let Some(bill) = p.bills.iter_mut().find(|x| x.id == id) else { return true };
    let field = reading.field.clone();
    if let Some(ops) = better { reading.was = std::mem::replace(&mut bill.ops, ops); }
    if advice == Advice::Delayed { bill.vote_on = date.plus(1); }
    if advice == Advice::Buried { bill.stage = BillStage::Rejected; }
    bill.path.reading = Some(reading);
    let key = match advice { Advice::Amended => "politics.bill_amended", Advice::Delayed => "politics.bill_delayed", Advice::Against => "politics.bill_advised", Advice::Buried => "politics.bill_buried", Advice::Passed => return true };
    if own || advice == Advice::Buried { w.emit(Event::new(key, (if own { set.loud[0] } else { set.loud[1] } + set.loud[2] * size) * k).country(c).entity(who).args(args! {"country" => EntityRef::Country(c), "title" => b.title.clone(), "chair" => who, "panel" => format!("#panel.{}", field)})); }
    matches!(advice, Advice::Amended | Advice::Against)
}
