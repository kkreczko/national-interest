//! Kontrakt modułów: system, akcje, polecenia, podgląd skutków.
use crate::{data::GameData, ids::*, laws::LawOp, model::*, rng::Rng};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source { Player, Algorithm, Llm, Editor, System }

/// Jedyna droga ingerencji w świat. Dziennik poleceń + ziarno odtwarza partię.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Command { pub actor: CountryId, pub source: Source, pub action: String, #[serde(default)] pub params: Value }
impl Command {
    pub fn new(actor: CountryId, source: Source, action: &str, params: Value) -> Self { Command { actor, source, action: action.into(), params } }
    fn get(&self, k: &str) -> Result<&Value, String> { self.params.get(k).filter(|v| !v.is_null()).ok_or(format!("brak parametru „{k}”")) }
    pub fn str(&self, k: &str) -> Result<&str, String> { self.get(k)?.as_str().ok_or(format!("„{k}” ma być tekstem")) }
    pub fn num(&self, k: &str) -> Result<f64, String> { self.get(k)?.as_f64().filter(|x| x.is_finite()).ok_or(format!("„{k}” ma być liczbą")) }
    pub fn opt_num(&self, k: &str, default: f64) -> f64 { self.num(k).unwrap_or(default) }
    pub fn flag(&self, k: &str) -> bool { self.params.get(k).and_then(Value::as_bool).unwrap_or(false) }
    pub fn entity(&self, k: &str) -> Result<EntityRef, String> { self.str(k)?.parse() }
    /// Państwo po kodzie ISO3 albo jako "country:N".
    pub fn country(&self, d: &GameData, k: &str) -> Result<CountryId, String> {
        let s = self.str(k)?;
        if let Some(c) = d.find_country(s) { return Ok(c); }
        match s.parse() { Ok(EntityRef::Country(c)) if c.i() < d.countries.len() => Ok(c), _ => Err(format!("nieznane państwo {s}")) }
    }
    pub fn person(&self, w: &World, k: &str) -> Result<PersonId, String> {
        match self.entity(k)? { EntityRef::Person(p) if p.i() < w.people.len() => Ok(p), e => Err(format!("{e} to nie osoba")) }
    }
    /// Lista podmiotów, np. wtajemniczeni.
    pub fn entities(&self, k: &str) -> Result<Vec<EntityRef>, String> {
        let Some(v) = self.params.get(k) else { return Ok(vec![]) };
        serde_json::from_value(v.clone()).map_err(|e| format!("„{k}”: {e}"))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Country, Region, Good, Industry, Policy, Text, Bool,
    /// Podmiot jednego z rodzajów: "person", "firm", "party", …
    Entity { kinds: Vec<String> },
    /// Wtajemniczeni wybierani przez gracza.
    Insiders,
    Number { min: f64, max: f64, unit: String },
    Choice { options: Vec<String> },
    /// Lista `LawOp` lub tekst ustawy.
    Law,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamDef { pub id: String, #[serde(flatten)] pub kind: ParamKind, pub optional: bool }
pub fn param(id: &str, kind: ParamKind) -> ParamDef { ParamDef { id: id.into(), kind, optional: false } }
pub fn optional(id: &str, kind: ParamKind) -> ParamDef { ParamDef { id: id.into(), kind, optional: true } }

/// Definicja akcji: formularz w kliencie, ruch AI i schemat dla modelu powstają z tego samego.
/// Teksty: `action.<id>` i `action.<id>.desc`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionDef { pub id: String, pub domain: String, pub secret: bool, pub params: Vec<ParamDef>, /// Tylko edytor świata.
    pub editor: bool }
pub fn action(id: &str, domain: &str, secret: bool, params: Vec<ParamDef>) -> ActionDef { ActionDef { id: id.into(), domain: domain.into(), secret, params, editor: false } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost { /// Kapitał polityczny.
    pub capital: f64, /// Mln waluty lokalnej, jednorazowo ze skarbu.
    pub money: f64, /// Punkty służb.
    pub covert: f64 }

/// Prognoza pokazywana przed zatwierdzeniem; liczona z wiedzy państwa, więc może się mylić.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Preview {
    pub cost: Cost,
    /// (podmiot, −1..1, klucz powodu `why.*`)
    pub winners: Vec<(EntityRef, f64, String)>, pub losers: Vec<(EntityRef, f64, String)>,
    /// Osoby, bez których nie da się tego wykonać.
    pub required: Vec<PersonId>,
    /// Szansa powodzenia, jeśli dotyczy.
    pub success: Option<f64>,
    /// Klucze ostrzeżeń `warn.*`.
    pub warnings: Vec<String>,
    /// Przewidywane zmiany wskaźników.
    pub effects: BTreeMap<String, f64>,
}

/// Przewidywany skutek zmiany prawa dla podmiotu; `money` w mln waluty lokalnej rocznie, `key` to powód `why.*`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exposure { pub target: EntityRef, pub magnitude: f64, pub money: f64, pub key: String }

/// Propozycja ruchu dla AI (algorytmu i modelu). `value`: wkład w cele z `AiState::goals`, ok. −1..1.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate { pub action: String, pub params: Value, pub value: BTreeMap<String, f64>, pub key: String, pub args: Args }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Outcome { pub cause: Option<CauseId>, /// Klucz komunikatu `result.*` i jego parametry.
    pub key: String, pub args: Args, pub data: Value }
impl Outcome { pub fn ok(key: &str, cause: CauseId) -> Self { Outcome { cause: Some(cause), key: key.into(), ..Default::default() } } }

/// Kto pyta. Bez `omniscient` odpowiedź zawiera tylko to, co wie `country`.
#[derive(Clone, Copy, Debug)]
pub struct Viewer { pub country: Option<CountryId>, pub omniscient: bool }
impl Viewer {
    pub fn sees(&self, c: CountryId) -> bool { self.omniscient || self.country == Some(c) }
}

pub struct Ctx<'a> { pub data: &'a GameData, pub seed: u64, pub tick: u64, pub systems: &'a [Box<dyn System>] }
impl Ctx<'_> {
    /// Generator dla (chwila, znacznik, sól). Sól: np. numer państwa lub osoby.
    pub fn rng(&self, tag: &str, salt: u64) -> Rng { Rng::derive(self.seed, self.tick, tag, salt) }
    /// Kto zyska, a kto straci na zmianie prawa, zdaniem wszystkich modułów.
    pub fn exposure(&self, w: &World, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
        let mut all: Vec<Exposure> = self.systems.iter().flat_map(|s| s.exposure(w, self, actor, ops)).collect();
        all.sort_by(|a, b| b.magnitude.abs().total_cmp(&a.magnitude.abs()));
        all
    }
}

#[allow(unused_variables)]
pub trait System: Send + Sync {
    fn id(&self) -> &'static str;
    /// Uzupełnia świat startowy. Kolejność jak w rejestrze.
    fn init(&self, w: &mut World, ctx: &Ctx) {}
    fn week(&self, w: &mut World, ctx: &Ctx) {}
    fn month(&self, w: &mut World, ctx: &Ctx) {}
    fn year(&self, w: &mut World, ctx: &Ctx) {}
    fn actions(&self) -> Vec<ActionDef> { vec![] }
    /// Koszt i prognoza; błąd = akcja niemożliwa (powód dla gracza).
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { Ok(Preview::default()) }
    /// Wykonanie. Silnik wcześniej sprawdził i pobrał koszt z `preview`.
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { Err(format!("{} nie obsługuje {}", self.id(), cmd.action)) }
    /// Każde wykonane polecenie dowolnego modułu (np. do dziennika decyzji AI).
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) {}
    /// Skutki zmiany prawa w dziedzinie modułu (bez zmieniania świata).
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { vec![] }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { vec![] }
    /// Dane dla paneli klienta; `method` bez przedrostka modułu. `None` = nieznana metoda.
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { None }
}
