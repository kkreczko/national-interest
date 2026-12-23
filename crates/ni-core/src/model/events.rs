use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};

pub type Args = std::collections::BTreeMap<String, serde_json::Value>;
/// `args!{"who" => EntityRef, "n" => 3}`
#[macro_export]
macro_rules! args { ($($k:literal => $v:expr),* $(,)?) => {{
    #[allow(unused_mut)] let mut m = $crate::model::Args::new();
    $( m.insert($k.to_string(), $crate::serde_json::json!($v)); )*
    m
}} }

/// Źródło zmian w świecie: ustawa, akcja, wydarzenie. Tekst: klucz `cause.*`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cause { pub date: Date, pub actor: Option<CountryId>, pub key: String, pub args: Args, pub secret: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Visibility { Public, /// Wiedzą tylko wymienione państwa.
    Secret(Vec<CountryId>) }

/// Zdarzenie dla gazety, raportów i mapy. Tekst: klucze `event.<key>.title` i `event.<key>.body`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: u32, pub date: Date, pub key: String, pub args: Args,
    pub countries: Vec<CountryId>, pub entities: Vec<EntityRef>, pub region: Option<RegionId>,
    /// 0..100; próg przerwania tury ustawia gracz.
    pub importance: f64,
    pub visibility: Visibility, pub cause: Option<CauseId>,
}
impl Event {
    pub fn new(key: &str, importance: f64) -> Self {
        Event { id: 0, date: Date(0), key: key.into(), args: Args::new(), countries: vec![], entities: vec![], region: None, importance, visibility: Visibility::Public, cause: None }
    }
    pub fn args(mut self, a: Args) -> Self { self.args = a; self }
    pub fn country(mut self, c: CountryId) -> Self { if !self.countries.contains(&c) { self.countries.push(c); } self }
    pub fn entity(mut self, e: EntityRef) -> Self { self.entities.push(e); self }
    pub fn region(mut self, r: RegionId) -> Self { self.region = Some(r); self }
    pub fn cause(mut self, c: CauseId) -> Self { self.cause = Some(c); self }
    pub fn secret(mut self, known: Vec<CountryId>) -> Self { self.visibility = Visibility::Secret(known); self }
    pub fn visible_to(&self, c: CountryId) -> bool { match &self.visibility { Visibility::Public => true, Visibility::Secret(k) => k.contains(&c) } }
}
