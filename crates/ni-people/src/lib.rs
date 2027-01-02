#![allow(clippy::too_many_arguments, clippy::type_complexity)]
pub mod ai;
pub mod attitude;
pub mod card;
pub mod crew;
pub mod deaths;
pub mod files;
pub mod hold;
pub mod impact;
pub mod info;
pub mod intel;
pub mod interest;
pub mod leak;
pub mod make;
pub mod names;
pub mod near;
pub mod ops;
pub mod oversight;
pub mod press;
pub mod query;
pub mod react;
pub mod rules;
pub mod seats;
pub mod station;
pub mod talk;
pub mod vitals;
mod territory;
use crate::rules::{Rules, rules};
pub use attitude::{Reason, attitude, feeling, reasons, reasons_about, vote_inclination};
pub use intel::{Estimate, blurred, doubt, estimate};
pub use press::newspaper;
pub use talk::{persona, talk_actions};
use EntityRef as E;
use ni_core::prelude::*;

pub struct PeopleSystem;

pub fn all_actions(d: &GameData) -> &'static [ActionDef] {
    d.table(|d| {
        let mut v = ops::actions();
        v.extend(hold::actions());
        v.extend(files::actions());
        v.extend(talk::actions());
        v.extend(vitals::actions());
        v.extend(info::actions());
        v.extend(interest::actions());
        let any = |id: &str| param(id, ParamKind::Entity { kinds: vec![] });
        let edit = |id: &str, p| ActionDef { editor: true, ..action(id, "people", false, p) };
        v.push(edit("people.edit_opinion", vec![any("person"), any("about"), param("value", ParamKind::number("level"))]));
        v.push(edit("people.edit_tie", vec![any("from"), any("to"), param("kind", ParamKind::Choice { options: TIES.iter().map(|k| attitude::tie_id(*k).to_string()).collect() }), param("strength", ParamKind::number("level")), optional("hidden", ParamKind::Bool)]));
        rules(d).forms.fill(v)
    })
}
pub const TIES: [TieKind; 13] = [TieKind::Owns, TieKind::WorksFor, TieKind::Funds, TieKind::Owes, TieKind::Family, TieKind::Friend, TieKind::Rival, TieKind::Leverage, TieKind::Member, TieKind::Patron, TieKind::Agent, TieKind::Influences, TieKind::Sympathy];

fn edit_tie(cmd: &Command) -> Result<(E, E, TieKind, f64), String> {
    let k = cmd.str("kind")?;
    Ok((cmd.entity("from")?, cmd.entity("to")?, TIES.into_iter().find(|x| attitude::tie_id(*x) == k).ok_or(format!("unknown kind {k}"))?, cmd.num("strength")?.clamp(-1.0, 1.0)))
}
pub(crate) fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    match cmd.action.as_str() {
        "people.talk" | "people.deal" | "people.confirm" | "people.close_talk" => talk::preview(w, ctx, cmd),
        "people.edit_opinion" => { cmd.person(w, "person")?; cmd.entity("about")?; cmd.num("value")?; Ok(Preview::default()) }
        "people.edit_tie" => edit_tie(cmd).map(|_| Preview::default()),
        a if vitals::owns(a) => vitals::preview(w, ctx, cmd),
        a if info::owns(a) => info::preview(w, ctx, cmd),
        a if hold::owns(a) => hold::preview(w, ctx, cmd),
        a if files::owns(a) => files::preview(w, ctx, cmd),
        a if interest::owns(a) => interest::preview(w, ctx, cmd),
        _ => ops::preview(w, ctx, cmd),
    }
}
pub(crate) fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    match cmd.action.as_str() {
        "people.talk" | "people.deal" | "people.confirm" | "people.close_talk" => talk::apply(w, ctx, cmd),
        "people.edit_opinion" => {
            let (p, about) = (cmd.person(w, "person")?, cmd.entity("about")?);
            let gap = cmd.num("value")? - attitude::attitude(w, p, about, rs);
            let date = w.date;
            let x = w.person_mut(p);
            x.memories.retain(|m| !(m.key == "memory.editor" && m.about == about));
            attitude::remember(x, Memory::new(date, about, gap, "memory.editor"), rs);
            attitude::refresh(w, p, rs);
            Ok(Outcome { key: "result.people.edit".into(), ..Default::default() })
        }
        "people.edit_tie" => {
            let (from, to, kind, s) = edit_tie(cmd)?;
            w.ties.cut(from, |t| t.to == to && t.kind == kind);
            if s != 0.0 { w.ties.add(Tie { from, to, kind, strength: s, since: w.date, hidden: cmd.flag("hidden"), known_to: vec![] }); }
            if let E::Person(p) = from { if p.i() < w.people.len() { attitude::refresh(w, p, rs); } }
            Ok(Outcome { key: "result.people.edit".into(), ..Default::default() })
        }
        a if vitals::owns(a) => vitals::apply(w, ctx, cmd),
        a if info::owns(a) => info::apply(w, ctx, cmd),
        a if hold::owns(a) => hold::apply(w, ctx, cmd),
        a if files::owns(a) => files::apply(w, ctx, cmd),
        a if interest::owns(a) => interest::apply(w, ctx, cmd),
        _ => ops::apply(w, ctx, cmd),
    }
}

fn governments(w: &World, rs: &'static Rules) -> Vec<attitude::Gov> { w.slots().map(|c| attitude::gov(w, c, rs)).collect() }

impl System for PeopleSystem {
    fn id(&self) -> &'static str { "people" }
    fn init(&self, w: &mut World, ctx: &Ctx) {
        let rs = rules(ctx.data);
        make::init_services(w, ctx.data);
        for c in w.country_ids() { let rng = ctx.rng("people.make", c.0 as u64); make::fill(w, ctx.data, c, rng, true); }
        make::init_agents(w, ctx);
        make::init_dossiers(w, rs);
        make::init_watch(w, ctx);
        let now = w.date;
        for p in &mut w.people { p.settle_skills(now); }
        for _ in 0..2 { let g = governments(w, rs); attitude::refresh_all(w, &g, rs); }
    }
    fn opening(&self, w: &mut World, ctx: &Ctx) {
        interest::opening(w, ctx);
        info::opening(w, ctx);
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        let rs = rules(ctx.data);
        let now = w.date;
        for p in w.people.iter_mut().filter(|p| p.active()) { p.learn(now); }
        vitals::month(w, ctx);
        seats::month(w, ctx);
        impact::drain(w, rs);
        let people = make::by_country(w);
        impact::ideology(w, ctx.data, &people);
        let govs = governments(w, rs);
        attitude::refresh_all(w, &govs, rs);
        station::month(w, ctx.data);
        ops::month(w, ctx);
        leak::month(w, ctx);
        interest::month(w, ctx);
        intel::month(w, ctx);
        let govs = governments(w, rs);
        react::month(w, ctx, &govs);
        press::investigate(w, ctx);
        info::month(w, ctx);
        press::issue(w, ctx, &govs);
        ops::custody(w, ctx);
        impact::fade(w, rs);
        files::month(w, ctx.data);
    }
    fn year(&self, w: &mut World, ctx: &Ctx) {
        react::year(w, ctx);
        for c in w.country_ids() { let rng = ctx.rng("people.fill", c.0 as u64); make::fill(w, ctx.data, c, rng, false); }
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); info::borders::change(w, ctx, change); interest::territory(w, ctx, change); }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) { if cmd.action == "editor.control" { seats::control(w, ctx, cmd); } }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { all_actions(d).to_vec() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { apply(w, ctx, cmd) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { ai::exposure(w, ctx, actor, ops) }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { let mut v = interest::view::calls(w, ctx, actor); v.extend(hold::calls(w, ctx.data, actor)); v }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { ai::candidates(w, ctx, actor) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { card::card(w, ctx, ask).or_else(|| interest::view::card(w, ctx, ask)) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { query::query(w, ctx, viewer, method, params) }
}
