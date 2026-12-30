mod conflict;
mod disease;
mod goods;
mod land;
mod lanes;
mod money;
mod nature;
mod news;
mod order;
mod people;
mod politics;
mod rules;
pub mod power;
pub mod target;
mod tech;
mod view;
mod war;

use ni_core::prelude::*;
use power::{Cast, Kind, Scope};
use std::collections::BTreeMap;

pub use target::Target;

pub struct GodSystem;

fn definition(p: &power::Power) -> ActionDef {
    let mut params = vec![ParamDef { id: "target".into(), kind: ParamKind::Text, optional: p.scope == Scope::World }];
    params.extend(p.fields.iter().map(|f| ParamDef { id: f.id.into(), optional: f.optional || !f.given.is_null(), kind: match &f.kind {
        Kind::Number { min, max, unit } => ParamKind::Number { min: *min, max: *max, unit: unit.to_string() },
        Kind::Choice(o) => ParamKind::Choice { options: o.clone() },
        Kind::Good => ParamKind::Good,
        Kind::State => ParamKind::Country,
        Kind::Person => ParamKind::Entity { kinds: vec!["person".into()] },
        Kind::Flag => ParamKind::Bool,
        Kind::Policy => ParamKind::Policy,
        Kind::Tech | Kind::Place | Kind::Bloc | Kind::Text => ParamKind::Text,
    } }));
    ActionDef { editor: true, ..action(&format!("god.{}", p.id), "god", false, params) }
}
fn stopped(w: &World, cmd: &Command) -> Result<u32, String> {
    let id = cmd.num("deed")? as u32;
    if w.god.spells.iter().any(|s| s.deed == id) { Ok(id) } else { Err("this intervention has no lasting effect to stop".into()) }
}
fn end(w: &mut World, ctx: &Ctx, s: &Spell) {
    match s.kind.as_str() {
        "rate" => for c in &s.states { if w.country(*c).alive() { people::scale(w.country_mut(*c), &s.what, 1.0 / s.value("factor").max(1e-6)); } },
        "capacity" => goods::undo(w, ctx.data, s),
        "veil" => nature::undo(w, s),
        "silence" => news::free(w, rules::rules(ctx.data), s),
        _ => {}
    }
}
fn close(w: &mut World, ctx: &Ctx, fits: impl Fn(&Spell) -> bool) {
    let (gone, left): (Vec<Spell>, Vec<Spell>) = std::mem::take(&mut w.god.spells).into_iter().partition(fits);
    w.god.spells = left;
    let now = w.date;
    for s in gone { end(w, ctx, &s); if !w.god.spells.iter().any(|x| x.deed == s.deed) && let Some(d) = w.god.list.iter_mut().find(|d| d.id == s.deed) { d.ended = Some(now); } }
}

impl System for GodSystem {
    fn id(&self) -> &'static str { "god" }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.god.spells.is_empty() { return; }
        nature::month(w, ctx);
        for s in w.god.spells.clone() { match s.kind.as_str() { "digging" => goods::dig(w, ctx.data, &s), "silence" => news::hush(w, ctx.data, &s.states, s.value("strength")), _ => {} } }
        let mut list = std::mem::take(&mut w.god.spells);
        for s in list.iter_mut().filter(|s| s.kind == "capacity") { goods::steer(w, ctx.data, s); }
        w.god.spells = list;
        let next = w.date.plus(1);
        close(w, ctx, |s| s.until.is_some_and(|u| u <= next));
    }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> {
        let mut v: Vec<ActionDef> = power::all(d).iter().map(definition).collect();
        let [min, max] = rules::rules(d).forms.bounds("stop", "deed");
        v.push(ActionDef { editor: true, ..action("god.stop", "god", false, vec![param("deed", ParamKind::Number { min, max, unit: "count".into() })]) });
        v
    }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
        if cmd.action == "god.stop" { stopped(w, cmd)?; return Ok(Preview::default()); }
        let a = Cast::new(w, ctx, cmd)?;
        let mut effects: BTreeMap<String, f64> = (a.power.check)(w, &a)?;
        let people: f64 = a.aim.regions.iter().map(|r| w.region(*r).pop.total()).sum();
        let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx.max(1e-9);
        let all: f64 = w.countries.iter().map(usd).sum();
        let mine: f64 = power::by_state(w, &a.aim.regions).iter().map(|(c, v)| { let co = w.country(*c); let g: f64 = co.regions.iter().map(|r| r.econ.gdp_y).sum(); usd(co) * v.iter().map(|r| w.region(*r).econ.gdp_y).sum::<f64>() / g.max(1e-9) }).sum();
        for (k, v) in [("aim_regions", a.aim.regions.len() as f64), ("aim_states", a.aim.states.len() as f64), ("aim_people", people * 1000.0), ("aim_gdp", mine / all.max(1e-9))] { effects.insert(k.into(), v); }
        Ok(Preview { effects, ..Default::default() })
    }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
        if cmd.action == "god.stop" {
            let id = stopped(w, cmd)?;
            close(w, ctx, |s| s.deed == id);
            let cause = w.cause(None, "cause.god", args! {"power" => "#action.god.stop"}, true);
            return Ok(Outcome::ok("god.stopped", cause));
        }
        let mut a = Cast::new(w, ctx, cmd)?;
        (a.power.check)(w, &a)?;
        a.id = w.god.next + 1;
        let name = format!("#action.{}", cmd.action);
        a.cause = w.cause(None, "cause.god", args! {"power" => name.clone()}, true);
        (a.power.run)(w, &mut a)?;
        w.god.next = a.id;
        let world = a.aim.whole;
        let d = Deed { id: a.id, date: w.date, power: cmd.action.clone(), params: cmd.params.clone(), regions: if world { vec![] } else { a.aim.regions.clone() }, states: if world { vec![] } else { a.aim.states.clone() }, subject: a.aim.subject, until: a.until, ended: None, cause: a.cause, out: a.out.clone() };
        let mut e = Event::new("god.deed", rules::rules(ctx.data).log.news).cause(a.cause).args(args! {"power" => name.clone(), "regions" => a.aim.regions.len(), "states" => a.aim.states.len()}).secret(vec![]);
        if let Some(r) = a.aim.regions.first() && !world { e = e.region(*r); }
        if let Some(x) = a.aim.subject { e = e.entity(x); }
        w.emit(e);
        w.god.spells.append(&mut a.spells);
        w.god.list.push(d);
        let mut o = Outcome::ok("god.done", a.cause);
        o.args = a.out;
        o.args.insert("power".into(), json!(name));
        o.data = json!({"deed": a.id, "aim": view::aim(w, &a.aim)});
        Ok(o)
    }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> { view::query(w, ctx, v, method, p) }
}
