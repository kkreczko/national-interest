use crate::{government, laws, parliament::{self, Forecast, Reason, Sponsor}, powers::panels};
use ni_core::prelude::*;

pub struct Case { pub ops: Vec<LawOp>, pub score: f64, pub reasons: Vec<(String, f64, Option<EntityRef>)>, pub yes: u32, pub needed: u32, pub others: Vec<(u8, u32)>, pub wavering: Vec<(PersonId, bool, String)>, pub constitutional: bool, pub size: f64, pub amended: bool }

fn weigh(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Option<(Vec<LawOp>, Vec<Exposure>, Forecast, bool)> {
    let (text, amended) = panels::expected(w, ctx, c, b)?;
    let ops = ni_core::laws::validate(w, ctx.data, c, &text).ok()?;
    let ex = ctx.exposure(w, c, &ops);
    let f = parliament::forecast(w, ctx.data, c, &ops, Sponsor::of(b), &b.support, &ex);
    Some((ops, ex, f, amended))
}
pub fn votes(c: &Country) -> bool { c.full() && c.politics.regime.democratic() && c.politics.seats_total > 0 }
fn free(c: &Country, b: &Bill, i: u8) -> bool {
    let p = &c.politics;
    let lead = government::lead(p) == Some(i);
    p.parties.get(i as usize).is_some_and(|q| q.seats > 0 && !q.banned) && !(c.human() && p.tenure.bench == Some(i)) && !(lead && (c.played() || b.government >= 1.0)) && b.proposer != EntityRef::Party(c.id, i) && b.support.iter().all(|d| d.0 != i)
}
fn pending(b: &Bill, now: Date, on: Date) -> bool { b.stage == BillStage::Debate && b.path.step == Step::Lower && b.vote_on.max(now) == on }

pub fn choosing(w: &World, ctx: &Ctx, c: CountryId, on: Date) -> Vec<(u32, u8)> {
    let (co, r) = (w.country(c), &MindRules::of(ctx.data).club);
    if !votes(co) { return vec![]; }
    let p = &co.politics;
    let mut bills: Vec<(bool, f64, &Bill, Vec<LawOp>)> = p.bills.iter().filter(|b| pending(b, w.date, on)).filter_map(|b| {
        let (ops, _, f, _) = weigh(w, ctx, c, b)?;
        let (deep, size) = (parliament::constitutional(co, ctx.data, &ops), laws::size(co, ctx.data, &ops));
        let close = f.yes.abs_diff(f.needed) as f64 <= r.near * p.seats_total as f64;
        (deep || size >= r.size || close).then_some((deep, size, b, ops))
    }).collect();
    bills.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.id.cmp(&b.2.id)));
    bills.into_iter().take(r.bills).flat_map(|x| {
        let mut list: Vec<(u32, u8)> = p.parties.iter().enumerate().filter(|(i, q)| free(co, x.2, *i as u8) && w.minds.whip(c, *i as u8, &x.3).is_none() && q.seats as f64 >= r.least * p.seats_total as f64).map(|(i, q)| (q.seats, i as u8)).collect();
        list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        list.into_iter().take(r.clubs).map(move |y| (x.2.id, y.1)).collect::<Vec<_>>()
    }).collect()
}

pub fn case(w: &World, ctx: &Ctx, c: CountryId, bill: u32, party: u8) -> Option<Case> {
    let co = w.country(c);
    let b = co.politics.bills.iter().find(|b| b.id == bill && b.stage == BillStage::Debate && b.path.step == Step::Lower)?;
    if !votes(co) || !free(co, b, party) { return None; }
    let (ops, ex, f, amended) = weigh(w, ctx, c, b)?;
    let own = f.parties.iter().find(|s| s.party == party)?;
    let mut voices = parliament::roll(w, ctx.data, c, Role::Mp, &ops, &Sponsor::of(b), &ex, &f.parties);
    voices.retain(|v| v.party == Some(party));
    let side = own.score > 0.0;
    voices.sort_by(|a, b| { let k = |v: &parliament::Voice| if side { v.score } else { -v.score }; k(a).total_cmp(&k(b)).then(a.person.cmp(&b.person)) });
    let open = |k: &str| if matches!(k, "why.vote.blackmail" | "why.vote.bribe" | "why.vote.promise") { "why.vote.conscience" } else { k }.to_string();
    Some(Case {
        score: own.score, reasons: own.reasons.iter().map(|r: &Reason| (r.key.clone(), r.value, r.who)).collect(), yes: f.yes, needed: f.needed,
        others: f.parties.iter().filter(|s| s.party != party && co.politics.parties[s.party as usize].seats > 0).map(|s| (s.party, s.yes)).collect(),
        wavering: voices.iter().take(MindRules::of(ctx.data).club.wavering).map(|v| (v.person, v.score > 0.0, open(v.key))).collect(),
        constitutional: parliament::constitutional(co, ctx.data, &ops), size: laws::size(co, ctx.data, &ops), amended, ops,
    })
}
