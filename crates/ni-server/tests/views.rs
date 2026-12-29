use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{path::Path, sync::Arc};

fn game(name: &str) -> (Arc<GameData>, Arc<Shared>) {
    let data = Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap());
    let dir = std::env::temp_dir().join(format!("ni-{name}-{}", std::process::id()));
    let s = Shared::new(data.clone(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    (data, s)
}

#[test]
fn views_with_amounts_say_in_what_money() {
    let (data, s) = game("money");
    let me = data.find_country("POL").unwrap();
    let ask = |m: &str, more: Value| {
        let mut p = more;
        p["country"] = json!(me);
        handle(&s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}"))
    };
    for (m, p) in [("economy.overview", json!({})), ("economy.industries", json!({})), ("economy.industry", json!({"industry": "steelmaking"})), ("economy.good", json!({"good": "steel"})), ("economy.budget", json!({}))] {
        let v = ask(m, p);
        assert_eq!(v["money"]["code"], "PLN", "{m} does not say its money");
        assert!(v["money"]["per_unit"].as_f64().is_some_and(|x| x > 1.0), "{m}: {}", v["money"]);
    }
}
