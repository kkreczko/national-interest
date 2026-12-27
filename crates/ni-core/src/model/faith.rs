use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FAITHS: [&str; 13] = ["catholic", "protestant", "orthodox", "other_christian", "sunni", "shia", "other_muslim", "hindu", "buddhist", "jewish", "folk", "other", "none"];
pub const SECULAR: usize = 12;
pub type Flock = [f64; 13];
pub fn faith_index(k: &str) -> Option<usize> { FAITHS.iter().position(|x| *x == k) }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Creed {
    pub share: Flock,
    pub start: Flock,
    pub practice: f64,
    pub practice0: f64,
    pub tension: f64,
    pub tension0: f64,
    pub damage0: f64,
    pub calm: f64,
    pub built: f64,
    pub limit: f64,
    pub stage: u8,
    pub fled: f64,
    pub estimated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Church {
    pub faith: u8,
    pub leader: Option<PersonId>,
    pub wealth: f64,
    pub stance: f64,
    pub stance0: f64,
    pub captured: f64,
    pub funding: f64,
    #[serde(default)]
    pub talks: f64,
    #[serde(default)]
    pub stirred: Option<Date>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sponsor { pub from: CountryId, pub faith: u8, pub monthly: f64, pub until: Date, pub known: bool, pub cause: CauseId }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FaithStart { pub education: f64, pub farms: f64, pub rich: f64, pub state: f64, pub morals: f64, pub jobs: f64, pub mood: f64, pub damage: f64, pub war: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Faith {
    pub ready: bool,
    pub origin: FaithStart,
    pub pressure: Flock,
    pub pressure0: Flock,
    pub grievance: Flock,
    pub zeal: Flock,
    pub zeal0: Flock,
    pub crackdown: Flock,
    pub curb: Flock,
    pub apart: Flock,
    pub churches: Vec<Church>,
    pub sponsors: Vec<Sponsor>,
    pub sectarian: f64,
    pub sectarian0: f64,
    pub kin: f64,
    pub kin0: f64,
    pub feud: f64,
    pub built: f64,
    pub limit: f64,
    pub attacks: u32,
    pub victims: f64,
    pub told: BTreeMap<String, Date>,
}
