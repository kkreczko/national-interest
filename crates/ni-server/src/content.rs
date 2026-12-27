use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Content { pub law: LawContent }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawContent { pub letters: usize, pub rounds: usize, pub answer: u32, pub firms: usize, pub quoted: f64, pub stem: usize, pub decisions: Vec<String> }
impl Content {
    pub fn of(data: &GameData) -> &'static Content { data.table(|d| serde_json::from_value(d.extra("llm/content.json").expect("data/llm/content.json")).expect("data/llm/content.json")) }
}
