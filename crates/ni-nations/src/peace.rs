use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
pub struct Apart { pub loyal: f64, pub shield: f64, pub exposed: f64, pub trade: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Quit { pub leader: [f64; 2], pub alone: [f64; 2] }
#[derive(Clone, Debug, Deserialize)]
pub struct Released { pub fewer: [f64; 2], pub white: [f64; 3], pub stay: [f64; 3], pub guest_white: [f64; 2], pub guest_stay: [f64; 2] }
#[derive(Clone, Debug, Deserialize)]
pub struct Rules {
    pub aims: f64, pub title: f64, pub exhaustion: f64, pub will: f64, pub trend: f64, pub pride: [f64; 2], pub worn: [f64; 3], pub nuclear: [f64; 2], pub limited: [f64; 2], pub stalemate: [f64; 3],
    pub terms: BTreeMap<String, [[f64; 2]; 2]>, pub reparations: [f64; 2], pub surrender: f64, pub guest: f64,
    pub apart: Apart, pub quit: Quit, pub released: Released,
}
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/peace.json").expect("nations/peace.json")).expect("nations/peace.json")) }

impl Rules {
    pub fn deal(&self, terms: &str, side: usize, held: f64) -> f64 {
        let key = if terms == "cession" && held <= 0.0 { "lost" } else { terms };
        let [fixed, land] = self.terms.get(key).unwrap_or(&self.terms["other"])[side];
        fixed + land * held
    }
    pub fn paid(&self, share: f64) -> f64 { (share * self.reparations[0]).min(self.reparations[1]) }
}
