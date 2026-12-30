pub mod act;
pub mod belief;
pub mod card;
pub mod corporate;
pub mod exchange;
pub mod funds;
pub mod month;
pub mod rules;
pub mod setup;
pub mod view;

use ni_core::prelude::*;
use ni_economy::stat::Stat;

pub struct MarketSystem;

impl System for MarketSystem {
    fn id(&self) -> &'static str { "market" }
    fn init(&self, w: &mut World, ctx: &Ctx) { setup::all(&Stat::new(ctx.data), w, ctx); }
    fn opening(&self, w: &mut World, ctx: &Ctx) { month::opening(rules::rules(ctx.data), &Stat::new(ctx.data), w); }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        setup::all(&Stat::new(ctx.data), w, ctx);
        exchange::week(w, ctx);
    }
    fn month(&self, w: &mut World, ctx: &Ctx) { month::month(&Stat::new(ctx.data), w, ctx); }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { rules::rules(d).forms.fill(act::defs()) }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(&Stat::new(ctx.data), ctx.data, w, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(&Stat::new(ctx.data), w, ctx, cmd) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { act::candidates(&Stat::new(ctx.data), ctx.data, w, actor) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(&Stat::new(ctx.data), w, ctx, viewer, method, params) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &ni_core::card::CardAsk) -> Option<ni_core::card::Card> { card::card(&Stat::new(ctx.data), w, ctx, ask) }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { setup::moved(w, ctx, change); }
}
