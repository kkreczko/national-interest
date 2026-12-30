use super::{panels, president};
use crate::{laws, parliament::{self, Sponsor}};
use ni_core::prelude::*;

pub struct Case { pub ops: Vec<LawOp>, pub score: f64, pub limit: f64, pub signs: bool, pub reasons: Vec<(String, f64)>, pub yes: u32, pub needed: u32, pub override_needed: u32, pub constitutional: bool, pub size: f64, pub amended: bool }

fn asked(w: &World, c: CountryId) -> Option<PersonId> {
    let p = &w.country(c).politics;
    president::holder(w, c).filter(|h| *h != p.leader() && w.country(c).full() && p.regime.democratic() && p.presidency.as_ref().is_some_and(|x| x.veto_override > 0.0))
}
fn open(b: &Bill, who: PersonId) -> bool { b.stage == BillStage::Debate && !b.ops.is_empty() && b.path.signed.is_none() && b.support.iter().all(|d| d.0 != PRESIDENT) && b.promises.iter().all(|d| d.0 != who) && b.proposer != EntityRef::Person(who) }

pub fn case(w: &World, ctx: &Ctx, c: CountryId, bill: u32) -> Option<(PersonId, Case)> {
    let who = asked(w, c)?;
    let co = w.country(c);
    let b = co.politics.bills.iter().find(|b| b.id == bill && open(b, who))?;
    let (text, amended) = panels::expected(w, ctx, c, b)?;
    let ops = ni_core::laws::validate(w, ctx.data, c, &text).ok()?;
    let ex = ctx.exposure(w, c, &ops);
    let f = parliament::forecast(w, ctx.data, c, &ops, Sponsor::of(b), &b.support, &ex);
    let s = f.president.as_ref()?;
    Some((who, Case { score: s.score, limit: president::signs_from(ctx.data), signs: s.signs, reasons: s.reasons.iter().map(|r| (r.key.clone(), r.value)).collect(), yes: f.yes, needed: f.needed, override_needed: f.override_needed, constitutional: parliament::constitutional(co, ctx.data, &ops), size: laws::size(co, ctx.data, &ops), amended, ops }))
}

pub fn choosing(w: &World, ctx: &Ctx, c: CountryId, on: Date) -> Vec<u32> {
    if asked(w, c).is_none() { return vec![]; }
    let r = MindRules::of(ctx.data);
    let p = &w.country(c).politics;
    let rival = !president::own_camp(p);
    let near = r.club.near * p.seats_total as f64;
    let mut list: Vec<(bool, f64, u32)> = p.bills.iter().filter(|b| b.vote_on.max(w.date) == on).filter_map(|b| {
        let x = case(w, ctx, c, b.id)?.1;
        let likely = b.path.step != Step::Lower || x.yes as f64 + near >= x.needed as f64;
        let matters = (x.score - x.limit).abs() <= r.person.near || rival && (x.constitutional || x.size >= r.person.least);
        (likely && matters && w.minds.pen(c, &x.ops).is_none()).then_some((x.constitutional, x.size, b.id))
    }).collect();
    list.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    list.into_iter().take(r.person.bills).map(|x| x.2).collect()
}

pub fn written(w: &mut World, c: CountryId, id: u32, from: (u32, u32)) -> bool {
    let Some(by) = w.minds.pens.iter().find(|x| x.country == c && x.bill == id && x.used && x.turned).map(|x| x.decision) else { return false };
    w.mark(by, from);
    true
}
pub fn settled(w: &mut World, c: CountryId) {
    let bills = &w.country(c).politics.bills;
    let now = |x: &Pen| bills.iter().find(|b| b.id == x.bill);
    let over = |x: &Pen| x.country == c && now(x).is_none_or(|b| b.stage != BillStage::Debate);
    let lost: Vec<(u32, &str)> = w.minds.pens.iter().filter(|x| over(x)).filter_map(|x| {
        let b = now(x);
        if !x.used { return Some((x.decision, if b.is_some_and(|b| b.path.reading.as_ref().is_some_and(|r| r.advice == Advice::Amended)) { AMENDED } else { PASSED })); }
        (!x.signs && b.is_some_and(|b| b.path.signed == Some(true))).then_some((x.decision, BOUGHT))
    }).collect();
    let left: Vec<Pen> = w.minds.pens.iter().filter(|x| !over(x)).cloned().collect();
    w.minds.pens = left;
    for (id, why) in lost { w.minds.refuse(id, why); }
}
