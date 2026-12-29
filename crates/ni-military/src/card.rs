use ni_core::{card::*, prelude::*};

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let (m, f) = (&c.military, &c.forces);
    let size = (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1);
    let quality = |k: &str| Some(match k { "training" => m.training, "morale" => m.morale, "readiness" => m.readiness, "supplies" => m.supplies, "projection" => m.projection, "nuke_reliability" => m.nuke_reliability, "nuke_program" => m.nuke_program, _ => return None }.clamp(0.0, 1.0));
    let people = |k: &str| Some(match k { "reservists" => f.reservists, "called" => w.late().country(ask.country).forces.called, "school" => f.school.iter().sum(), "pool" => f.pool, "wounded" => f.wounded, "dead" => f.dead, _ => return None } / 1000.0);
    Some(match ask.concept {
        "army_strength" => {
            let mut card = Card::of(m.strength()).fact("#concept.soldiers", m.personnel / 1000.0, "people", "soldiers");
            for k in ["training", "morale", "readiness", "supplies"] { card = card.fact(&format!("#force.{k}"), quality(k)?, "percent0", &format!("force.{k}")); }
            card
        }
        "soldiers" => {
            let mut card = Card::of(m.personnel / 1000.0);
            for k in ["reservists", "called", "school", "pool", "wounded", "dead"] { card = card.fact(&format!("#manpower.{k}"), people(k)?, "people", &format!("manpower.{k}")); }
            card
        }
        "formations" => Card::of(f.units.len() as f64),
        "warheads" => Card::of(m.nukes as f64).fact("#force.nuke_reliability", m.nuke_reliability, "percent0", "force.nuke_reliability"),
        "force.*" => Card::of(quality(ask.item)?),
        "manpower.*" => Card::of(people(ask.item)?),
        "army_extra_cost" => Card::of(f.extra_cost),
        "ammunition" => Card::of(f.ammo / size).fact("#concept.ammunition_made", w.late().country(ask.country).forces.ammo_made / size, "percent", "ammunition_made"),
        "ammunition_made" => Card::of(w.late().country(ask.country).forces.ammo_made / size),
        "army_fuel" => Card::of(f.fuel),
        "soldier_pay" => Card::of(crate::upkeep::salary(c)).fact("#card.army_paid", m.personnel * crate::need::active(c, crate::book::book(ctx.data)) / 1000.0, "people", "").fact("#card.army_guards", m.personnel * (1.0 - crate::need::active(c, crate::book::book(ctx.data))) / 1000.0, "people", "").fact("#force.morale", m.morale, "percent0", "force.morale"),
        _ => return None,
    })
}
