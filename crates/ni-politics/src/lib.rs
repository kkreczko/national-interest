mod actions;
mod agenda;
mod appeal;
mod audience;
mod ballot;
pub mod amend;
pub mod brand;
mod card;
pub mod clubs;
pub mod crisis;
pub mod drafting;
mod drive;
pub mod elections;
pub fn court_merit(co: &Country, data: &GameData, date: Date, ops: &[LawOp]) -> (f64, Vec<String>) { powers::court::merit(co, data, date, ops, false) }
pub mod formateur;
pub mod goals;
pub mod god;
pub mod government;
mod hangs;
pub mod issue;
pub mod laws;
mod lexicon;
pub mod mandate;
pub mod manifesto;
mod moves;
pub mod night;
mod night_view;
pub mod once;
mod parliament;
mod parties;
mod plan;
mod power;
mod powers;
mod query;
mod ratify;
mod reform;
pub mod rollout;
pub mod rules;
mod setup;
mod speech;
mod standing;
mod succession;
pub use succession::calling;
mod support;
pub mod tenure;
pub mod trail;
mod territory;
pub mod yields;

pub use powers::{pens, president::{holder as president, own_camp, signs_from}};
pub use agenda::{answers, defence, desk, ideas, office_for, title};
pub use audience::tabled;
pub use government::{competence, lead, lead_views, leader_name, pledge_text, step_down, valid, weight};
pub use parliament::{chance, count, ideology, in_force, lifts};
pub use laws::{average_pay, describe_ops, parse_op, parts};
pub use plan::{called, heard, plan};
pub use actions::filled;
pub use power::takeover;
pub use reform::subject_key;
pub use speech::draft_from_text;
pub use standing::{KEEP, answers_to, briefing, place};
use ni_core::{prelude::*, rayon::prelude::*};

pub struct PoliticsSystem;

impl System for PoliticsSystem {
    fn id(&self) -> &'static str { "politics" }
    fn init(&self, w: &mut World, ctx: &Ctx) { setup::init(w, ctx); parties::sync(w, ctx); powers::init(w, ctx); }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        if w.week + 1 != WEEKS_PER_MONTH { return; }
        for c in w.country_ids() {
            parliament::monthly(w, ctx, c);
            ratify::month(w, ctx, c);
            elections::monthly(w, ctx, c);
        }
    }
    fn opening(&self, w: &mut World, ctx: &Ctx) {
        for c in w.country_ids() { for q in w.country_mut(c).politics.parties.iter_mut().filter(|q| q.live() && q.issues.is_empty()) { q.issues = appeal::platform(q); } }
        appeal::refresh(w, ctx);
        let now = w.date;
        for c in w.country_ids() {
            rollout::measure(w.country_mut(c), now);
            reform::month(w, ctx, c);
            let co = w.country_mut(c);
            co.politics.coup_risk = power::threat(co).risk();
            tenure::due(co, now);
            powers::panels::month(w, ctx.data, c);
        }
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        w.countries.par_iter_mut().for_each(support::update_approval);
        parties::start(w, ctx);
        w.countries.par_iter_mut().for_each(|c| {
            support::update(c);
            power::norms(c);
        });
        power::after_war(w, ctx.data);
        let crowds = parties::members(w);
        let heads = rollout::heads(w);
        for c in w.country_ids() {
            parties::month(w, ctx, c, &crowds[c.i()]);
            rollout::month(w, ctx, c, &heads[c.i()]);
            reform::month(w, ctx, c);
            succession::month(w, ctx, c);
            if government::needs_staff(w, c) { government::staff(w, c); }
            power::emergency(w, ctx, c);
            power::legitimacy(w, ctx, c);
            power::pillars(w, ctx, c);
            power::stability(w, ctx.data, c);
            power::plots(w, ctx, c);
            power::revolt(w, ctx, c);
            government::negotiate(w, ctx, c);
            government::monthly(w, ctx, c);
            government::pledges(w, ctx, c);
            tenure::month(w, ctx, c);
            trail::month(w, ctx, c);
            agenda::parties(w, ctx, c);
            audience::month(w, ctx, c, &crowds[c.i()], &heads[c.i()]);
            tenure::count(w, ctx, c);
            formateur::month(w, ctx, c);
            powers::month(w, ctx, c);
            power::capital(w, ctx, c);
        }
        powers::inquiry::month(w, ctx);
    }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { let mut v = powers::calls::open(w, ctx, actor); v.extend(powers::inquiry::calls(w, ctx.data, actor)); v.extend(audience::calls(w, ctx, actor)); v.extend(formateur::calls(w, ctx, actor)); v.extend(mandate::calls(w, ctx, actor)); v }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { let mut v = actions::defs(); v.extend(trail::defs()); v.extend(moves::defs()); v.extend(powers::acts::defs()); v.extend(powers::inquiry::defs()); v.extend(drive::defs()); v.extend(succession::defs()); v.extend(audience::defs()); v.extend(formateur::defs()); v }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { if trail::owns(&cmd.action) { trail::preview(w, ctx, cmd) } else if audience::owns(&cmd.action) { audience::preview(w, ctx, cmd) } else if formateur::owns(&cmd.action) { formateur::preview(w, ctx, cmd) } else if powers::acts::owns(&cmd.action) { powers::acts::preview(w, ctx, cmd) } else if powers::inquiry::owns(&cmd.action) { powers::inquiry::preview(w, ctx, cmd) } else if drive::owns(&cmd.action) { drive::preview(w, ctx, cmd) } else if succession::owns(&cmd.action) { succession::preview(w, ctx, cmd) } else if moves::IDS.contains(&cmd.action.trim_start_matches("politics.")) { moves::preview(w, ctx, cmd) } else { actions::preview(w, ctx, cmd) } }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { if trail::owns(&cmd.action) { trail::apply(w, ctx, cmd) } else if audience::owns(&cmd.action) { audience::apply(w, ctx, cmd) } else if formateur::owns(&cmd.action) { formateur::apply(w, ctx, cmd) } else if powers::acts::owns(&cmd.action) { powers::acts::apply(w, ctx, cmd) } else if powers::inquiry::owns(&cmd.action) { powers::inquiry::apply(w, ctx, cmd) } else if drive::owns(&cmd.action) { drive::apply(w, ctx, cmd) } else if succession::owns(&cmd.action) { succession::apply(w, ctx, cmd) } else if moves::IDS.contains(&cmd.action.trim_start_matches("politics.")) { moves::apply(w, ctx, cmd) } else { actions::apply(w, ctx, cmd) } }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
        let c = w.country(actor);
        let changes = laws::changes(c, ctx.data, ops);
        let by = |k: &str| changes.iter().find(|x| ctx.data.policies[x.0.i()].id == k).map_or(0.0, |x| x.3);
        let (fair, closed, funds) = (by("election_fairness"), by("party_restrictions"), by("party_funding_limits"));
        let mut out = vec![];
        let gain = elections::law_gain(c, ctx.data, ops);
        for (i, p) in c.politics.parties.iter().enumerate().filter(|x| x.1.dissolved.is_none()) {
            let target = EntityRef::Party(actor, i as u8);
            let belief = parliament::ideology(w, ctx.data, actor, ops, &p.views, Some(i as u8)) * 0.5;
            if belief.abs() > 0.01 { out.push(Exposure { target, magnitude: belief.clamp(-1.0, 1.0), money: 0.0, key: "why.vote.ideology".into() }); }
            let side = if c.politics.governing(i as u8) { -0.4 } else { 0.8 };
            let rules = side * (fair - closed) - funds * (p.funds - 0.15) * 1.2;
            if let Some(x) = gain.as_ref().map(|g| g[i] * ballot_rules(ctx.data).own_seats).filter(|x| x.abs() > 0.01) { out.push(Exposure { target, magnitude: x.clamp(-1.0, 1.0), money: 0.0, key: "why.party_seats".into() }); }
            if rules.abs() > 0.01 { out.push(Exposure { target, magnitude: rules.clamp(-1.0, 1.0), money: 0.0, key: "why.party_rules".into() }); }
        }
        out.extend(reform::exposure(w, ctx.data, actor, ops));
        out
    }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { let mut v = agenda::candidates(w, ctx, actor); v.extend(moves::candidates(w, ctx, actor)); v.extend(drive::candidates(w, ctx, actor)); v.extend(succession::candidates(w, ctx, actor)); v.extend(powers::inquiry::candidates(w, actor)); v }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { card::card(w, ctx, ask) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { powers::view::query(w, ctx, viewer, method, params).or_else(|| query::query(w, ctx, viewer, method, params)) }
}
