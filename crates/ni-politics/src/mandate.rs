use crate::{agenda, government, laws, parliament::{self, Sponsor}, query::Q, tenure};
use EntityRef as E;
use ni_core::{laws::LawOp, prelude::*};

const UNDO: usize = 6;
const WISHES: usize = 2;

pub fn before(p: &Politics) -> Option<&Government> { p.past.last().filter(|g| g.until == Some(p.government.since) && !p.government.coalition.is_empty()) }
pub fn passed(p: &Politics) -> Option<&Government> {
    let now = &p.government.coalition;
    before(p).filter(|g| g.coalition.first() != now.first() || g.coalition.len() != now.len() || g.coalition.iter().any(|i| !now.contains(i)))
}

pub struct Undo<'a> { pub law: &'a Law, pub ops: Vec<LawOp>, pub want: f64 }
pub fn undo<'a>(w: &'a World, data: &GameData, c: CountryId) -> Vec<Undo<'a>> {
    let co = w.country(c);
    let p = &co.politics;
    let (Some(g), Some(l)) = (before(p), government::lead(p)) else { return vec![] };
    let mut out: Vec<Undo> = p.laws.iter().filter(|x| x.date >= g.since && x.date < p.government.since && !x.repealed && !x.previous.is_empty()).filter_map(|law| {
        let ops = ni_core::laws::validate(w, data, c, &law.previous).ok()?;
        if ops.iter().all(|o| parliament::in_force(co, data, o)) { return None; }
        let want = parliament::ideology(w, data, c, &ops, &p.parties[l as usize].views, Some(l));
        (want > 0.0).then_some(Undo { law, ops, want })
    }).collect();
    out.sort_by(|a, b| b.want.total_cmp(&a.want).then(b.law.date.cmp(&a.law.date)));
    out
}

pub enum Bearing { Keeps, Breaks }
pub fn bearing(co: &Country, data: &GameData, promised: &[LawOp], ops: &[LawOp]) -> Option<Bearing> {
    let far = |a: f64, b: f64| (a - b).abs();
    let mut met = 0;
    for x in promised {
        let LawOp::SetPolicy { policy, value } = x else { met += usize::from(ops.contains(x)); continue };
        let Some(id) = data.find_policy(policy) else { continue };
        let Some(new) = laws::changes(co, data, ops).into_iter().find(|y| y.0 == id).map(|y| y.2) else { continue };
        if far(new, *value) > far(co.enacted(data, id), *value) { return Some(Bearing::Breaks); }
        met += usize::from(parliament::near(data, id, new, *value));
    }
    (met == promised.len()).then_some(Bearing::Keeps)
}

pub struct Effect { pub party: Option<u8>, pub now: f64, pub after: f64, pub keeps: Vec<PledgeKind>, pub breaks: Vec<PledgeKind> }
pub fn effects(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Vec<Effect> {
    let co = w.country(c);
    let p = &co.politics;
    let sides = |to: Option<u8>| {
        let (mut keeps, mut breaks) = (vec![], vec![]);
        for x in p.pledges.iter().filter(|x| x.to == to && x.who.is_none() && x.kept.is_none()) {
            let PledgeKind::Law { ops: promised } = &x.what else { continue };
            match bearing(co, data, promised, ops) { Some(Bearing::Keeps) => keeps.push(x.what.clone()), Some(Bearing::Breaks) => breaks.push(x.what.clone()), None => {} }
        }
        (keeps, breaks)
    };
    let mut out = vec![];
    let (keeps, breaks) = sides(None);
    if !keeps.is_empty() || !breaks.is_empty() { out.push(Effect { party: None, now: 0.0, after: 0.0, keeps, breaks }); }
    if !tenure::runs(p) || p.forming.is_some() { return out; }
    let k = &tenure::book(data).w;
    let other = tenure::rival(p, k).map(|x| x.1);
    for i in p.government.coalition.iter().skip(1).copied() {
        let now = tenure::case(w, data, c, i, other.as_deref()).value;
        let (keeps, breaks) = sides(Some(i));
        let gain = parliament::ideology(w, data, c, ops, &p.parties[i as usize].views, Some(i));
        let after = now + tenure::after_law(p, data, i, gain) + if keeps.is_empty() { 0.0 } else { tenure::after_word(p, k, i, true, keeps.len()) };
        out.push(Effect { party: Some(i), now, after, keeps, breaks });
    }
    out
}

fn count(q: &Q, ops: &[LawOp]) -> Value {
    let (w, data, p) = (q.w, q.ctx.data, q.pol());
    let ex = q.ctx.exposure(w, q.c, ops);
    let f = parliament::forecast(w, data, q.c, ops, Sponsor::GOVERNMENT, &[], &ex);
    json!({"yes": f.yes, "needed": f.needed, "passes": f.passes(), "against": f.parties.iter().filter(|s| p.governing(s.party) && s.share < 0.5).map(|s| q.party(s.party)).collect::<Vec<_>>()})
}
fn words(q: &Q, x: &PledgeKind) -> String { government::pledge_text(q.w, q.ctx.data, q.lang, q.c, x) }
pub fn shown(q: &Q, ops: &[LawOp]) -> Value {
    json!(effects(q.w, q.ctx.data, q.c, ops).iter().map(|x| json!({"party": x.party.map(|i| q.party(i)), "now": x.now, "after": x.after, "keeps": x.keeps.iter().map(|y| words(q, y)).collect::<Vec<_>>(), "breaks": x.breaks.iter().map(|y| words(q, y)).collect::<Vec<_>>()})).collect::<Vec<_>>())
}

pub fn view(q: &Q) -> Value {
    let (w, data, c) = (q.w, q.ctx.data, q.c);
    let co = w.country(c);
    let p = q.pol();
    let Some(lead) = government::lead(p).filter(|_| p.seats_total > 0) else { return Value::Null };
    let k = &tenure::book(data).w;
    let r = tenure::rules(data, co);
    let live = tenure::runs(p) && p.forming.is_none();
    let rival = if live { tenure::rival(p, k).map(|x| x.1) } else { None };
    let demand = |x: &Pledge| {
        let mut v = json!({"text": words(q, &x.what), "made": x.made, "due": x.due, "kept": x.kept});
        if let (PledgeKind::Law { ops }, None) = (&x.what, x.kept) { v["ops"] = json!(ops); v["title"] = json!(agenda::title(w, data, ops)); v["count"] = count(q, ops); }
        v
    };
    let owed = |to: Option<u8>| p.pledges.iter().filter(|x| x.to == to && x.who.is_none()).map(demand).collect::<Vec<_>>();
    let wishes = |i: u8| -> Vec<Value> {
        agenda::wishes(w, data, c, i).into_iter().filter(|x| !p.pledges.iter().any(|y| matches!(&y.what, PledgeKind::Law { ops } if bearing(co, data, ops, &x.ops).is_some()))).take(WISHES)
            .map(|x| json!({"text": laws::sentences(laws::describe_ops_for(w, data, Some(c), q.lang, &x.ops)), "ops": x.ops, "title": agenda::title(w, data, &x.ops), "count": count(q, &x.ops)})).collect()
    };
    let parties: Vec<Value> = p.government.coalition.iter().copied().chain(p.tenure.backers.keys().copied()).map(|i| {
        let inside = p.governing(i);
        let mut v = json!({"party": q.party(i), "seats": p.parties[i as usize].seats, "lead": i == lead, "inside": inside, "owed": owed(Some(i)), "wishes": wishes(i)});
        if live && inside && i != lead {
            let pull = tenure::case(w, data, c, i, rival.as_deref()).value;
            let open = p.pledges.iter().any(|x| x.to == Some(i) && x.kept.is_none());
            let b = p.tenure.books.get(&i);
            v["pull"] = json!(pull);
            v["broken_pull"] = json!(open.then(|| pull + tenure::after_word(p, k, i, false, 1)));
            v["kept"] = json!(b.map_or(0, |b| b.kept));
            v["broken"] = json!(b.map_or(0, |b| b.broken));
            v["without"] = json!(p.coalition_seats() - p.parties[i as usize].seats);
        }
        v
    }).collect();
    let undone: Vec<Value> = undo(w, data, c).iter().take(UNDO).map(|x| json!({"id": x.law.cause, "title": x.law.title, "date": x.law.date, "want": x.want, "changes": laws::describe_ops_for(w, data, Some(c), q.lang, &x.law.ops), "ops": x.ops,
        "for": p.government.coalition.iter().filter(|i| parliament::ideology(w, data, c, &x.ops, &p.parties[**i as usize].views, Some(**i)) > 0.0).map(|i| q.party(*i)).collect::<Vec<_>>(), "count": count(q, &x.ops)})).collect();
    let head = |g: &Government| if g.leader_name.is_empty() { q.t("politics.unnamed") } else { spelled(&g.leader_name, q.lang).to_string() };
    let next = if tenure::constructive(r) { rival.clone() } else { None };
    let t = (live && r.motion != "none").then(|| tenure::tally(w, data, c, MotionKind::Censure, next.as_deref()));
    let hall = p.holder(Office::OppositionLeader).and_then(|x| w.people.get(x.i())).and_then(|x| x.party);
    let out: Vec<Value> = before(p).into_iter().flat_map(|g| &g.coalition).copied().filter(|i| !p.governing(*i) && (*i as usize) < p.parties.len()).map(|i| {
        let x = &p.parties[i as usize];
        let v = t.as_ref().and_then(|t| t.voters.iter().find(|v| v.party == i));
        json!({"party": q.party(i), "seats": x.seats, "polls": x.polls, "vote": x.vote, "side": v.map(|v| v.side), "why": v.map(|v| v.parts.iter().filter(|y| y.1.abs() > 0.01).take(3).map(|y| json!({"text": q.t(&tenure::word(y)), "value": y.1})).collect::<Vec<_>>()),
            "signs": r.motion != "none" && x.seats as f64 >= r.signatures * p.seats_total as f64, "heads": hall == Some(i), "backs": p.tenure.backers.contains_key(&i),
            "motions": p.tenure.counts.iter().filter(|y| y.by == Some(i) && y.date >= p.government.since).count(),
            "bills": p.bills.iter().filter(|b| b.proposer == E::Party(c, i) && b.stage == BillStage::Debate).map(|b| json!({"id": b.id, "title": b.title})).collect::<Vec<_>>(),
            "inquiries": p.powers.commissions.iter().filter(|x| x.by == Some(i) && x.opened >= p.government.since).map(|x| json!({"id": x.id, "who": spelled(&w.person(x.subject).name(), q.lang), "title": q.t(&format!("inquiry.{}", x.kind)), "open": x.open()})).collect::<Vec<_>>()})
    }).collect();
    json!({
        "since": p.government.since, "leader": head(&p.government), "forming": p.forming, "next_election": p.next_election, "seats": p.coalition_seats(), "majority": government::majority(p), "seats_total": p.seats_total,
        "before": before(p).map(|g| json!({"leader": head(g), "since": g.since, "until": g.until, "fall": g.fall.as_ref().map(|f| q.t(&format!("why.fall.{f}"))), "parties": g.coalition.iter().filter(|i| (**i as usize) < p.parties.len()).map(|i| q.party(*i)).collect::<Vec<_>>()})),
        "passed": passed(p).is_some(), "voters": owed(None), "parties": parties, "undo": undone, "out": out,
        "motion": t.as_ref().map(|t| json!({"against": t.against, "needed": t.needed, "signatures": (r.signatures * p.seats_total as f64).ceil() as u32, "constructive": tenure::constructive(r), "heir": rival.as_ref().map(|v| v.iter().map(|i| q.party(*i)).collect::<Vec<_>>())})),
    })
}

pub fn calls(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let co = w.country(c);
    let p = &co.politics;
    if !co.human() || p.forming.is_some() || !p.regime.democratic() || w.date.months_since(p.government.since) > 1 || p.seats_total == 0 { return vec![]; }
    let (Some(g), Some(l)) = (passed(p), government::lead(p)) else { return vec![] };
    let a = args! {"country" => E::Country(c), "party" => E::Party(c, l), "leader" => government::leader_name(w, c), "old" => g.leader_name.clone(), "seats" => p.coalition_seats(), "total" => p.seats_total, "need" => government::majority(p)};
    let mut k = Call::new(format!("mandate:{}", p.government.since.0), "coalition", "call.mandate", a, p.government.since, p.government.since.plus(1)).room("cabinet", json!({"tab": "mandate"})).lapses("lapse.mandate");
    if let Some(f) = &g.fall { k = k.because("call.why.mandate_fall", args! {"reason" => format!("#why.fall.{f}")}); }
    let owed = p.pledges.iter().filter(|x| x.kept.is_none() && x.to.is_some()).count();
    if owed > 0 { k = k.because("call.why.mandate_owed", args! {"n" => owed}); }
    let n = undo(w, ctx.data, c).len();
    if n > 0 { k = k.because("call.why.mandate_undo", args! {"n" => n}); }
    let spare = p.coalition_seats() as i64 - government::majority(p) as i64;
    k = k.stake(if spare >= 0 { "call.stake.mandate" } else { "call.stake.mandate_short" }, args! {"n" => spare.abs()});
    (k.sole, k.grave, k.asks, k.who) = (true, true, Some(E::Party(c, l)), government::valid(w, c, Some(p.leader())));
    vec![k.reply(Answer::quiet("take", "reply.mandate.take"))]
}
