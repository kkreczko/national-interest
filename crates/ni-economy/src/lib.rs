pub mod act;
pub mod bank;
pub mod fiscal;
pub mod housing;
pub mod calib;
mod card;
pub mod effects;
pub mod expo;
pub mod firms;
pub mod frontier;
pub mod init;
pub mod laws;
pub mod money;
pub mod month;
pub mod net;
pub mod shadow;
pub mod stat;
pub mod state;
pub mod territory;
pub mod trade;
pub mod view;
pub mod week;

use ni_core::prelude::*;
use stat::Stat;

pub struct Economy;

impl System for Economy {
    fn id(&self) -> &'static str { "economy" }
    fn init(&self, w: &mut World, ctx: &Ctx) { init::init(w, ctx); }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        let st = Stat::new(ctx.data);
        month::weeks(&st, w, ctx, false);
        #[cfg(debug_assertions)]
        for c in &w.countries { if let Err(e) = week::check_goods(&st, c) { panic!("{e}"); } }
    }
    fn month(&self, w: &mut World, ctx: &Ctx) { month::month(&Stat::new(ctx.data), w, ctx); }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(&Stat::new(ctx.data), w, ctx, change); }
    fn actions(&self) -> Vec<ActionDef> { act::defs() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(&Stat::new(ctx.data), ctx.data, w, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(&Stat::new(ctx.data), w, ctx, cmd) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { expo::exposure(&Stat::new(ctx.data), w, ctx, actor, ops) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { act::candidates(&Stat::new(ctx.data), w, ctx, actor) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { card::card(&Stat::new(ctx.data), w, ctx, ask) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(&Stat::new(ctx.data), w, ctx, viewer, method, params) }
}
