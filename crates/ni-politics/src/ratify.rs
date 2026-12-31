use crate::{agenda, government, parliament::{self, Sponsor}, query::Q, rules::rules};
use ni_core::prelude::*;

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let waiting: Vec<(usize, CountryId, Option<u32>)> = w.diplomacy.talks.iter().filter_map(|t| { let side = t.sides.iter().position(|x| *x == c)?; let with = t.sides[1 - side]; t.pending(c, with).then_some((side, with, t.bills[side])) }).collect();
    for (side, with, bill) in waiting {
        let ops = vec![LawOp::Ratify { country: w.country(with).iso3.clone() }];
        let home = EntityRef::Country(c);
        let p = &w.country(c).politics;
        if p.seats_total == 0 { let title = agenda::title(w, ctx.data, &ops); parliament::enact(w, ctx, c, &title, ops, home, vec![], true, 0.0); continue; }
        let Some(id) = bill else {
            let exposures = ctx.exposure(w, c, &ops);
            if !w.country(c).played() && !parliament::forecast(w, ctx.data, c, &ops, Sponsor::GOVERNMENT, &[], &exposures).passes() { continue; }
            let title = agenda::title(w, ctx.data, &ops);
            let id = parliament::introduce(w, ctx.data, c, title.clone(), String::new(), ops, vec![], home, 1.0, false);
            if let Some(t) = w.diplomacy.talks.iter_mut().find(|t| t.between(c, with)) { t.bills[side] = Some(id); }
            if w.country(c).full() { w.emit(Event::new("politics.bill_government", rules(ctx.data).passage.loud_passed[0] * government::weight(w.country(c))).country(c).args(args! {"country" => home, "title" => title})); }
            continue;
        };
        if p.bills.iter().any(|b| b.id == id && b.stage == BillStage::Debate) { continue; }
        let date = w.date;
        let Some(t) = w.diplomacy.talks.iter_mut().find(|t| t.between(c, with)) else { continue };
        t.refused = Some((c, date));
        let (secret, kind) = (t.secret, t.kind);
        let e = Event::new("treaty_refused", rules(ctx.data).passage.loud_lost[0]).country(c).country(with).args(args! {"a" => home, "b" => EntityRef::Country(with), "kind" => format!("#treaty.{}", if kind == TreatyKind::CustomsUnion { "customs_union" } else { "free_trade" })});
        w.emit(if secret { e.secret(vec![c, with]) } else { e });
    }
}

pub fn view(q: &Q) -> Value {
    let (w, me) = (q.w, q.c);
    let hidden = |t: &Talks| t.secret && !t.sides.iter().any(|c| q.eye.sees(*c));
    json!(w.diplomacy.talks.iter().filter(|t| t.sides.contains(&me) && t.refused.is_none() && !hidden(t)).map(|t| {
        let mine = usize::from(t.sides[1] == me);
        let sides = [mine, 1 - mine].map(|i| {
            let (c, with) = (t.sides[i], t.sides[1 - i]);
            let p = &w.country(c).politics;
            let bill = t.bills[i].and_then(|id| p.bills.iter().find(|b| b.id == id && b.stage == BillStage::Debate));
            let mut out = json!({"country": c, "assent": t.assent[i], "seats": p.seats_total, "bill": bill.map(|b| json!({"id": b.id, "vote_on": b.vote_on}))});
            if t.assent[i] || p.seats_total == 0 { return out; }
            let ops = vec![LawOp::Ratify { country: w.country(with).iso3.clone() }];
            let who = bill.map_or(Sponsor::GOVERNMENT, Sponsor::of);
            let f = parliament::forecast(w, q.ctx.data, c, &ops, who, bill.map_or(&[], |b| &b.support), &q.ctx.exposure(w, c, &ops));
            out["forecast"] = Q { w, ctx: q.ctx, c, sees: q.eye.sees(c), knows: q.knows, eye: q.eye, lang: q.lang }.forecast(&f);
            out
        });
        json!({"with": t.sides[1 - mine], "sides": sides})
    }).collect::<Vec<_>>())
}
