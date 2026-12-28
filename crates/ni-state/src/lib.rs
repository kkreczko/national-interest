pub mod act;
pub mod affairs;
pub mod honest;
pub mod view;

use ni_core::prelude::*;

pub struct StateSystem;
impl System for StateSystem {
    fn id(&self) -> &'static str { "state" }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        for c in w.country_ids() {
            if !w.country(c).alive() { continue; }
            honest::month(w, ctx.data, c);
            affairs::month(w, ctx, c);
        }
    }
    fn territory(&self, w: &mut World, _: &Ctx, change: &Change) { if change.founded { honest::newborn(w.country_mut(change.to)); } }
    fn actions(&self) -> Vec<ActionDef> { act::defs() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, cmd) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { act::candidates(w, ctx, actor) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(w, ctx, v, method, params) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { view::card(w, ctx, ask) }
}
