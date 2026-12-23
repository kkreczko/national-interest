//! Serwer gry: jedna partia, wielu klientów, tury jednoczesne.
pub mod ai;
pub mod batch;
pub mod game;
pub mod net;
pub mod views;

use ni_core::prelude::*;
use std::sync::Arc;

/// Moduły w kolejności działania (patrz `docs/SPEC.md` §9).
pub fn systems() -> Vec<Box<dyn System>> {
    vec![Box::new(ni_economy::Economy), Box::new(ni_society::SocietySystem), Box::new(ni_politics::PoliticsSystem), Box::new(ni_people::PeopleSystem), Box::new(ni_nations::NationsSystem)]
}
pub fn brain() -> Box<dyn Brain> { Box::new(ni_nations::Strategist) }
pub fn new_engine(data: Arc<GameData>, seed: u64, lang: &str) -> Engine { Engine::new(data, systems(), brain(), seed, lang) }
