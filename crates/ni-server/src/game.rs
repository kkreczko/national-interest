//! Partia: gracze, tury, zapisy, dopuszczalność poleceń.
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::{Arc, Condvar, Mutex, RwLock, atomic::{AtomicBool, AtomicU32, Ordering}}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { Play, Observer, Editor }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player { pub id: u8, pub name: String, pub country: Option<CountryId>, /// Długość tury w miesiącach: 1, 3, 6, 12.
    pub turn_months: u32, /// Próg ważności zdarzenia, które przerywa turę.
    pub interrupt: f64, pub ready: bool, pub online: bool }

/// Dane partii poza światem; zapisywane obok świata.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta { pub name: String, pub mode: Mode, pub lang: String, pub players: Vec<Player> }

pub struct Game { pub engine: Engine, pub meta: Meta }

pub enum Push { Turn { done: u32, total: u32 }, TurnEnd { stopped_by: Option<u32> }, Chat(Value), Info(Value) }

pub struct Shared {
    pub data: Arc<GameData>,
    pub game: RwLock<Option<Game>>,
    pub hub: Arc<ni_llm::Hub>,
    pub saves: PathBuf,
    /// Miesiące do policzenia; ustawia koniec tury albo tryb obserwatora.
    pub pending: AtomicU32,
    pub running: AtomicBool,
    /// Tryb obserwatora: licz bez końca, z przerwą `delay_ms` między miesiącami.
    pub auto: AtomicBool,
    pub delay_ms: AtomicU32,
    pub wake: (Mutex<()>, Condvar),
    pub clients: Mutex<BTreeMap<u64, std::sync::mpsc::Sender<Vec<u8>>>>,
    pub plans: crate::ai::Plans,
    pub press: Mutex<BTreeMap<String, Value>>,
    pub report: Mutex<Value>,
}

impl Shared {
    pub fn new(data: Arc<GameData>, saves: PathBuf, llm: PathBuf) -> Arc<Self> {
        let hub = Arc::new(ni_llm::Hub::open(llm));
        let local = hub.config().local;
        if local.enabled { if let Err(e) = hub.local.start(&local) { eprintln!("model lokalny: {e}"); } }
        Arc::new(Shared { data, game: RwLock::new(None), hub, saves, pending: 0.into(), running: false.into(), auto: false.into(), delay_ms: 400.into(), wake: Default::default(), clients: Default::default(), plans: Default::default(), press: Default::default(), report: Mutex::new(Value::Null) })
    }
    pub fn push(&self, kind: &str, data: Value) {
        let msg = crate::net::frame(&json!({"push": kind, "data": data}));
        self.clients.lock().unwrap().retain(|_, tx| tx.send(msg.clone()).is_ok());
    }
    pub fn with<T>(&self, f: impl FnOnce(&Game) -> Result<T, String>) -> Result<T, String> { f(self.game.read().unwrap().as_ref().ok_or("nie ma partii")?) }
    /// Zmiany tylko między turami.
    pub fn with_idle<T>(&self, f: impl FnOnce(&mut Game) -> Result<T, String>) -> Result<T, String> {
        let mut g = self.game.write().unwrap();
        let g = g.as_mut().ok_or("nie ma partii")?;
        if self.busy() || !g.engine.at_rest() { return Err("trwa liczenie tury".into()); }
        f(g)
    }
    pub fn busy(&self) -> bool { self.running.load(Ordering::SeqCst) || self.pending.load(Ordering::SeqCst) > 0 }
    pub fn notify(&self) { let _l = self.wake.0.lock().unwrap(); self.wake.1.notify_all(); }

    pub fn new_game(&self, p: &Value) -> Result<Value, String> {
        if self.busy() { return Err("trwa liczenie tury".into()); }
        let lang = p["lang"].as_str().unwrap_or("pl");
        let seed = p["seed"].as_u64().unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 >> 10));
        let mode: Mode = serde_json::from_value(p.get("mode").cloned().unwrap_or(json!("play"))).map_err(|e| e.to_string())?;
        let country = p["country"].as_str().map(|k| self.data.find_country(k).ok_or(format!("nieznane państwo {k}"))).transpose()?;
        if mode == Mode::Play && country.is_none() { return Err("wybierz państwo".into()); }
        let mut engine = crate::new_engine(self.data.clone(), seed, lang);
        if let Some(c) = country {
            if !engine.world.country(c).full() { return Err("tym państwem nie można grać".into()); }
            engine.execute(control(&self.data, c, &Controller::Player { player: 0 }))?;
        }
        for (iso, prof) in p["llm"].as_object().into_iter().flatten() {
            let c = self.data.find_country(iso).ok_or(format!("nieznane państwo {iso}"))?;
            if Some(c) != country { engine.execute(control(&self.data, c, &Controller::Llm { profile: prof.as_str().unwrap_or_default().into() }))?; }
        }
        let meta = Meta { name: p["name"].as_str().unwrap_or("Partia").into(), mode, lang: lang.into(), players: vec![Player { id: 0, name: p["player"].as_str().unwrap_or("Gracz").into(), country, turn_months: p["turn_months"].as_u64().unwrap_or(3).clamp(1, 12) as u32, interrupt: 60.0, ready: false, online: true }] };
        self.install(Game { engine, meta });
        self.with(|g| { self.autosave(g); Ok(self.status(g)) })
    }
    fn install(&self, g: Game) {
        self.auto.store(false, Ordering::SeqCst);
        self.plans.clear();
        self.press.lock().unwrap().clear();
        *self.game.write().unwrap() = Some(g);
        self.push("game", Value::Null);
    }
    pub fn status(&self, g: &Game) -> Value {
        json!({"date": g.engine.status(), "meta": g.meta, "busy": self.busy(), "auto": self.auto.load(Ordering::SeqCst), "delay_ms": self.delay_ms.load(Ordering::SeqCst)})
    }
    /// Klient `player` kończy turę; liczymy, gdy gotowi są wszyscy obecni gracze.
    pub fn end_turn(&self, player: u8) -> Result<Value, String> {
        let months = self.with_idle(|g| {
            let p = g.meta.players.iter_mut().find(|p| p.id == player).ok_or("nieznany gracz")?;
            p.ready = true;
            if g.meta.players.iter().any(|p| p.online && p.country.is_some() && !p.ready) { return Ok(0); }
            g.meta.players.iter_mut().for_each(|p| p.ready = false);
            // Wspólna tura trwa tyle, ile najkrótsza z ustawionych.
            Ok(g.meta.players.iter().filter(|p| p.online).map(|p| p.turn_months).min().unwrap_or(1))
        })?;
        self.pending.store(months, Ordering::SeqCst);
        self.notify();
        Ok(json!({"started": months > 0, "months": months}))
    }

    /// Wątek zegara: jedyny, który przesuwa czas.
    pub fn clock(self: Arc<Self>) {
        loop {
            {
                let mut l = self.wake.0.lock().unwrap();
                while self.pending.load(Ordering::SeqCst) == 0 && !self.auto.load(Ordering::SeqCst) { l = self.wake.1.wait(l).unwrap(); }
            }
            self.running.store(true, Ordering::SeqCst);
            let auto = self.pending.load(Ordering::SeqCst) == 0;
            let total = self.pending.load(Ordering::SeqCst).max(1);
            let mut stopped = None;
            for done in 0..total {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.month()));
                match r {
                    Ok(s) => stopped = s,
                    Err(_) => { self.auto.store(false, Ordering::SeqCst); self.push("error", json!("błąd symulacji; wczytaj ostatni autozapis")); *self.game.write().unwrap_or_else(|e| e.into_inner()) = None; break; }
                }
                self.push("turn", json!({"done": done + 1, "total": total}));
                if stopped.is_some() { break; }
            }
            self.pending.store(0, Ordering::SeqCst);
            self.running.store(false, Ordering::SeqCst);
            if !auto || stopped.is_some() || self.auto.load(Ordering::SeqCst) {
                let _ = self.with(|g| { if !auto || g.engine.world.date.month() == 1 { self.autosave(g); } self.plan_ahead(g); Ok(()) });
            }
            self.push("turn_end", json!({"stopped_by": stopped, "auto": auto}));
            if auto { std::thread::sleep(std::time::Duration::from_millis(self.delay_ms.load(Ordering::SeqCst) as u64)); }
        }
    }
    /// Jeden miesiąc. Zwraca zdarzenie, które przerywa turę graczowi.
    fn month(&self) -> Option<u32> {
        self.await_plans();
        let (first, fallback) = {
            let mut g = self.game.write().unwrap();
            let g = g.as_mut()?;
            (g.engine.world.events.len(), self.apply_plans(g))
        };
        loop {
            // Blokada zwalniana po każdym tygodniu: panele klienta działają w trakcie liczenia.
            let mut g = self.game.write().unwrap();
            if g.as_mut()?.engine.step(&fallback) { break; }
        }
        let g = self.game.read().unwrap();
        let g = g.as_ref()?;
        g.engine.world.events[first..].iter().filter(|e| g.meta.players.iter().any(|p| p.country.is_some_and(|c| e.importance >= p.interrupt && e.countries.contains(&c) && e.visible_to(c)))).max_by(|a, b| a.importance.total_cmp(&b.importance)).map(|e| e.id)
    }

    // --- zapisy: <saves>/<nazwa>.nis = świat, <nazwa>.json = metadane i pasek osi czasu ---
    fn path(&self, name: &str, ext: &str) -> Result<PathBuf, String> {
        let clean: String = name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect();
        if clean.is_empty() { return Err("podaj nazwę zapisu".into()); }
        Ok(self.saves.join(format!("{clean}.{ext}")))
    }
    pub fn save(&self, g: &Game, name: &str) -> Result<(), String> {
        fs::create_dir_all(&self.saves).map_err(|e| e.to_string())?;
        let w = &g.engine.world;
        let head = json!({"meta": g.meta, "date": g.engine.status(), "country": g.meta.players.first().and_then(|p| p.country).map(|c| &w.country(c).iso3)});
        for (ext, bytes) in [("nis", g.engine.save()?), ("json", head.to_string().into_bytes())] {
            let p = self.path(name, ext)?;
            let tmp = p.with_extension(format!("{ext}.tmp"));
            fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, &p)).map_err(|e| format!("zapis nieudany: {e}"))?;
        }
        Ok(())
    }
    /// Migawka na każdą turę; z nich edytor cofa czas. Trzymamy 24 ostatnie na partię.
    fn autosave(&self, g: &Game) {
        let d = g.engine.world.date;
        let prefix = format!("auto-{:x}-", g.engine.world.seed & 0xffff_ffff);
        if let Err(e) = self.save(g, &format!("{prefix}{:04}-{:02}", d.year(), d.month())) { self.push("error", json!(e)); return; }
        let mut old: Vec<PathBuf> = fs::read_dir(&self.saves).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "nis") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix))).collect();
        old.sort();
        let extra = old.len().saturating_sub(24);
        for p in &old[..extra] { let _ = fs::remove_file(p); let _ = fs::remove_file(p.with_extension("json")); }
    }
    pub fn list_saves(&self) -> Value {
        let mut v: Vec<(std::time::SystemTime, Value)> = fs::read_dir(&self.saves).into_iter().flatten().flatten().filter_map(|e| {
            let p = e.path();
            if p.extension()? != "json" || !p.with_extension("nis").exists() { return None; }
            let mut h: Value = serde_json::from_slice(&fs::read(&p).ok()?).ok()?;
            h["file"] = json!(p.file_stem()?.to_string_lossy());
            Some((e.metadata().ok()?.modified().ok()?, h))
        }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        json!(v.into_iter().map(|x| x.1).collect::<Vec<_>>())
    }
    pub fn load(&self, name: &str) -> Result<Value, String> {
        if self.busy() { return Err("trwa liczenie tury".into()); }
        let read = |ext| self.path(name, ext).and_then(|p| fs::read(p).map_err(|_| format!("nie ma zapisu „{name}”")));
        let head: Value = serde_json::from_slice(&read("json")?).map_err(|e| format!("uszkodzony zapis: {e}"))?;
        let meta: Meta = serde_json::from_value(head["meta"].clone()).map_err(|e| format!("uszkodzony zapis: {e}"))?;
        let engine = Engine::load(self.data.clone(), crate::systems(), crate::brain(), &read("nis")?)?;
        self.install(Game { engine, meta });
        self.with(|g| Ok(self.status(g)))
    }
}

pub fn control(data: &GameData, c: CountryId, to: &Controller) -> Command {
    Command::new(c, Source::Player, "editor.control", json!({"country": data.countries[c.i()].iso3, "controller": to}))
}
