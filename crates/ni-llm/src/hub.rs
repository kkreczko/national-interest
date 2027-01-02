use crate::{catalogue::*, config::*, local::LocalServer, prompts, live::Live, providers::{CUT, Http, Ways}};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt, path::PathBuf, sync::{Condvar, Mutex}, time::{Duration, Instant}};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum LlmError {
    None, NoKey, BadKey, NoModel, NoCredit, RateLimited, Timeout, Refused, Budget, Stopped, Network(String), Http(u16, String), BadOutput(String), Recorded(String, String) }
impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::None => write!(f, "no model configured"), Self::NoKey => write!(f, "no API key"), Self::BadKey => write!(f, "key rejected"), Self::NoModel => write!(f, "the provider has no such model"),
            Self::NoCredit => write!(f, "no credit left on the provider account"), Self::RateLimited => write!(f, "too many requests"), Self::Timeout => write!(f, "timed out"),
            Self::Refused => write!(f, "the model refused"), Self::Budget => write!(f, "the monthly spending limit is used up"), Self::Stopped => write!(f, "stopped by the player"), Self::Network(e) => write!(f, "network: {e}"),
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
struct Gate { doors: Mutex<BTreeMap<String, (usize, f64, u64)>>, moved: Condvar }
impl Gate {
    fn enter(&self, p: &Provider) {
        let mut d = self.doors.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let most = p.at_once() as f64;
            let x = d.entry(p.id.clone()).or_insert((0, most, 0));
            x.1 = x.1.min(most);
            if x.0 < x.1 as usize { x.0 += 1; return; }
            d = self.moved.wait(d).unwrap_or_else(|e| e.into_inner());
        }
    }
    fn leave(&self, p: &Provider, crowded: bool) {
        let mut d = self.doors.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = d.get_mut(&p.id) {
            x.0 = x.0.saturating_sub(1);
            x.2 += u64::from(!crowded);
            x.1 = if crowded { (x.1 / 2.0).max(1.0) } else { (x.1 + 1.0 / x.1).min(p.at_once() as f64) };
        }
        self.moved.notify_all();
    }
    fn give_way(&self, p: &Provider) -> bool {
        let mut d = self.doors.lock().unwrap_or_else(|e| e.into_inner());
        let Some(at) = d.get(&p.id).filter(|x| x.0 > 0).map(|x| x.2) else { return false };
        while d.get(&p.id).is_some_and(|x| x.0 > 0 && x.2 == at) { d = self.moved.wait(d).unwrap_or_else(|e| e.into_inner()); }
        true
    }
}
struct Pass<'a> { gate: &'a Gate, p: &'a Provider, crowded: bool }
impl Drop for Pass<'_> { fn drop(&mut self) { self.gate.leave(self.p, self.crowded); } }
#[derive(Clone, Debug, PartialEq)]
pub struct Speed { pub provider: String, pub at_once: usize, pub mean: f64, pub slow: f64, pub answers: usize }
const LAST: usize = 40;
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Test { pub verdict: &'static str, pub detail: String, pub model: String, pub models: Vec<Model>, pub at: u64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct List { pub at: u64, pub models: Vec<Model> }
fn verdict(e: &LlmError) -> &'static str {
    match e {
        LlmError::NoKey | LlmError::None => "no_key", LlmError::BadKey => "key", LlmError::NoModel => "model", LlmError::NoCredit => "credit", LlmError::RateLimited => "busy",
        LlmError::Timeout | LlmError::Network(_) => "silence", LlmError::Refused | LlmError::BadOutput(_) => "accepted", _ => "other",
    }
}
impl LlmError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::None => "no_model", Self::NoKey => "no_key", Self::BadKey => "key", Self::NoModel => "model", Self::NoCredit => "credit", Self::RateLimited => "busy", Self::Timeout => "time", Self::Refused => "refused",
            Self::Budget => "budget", Self::Stopped => "stopped", Self::Network(_) => "network", Self::Http(..) => "error", Self::BadOutput(e) if e == CUT => "cut", Self::BadOutput(_) => "answer", Self::Recorded(..) => "recorded",
        }
    }
}
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub struct Hub { recent: Mutex<BTreeMap<String, std::collections::VecDeque<f64>>>, gate: Gate, desk: Gate, store: Store, config: Mutex<Config>, usage: Mutex<Usage>, http: Http, tested: Mutex<BTreeMap<String, Test>>, lists: Mutex<BTreeMap<String, List>>, pub local: LocalServer }

fn plain(s: &str) -> String {
    s.split('¤').enumerate().map(|(i, x)| if i % 2 == 1 { format!("{x} million USD") } else { x.to_string() }).collect()
}

fn this_month() -> String {
    let days = (now() / 86400) as i64;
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
        let mut config = store.config();
        for p in &mut config.providers { if p.model.is_empty() { if let Some(x) = presets().into_iter().find(|x| x.id == p.id) { (p.model, p.price_in, p.price_out, p.price_cached) = (x.model, x.price_in, x.price_out, x.price_cached); } } }
        let local = LocalServer::new(store.dir().join("local"));
        Hub { recent: Default::default(), tested: Default::default(), lists: Default::default(), gate: Gate::default(), desk: Gate::default(), usage: Mutex::new(store.usage()), config: Mutex::new(config), http: Http::new(Duration::from_secs(catalogue().patience.player_seconds)), local, store }
    }
    pub fn config(&self) -> Config { self.config.lock().unwrap().clone() }
    pub fn set_config(&self, c: Config) -> Result<(), String> { self.store.save_config(&c)?; *self.config.lock().unwrap() = c; Ok(()) }
    pub fn set_key(&self, id: &str, key: &str) -> Result<(), String> { self.store.set_key(id, key) }

    pub fn describe(&self) -> Value {
        let c = self.config();
        let u = self.current_usage();
        json!({"presets": presets(), "config": c, "keys": presets().iter().chain(&c.providers).filter(|p| self.store.key(&p.id).is_some()).map(|p| p.id.clone()).collect::<std::collections::BTreeSet<_>>(),
            "usage": u, "local": self.local.describe(&c.local), "ready": Task::ALL.map(|t| (serde_json::to_value(t).unwrap_or_default(), self.ready(t))), "at_once": AT_ONCE, "desks": self.desks(), "work": self.work(), "catalogue": catalogue()})
    }
    fn current_usage(&self) -> Usage {
        let mut u = self.usage.lock().unwrap();
        let m = this_month();
        if u.month != m { *u = Usage { month: m, ..Default::default() }; }
        u.clone()
    }
    pub fn desks(&self) -> Value {
        let (c, tested, lists, accepted) = (self.config(), self.tested.lock().unwrap(), self.lists.lock().unwrap(), self.store.accepted());
        presets().iter().chain(&c.providers).map(|p| {
            (p.id.clone(), json!({"key": self.store.key(&p.id).is_some(), "accepted": accepted.get(&p.id), "tested": tested.get(&p.id), "list": lists.get(&p.id)}))
        }).collect::<serde_json::Map<_, _>>().into()
    }
    pub fn test(&self, p: &Provider, key: Option<&str>) -> Result<Test, String> {
        let given = key.map(str::trim).filter(|k| !k.is_empty());
        let mut t = Test { model: p.model.clone(), at: now(), ..Test::default() };
        if given.is_some_and(|k| !k.chars().all(|c| c == ' ' || c.is_ascii_graphic())) { t.verdict = "unsendable"; return Ok(t); }
        let used = given.map(str::to_string).or_else(|| self.store.key(&p.id));
        let said = if p.needs_key && used.is_none() { Err(LlmError::NoKey) } else { self.try_out(p, used.as_deref(), &mut t.models) };
        t.verdict = said.as_ref().err().map_or("accepted", verdict);
        if let Err(LlmError::Http(_, why)) = &said { t.detail = match &used { Some(k) => why.replace(k.as_str(), "…"), None => why.clone() }; }
        if let (Some(k), true) = (given, t.verdict != "key") { self.store.set_key(&p.id, k)?; }
        if t.verdict == "accepted" {
            self.store.accept(&p.id, t.at)?;
            self.take(p, &t.models)?;
        } else if catalogue().of(&p.id).is_none() { self.note_down(p)?; }
        self.keep_list(&p.id, t.at, &t.models);
        self.tested.lock().unwrap().insert(p.id.clone(), t.clone());
        Ok(t)
    }
    fn keep_list(&self, id: &str, at: u64, models: &[Model]) { if !models.is_empty() { self.lists.lock().unwrap().insert(id.into(), List { at, models: models.to_vec() }); } }
    pub fn list(&self, id: &str) -> Result<Option<List>, String> {
        let p = self.config().providers.into_iter().chain(presets()).find(|p| p.id == id).ok_or("unknown provider")?;
        let key = self.store.key(id);
        if key.is_some() || !p.needs_key { if let Ok(v) = Http::new(Duration::from_secs(catalogue().test.list_seconds)).models(&p, key.as_deref()) { self.keep_list(id, now(), &v); } }
        Ok(self.lists.lock().unwrap().get(id).cloned())
    }
    fn try_out(&self, p: &Provider, key: Option<&str>, models: &mut Vec<Model>) -> Result<(), LlmError> {
        let rule = &catalogue().test;
        match Http::new(Duration::from_secs(rule.list_seconds)).models(p, key) {
            Ok(v) => *models = v,
            Err(LlmError::Http(..) | LlmError::BadOutput(_) | LlmError::NoModel) => {}
            Err(e) => return Err(e),
        }
        if p.model.is_empty() { return Err(LlmError::NoModel); }
        let q = Request { system: "You are being checked for a connection.".into(), turns: vec![Turn { user: true, text: "Answer with the one word: yes".into() }], schema: None, max_tokens: rule.answer_tokens + catalogue().patience.thinking_tokens, hard: false };
        let r = Http::new(Duration::from_secs(rule.answer_seconds)).ask(p, key, &q, Ways::default())?;
        self.current_usage();
        let mut u = self.usage.lock().unwrap();
        u.usd += p.cost(&r.tokens);
        let _ = self.store.save_usage(&u);
        Ok(())
    }
    fn take(&self, p: &Provider, listed: &[Model]) -> Result<(), String> {
        let mut p = p.clone();
        let known = catalogue().of(&p.id).into_iter().flat_map(|s| &s.models).chain(listed).find(|m| m.id == p.model);
        (p.price_in, p.price_out, p.price_cached) = known.map_or((0.0, 0.0, None), |m| (m.price_in.unwrap_or(0.0), m.price_out.unwrap_or(0.0), m.price_cached));
        let mut c = self.config();
        match c.providers.iter_mut().find(|x| x.id == p.id) { Some(x) => *x = p, None => c.providers.push(p) }
        self.set_config(c)
    }
    fn note_down(&self, p: &Provider) -> Result<(), String> {
        let bare = Provider { model: String::new(), ..p.clone() };
        let mut c = self.config();
        match c.providers.iter_mut().find(|x| x.id == p.id) { Some(x) if x.model.is_empty() => *x = bare, Some(_) => return Ok(()), None => c.providers.push(bare) }
        self.set_config(c)
    }
    fn fit(&self, c: &Config, p: &mut Provider, task: Task) {
        let shop = catalogue().of(&p.id);
        let lists = self.lists.lock().unwrap();
        let find = |id: &str| shop.into_iter().flat_map(|s| &s.models).chain(lists.get(&p.id).into_iter().flat_map(|l| &l.models)).find(|m| m.id == id);
        let price = |id: &str| find(id).and_then(|m| Some((m.price_in?, m.price_out?)));
        let no_dearer = |id: &&String| price(id).zip(price(&p.model)).is_some_and(|(a, b)| a.0 <= b.0 && a.1 <= b.1);
        let Some(model) = c.models.get(&p.id).and_then(|m| m.get(&task)).or_else(|| shop?.tasks.get(&task).filter(no_dearer)).filter(|m| !m.is_empty() && **m != p.model) else { return };
        let known = find(model);
        (p.price_in, p.price_out, p.price_cached) = known.map_or((0.0, 0.0, None), |m| (m.price_in.unwrap_or(0.0), m.price_out.unwrap_or(0.0), m.price_cached));
        p.model = model.clone();
    }
    pub fn work(&self) -> Value {
        let (c, u) = (self.config(), self.current_usage());
        catalogue().typical.iter().map(|(task, typical)| {
            let p = self.order(*task, false).into_iter().next();
            let seen = p.as_ref().and_then(|p| u.by_model.get(&p.model)).and_then(|m| m.get(task)).filter(|t| t.2 > 0);
            let each = seen.map_or((typical.0 as f64, typical.1 as f64), |t| (t.0 as f64 / t.2 as f64, t.1 as f64 / t.2 as f64));
            json!({"task": task, "provider": p.as_ref().map(|p| &p.id), "model": p.as_ref().map(|p| &p.model), "set": p.as_ref().and_then(|p| c.models.get(&p.id)).and_then(|m| m.get(task)),
                "suggested": p.as_ref().and_then(|p| catalogue().of(&p.id)).and_then(|s| s.tasks.get(task)), "seconds": seen.map(|t| t.3 / t.2 as f64), "measured": seen.map_or(0, |t| t.2),
                "usd": p.as_ref().filter(|p| p.price_in > 0.0).map(|p| (each.0 * p.price_in + each.1 * p.price_out) / 1e6)})
        }).collect()
    }
    fn order(&self, task: Task, small: bool) -> Vec<Provider> {
        let c = self.config.lock().unwrap();
        let usable = |p: &&Provider| !p.model.is_empty() && (!p.needs_key || self.store.key(&p.id).is_some());
        let mut v: Vec<Provider> = match c.small.get(&task).filter(|v| small && !v.is_empty()).or(c.assign.get(&task)) {
            Some(ids) if !ids.is_empty() => ids.iter().filter_map(|id| c.providers.iter().find(|p| p.id == *id)).filter(usable).cloned().collect(),
            _ => c.providers.iter().filter(usable).cloned().collect(),
        };
        if c.small.get(&task).is_none_or(|v| !small || v.is_empty()) { for p in &mut v { self.fit(&c, p, task); } }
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
    pub fn ask_live(&self, task: Task, q: &Request, live: &Live) -> Result<Reply, LlmError> { self.put(task, false, None, q, Some(live)) }
    pub fn ask_for(&self, task: Task, small: bool, prefer: Option<&str>, q: &Request) -> Result<Reply, LlmError> { self.put(task, small, prefer, q, None) }
    fn put(&self, task: Task, small: bool, prefer: Option<&str>, q: &Request, live: Option<&Live>) -> Result<Reply, LlmError> {
        let mut q = q.clone();
        q.system = plain(&q.system);
        for t in &mut q.turns { t.text = plain(&t.text); }
        let q = &q;
        let mut order = self.order(task, small);
        let queued = Task::DECIDING.contains(&task);
        let patience = &catalogue().patience;
        let wait = if task == Task::Press { Some(Duration::from_secs(patience.press_seconds)) } else { None };
        if let Some(id) = prefer { order.sort_by_key(|p| p.id != id); }
        let mut last = LlmError::None;
        let ends = order.len();
        for (n, mut p) in order.into_iter().enumerate() {
            let mut said: Option<(String, String)> = None;
            let mut thinking = catalogue().thinking.ways(&p.id, &p.model, Some(task));
            let mut room = patience.thinking_tokens;
            let mut attempt = 0;
            while attempt < 3 {
                if self.spent_out(&p) { last = LlmError::Budget; self.missed(task, &last); break; }
                let mut q = q.clone();
                if let Some((text, why)) = &said { q.turns.extend([Turn { user: false, text: text.clone() }, Turn { user: true, text: prompts::again(why) }]); }
                let gate = if task == Task::Press { Some(&self.desk) } else { queued.then_some(&self.gate) };
                let mut pass = gate.map(|gate| { gate.enter(&p); Pass { gate, p: &p, crowded: false } });
                let began = Instant::now();
                if p.id != LOCAL_ID { q.max_tokens += room; }
                let got = self.http.ask(&p, self.store.key(&p.id).as_deref(), &q, Ways { keep: true, wait, thinking: &thinking, live });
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
                self.missed(task, &error);
                if error == LlmError::NoModel {
                    let own = self.config().providers.into_iter().find(|x| x.id == p.id && x.model != p.model && !x.model.is_empty());
                    if let Some(x) = own { p = x; thinking = catalogue().thinking.ways(&p.id, &p.model, Some(task)); last = error; attempt += 1; continue; }
                }
                if task == Task::Press && error == LlmError::RateLimited && self.desk.give_way(&p) { last = error; continue; }
                if error == LlmError::BadOutput(CUT.into()) { room = patience.thinking_tokens_after_cut; }
                let pause = match &error {
                    LlmError::Timeout if wait.is_some() => None,
                    LlmError::BadOutput(_) | LlmError::Timeout if attempt == 0 => Some(0),
                    LlmError::RateLimited | LlmError::Http(500..=599, _) if n + 1 == ends || attempt == 0 && error == LlmError::RateLimited => PAUSES.get(attempt).copied(),
                    _ => None,
                };
                last = error;
                if last == LlmError::Stopped { return Err(last); }
                let Some(s) = pause else { break };
                attempt += 1;
                std::thread::sleep(Duration::from_secs(s));
            }
        }
        Err(last)
    }
    fn missed(&self, task: Task, e: &LlmError) {
        self.current_usage();
        let mut u = self.usage.lock().unwrap();
        *u.failed.entry(task).or_default().entry(e.kind().into()).or_default() += 1;
        let _ = self.store.save_usage(&u);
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
        let e = u.by_model.entry(p.model.clone()).or_default().entry(task).or_default();
        *e = (e.0 + tin, e.1 + tout, e.2 + 1, e.3 + seconds);
        let e = u.took.entry(task).or_default();
        *e = (e.0 + seconds, e.1 + 1);
        let _ = self.store.save_usage(&u);
    }
}

pub fn decode(text: &str, schema: Option<&Value>) -> Result<Value, String> {
    let Some(s) = schema else { return if text.trim().is_empty() { Err("empty reply".into()) } else { Ok(Value::Null) } };
    let start = text.find('{').ok_or("no JSON")?;
    let end = text.rfind('}').filter(|e| *e > start).ok_or("no JSON")?;
    let read = |from: usize| serde_json::from_str::<Value>(&text[from..=end]).map_err(|e| e.to_string());
    let mut v = read(start).or_else(|e| text[start + 1..end].match_indices('{').find_map(|(i, _)| read(start + 1 + i).ok()).ok_or(e))?;
    mend(&mut v, s, s);
    check(&v, s, s, "")?;
    Ok(v)
}
fn mend(v: &mut Value, s: &Value, root: &Value) {
    if let Some(r) = s["$ref"].as_str() { if let Some(x) = root.pointer(r.trim_start_matches('#')) { mend(v, x, root); } return; }
    if let Some(any) = s["anyOf"].as_array() {
        let named = |b: &&Value| b["properties"].as_object().is_some_and(|p| p.iter().any(|(k, x)| x["enum"].as_array().is_some_and(|e| e.len() == 1 && Some(&e[0]) == v.get(k))));
        if let Some(b) = any.iter().find(named) { mend(v, b, root); }
        return;
    }
    if let (Some(said), Some(e)) = (v.as_str(), s["enum"].as_array()) {
        let same = |x: &&Value| x.as_str().is_some_and(|x| x.to_lowercase() == said.trim().to_lowercase());
        if !e.contains(v) { if let Some(x) = e.iter().find(same) { *v = x.clone(); } }
        return;
    }
    match s["type"].as_str().unwrap_or_default() {
        "number" | "integer" => if let Some(x) = v.as_str().and_then(|x| x.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok()) { *v = json!(x); },
        "boolean" => match v.as_str().map(|x| x.trim().to_lowercase()).as_deref() { Some("true") => *v = json!(true), Some("false") => *v = json!(false), _ => {} },
        "string" => if v.is_number() || v.is_boolean() { *v = json!(v.to_string()); },
        "array" => {
            if v.is_null() { *v = json!([]); } else if !v.is_array() { *v = json!([v.take()]); }
            for x in v.as_array_mut().into_iter().flatten() { mend(x, &s["items"], root); }
        }
        "object" => {
            let Some(props) = s["properties"].as_object() else { return };
            if let Some(text) = v.as_str().map(str::to_string) { if let Some(k) = props.iter().find(|(_, x)| x["type"] == "string" && x["enum"].is_null()).map(|x| x.0) { *v = json!({k.as_str(): text}); } }
            let inside = v.as_object().filter(|o| o.len() == 1 && !o.keys().any(|k| props.contains_key(k))).and_then(|o| o.values().next()).filter(|x| x.is_object()).cloned();
            if let Some(x) = inside { *v = x; }
            let Some(o) = v.as_object_mut() else { return };
            for (k, x) in props {
                if o.get(k).is_none_or(Value::is_null) {
                    let none = x["enum"].as_array().and_then(|e| e.iter().find(|x| **x == "none" || **x == ""));
                    if x["type"] == "array" { o.insert(k.clone(), json!([])); } else if let Some(x) = none { o.insert(k.clone(), x.clone()); }
                }
                if let Some(y) = o.get_mut(k) { mend(y, x, root); }
            }
        }
        _ => {}
    }
    if s["type"] == "integer" { if let Some(x) = v.as_f64().filter(|x| !v.is_i64() && !v.is_u64() && x.fract() == 0.0) { *v = json!(x as i64); } }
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
