use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::{Arc, Condvar, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard, atomic::{AtomicBool, AtomicU32, Ordering}}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { Play, Observer, Editor }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player { pub id: u8, pub name: String, pub country: Option<CountryId>,
    pub turn_months: u32,
    pub interrupt: f64, pub ready: bool, pub online: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta { #[serde(default)] pub born: u64, #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub walls: BTreeMap<u8, Value>, pub name: String, pub mode: Mode, pub lang: String, #[serde(default = "today")] pub start: i32, pub players: Vec<Player>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub answers: Vec<crate::minds::Tally>, #[serde(default)] pub programme: Option<crate::programme::Running>, #[serde(default)] pub scenario: Option<crate::scenario::Running>, #[serde(default, skip_serializing_if = "Option::is_none")] pub tally: Option<crate::tally::Tally> }
fn today() -> i32 { ni_core::genesis::START_YEAR }

pub struct Game { pub engine: Engine, pub meta: Meta }

struct Halt { event: Option<u32>, call: Option<String> }
fn stops(g: &Game) -> Vec<(CountryId, String)> {
    let e = &g.engine;
    g.meta.players.iter().filter_map(|p| p.country).filter(|c| e.world.country(*c).human()).flat_map(|c| ni_cabinet::inbox::stops(&e.world, &e.ctx(), c).into_iter().map(move |x| (c, x))).collect()
}

pub enum Push { Turn { done: u32, total: u32 }, TurnEnd { stopped_by: Option<u32> }, Chat(Value), Info(Value) }

pub struct Shared {
    pub data: Arc<GameData>,
    pub eras: Mutex<BTreeMap<i32, Arc<GameData>>>,
    pub game: RwLock<Option<Game>>,
    pub hub: Arc<ni_llm::Hub>,
    pub saves: PathBuf,
    pub home: PathBuf,
    pub waiting: Mutex<BTreeMap<String, f64>>,
    pub office: Mutex<crate::office::Office>,
    pub unwritten: AtomicBool,
    pub pending: AtomicU32,
    pub running: AtomicBool,
    pub auto: AtomicBool,
    pub private: AtomicBool,
    pub delay_ms: AtomicU32,
    pub wake: (Mutex<()>, Condvar),
    pub clients: Mutex<BTreeMap<u64, std::sync::mpsc::Sender<Vec<u8>>>>,
    pub plans: crate::minds::Plans,
    pub press: Mutex<BTreeMap<String, Value>>,
    pub asking: crate::live::Running,
    pub report: Mutex<Value>,
    pub lab: crate::lab::Lab,
    pub lesson: Mutex<Option<crate::lesson::Desk>>,
    pub upload: Mutex<Vec<u8>>,
    pub saving: Mutex<Option<std::thread::JoinHandle<Result<(), String>>>>,
}

impl Shared {
    pub fn new(data: Arc<GameData>, saves: PathBuf, llm: PathBuf) -> Arc<Self> {
        let home = llm.clone();
        let hub = Arc::new(ni_llm::Hub::open(llm));
        let local = hub.config().local;
        if local.enabled { if let Err(e) = hub.local.start(&local) { eprintln!("local model: {e}"); } }
        Arc::new(Shared { eras: Mutex::new(BTreeMap::from([(data.start, data.clone())])), data, game: RwLock::new(None), hub, saves, home, waiting: Default::default(), office: Default::default(), unwritten: false.into(), pending: 0.into(), running: false.into(), auto: false.into(), private: false.into(), delay_ms: 400.into(), wake: Default::default(), clients: Default::default(), plans: Default::default(), press: Default::default(), asking: Default::default(), lab: Default::default(), lesson: Default::default(), report: Mutex::new(Value::Null), upload: Default::default(), saving: Default::default() })
    }
    pub fn read(&self) -> RwLockReadGuard<'_, Option<Game>> { self.game.read().unwrap_or_else(|e| e.into_inner()) }
    pub fn write(&self) -> RwLockWriteGuard<'_, Option<Game>> { self.game.write().unwrap_or_else(|e| e.into_inner()) }
    pub fn push(&self, kind: &str, data: Value) {
        let msg = crate::net::frame(&json!({"push": kind, "data": data}));
        self.clients.lock().unwrap().retain(|_, tx| tx.send(msg.clone()).is_ok());
    }
    pub fn with<T>(&self, f: impl FnOnce(&Game) -> Result<T, String>) -> Result<T, String> { f(self.read().as_ref().ok_or("there is no game")?) }
    pub fn with_idle<T>(&self, f: impl FnOnce(&mut Game) -> Result<T, String>) -> Result<T, String> {
        let mut g = self.write();
        let g = g.as_mut().ok_or("there is no game")?;
        if self.busy() || !g.engine.at_rest() { return Err("the turn is being calculated".into()); }
        f(g)
    }
    pub fn era(&self, start: i32) -> Result<Arc<GameData>, String> {
        let mut m = self.eras.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(d) = m.get(&start) { return Ok(d.clone()); }
        let d = Arc::new(GameData::load_start(&self.data.root, start)?);
        m.insert(start, d.clone());
        Ok(d)
    }
    pub fn busy(&self) -> bool { self.running.load(Ordering::SeqCst) || self.pending.load(Ordering::SeqCst) > 0 }
    pub fn notify(&self) { let _l = self.wake.0.lock().unwrap(); self.wake.1.notify_all(); }

    pub fn new_game(&self, p: &Value) -> Result<Value, String> {
        if self.busy() { return Err("the turn is being calculated".into()); }
        crate::lesson::leave(self);
        let lang = p["lang"].as_str().unwrap_or("pl");
        let tale = p.get("scenario").filter(|v| !v.is_null()).map(|v| crate::scenario::shelf::find(self, v)).transpose()?;
        let script = tale.as_ref().filter(|t| t.kind == crate::scenario::Kind::Programme);
        let seed = p["seed"].as_u64().or(tale.as_ref().and_then(|t| t.seed)).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 >> 10));
        let mode: Mode = serde_json::from_value(p.get("mode").cloned().unwrap_or(json!(if tale.as_ref().is_some_and(|t| t.country.is_none()) && p["country"].is_null() { "observer" } else { "play" }))).map_err(|e| e.to_string())?;
        let start = tale.as_ref().map(|t| t.start).or(p["start"].as_i64().map(|y| y as i32)).unwrap_or(self.data.start);
        let data = self.era(start)?;
        let chosen = match script { Some(t) => Some(crate::programme::shown(t)), None => p["programme"].as_str().map(|id| crate::programme::find(&data, id).ok_or(format!("unknown programme {id}"))).transpose()? };
        if chosen.is_some() && start != self.data.start { return Err(format!("programme scenarios start in {}", self.data.start)); }
        let wish = p["country"].as_str().or(chosen.as_ref().and_then(|x| x["country"].as_str()));
        if mode == Mode::Play && wish.is_none() && tale.as_ref().is_none_or(|t| t.country.is_none()) { return Err("choose a country".into()); }
        let (mut engine, scenario) = match tale.as_ref().filter(|_| script.is_none()) {
            Some(t) => { let (e, r, run) = crate::scenario::shelf::trial(data.clone(), t, seed, lang)?; if let Some(why) = crate::scenario::first_trouble(&r) { return Err(why); } (e, Some(run)) }
            None => (crate::new_engine(data.clone(), seed, lang), None),
        };
        let data = engine.data.clone();
        let country = match wish { Some(k) => Some(ni_god::target::state(&engine.world, &data, k)?), None => scenario.as_ref().and_then(|r| r.lead) };
        if let Some(c) = country.filter(|_| mode != Mode::Observer) {
            if !engine.world.country(c).alive() { return Err("this state no longer exists".into()); }
            if !engine.world.country(c).full() { return Err("this country is not playable".into()); }
            engine.execute(control(&data, c, &Controller::Player { player: 0 }))?;
            engine.execute(council(c))?;
            engine.execute(usual(c))?;
        }
        let programme = match (&chosen, country) {
            (Some(x), Some(c)) => Some(crate::programme::begin(&mut engine, x, c, p["enact"].as_bool().unwrap_or(mode == Mode::Observer))?),
            _ => None,
        };
        for (iso, prof) in p["llm"].as_object().into_iter().flatten() {
            let c = data.find_country(iso).ok_or(format!("unknown country {iso}"))?;
            if Some(c) != country { engine.execute(control(&data, c, &Controller::Llm { profile: prof.as_str().unwrap_or_default().into() }))?; }
        }
        let tape: Option<crate::minds::Tape> = p.get("answers").filter(|v| !v.is_null()).map(|v| serde_json::from_value(v.clone())).transpose().map_err(|e| format!("these answers cannot be read: {e}"))?;
        let script = tape.as_ref().map(|t| t.script()).transpose()?;
        if let Some(t) = &tape { t.apply(&mut engine)?; }
        let meta = Meta { walls: BTreeMap::new(), answers: vec![], born: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), name: p["name"].as_str().unwrap_or("Game").into(), mode, lang: lang.into(), start, players: vec![Player { id: 0, name: p["player"].as_str().unwrap_or("Player").into(), country, turn_months: p["turn_months"].as_u64().unwrap_or(3).clamp(1, 12) as u32, interrupt: 60.0, ready: false, online: true }], programme, scenario, tally: Some(crate::tally::Tally::begin(&engine, country)) };
        self.install(Game { engine, meta });
        if let Some((x, t)) = script.zip(tape) { self.plans.answered_by(Some((Arc::new(x), Arc::new(t)))); }
        self.with(|g| { self.survey(g); self.autosave(g); self.plan_ahead(g); Ok(self.status(g)) })
    }
    fn survey(&self, g: &Game) {
        let mut o = self.office.lock().unwrap_or_else(|e| e.into_inner());
        o.take(&g.engine, g.meta.players.first().and_then(|p| p.country));
        crate::guide::tasks::look(g, &mut o);
    }
    pub fn install(&self, mut g: Game) {
        g.engine.open();
        self.auto.store(false, Ordering::SeqCst);
        self.plans.answered_by(None);
        self.papers().clear();
        self.asking.stop_all();
        self.waiting.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.office.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
        *self.write() = Some(g);
        self.plans.rest();
        self.push("game", Value::Null);
    }
    pub fn status(&self, g: &Game) -> Value {
        let mut meta = json!(g.meta);
        if let Some(m) = meta.as_object_mut() { for k in ["tally", "walls"] { m.remove(k); } }
        json!({"date": g.engine.status(), "meta": meta, "busy": self.busy(), "auto": self.auto.load(Ordering::SeqCst), "delay_ms": self.delay_ms.load(Ordering::SeqCst)})
    }
    pub fn end_turn(&self, player: u8) -> Result<Value, String> {
        let months = self.with_idle(|g| {
            let p = g.meta.players.iter_mut().find(|p| p.id == player).ok_or("unknown player")?;
            p.ready = true;
            if g.meta.players.iter().any(|p| p.online && p.country.is_some() && !p.ready) { return Ok(0); }
            g.meta.players.iter_mut().for_each(|p| p.ready = false);
            let months = g.meta.players.iter().filter(|p| p.online).map(|p| p.turn_months).min().unwrap_or(1);
            for c in g.meta.players.iter().filter_map(|p| p.country).collect::<Vec<_>>() {
                let co = g.engine.world.country(c);
                if co.human() && co.politics.cabinet.pace != months as i32 { g.engine.execute(Command::new(c, Source::System, "cabinet.pace", json!({"months": months})))?; }
            }
            if months > 0 { self.office.lock().unwrap_or_else(|e| e.into_inner()).begin(&g.engine.world); }
            Ok(months)
        })?;
        self.pending.store(months, Ordering::SeqCst);
        self.notify();
        Ok(json!({"started": months > 0, "months": months}))
    }

    pub fn clock(self: Arc<Self>) {
        loop {
            {
                let mut l = self.wake.0.lock().unwrap();
                while self.pending.load(Ordering::SeqCst) == 0 && !self.auto.load(Ordering::SeqCst) {
                    l = self.wake.1.wait_timeout(l, std::time::Duration::from_secs(2)).unwrap().0;
                    if self.pending.load(Ordering::SeqCst) == 0 { drop(l); self.fill_room(); l = self.wake.0.lock().unwrap(); }
                }
            }
            self.running.store(true, Ordering::SeqCst);
            let auto = self.pending.load(Ordering::SeqCst) == 0;
            let total = self.pending.load(Ordering::SeqCst).max(1);
            let mut stopped = None;
            let mut failed = false;
            for done in 0..total {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { self.plans.run(total - done); self.month() }));
                match r {
                    Ok(s) => stopped = s,
                    Err(_) => { failed = true; break; }
                }
                self.push("turn", json!({"done": done + 1, "total": total}));
                if stopped.is_some() { break; }
            }
            self.plans.rest();
            if !failed && (!auto || stopped.is_some() || self.auto.load(Ordering::SeqCst)) {
                let taught = crate::lesson::is_open(&self);
                if taught { crate::lesson::finished(&self); } else { self.keep(!auto); }
                failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let _ = self.with(|g| { if !taught && (!auto || g.engine.world.date.month() % 3 == 1) { self.autosave(g); } self.plan_ahead(g); Ok(()) });
                })).is_err();
            }
            if failed { self.recover(); }
            self.pending.store(0, Ordering::SeqCst);
            self.running.store(false, Ordering::SeqCst);
            self.push("turn_end", json!({"stopped_by": stopped.as_ref().and_then(|h| h.event), "call": stopped.as_ref().and_then(|h| h.call.clone()), "auto": auto}));
            if auto { std::thread::sleep(std::time::Duration::from_millis(self.delay_ms.load(Ordering::SeqCst) as u64)); }
        }
    }
    fn recover(&self) {
        self.settle();
        let taught = crate::lesson::is_open(self);
        crate::lesson::leave(self);
        let seed = self.read().as_ref().filter(|_| !taught).map(|g| g.engine.world.seed);
        *self.write() = None;
        self.game.clear_poison();
        let prefix = seed.map(Self::auto_prefix);
        let back = prefix.is_some_and(|p| written(&self.saves, &p).iter().rev().any(|n| n.file_stem().and_then(|x| x.to_str()).is_some_and(|n| self.open(n).is_ok())));
        self.auto.store(false, Ordering::SeqCst);
        self.push("error", json!(if back { "simulation error; the last autosave was restored" } else { "simulation error; load an earlier save" }));
    }
    fn auto_prefix(seed: u64) -> String { format!("auto-{:x}-", seed & 0xffff_ffff) }
    fn month(&self) -> Option<Halt> {
        self.await_plans();
        let began = std::time::Instant::now();
        let (first, waiting) = {
            let mut g = self.write();
            let g = g.as_mut()?;
            let first = g.engine.world.events.len();
            self.apply_plans(g);
            (first, stops(g))
        };
        let mut next = self.read().as_ref()?.engine.fork();
        next.step_month(&[]);
        let past = {
            let mut g = self.write();
            let g = g.as_mut()?;
            let past = std::mem::replace(&mut g.engine, next);
            inherit(g);
            past
        };
        drop(past);
        self.simulated(began.elapsed().as_secs_f64());
        if crate::lesson::month_passed(self) { return None; }
        if let Some(g) = self.write().as_mut() { if let Some(run) = g.meta.programme.as_mut() { crate::programme::tick(&mut g.engine, run); } if let Some(run) = g.meta.scenario.as_mut() { let told = crate::scenario::tick(&mut g.engine, run); if !told.is_empty() { self.push("scenario", json!(told)); } } }
        if let Some(g) = self.write().as_mut() { self.follow_tape(g); self.count(g); }
        let g = self.read();
        let g = g.as_ref()?;
        let event = g.engine.world.events[first..].iter().filter(|e| g.meta.players.iter().any(|p| p.country.is_some_and(|c| e.importance >= p.interrupt && e.countries.contains(&c) && e.visible_to(c)))).max_by(|a, b| a.importance.total_cmp(&b.importance)).map(|e| e.id);
        let call = stops(g).into_iter().find(|x| !waiting.contains(x)).map(|x| x.1);
        (event.is_some() || call.is_some()).then_some(Halt { event, call })
    }

    fn path(&self, name: &str, ext: &str) -> Result<PathBuf, String> {
        let clean: String = name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect();
        if clean.is_empty() { return Err("enter a save name".into()); }
        Ok(self.saves.join(format!("{clean}.{ext}")))
    }
    fn parts(&self, g: &Game, name: &str) -> Result<Parts, String> {
        fs::create_dir_all(&self.saves).map_err(|e| e.to_string())?;
        let w = &g.engine.world;
        let mut own = g.meta.clone();
        if !crate::lesson::is_open(self) { own.tally = Some(crate::tally::Tally::of(g, &self.extra())); }
        let head = json!({"meta": own, "date": g.engine.status(), "country": g.meta.players.first().and_then(|p| p.country).map(|c| &w.country(c).iso3)});
        let office = self.office.lock().unwrap_or_else(|e| e.into_inner()).packed()?;
        Ok(Parts { raw: g.engine.raw()?, head: head.to_string(), office, at: self.path(name, "nis")? })
    }
    pub fn save(&self, g: &Game, name: &str) -> Result<(), String> {
        store(&self.parts(g, name)?)
    }
    pub fn settle(&self) {
        let t = self.saving.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(e) = t.and_then(|t| t.join().unwrap_or_else(|_| Err("saving failed".into())).err()) { self.push("error", json!(e)); }
    }
    fn autosave(&self, g: &Game) {
        self.settle();
        let d = g.engine.world.date;
        let prefix = Self::auto_prefix(g.engine.world.seed);
        let parts = match self.parts(g, &format!("{prefix}{:04}-{:02}", d.year(), d.month())) { Ok(x) => x, Err(e) => { self.push("error", json!(e)); return; } };
        let dir = self.saves.clone();
        let room = if g.meta.mode == Mode::Play { 12 } else { 24 };
        let t = std::thread::spawn(move || {
            store(&parts)?;
            let old = written(&dir, &prefix);
            let extra = old.len().saturating_sub(room);
            for p in &old[..extra] { for x in ["nis", "json", crate::office::KIND] { let _ = fs::remove_file(p.with_extension(x)); } }
            Ok(())
        });
        *self.saving.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
    }
    pub fn mark(&self, g: &Game) {
        self.settle();
        let d = g.engine.world.date;
        if !self.known(g).iter().any(|x| x.0 == d.0) { self.autosave(g); }
    }
    pub fn times(&self, g: &Game) -> Value {
        self.settle();
        json!(self.known(g).into_iter().map(|(d, n)| json!({"date": d, "file": n})).collect::<Vec<_>>())
    }
    fn known(&self, g: &Game) -> Vec<(i32, String)> {
        let prefix = Self::auto_prefix(g.engine.world.seed);
        let since = std::time::UNIX_EPOCH + std::time::Duration::from_secs(g.meta.born);
        let mut v: Vec<(i32, String)> = written(&self.saves, &prefix).iter().filter(|p| p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since)).filter_map(|p| {
            let n = p.file_stem()?.to_str()?.to_string();
            let (y, m) = n.strip_prefix(&prefix)?.split_once('-')?;
            Some((Date::new(y.parse().ok()?, m.parse().ok()?).0, n))
        }).collect();
        v.sort();
        v
    }
    pub fn kept_before(&self, g: &Game, date: Date) -> Vec<(Date, PathBuf)> {
        self.settle();
        self.known(g).into_iter().rev().filter(|x| x.0 <= date.0).map(|(d, n)| (Date(d), self.saves.join(n).with_extension("nis"))).collect()
    }
    pub fn rewind(&self, name: &str) -> Result<Value, String> {
        if self.busy() { return Err("the turn is being calculated".into()); }
        self.with(|g| if g.meta.mode == Mode::Play { Err("available in observer and editor modes".into()) } else if !self.known(g).iter().any(|x| x.1 == name) { Err("this save belongs to another world".into()) } else { self.mark(g); Ok(()) })?;
        self.open(name)
    }
    pub fn list_saves(&self) -> Value {
        self.settle();
        let mut v: Vec<(std::time::SystemTime, Value)> = fs::read_dir(&self.saves).into_iter().flatten().flatten().filter_map(|e| {
            let p = e.path();
            if p.extension()? != "json" || !p.with_extension("nis").exists() { return None; }
            let mut h: Value = serde_json::from_slice(&fs::read(&p).ok()?).ok()?;
            if let Some(m) = h["meta"].as_object_mut() { m.remove("walls"); }
            h["file"] = json!(p.file_stem()?.to_string_lossy());
            Some((e.metadata().ok()?.modified().ok()?, h))
        }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        json!(v.into_iter().map(|x| x.1).collect::<Vec<_>>())
    }
    pub fn load(&self, name: &str) -> Result<Value, String> {
        if self.busy() { return Err("the turn is being calculated".into()); }
        crate::lesson::leave(self);
        self.open(name)
    }
    fn open(&self, name: &str) -> Result<Value, String> {
        self.settle();
        let read = |ext| self.path(name, ext).and_then(|p| fs::read(p).map_err(|_| format!("there is no save “{name}”")));
        let head: Value = serde_json::from_slice(&read("json")?).map_err(|e| format!("damaged save: {e}"))?;
        let meta: Meta = serde_json::from_value(head["meta"].clone()).map_err(|e| format!("damaged save: {e}"))?;
        let engine = Engine::load(self.era(meta.start)?, crate::systems(), crate::brain(), &read("nis")?)?;
        let mut g = Game { engine, meta };
        if g.meta.tally.is_none() { g.meta.tally = Some(crate::tally::Tally::of(&g, &BTreeMap::new())); }
        let office = crate::office::Office::read(&self.path(name, crate::office::KIND)?);
        self.install(g);
        *self.office.lock().unwrap_or_else(|e| e.into_inner()) = office;
        self.with(|g| { self.plan_ahead(g); Ok(self.status(g)) })
    }

    pub fn extra(&self) -> BTreeMap<String, f64> { self.waiting.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn put_by(&self, k: &str, n: f64) { *self.waiting.lock().unwrap_or_else(|e| e.into_inner()).entry(k.into()).or_default() += n; }
    pub fn recorded(&self, f: impl FnOnce(&mut crate::annals::Annals)) { self.written(crate::annals::change(&self.home, f)); }
    fn written(&self, r: Result<(), String>) {
        match r { Ok(()) => self.unwritten.store(false, Ordering::SeqCst), Err(e) => { eprintln!("{e}"); if !self.unwritten.swap(true, Ordering::SeqCst) { self.push("error", json!(e)); } } }
    }
    pub fn played(&self, p: &Value) {
        let seconds = p["played"].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0).clamp(0.0, 86_400.0);
        if seconds <= 0.0 || crate::lesson::is_open(self) || self.read().is_none() { return; }
        self.put_by("time", seconds);
        self.take_in();
        self.recorded(|x| x.time += seconds);
    }
    pub fn take_in(&self) { if !self.busy() && !crate::lesson::is_open(self) { if let Some(g) = self.write().as_mut() { self.count(g); } } }
    fn count(&self, g: &mut Game) {
        let extra = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(|e| e.into_inner()));
        let me = g.meta.players.first().and_then(|p| p.country);
        let mut t = g.meta.tally.take().unwrap_or_else(|| crate::tally::Tally::of(g, &BTreeMap::new()));
        t.absorb(&g.engine, me, &extra, Some(crate::annals::now()));
        g.meta.tally = Some(t);
        self.survey(g);
    }
    fn keep(&self, turn: bool) {
        if turn { self.put_by("turns", 1.0); }
        if let Some(g) = self.write().as_mut() { self.count(g); }
        let r = self.with(|g| crate::annals::keep(&self.home, g, f64::from(u8::from(turn))));
        self.written(r);
    }
    pub fn leaving(&self) {
        if crate::lesson::is_open(self) { return; }
        let r = self.with(|g| if g.meta.tally.as_ref().is_some_and(|t| t.get("ruled") > 0.0) { crate::annals::keep(&self.home, g, 0.0) } else { Ok(()) });
        if self.read().is_some() { self.written(r); }
    }
}

fn written(dir: &std::path::Path, prefix: &str) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "nis") && e.file_name().to_string_lossy().starts_with(prefix)).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}
struct Parts { raw: Vec<u8>, head: String, office: Vec<u8>, at: PathBuf }
fn store(x: &Parts) -> Result<(), String> {
    for (kind, bytes) in [("nis", &Engine::pack(&x.raw)?), (crate::office::KIND, &x.office), ("json", &x.head.as_bytes().to_vec())] {
        let p = &x.at.with_extension(kind);
        let mut tmp = p.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, p)).map_err(|e| format!("saving failed: {e}"))?;
    }
    Ok(())
}

fn inherit(g: &mut Game) {
    for i in 0..g.meta.players.len() {
        let w = &g.engine.world;
        let Some(c) = g.meta.players[i].country.filter(|c| !w.country(*c).alive()) else { continue };
        let heir = w.owner(w.country(c).capital);
        let joined = w.territory.past.iter().rev().find(|h| h.from == c).is_some_and(|h| h.kind == Passing::Union);
        if joined && w.country(heir).full() && g.meta.players.iter().all(|p| p.country != Some(heir)) {
            let cmd = control(&g.engine.data, heir, &Controller::Player { player: g.meta.players[i].id });
            if g.engine.execute(cmd).is_ok() { g.meta.players[i].country = Some(heir); continue; }
        }
        g.meta.players[i].country = None;
    }
    if g.meta.mode == Mode::Play && g.meta.players.iter().all(|p| p.country.is_none()) { g.meta.mode = Mode::Observer; }
}

pub fn council(c: CountryId) -> Command { Command::new(c, Source::System, "cabinet.council", json!({"on": true})) }
pub fn usual(c: CountryId) -> Command { Command::new(c, Source::System, "cabinet.all", json!({"rein": "usual"})) }
pub fn control(data: &GameData, c: CountryId, to: &Controller) -> Command {
    Command::new(c, Source::Player, "editor.control", json!({"country": data.countries[c.i()].iso3, "controller": to}))
}
