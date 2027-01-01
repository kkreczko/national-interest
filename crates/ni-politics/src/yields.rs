use crate::reform;
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize)]
struct Measured { noise: f64, low: Vec<f64>, high: Vec<f64> }
#[derive(Clone, Deserialize)]
struct Book { year: i32, months: i32, step: f64, policies: Vec<String>, others: Measured, states: BTreeMap<String, Measured> }
impl Book {
    fn of(d: &GameData) -> &Book { d.table(|d| d.extra("politics/yields.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/politics/yields.json does not hold what the budget gains from a policy")) }
    fn own(&self, d: &GameData, c: &Country) -> Option<&Measured> { self.states.get(&c.iso3).filter(|_| d.start == self.year) }
}

#[derive(Clone, Debug, Default)]
pub struct Yield { pub low: f64, pub high: f64, pub noise: f64, pub months: i32, pub year: i32, pub states: usize, pub own: bool, pub measured: Vec<usize>, pub reckoned: Vec<usize>, pub unknown: Vec<usize>, pub quiet: Vec<usize>, pub far: Vec<usize> }
impl Yield {
    pub fn clear(&self) -> bool { self.low > 0.0 || self.high < 0.0 }
    pub fn view(&self, gdp: f64, texts: &[String]) -> Value {
        let named = |l: &[usize]| l.iter().filter_map(|i| texts.get(*i).cloned()).collect::<Vec<_>>();
        json!({"low": self.low * gdp, "high": self.high * gdp, "noise": self.noise * gdp, "clear": self.clear(), "months": self.months, "year": self.year, "states": self.states, "own": self.own,
            "measured": named(&self.measured), "reckoned": named(&self.reckoned), "unknown": named(&self.unknown), "quiet": named(&self.quiet), "far": named(&self.far)})
    }
}

pub fn expected(c: &Country, data: &GameData, ops: &[LawOp]) -> Yield {
    let b = Book::of(data);
    let own = b.own(data, c);
    let m = own.unwrap_or(&b.others);
    let mut out = Yield { noise: m.noise, months: b.months, year: b.year, states: b.states.len(), own: own.is_some(), ..Default::default() };
    let gdp = c.econ.m.gdp.max(1.0);
    for (i, op) in ops.iter().enumerate() {
        match op {
            LawOp::SetPolicy { policy, value } => {
                let Some(p) = data.find_policy(policy) else { continue };
                let Some(k) = b.policies.iter().position(|x| x == policy) else { out.quiet.push(i); continue };
                let def = &data.policies[p.i()];
                let times = (value - c.enacted(data, p)) / (b.step * (def.max - def.min));
                if times.abs() > 1.0 + 1e-9 { out.far.push(i); }
                let (a, z) = (m.low[k], m.high[k]);
                out.low += (a * times).min(z * times);
                out.high += (a * times).max(z * times);
                out.measured.push(i);
            }
            LawOp::Program { budget, months, .. } => { let x = budget * f64::from((*months).min(b.months)) / 12.0; out.low -= x; out.high -= x; out.reckoned.push(i); }
            LawOp::Levy { .. } | LawOp::Benefit { .. } | LawOp::Institution { .. } => { let x = reform::outlooks(c, data, std::slice::from_ref(op)).yearly / gdp * f64::from(b.months) / 12.0; out.low += x; out.high += x; out.reckoned.push(i); }
            LawOp::Declaration { .. } | LawOp::TermLength { .. } | LawOp::BanParty { .. } => out.quiet.push(i),
            _ => out.unknown.push(i),
        }
    }
    out
}
