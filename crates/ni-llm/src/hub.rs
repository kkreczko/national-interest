use crate::{config::*, local::LocalServer, prompts, providers::Http};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt, path::PathBuf, sync::{Condvar, Mutex}, time::{Duration, Instant}};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum LlmError {
    None, NoKey, BadKey, NoCredit, RateLimited, Timeout, Refused, Budget, Network(String), Http(u16, String), BadOutput(String), Recorded(String, String) }
impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::None => write!(f, "no model configured"), Self::NoKey => write!(f, "no API key"), Self::BadKey => write!(f, "key rejected"),
            Self::NoCredit => write!(f, "no credit left on the provider account"), Self::RateLimited => write!(f, "too many requests"), Self::Timeout => write!(f, "timed out"),
            Self::Refused => write!(f, "the model refused"), Self::Budget => write!(f, "the monthly spending limit is used up"), Self::Network(e) => write!(f, "network: {e}"),
            Self::Http(c, e) => write!(f, "error {c}: {e}"), Self::BadOutput(e) => write!(f, "invalid reply: {e}"), Self::Recorded(_, e) => write!(f, "{e}"),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Turn { pub user: bool, pub text: String }
#[derive(Clone, Debug)]
pub struct Request { pub system: String, pub turns: Vec<Turn>, pub schema: Option<Value>, pub max_tokens: u32,
    pub hard: bool }
#[derive(Clone, Debug)]
pub struct Reply { pub text: String, pub json: Value, pub provider: String }

const PAUSES: [u64; 2] = [2, 6];
#[derive(Default)]
struct Gate { doors: Mutex<BTreeMap<String, (usize, f64)>>, moved: Condvar }
impl Gate {
    fn enter(&self, p: &Provider) {
        let mut d = self.doors.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let most = p.at_once() as f64;
            let x = d.entry(p.id.clone()).or_insert((0, most));
            x.1 = x.1.min(most);
            if x.0 < x.1 as usize { x.0 += 1; return; }
            d = self.moved.wait(d).unwrap_or_else(|e| e.into_inner());
        }
    }
    fn leave(&self, p: &Provider, crowded: bool) {
        let mut d = self.doors.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = d.get_mut(&p.id) {
            x.0 = x.0.saturating_sub(1);
            x.1 = if crowded { (x.1 / 2.0).max(1.0) } else { (x.1 + 1.0 / x.1).min(p.at_once() as f64) };
        }
        self.moved.notify_all();
    }
}
struct Pass<'a> { gate: &'a Gate, p: &'a Provider, crowded: bool }
impl Drop for Pass<'_> { fn drop(&mut self) { self.gate.leave(self.p, self.crowded); } }
#[derive(Clone, Debug, PartialEq)]
pub struct Speed { pub provider: String, pub at_once: usize, pub mean: f64, pub slow: f64, pub answers: usize }
const LAST: usize = 40;
pub struct Hub { recent: Mutex<BTreeMap<String, std::collections::VecDeque<f64>>>, gate: Gate, store: Store, config: Mutex<Config>, usage: Mutex<Usage>, http: Http, pub local: LocalServer }

fn plain(s: &str) -> String {
    s.split('¤').enumerate().map(|(i, x)| if i % 2 == 1 { format!("{x} million USD") } else { x.to_string() }).collect()
}

fn this_month() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mp = (5 * (doe - (365 * yoe + yoe / 4 - yoe / 100)) + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}-{m:02}", yoe + era * 400 + i64::from(m <= 2))
}

impl Hub {
    pub fn open(dir: PathBuf) -> Self {
        let store = Store::new(dir);
        let config = store.config();
        let local = LocalServer::new(store.dir().join("local"));
        Hub { recent: Default::default(), gate: Gate::default(), usage: Mutex::new(store.usage()), config: Mutex::new(config), http: Http::new(Duration::from_secs(180)), local, store }
    }
    pub fn config(&self) -> Config { self.config.lock().unwrap().clone() }
    pub fn set_config(&self, c: Config) -> Result<(), String> { self.store.save_config(&c)?; *self.config.lock().unwrap() = c; Ok(()) }
    pub fn set_key(&self, id: &str, key: &str) -> Result<(), String> { self.store.set_key(id, key) }

    pub fn describe(&self) -> Value {
        let c = self.config();
        let u = self.current_usage();
        json!({"presets": presets(), "config": c, "keys": presets().iter().chain(&c.providers).filter(|p| self.store.key(&p.id).is_some()).map(|p| p.id.clone()).collect::<std::collections::BTreeSet<_>>(),
            "usage": u, "local": self.local.describe(&c.local), "ready": Task::ALL.map(|t| (serde_json::to_value(t).unwrap_or_default(), self.ready(t))), "at_once": AT_ONCE})
    }
    fn current_usage(&self) -> Usage {
        let mut u = self.usage.lock().unwrap();
        let m = this_month();
        if u.month != m { *u = Usage { month: m, ..Default::default() }; }
        u.clone()
    }
    pub fn test(&self, p: &Provider) -> Result<Vec<String>, LlmError> {
        let key = self.store.key(&p.id);
        if p.needs_key && key.is_none() { return Err(LlmError::NoKey); }
        self.http.models(p, key.as_deref())
    }
    fn order(&self, task: Task, small: bool) -> Vec<Provider> {
        let c = self.config.lock().unwrap();
        let usable = |p: &&Provider| !p.model.is_empty() && (!p.needs_key || self.store.key(&p.id).is_some());
        let mut v: Vec<Provider> = match c.small.get(&task).filter(|v| small && !v.is_empty()).or(c.assign.get(&task)) {
            Some(ids) if !ids.is_empty() => ids.iter().filter_map(|id| c.providers.iter().find(|p| p.id == *id)).filter(usable).cloned().collect(),
            _ => c.providers.iter().filter(usable).cloned().collect(),
        };
        if c.local.enabled && self.local.running() && !v.iter().any(|p| p.id == LOCAL_ID) {
            v.push(Provider { id: LOCAL_ID.into(), label: "local".into(), kind: Kind::OpenAi, base_url: format!("http://127.0.0.1:{}/v1", c.local.port), model: "local".into(), price_in: 0.0, price_out: 0.0, price_cached: None, needs_key: false, at_once: None });
        }
        v
    }
    pub fn first(&self, task: Task) -> Option<String> { self.order(task, false).first().map(|p| p.id.clone()) }
    pub fn ready(&self, task: Task) -> bool { !self.order(task, false).is_empty() }
    pub fn hands(&self) -> usize {
        let all: BTreeMap<String, usize> = Task::DECIDING.iter().flat_map(|t| [false, true].map(|s| self.order(*t, s).into_iter().next())).flatten().map(|p| { let n = p.at_once(); (p.id, n) }).collect();
        all.values().sum::<usize>().max(1)
    }
    fn spent_out(&self, p: &Provider) -> bool { p.id != LOCAL_ID && self.current_usage().usd >= self.config.lock().unwrap().monthly_limit_usd }
    pub fn can_pay(&self, task: Task) -> Result<(), LlmError> {
        let order: Vec<Provider> = [self.order(task, false), self.order(task, true)].concat();
        if order.is_empty() { Err(LlmError::None) } else if order.iter().all(|p| self.spent_out(p)) { Err(LlmError::Budget) } else { Ok(()) }
    }
    pub fn quote(&self, task: Task, small: bool) -> Option<Provider> { self.order(task, small).into_iter().next() }
    pub fn purse(&self) -> (f64, f64) { (self.config.lock().unwrap().monthly_limit_usd, self.current_usage().usd) }
    pub fn cap_mark(&self) -> String { format!("{} {}", this_month(), self.purse().0) }
    pub fn mean(&self, task: Task) -> Option<(f64, f64, u64)> { self.current_usage().by_task.get(&task).filter(|t| t.2 > 0).map(|t| (t.0 as f64 / t.2 as f64, t.1 as f64 / t.2 as f64, t.2)) }

    pub fn seconds(&self, task: Task) -> Option<f64> { self.current_usage().took.get(&task).filter(|t| t.1 > 0).map(|t| t.0 / t.1 as f64) }

    pub fn speed(&self, task: Task, small: bool, prefer: Option<&str>, usual: f64) -> Option<Speed> {
        let order = self.order(task, small);
        let p = order.iter().find(|p| prefer == Some(p.id.as_str())).or(order.first())?;
        let at_once = self.gate.doors.lock().unwrap_or_else(|e| e.into_inner()).get(&p.id).map_or(p.at_once(), |d| (d.1 as usize).clamp(1, p.at_once()));
        let mut took: Vec<f64> = self.recent.lock().unwrap_or_else(|e| e.into_inner()).get(&p.id).map(|v| v.iter().copied().collect()).unwrap_or_default();
        took.sort_by(f64::total_cmp);
        let (mean, slow) = if took.is_empty() { let m = self.seconds(task).unwrap_or(usual); (m, m) } else { (took.iter().sum::<f64>() / took.len() as f64, took[(took.len() * 9).div_ceil(10) - 1]) };
        Some(Speed { provider: p.id.clone(), at_once, mean, slow, answers: took.len() })
    }
    fn timed(&self, p: &Provider, seconds: f64) {
        let mut r = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        let v = r.entry(p.id.clone()).or_default();
        v.push_back(seconds);
        if v.len() > LAST { v.pop_front(); }
    }

    pub fn ask(&self, task: Task, prefer: Option<&str>, q: &Request) -> Result<Reply, LlmError> { self.ask_for(task, false, prefer, q) }
    pub fn ask_for(&self, task: Task, small: bool, prefer: Option<&str>, q: &Request) -> Result<Reply, LlmError> {
        let mut q = q.clone();
        q.system = plain(&q.system);
        for t in &mut q.turns { t.text = plain(&t.text); }
        let q = &q;
        let mut order = self.order(task, small);
        let queued = Task::DECIDING.contains(&task);
        if let Some(id) = prefer { order.sort_by_key(|p| p.id != id); }
        let mut last = LlmError::None;
        let ends = order.len();
        for (n, p) in order.into_iter().enumerate() {
            let mut said: Option<(String, String)> = None;
            for attempt in 0..3 {
                if self.spent_out(&p) { last = LlmError::Budget; break; }
                let mut q = q.clone();
                if let Some((text, why)) = &said { q.turns.extend([Turn { user: false, text: text.clone() }, Turn { user: true, text: prompts::again(why) }]); }
                let mut pass = queued.then(|| { self.gate.enter(&p); Pass { gate: &self.gate, p: &p, crowded: false } });
                let began = Instant::now();
                let got = self.http.ask(&p, self.store.key(&p.id).as_deref(), &q, true);
                if let (Some(x), Err(LlmError::RateLimited)) = (&mut pass, &got) { x.crowded = true; }
                drop(pass);
                if queued && matches!(got, Ok(_) | Err(LlmError::Timeout)) { self.timed(&p, began.elapsed().as_secs_f64()); }
                let error = match got {
                    Ok(r) => {
                        self.account(task, &p, &r.tokens, began.elapsed().as_secs_f64());
                        match r.text.and_then(|text| decode(&text, q.schema.as_ref()).map_err(|e| { said = Some((text.clone(), e.clone())); LlmError::BadOutput(e) }).map(|json| (text, json))) {
                            Ok((text, json)) => return Ok(Reply { text, json, provider: p.id.clone() }),
                            Err(e) => e,
                        }
                    }
                    Err(e) => e,
                };
                said = said.filter(|s| !s.0.trim().is_empty());
                let wait = match &error {
                    LlmError::BadOutput(_) | LlmError::Timeout if attempt == 0 => Some(0),
                    LlmError::RateLimited | LlmError::Http(500..=599, _) if n + 1 == ends || attempt == 0 && error == LlmError::RateLimited => PAUSES.get(attempt).copied(),
                    _ => None,
                };
                last = error;
                let Some(s) = wait else { break };
                std::thread::sleep(Duration::from_secs(s));
            }
        }
        Err(last)
    }
    fn account(&self, task: Task, p: &Provider, t: &Tokens, seconds: f64) {
        let (tin, tout, usd) = (t.input, t.output, p.cost(t));
        self.current_usage();
        let mut u = self.usage.lock().unwrap();
        u.usd += usd;
        *u.usd_by_task.entry(task).or_default() += usd;
        let e = u.cached.entry(task).or_default();
        *e = (e.0 + t.read, e.1 + t.written);
        let e = u.by_provider.entry(p.id.clone()).or_default();
        *e = (e.0 + tin, e.1 + tout, e.2 + 1);
        let e = u.by_task.entry(task).or_default();
        *e = (e.0 + tin, e.1 + tout, e.2 + 1);
        let e = u.took.entry(task).or_default();
        *e = (e.0 + seconds, e.1 + 1);
        let _ = self.store.save_usage(&u);
    }
}

pub fn decode(text: &str, schema: Option<&Value>) -> Result<Value, String> {
    let Some(s) = schema else { return if text.trim().is_empty() { Err("empty reply".into()) } else { Ok(Value::Null) } };
    let start = text.find('{').ok_or("no JSON")?;
    let end = text.rfind('}').filter(|e| *e > start).ok_or("no JSON")?;
    let v: Value = serde_json::from_str(&text[start..=end]).map_err(|e| e.to_string())?;
    check(&v, s, s, "")?;
    Ok(v)
}
fn check(v: &Value, s: &Value, root: &Value, at: &str) -> Result<(), String> {
    if let Some(r) = s["$ref"].as_str() { return check(v, root.pointer(r.trim_start_matches('#')).ok_or(format!("{at}: no such definition {r}"))?, root, at); }
    if let Some(any) = s["anyOf"].as_array() {
        let named = |b: &&Value| b["properties"].as_object().is_some_and(|p| p.iter().any(|(k, x)| x["enum"].as_array().is_some_and(|e| e.len() == 1 && Some(&e[0]) == v.get(k))));
        if let Some(b) = any.iter().find(named) { return check(v, b, root, at); }
        return if any.iter().any(|b| check(v, b, root, at).is_ok()) { Ok(()) } else { Err(format!("{at}: fits none of the forms allowed")) };
    }
    let types: Vec<&str> = match &s["type"] { Value::String(t) => vec![t], Value::Array(a) => a.iter().filter_map(Value::as_str).collect(), _ => vec![] };
    let ok = types.is_empty() || types.iter().any(|t| match *t { "object" => v.is_object(), "array" => v.is_array(), "string" => v.is_string(), "integer" => v.is_i64() || v.is_u64(), "number" => v.is_number(), "boolean" => v.is_boolean(), "null" => v.is_null(), _ => false });
    if !ok { return Err(format!("{at}: expected {types:?}")); }
    if let Some(e) = s["enum"].as_array() { if !e.contains(v) { return Err(format!("{at}: value not on the list")); } }
    if let (Some(o), Some(props)) = (v.as_object(), s["properties"].as_object()) {
        for r in s["required"].as_array().into_iter().flatten().filter_map(Value::as_str) { if !o.contains_key(r) { return Err(format!("{at}/{r}: missing field")); } }
        for (k, x) in o { if let Some(p) = props.get(k) { check(x, p, root, &format!("{at}/{k}"))?; } }
    }
    if let Some(a) = v.as_array() { for (i, x) in a.iter().enumerate() { check(x, &s["items"], root, &format!("{at}/{i}"))?; } }
    Ok(())
}
