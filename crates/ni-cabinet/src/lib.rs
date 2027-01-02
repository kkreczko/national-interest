mod acts;
mod brief;
pub mod figure;
pub mod fields;
pub mod inbox;
pub mod levers;
pub mod minds;
pub mod orders;
pub mod overrides;
mod purse;
pub mod rules;
pub mod stakes;
pub mod steer;
mod sway;
mod sway_card;
mod view;

use ni_core::prelude::*;
pub use acts::{NOTHING, holdable};
pub use brief::{briefing, effects, entrust, offers, public_news, usual_moves};
pub use steer::{Ministers, PRIORITIES, RATE_LEVER, holder};
pub use view::lever_name;

pub struct CabinetSystem;

fn played(w: &World) -> Vec<CountryId> { w.countries.iter().filter(|c| c.alive() && c.played()).map(|c| c.id).collect() }

impl System for CabinetSystem {
    fn id(&self) -> &'static str { "cabinet" }
    fn week(&self, w: &mut World, ctx: &Ctx) { if w.week + 1 == WEEKS_PER_MONTH { purse::note(w, ctx); } }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        for c in played(w) {
            let p = &mut w.country_mut(c).politics;
            if !p.cabinet.known {
                p.cabinet.known = true;
                let old = std::mem::take(&mut p.delegated);
                for d in old { p.cabinet.reins.insert(field_of(ni_politics::office_for(&d)).unwrap_or("justice").into(), Rein::Run); }
            }
            purse::month(w, ctx, c);
            acts::month(w, ctx, c);
            minds::month(w, ctx, c);
            acts::council(w, ctx, c);
        }
    }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { rules::rules(d).forms.fill(acts::defs()) }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { acts::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { acts::apply(w, ctx, cmd) }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) { acts::seen(w, ctx, cmd); }
    fn candidates(&self, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
        let rule = rules::rules(ctx.data);
        let c = w.country(me);
        if !c.played() || !purse::needs_pact(rule, c, w.date) { return vec![]; }
        vec![Candidate { action: "cabinet.pact".into(), params: json!({}), value: [("growth".to_string(), rule.desk.pact_growth), ("stability".to_string(), rule.desk.pact_stability)].into(), key: "cabinet.deed.pact".into(), args: args! {"rate" => (c.econ.m.inflation * 100.0).round()} }]
    }
    fn calls(&self, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> { let mut v = inbox::referrals(w, ctx.data, me); v.extend(overrides::calls(w, ctx, me)); v }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(w, ctx, v, method, params) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { view::card(w, ctx, ask) }
}
