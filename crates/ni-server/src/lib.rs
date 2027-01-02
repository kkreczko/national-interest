pub mod affairs;
pub mod ai;
pub mod annals;
pub mod batch;
pub mod cards;
pub mod content;
pub mod counsel;
pub mod dialogue;
pub mod digest;
pub mod editorial;
pub mod game;
pub mod grounds;
pub mod guide;
pub mod lab;
pub mod laid;
pub mod lesson;
pub mod live;
pub mod minds;
pub mod net;
pub mod office;
pub mod probe;
pub mod programme;
pub mod reader;
pub mod records;
pub mod scenario;
pub mod tally;
pub mod views;
pub mod wall;
pub mod why;

use ni_core::prelude::*;
use std::sync::Arc;

pub fn systems() -> Vec<Box<dyn System>> {
    let (only, without) = (std::env::var("NI_AWAKE").ok(), std::env::var("NI_ASLEEP").ok());
    ni_core::system::lab(every_system(), only.as_deref(), without.as_deref()).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) })
}
pub fn asleep() -> Vec<String> {
    let (only, without) = (std::env::var("NI_AWAKE").ok(), std::env::var("NI_ASLEEP").ok());
    let list = |x: &Option<String>| -> Vec<String> { x.as_deref().unwrap_or_default().split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect() };
    let (keep, drop) = (list(&only), list(&without));
    every_system().iter().map(|s| s.id().to_string()).filter(|k| (!keep.is_empty() && !keep.contains(k)) || drop.contains(k)).collect()
}
pub fn every_system() -> Vec<Box<dyn System>> {
    vec![Box::new(ni_god::GodSystem), Box::new(ni_economy::Economy), Box::new(ni_market::MarketSystem), Box::new(ni_society::SocietySystem), Box::new(ni_politics::PoliticsSystem), Box::new(ni_people::PeopleSystem), Box::new(ni_state::StateSystem), Box::new(ni_nations::NationsSystem), Box::new(ni_climate::ClimateSystem), Box::new(ni_tech::TechSystem), Box::new(ni_military::MilitarySystem), Box::new(ni_conflict::ConflictSystem), Box::new(ni_politics::crisis::CrisisSystem), Box::new(ni_cabinet::CabinetSystem)]
}
pub fn chosen(awake: &[String]) -> Result<(Vec<Box<dyn System>>, Box<dyn Brain>), String> {
    if awake.is_empty() { return Ok((systems(), brain())); }
    Ok((ni_core::system::lab(every_system(), Some(&awake.join(",")), None)?, Box::new(Idle)))
}
pub fn brain() -> Box<dyn Brain> { if std::env::var("NI_BRAIN").is_ok_and(|x| x == "idle") { Box::new(Idle) } else { Box::new(ni_cabinet::Ministers(Box::new(ni_nations::Strategist))) } }
pub fn new_engine(data: Arc<GameData>, seed: u64, lang: &str) -> Engine { Engine::new(data, systems(), brain(), seed, lang) }
