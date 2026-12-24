mod act;
pub mod battle;
pub mod book;
pub mod field;
mod front;
mod occupy;
mod raise;
mod staff;
mod supply;
mod upkeep;
mod view;

use book::*;
use ni_core::{prelude::*, rayon::prelude::*};

pub struct MilitarySystem;

fn publish(w: &mut World, b: &Book) {
    let away: Vec<f64> = { let mut v = vec![0.0; w.countries.len()]; for x in &w.climate.disasters { if x.troops > 0.0 { v[x.country.i()] += x.troops * 1000.0; } } v };
    w.countries.par_iter_mut().zip(away).for_each(|(c, a)| upkeep::publish(c, b, a));
}
fn fronts(w: &mut World, b: &Book, instant: bool) {
    front::rebuild(w, b);
    front::measure(w, b);
    staff::assign(w, instant);
    front::measure(w, b);
}

fn setup(w: &mut World, ctx: &Ctx) {
    let b = book(ctx.data);
    for c in w.country_ids().collect::<Vec<_>>() { if !w.country(c).forces.ready { raise::build(w, ctx.data, &b, c); } }
    if w.warfare.occupations.is_empty() { occupy::start(w, ctx.data); }
    for i in 0..w.wars.len() { if w.wars[i].until.is_none() { for (r, share) in w.wars[i].front.clone() { w.warfare.gains.insert(r, Hold { war: i as u32, side: 0, share }); } } }
    fronts(w, &b, true);
    for s in w.warfare.sectors.clone() { for r in s.ends { if s.men[0] > 0.0 && s.men[1] > 0.0 { let known = w.wars[s.war as usize].since; w.warfare.works.insert(r, (0.15 + 0.015 * w.date.months_since(known) as f64).min(0.55)); } } }
    for c in &mut w.countries { for u in &mut c.forces.units { if u.duty == Duty::Front { u.dug = 0.7; } } }
    front::feed(w, &b);
    for c in &mut w.countries { c.forces.ammo_used = 0.0; }
    staff::appoint(w);
    staff::scout(w, &b);
    let calm = std::mem::replace(&mut w.climate.calm, true); staff::plan(w, &b); w.climate.calm = calm;
    for i in 0..w.warfare.occupations.len() { let o = &w.warfare.occupations[i]; let v = occupy::wanted(w, o); w.warfare.occupations[i].wanted = v; }
    publish(w, &b);
}

impl System for MilitarySystem {
    fn id(&self) -> &'static str { "military" }
    fn init(&self, w: &mut World, ctx: &Ctx) { setup(w, ctx); }
    fn week(&self, w: &mut World, ctx: &Ctx) { battle::week(w, &book(ctx.data)); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.countries.iter().any(|c| !c.forces.ready) { setup(w, ctx); }
        let b = book(ctx.data);
        let busy: Vec<bool> = w.country_ids().map(|c| fights(w, c).next().is_some()).collect();
        let year = w.date.year();
        w.countries.par_iter_mut().zip(busy).for_each(|(c, fighting)| upkeep::country(c, ctx.data, &b, &upkeep::Around { fighting, year }));
        staff::march(w);
        staff::landings(w);
        fronts(w, &b, false);
        staff::appoint(w);
        front::feed(w, &b);
        front::measure(w, &b);
        staff::scout(w, &b);
        staff::plan(w, &b);
        staff::act(w, ctx, &b);
        front::grind(w);
        staff::dig(w);
        for i in 0..w.wars.len() { if w.wars[i].until.is_none() { front::deep(w, ctx, i); front::score(w, &b, i); } }
        occupy::month(w, ctx);
        front::mend(w, ctx.data.policy("spend_infrastructure").i());
        publish(w, &b);
    }
    fn actions(&self) -> Vec<ActionDef> { act::list() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, &book(ctx.data), cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, &book(ctx.data), cmd) }
    fn on_command(&self, w: &mut World, _: &Ctx, _: &Command) { for c in &mut w.countries { upkeep::absorb(c); } }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { act::candidates(w, ctx, actor) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(w, ctx, &book(ctx.data), v, method, params) }
}
