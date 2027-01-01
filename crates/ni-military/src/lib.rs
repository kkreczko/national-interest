mod act;
pub mod air;
pub mod arsenal;
pub mod battle;
pub mod book;
mod card;
pub mod field;
pub mod front;
pub mod kit;
pub mod need;
pub mod nuclear;
mod occupy;
mod orders;
mod panel;
pub mod raise;
pub mod sea;
pub mod staff;
pub mod strategic;
mod supply;
mod territory;
mod upkeep;
mod view;
pub mod wear;

use book::*;
use ni_core::{prelude::*, rayon::prelude::*};

pub struct MilitarySystem;

fn publish(w: &mut World, b: &Book) {
    let away: Vec<f64> = { let mut v = vec![0.0; w.countries.len()]; for x in &w.climate.disasters { if x.troops > 0.0 { v[x.country.i()] += x.troops * 1000.0; } } v };
    let bases: Vec<f64> = { let mut v = vec![0.0; w.countries.len()]; for t in w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::BasingRights) { for m in &t.members { v[m.i()] += 1.0; } } v };
    w.countries.par_iter_mut().zip(away).zip(bases).for_each(|((c, a), n)| {
        upkeep::publish(c, b, a);
        if c.forces.armed { let now = arsenal::projection(c, n); c.military.projection = if c.forces.lift < 0.0 { now } else { c.military.projection + (now - c.military.projection) * 0.35 }; c.forces.lift = arsenal::lift(b, c); }
    });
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
    for c in w.country_ids().collect::<Vec<_>>() { if !w.country(c).forces.armed { arsenal::build(w, ctx.data, &b, c); w.country_mut(c).forces.lift = -1.0; } }
    if w.warfare.occupations.is_empty() { occupy::start(w, ctx.data); }
    for i in 0..w.wars.len() { if w.wars[i].until.is_none() { for (r, share) in w.wars[i].front.clone() { w.warfare.gains.insert(r, Hold { war: i as u32, side: 0, share }); } } }
    fronts(w, &b, true);
    for s in w.warfare.sectors.clone() { for r in s.ends { if s.men[0] > 0.0 && s.men[1] > 0.0 { let known = w.wars[s.war as usize].since; w.warfare.works.insert(r, (0.15 + 0.015 * w.date.months_since(known) as f64).min(0.55)); } } }
    for c in &mut w.countries { for u in &mut c.forces.units { if u.duty == Duty::Front { u.dug = 0.7; } } }
    if w.warfare.gates.is_empty() { let since = w.date; for s in b.kit.straits.iter().filter(|s| s.shut) { w.warfare.gates.push(Gate { id: s.id.clone(), by: s.keys[0], mode: Passage::Warships, since, ..Default::default() }); } }
    air::station(w, &b);
    for _ in 0..4 { for i in 0..w.wars.len() { if w.wars[i].until.is_none() { air::fly(w, &b, i, true); } } }
    sea::month(w, &b, true);
    if w.wars.iter().any(|x| x.until.is_none() && w.date.months_since(x.since) > 0) { w.warfare.known = w.warfare.cuts.clone(); }
    front::feed(w, &b);
    for c in &mut w.countries { c.forces.ammo_used = 0.0; }
    staff::appoint(w);
    staff::scout(w, &b);
    let calm = std::mem::replace(&mut w.climate.calm, true); staff::plan(w, &b); w.climate.calm = calm;
    for i in 0..w.warfare.occupations.len() { let o = &w.warfare.occupations[i]; let v = occupy::wanted(w, o); w.warfare.occupations[i].wanted = v; }
    publish(w, &b);
    need::month(w, ctx.data, &b);
}

impl System for MilitarySystem {
    fn id(&self) -> &'static str { "military" }
    fn init(&self, w: &mut World, ctx: &Ctx) {
        setup(w, ctx);
        wear::past(w, ctx.data, &book(ctx.data));
        ni_economy::arms::running(&ni_economy::stat::Stat::new(ctx.data), ctx.data, w);
        need::month(w, ctx.data, &book(ctx.data));
    }
    fn opening(&self, w: &mut World, ctx: &Ctx) {
        let b = book(ctx.data);
        let busy: Vec<bool> = w.slots().map(|c| fights(w, c).next().is_some()).collect();
        let (year, date) = (w.date.year(), w.date);
        w.countries.par_iter_mut().zip(busy).for_each(|(c, fighting)| { let a = upkeep::Around { fighting, year, date }; upkeep::country(c, ctx.data, &b, &a); arsenal::month(c, ctx.data, &b, &a); });
        nuclear::ladders(w, ctx, &b);
    }
    fn week(&self, w: &mut World, ctx: &Ctx) { battle::week(w, &book(ctx.data)); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.countries.iter().any(|c| !c.forces.ready) { setup(w, ctx); }
        let b = book(ctx.data);
        let busy: Vec<bool> = w.slots().map(|c| fights(w, c).next().is_some()).collect();
        let (year, date) = (w.date.year(), w.date);
        need::month(w, ctx.data, &b);
        w.countries.par_iter_mut().zip(busy).for_each(|(c, fighting)| { let a = upkeep::Around { fighting, year, date }; upkeep::country(c, ctx.data, &b, &a); arsenal::month(c, ctx.data, &b, &a); });
        let today = w.date;
        for c in &mut w.countries { arsenal::yard(c, today); }
        nuclear::upkeep(w, ctx.data);
        air::station(w, &b);
        staff::march(w);
        staff::landings(w, ctx, &b);
        fronts(w, &b, false);
        staff::appoint(w);
        for i in 0..w.wars.len() { if w.wars[i].until.is_none() { air::fly(w, &b, i, false); } }
        air::defy(w, &b);
        sea::month(w, &b, false);
        front::feed(w, &b);
        front::measure(w, &b);
        staff::scout(w, &b);
        staff::plan(w, &b);
        staff::plead(w, &b);
        staff::act(w, ctx, &b);
        front::grind(w, b.home);
        strategic::month(w, &b);
        nuclear::dampen(w);
        nuclear::ladders(w, ctx, &b);
        nuclear::alarms(w, ctx, &b);
        staff::dig(w);
        let spend = ctx.data.policy("spend_military").i();
        for i in 0..w.wars.len() { if w.wars[i].until.is_none() { front::score(w, &b, i, spend); } }
        front::settle(w, spend, b.home.rest);
        occupy::month(w, ctx);
        front::mend(w, ctx.data.policy("spend_infrastructure").i());
        nuclear::aftermath(w);
        publish(w, &b);
    }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { [act::list(), orders::list()].concat() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { if orders::owns(&cmd.action) { orders::preview(w, ctx, &book(ctx.data), cmd) } else { act::preview(w, ctx, &book(ctx.data), cmd) } }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { if orders::owns(&cmd.action) { orders::apply(w, ctx, &book(ctx.data), cmd) } else { act::apply(w, ctx, &book(ctx.data), cmd) } }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); }
    fn on_command(&self, w: &mut World, _: &Ctx, _: &Command) { for c in &mut w.countries { upkeep::absorb(c); } }
    fn calls(&self, w: &World, _: &Ctx, actor: CountryId) -> Vec<Call> { view::calls(w, actor) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { let mut v = act::candidates(w, ctx, actor); v.extend(orders::candidates(w, ctx, &book(ctx.data), actor)); v }
    fn card(&self, w: &World, ctx: &Ctx, ask: &ni_core::card::CardAsk) -> Option<ni_core::card::Card> { card::card(w, ctx, ask) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { let b = book(ctx.data); view::query(w, ctx, &b, v, method, params).or_else(|| panel::query(w, ctx, &b, v, method, params)) }
}
