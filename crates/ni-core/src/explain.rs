//! „Dlaczego?”: składniki zmian wskaźników.
use crate::ids::CauseId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Składnik: klucz tekstu `why.*` (np. `why.energy_prices`), opcjonalnie konkretna przyczyna i wkład.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part { pub key: String, pub cause: Option<CauseId>, pub value: f64 }
const KEEP: usize = 24;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Explain {
    now: BTreeMap<String, Vec<Part>>,
    /// Najnowszy miesiąc na końcu.
    pub past: VecDeque<BTreeMap<String, Vec<Part>>>,
}
impl Explain {
    pub fn add(&mut self, metric: &str, key: &str, value: f64, cause: Option<CauseId>) {
        if !value.is_finite() || value.abs() < 1e-7 { return; }
        let v = self.now.entry(metric.into()).or_default();
        match v.iter_mut().find(|p| p.key == key && p.cause == cause) {
            Some(p) => p.value += value,
            None => v.push(Part { key: key.into(), cause, value }),
        }
    }
    /// Suma wpisów składnika w bieżącym miesiącu.
    pub fn now(&self, metric: &str, key: &str) -> f64 { self.now.get(metric).map_or(0.0, |v| v.iter().filter(|p| p.key == key).map(|p| p.value).sum()) }
    pub fn close_month(&mut self) {
        let mut m = std::mem::take(&mut self.now);
        for v in m.values_mut() { v.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs())); v.truncate(12); }
        self.past.push_back(m);
        if self.past.len() > KEEP { self.past.pop_front(); }
    }
    /// Suma składników z ostatnich `months` miesięcy, od najważniejszego.
    pub fn sum(&self, metric: &str, months: usize) -> Vec<Part> {
        let mut out: Vec<Part> = vec![];
        for p in self.past.iter().rev().take(months).filter_map(|m| m.get(metric)).flatten() {
            match out.iter_mut().find(|q| q.key == p.key && q.cause == p.cause) { Some(q) => q.value += p.value, None => out.push(p.clone()) }
        }
        out.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
        out
    }
}
