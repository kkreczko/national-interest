use crate::{lab, scenario::Words};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

pub const FORMAT: u32 = 1;
const MAX_BYTES: u64 = 1 << 20;
const MAX_FILES: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit { #[default] Index, Rate, Level }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Span { #[default] End, Average }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lesson {
    pub id: String, pub format: u32, pub order: u32, pub minutes: u32, pub start: i32, pub seed: u64, pub country: String,
    pub awake: Vec<String>, pub setup: Vec<lab::Step>, pub warm: u32, pub tasks: Vec<Task>,
    pub limits: u32, pub debates: u32, pub sandbox: u32,
    pub words: BTreeMap<String, Words>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Task { pub id: String, pub months: u32, pub runs: u32, pub choices: Vec<Choice>, pub figures: Vec<Figure>, pub path: Vec<String>, pub beside: Option<Beside>, pub limits: Vec<u32>, pub debates: Vec<u32> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice { pub id: String, pub action: Option<String>, pub fixed: Map, pub given: Map }
type Map = serde_json::Map<String, Value>;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Figure { pub key: String, pub unit: Unit, pub topic: String, pub by: Span, pub log: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Beside { pub case: String, pub months: u32, pub lines: Vec<Line> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Line { pub series: String, pub figure: String, pub from: String, pub label: String }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record { pub id: String, pub unit: Unit, pub from: String, pub every: u32, pub values: Vec<Option<f64>>, pub source: String, pub address: String, pub code: String, pub fetched: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case { pub id: String, pub series: Vec<Record> }

pub fn month(s: &str) -> Option<i32> { let (y, m) = s.split_once('-')?; let (y, m): (i32, u32) = (y.parse().ok()?, m.parse().ok()?); (1..=12).contains(&m).then(|| y * 12 + m as i32 - 1) }

impl Choice {
    pub fn step(&self, country: &str, title: &str) -> Option<lab::Step> {
        let mut p = Map::new();
        if self.action.as_deref() == Some("politics.decree") { p.insert("title".into(), json!(title)); }
        p.extend(self.given.clone());
        p.extend(self.fixed.clone());
        self.action.as_ref().map(|a| lab::Step { action: a.clone(), params: Value::Object(p), after: 0, country: Some(country.into()) })
    }
}
impl Lesson {
    pub fn say(&self, d: &GameData, key: &str) -> Value {
        if let Some(w) = self.words.get(key) { return json!(w); }
        let full = format!("lesson.{}.{key}", self.id);
        json!({"pl": d.text("pl", &full), "en": d.text("en", &full)})
    }
    pub fn lacks(&self, d: &GameData) -> Vec<String> {
        let mut want: Vec<String> = ["name", "about"].map(String::from).to_vec();
        for t in &self.tasks {
            want.extend(["title", "text", "after"].map(|k| format!("task.{}.{k}", t.id)));
            want.extend(t.beside.iter().flat_map(|b| &b.lines).filter(|x| !x.label.is_empty()).map(|x| format!("line.{}", x.label)));
            for c in &t.choices { want.extend(["name", "about"].map(|k| format!("task.{}.{}.{k}", t.id, c.id))); }
        }
        want.extend((1..=self.limits).map(|i| format!("limit.{i}")));
        want.extend((1..=self.debates).flat_map(|i| ["title", "one", "other"].map(|k| format!("debate.{i}.{k}"))));
        want.extend((1..=self.sandbox).map(|i| format!("sandbox.{i}")));
        want.into_iter().filter(|k| !self.words.contains_key(k) && !d.has_text(&format!("lesson.{}.{k}", self.id))).collect()
    }
    pub fn check(&self, d: &GameData) -> Result<(), String> {
        if self.format > FORMAT { return Err("this lesson needs a newer version of the game".into()); }
        d.find_country(&self.country).ok_or(format!("unknown country {}", self.country))?;
        if self.tasks.is_empty() || self.tasks.len() > 8 { return Err("a lesson has between 1 and 8 tasks".into()); }
        if self.warm > 60 { return Err("the world of a lesson can be prepared for at most 60 months".into()); }
        let known: Vec<String> = crate::every_system().iter().flat_map(|x| x.actions(d)).map(|a| a.id.to_string()).collect();
        for a in self.setup.iter().map(|s| s.action.as_str()).chain(self.tasks.iter().flat_map(|t| t.choices.iter().filter_map(|c| c.action.as_deref()))) { if a != lab::LAW && !known.iter().any(|k| k == a) { return Err(format!("unknown action {a}")); } }
        for t in &self.tasks {
            if !(12..=60).contains(&t.months) || t.months % 12 != 0 || !(1..=10).contains(&t.runs) { return Err(format!("task {}: choose 1 to 5 whole years and 1 to 10 repetitions", t.id)); }
            if t.choices.is_empty() || t.choices.len() > 4 || t.figures.is_empty() { return Err(format!("task {} needs 1 to 4 choices and at least one figure", t.id)); }
            if let Some(b) = &t.beside {
                let case = case(d, &b.case)?;
                for l in &b.lines {
                    if month(&l.from).is_none() || !case.series.iter().any(|s| s.id == l.series) { return Err(format!("task {}: unknown series {} of {}", t.id, l.series, b.case)); }
                    if !t.figures.iter().any(|f| f.key == l.figure) { return Err(format!("task {}: {} is not among its figures", t.id, l.figure)); }
                }
            }
        }
        if let Some(k) = self.lacks(d).first() { return Err(format!("lesson {} has no text “{k}”", self.id)); }
        Ok(())
    }
}
pub fn case(d: &GameData, id: &str) -> Result<Case, String> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err(format!("there is no historical case “{id}”")); }
    let text = fs::read_to_string(d.root.join(format!("lessons/history/{id}.json"))).map_err(|_| format!("there is no historical case “{id}”"))?;
    serde_json::from_str(&text).map_err(|e| format!("history/{id}.json: {e}"))
}
fn open(p: &Path) -> Result<Lesson, String> {
    if fs::metadata(p).map_err(|e| e.to_string())?.len() > MAX_BYTES { return Err("the file is too large for a lesson".into()); }
    let l: Lesson = serde_json::from_str(&fs::read_to_string(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(Lesson { id: p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), ..l })
}
pub fn shelf(d: &GameData, own: Option<&Path>) -> Vec<Lesson> {
    let mut out: Vec<Lesson> = vec![];
    for dir in [Some(d.root.join("lessons")), own.map(Path::to_path_buf)].into_iter().flatten() {
        let mut files: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect();
        files.sort();
        for p in files.into_iter().take(MAX_FILES) {
            match open(&p) { Ok(l) if out.iter().all(|x| x.id != l.id) => out.push(l), Ok(l) => eprintln!("lesson {} exists already", l.id), Err(e) => eprintln!("{}: {e}", p.display()) }
        }
    }
    out.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
    out
}
