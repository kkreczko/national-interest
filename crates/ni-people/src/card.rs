use crate::rules::{Rules, rules};
use crate::{attitude, intel};
use ni_core::prelude::*;

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let rs = rules(ctx.data);
    let rule = &rs.card;
    let c = w.country(ask.country);
    let s = &c.services;
    let who = || match ask.subject { EntityRef::Person(p) => w.people.get(p.i()), _ => None };
    Some(match ask.concept {
        "opinion" => {
            let p = who()?;
            let all = attitude::reasons(w, ask.viewer, p.id, rs);
            let known: Vec<&attitude::Reason> = all.iter().filter(|r| r.known && r.value.abs() > rule.least).collect();
            let sum: f64 = known.iter().map(|r| r.value).sum();
            let mut card = Card::of(sum.clamp(-1.0, 1.0)).total("card.sum_of_parts", sum);
            card = card.parts(known.iter().take(rule.parts).map(|r| CardPart::new(w.render(ctx.data, ask.lang, &r.key, &r.args), r.value)));
            if known.len() > rule.parts { card = card.part("#card.others", known[rule.parts..].iter().map(|r| r.value).sum(), ""); }
            if all.iter().any(|r| !r.known) { card = card.note("card.hidden_reasons"); }
            card
        }
        "influence" => Card::of(who()?.influence),
        k if k.starts_with("skill.") => {
            let p = who()?;
            let s = Skill::parse(k.strip_prefix("skill.")?)?;
            let mut card = Card::of(w.shown_skill(ask.viewer, p.id, s)).fact("#card.skill_error", w.error_of(ask.viewer, p.id), "percent0", "");
            if let Some(b) = &p.skills {
                card = card.told("#card.school", format!("#school.{}", b.school()), "").told("#card.subject", format!("#subject.{}", b.subject()), "");
                for (o, m) in b.posts.iter().filter(|x| { let (a, b) = Skill::of(x.0); a == s || b == s }) { card = card.fact(&format!("#office.{}", o.id()), *m as f64, "months", &format!("office.{}", o.id())); }
            }
            card.note("card.skill_note")
        }
        "covert" => Card::of(s.points).fact("#concept.covert_gain", s.points_gain * (rs.intel.points_loyal[0] + rs.intel.points_loyal[1] * s.loyalty), "gain", "covert_gain").fact("#card.covert_cap", s.points_gain * rs.intel.points_months, "points", ""),
        "covert_gain" => {
            let k = rs.intel.points_loyal[0] + rs.intel.points_loyal[1] * s.loyalty;
            Card::of(s.points_gain * k).part("#card.covert_base", rs.intel.points[0] * k, "").part("#card.covert_foreign", rs.intel.points[1] * s.foreign * k, "").part("#card.covert_counter", rs.intel.points[1] * s.counter * k, "").part("#card.covert_teams", crate::crew::gain(w, ctx.data, ask.country) * k, "").fact("#card.covert_loyalty", s.loyalty, "percent", "").note("card.covert_scaled")
        }
        _ => return None,
    })
}

pub fn estimate(w: &World, viewer: CountryId, subject: CountryId, metric: &str, rs: &'static Rules) -> Option<(f64, f64, f64)> { intel::estimate(w, viewer, subject, metric, rs).map(|e| (e.value, e.low, e.high)) }
