mod act;
mod ai;
pub mod drive;
mod query;
pub mod start;
pub mod stat;
pub mod theft;
pub mod venture;
mod territory;

pub use start::levels;
pub use theft::{Theft, receive, steal};

use ni_core::prelude::*;
use stat::Stat;
use std::sync::OnceLock;

static STAT: OnceLock<Stat> = OnceLock::new();
pub fn stat(d: &GameData) -> &'static Stat { STAT.get_or_init(|| Stat::load(d)) }

const WEIGHT: [f64; stat::N] = [1.0, 1.0, 1.1, 1.4, 1.5, 1.2, 0.6, 0.8, 1.0, 0.6, 0.8, 0.6, 0.7, 0.6, 0.8, 0.8];
pub fn ranking(w: &World) -> Vec<(CountryId, f64)> {
    let front: Vec<f64> = TECH_FIELDS.iter().map(|k| w.progress.frontier.get(*k).copied().unwrap_or(2000.0)).collect();
    let sum: f64 = WEIGHT.iter().sum();
    let mut v: Vec<(CountryId, f64)> = w.countries.iter().map(|c| {
        let near: f64 = TECH_FIELDS.iter().zip(&front).zip(WEIGHT).map(|((k, f), x)| x * (-(f - c.tech.year(k)).max(0.0) / 12.0).exp()).sum::<f64>() / sum;
        let leads = TECH_FIELDS.iter().zip(&front).zip(WEIGHT).filter(|((k, f), _)| *f - c.tech.year(k) < 0.5).map(|x| x.1).sum::<f64>() / sum;
        (c.id, 100.0 * (0.78 * near + 0.14 * leads + 0.08 * (c.tech.prestige / 6.0).min(1.0)))
    }).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

pub struct TechSystem;
impl System for TechSystem {
    fn id(&self) -> &'static str { "tech" }
    fn init(&self, w: &mut World, ctx: &Ctx) { start::setup(w, ctx.data); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.countries.iter().any(|c| c.tech.level.is_empty()) { start::setup(w, ctx.data); }
        drive::advance(w, ctx);
        act::licences(w);
        venture::month(w, ctx);
        drive::survey(w);
        drive::effects(w, stat(ctx.data));
    }
    fn territory(&self, w: &mut World, _: &Ctx, change: &Change) { territory::change(w, change); }
    fn actions(&self) -> Vec<ActionDef> { act::actions() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, cmd) }
    fn candidates(&self, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> { ai::candidates(w, ctx, me) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> { query::query(w, ctx, v, method, p) }
}
