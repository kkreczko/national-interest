pub mod turn;

use crate::game::{Game, Shared};
use ni_core::prelude::*;
use std::sync::Arc;

pub fn handle(s: &Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "guide.turn" => s.with(|g| {
            let v = v(g)?;
            let c = v.country.ok_or("choose a country")?;
            let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
            if o.country.is_some_and(|x| x != c) { return Err("the office keeps the figures of its own state only".into()); }
            turn::read(g, v, c, &o, p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(&g.meta.lang))
        }),
        _ => Err(format!("unknown method {method}")),
    }
}
