use crate::power::*;
use ni_conflict::god::{self, Help, OUTCOMES};
use ni_core::prelude::*;

const BANDS: [&str; 4] = ["insurgency", "separatist", "jihadist", "cartel"];

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("movement", WAR, Regions, vec![pick("band", &BANDS), num("men", 100.0, 500_000.0, "people", 5000.0), maybe("backer", Kind::State)], |w, a| { let n = by_state(w, &a.aim.regions).len(); if a.state(w, "backer").is_some_and(|b| a.aim.regions.iter().any(|r| w.owner(*r) == b)) { return Err("a state cannot be its own outside supporter".into()); } Ok(guess(&[("states", n as f64)])) }, raise),
        power("civil_war", WAR, States, vec![share("share", 0.05, 0.9, 0.35)], |_, a| Ok(guess(&[("states", a.aim.states.len() as f64)])), |w, a| { let k = a.n("share"); for c in a.aim.states.clone() { god::civil_war(w, a.ctx, c, k, a.cause)?; } Ok(()) }),
        power("rebel_help", WAR, States, vec![ask("by", Kind::State), pick("side", &["rebels", "state", "nobody"]), num("money", 0.0, 5000.0, "musd", 200.0), num("arms", 0.0, 5000.0, "musd", 100.0), num("men", 0.0, 200_000.0, "people", 0.0)], rebels, help),
        power("rebel_end", WAR, States, vec![pick("outcome", &OUTCOMES)], rebels, |w, a| { let how = a.s("outcome").to_string(); let mut n = 0; for c in a.aim.states.clone() { n += god::pacify(w, a.ctx, c, &how, a.cause); } a.note("movements", n); if n == 0 { Err("there is no rebellion in these states".into()) } else { Ok(()) } }),
    ]
}
fn active(w: &World, c: CountryId) -> Vec<u32> { w.conflict.movements.iter().filter(|m| m.home == c && m.phase.armed() && m.band.rebel()).map(|m| m.id).collect() }
fn rebels(w: &World, a: &Cast) -> Result<Guess, String> {
    let n: usize = a.aim.states.iter().map(|c| active(w, *c).len()).sum();
    if n == 0 { Err("there is no rebellion in these states".into()) } else { Ok(guess(&[("movements", n as f64)])) }
}
fn raise(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let band = match a.s("band") { "separatist" => Band::Separatist, "jihadist" => Band::Jihadist, "cartel" => Band::Cartel, _ => Band::Insurgency };
    let (men, backer) = (a.n("men"), a.state(w, "backer"));
    for list in by_state(w, &a.aim.regions).into_values() { god::raise(w, a.ctx, band, &list, men, backer, a.cause)?; }
    Ok(())
}
fn help(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let by = a.state(w, "by").ok_or("name the states")?;
    let (side, money, arms, men) = (a.s("side").to_string(), a.n("money"), a.n("arms"), a.n("men"));
    for c in a.aim.states.clone() {
        for id in active(w, c) {
            let h = match side.as_str() { "rebels" => Help::Rebels { money, arms, training: true, haven: false }, "state" => Help::State { men }, _ => Help::Nothing };
            god::support(w, a.ctx, id, by, h, a.cause)?;
        }
    }
    Ok(())
}
