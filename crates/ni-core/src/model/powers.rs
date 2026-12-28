use super::{Date, Office, Views};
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
pub struct Judge { pub person: Option<PersonId>, pub views: Views, pub party: Option<u8>, pub until: Option<Date>, #[serde(default)] pub vacant: Option<Date> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseState { #[default] Pending, Upheld, Struck, Obeyed, Defied, Dropped }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    pub id: u32, pub law: CauseId, pub title: String, pub by: EntityRef, pub grounds: Vec<String>, pub merit: f64,
    pub filed: Date, pub due: Date, pub state: CaseState, pub ruled: Option<Date>,
    #[serde(default)] pub votes: Vec<(PersonId, bool, String)>, #[serde(default)] pub promises: Vec<(PersonId, f64)>, #[serde(default)] pub pressure: f64, #[serde(default)] pub lean: Vec<(PersonId, f64)> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Court {
    pub name_pl: String, pub name_en: String, pub size: u32, pub term_months: i32, pub appoint: Appoint,
    pub reach: f64, pub authority: f64, pub doctrine: bool,
    pub judges: Vec<Judge>, pub cases: Vec<Case>, pub next: u32, #[serde(default)] pub packed: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Governor {
    pub region: RegionId, pub party: u8, pub person: Option<PersonId>,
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
    #[serde(default)] pub refusals: Vec<Date>,
    #[serde(default)] pub staffed: bool,
    #[serde(default)] pub refused: Vec<(PersonId, Office, Date)>,
    #[serde(default)] pub panels: Vec<super::Panel>,
    #[serde(default)] pub commissions: Vec<super::Commission>,
    #[serde(default)] pub next_commission: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step { #[default] Lower, Upper, Signature, Delayed }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Path {
    #[serde(default)] pub step: Step,
    #[serde(default)] pub waited: bool,
    #[serde(default)] pub lower: Option<(u32, u32)>,
    #[serde(default)] pub upper: Option<(u32, u32, u32)>,
    #[serde(default)] pub upper_votes: Vec<(PersonId, bool, String)>,
    #[serde(default)] pub overturned: bool,
    #[serde(default)] pub signed: Option<bool>,
    #[serde(default)] pub reading: Option<super::Reading>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter { Bill(u32), Case(u32) }
impl Matter {
    pub fn parse(s: &str) -> Option<Matter> { let (k, n) = s.split_once(':')?; let n = n.parse().ok()?; match k { "bill" => Some(Matter::Bill(n)), "case" => Some(Matter::Case(n)), _ => None } }
}
