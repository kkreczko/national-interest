use crate::{brain::appeal, diplomacy::*, orgs::leader, power::*};
use ni_core::prelude::*;

fn what(w: &World, ctx: &Ctx, o: &Offer) -> (&'static str, Args) {
    let mut a = args! {"from" => cref(o.from), "country" => cref(o.to)};
    let list = |v: &[RegionId]| v.first().map_or(json!(""), |r| json!(EntityRef::Region(*r)));
    let key = match &o.what {
        OfferKind::Treaty { treaty, secret } => { a.insert("what".into(), json!(format!("#treaty.{}", kind_id(*treaty)))); if *secret { "treaty_secret" } else { "treaty" } }
        OfferKind::Contract { good, months, price, sell, .. } => {
            a.insert("good".into(), json!(format!("#good.{}", ctx.data.goods[good.i()].id)));
            a.insert("months".into(), json!(months));
            a.insert("share".into(), json!((100.0 * price / w.trade.world_price.get(good.i()).copied().unwrap_or(1.0).max(0.01)).round()));
            if *sell { "contract_sell" } else { "contract_buy" }
        }
        OfferKind::Peace { war, terms, .. } => {
            a.insert("what".into(), json!(format!("#peace.{terms}")));
            match ally(w, *war, o.to) { Some(lead) => { a.insert("lead".into(), json!(cref(lead))); "peace_alone" } None => "peace" }
        }
        OfferKind::CallToArms { war } => {
            let x = &w.wars[*war as usize];
            let foe = if x.attackers.contains(&o.from) { x.defenders[0] } else { x.attackers[0] };
            a.insert("foe".into(), json!(cref(foe)));
            "arms"
        }
        OfferKind::Land { regions, swap, ask, .. } => {
            a.insert("region".into(), list(regions));
            a.insert("other".into(), list(swap));
            if !swap.is_empty() { "swap" } else if *ask { "land_ask" } else { "land_give" }
        }
        OfferKind::Union { into } => { a.insert("into".into(), json!(cref(*into))); "union" }
        OfferKind::Truce => "truce",
    };
    (key, a)
}
fn ally(w: &World, war: u32, me: CountryId) -> Option<CountryId> {
    let x = w.wars.get(war as usize)?;
    [&x.attackers, &x.defenders].into_iter().find(|s| s.contains(&me)).map(|s| s[0]).filter(|l| *l != me)
}
fn reasons(w: &World, ctx: &Ctx, me: CountryId, o: &Offer) -> Vec<(&'static str, f64)> {
    match &o.what { OfferKind::Treaty { treaty, .. } => willing(w, me, o.from, *treaty), OfferKind::Peace { war, terms, reparations } if w.wars.get(*war as usize).is_some_and(|x| x.until.is_none()) => crate::war::verdict(w, *war as usize, me, terms, (reparations * 6.0).min(0.6)), OfferKind::Truce => crate::reprisal::truce(w, ctx.data, me, o.from), _ => vec![] }
}

pub fn open(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    let d = &w.diplomacy;
    let mut out = vec![];
    for o in d.offers.iter().filter(|o| o.to == me) {
        let (key, a) = what(w, ctx, o);
        let v = appeal(w, ctx, me, o);
        let arms = matches!(o.what, OfferKind::CallToArms { .. });
        let last = o.until.plus(-1).max(w.date);
        let mut c = Call::new(format!("offer:{}", o.id), "foreign", &format!("call.offer.{key}"), a, o.until.plus(-3), last)
            .from(cref(o.from), leader(w, o.from))
            .because("call.why.relations", args! {"from" => cref(o.from), "n" => d.score(me, o.from).round()})
            .reply(ni_core::calls::accept(true, "reply.accept", "nations.reply", "offer", o.id).worth(&[("security", v)]))
            .reply(ni_core::calls::accept(false, "reply.refuse", "nations.reply", "offer", o.id).worth(&[("prestige", if arms { -0.35 } else { -0.02 })]))
            .lapses(if arms { "lapse.arms" } else { "lapse.offer" });
        let mut r = reasons(w, ctx, me, o);
        r.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        for (k, x) in r.into_iter().filter(|x| x.1.abs() > 0.05).take(3) { c = c.because(if x > 0.0 { "call.why.speaks_for" } else { "call.why.speaks_against" }, args! {"what" => format!("#{k}")}); }
        c.grave = match o.what { OfferKind::Contract { .. } => false, OfferKind::Treaty { treaty, .. } => matches!(treaty, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::CustomsUnion | TreatyKind::BasingRights), _ => true };
        c.sole = c.grave;
        out.push(c);
    }
    let live: Vec<&Threat> = d.threats.iter().filter(|t| !t.resolved && (t.to == me || t.from == me && w.date >= t.deadline.plus(-1))).collect();
    if live.is_empty() { return out; }
    let field = crate::menace::Field::new(w, ctx.data);
    for t in live {
        let a = args! {"from" => cref(t.from), "country" => cref(t.to), "demand" => format!("#demand.{}", t.demand), "means" => format!("#means.{}", t.action)};
        let mut c = if t.to == me {
            let sure = trusted(w, ctx.data, &field, t);
            let v = would_comply(w, ctx.data, &field, t);
            let next = crate::demands::next(w, ctx.data, &field, t.from, t.to, &t.demand);
            let mut c = Call::new(format!("threat:{}", t.id), "threat", "call.threat", a, t.made, t.deadline.plus(-1).max(w.date))
                .from(cref(t.from), leader(w, t.from))
                .because("call.why.belief", args! {"n" => (sure * 100.0).round()})
                .because("call.why.strength", args! {"from" => cref(t.from), "n" => (known_strength(w, me, t.from) / strength(w.country(me)).max(1e-6) * 100.0).round()})
                .reply(ni_core::calls::accept(true, "reply.yield", "nations.answer", "threat", t.id).worth(&[("security", v), ("prestige", -0.4)]))
                .reply(ni_core::calls::accept(false, "reply.defy", "nations.answer", "threat", t.id).worth(&[("prestige", 0.25), ("security", -v)]))
                .lapses("lapse.threat");
            if t.shown > 0.0 { c = c.because("call.why.shown", args! {"from" => cref(t.from)}); }
            if let Some(n) = next.filter(|n| n.odds >= 0.005) { c = c.because("call.why.next", args! {"from" => cref(t.from), "demand" => format!("#demand.{}", n.demand), "n" => (n.odds * 100.0).round()}); }
            c
        } else {
            let v = crate::demands::resolve(w, ctx.data, &field, t);
            Call::new(format!("ours:{}", t.id), "threat", "call.ours", a, t.deadline.plus(-1), t.deadline.max(w.date))
                .from(cref(t.to), leader(w, t.to))
                .because("call.why.word", args! {"n" => (d.resolve[me.i()] * 100.0).round()})
                .reply(Answer::new("act", "reply.act_on_it", "nations.follow_through", json!({"threat": t.id, "act": true})).worth(&[("security", v)]))
                .reply(Answer::new("back", "reply.back_down", "nations.follow_through", json!({"threat": t.id, "act": false})).worth(&[("security", -v)]))
                .lapses("lapse.ours")
        };
        for (k, _) in t.why.iter().take(2) { c = c.because("call.why.stake", args! {"from" => cref(t.from), "what" => format!("#{k}")}); }
        c.grave = true;
        c.sole = true;
        out.push(c);
    }
    out
}
