use crate::game::{Game, Shared};
use ni_core::prelude::*;

const ROOM: usize = 1 << 18;

pub fn handle(s: &Shared, who: impl Fn(&Game) -> Result<u8, String>, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "wall.read" => s.with(|g| Ok(g.meta.walls.get(&who(g)?).cloned().unwrap_or(json!([])))),
        "wall.keep" => {
            let walls = p.get("walls").filter(|v| v.is_array()).ok_or("missing “walls”")?;
            if walls.to_string().len() > ROOM { return Err("there is no room for more on the walls".into()); }
            let mut g = s.write();
            let g = g.as_mut().ok_or("there is no game")?;
            let me = who(g)?;
            g.meta.walls.insert(me, walls.clone());
            Ok(json!({}))
        }
        _ => Err(format!("unknown method {method}")),
    }
}
