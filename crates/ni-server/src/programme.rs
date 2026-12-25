use ni_core::prelude::*;
use serde::{Deserialize, Serialize};

pub const PATIENCE: i32 = 7;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Running { pub id: String, pub country: CountryId, pub enacted: bool, pub due: i32, pub later: Vec<Value>, pub report: Vec<Value>, pub after: Vec<String> }

pub fn shown(s: &crate::scenario::Scenario) -> Value {
    json!({"id": s.id, "name": s.name.get("pl"), "country": s.country, "sources": s.sources, "points": s.steps.iter().filter_map(|x| x.law.as_ref().map(|l| json!({"text": l.pl, "en": l.en, "expect": x.note.get("en")}))).collect::<Vec<_>>()})
}
pub fn catalogue(d: &GameData) -> Vec<Value> { crate::scenario::shelf::library(d).iter().filter(|s| s.kind == crate::scenario::Kind::Programme).map(shown).collect() }

pub fn find(d: &GameData, id: &str) -> Option<Value> { catalogue(d).into_iter().find(|p| p["id"] == id) }

pub fn text(p: &Value) -> String {
    p["points"].as_array().map_or(String::new(), |v| v.iter().enumerate().map(|(i, x)| format!("{}. {}", i + 1, x["text"].as_str().unwrap_or_default())).collect::<Vec<_>>().join("\n"))
}

pub fn enact(e: &mut Engine, c: CountryId, text: &str) -> Result<(Vec<Value>, Vec<Value>), String> {
    let plan = e.query(Viewer { country: Some(c), omniscient: true }, "politics.plan", &json!({"text": text}))?;
    let (mut out, mut later) = (vec![], vec![]);
    for p in plan["points"].as_array().cloned().unwrap_or_default() {
        let mut done: Vec<Value> = vec![];
        if p["laws"].as_array().is_some_and(|l| !l.is_empty()) {
            let r = e.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": p["title"], "ops": p["laws"]})));
            done.push(match r { Ok(_) => json!({"law": p["changes"]}), Err(x) => json!({"law": p["changes"], "error": x}) });
        }
        for a in p["actions"].as_array().cloned().unwrap_or_default() {
            if a["when"] == "refused" { later.push(a); continue; }
            let id = a["action"].as_str().unwrap_or_default().to_string();
            let r = e.execute(Command::new(c, Source::Editor, &id, a["params"].clone()));
            done.push(match r { Ok(o) => json!({"action": id, "params": a["params"], "name": a["name"], "result": e.world.render(&e.data, &e.world.settings.lang, &o.key, &o.args)}), Err(x) => json!({"action": id, "params": a["params"], "name": a["name"], "error": x}) });
        }
        out.push(json!({"text": p["text"], "title": p["title"], "done": done, "lost": p["unsupported"], "problem": p["problem"]}));
    }
    Ok((out, later))
}

pub fn follow(e: &mut Engine, c: CountryId, later: &[Value]) -> Vec<String> {
    if e.world.diplomacy.returned.iter().any(|r| r.2 == c) { return vec![]; }
    later.iter().map(|a| {
        let r = e.execute(Command::new(c, Source::Editor, a["action"].as_str().unwrap_or_default(), a["params"].clone()));
        format!("{}: {}", a["name"].as_str().or(a["action"].as_str()).unwrap_or_default(), r.map_or_else(|x| x, |o| e.world.render(&e.data, &e.world.settings.lang, &o.key, &o.args)))
    }).collect()
}

pub fn start(e: &mut Engine, d: &GameData, id: &str, c: CountryId, now: bool) -> Result<Running, String> {
    begin(e, &find(d, id).ok_or(format!("unknown programme {id}"))?, c, now)
}
pub fn begin(e: &mut Engine, p: &Value, c: CountryId, now: bool) -> Result<Running, String> {
    let mut run = Running { id: p["id"].as_str().unwrap_or_default().into(), country: c, ..Default::default() };
    if now {
        let (report, later) = enact(e, c, &text(p))?;
        run = Running { enacted: true, due: e.world.date.0 + PATIENCE, later, report, ..run };
    }
    Ok(run)
}

pub fn tick(e: &mut Engine, run: &mut Running) {
    if run.later.is_empty() || e.world.date.0 < run.due { return; }
    let later = std::mem::take(&mut run.later);
    run.after = follow(e, run.country, &later);
}
