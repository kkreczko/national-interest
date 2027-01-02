use ni_core::prelude::*;
use ni_server::{editorial, game::Shared};
use std::{path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone()
}
fn answer(draft: &Value, id: Value, shape: usize) -> Value {
    let facts: Vec<Value> = draft["facts"].as_array().unwrap().iter().enumerate().map(|(i, f)| json!({"text": f, "rests_on": [{"fact": format!("facts.{i}"), "says": "none"}]})).collect();
    let title = format!("* {}", draft["title"].as_str().unwrap());
    match shape {
        0 => json!({"id": id, "title": title, "parts": facts}),
        1 => json!({"id": id, "title": title}),
        2 => json!({"id": id, "parts": facts}),
        3 => json!({"id": id, "title": 7, "parts": "text"}),
        4 => json!({"id": id, "title": title, "parts": [{"text": "Janusz Wymyślony: 987654.", "rests_on": []}, 3, null, {"text": null}]}),
        5 => json!({"id": id, "title": format!("{title} [[ %s {{x}} ]]"), "parts": facts.iter().map(|p| json!({"text": format!("{} [[ ¤ |]] „", p["text"].as_str().unwrap()), "rests_on": p["rests_on"]})).collect::<Vec<_>>()}),
        6 => json!({"id": id, "title": title, "parts": [{"text": "Tak dalej być nie może.", "rests_on": [], "kind": "opinion"}]}),
        7 => json!("an article"),
        _ => json!({"id": 9999, "title": title, "parts": facts}),
    }
}

#[test]
fn an_issue_stays_whole_whatever_the_model_answers() {
    let dir = std::env::temp_dir().join(format!("ni-press-written-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    let (mut issues, mut written, mut left) = (0, 0, 0);
    for lang in ["pl", "en"] {
        s.new_game(&json!({"name": "Press", "mode": "play", "country": "POL", "lang": lang, "seed": 4})).unwrap();
        for _ in 0..3 {
            s.with_idle(|g| { while !g.engine.step(&[]) {} Ok(()) }).unwrap();
            s.with(|g| {
                let e = &g.engine;
                for c in e.world.countries.iter().filter(|x| x.full()).map(|x| x.id) {
                    let plain = ni_people::newspaper(&e.world, &e.ctx(), Viewer { country: Some(c), omniscient: false }, e.world.date.plus(-1), lang);
                    let (sheets, known) = editorial::sheets(e, c, lang, &plain);
                    issues += 1;
                    for shape in 0..9 {
                        let mut issue = plain.clone();
                        for sheet in &sheets {
                            let said: Vec<Value> = sheet.articles.iter().map(|i| answer(&known[*i], json!(i), shape)).collect();
                            written += editorial::take(&mut issue, sheet, &known, &json!({"articles": said}), "x", 4);
                            for odd in [Value::Null, json!([]), json!("text"), json!({"articles": "none"}), json!({"articles": [null, 1, []]})] { assert_eq!(editorial::take(&mut issue, sheet, &known, &odd, "x", 4), 0); }
                        }
                        let (now, before) = (issue["articles"].as_array().unwrap(), plain["articles"].as_array().unwrap());
                        assert_eq!(now.len(), before.len());
                        for (a, b) in now.iter().zip(before) {
                            for k in ["title", "body", "rich"] { assert!(a[k].as_str().is_some_and(|x| !x.trim().is_empty()), "{k} of {a}"); }
                            if a["written_by"].is_null() { for k in ["title", "body", "rich", "opinion"] { assert_eq!(a[k], b[k]); } left += 1; }
                        }
                    }
                }
                Ok(())
            }).unwrap();
        }
    }
    println!("{issues} issues, {written} articles taken, {left} left as they were");
    assert!(issues > 0 && written > 0 && left > 0);
    let _ = std::fs::remove_dir_all(dir);
}
