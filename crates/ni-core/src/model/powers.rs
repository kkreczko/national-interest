use super::{Date, Views};
use crate::ids::*;
use serde::{Deserialize, Serialize};

pub const PRESIDENT: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HousePower { #[default] Delay, Consent, Equal }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HouseBasis { #[default] Popular, Regions, Appointed }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct House {
    pub name_pl: String, pub name_en: String, pub seats: u32,
    pub power: HousePower, pub basis: HouseBasis,
    pub needed: f64, pub exempt_budget: bool, pub overturn: f64, pub delay: i32,
    pub shares: Vec<f64>, pub next: Option<Date>, pub cycle: i32, pub part: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appoint { #[default] Commission, Parliament, Supermajority, Government, President, Ruler }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Judge {
    pub id: u32, pub name: String, pub female: bool, pub views: Views, pub party: Option<u8>,
    pub until: Option<Date>, pub loyalty: f64, pub integrity: f64, pub pressed: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseState { #[default] Pending, Upheld, Struck, Obeyed, Defied, Dropped }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    pub id: u32, pub law: CauseId, pub title: String, pub by: EntityRef, pub grounds: Vec<String>, pub merit: f64,
    pub filed: Date, pub due: Date, pub state: CaseState, pub against: u32, pub sitting: u32, pub ruled: Option<Date>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Court {
    pub name_pl: String, pub name_en: String, pub size: u32, pub term_months: i32, pub appoint: Appoint,
    pub reach: f64, pub authority: f64, pub doctrine: bool,
    pub judges: Vec<Judge>, pub vacant_since: Option<Date>, pub cases: Vec<Case>, pub next: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Governor {
    pub region: RegionId, pub party: u8, pub name: String, pub female: bool,
    pub relation: f64, pub next: Date, pub refuses: Vec<CauseId>, pub forced: Option<Date>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Powers {
    #[serde(default)] pub house: Option<House>,
    #[serde(default)] pub court: Option<Court>,
    #[serde(default)] pub federal: f64,
    #[serde(default)] pub governors: Vec<Governor>,
    #[serde(default)] pub feud: f64,
    #[serde(default)] pub initiative: f64,
    #[serde(default)] pub vetoes: u32,
    #[serde(default)] pub signed: u32,
    #[serde(default)] pub blocked: Vec<(Date, String)>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Path { #[serde(default)] pub upper: Option<(u32, u32)>, #[serde(default)] pub veto: Option<bool>, #[serde(default)] pub waited: bool }
