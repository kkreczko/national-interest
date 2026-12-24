mod actions;
mod brain;
mod diplomacy;
pub mod orgs;
pub mod pacts;
mod power;
pub mod territory;
mod view;
pub mod war;

pub use brain::Strategist;
pub use diplomacy::{belief, harm, willing};
pub use power::{known_strength, nuke_belief, strength};
pub use view::briefing;
pub use war::peace_value;
use ni_core::prelude::*;

pub struct NationsSystem;
impl System for NationsSystem {
    fn id(&self) -> &'static str { "nations" }
    fn init(&self, w: &mut World, ctx: &Ctx) { power::init(w, ctx); orgs::init(w, ctx); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        war::month(w, ctx);
        diplomacy::month(w, ctx);
        orgs::month(w, ctx);
        territory::month(w, ctx);
        brain::month(w, ctx);
    }
    fn actions(&self) -> Vec<ActionDef> { let mut v = actions::list(); v.extend(pacts::defs()); v.extend(orgs::defs()); v.extend(territory::acts::defs()); v }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { if pacts::owns(&cmd.action) { pacts::preview(w, ctx, cmd) } else if orgs::owns(&cmd.action) { orgs::preview(w, ctx, cmd) } else if territory::acts::owns(&cmd.action) { territory::acts::preview(w, ctx, cmd) } else { actions::preview(w, ctx, cmd) } }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { if pacts::owns(&cmd.action) { pacts::apply(w, ctx, cmd) } else if orgs::owns(&cmd.action) { orgs::apply(w, ctx, cmd) } else if territory::acts::owns(&cmd.action) { territory::acts::apply(w, ctx, cmd) } else { actions::apply(w, ctx, cmd) } }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) { if matches!(cmd.source, Source::Algorithm | Source::Llm) { brain::remember(w, ctx, cmd); } }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { let mut v = brain::candidates(w, ctx, actor); v.extend(orgs::candidates(w, ctx, actor)); v.extend(territory::acts::candidates(w, ctx, actor)); v }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { territory::view::query(w, ctx, v, method, params).or_else(|| view::query(w, ctx, v, method, params)) }
}
