use crate::config::{Kind, Provider, Task};
use ni_core::prelude::GameData;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    #[serde(default)] pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub price_in: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub price_out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub price_cached: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    pub base_url: String,
    pub key_page: String,
    pub models_read: String,
    pub model: String,
    #[serde(default)] pub tasks: BTreeMap<Task, String>,
    #[serde(default)] pub leave_out: Vec<String>,
    pub models: Vec<Model>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trial { pub list_seconds: u64, pub answer_seconds: u64, pub answer_tokens: u32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thinking { pub tasks: BTreeMap<Task, String>, pub fields: BTreeMap<String, BTreeMap<String, Value>> }
impl Thinking {
    pub fn ways(&self, provider: &str, model: &str, task: Option<Task>) -> Vec<Value> {
        let much = task.and_then(|t| self.tasks.get(&t)).map_or("full", String::as_str);
        let own = self.fields.get(provider).or_else(|| self.fields.get("other"));
        let from = LEVELS.iter().position(|l| *l == much).unwrap_or(LEVELS.len());
        let mut out: Vec<Value> = vec![];
        for l in &LEVELS[from..] { if let Some(f) = own.and_then(|o| o.get(&format!("{l} {model}")).or_else(|| o.get(*l))) { if !out.contains(f) { out.push(f.clone()); } } }
        out.push(Value::Null);
        out
    }
}
const LEVELS: [&str; 2] = ["none", "low"];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Patience { pub player_seconds: u64, pub press_seconds: u64, pub thinking_tokens: u32, pub thinking_tokens_after_cut: u32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Catalogue { pub read_on: String, pub test: Trial, pub patience: Patience, pub thinking: Thinking, pub typical: BTreeMap<Task, (u64, u64)>, pub providers: Vec<Shop> }

impl Catalogue {
    pub fn of(&self, id: &str) -> Option<&Shop> { self.providers.iter().find(|s| s.id == id) }
}
pub fn catalogue() -> &'static Catalogue {
    static READ: OnceLock<Catalogue> = OnceLock::new();
    READ.get_or_init(|| {
        let file = GameData::locate().join("llm/providers.json");
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    })
}
pub fn presets() -> Vec<Provider> {
    catalogue().providers.iter().map(|s| {
        let m = s.models.iter().find(|m| m.id == s.model).cloned().unwrap_or_default();
        Provider { id: s.id.clone(), label: s.label.clone(), kind: s.kind, base_url: s.base_url.clone(), model: s.model.clone(), price_in: m.price_in.unwrap_or(0.0), price_out: m.price_out.unwrap_or(0.0), price_cached: m.price_cached, needs_key: true, at_once: None }
    }).collect()
}
