pub mod book;
mod desk;
pub mod play;
pub mod spark;
use ni_core::prelude::*;

pub struct CrisisSystem;
impl System for CrisisSystem {
    fn id(&self) -> &'static str { "crisis" }
    fn init(&self, _: &mut World, ctx: &Ctx) { book::all(ctx.data); }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        if w.week != 0 { return; }
        for c in w.country_ids() { if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.auto = true; play::settle(w, ctx, c); } }
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        crate::succession::vacancies(w, ctx);
        let mut found: Vec<(CountryId, &'static book::Script, play::Spark)> = vec![];
        {
            let s = spark::Scene::new(w);
            for co in &w.countries {
                let b = &co.politics.crisis;
                if b.open.is_some() || !co.alive() { continue; }
                let calm = b.past.last().is_none_or(|p| w.date.months_since(p.date) >= 8);
                for k in spark::ORDER {
                    let grave = matches!(k, "coup" | "assassination" | "nuclear" | "ultimatum");
                    if !grave && (!calm || b.rest.get(k).is_some_and(|d| *d > w.date)) || matches!(k, "nuclear" | "ultimatum") && b.rest.get(k).is_some_and(|d| *d > w.date) { continue; }
                    let Some(x) = book::get(ctx.data, k) else { continue };
                    if let Some(s) = spark::check(w, ctx, &s, co.id, k) { found.push((co.id, x, s)); break; }
                }
            }
        }
        for (c, x, s) in found { w.country_mut(c).politics.crisis.coup = false; play::begin(w, ctx, c, x, s); }
    }
    fn on_command(&self, w: &mut World, _: &Ctx, cmd: &Command) {
        if cmd.action != "people.talk" { return; }
        let Ok(x) = cmd.person(w, "person") else { return };
        let warm = cmd.opt_num("attitude", 0.0).clamp(-0.15, 0.15);
        let Some(o) = &mut w.country_mut(cmd.actor).politics.crisis.open else { return };
        let Some(role) = o.cast.iter().find(|r| *r.1 == x).map(|r| r.0.clone()) else { return };
        let tag = format!("free.{}.{role}", o.phase);
        if o.used.contains(&tag) { return; }
        o.used.push(tag);
        for (k, v) in [("trust", 0.6 * warm), ("tension", -0.4 * warm), ("intel", 0.02)] { if let Some(g) = o.gauges.get_mut(k) { *g = (*g + v).clamp(0.0, 1.0); } }
    }
    fn calls(&self, w: &World, _: &Ctx, actor: CountryId) -> Vec<Call> { desk::calls(w, actor) }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { desk::defs() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { desk::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { desk::apply(w, ctx, cmd) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, _: &Value) -> Option<Result<Value, String>> { desk::query(w, ctx, viewer, method) }
}
pub fn hand_over(w: &mut World, ctx: &Ctx, c: CountryId) -> bool {
    let co = w.country_mut(c);
    let played = co.played();
    let b = &mut co.politics.crisis;
    if played && ctx.systems.iter().any(|s| s.id() == "crisis") && !b.coup { b.coup = true; return true; }
    b.coup = false;
    false
}
