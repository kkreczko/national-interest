use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{path::{Path, PathBuf}, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone() }
fn game(name: &str) -> (Arc<Shared>, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wall-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"name": "wall", "mode": "play", "country": "POL", "seed": 4, "lang": "en"})).unwrap();
    (s, dir)
}
fn walls() -> Value { json!([{"name": "War", "tiles": [{"id": 1, "kind": "figure", "topic": "inflation", "at": {"18": [0, 0, 3, 2]}}]}, {"name": "Votes", "tiles": []}]) }

#[test]
fn walls_come_back_with_the_save_and_stay_out_of_the_status() {
    let (s, dir) = game("kept");
    assert_eq!(handle(&s, 0, "wall.read", &json!({})).unwrap(), json!([]));
    handle(&s, 0, "wall.keep", &json!({"walls": walls()})).unwrap();
    handle(&s, 0, "game.save", &json!({"name": "with walls"})).unwrap();
    handle(&s, 0, "wall.keep", &json!({"walls": []})).unwrap();
    assert_eq!(handle(&s, 0, "wall.read", &json!({})).unwrap(), json!([]));
    let r = handle(&s, 0, "game.load", &json!({"file": "with walls"})).unwrap();
    assert!(r["meta"].get("walls").is_none() && r["meta"]["name"] == "wall");
    assert_eq!(handle(&s, 0, "wall.read", &json!({})).unwrap(), walls());
    assert!(s.list_saves().as_array().unwrap().iter().all(|h| h["meta"].get("walls").is_none()));
    let head = dir.join("saves/with walls.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&head).unwrap()).unwrap();
    old["meta"].as_object_mut().unwrap().remove("walls").unwrap();
    std::fs::write(&head, old.to_string()).unwrap();
    handle(&s, 0, "game.load", &json!({"file": "with walls"})).unwrap();
    assert_eq!(handle(&s, 0, "wall.read", &json!({})).unwrap(), json!([]));
}

#[test]
fn a_wall_is_refused_when_it_is_no_list_or_too_large() {
    let (s, _) = game("refused");
    handle(&s, 0, "wall.keep", &json!({"walls": walls()})).unwrap();
    assert!(handle(&s, 0, "wall.keep", &json!({})).is_err());
    assert!(handle(&s, 0, "wall.keep", &json!({"walls": ["x".repeat(1 << 19)]})).is_err());
    assert_eq!(handle(&s, 0, "wall.read", &json!({})).unwrap(), walls());
}

#[test]
fn one_line_of_news_is_found_by_its_number() {
    let (s, _) = game("news");
    let (us, them) = (data().find_country("POL").unwrap(), data().find_country("DEU").unwrap());
    let ids = s.with_idle(|g| {
        let w = &mut g.engine.world;
        for hidden in [false, true] {
            let mut e = Event::new("politics.decree", 50.0).country(if hidden { them } else { us }).args(args! {"country" => EntityRef::Country(us)});
            if hidden { e.visibility = Visibility::Secret(vec![them]); }
            w.emit(e);
        }
        Ok(w.events.iter().rev().take(2).map(|e| e.id).collect::<Vec<_>>())
    }).unwrap();
    let found = handle(&s, 0, "world.events", &json!({"ids": ids})).unwrap();
    assert_eq!(found.as_array().unwrap().iter().map(|e| e["id"].as_u64().unwrap() as u32).collect::<Vec<_>>(), vec![ids[1]]);
    assert_eq!(handle(&s, 0, "world.events", &json!({"ids": []})).unwrap(), json!([]));
}
