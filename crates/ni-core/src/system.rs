use crate::{calls::Call, card::{Card, CardAsk}, data::GameData, ids::*, laws::LawOp, model::*, rng::Rng};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source { Player, Algorithm, Llm, Editor, System }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Command { pub actor: CountryId, pub source: Source, pub action: String, #[serde(default)] pub params: Value }
impl Command {
    pub fn new(actor: CountryId, source: Source, action: &str, params: Value) -> Self { Command { actor, source, action: action.into(), params } }
    fn get(&self, k: &str) -> Result<&Value, String> { self.params.get(k).filter(|v| !v.is_null()).ok_or(format!("missing parameter “{k}”")) }
    pub fn str(&self, k: &str) -> Result<&str, String> { self.get(k)?.as_str().ok_or(format!("“{k}” must be text")) }
    pub fn num(&self, k: &str) -> Result<f64, String> { self.get(k)?.as_f64().filter(|x| x.is_finite()).ok_or(format!("“{k}” must be a number")) }
    pub fn opt_num(&self, k: &str, default: f64) -> f64 { self.num(k).unwrap_or(default) }
    pub fn flag(&self, k: &str) -> bool { self.params.get(k).and_then(Value::as_bool).unwrap_or(false) }
    pub fn entity(&self, k: &str) -> Result<EntityRef, String> { self.str(k)?.parse() }
    pub fn country(&self, d: &GameData, k: &str) -> Result<CountryId, String> {
        if let Some(i) = self.get(k)?.as_f64().filter(|i| *i >= 0.0 && (*i as usize) < d.countries.len()) { return Ok(CountryId(i as u16)); }
        let s = self.str(k)?;
        if let Some(c) = d.find_country(s) { return Ok(c); }
        match s.parse() { Ok(EntityRef::Country(c)) if c.i() < d.countries.len() => Ok(c), _ => Err(format!("unknown country {s}")) }
    }
    pub fn person(&self, w: &World, k: &str) -> Result<PersonId, String> {
        match self.entity(k)? { EntityRef::Person(p) if p.i() < w.people.len() => Ok(p), e => Err(format!("{e} is not a person")) }
    }
    pub fn entities(&self, k: &str) -> Result<Vec<EntityRef>, String> {
        let Some(v) = self.params.get(k) else { return Ok(vec![]) };
        serde_json::from_value(v.clone()).map_err(|e| format!("“{k}”: {e}"))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Country, Region, Good, Industry, Policy, Text, Bool,
    Entity { kinds: Vec<String> },
    Insiders,
    Number { min: f64, max: f64, unit: String },
    Choice { options: Vec<String> },
    Law,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamDef { pub id: String, #[serde(flatten)] pub kind: ParamKind, pub optional: bool }
pub fn param(id: &str, kind: ParamKind) -> ParamDef { ParamDef { id: id.into(), kind, optional: false } }
pub fn optional(id: &str, kind: ParamKind) -> ParamDef { ParamDef { id: id.into(), kind, optional: true } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionDef { pub id: String, pub domain: String, pub secret: bool, pub params: Vec<ParamDef>,
    pub editor: bool }
pub fn action(id: &str, domain: &str, secret: bool, params: Vec<ParamDef>) -> ActionDef { ActionDef { id: id.into(), domain: domain.into(), secret, params, editor: false } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    pub capital: f64,
    pub money: f64,
    pub covert: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Preview {
    pub cost: Cost,
    pub winners: Vec<(EntityRef, f64, String)>, pub losers: Vec<(EntityRef, f64, String)>,
    pub required: Vec<PersonId>,
    pub success: Option<f64>,
    pub warnings: Vec<String>,
    pub effects: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exposure { pub target: EntityRef, pub magnitude: f64, pub money: f64, pub key: String }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate { pub action: String, pub params: Value, pub value: BTreeMap<String, f64>, pub key: String, pub args: Args }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Outcome { pub cause: Option<CauseId>,
    pub key: String, pub args: Args, pub data: Value }
impl Outcome { pub fn ok(key: &str, cause: CauseId) -> Self { Outcome { cause: Some(cause), key: key.into(), ..Default::default() } } }

#[derive(Clone, Copy, Debug)]
pub struct Viewer { pub country: Option<CountryId>, pub omniscient: bool }
impl Viewer {
    pub fn sees(&self, c: CountryId) -> bool { self.omniscient || self.country == Some(c) }
}

pub struct Ctx<'a> { pub data: &'a GameData, pub seed: u64, pub tick: u64, pub systems: &'a [Box<dyn System>] }
impl Ctx<'_> {
    pub fn rng(&self, tag: &str, salt: u64) -> Rng { Rng::derive(self.seed, self.tick, tag, salt) }
    pub fn exposure(&self, w: &World, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
        let mut all: Vec<Exposure> = self.systems.iter().flat_map(|s| s.exposure(w, self, actor, ops)).collect();
        all.sort_by(|a, b| b.magnitude.abs().total_cmp(&a.magnitude.abs()));
        all
    }
    pub fn calls(&self, w: &World, actor: CountryId) -> Vec<Call> { let bench = w.country(actor).politics.tenure.bench.is_some(); self.systems.iter().flat_map(|s| s.calls(w, self, actor)).filter(|k| !bench || k.class == "opposition").collect() }
}

#[allow(unused_variables)]
pub trait System: Send + Sync {
    fn id(&self) -> &'static str;
    fn init(&self, w: &mut World, ctx: &Ctx) {}
    fn opening(&self, w: &mut World, ctx: &Ctx) {}
    fn week(&self, w: &mut World, ctx: &Ctx) {}
    fn month(&self, w: &mut World, ctx: &Ctx) {}
    fn year(&self, w: &mut World, ctx: &Ctx) {}
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) {}
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { vec![] }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { Ok(Preview::default()) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { Err(format!("{} does not handle {}", self.id(), cmd.action)) }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) {}
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { vec![] }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { vec![] }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { vec![] }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { None }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { None }
}

pub struct Dormant(pub Box<dyn System>);
impl System for Dormant {
    fn id(&self) -> &'static str { self.0.id() }
    fn init(&self, w: &mut World, ctx: &Ctx) { self.0.init(w, ctx) }
    fn opening(&self, w: &mut World, ctx: &Ctx) { self.0.opening(w, ctx) }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { self.0.territory(w, ctx, change) }
    fn actions(&self, d: &GameData) -> Vec<ActionDef> { self.0.actions(d) }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { self.0.preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { self.0.apply(w, ctx, cmd) }
    fn on_command(&self, w: &mut World, ctx: &Ctx, cmd: &Command) { self.0.on_command(w, ctx, cmd) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { self.0.exposure(w, ctx, actor, ops) }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { self.0.calls(w, ctx, actor) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { self.0.query(w, ctx, viewer, method, params) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { self.0.card(w, ctx, ask) }
}

pub fn lab(all: Vec<Box<dyn System>>, only: Option<&str>, without: Option<&str>) -> Result<Vec<Box<dyn System>>, String> {
    let list = |x: Option<&str>| -> Vec<String> { x.unwrap_or_default().split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect() };
    let (keep, drop) = (list(only), list(without));
    let known: Vec<&str> = all.iter().map(|s| s.id()).collect();
    if let Some(k) = keep.iter().chain(&drop).find(|k| !known.contains(&k.as_str())) { return Err(format!("unknown system {k}; the systems are {}", known.join(", "))); }
    Ok(all.into_iter().map(|s| { let on = (keep.is_empty() || keep.iter().any(|k| k == s.id())) && !drop.iter().any(|k| k == s.id()); if on { s } else { Box::new(Dormant(s)) as Box<dyn System> } }).collect())
}

