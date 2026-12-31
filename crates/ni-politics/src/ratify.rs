use crate::{agenda, government, parliament::{self, Sponsor}, rules::rules};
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
