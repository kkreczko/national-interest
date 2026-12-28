use crate::{government, query::Q, tenure};
use ni_core::{laws::LawOp, prelude::*};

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

pub const KEEP: [&str; 3] = ["a firm promise of the law it wants most", "keeping the promise that is still open", "a promise is no longer enough; first the reasons to leave must go"];
const RECENT: i32 = 24;
pub fn briefing(w: &World, data: &GameData, lang: &str, c: CountryId) -> Value {
    let p = &w.country(c).politics;
    let ago = |d: Date| w.date.months_since(d);
    let party = |i: u8| w.name(data, EntityRef::Party(c, i), lang);
    let ended = |g: &Government| g.fall.as_ref().map(|r| data.text(lang, &format!("why.fall.{r}")).to_string());
    let mut v = json!({"in_office_for_months": ago(p.government.since).max(0), "earlier_governments": p.past.iter().rev().filter(|g| g.until.is_some_and(|u| ago(u) <= RECENT)).take(3).map(|g| json!({"led_by": g.leader_name, "ended_months_ago": g.until.map(ago), "ended_by": ended(g)})).collect::<Vec<_>>()});
    if !tenure::runs(p) { return v; }
    let (seats, need, t) = (p.coalition_seats(), government::majority(p), &p.tenure);
    v["kind"] = json!(data.text(lang, &format!("cabinet_type.{}", kind(p))));
    v["seats_of_the_ruling_parties"] = json!(seats);
    v["seats_needed_for_a_majority"] = json!(need);
    if seats < need { v["seats_missing_for_a_majority"] = json!(need - seats); }
    if let Some(d) = p.forming { v["fallen_and_a_new_one_not_formed_for_months"] = json!(ago(d)); }
    if let Some(m) = &t.motion { v["vote_ahead_on_its_survival"] = json!({"on": data.text(lang, &format!("motion.{}", m.kind.id())), "laid_by": m.by.map(party), "in_months": m.due.months_since(w.date).max(0)}); }
    v["votes_held_on_its_survival"] = json!(t.counts.iter().rev().filter(|x| ago(x.date) <= RECENT).take(3).map(|x| json!({"on": data.text(lang, &format!("motion.{}", x.kind.id())), "months_ago": ago(x.date), "seats_against_the_government": x.against, "seats_for_it": x.support, "seats_needed_to_bring_it_down": x.needed, "the_government_fell": x.fell})).collect::<Vec<_>>());
    if t.rolled { v["budget"] = json!("the budget was voted down and the state runs on that of last year"); }
    if let Some(i) = t.bench.filter(|i| (*i as usize) < p.parties.len()) { v["party_that_left_power_and_now_opposes"] = json!(party(i)); }
    v
}

pub fn place(w: &World, data: &GameData, lang: &str, c: CountryId, i: u8) -> Value {
    let p = &w.country(c).politics;
    if !tenure::runs(p) || p.forming.is_some() || i as usize >= p.parties.len() { return Value::Null; }
    let k = &tenure::book(data).w;
    let say = |v: &[(&'static str, f64)], out: bool| v.iter().filter(|x| if out { x.1 > 0.01 } else { x.1 < -0.01 }).map(|x| data.text(lang, &format!("why.tenure.{}", x.0)).to_string()).collect::<Vec<_>>();
    if !p.governing(i) {
        if tenure::rules(data, w.country(c)).motion == "none" { return json!({"role": "in opposition"}); }
        let t = tenure::tally(w, data, c, MotionKind::Censure, None);
        return t.voters.iter().find(|v| v.party == i).map_or(json!({"role": "in opposition"}), |v| json!({"role": "in opposition", "in_a_vote_on_the_government_today_the_party_would": if v.side < 0 { "vote against the government" } else if v.side > 0 { "support the government" } else { "stay away" }}));
    }
    if government::lead(p) == Some(i) { return json!({"role": "leads the government"}); }
    let rival = tenure::rival(p, k).map(|x| x.1);
    let mut x = tenure::case(w, data, c, i, rival.as_deref());
    let b = p.tenure.books.get(&i);
    let leaves = x.value > 0.0;
    let open: Vec<&Pledge> = p.pledges.iter().filter(|y| y.to == Some(i) && y.kept.is_none()).collect();
    let held = if open.is_empty() { x.value - k.truce } else { x.value } <= k.walk;
    let top = data.text(lang, &format!("why.tenure.{}", x.top())).to_string();
    let away = say(&x.parts, true);
    x.parts.reverse();
    let mut v = json!({"role": "partner in the coalition", "seats": p.parties[i as usize].seats, "the_party_now": if leaves { "wants to leave the government" } else { "wants to stay in the government" }, "speaks_for_leaving": away, "speaks_for_staying": say(&x.parts, false),
        "promises_the_government_kept": b.map_or(0, |b| b.kept), "promises_the_government_broke": b.map_or(0, |b| b.broken), "promises_still_open": open.iter().map(|y| json!({"what": government::pledge_text(w, data, lang, c, &y.what), "due_in_months": y.due.months_since(w.date).max(0)})).collect::<Vec<_>>()});
    if leaves { v["strongest_reason_to_leave"] = json!(top); v["has_wanted_to_leave_for_months"] = json!(b.and_then(|b| b.notice).map_or(0, |d| w.date.months_since(d))); }
    if let Some(ops) = tenure::wish(w, data, c, i) { v["law_the_party_wants_most"] = json!(crate::laws::describe_ops_for(w, data, Some(c), lang, &ops).join(" ")); }
    if leaves { v["what_would_keep_the_party"] = json!(KEEP[if !held { 2 } else { usize::from(!open.is_empty()) }]); }
    v
}

pub fn answers_to(w: &World, data: &GameData, c: CountryId, who: PersonId, ops: &[LawOp]) -> Option<(u8, i32)> {
    let p = &w.country(c).politics;
    if !tenure::runs(p) { return None; }
    let i = p.government.coalition.iter().skip(1).copied().find(|i| p.parties[*i as usize].leader == Some(who))?;
    (crate::parliament::ideology(w, data, c, ops, &p.parties[i as usize].views, Some(i)) > 0.0).then(|| (i, tenure::book(data).w.promise_months))
}
