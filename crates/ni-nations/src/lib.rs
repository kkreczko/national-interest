mod actions;
pub mod answers;
pub mod barter;
pub mod blocs;
pub mod bond;
pub mod borders;
pub mod brain;
pub mod calls;
mod card;
pub mod deals;
pub mod designs;
pub mod embargo;
pub mod menace;
pub mod peace;
pub mod demands;
pub mod diplomacy;
pub mod orgs;
pub mod pacts;
pub mod god;
pub mod guard;
pub mod power;
pub mod proof;
pub mod territory;
pub mod reprisal;
mod view;
pub mod war;
pub mod warn;

pub use brain::Strategist;
pub use diplomacy::{belief, harm, shift, willing};
pub use power::{aggression, at_war, known_strength, nuke_belief, reach, strength, supports, trade_share, umbrella};
pub use view::{briefing, known, weariness};
pub use brain::{Purse, ROUTINE, pick, pressed, worth};
pub use war::peace_value;
use ni_core::prelude::*;

pub struct NationsSystem;
impl System for NationsSystem {
    fn id(&self) -> &'static str { "nations" }
    fn init(&self, w: &mut World, ctx: &Ctx) { power::init(w, ctx); blocs::init(w, ctx); orgs::init(w, ctx); territory::standing(w, ctx); pacts::standing(w, ctx.data); borders::ai::init(w, ctx); }
    fn opening(&self, w: &mut World, ctx: &Ctx) {
        orgs::member::heads(w);
        borders::opening(w);
        warn::opening(w, ctx);
        brain::month(w, ctx);
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        war::month(w, ctx);
        deals::month(w, ctx);
        diplomacy::month(w, ctx);
        reprisal::month(w, ctx);
        bond::month(w, ctx);
        guard::month(w, ctx);
        orgs::month(w, ctx);
        territory::month(w, ctx);
        borders::month(w, ctx);
        warn::month(w, ctx);
        brain::month(w, ctx);
    }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { let mut v = actions::list(); v.extend(pacts::defs()); v.extend(orgs::defs()); v.extend(territory::acts::defs()); v.extend(borders::defs()); v.extend(reprisal::defs()); v.extend(answers::defs()); v }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { if answers::owns(&cmd.action) { answers::preview(w, ctx, cmd) } else if reprisal::owns(&cmd.action) { reprisal::preview(w, ctx, cmd) } else if borders::owns(&cmd.action) { borders::preview(w, ctx, cmd) } else if pacts::owns(&cmd.action) { pacts::preview(w, ctx, cmd) } else if orgs::owns(&cmd.action) { orgs::preview(w, ctx, cmd) } else if territory::acts::owns(&cmd.action) { territory::acts::preview(w, ctx, cmd) } else { actions::preview(w, ctx, cmd) } }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { if answers::owns(&cmd.action) { answers::apply(w, ctx, cmd) } else if reprisal::owns(&cmd.action) { reprisal::apply(w, ctx, cmd) } else if borders::owns(&cmd.action) { borders::apply(w, ctx, cmd) } else if pacts::owns(&cmd.action) { pacts::apply(w, ctx, cmd) } else if orgs::owns(&cmd.action) { orgs::apply(w, ctx, cmd) } else if territory::acts::owns(&cmd.action) { territory::acts::apply(w, ctx, cmd) } else { actions::apply(w, ctx, cmd) } }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) { if matches!(cmd.source, Source::Algorithm | Source::Llm) { brain::remember(w, ctx, cmd); } }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { let mut v = brain::candidates(w, ctx, actor); v.extend(reprisal::candidates(w, ctx, actor)); v.extend(orgs::candidates(w, ctx, actor)); v.extend(territory::acts::candidates(w, ctx, actor)); v.extend(borders::ai::candidates(w, ctx, actor)); v.extend(answers::candidates(w, ctx, actor)); v }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { let mut v = calls::open(w, ctx, actor); v.extend(reprisal::calls(w, ctx, actor)); v }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
        ops.iter().filter_map(|o| match o { LawOp::Border { country, matter, level, rate, quota } => w.border_law(ctx.data, actor, country.as_deref(), matter, level, *rate, *quota).ok(), _ => None }).flat_map(|o| borders::effects::exposure(w, ctx, &o)).collect()
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); }
    fn card(&self, w: &World, ctx: &Ctx, ask: &ni_core::card::CardAsk) -> Option<ni_core::card::Card> { menace::card(w, ctx, ask).or_else(|| card::card(w, ctx, ask)) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { borders::view::query(w, ctx, v, method, params).or_else(|| territory::view::query(w, ctx, v, method, params)).or_else(|| view::query(w, ctx, v, method, params)) }
}
