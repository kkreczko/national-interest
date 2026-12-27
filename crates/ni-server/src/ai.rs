use crate::game::*;
use ni_core::prelude::*;
use ni_llm::{Task, Turn, prompts};
use std::sync::Arc;

impl Shared {
    pub fn talk(&self, actor: CountryId, p: &Value) -> Result<Value, String> {
        let text: String = p["text"].as_str().ok_or("nothing was said")?.chars().take(2000).collect();
        let base = Command::new(actor, Source::Player, "people.talk", json!({"person": p["person"], "text": text}));
        let q = self.with(|g| {
            let w = &g.engine.world;
            g.engine.preview(&base)?;
            let who = base.person(w, "person")?;
            let history: Vec<Turn> = w.talks.iter().rev().find(|t| t.country == actor && t.with == who && !t.closed).map(|t| t.lines.iter().map(|l| Turn { user: l.player, text: l.text.clone() }).collect()).unwrap_or_default();
            let viewer = Viewer { country: Some(actor), omniscient: false };
            Ok(prompts::talk(&g.meta.lang, &ni_people::persona(w, &g.engine.ctx(), viewer, who), &history, &text, &ni_people::talk_actions(w, &g.engine.ctx(), actor, who)))
        })?;
        let mut cmd = base;
        let mut note = Value::Null;
        match self.hub.ask(Task::Talk, None, &q) {
            Ok(r) => {
                let pending: Vec<Value> = r.json["commitments"].as_array().into_iter().flatten().filter_map(|c| Some(json!({"action": c["action"], "summary": c["summary"], "params": serde_json::from_str::<Value>(c["params"].as_str()?).ok()?}))).collect();
                cmd.params["reply"] = r.json["reply"].clone();
                cmd.params["attitude"] = r.json["attitude"].clone();
                cmd.params["pending"] = json!(pending);
            }
            Err(ni_llm::LlmError::None) => {}
            Err(e) => note = json!(e.to_string()),
        }
        let out = self.with_idle(|g| g.engine.execute(cmd))?;
        Ok(json!({"outcome": out, "note": note}))
    }

    pub fn translate_law(&self, actor: CountryId, text: &str) -> Result<Value, String> {
        let text: String = text.chars().take(4000).collect();
        let (lang, catalog, schema) = self.with(|g| Ok((g.meta.lang.clone(), ni_politics::law_catalog(&g.engine.world, &g.engine.data, actor, &g.meta.lang), ni_politics::law_schema(&g.engine.data))))?;
        let r = self.hub.ask(Task::Law, None, &prompts::law(&lang, &text, &catalog, &schema)).map_err(|e| e.to_string())?;
        self.with(|g| {
            let w = &g.engine.world;
            let (mut ops, mut unsupported) = (vec![], r.json["unsupported"].as_array().cloned().unwrap_or_default());
            for raw in r.json["ops"].as_array().into_iter().flatten() {
                match ni_politics::parse_op_in(w, actor, raw).and_then(|op| ni_core::laws::validate(w, &g.engine.data, actor, &[op])) { Ok(v) => ops.extend(v), Err(e) => unsupported.push(json!(e)) }
            }
            Ok(json!({"title": r.json["title"], "explanation": r.json["explanation"], "parts": ni_politics::parts(w, &g.engine.data, actor, &lang, &ops), "ops": ops, "described": ni_politics::describe_ops(w, &g.engine.data, &lang, &ops), "unsupported": unsupported, "text": text}))
        })
    }

    pub fn newspaper(self: &Arc<Self>, viewer: Viewer, date: Date) -> Result<Value, String> {
        let country = viewer.country.unwrap_or_default();
        let key = format!("{}-{}", country.0, date.0);
        if let Some(v) = self.press.lock().unwrap().get(&key) { return Ok(v.clone()); }
        let (issue, lang, name) = self.with(|g| Ok((ni_people::newspaper(&g.engine.world, &g.engine.ctx(), viewer, date, &g.meta.lang), g.meta.lang.clone(), g.engine.world.name(&g.engine.data, EntityRef::Country(country), &g.meta.lang))))?;
        self.press.lock().unwrap().insert(key.clone(), issue.clone());
        let arts: Vec<Value> = issue["articles"].as_array().into_iter().flatten().take(10).enumerate().map(|(i, a)| json!({"id": i, "outlet": a["outlet"], "slant": a["slant"], "section": a["section"], "title": a["title"], "facts": a["body"]})).collect();
        if self.hub.ready(Task::Press) && !arts.is_empty() {
            let me = self.clone();
            let mut better = issue.clone();
            std::thread::spawn(move || {
                let Ok(r) = me.hub.ask(Task::Press, None, &prompts::press(&lang, &name, &json!(arts))) else { return };
                for a in r.json["articles"].as_array().into_iter().flatten() {
                    let Some(slot) = a["id"].as_u64().and_then(|i| better["articles"].get_mut(i as usize)) else { continue };
                    if a["title"].as_str().is_some_and(|s| !s.trim().is_empty()) && a["body"].as_str().is_some_and(|s| !s.trim().is_empty()) { slot["title"] = a["title"].clone(); slot["body"] = a["body"].clone(); }
                }
                me.press.lock().unwrap().insert(key.clone(), better);
                me.push("press", json!({"key": key}));
            });
        }
        Ok(issue)
    }
}
