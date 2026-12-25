use ni_core::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

pub const FORMAT: u64 = 1;
pub const MAX_BYTES: usize = 256 << 10;
pub const MAX_STEPS: usize = 400;
pub const MAX_MOMENTS: usize = 60;
const MAX_TEXT: usize = 4000;
const MAX_LIST: usize = 400;
const MAX_DEPTH: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Words { pub pl: String, pub en: String }
impl Words {
    pub fn get(&self, lang: &str) -> &str { let (a, b) = if lang == "pl" { (&self.pl, &self.en) } else { (&self.en, &self.pl) }; if a.trim().is_empty() { b } else { a } }
    pub fn empty(&self) -> bool { self.pl.trim().is_empty() && self.en.trim().is_empty() }
    fn each(&mut self) -> [&mut String; 2] { [&mut self.pl, &mut self.en] }
}
impl<'de> Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Two { #[serde(default)] pl: String, #[serde(default)] en: String }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either { One(String), Two(Two) }
        Ok(match Either::deserialize(d)? { Either::One(s) => Words { pl: s.clone(), en: s }, Either::Two(t) => Words { pl: t.pl, en: t.en } })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { #[default] Scenario, Programme }

fn none(v: &Words) -> bool { v.empty() }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Step {
    #[serde(rename = "do", skip_serializing_if = "Option::is_none")] pub act: Option<String>,
    #[serde(skip_serializing_if = "Value::is_null")] pub with: Value,
    #[serde(skip_serializing_if = "Option::is_none")] pub law: Option<Words>,
    #[serde(skip_serializing_if = "Value::is_null")] pub by: Value,
    #[serde(skip_serializing_if = "none")] pub note: Words,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub pin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Condition {
    #[serde(skip_serializing_if = "Option::is_none")] pub figure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub above: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub below: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub event: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub war: Option<[String; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")] pub alive: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub regime: Option<String>,
    #[serde(skip_serializing_if = "Value::is_null")] pub of: Value,
    #[serde(skip_serializing_if = "Option::is_none")] pub on: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moment {
    #[serde(skip_serializing_if = "Option::is_none")] pub at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub after: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub when: Vec<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")] pub within: Option<i32>,
    #[serde(skip_serializing_if = "none")] pub note: Words,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scenario {
    pub format: u64,
    #[serde(skip_serializing_if = "String::is_empty")] pub id: String,
    pub kind: Kind,
    pub name: Words, pub about: Words, #[serde(skip_serializing_if = "none")] pub limits: Words,
    #[serde(skip_serializing_if = "String::is_empty")] pub author: String,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub sources: Vec<String>,
    pub start: i32, pub seed: Option<u64>, pub country: Option<String>,
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub timeline: Vec<Moment>,
}

fn tidy(s: &mut String, most: usize) {
    let t: String = s.trim().chars().filter(|c| !c.is_control() || *c == '\n').map(|c| match c { '[' => '(', ']' => ')', c => c }).take(most).collect();
    *s = t;
}
fn weigh(v: &Value, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH { return Err("a step is nested too deeply".into()); }
    match v {
        Value::String(s) if s.chars().count() > MAX_TEXT => Err("a text in this scenario is too long".into()),
        Value::Array(l) if l.len() > MAX_LIST => Err("a list in this scenario is too long".into()),
        Value::Array(l) => l.iter().try_for_each(|x| weigh(x, depth + 1)),
        Value::Object(m) if m.len() > MAX_LIST => Err("a list in this scenario is too long".into()),
        Value::Object(m) => m.values().try_for_each(|x| weigh(x, depth + 1)),
        _ => Ok(()),
    }
}
pub fn month(s: &str) -> Option<Date> {
    let (y, m) = s.trim().split_once('-')?;
    let (y, m): (i32, u32) = (y.parse().ok()?, m.parse().ok()?);
    ((1900..=2300).contains(&y) && (1..=12).contains(&m)).then(|| Date::new(y, m as _))
}

pub fn read(text: &str) -> Result<Scenario, String> {
    if text.len() > MAX_BYTES { return Err(format!("a scenario file may have at most {} KB", MAX_BYTES >> 10)); }
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("the scenario cannot be read: {e}"))?;
    take(v)
}
pub fn take(v: Value) -> Result<Scenario, String> {
    let Some(f) = v.get("format") else { return Err("this is not a scenario file".into()) };
    match f.as_u64() {
        Some(n) if n > FORMAT => return Err(format!("this scenario was made for a newer version of the game (format {n}, this game reads {FORMAT})")),
        Some(FORMAT) => {}
        _ => return Err("this is not a scenario file".into()),
    }
    let mut s: Scenario = serde_json::from_value(v).map_err(|e| format!("the scenario cannot be read: {e}"))?;
    clean(&mut s)?;
    Ok(s)
}
pub fn clean(s: &mut Scenario) -> Result<(), String> {
    s.format = FORMAT;
    s.id = slug(&s.id);
    for (w, most) in [(&mut s.name, 80), (&mut s.about, 2000), (&mut s.limits, 1000)] { for t in w.each() { tidy(t, most); } }
    tidy(&mut s.author, 80);
    s.sources.truncate(20);
    s.sources.retain(|x| x.starts_with("https://") && x.len() < 500 && !x.chars().any(|c| c.is_control() || "[]\"'<> ".contains(c)));
    if s.name.empty() { return Err("give the scenario a name".into()); }
    if s.start == 0 { s.start = ni_core::genesis::START_YEAR; }
    if s.timeline.len() > MAX_MOMENTS { return Err(format!("a scenario may have at most {MAX_MOMENTS} later moments")); }
    if s.steps.len() + s.timeline.iter().map(|m| m.steps.len()).sum::<usize>() > MAX_STEPS { return Err(format!("a scenario may have at most {MAX_STEPS} steps")); }
    for x in s.steps.iter_mut().chain(s.timeline.iter_mut().flat_map(|m| &mut m.steps)) {
        weigh(&x.with, 0)?;
        weigh(&x.by, 0)?;
        for t in x.note.each() { tidy(t, 400); }
        if let Some(l) = &mut x.law { for t in l.each() { tidy(t, MAX_TEXT); } }
    }
    for m in &mut s.timeline { for t in m.note.each() { tidy(t, 400); } if m.when.len() > 12 { return Err("a moment may have at most 12 conditions".into()); } for c in &m.when { weigh(&c.of, 0)?; } }
    Ok(())
}
pub fn slug(s: &str) -> String {
    let flat = |c: char| match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', c if c.is_ascii_alphanumeric() => c, _ => '-' };
    let t: String = s.to_lowercase().chars().map(flat).collect();
    t.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-").chars().take(60).collect()
}
pub fn write(s: &Scenario) -> String { serde_json::to_string_pretty(s).unwrap_or_default() + "\n" }
