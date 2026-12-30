use crate::{amend, parliament::{self, Sponsor}, powers::{court, president, rules::rules}};
use ni_core::prelude::*;

pub fn open(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let set = &rules(ctx.data).desk;
    let co = w.country(c);
    let p = &co.politics;
    let home = EntityRef::Country(c);
    let mut out = vec![];
    for b in p.bills.iter().filter(|b| b.stage == BillStage::Debate && b.path.waited && b.government > 0.5 && matches!(b.path.step, Step::Upper | Step::Signature)) {
        let a = args! {"country" => home, "title" => b.title.clone()};
        let desk = b.path.step == Step::Signature;
        let mut k = Call::new(format!("bill:{}:{}", b.id, if desk { "desk" } else { "upper" }), "bill", if desk { "call.bill_sign" } else { "call.bill_upper" }, a.clone(), b.vote_on.plus(-1), b.vote_on.max(w.date)).room("law", json!({"tab": "bills"})).lapses(if desk { "lapse.bill_sign" } else { "lapse.bill_upper" });
        let mut stand = "reply.stand";
        if desk {
            let who = president::holder(w, c);
            k.asks = who.map(EntityRef::Person);
            k.who = who;
            let f = parliament::forecast(w, ctx.data, c, &b.ops, Sponsor::of(b), &b.support, &ctx.exposure(w, c, &b.ops));
            let over = f.yes >= f.override_needed;
            if over {
                k.key = "call.bill_back".into();
                k.args.insert("yes".into(), json!(f.yes));
                k.args.insert("needed".into(), json!(f.override_needed));
                k = k.lapses("lapse.bill_back");
            }
            if let Some(s) = f.president {
                for r in s.reasons.iter().filter(|r| r.value < 0.0).take(3) { k = k.because("call.why.speaks_against", args! {"what" => format!("#{}", r.key)}); }
            }
            k = k.reply(Answer::new("persuade", "reply.persuade", "politics.persuade", json!({"bill": b.id})).worth(&[("ideology", set.signed_worth[0]), ("survival", set.signed_worth[1])]));
            if let Some((_, kept)) = amend::milder(w, ctx, c, b) {
                k.args.insert("share".into(), json!((kept * 100.0).round()));
                k = k.reply(Answer::new("soften", "reply.soften", "politics.soften", json!({"bill": b.id})).worth(&[("ideology", set.signed_worth[0] * kept)]));
            }
            if over { stand = "reply.insist"; }
        } else if let Some((yes, _, needed)) = b.path.upper { k = k.because("call.why.votes", args! {"yes" => yes, "needed" => needed}); }
        out.push(k.reply(Answer::quiet("stand", stand)).reply(Answer::new("withdraw", "reply.withdraw", "politics.withdraw", json!({"bill": b.id})).worth(&[("ideology", set.withdrawn_worth)])));
    }
    for x in p.powers.court.iter().flat_map(|k| &k.cases).filter(|x| x.state == CaseState::Struck) {
        let (legit, mood) = court::defy_cost(co, ctx.data);
        let mut k = Call::new(format!("case:{}", x.id), "court", "call.court", args! {"country" => home, "title" => x.title.clone(), "by" => x.by}, x.ruled.unwrap_or(x.filed), x.due.plus(-1).max(w.date)).from(x.by, None)
            .reply(Answer::new("yes", "reply.comply_court", "politics.verdict", json!({"case": x.id, "comply": true})).worth(&[("ideology", set.obeyed_worth[0]), ("survival", set.obeyed_worth[1])]))
            .reply(Answer::new("no", "reply.defy_court", "politics.verdict", json!({"case": x.id, "comply": false})).worth(&[("ideology", set.defied_worth[0]), ("survival", set.defied_worth[1] * (legit + mood)), ("stability", set.defied_worth[1] * legit)]))
            .lapses("lapse.court");
        k.grave = true;
        out.push(k);
    }
    out
}
