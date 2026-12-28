use crate::{config::Task, hub::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Ask { pub task: Task, pub country: String, pub field: String, pub date: i32, pub prefer: Option<String>, pub small: bool, pub moves: Vec<(String, Value)>, pub request: Request }

pub trait Answers: Send + Sync {
    fn open(&self, task: Task) -> Result<(), LlmError>;
    fn answer(&self, ask: &Ask) -> Result<Reply, LlmError>;
    fn moves(&self, _: &Ask) -> Vec<Move> { vec![] }
    fn hands(&self) -> Option<usize> { None }
    fn speed(&self, _: Task, _: bool, _: Option<&str>, _: f64) -> Option<Speed> { None }
    fn dated(&self, _: i32) -> Option<Vec<&Line>> { None }
}
impl Answers for Hub {
    fn open(&self, task: Task) -> Result<(), LlmError> { self.can_pay(task) }
    fn answer(&self, ask: &Ask) -> Result<Reply, LlmError> { self.ask_for(ask.task, ask.small, ask.prefer.as_deref(), &ask.request) }
    fn hands(&self) -> Option<usize> { Some(Hub::hands(self)) }
    fn speed(&self, task: Task, small: bool, prefer: Option<&str>, usual: f64) -> Option<Speed> { Hub::speed(self, task, small, prefer, usual) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move { #[serde(skip_serializing_if = "String::is_empty")] pub action: String, #[serde(skip_serializing_if = "Value::is_null")] pub params: Value, #[serde(skip_serializing_if = "Option::is_none")] pub option: Option<u64>, #[serde(skip_serializing_if = "String::is_empty")] pub reason: String, #[serde(skip_serializing_if = "String::is_empty")] pub key: String, #[serde(skip_serializing_if = "Value::is_null")] pub args: Value }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Line {
    pub country: String, pub kind: String, #[serde(skip_serializing_if = "String::is_empty")] pub field: String, pub date: i32,
    #[serde(skip_serializing_if = "String::is_empty")] pub provider: String, #[serde(skip_serializing_if = "String::is_empty")] pub strategy: String, #[serde(skip_serializing_if = "Vec::is_empty")] pub choices: Vec<Move>,
    #[serde(skip_serializing_if = "String::is_empty")] pub failed: String, #[serde(skip_serializing_if = "String::is_empty")] pub note: String,
}

type Key = (String, &'static str, String, i32);
fn spot(country: &str, kind: &'static str, field: &str, date: i32) -> Key { (country.into(), kind, if kind == Task::Bank.kind() { String::new() } else { field.into() }, date) }
#[derive(Clone, Debug, Default)]
pub struct Script { lines: BTreeMap<Key, Line>, order: BTreeMap<i32, Vec<Key>> }
impl Script {
    pub fn new(lines: Vec<Line>) -> Result<Self, String> {
        let kind = |k: &str| Task::DECIDING.iter().map(|t| t.kind()).find(|x| *x == k).ok_or(format!("unknown kind of actor {k}"));
        let lines: Vec<(Key, Line)> = lines.into_iter().map(|l| Ok((spot(&l.country, kind(&l.kind)?, &l.field, l.date), l))).collect::<Result<_, String>>()?;
        let mut order: BTreeMap<i32, Vec<Key>> = BTreeMap::new();
        for (k, l) in &lines { order.entry(l.date).or_default().push(k.clone()); }
        Ok(Script { lines: lines.into_iter().collect(), order })
    }
    pub fn len(&self) -> usize { self.lines.len() }
    pub fn is_empty(&self) -> bool { self.lines.is_empty() }
    fn line(&self, ask: &Ask) -> Option<&Line> { self.lines.get(&spot(&ask.country, ask.task.kind(), &ask.field, ask.date)) }
}
impl Answers for Script {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn dated(&self, date: i32) -> Option<Vec<&Line>> { Some(self.order.get(&date).into_iter().flatten().filter_map(|k| self.lines.get(k)).collect()) }
    fn moves(&self, ask: &Ask) -> Vec<Move> { self.line(ask).into_iter().flat_map(|l| &l.choices).filter(|m| m.option.is_none() && m.params.is_object()).cloned().collect() }
    fn answer(&self, ask: &Ask) -> Result<Reply, LlmError> {
        let l = self.line(ask).ok_or(LlmError::Recorded("silent".into(), "no recorded answer".into()))?;
        if !l.failed.is_empty() { return Err(LlmError::Recorded(l.failed.clone(), l.note.clone())); }
        let choices = l.choices.iter().map(|m| {
            let at = m.option.or_else(|| place(ask, m)).ok_or(LlmError::BadOutput("the recorded move is not on the list".into()))?;
            Ok(json!({"option": at, "reason": m.reason}))
        }).collect::<Result<Vec<_>, LlmError>>()?;
        let json = json!({"strategy": l.strategy, "choices": choices});
        Ok(Reply { text: json.to_string(), json, provider: l.provider.clone() })
    }
}

pub fn place(ask: &Ask, m: &Move) -> Option<u64> { ask.moves.iter().position(|x| x.0 == m.action && (m.params.is_null() || alike(&x.1, &m.params))).map(|i| i as u64) }
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y || x.as_f64().zip(y.as_f64()).is_some_and(|(x, y)| (x - y).abs() <= f64::EPSILON * 8.0 * x.abs().max(y.abs())),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| alike(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| alike(v, w))),
        _ => a == b,
    }
}
