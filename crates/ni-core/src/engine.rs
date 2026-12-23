//! Pętla czasu, wykonanie poleceń, zapis i odtwarzanie.
use crate::{args, data::GameData, genesis, ids::*, model::*, rng, system::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

/// Wybór ruchów państwa z listy propozycji wszystkich modułów (algorytm w `ni-nations`).
pub trait Brain: Send + Sync {
    fn choose(&self, w: &World, ctx: &Ctx, actor: CountryId, options: Vec<Candidate>) -> Vec<Command>;
}
pub struct Idle;
impl Brain for Idle { fn choose(&self, _: &World, _: &Ctx, _: CountryId, _: Vec<Candidate>) -> Vec<Command> { vec![] } }

const FALLBACK: &str = "engine.fallback";
pub const SAVE_VERSION: u32 = 1;
#[derive(Serialize, Deserialize)]
pub struct Save { pub version: u32, pub world: World, pub log: Vec<(Date, Command)> }

pub struct Engine {
    pub data: Arc<GameData>,
    pub world: World,
    systems: Vec<Box<dyn System>>,
    brain: Box<dyn Brain>,
    actions: BTreeMap<String, (usize, ActionDef)>,
    /// Polecenia spoza algorytmu (gracz, model, edytor) w kolejności wykonania.
    pub log: Vec<(Date, Command)>,
    /// Kontrole ksiąg po każdym tygodniu (testy, tryb wsadowy).
    pub paranoid: bool,
    decided: bool,
}

/// Wskaźniki zapisywane co miesiąc do `Country::history`.
pub fn metrics(c: &Country) -> Vec<(&'static str, f64)> {
    let m = &c.econ.m;
    vec![("gdp", m.gdp), ("gdp_real", m.gdp_real), ("growth", m.growth), ("inflation", m.inflation), ("cpi", m.cpi), ("unemployment", m.unemployment), ("wage", m.wage),
        ("policy_rate", m.policy_rate), ("bond_yield", m.bond_yield), ("fx", m.fx), ("exports", m.exports), ("imports", m.imports), ("revenue", m.revenue), ("spending", m.spending), ("debt", m.debt),
        ("reserves", m.reserves), ("stock_index", m.stock_index), ("gini", m.gini), ("shadow_share", m.shadow_share), ("population", c.population()), ("mood", c.society.mood), ("trust", c.society.trust),
        ("health", c.society.health), ("education", c.society.education), ("crime", c.society.crime), ("approval", c.politics.approval), ("stability", c.politics.stability), ("legitimacy", c.politics.legitimacy),
        ("coup_risk", c.politics.coup_risk), ("capital", c.politics.capital), ("unrest", { let n = c.regions.len().max(1) as f64; c.regions.iter().map(|r| r.unrest).sum::<f64>() / n })]
}

impl Engine {
    pub fn new(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, seed: u64, lang: &str) -> Self {
        let world = genesis::new_world(&data, seed, lang);
        let mut e = Self::assemble(data, systems, brain, world, vec![]);
        for s in &e.systems { s.init(&mut e.world, &Ctx { data: &e.data, seed, tick: 0, systems: &e.systems }); }
        e.world.impacts.clear();
        e.record_history();
        e
    }
    fn assemble(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, world: World, log: Vec<(Date, Command)>) -> Self {
        let mut actions = BTreeMap::new();
        for (i, s) in systems.iter().enumerate() {
            for a in s.actions() { let id = a.id.clone(); assert!(actions.insert(id.clone(), (i, a)).is_none(), "akcja {id} zarejestrowana dwa razy"); }
        }
        Engine { data, world, systems, brain, actions, log, paranoid: false, decided: false }
    }
    pub fn tick(&self) -> u64 { self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64 }
    pub fn ctx(&self) -> Ctx<'_> { Ctx { data: &self.data, seed: self.world.seed, tick: self.tick(), systems: &self.systems } }

    pub fn actions(&self) -> impl Iterator<Item = &ActionDef> { self.actions.values().map(|x| &x.1) }
    fn system_for(&self, cmd: &Command) -> Result<usize, String> { self.actions.get(&cmd.action).map(|x| x.0).ok_or(format!("nieznana akcja {}", cmd.action)) }

    /// Prognoza i sprawdzenie, czy państwo na to stać.
    pub fn preview(&self, cmd: &Command) -> Result<Preview, String> {
        if let Some(r) = self.editor_preview(cmd) { return r; }
        let i = self.system_for(cmd)?;
        if self.actions[&cmd.action].1.editor && cmd.source != Source::Editor { return Err("akcja dostępna tylko w edytorze".into()); }
        if cmd.actor.i() >= self.world.countries.len() { return Err("nieznane państwo".into()); }
        self.systems[i].preview(&self.world, &self.ctx(), cmd)
    }
    /// Wykonuje polecenie. Kapitał polityczny i punkty służb pobiera silnik, pieniądze przelewa moduł.
    pub fn execute(&mut self, cmd: Command) -> Result<Outcome, String> {
        let p = self.preview(&cmd)?;
        if let Some(r) = self.editor_apply(&cmd) {
            if r.is_ok() {
                // Zmiana prowadzącego nie ingeruje w dane świata, więc nie odbiera partii oceny.
                self.world.settings.edited |= cmd.action != "editor.control";
                self.log.push((self.world.date, cmd));
            }
            return r;
        }
        let free = matches!(cmd.source, Source::Editor | Source::System);
        if !free {
            let c = self.world.country(cmd.actor);
            if c.politics.capital < p.cost.capital { return Err(format!("za mało kapitału politycznego: potrzeba {:.0}, jest {:.0}", p.cost.capital, c.politics.capital)); }
            if c.services.points < p.cost.covert { return Err(format!("za mało zasobów służb: potrzeba {:.0}, jest {:.0}", p.cost.covert, c.services.points)); }
        }
        let i = self.system_for(&cmd)?;
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        let out = self.systems[i].apply(&mut self.world, &ctx, &cmd)?;
        for s in &self.systems { s.on_command(&mut self.world, &ctx, &cmd); }
        if !free {
            let c = self.world.country_mut(cmd.actor);
            c.politics.capital -= p.cost.capital;
            c.services.points -= p.cost.covert;
        }
        if cmd.source == Source::Editor { self.world.settings.edited = true; }
        if cmd.source != Source::Algorithm { self.log.push((self.world.date, cmd)); }
        Ok(out)
    }

    pub fn step_week(&mut self) {
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        for s in &self.systems { s.week(&mut self.world, &ctx); }
        self.world.week += 1;
        if self.paranoid { self.check().unwrap_or_else(|e| panic!("{e}")); }
    }
    /// Decyzje państw prowadzonych przez algorytm (i przez model, gdy `llm_fallback` zawiera państwo).
    fn decide(&mut self, llm_fallback: &[CountryId]) {
        use rayon::prelude::*;
        let actors: Vec<CountryId> = self.world.countries.iter().filter(|c| c.controller == Controller::Algorithm || llm_fallback.contains(&c.id)).map(|c| c.id).collect();
        let plans: Vec<Vec<Command>> = actors.par_iter().map(|a| self.brain.choose(&self.world, &self.ctx(), *a, self.candidates(*a))).collect();
        // Odmowa (np. stan zmieniło wcześniejsze państwo) jest normalna: ruch przepada.
        for cmd in plans.into_iter().flatten() { let _ = self.execute(cmd); }
    }
    pub fn candidates(&self, actor: CountryId) -> Vec<Candidate> { self.systems.iter().flat_map(|s| s.candidates(&self.world, &self.ctx(), actor)).collect() }
    /// Najmniejszy krok: decyzje, potem tydzień, potem rozliczenie miesiąca (wtedy `true`).
    /// Serwer zwalnia między krokami blokadę, więc klient może czytać świat w trakcie tury.
    /// `llm_fallback`: państwa modelu, dla których odpowiedź nie nadeszła; decyduje algorytm.
    pub fn step(&mut self, llm_fallback: &[CountryId]) -> bool {
        if !self.decided {
            for c in llm_fallback { self.log.push((self.world.date, Command::new(*c, Source::System, FALLBACK, Value::Null))); }
            self.decide(llm_fallback);
            self.decided = true;
            return false;
        }
        if self.world.week < WEEKS_PER_MONTH { self.step_week(); return false; }
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        for s in &self.systems { s.month(&mut self.world, &ctx); }
        if self.world.date.month() == 12 { for s in &self.systems { s.year(&mut self.world, &ctx); } }
        if self.paranoid { self.check().unwrap_or_else(|e| panic!("{e}")); }
        for c in &mut self.world.countries { c.econ.ledger.close_month(); c.explain.close_month(); }
        self.record_history();
        self.world.week = 0;
        self.world.date = self.world.date.plus(1);
        self.decided = false;
        true
    }
    pub fn step_month(&mut self, llm_fallback: &[CountryId]) { while !self.step(llm_fallback) {} }
    /// Czy świat stoi na początku miesiąca. Tylko wtedy wolno wydawać polecenia i zapisywać.
    pub fn at_rest(&self) -> bool { !self.decided && self.world.week == 0 }
    /// Odtwarza partię z ziarna i dziennika do podanej daty.
    pub fn replay(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, seed: u64, lang: &str, log: &[(Date, Command)], until: Date) -> Result<Self, String> {
        let mut e = Self::new(data, systems, brain, seed, lang);
        let mut it = log.iter().peekable();
        while e.world.date < until {
            let mut fallback = vec![];
            while let Some((_, cmd)) = it.next_if(|(d, _)| *d == e.world.date) {
                if cmd.action == FALLBACK { fallback.push(cmd.actor); } else { e.execute(cmd.clone()).map_err(|x| format!("odtwarzanie {}: {x}", cmd.action))?; }
            }
            e.step_month(&fallback);
        }
        Ok(e)
    }
    fn record_history(&mut self) {
        for c in &mut self.world.countries { for (k, v) in metrics(c) { c.history.entry(k.to_string()).or_default().push(v as f32); } }
    }
    /// Niezmienniki świata.
    pub fn check(&self) -> Result<(), String> {
        for c in &self.world.countries {
            c.econ.ledger.check().map_err(|e| format!("{} {:?}: {e}", c.iso3, self.world.date))?;
            for (k, v) in metrics(c) { if !v.is_finite() { return Err(format!("{} {k} = {v}", c.iso3)); } }
            for r in &c.regions { if let Some(g) = r.econ.stock.iter().position(|x| !x.is_finite() || *x < -1e-6) { return Err(format!("{} region {} zapas {} = {}", c.iso3, r.id.0, self.data.goods[g].id, r.econ.stock[g])); } }
        }
        Ok(())
    }
    pub fn query(&self, viewer: Viewer, method: &str, params: &Value) -> Result<Value, String> {
        let (sys, m) = method.split_once('.').ok_or("metoda musi mieć postać moduł.nazwa")?;
        self.systems.iter().filter(|s| s.id() == sys).find_map(|s| s.query(&self.world, &self.ctx(), viewer, m, params)).unwrap_or_else(|| Err(format!("nieznana metoda {method}")))
    }

    // --- edytor świata ---
    /// `editor.set {path, value}`: pole świata po ścieżce, np. "countries/33/politics/approval".
    /// `editor.money {country, account, amount}`: emisja lub umorzenie na koncie, z zachowaniem księgi.
    /// `editor.control {country, controller}`: kto prowadzi państwo.
    pub const EDITOR_ACTIONS: [&'static str; 3] = ["editor.set", "editor.money", "editor.control"];
    fn editor_preview(&self, cmd: &Command) -> Option<Result<Preview, String>> {
        if !Self::EDITOR_ACTIONS.contains(&cmd.action.as_str()) { return None; }
        Some(if cmd.source == Source::Editor || cmd.action == "editor.control" { Ok(Preview::default()) } else { Err("tylko w trybie edytora".into()) })
    }
    fn editor_apply(&mut self, cmd: &Command) -> Option<Result<Outcome, String>> {
        let run = |e: &mut Self| -> Result<Outcome, String> {
            match cmd.action.as_str() {
                "editor.set" => e.set_path(cmd.str("path")?, cmd.params.get("value").cloned().unwrap_or(Value::Null))?,
                "editor.money" => {
                    let c = cmd.country(&e.data, "country")?;
                    let (acc, amt) = (crate::ledger::Acc(cmd.num("account")? as u32), cmd.num("amount")?);
                    let l = &mut e.world.country_mut(c).econ.ledger;
                    if amt >= 0.0 { l.issue(acc, amt, crate::ledger::Flow::Other); } else { l.retire(acc, -amt, crate::ledger::Flow::Other); }
                }
                _ => {
                    let c = cmd.country(&e.data, "country")?;
                    e.world.country_mut(c).controller = serde_json::from_value(cmd.params["controller"].clone()).map_err(|x| x.to_string())?;
                }
            }
            let cause = e.world.cause(None, "cause.editor", args! {}, true);
            Ok(Outcome::ok("result.editor", cause))
        };
        if !Self::EDITOR_ACTIONS.contains(&cmd.action.as_str()) { return None; }
        Some(run(self))
    }
    fn set_path(&mut self, path: &str, value: Value) -> Result<(), String> {
        if path.contains("ledger") || path.ends_with("/acc") { return Err("salda zmienia editor.money".into()); }
        let parts: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
        fn edit<T: Serialize + serde::de::DeserializeOwned>(t: &mut T, rest: &[&str], value: Value) -> Result<(), String> {
            let mut v = serde_json::to_value(&*t).map_err(|e| e.to_string())?;
            let slot = v.pointer_mut(&format!("/{}", rest.join("/"))).ok_or("nie ma takiego pola")?;
            *slot = value;
            *t = serde_json::from_value(v).map_err(|e| format!("zła wartość: {e}"))?;
            Ok(())
        }
        let ix = |s: Option<&&str>, n: usize| s.and_then(|x| x.parse::<usize>().ok()).filter(|i| *i < n).ok_or("zły indeks".to_string());
        match parts.first() {
            Some(&"countries") => {
                let i = ix(parts.get(1), self.world.countries.len())?;
                let c = &mut self.world.countries[i];
                match (parts.get(2), parts.len()) {
                    (Some(&"regions"), n) if n > 4 => { let r = ix(parts.get(3), c.regions.len())?; edit(&mut c.regions[r], &parts[4..], value) }
                    (Some(&"firms"), n) if n > 4 => { let r = ix(parts.get(3), c.firms.len())?; edit(&mut c.firms[r], &parts[4..], value) }
                    (Some(&"politics"), n) if n > 3 => edit(&mut c.politics, &parts[3..], value),
                    (Some(&"society"), n) if n > 3 => edit(&mut c.society, &parts[3..], value),
                    (Some(&"military"), n) if n > 3 => edit(&mut c.military, &parts[3..], value),
                    (Some(&"services"), n) if n > 3 => edit(&mut c.services, &parts[3..], value),
                    (Some(&"policies"), 4) => { let p = ix(parts.get(3), c.policies.len())?; c.policies[p] = value.as_f64().ok_or("oczekiwano liczby")?; Ok(()) }
                    (Some(&"econ"), n) if n > 4 && parts[3] == "m" => edit(&mut c.econ.m, &parts[4..], value),
                    _ => Err("tego pola nie można edytować".into()),
                }
            }
            Some(&"people") if parts.len() > 2 => { let i = ix(parts.get(1), self.world.people.len())?; edit(&mut self.world.people[i], &parts[2..], value) }
            Some(&"diplomacy") if parts.len() > 1 => edit(&mut self.world.diplomacy, &parts[1..], value),
            Some(&"crypto") if parts.len() > 1 => edit(&mut self.world.crypto, &parts[1..], value),
            Some(&"network") if parts.len() > 1 => edit(&mut self.world.network, &parts[1..], value),
            _ => Err("tego pola nie można edytować".into()),
        }
    }

    // --- zapis ---
    pub fn save(&self) -> Result<Vec<u8>, String> {
        #[derive(Serialize)]
        struct SaveRef<'a> { version: u32, world: &'a World, log: &'a [(Date, Command)] }
        let raw = rmp_serde::to_vec_named(&SaveRef { version: SAVE_VERSION, world: &self.world, log: &self.log }).map_err(|e| e.to_string())?;
        zstd::encode_all(&raw[..], 3).map_err(|e| e.to_string())
    }
    pub fn load(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, bytes: &[u8]) -> Result<Self, String> {
        let raw = zstd::decode_all(bytes).map_err(|e| format!("uszkodzony zapis: {e}"))?;
        let mut s: Save = rmp_serde::from_slice(&raw).map_err(|e| format!("uszkodzony zapis: {e}"))?;
        if s.version != SAVE_VERSION { return Err(format!("zapis w wersji {}, gra obsługuje {SAVE_VERSION}", s.version)); }
        if s.world.countries.len() != data.countries.len() || s.world.region_loc.len() != data.regions.len() { return Err("zapis pochodzi z innej wersji danych świata".into()); }
        s.world.ties.reindex();
        Ok(Self::assemble(data, systems, brain, s.world, s.log))
    }
    /// Odcisk stanu świata do testów powtarzalności.
    pub fn fingerprint(&self) -> u64 {
        let raw = rmp_serde::to_vec(&self.world).unwrap_or_default();
        raw.chunks(8).fold(0, |h, c| rng::mix(h ^ c.iter().fold(0u64, |a, b| (a << 8) | *b as u64)))
    }
    /// Streszczenie dla list i paska stanu.
    pub fn status(&self) -> Value { json!({"year": self.world.date.year(), "month": self.world.date.month(), "edited": self.world.settings.edited, "seed": self.world.seed}) }
}
