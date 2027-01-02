use crate::{orgs::fund, power::*};
use ni_core::{card::*, prelude::*};

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let me = ask.country;
    let c = w.country(me);
    let other = || ask.item.parse::<u16>().ok().map(CountryId).filter(|o| o.i() < w.countries.len());
    let haul = || w.late().borders.haul.get(me.i()).copied().unwrap_or_default();
    let year = WEEKS_PER_YEAR * c.econ.m.fx;
    Some(match ask.concept {
        "relation_with" => {
            let o = other()?;
            let mut card = Card::of(w.diplomacy.score(me, o)).fact("#card.lasting_relation", w.diplomacy.rel(me, o).base, "points", "").fact("#concept.trade_share", trade_share(w, me, o), "percent", &format!("trade_share/{}", o.0)).fact("#concept.income_from", ni_economy::held::earned(w, me, o) * c.econ.m.fx, "money", &format!("income_from/{}", o.0)).fact("#concept.need_of", ni_economy::needs::loss(w, me, o), "percent", &format!("need_of/{}", o.0));
            if ask.sees { card = card.fact("#card.trust_in", w.diplomacy.trust(me, o), "percent0", "").fact("#concept.threat_from", w.diplomacy.threat(me, o), "percent0", &format!("threat_from/{}", o.0)); }
            card
        }
        "trade_share" => { let o = other()?; Card::of(trade_share(w, me, o)).fact("#concept.relation_with", w.diplomacy.score(me, o), "points", &format!("relation_with/{}", o.0)) }
        "need_of" => {
            let o = other()?;
            let mut card = Card::of(ni_economy::needs::loss(w, me, o));
            for n in ni_economy::needs::of(w, me, o).filter(|n| n.loss as f64 >= ni_economy::needs::rules(ctx.data).shown || n.gap > 0.0) {
                let g = &ctx.data.goods[n.good.i()].id;
                card = card.fact(&format!("#card.need_share.{g}"), n.share as f64, "percent0", &format!("good.import_share/{g}")).fact(&format!("#card.need_gap.{g}"), n.gap as f64, "percent0", "");
                if n.weeks > 0.0 { card = card.fact("#card.need_weeks", n.weeks as f64, "weeks", &format!("good.stock/{g}")); }
            }
            card.fact("#card.need_back", ni_economy::needs::loss(w, o, me), "percent", "")
        }
        "income_from" => {
            let o = other()?;
            let usd = |v: f64| v * c.econ.m.fx;
            Card::of(usd(ni_economy::held::earned(w, me, o))).fact("#card.income_to_them", usd(ni_economy::held::earned(w, o, me)), "money", "").fact("#card.held_there", usd(ni_economy::held::total(w, o, me)), "money", "").fact("#card.held_here", usd(ni_economy::held::total(w, me, o)), "money", "").fact("#concept.trade_share", trade_share(w, me, o), "percent", &format!("trade_share/{}", o.0))
        }
        "transit_value" => { let h = haul(); Card::of(h.value * year).fact("#concept.transit_usual", h.norm * year, "money", "transit_usual").fact("#concept.transit_weight", h.kt, "number", "transit_weight") }
        "transit_usual" => Card::of(haul().norm * year),
        "transit_weight" => Card::of(haul().kt),
        "transit_fee_month" => Card::of(haul().fees * c.econ.m.fx),
        "transit_fee_year" => Card::of(haul().fees_y * c.econ.m.fx),
        "land_reliance" => {
            let o = other()?;
            let (mut all, mut across) = (0.0, 0.0);
            for r in w.trade.routes.iter().filter(|r| r.load > 0.0 && (r.from == me || r.to == me)) { all += r.value; if w.hosts(r).contains(&o) { across += r.value; } }
            Card::of(across / all.max(1e-9)).fact("#concept.relation_with", w.diplomacy.score(me, o), "points", &format!("relation_with/{}", o.0))
        }
        "fund_need" => { let mut card = Card::of(fund::need(c).min(1.0)); for (k, x) in fund::trouble(c) { card = card.fact(&format!("#{k}"), x, "percent0", "fund_reason"); } card }
        "fund_quota" => Card::of(w.orgs.quota.get(me.i()).copied().unwrap_or(0.0)),
        "atom_doubt" => Card::of(w.orgs.safeguards.get(other()?.i())?.doubt),
        "isolation_of" => { let o = other()?; Card::of(w.orgs.isolated(o)).fact("#card.vetoes_cast", w.orgs.vetoes.get(o.i()).copied().unwrap_or(0) as f64, "number", "") }
        _ => return None,
    })
}
