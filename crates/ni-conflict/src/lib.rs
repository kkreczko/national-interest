#![allow(clippy::too_many_arguments, clippy::type_complexity)]
pub mod abroad;
mod act;
mod calls;
pub mod book;
pub mod border;
pub mod ends;
pub mod facts;
pub mod fight;
pub mod god;
mod mind;
pub mod onset;
pub mod rules;
mod start;
mod territory;
mod view;
pub use view::seen;

use ni_core::prelude::*;

pub struct ConflictSystem;
impl System for ConflictSystem {
    fn id(&self) -> &'static str { "conflict" }
    fn init(&self, w: &mut World, ctx: &Ctx) { start::setup(w, ctx); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if !w.conflict.ready { start::setup(w, ctx); }
        let rule = rules::rules(ctx.data);
        let near = facts::neighbours(w);
        facts::remember(rule, w, &near);
        let f = facts::learn(w, ctx.data, &near);
        onset::ferment(w, ctx, &f);
        fight::month(w, ctx, &f);
        fight::heirs(w, ctx);
        abroad::month(w, ctx, &f);
        ends::month(w, ctx, &f);
        ends::embers(w, ctx, &f);
        border::month(w, ctx, &near);
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { if w.conflict.ready { territory::change(w, ctx, change); } }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { rules::rules(d).forms.fill(act::defs()) }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, cmd) }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { calls::calls(w, ctx, actor) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { mind::candidates(w, ctx, actor) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(w, ctx, v, method, params) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { view::card(w, ctx, ask) }
}
