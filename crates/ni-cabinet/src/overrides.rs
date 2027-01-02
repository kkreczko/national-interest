use crate::{levers, orders, rules::rules, view::lever_name};
use ni_core::prelude::*;
use ni_politics::{amend, laws};

pub struct Hit { pub op: usize, pub lever: String }

pub fn hits(co: &Country, data: &GameData, ops: &[LawOp]) -> Vec<Hit> {
    let b = &co.politics.cabinet;
    let mut out: Vec<Hit> = vec![];
    for (i, op) in ops.iter().enumerate() {
        if matches!(op, LawOp::SetPolicy { .. }) && laws::changes(co, data, std::slice::from_ref(op)).iter().all(|x| (x.2 - x.1).abs() < 1e-9) { continue; }
        let keys = levers::of_op(data, op);
        let (stop, ask) = orders::check(co, data, "politics.bill", &Value::Null, std::slice::from_ref(op), &keys);
        if stop.is_none() && ask.is_none() && !b.pins.iter().any(|p| levers::touches(&keys, &p.lever)) { continue; }
        if let Some(lever) = keys.into_iter().next().filter(|k| out.iter().all(|x| x.lever != *k)) { out.push(Hit { op: i, lever }); }
    }
    out
}

pub fn foreign(b: &Bill) -> bool { b.government < 1.0 && matches!(b.proposer, EntityRef::Party(..)) }
pub fn tabled<'a>(co: &'a Country, lever: &str, data: &GameData) -> Option<&'a Bill> {
    co.politics.bills.iter().find(|b| b.stage == BillStage::Debate && foreign(b) && hits(co, data, &b.ops).iter().any(|h| levers::touches(std::slice::from_ref(&h.lever), lever)))
}
pub fn beaten<'a>(co: &'a Country, p: &Pin, data: &GameData) -> Option<&'a Law> {
    let own = |l: &Law| l.decree || co.politics.bills.iter().any(|b| b.cause == Some(l.cause) && !foreign(b));
    co.politics.laws.iter().rev().find(|l| !l.repealed && l.date > p.since && l.ops.iter().any(|o| levers::touches(&levers::of_op(data, o), &p.lever))).filter(|l| !own(l))
}

pub fn calls(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let rule = rules(ctx.data);
    let co = w.country(c);
    if !co.played() { return vec![]; }
    let (data, lang) = (ctx.data, w.settings.lang.as_str());
    let mut out = vec![];
    for b in co.politics.bills.iter().filter(|b| b.stage == BillStage::Debate && b.path.step == Step::Lower && foreign(b)) {
        let struck = hits(co, data, &b.ops);
        if struck.is_empty() { continue; }
        let odds = amend::odds(w, ctx, c, b);
        let mut k = Call::new(format!("bill:{}:limits", b.id), "bill", "call.bill_overrides", args! {"country" => EntityRef::Country(c), "party" => b.proposer, "title" => b.title.clone()}, b.introduced, b.vote_on.plus(-1).max(w.date))
            .from(b.proposer, None).room("law", json!({"tab": "bills"})).lapses("lapse.bill_overrides").law(&b.title, &b.ops);
        k.who = match b.proposer { EntityRef::Party(x, i) => w.country(x).politics.parties.get(i as usize).and_then(|q| q.leader).filter(|p| w.person(*p).active()), _ => None };
        for h in &struck {
            let a = args! {"what" => lever_name(w, data, lang, &h.lever)};
            k = match laws::changes(co, data, std::slice::from_ref(&b.ops[h.op])).first() {
                Some((p, old, new, _)) => { let d = &data.policies[p.i()]; let mut a = a; a.extend(args! {"old" => laws::format_value(data, lang, d, *old), "new" => laws::format_value(data, lang, d, *new)}); k.because("call.why.overrides_value", a) }
                None => k.because("call.why.overrides", a),
            };
        }
        k = k.stake(if odds.yes >= odds.needed { "call.stake.bill_passes" } else { "call.stake.bill_short" }, args! {"yes" => odds.yes, "needed" => odds.needed});
        if let Some(signs) = odds.signs { k = k.because(if signs { "call.why.would_sign" } else { "call.why.would_veto" }, args! {}); }
        k = k.reply(Answer::new("oppose", "reply.oppose_bill", "politics.position", json!({"bill": b.id, "stance": "oppose"})).worth(&[("ideology", rule.desk.oppose)]));
        let ops = amend::softened(co, data, &b.ops, &struck.iter().map(|h| h.op).collect::<Vec<_>>());
        if !ops.is_empty() { k = k.reply(Answer::new("amend", "reply.amend_bill", "politics.amend", json!({"bill": b.id, "ops": ops})).worth(&[("ideology", rule.desk.amend)])); }
        out.push(k.reply(Answer::quiet("stand", "reply.let_bill")));
    }
    out
}
