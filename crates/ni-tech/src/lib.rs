mod act;
mod ai;
pub mod drive;
pub mod overrun;
mod query;
pub mod rules;
pub mod start;
pub mod stat;
pub mod theft;
pub mod venture;
mod territory;

pub use act::agrees_license;
pub use ai::theft_wish;
pub use start::levels;

use ni_core::prelude::*;
use stat::Stat;

pub fn stat(d: &GameData) -> &'static Stat { d.table(|d| Stat::load(d)) }

pub fn ranking(w: &World, st: &Stat) -> Vec<(CountryId, f64)> {
    let rule = &st.r.rank;
    let weight = rule.weight.0;
    let front: Vec<f64> = TECH_FIELDS.iter().map(|k| w.progress.frontier.get(*k).copied().unwrap_or(rule.frontier_none)).collect();
    let sum: f64 = weight.iter().sum();
    let mut v: Vec<(CountryId, f64)> = w.countries.iter().map(|c| {
        let near: f64 = TECH_FIELDS.iter().zip(&front).zip(weight).map(|((k, f), x)| x * (-(f - c.tech.year(k)).max(0.0) / rule.near).exp()).sum::<f64>() / sum;
        let leads = TECH_FIELDS.iter().zip(&front).zip(weight).filter(|((k, f), _)| *f - c.tech.year(k) < rule.lead).map(|x| x.1).sum::<f64>() / sum;
        (c.id, 100.0 * (rule.parts[0] * near + rule.parts[1] * leads + rule.parts[2] * (c.tech.prestige / rule.fame).min(1.0)))
    }).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

pub struct TechSystem;
impl System for TechSystem {
    fn id(&self) -> &'static str { "tech" }
    fn init(&self, w: &mut World, ctx: &Ctx) { start::setup(w, ctx.data); }
    fn opening(&self, w: &mut World, ctx: &Ctx) { drive::advance(w, ctx); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.countries.iter().any(|c| c.tech.level.is_empty()) { start::setup(w, ctx.data); }
        drive::advance(w, ctx);
        act::licences(w, stat(ctx.data));
        venture::month(w, ctx);
        drive::survey(w, ctx.data);
        drive::effects(w, stat(ctx.data));
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, stat(ctx.data), change); }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { stat(d).r.forms.fill(act::actions()) }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, cmd) }
    fn candidates(&self, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> { ai::candidates(w, ctx, me) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> { query::query(w, ctx, v, method, p) }
}
