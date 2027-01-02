use crate::{content::Content, dialogue, editorial, game::*, grounds::{self, Ground}, laid, live::Tell, reader};
use ni_core::prelude::*;
use ni_llm::{Heard, Live, LlmError, Task, Turn, whole_items};
use std::{collections::BTreeMap, sync::{Arc, Mutex, MutexGuard, atomic::{AtomicU64, Ordering}}};

fn plainly(e: &LlmError) -> String {
    match e {
        LlmError::BadOutput(_) => "the model gave no usable articles".into(),
        LlmError::Network(_) => "there is no connection with the provider".into(),
        LlmError::Http(code, _) => format!("the provider answered with error {code}"),
        _ => e.to_string(),
    }
}

impl Shared {
    pub fn talk(&self, actor: CountryId, p: &Value) -> Result<Value, String> { self.talk_live(actor, p, &Tell::nobody()) }
    pub fn talk_live(&self, actor: CountryId, p: &Value, tell: &Tell) -> Result<Value, String> {
        let text: String = p["text"].as_str().ok_or("nothing was said")?.chars().take(2000).collect();
        let mut base = Command::new(actor, Source::Player, "people.talk", json!({"person": p["person"], "text": text, "laid": p["laid"].as_array().cloned().unwrap_or_default()}));
        let (who, lang, stem, heard_before, text, base, q) = self.with(|g| {
            if text.trim().is_empty() && !ni_people::files::table::of(&base).is_empty() { base.params["text"] = json!(g.engine.data.text(&g.meta.lang, "talk.lay")); }
            let text = base.params["text"].as_str().unwrap_or_default().to_string();
            let w = &g.engine.world;
            g.engine.preview(&base)?;
            let who = base.person(w, "person")?;
            let history: Vec<Turn> = w.talks.iter().rev().find(|t| t.country == actor && t.with == who && !t.closed).map(|t| t.lines.iter().map(|l| Turn { user: l.player, text: l.text.clone() }).collect()).unwrap_or_default();
            let before: String = history.iter().map(|t| format!("{} ", t.text)).collect();
            let table = laid::table(g, actor, who, &text, &base);
            base.params["figures"] = table.figures.clone();
            let q = self.hub.ready(Task::Talk).then(|| dialogue::asked(&g.engine, actor, who, &g.meta.lang, &history, &text, &table));
            Ok((who, g.meta.lang.clone(), Content::of(&g.engine.data).law.stem, before, text, base, q))
        })?;
        let mut cmd = base;
        let (mut note, mut refused, mut unfounded, mut by) = (Value::Null, vec![], vec![], "rules".to_string());
        if let Some((mut q, actions, report)) = q {
            let said = format!("{heard_before}{text}");
            let ground = Ground { report: &report, said: &said, known: report.to_string(), stem, spoken: true, broad: false };
            let told = Mutex::new((0usize, false));
            let hear = |h: Heard| {
                let mut told = told.lock().unwrap_or_else(|e| e.into_inner());
                let say = |step: &str, parts: &[grounds::Part]| (tell.say)("talk", json!({"person": p["person"], "step": step, "parts": parts.iter().map(|x| json!({"text": x.text, "kind": x.kind, "topics": []})).collect::<Vec<_>>()}));
                match h {
                    Heard::Asked => { *told = (0, false); say("asked", &[]); }
                    Heard::Thinking => if !told.1 { told.1 = true; say("thinking", &[]); },
                    Heard::Text(t) => {
                        let Some(v) = whole_items(t) else { return };
                        let parts = ground.all(&v["parts"]).0;
                        if parts.len() > told.0 { told.0 = parts.len(); say("speaking", &parts); }
                    }
                }
            };
            let live = Live { heard: &hear, stop: &tell.stop };
            let mut got = self.hub.ask_live(Task::Talk, &q, &live);
            if let Ok(r) = &got {
                let (good, bad) = ground.all(&r.json["parts"]);
                if !bad.is_empty() && good.iter().all(|x| x.kind == "speech") {
                    q.turns.push(Turn { user: false, text: r.json.to_string() });
                    q.turns.push(Turn { user: true, text: grounds::complaint(&bad) });
                    if let Ok(again) = self.hub.ask_live(Task::Talk, &q, &live) { if ground.all(&again.json["parts"]).1.len() < bad.len() { got = Ok(again); } }
                }
            }
            match got {
                Ok(r) => {
                    let (parts, bad) = ground.all(&r.json["parts"]);
                    unfounded = bad;
                    let heard = self.with(|g| Ok(dialogue::settle(&g.engine, actor, who, &lang, &text, &actions, &r.json)))?;
                    cmd.params["reply"] = json!(grounds::joined(&parts));
                    cmd.params["parts"] = self.with(|g| Ok(json!(parts.iter().map(|p| json!({"text": p.text, "kind": p.kind, "topics": p.facts.iter().filter_map(|f| dialogue::topic(&g.engine.data, f)).collect::<std::collections::BTreeSet<_>>()})).collect::<Vec<_>>())))?;
                    if !heard.offered.is_null() { cmd.params["offered"] = heard.offered.clone(); }
                    cmd.params["attitude"] = r.json["attitude"].clone();
                    cmd.params["pending"] = json!(heard.pending);
                    refused = heard.refused;
                    by = r.provider;
                }
                Err(LlmError::Stopped) => return Err(LlmError::Stopped.to_string()),
                Err(e) => note = json!(e.to_string()),
            }
        }
        if cmd.params["reply"].is_null() {
            let (item, terms) = self.with(|g| Ok((dialogue::ultimatum(&g.engine, actor, who, &lang, &text).or_else(|| dialogue::vow(&g.engine, actor, who, &lang, &text)), dialogue::terms(&g.engine, actor, who, &lang, &text))))?;
            if let Some(x) = item { cmd.params["pending"] = json!([x]); }
            if let Some(x) = terms.filter(|_| ni_people::files::table::of(&cmd).is_empty()) { cmd.params["reply"] = json!(x); }
        }
        let out = self.carry_out(cmd, tell)?;
        Ok(json!({"outcome": out, "note": note, "refused": refused, "unfounded": unfounded, "by": by}))
    }

    pub fn translate_law(&self, actor: CountryId, text: &str) -> Result<Value, String> { self.translate_law_live(actor, text, &Tell::nobody()) }
    pub fn translate_law_live(&self, actor: CountryId, text: &str, tell: &Tell) -> Result<Value, String> {
        let (lang, text, rounds, mut q) = self.with(|g| {
            let r = &Content::of(&g.engine.data).law;
            let text: String = text.chars().take(r.letters).collect();
            if text.trim().is_empty() { return Err("enter the text".into()); }
            Ok((g.meta.lang.clone(), text.clone(), r.rounds, if self.hub.ready(Task::Law) { Some(reader::question(&g.engine, actor, &g.meta.lang, &text)) } else { None }))
        })?;
        let (mut best, mut trouble): (Option<(reader::Reading, String)>, Option<String>) = (None, None);
        for round in 0..rounds {
            let Some(q) = q.as_mut() else { break };
            let told = Mutex::new((0usize, false));
            let say = |step: &str, changes: Value| (tell.say)("law", json!({"step": step, "round": round, "changes": changes}));
            let hear = |h: Heard| {
                let mut told = told.lock().unwrap_or_else(|e| e.into_inner());
                match h {
                    Heard::Asked => { *told = (0, false); say("asked", json!([])); }
                    Heard::Thinking => if !told.1 { told.1 = true; say("thinking", json!([])); },
                    Heard::Text(t) => {
                        let changes: Vec<Value> = whole_items(t).iter().flat_map(|v| v["changes"].as_array().cloned().unwrap_or_default()).map(|x| x["quote"].clone()).collect();
                        if changes.len() > told.0 { told.0 = changes.len(); say("writing", json!(changes)); }
                    }
                }
            };
            let r = match self.hub.ask_live(Task::Law, q, &Live { heard: &hear, stop: &tell.stop }) { Ok(r) => r, Err(LlmError::Stopped) => return Err(LlmError::Stopped.to_string()), Err(e) => { trouble = Some(e.to_string()); break; } };
            say("weighing", r.json["changes"].as_array().into_iter().flatten().map(|x| x["quote"].clone()).collect());
            let read = self.with(|g| Ok(reader::interpret(&g.engine, actor, &lang, &text, &r.json)))?;
            if round + 1 < rounds && !read.faults.is_empty() { q.turns.push(Turn { user: false, text: r.json.to_string() }); q.turns.push(Turn { user: true, text: reader::complaint(&read.faults) }); }
            let done = read.faults.is_empty();
            if best.as_ref().is_none_or(|b| read.faults.len() < b.0.faults.len()) { best = Some((read, r.provider)); }
            if done { break; }
        }
        self.with(|g| Ok(match &best { Some((r, by)) => reader::shown(&g.engine, actor, &lang, &text, r, by), None => reader::by_rules(&g.engine, actor, &lang, &text, trouble.clone())? }))
    }

    pub fn papers(&self) -> MutexGuard<'_, BTreeMap<String, Value>> { self.press.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn reprint(&self) { self.papers().retain(|_, v| v["writing"] != 0 || v["articles"].as_array().into_iter().flatten().any(|a| !a["written_by"].is_null())); }
    pub fn newspaper(self: &Arc<Self>, viewer: Viewer, date: Date) -> Result<Value, String> {
        let country = viewer.country.unwrap_or_default();
        let key = format!("{}-{}", country.0, date.0);
        if let Some(v) = self.papers().get(&key) { return Ok(v.clone()); }
        let (mut issue, sheets, known, stem) = self.with(|g| {
            let mut issue = ni_people::newspaper(&g.engine.world, &g.engine.ctx(), viewer, date, &g.meta.lang);
            if date.0 < g.meta.start * 12 && g.engine.world.date.0 == g.meta.start * 12 && country.i() < g.engine.world.countries.len() {
                issue["articles"] = json!(crate::guide::opening::articles(g, viewer, country, &g.meta.lang));
                issue["opening"] = json!(true);
                return Ok((issue, vec![], Default::default(), Content::of(&g.engine.data).law.stem));
            }
            let (sheets, known) = if self.hub.ready(Task::Press) { editorial::sheets(&g.engine, country, &g.meta.lang, &issue) } else { Default::default() };
            Ok((issue, sheets, known, Content::of(&g.engine.data).law.stem))
        })?;
        static PRINTS: AtomicU64 = AtomicU64::new(0);
        let print = json!(PRINTS.fetch_add(1, Ordering::Relaxed));
        issue["print"] = print.clone();
        issue["writing"] = json!(sheets.len());
        self.papers().insert(key.clone(), issue.clone());
        let known = Arc::new(known);
        for sheet in sheets {
            let (me, key, known, print) = (self.clone(), key.clone(), known.clone(), print.clone());
            std::thread::spawn(move || {
                let answer = me.hub.ask(Task::Press, None, &sheet.question);
                if let Some(slot) = me.papers().get_mut(&key).filter(|x| x["print"] == print) {
                    slot["writing"] = json!(slot["writing"].as_u64().unwrap_or(0).saturating_sub(1));
                    let failed = match &answer { Ok(r) if editorial::take(slot, &sheet, &known, &r.json, &r.provider, stem) > 0 => None, Ok(_) => Some(LlmError::BadOutput("no article rests on the facts".into())), Err(e) => Some(e.clone()) };
                    if let Some(e) = failed { slot["note"] = json!(plainly(&e)); slot["why"] = json!(e.to_string()); }
                }
                me.push("press", json!({"key": key}));
            });
        }
        Ok(issue)
    }
}
