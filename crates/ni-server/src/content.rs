use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Content { pub law: LawContent, pub talk: TalkContent, pub press: PressContent, pub facts: FactContent, pub why: WhyContent, pub speech: SpeechContent }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhyContent { pub answer: u32, pub asked: usize, pub near: usize, pub stem: usize, pub ahead: u32, pub copies: usize, pub study_capital: f64, pub least: f64, pub times: f64, pub shown: usize, pub supposed: String, pub skipped: String, pub words: std::collections::BTreeMap<String, String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeechContent { pub answer: u32, pub promises: usize, pub vows: String, pub topics: std::collections::BTreeMap<String, String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactContent { pub months: usize, pub least: usize, pub steady: f64 }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawContent { pub letters: usize, pub rounds: usize, pub answer: u32, pub firms: usize, pub nominees: usize, pub quoted: f64, pub stem: usize, pub border: String, pub decisions: Vec<String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TalkContent { pub answer: u32, pub turns: usize, pub earlier: usize, pub months: i32, pub laws: usize, pub states: usize, pub lines: usize, pub commitments: usize, pub promises: usize, pub ultimatum: String, pub coalition: String }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressContent { pub articles: usize, pub part: usize, pub answer: u32, pub beside: std::collections::BTreeMap<String, String> }
impl Content {
    pub fn of(data: &GameData) -> &'static Content { data.table(|d| serde_json::from_value(d.extra("llm/content.json").expect("data/llm/content.json")).expect("data/llm/content.json")) }
}
