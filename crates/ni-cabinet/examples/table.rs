use ni_core::prelude::*;
use std::{path::PathBuf, sync::Arc};

#[path = "../tests/staged/mod.rs"]
mod staged;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().expect("the folder of saves"));
    let lang = args.get(1).cloned().unwrap_or("pl".into());
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let shared = ni_server::game::Shared::new(data.clone(), dir.clone(), dir.join("llm"));
    shared.new_game(&json!({"mode": "play", "country": "POL", "lang": lang, "turn_months": 3, "seed": 1, "name": "Table"})).expect("game");
    let mut g = shared.write();
    let g = g.as_mut().expect("game");
    let c = data.find_country("POL").expect("country");
    g.engine.step_month(&[]);
    if args.get(2).is_some_and(|x| x == "situations") { staged::all(&mut g.engine, c); } else { staged::full(&mut g.engine, c); }
    shared.save(g, "table").expect("saved");
    println!("{}", dir.join("table.nis").display());
}
