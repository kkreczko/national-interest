use crate::system::{ActionDef, ParamKind};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const ANY: &str = "any";
const LAST_INDEX: f64 = 4e9;

impl ParamKind {
    pub fn number(unit: &str) -> ParamKind { ParamKind::Number { min: f64::NAN, max: f64::NAN, unit: unit.into() } }
    pub fn index(unit: &str) -> ParamKind { ParamKind::Number { min: 0.0, max: LAST_INDEX, unit: unit.into() } }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
pub struct Forms(BTreeMap<String, BTreeMap<String, Vec<f64>>>);
impl Forms {
    fn at(&self, action: &str, param: &str) -> (&str, &[f64]) {
        [action, ANY].into_iter().find_map(|k| { let (k, m) = self.0.get_key_value(k)?; Some((k.as_str(), m.get(param)?.as_slice())) }).filter(|(_, v)| v.len() >= 2 && v[0] <= v[1]).unwrap_or_else(|| panic!("the rules hold no bounds for “{param}” of the form “{action}”"))
    }
    pub fn bounds(&self, action: &str, param: &str) -> [f64; 2] { let v = self.at(action, param).1; [v[0], v[1]] }
    pub fn given(&self, action: &str, param: &str) -> Option<f64> { self.at(action, param).1.get(2).copied() }
    pub fn most(&self, action: &str, param: &str) -> f64 { self.bounds(action, param)[1] }
    pub fn held(&self, action: &str, param: &str, v: f64) -> f64 { let [a, b] = self.bounds(action, param); v.clamp(a, b) }
    pub fn fill(&self, mut defs: Vec<ActionDef>) -> Vec<ActionDef> {
        let mut used = BTreeSet::new();
        for a in &mut defs {
            let id = a.id.split_once('.').map_or(a.id.as_str(), |x| x.1);
            for p in &mut a.params {
                let ParamKind::Number { min, max, .. } = &mut p.kind else { continue };
                if !min.is_nan() { continue; }
                used.insert((self.at(id, &p.id).0, p.id.clone()));
                [*min, *max] = self.bounds(id, &p.id);
            }
        }
        self.only(|a, p| used.contains(&(a, p.to_string())));
        defs
    }
    pub fn only(&self, asked: impl Fn(&str, &str) -> bool) {
        for (a, m) in &self.0 { for p in m.keys() { assert!(asked(a, p), "the rules hold bounds for “{p}” of the form “{a}”, which no form asks for"); } }
    }
}
