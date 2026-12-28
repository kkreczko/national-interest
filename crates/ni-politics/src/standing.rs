use crate::{government, query::Q, tenure};
use ni_core::prelude::*;

pub fn kind(p: &Politics) -> &'static str {
    let (seats, need, one) = (p.coalition_seats(), government::majority(p), p.government.coalition.len() < 2);
    let spare = || p.government.coalition.iter().skip(1).any(|i| seats - p.parties[*i as usize].seats >= need);
    match (seats >= need, one) { (true, true) => "single_majority", (true, false) => if spare() { "surplus" } else { "minimal_winning" }, (false, true) => "single_minority", (false, false) => "coalition_minority" }
}

pub fn view(q: &Q) -> Value {
    let (w, data, c) = (q.w, q.ctx.data, q.c);
    let p = q.pol();
    if !tenure::runs(p) { return Value::Null; }
    let r = tenure::rules(data, w.country(c));
    let k = &tenure::book(data).w;
    let why = |v: &[(&'static str, f64)], by: f64| v.iter().filter(|x| x.1.abs() > 0.01).map(|x| json!({"text": q.t(&format!("why.tenure.{}", x.0)), "value": by * x.1})).collect::<Vec<_>>();
    let rival = tenure::rival(p, k).map(|x| x.1);
    let open = p.forming.is_none();
    let partners: Vec<Value> = p.government.coalition.iter().skip(1).filter(|_| open && q.sees).map(|i| {
        let x = tenure::case(w, data, c, *i, rival.as_deref());
        let b = p.tenure.books.get(i);
        json!({"party": q.party(*i), "seats": p.parties[*i as usize].seats, "value": x.value, "top": q.t(&format!("why.tenure.{}", x.top())), "kept": b.map_or(0, |b| b.kept), "broken": b.map_or(0, |b| b.broken), "since": b.and_then(|b| b.notice), "why": why(&x.parts, 0.5)})
    }).collect();
    let count = (open && r.motion != "none" && (q.sees || p.tenure.bench.is_some())).then(|| {
        let next = if tenure::constructive(r) { rival.clone() } else { None };
        let t = tenure::tally(w, data, c, MotionKind::Censure, next.as_deref());
        json!({"against": t.against, "support": t.support, "away": t.away, "needed": t.needed, "falls": t.falls && (!tenure::constructive(r) || rival.is_some()), "voters": t.voters.iter().map(|v| json!({"party": q.party(v.party), "seats": v.seats, "side": v.side, "lean": v.lean, "governing": p.governing(v.party), "accord": p.tenure.accords.get(&v.party), "backing": p.tenure.backers.get(&v.party).map(|b| json!({"since": b.since, "price": b.price, "notice": b.notice, "open": p.pledges.iter().filter(|x| x.to == Some(v.party) && x.kept.is_none()).count(), "kept": p.tenure.books.get(&v.party).map_or(0, |b| b.kept), "broken": p.tenure.books.get(&v.party).map_or(0, |b| b.broken)})), "why": why(&v.parts, 1.0)})).collect::<Vec<_>>()})
    });
    let motion = p.tenure.motion.as_ref().map(|m| json!({"kind": m.kind.id(), "name": q.t(&format!("motion.{}", m.kind.id())), "by": m.by.map(|i| q.party(i)), "due": m.due, "heir": m.next.first().map(|i| q.party(*i))}));
    json!({
        "type": kind(p), "type_name": q.t(&format!("cabinet_type.{}", kind(p))), "seats": p.coalition_seats(), "majority": government::majority(p), "seats_total": p.seats_total, "forming": p.forming,
        "rules": [q.t(&format!("rule.motion.{}", r.motion)), q.t(&format!("rule.dissolve.{}", r.dissolve)), q.t(&format!("rule.budget.{}", r.budget))],
        "partners": partners, "count": count, "motion": motion, "rival": rival.filter(|_| q.sees || p.tenure.bench.is_some()).map(|v| v.iter().map(|i| q.party(*i)).collect::<Vec<_>>()),
        "past": p.tenure.counts.iter().rev().take(6).map(|x| json!({"name": q.t(&format!("motion.{}", x.kind.id())), "date": x.date, "against": x.against, "support": x.support, "needed": x.needed, "fell": x.fell, "by": x.by.filter(|i| (*i as usize) < p.parties.len()).map(|i| q.party(i))})).collect::<Vec<_>>(),
        "budget": {"rolled": p.tenure.rolled, "refused": p.tenure.refused, "next": q.late().politics.tenure.budget},
        "bench": p.tenure.bench.map(|i| q.party(i)), "mine": p.tenure.mine.filter(|i| !p.governing(*i) && (*i as usize) < p.parties.len()).map(|i| q.party(i)), "voice": p.tenure.voice,
    })
}
