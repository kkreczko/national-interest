pub mod actions;
pub mod alerts;
pub mod briefing;
pub mod goals;
pub mod opening;
pub mod compendium;
pub mod did;
pub mod past;
pub mod tasks;
pub mod trial;
pub mod turn;

use crate::game::{Game, Shared};
use ni_core::prelude::*;
use std::sync::Arc;

fn lang<'a>(g: &'a Game, p: &'a Value) -> &'a str { p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(&g.meta.lang) }

pub fn handle(s: &Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "guide.turn" => s.with(|g| {
            let v = v(g)?;
            let c = v.country.ok_or("choose a country")?;
            let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            if o.country.is_some_and(|x| x != c) { return Err("the office keeps the figures of its own state only".into()); }
            turn::read(g, v, c, &o, lang(g, p))
        }),
        "guide.tasks" => s.with(|g| {
            let v = v(g)?;
            let c = v.country.ok_or("choose a country")?;
            let mut o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            if o.country != Some(c) { return Err("the office keeps the figures of its own state only".into()); }
            Ok(tasks::read(g, v, c, &mut o, lang(g, p)))
        }),
        "guide.alerts" => s.with(|g| {
            let v = v(g)?;
            let c = v.country.ok_or("choose a country")?;
            let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            Ok(alerts::read(g, v, c, (o.country == Some(c)).then_some(o.since), lang(g, p)))
        }),
        "guide.actions" => s.with(|g| { let v = v(g)?; Ok(actions::read(g, v, v.country.ok_or("choose a country")?, lang(g, p), p)) }),
        "guide.briefing" => s.with(|g| {
            let v = v(g)?;
            let c = v.country.ok_or("choose a country")?;
            let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            if o.country != Some(c) { return Err("the office keeps the figures of its own state only".into()); }
            Ok(briefing::read(g, v, c, &o, lang(g, p), p["gate"] == true))
        }),
        "guide.goals" => s.with(|g| { let v = v(g)?; Ok(goals::read(g, v, v.country.ok_or("choose a country")?, lang(g, p), p["brief"] == true)) }),
        "guide.index" => s.with(|g| compendium::index(g, v(g)?, lang(g, p), p)),
        "guide.entry" => s.with(|g| {
            let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            compendium::entry(g, v(g)?, lang(g, p), p["id"].as_str().ok_or("missing “id”")?, &o)
        }),
        "guide.offer" => s.with(|g| trial::offer(s, g, v(g)?, p)),
        "guide.did" => s.with(|g| did::read(s, g, v(g)?, p, lang(g, p))),
        "guide.measure" => did::start(s, v, p),
        "guide.try" => trial::start(s, v, p),
        "guide.tried" => s.with(|g| trial::tell(s, g, v(g)?, p["name"].as_str().ok_or("missing “name”")?)),
        _ => Err(format!("unknown method {method}")),
    }
}
