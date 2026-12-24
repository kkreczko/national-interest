pub mod ai;
pub mod batch;
pub mod game;
pub mod net;
pub mod programme;
pub mod views;

use ni_core::prelude::*;
use std::sync::Arc;

pub fn systems() -> Vec<Box<dyn System>> {
    vec![Box::new(ni_economy::Economy), Box::new(ni_society::SocietySystem), Box::new(ni_politics::PoliticsSystem), Box::new(ni_people::PeopleSystem), Box::new(ni_nations::NationsSystem), Box::new(ni_climate::ClimateSystem), Box::new(ni_tech::TechSystem), Box::new(ni_military::MilitarySystem), Box::new(ni_politics::crisis::CrisisSystem)]
}
pub fn brain() -> Box<dyn Brain> { Box::new(ni_nations::Strategist) }
pub fn new_engine(data: Arc<GameData>, seed: u64, lang: &str) -> Engine { Engine::new(data, systems(), brain(), seed, lang) }
