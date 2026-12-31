use crate::{ids::*, system::Viewer};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Concept {
    pub kind: String,
    pub unit: String,
    pub good: i8,
    pub panel: String,
    pub tab: String,
    pub name: String,
    pub about: String,
    pub item: String,
    pub history: String,
    pub changes: String,
    pub secret: bool,
    pub inside: bool,
    pub blurred: bool,
    pub intel: String,
    pub affects: Vec<String>,
    pub levers: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Concepts { list: BTreeMap<String, Concept> }
impl Concepts {
    pub fn new(list: BTreeMap<String, Concept>) -> Self { Concepts { list } }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Concept)> { self.list.iter() }
    pub fn find(&self, id: &str) -> Option<(&str, &Concept, String)> {
        let (id, item) = id.split_once('/').unwrap_or((id, ""));
        if let Some((k, c)) = self.list.get_key_value(id).filter(|_| !id.ends_with('*')) { return Some((k, c, item.to_string())); }
        let cut = id.find('.')?;
        let (k, c) = self.list.get_key_value(&format!("{}*", &id[..=cut]))?;
        Some((k, c, if item.is_empty() { id[cut + 1..].to_string() } else { format!("{}/{item}", &id[cut + 1..]) }))
    }
}

pub struct CardAsk<'a> { pub viewer: Viewer, pub concept: &'a str, pub item: &'a str, pub subject: EntityRef, pub country: CountryId, pub sees: bool, pub lang: &'a str }
impl CardAsk<'_> {
    pub fn region(&self) -> Option<RegionId> { match self.subject { EntityRef::Region(r) => Some(r), _ => None } }
}

#[derive(Clone, Debug, Default)]
pub struct CardPart { pub name: String, pub value: f64, pub topic: String, pub unit: String, pub text: String }
impl CardPart {
    pub fn new(name: impl Into<String>, value: f64) -> Self { CardPart { name: name.into(), value, ..Default::default() } }
    pub fn topic(mut self, topic: impl Into<String>) -> Self { self.topic = topic.into(); self }
    pub fn unit(mut self, unit: &str) -> Self { self.unit = unit.into(); self }
    pub fn text(mut self, text: impl Into<String>) -> Self { self.text = text.into(); self }
}

#[derive(Clone, Debug, Default)]
pub struct Card {
    pub value: Option<f64>,
    pub text: String,
    pub year_ago: Option<f64>,
    pub series: Vec<f64>,
    pub parts: Vec<CardPart>,
    pub total: Option<(String, f64)>,
    pub facts: Vec<CardPart>,
    pub note: String,
    pub range: Option<(f64, f64)>,
    pub purse: Option<CountryId>,
}
pub const FIRST_MONTH: &str = "#card.first_month";

impl Card {
    pub fn of(value: f64) -> Self { Card { value: Some(value), ..Default::default() } }
    pub fn words(text: impl Into<String>) -> Self { Card { text: text.into(), ..Default::default() } }
    pub fn parts(mut self, parts: impl IntoIterator<Item = CardPart>) -> Self { self.parts.extend(parts); self }
    pub fn part(mut self, name: &str, value: f64, topic: &str) -> Self { self.parts.push(CardPart::new(name, value).topic(topic)); self }
    pub fn total(mut self, name: &str, value: f64) -> Self { self.total = Some((name.into(), value)); self }
    pub fn fact(mut self, name: &str, value: f64, unit: &str, topic: &str) -> Self { self.facts.push(CardPart::new(name, value).unit(unit).topic(topic)); self }
    pub fn soon(self, name: &str, value: Option<f64>, unit: &str, topic: &str) -> Self { match value { Some(v) => self.fact(name, v, unit, topic), None => self.told(name, FIRST_MONTH, topic) } }
    pub fn told(mut self, name: &str, text: impl Into<String>, topic: &str) -> Self { self.facts.push(CardPart::new(name, 0.0).text(text).topic(topic)); self }
    pub fn purse(mut self, whose: CountryId) -> Self { self.purse = Some(whose); self }
    pub fn note(mut self, key: &str) -> Self { self.note = key.into(); self }
    pub fn past(mut self, series: impl IntoIterator<Item = f64>) -> Self {
        self.series = series.into_iter().collect();
        let n = self.series.len();
        if n > 12 { self.year_ago = Some(self.series[n - 13]); }
        self
    }
}
