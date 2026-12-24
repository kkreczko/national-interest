use crate::{borders, diplomacy, war};
use ni_core::prelude::*;

pub fn relate(w: &mut World, a: CountryId, b: CountryId, score: f64) {
    let gap = score - w.diplomacy.score(a, b);
    diplomacy::shift(w, a, b, gap, 1.0);
    let r = w.diplomacy.rel_mut(a, b);
    r.base = score.clamp(-100.0, 100.0);
}
pub fn pact(w: &mut World, a: CountryId, b: CountryId, kind: TreatyKind, on: bool) {
    if on { diplomacy::sign(w, a, b, kind, false, None); }
    else { w.diplomacy.treaties.retain(|t| !(t.kind == kind && t.members.len() == 2 && t.members.contains(&a) && t.members.contains(&b))); diplomacy::shift(w, a, b, -12.0, 0.6); }
}
pub fn end(w: &mut World, i: usize, terms: &str, winner: CountryId) { war::settle(w, i, terms, winner, 0.0); }
pub fn shut(w: &mut World, ctx: &Ctx, by: CountryId, on: CountryId, matter: Lane, level: Bar, months: i32) -> Result<(), String> {
    let mut o = BorderOrder::new(by, Some(on), matter, level, w.date, "decision");
    if months > 0 { o.until = Some(w.date.plus(months)); }
    borders::check(w, &o)?;
    borders::impose(w, ctx, o, "decision");
    Ok(())
}
