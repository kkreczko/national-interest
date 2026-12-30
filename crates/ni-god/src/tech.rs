use crate::{power::*, rules::rules};
use ni_core::prelude::*;
use ni_tech::{drive, theft, venture};

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let field = || Kind::Choice(TECH_FIELDS.iter().map(|f| f.to_string()).collect());
    vec![
        power("tech_give", TECH, States, vec![ask("tech", Kind::Tech)], |w, a| left(w, a, false), give),
        power("tech_take", TECH, States, vec![ask("tech", Kind::Tech)], |w, a| left(w, a, true), take),
        power("tech_year", TECH, States, vec![maybe("field", field()), num("years", -60.0, 60.0, "years", 10.0)], plain, year),
        power("tech_leak", TECH, States, vec![ask("from", Kind::State), ask("field", field())], ahead, leak),
    ]
}
fn left(w: &World, a: &Cast, has: bool) -> Result<Guess, String> {
    let n = a.aim.states.iter().filter(|c| w.country(**c).tech.has(a.s("tech")) == has).count();
    if n == 0 { return Err(if has { "none of these states has this technology" } else { "these states already have this technology" }.into()); }
    Ok(guess(&[("states", n as f64)]))
}
fn refresh(w: &mut World, d: &GameData) { drive::survey(w, d); drive::effects(w, ni_tech::stat(d)); }
fn give(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let id = a.s("tech").to_string();
    for c in a.aim.states.clone() { if !w.country(c).tech.has(&id) { let cause = natural(w, "gift", args! {"country" => EntityRef::Country(c)}); venture::grant(w, a.ctx.data, c, &id, cause); } }
    refresh(w, a.ctx.data);
    Ok(())
}
fn take(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let id = a.s("tech").to_string();
    for c in a.aim.states.clone() { let t = &mut w.country_mut(c).tech; t.done.remove(&id); t.built.remove(&id); }
    refresh(w, a.ctx.data);
    Ok(())
}
fn year(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (only, n) = (a.s("field").to_string(), a.n("years"));
    for c in a.aim.states.clone() { for f in TECH_FIELDS.iter().filter(|f| only.is_empty() || **f == only) { if let Some(x) = w.country_mut(c).tech.level.get_mut(*f) { *x = (*x + n).clamp(rule.tech.years[0], rule.tech.years[1]); } } }
    refresh(w, a.ctx.data);
    Ok(())
}
fn ahead(w: &World, a: &Cast) -> Result<Guess, String> {
    let from = a.state(w, "from").ok_or("name the states")?;
    let f = a.s("field");
    let n = a.aim.states.iter().filter(|c| **c != from && w.country(from).tech.year(f) > w.country(**c).tech.year(f)).count();
    if n == 0 { return Err("that state knows no more in this field".into()); }
    Ok(guess(&[("states", n as f64)]))
}
fn leak(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let Some(from) = a.state(w, "from") else { return Ok(()) };
    for c in a.aim.states.clone() { let t = theft::steal(w, a.ctx.data, c, from, a.s("field")); theft::receive(w, a.ctx.data, c, &t); }
    refresh(w, a.ctx.data);
    Ok(())
}
