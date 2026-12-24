use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Fx {
    #[serde(flatten)] pub num: BTreeMap<String, Value>,
    #[serde(rename = "do")] pub deeds: Vec<String>,
}
impl Fx { pub fn values(&self) -> impl Iterator<Item = (&str, f64)> { self.num.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.as_str(), x))) } }
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Branch { pub to: String, pub end: String, pub fx: Fx }
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Choice {
    pub id: String, pub lean: String, pub hours: f64, #[serde(rename = "if")] pub needs: Vec<String>, pub capital: f64, pub covert: f64, pub gdp: f64,
    pub base: f64, pub odds: BTreeMap<String, f64>, pub ok: Branch, pub fail: Branch,
}
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Wire { pub id: String, pub at: f64, pub need: f64, pub from: String, pub kind: String, #[serde(rename = "if")] pub needs: Vec<String>, pub fx: Fx }
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Phase { pub id: String, pub hours: f64, pub feed: Vec<Wire>, pub options: Vec<Choice>, pub late: Branch }
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Ending { pub id: String, pub tone: String, pub importance: f64, pub fx: Fx }
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Script { pub id: String, pub icon: String, pub importance: f64, pub rest: i32, pub cast: BTreeMap<String, String>, pub gauges: BTreeMap<String, f64>, pub phases: Vec<Phase>, pub endings: Vec<Ending> }
impl Script {
    pub fn phase(&self, id: &str) -> Option<&Phase> { self.phases.iter().find(|p| p.id == id) }
    pub fn ending(&self, id: &str) -> Option<&Ending> { self.endings.iter().find(|e| e.id == id) }
}
pub fn all(d: &GameData) -> &'static [Script] {
    static B: OnceLock<Vec<Script>> = OnceLock::new();
    B.get_or_init(|| serde_json::from_value(d.extra("politics/crises.json").expect("missing data/politics/crises.json")).unwrap_or_else(|e| panic!("data/politics/crises.json: {e}")))
}
pub fn get<'a>(d: &GameData, id: &str) -> Option<&'a Script> { all(d).iter().find(|s| s.id == id) }
pub const GAUGES: [&str; 5] = ["tension", "edge", "trust", "public", "intel"];
