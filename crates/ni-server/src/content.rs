use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Content { pub law: LawContent, pub talk: TalkContent, pub press: PressContent }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawContent { pub letters: usize, pub rounds: usize, pub answer: u32, pub firms: usize, pub quoted: f64, pub stem: usize, pub decisions: Vec<String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TalkContent { pub answer: u32, pub turns: usize, pub earlier: usize, pub months: i32, pub laws: usize, pub states: usize, pub lines: usize, pub commitments: usize, pub promises: usize }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressContent { pub articles: usize, pub part: usize, pub answer: u32 }
impl Content {
    pub fn of(data: &GameData) -> &'static Content { data.table(|d| serde_json::from_value(d.extra("llm/content.json").expect("data/llm/content.json")).expect("data/llm/content.json")) }
}
