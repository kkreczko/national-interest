use crate::{make::policy, ops::target_country};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

pub const BOUND: [TreatyKind; 3] = [TreatyKind::Alliance, TreatyKind::DefensePact, TreatyKind::IntelSharing];

#[derive(Deserialize)]
pub struct Rules { pub incomes: f64, pub points: f64, pub alone: Vec<String>, pub sectors: BTreeMap<String, f64> }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("people/crews.json").expect("people/crews.json")).expect("people/crews.json")) }

pub fn size(w: &World, d: &GameData, c: CountryId) -> f64 { policy(w, d, c, "spend_intelligence") * w.country(c).population() * 1000.0 }
pub fn share(w: &World, d: &GameData, c: CountryId) -> f64 { size(w, d, c) / rules(d).incomes }
pub fn teams(w: &World, d: &GameData, c: CountryId) -> usize { share(w, d, c).ceil() as usize }
pub fn running(w: &World, c: CountryId) -> impl Iterator<Item = &Operation> { w.ops.iter().filter(move |o| o.actor == c && o.kind != "plan" && matches!(o.status, OpStatus::Preparing | OpStatus::Running) && target_country(w, o.target).is_some_and(|t| t != c)) }
pub fn free(w: &World, d: &GameData, c: CountryId) -> usize { teams(w, d, c).saturating_sub(running(w, c).filter(|o| !crate::hold::quiet(o)).count()) }
pub fn gain(w: &World, d: &GameData, c: CountryId) -> f64 { rules(d).points * teams(w, d, c) as f64 }
pub fn alone(d: &GameData, action: &str) -> bool { action.strip_prefix("people.").is_some_and(|k| rules(d).alone.iter().any(|x| x == k)) }
pub fn twin(a: &Operation, kind: &str, target: EntityRef, params: &Value) -> bool { a.kind == kind && a.target == target && ["sector", "field", "what", "place"].iter().all(|k| a.params.get(k) == params.get(k)) }
