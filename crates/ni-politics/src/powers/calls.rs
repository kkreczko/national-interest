use crate::{parliament::{self, Sponsor}, powers::{acts, court, president}};
use ni_core::prelude::*;

fn withdraw(bill: u32) -> Answer { Answer::new("withdraw", "reply.withdraw", "politics.withdraw", json!({"bill": bill})).worth(&[("ideology", -0.2)]) }
pub fn open(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let co = w.country(c);
    let p = &co.politics;
    let home = EntityRef::Country(c);
    let mut out = vec![];
    for b in p.bills.iter().filter(|b| b.stage == BillStage::Debate && b.path.waited && b.government > 0.5 && matches!(b.path.step, Step::Upper | Step::Signature)) {
        let a = args! {"country" => home, "title" => b.title.clone()};
        let desk = b.path.step == Step::Signature;
        let mut k = Call::new(format!("bill:{}:{}", b.id, if desk { "desk" } else { "upper" }), "bill", if desk { "call.bill_sign" } else { "call.bill_upper" }, a.clone(), b.vote_on.plus(-1), b.vote_on.max(w.date)).room("law", json!({"tab": "bills"})).lapses(if desk { "lapse.bill_sign" } else { "lapse.bill_upper" });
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
            k = k.reply(if over { Answer::quiet("insist", "reply.insist") } else { Answer::new("persuade", "reply.persuade", "politics.persuade", json!({"bill": b.id})).worth(&[("ideology", 0.3), ("survival", 0.1)]) });
            let soft = acts::milder(w, ctx, c, b).is_some();
            if soft { k = k.reply(Answer::new("amend", "reply.amend", "politics.amend", json!({"bill": b.id})).worth(&[("ideology", 0.1)])); }
            if soft || over { out.push(k.reply(withdraw(b.id))); continue; }
        } else if let Some((yes, _, needed)) = b.path.upper { k = k.because("call.why.votes", args! {"yes" => yes, "needed" => needed}); }
        out.push(k.reply(Answer::quiet("stand", "reply.stand")).reply(withdraw(b.id)));
    }
    for x in p.powers.court.iter().flat_map(|k| &k.cases).filter(|x| x.state == CaseState::Struck) {
        let (legit, mood) = court::defy_cost(co);
        let mut k = Call::new(format!("case:{}", x.id), "court", "call.court", args! {"country" => home, "title" => x.title.clone(), "by" => x.by}, x.ruled.unwrap_or(x.filed), x.due.plus(-1).max(w.date)).from(x.by, None)
            .reply(Answer::new("yes", "reply.comply_court", "politics.verdict", json!({"case": x.id, "comply": true})).worth(&[("ideology", -0.2), ("survival", 0.1)]))
            .reply(Answer::new("no", "reply.defy_court", "politics.verdict", json!({"case": x.id, "comply": false})).worth(&[("ideology", 0.2), ("survival", -3.0 * (legit + mood)), ("stability", -3.0 * legit)]))
            .lapses("lapse.court");
        k.grave = true;
        out.push(k);
    }
    out
}
