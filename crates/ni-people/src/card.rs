use crate::{attitude, intel};
use ni_core::prelude::*;

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let s = &c.services;
    let who = || match ask.subject { EntityRef::Person(p) => w.people.get(p.i()), _ => None };
    Some(match ask.concept {
        "opinion" => {
            let p = who()?;
            let all = attitude::reasons(w, ask.viewer, p.id);
            let known: Vec<&attitude::Reason> = all.iter().filter(|r| r.known && r.value.abs() > 5e-4).collect();
            let sum: f64 = known.iter().map(|r| r.value).sum();
            let mut card = Card::of(sum.clamp(-1.0, 1.0)).total("card.sum_of_parts", sum);
            card = card.parts(known.iter().take(8).map(|r| CardPart::new(w.render(ctx.data, ask.lang, &r.key, &r.args), r.value)));
            if known.len() > 8 { card = card.part("#card.others", known[8..].iter().map(|r| r.value).sum(), ""); }
            if all.iter().any(|r| !r.known) { card = card.note("card.hidden_reasons"); }
            card
        }
        "influence" => Card::of(who()?.influence),
        "covert" => Card::of(s.points).fact("#concept.covert_gain", s.points_gain * (0.5 + 0.5 * s.loyalty), "gain", "covert_gain").fact("#card.covert_cap", s.points_gain * 14.0, "points", ""),
        "covert_gain" => {
            let k = 0.5 + 0.5 * s.loyalty;
            Card::of(s.points_gain * k).part("#card.covert_base", 4.0 * k, "").part("#card.covert_foreign", 5.0 * s.foreign * k, "").part("#card.covert_counter", 5.0 * s.counter * k, "").fact("#card.covert_loyalty", s.loyalty, "percent", "").note("card.covert_scaled")
        }
        _ => return None,
    })
}

pub fn estimate(w: &World, viewer: CountryId, subject: CountryId, metric: &str) -> Option<(f64, f64, f64)> { intel::estimate(w, viewer, subject, metric).map(|e| (e.value, e.low, e.high)) }
