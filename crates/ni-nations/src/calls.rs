use crate::{brain::appeal, diplomacy::*, orgs::leader, power::*};
use ni_core::prelude::*;

pub fn what(w: &World, ctx: &Ctx, o: &Offer) -> (&'static str, Args) {
    let mut a = args! {"from" => cref(o.from), "country" => cref(o.to)};
    let list = |v: &[RegionId]| v.first().map_or(json!(""), |r| json!(EntityRef::Region(*r)));
    let key = match &o.what {
        OfferKind::Treaty { treaty, secret, .. } => { a.insert("what".into(), json!(format!("#treaty.{}", kind_id(*treaty)))); if *secret { "treaty_secret" } else { "treaty" } }
        OfferKind::Contract { good, weekly, months, price, sell } => {
            a.insert("good".into(), json!(format!("#good.{}", ctx.data.goods[good.i()].id)));
            a.insert("months".into(), json!(months));
            a.insert("sum".into(), json!(weekly * price * WEEKS_PER_YEAR));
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

fn exact(w: &World, t: &Threat) -> Value {
    let what = format!("#demand.{}", t.demand);
    let of = |x: Value| json!([{"text": "call.demand.of", "what": what, "of": x}]);
    match t.demand.as_str() {
        "cede_region" => of(t.params["region"].clone()),
        "stop_support" => t.params["third"].as_str().and_then(|k| w.countries.iter().find(|c| c.iso3 == k)).map_or(json!(what), |c| of(json!(cref(c.id)))),
        "return_object" => of(t.params["object"].clone()),
        "tribute" => json!([{"text": "call.demand.sum", "what": what, "of": t.params["share"].as_f64().unwrap_or(0.0) * w.country(t.to).econ.m.gdp}]),
        _ => json!(what),
    }
}
fn motive(w: &World, ctx: &Ctx, me: CountryId, o: &Offer, c: Call) -> Call {
    let held = |c: CountryId, g: GoodId| (100.0 * w.country(c).econ.x.fill.get(g.i()).copied().unwrap_or(1.0)).round();
    if let OfferKind::Contract { good, sell, .. } = &o.what {
        let needy = if *sell { me } else { o.from };
        return c.now("call.why.fill", args! {"who" => cref(needy), "good" => format!("#good.{}", ctx.data.goods[good.i()].id), "n" => held(needy, *good)});
    }
    if !matches!(o.what, OfferKind::Treaty { .. } | OfferKind::Peace { .. } | OfferKind::Truce) { return c; }
    let mirror = Offer { from: me, to: o.from, ..o.clone() };
    let general = |k: &str| matches!(k, "why.relations" | "why.trust");
    match grounds(w, ctx, o.from, &mirror).into_iter().filter(|x| x.1 > 0.0).max_by(|a, b| general(b.0).cmp(&general(a.0)).then(a.1.total_cmp(&b.1))) {
        Some((k, _)) => c.now("call.why.theirs", args! {"from" => cref(o.from), "what" => format!("#{k}")}),
        None => c,
    }
}

pub fn open(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    let d = &w.diplomacy;
    let mut out = vec![];
    for o in d.offers.iter().filter(|o| o.to == me) {
        let (key, a) = what(w, ctx, o);
        let v = appeal(w, ctx, me, o);
        let [cold, _, trust] = chill(&o.what);
        let (old, kept) = (d.score(me, o.from), d.trust(o.from, me));
        let drop = args! {"from" => cref(o.from), "old" => old.round(), "new" => (old + cold).max(-100.0).round(), "trust" => (100.0 * kept).round(), "left" => (100.0 * kept * trust).round()};
        let arms = matches!(o.what, OfferKind::CallToArms { .. });
        let last = o.until.plus(-1).max(w.date);
        let mut c = Call::new(format!("offer:{}", o.id), "foreign", &format!("call.offer.{key}"), a, o.until.plus(-3), last)
            .from(cref(o.from), leader(w, o.from))
            .because("call.why.relations", args! {"from" => cref(o.from), "n" => d.score(me, o.from).round()})
            .reply(ni_core::calls::accept(true, "reply.accept", "nations.reply", "offer", o.id).worth(&[("security", v)]))
            .reply(ni_core::calls::accept(false, "reply.refuse", "nations.reply", "offer", o.id).worth(&[("prestige", if arms { -0.35 } else { -0.02 })]))
            .lapses(if arms { "lapse.arms" } else { "lapse.offer" });
        c = motive(w, ctx, me, o, c).stake(if arms { "call.stake.arms" } else { "call.stake.cold" }, drop).see("foreign", json!({"tab": if matches!(o.what, OfferKind::Contract { .. }) { "deals" } else { "relations" }}));
        let mut r = if matches!(o.what, OfferKind::Land { .. } | OfferKind::Union { .. }) { vec![] } else { grounds(w, ctx, me, o) };
        r.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        for (k, x) in r.into_iter().filter(|x| x.1.abs() > 0.05).take(3) { c = c.because(if x > 0.0 { "call.why.speaks_for" } else { "call.why.speaks_against" }, args! {"what" => format!("#{k}")}); }
        if let OfferKind::Peace { held, .. } = o.what {
            let sum = ni_economy::held::total(w, o.from, me);
            if sum >= 1.0 { c = c.because(&format!("call.why.held_{}", held.id()), args! {"from" => cref(o.from), "n" => sum.round()}); }
        }
        if let OfferKind::Treaty { scope: Some(k), .. } = o.what { c = c.because("call.why.scope", args! {"scope" => format!("#sharing.{}", k.id())}); }
        c.grave = match o.what { OfferKind::Contract { .. } => false, OfferKind::Treaty { treaty, .. } => matches!(treaty, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::CustomsUnion | TreatyKind::BasingRights), _ => true };
        c.sole = c.grave;
        out.push(c);
    }
    let live: Vec<&Threat> = d.threats.iter().filter(|t| !t.resolved && (t.to == me || t.from == me && w.date >= t.deadline.plus(-1))).collect();
    if live.is_empty() { return out; }
    let field = crate::menace::Field::new(w, ctx.data);
    for t in live {
        let a = args! {"from" => cref(t.from), "country" => cref(t.to), "demand" => exact(w, t), "means" => format!("#means.{}", t.action)};
        let mut c = if t.to == me {
            let sure = trusted(w, ctx.data, &field, t);
            let v = would_comply(w, ctx.data, &field, t);
            let next = crate::demands::next(w, ctx.data, &field, t.from, t.to, &t.demand);
            let mut c = Call::new(format!("threat:{}", t.id), "threat", "call.threat", a, t.made, t.deadline.plus(-1).max(w.date))
                .from(cref(t.from), leader(w, t.from))
                .stake("call.stake.threat", args! {"means" => format!("#means.{}", t.action), "n" => (sure * 100.0).round()})
                .because("call.why.strength", args! {"from" => cref(t.from), "n" => (known_strength(w, ctx.data, me, t.from) / strength(w.country(me)).max(1e-6) * 100.0).round()})
                .reply(ni_core::calls::accept(true, "reply.yield", "nations.answer", "threat", t.id).worth(&[("security", v), ("prestige", -0.4)]))
                .reply(ni_core::calls::accept(false, "reply.defy", "nations.answer", "threat", t.id).worth(&[("prestige", 0.25), ("security", -v)]))
                .lapses("lapse.threat");
            if matches!(t.action.as_str(), "sanctions" | "end_aid" | "break_relations") { c = c.stake("call.stake.trade", args! {"from" => cref(t.from), "n" => (100.0 * trade_share(w, me, t.from)).round()}); }
            if let Some(g) = ni_people::files::proof::grip(w, ctx.data, t.from, me).filter(|_| t.action == "evidence") { c = c.because("call.why.proof_held", args! {"who" => g.file}); }
            if t.shown > 0.0 { c = c.because("call.why.shown", args! {"from" => cref(t.from)}); }
            if let Some(n) = next.filter(|n| n.odds >= 0.005) { c = c.because("call.why.next", args! {"from" => cref(t.from), "demand" => format!("#demand.{}", n.demand), "n" => (n.odds * 100.0).round()}); }
            c
        } else {
            let v = crate::demands::resolve(w, ctx.data, &field, t);
            Call::new(format!("ours:{}", t.id), "threat", "call.ours", a, t.deadline.plus(-1), t.deadline.max(w.date))
                .from(cref(t.to), leader(w, t.to))
                .stake("call.why.word", args! {"n" => (d.resolve[me.i()] * 100.0).round()})
                .reply(Answer::new("act", "reply.act_on_it", "nations.follow_through", json!({"threat": t.id, "act": true})).worth(&[("security", v)]))
                .reply(Answer::new("back", "reply.back_down", "nations.follow_through", json!({"threat": t.id, "act": false})).worth(&[("security", -v)]))
                .lapses("lapse.ours")
        };
        for (i, (k, _)) in t.why.iter().take(2).enumerate() { let a = args! {"from" => cref(t.from), "what" => format!("#{k}")}; c = if i == 0 { c.now("call.why.stake", a) } else { c.because("call.why.stake", a) }; }
        if matches!(t.action.as_str(), "sanctions" | "war") { let x = if t.to == me { t.from } else { t.to }; for (k, v) in crate::bond::stakes(w, ctx.data, me, x) { c = c.stake(k, args! {"from" => cref(x), "n" => v}); } }
        c = c.see("foreign", json!({"tab": "relations"}));
        c.grave = true;
        c.sole = true;
        out.push(c);
    }
    out
}
