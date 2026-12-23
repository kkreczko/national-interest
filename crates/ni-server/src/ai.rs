//! Most między modelem językowym a grą. Model nigdy nie zmienia świata sam:
//! jego odpowiedź staje się poleceniem, które silnik sprawdza i zapisuje w dzienniku.
use crate::game::*;
use ni_core::prelude::*;
use ni_llm::{Hub, Task, Turn, prompts};
use std::{collections::BTreeMap, sync::{Arc, Condvar, Mutex}, time::{Duration, Instant}};

/// Co ile miesięcy decyduje państwo prowadzone przez model. Między decyzjami realizuje swój plan.
const EVERY: i32 = 3;
const MAX_MOVES: usize = 4;
const PATIENCE: Duration = Duration::from_secs(90);

type Plan = Result<Vec<Command>, String>;
#[derive(Default)]
pub struct Plans { inner: Arc<(Mutex<Inner>, Condvar)> }
#[derive(Default)]
struct Inner { epoch: u64, by_country: BTreeMap<(CountryId, Date), Option<Plan>> }
impl Plans { pub fn clear(&self) { let mut i = self.inner.0.lock().unwrap(); i.epoch += 1; i.by_country.clear(); } }

fn due(g: &Game) -> Vec<(CountryId, String)> {
    let d = g.engine.world.date;
    g.engine.world.countries.iter().filter_map(|c| match &c.controller { Controller::Llm { profile } if (d.0 + c.id.0 as i32) % EVERY == 0 => Some((c.id, profile.clone())), _ => None }).collect()
}
/// Zapytanie do modelu z wiedzą i ruchami danego państwa.
fn question(e: &Engine, c: CountryId, lang: &str) -> (ni_llm::Request, Vec<Candidate>) {
    let w = &e.world;
    let mut opts = e.candidates(c);
    let total = |x: &Candidate| x.value.values().map(|v| v.abs()).sum::<f64>();
    opts.sort_by(|a, b| total(b).total_cmp(&total(a)));
    opts.truncate(40);
    let list: Vec<Value> = opts.iter().enumerate().map(|(i, o)| {
        let cost = e.preview(&Command::new(c, Source::Llm, &o.action, o.params.clone())).map(|p| p.cost).unwrap_or_default();
        json!({"option": i, "move": w.render(&e.data, lang, &o.key, &o.args), "capital": cost.capital.round(), "money_m": cost.money.round(), "covert": cost.covert.round()})
    }).collect();
    let name = w.name(&e.data, EntityRef::Country(c), lang);
    (prompts::nation(lang, &name, &ni_nations::briefing(w, &e.ctx(), c), &json!(list), MAX_MOVES), opts)
}
fn read_plan(c: CountryId, opts: &[Candidate], v: &Value) -> Vec<Command> {
    let mut seen = vec![];
    v["choices"].as_array().into_iter().flatten().filter_map(|x| {
        let i = x["option"].as_u64()? as usize;
        if seen.contains(&i) || seen.len() >= MAX_MOVES { return None; }
        seen.push(i);
        let o = opts.get(i)?;
        let mut p = o.params.clone();
        if let Some(m) = p.as_object_mut() { m.insert("_reason".into(), x["reason"].clone()); }
        Some(Command::new(c, Source::Llm, &o.action, p))
    }).collect()
}
/// Wersja bez wątków dla trybu wsadowego i porównań.
pub fn decide_now(hub: &Hub, e: &Engine, c: CountryId, profile: &str) -> Plan {
    let (q, opts) = question(e, c, &e.world.settings.lang);
    hub.ask(Task::Nation, Some(profile), &q).map(|r| read_plan(c, &opts, &r.json)).map_err(|x| x.to_string())
}

impl Shared {
    /// Zaczyna pytać model, gdy gracz jeszcze planuje, więc koniec tury zwykle nie czeka.
    pub fn plan_ahead(&self, g: &Game) {
        for (c, profile) in due(g) {
            let key = (c, g.engine.world.date);
            let epoch = {
                let mut i = self.plans.inner.0.lock().unwrap();
                if i.by_country.contains_key(&key) { continue; }
                i.by_country.insert(key, None);
                i.epoch
            };
            let (q, opts) = question(&g.engine, c, &g.meta.lang);
            let inner = self.plans.inner.clone();
            let hub = self.hub.clone();
            std::thread::spawn(move || {
                let r = hub.ask(Task::Nation, Some(&profile), &q).map(|r| read_plan(c, &opts, &r.json)).map_err(|e| e.to_string());
                let mut i = inner.0.lock().unwrap();
                if i.epoch == epoch { i.by_country.insert(key, Some(r)); }
                inner.1.notify_all();
            });
        }
    }
    /// Czeka (bez blokady świata) na odpowiedzi potrzebne w tym miesiącu.
    pub fn await_plans(&self) {
        let Ok(keys) = self.with(|g| { self.plan_ahead(g); Ok(due(g).into_iter().map(|(c, _)| (c, g.engine.world.date)).collect::<Vec<_>>()) }) else { return };
        if keys.is_empty() { return; }
        let until = Instant::now() + PATIENCE;
        let mut i = self.plans.inner.0.lock().unwrap();
        while keys.iter().any(|k| matches!(i.by_country.get(k), Some(None))) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            i = self.plans.inner.1.wait_timeout(i, left).unwrap().0;
        }
    }
    /// Wykonuje gotowe plany; zwraca państwa, za które w tym miesiącu zdecyduje algorytm.
    pub fn apply_plans(&self, g: &mut Game) -> Vec<CountryId> {
        let date = g.engine.world.date;
        let mut fallback = vec![];
        for (c, _) in due(g) {
            match self.plans.inner.0.lock().unwrap().by_country.remove(&(c, date)) {
                Some(Some(Ok(cmds))) => for cmd in cmds { if let Err(e) = g.engine.execute(cmd.clone()) { self.push("ai_log", json!({"country": c, "action": cmd.action, "error": e})); } },
                other => { fallback.push(c); if let Some(Some(Err(e))) = other { self.push("ai_log", json!({"country": c, "error": e})); } }
            }
        }
        self.plans.inner.0.lock().unwrap().by_country.retain(|(_, d), _| *d >= date);
        fallback
    }

    /// Wypowiedź gracza do postaci. Bez modelu odpowiada szablon z `ni-people`.
    pub fn talk(&self, actor: CountryId, p: &Value) -> Result<Value, String> {
        let text: String = p["text"].as_str().ok_or("pusta wypowiedź")?.chars().take(2000).collect();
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

    /// Tekst ustawy → operacje do zatwierdzenia przez gracza. Niczego jeszcze nie zmienia.
    pub fn translate_law(&self, actor: CountryId, text: &str) -> Result<Value, String> {
        let text: String = text.chars().take(4000).collect();
        let (lang, catalog, schema) = self.with(|g| Ok((g.meta.lang.clone(), ni_politics::law_catalog(&g.engine.world, &g.engine.data, actor, &g.meta.lang), ni_politics::law_schema(&g.engine.data))))?;
        let r = self.hub.ask(Task::Law, None, &prompts::law(&lang, &text, &catalog, &schema)).map_err(|e| e.to_string())?;
        self.with(|g| {
            let w = &g.engine.world;
            let (mut ops, mut unsupported) = (vec![], r.json["unsupported"].as_array().cloned().unwrap_or_default());
            for raw in r.json["ops"].as_array().into_iter().flatten() {
                // Każdą operację sprawdzamy osobno, żeby jeden błąd modelu nie skreślił całej ustawy.
                match ni_politics::parse_op(raw).and_then(|op| laws::validate(w, &g.engine.data, actor, &[op])) { Ok(v) => ops.extend(v), Err(e) => unsupported.push(json!(e)) }
            }
            Ok(json!({"title": r.json["title"], "explanation": r.json["explanation"], "ops": ops, "described": ni_politics::describe_ops(w, &g.engine.data, &lang, &ops), "unsupported": unsupported, "text": text}))
        })
    }

    /// Gazeta miesiąca. Wersja z szablonów wraca od razu, redakcja modelu przychodzi powiadomieniem `press`.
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
