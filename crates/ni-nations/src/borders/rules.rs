use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Pressure { pub need: f64, pub score: f64, pub shut: [f64; 2], pub dependence: [f64; 2], pub embargo: f64, pub border: f64, pub threat: f64, pub aggression: f64, pub reluctance: f64, pub trade: f64 }
#[derive(Deserialize)]
pub struct Rules { pub start: f64, pub stay: f64, pub rest: i32, pub pressure: Pressure }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/borders.json").expect("nations/borders.json")).expect("nations/borders.json")) }
