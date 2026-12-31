use super::Date;
use crate::laws::LawOp;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Panel {
    pub field: String, pub chair: Option<PersonId>, pub members: Vec<PersonId>, pub seats: Vec<(u8, u32)>, pub since: Date,
    #[serde(default)] pub amended: u32, #[serde(default)] pub delayed: u32, #[serde(default)] pub buried: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Advice { #[default] Passed, Amended, Delayed, Against, Buried }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Reading { pub field: String, pub chair: Option<PersonId>, pub yes: u32, pub all: u32, pub advice: Advice, #[serde(default)] pub was: Vec<LawOp> }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forum { #[default] Parliament, Party, Service }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sitting { #[default] Hearings, Reported, Refused, Dissolved }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply { #[default] Called, Told, Lied, Refused, Absent }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conduct { #[default] Cooperate, Stall, Withhold, Discredit }
impl Conduct { pub const ALL: [Conduct; 4] = [Conduct::Cooperate, Conduct::Stall, Conduct::Withhold, Conduct::Discredit]; pub fn id(self) -> &'static str { ["cooperate", "stall", "withhold", "discredit"][self as usize] } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ruling { #[default] Clears, Blames, Dismiss, Prosecute, Remove }
impl Ruling { pub fn id(self) -> &'static str { ["clears", "blames", "dismiss", "prosecute", "remove"][self as usize] } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hearing { pub person: PersonId, pub date: Date, pub reply: Reply, #[serde(default)] pub caught: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Commission {
    pub id: u32, pub kind: String, pub forum: Forum, pub phase: Sitting, pub subject: PersonId, pub cause: Option<CauseId>, pub event: Option<u32>,
    pub by: Option<u8>, pub minority: bool, pub votes: (u32, u32), pub chair: Option<PersonId>, pub members: Vec<PersonId>, pub seats: Vec<(u8, u32)>,
    pub opened: Date, pub due: Date, pub ended: Option<Date>, pub gravity: f64, pub truth: f64, pub proof: f64, pub smear: f64,
    #[serde(default)] pub queue: Vec<PersonId>, #[serde(default)] pub hearings: Vec<Hearing>,
    #[serde(default)] pub conduct: Conduct, #[serde(default)] pub chosen: bool, #[serde(default)] pub ways: Vec<(Date, Conduct)>, #[serde(default)] pub bought: Vec<PersonId>,
    #[serde(default)] pub finding: Option<Ruling>, #[serde(default)] pub tally: (u32, u32), #[serde(default)] pub demand: Option<Date>, #[serde(default)] pub obeyed: Option<bool>,
    #[serde(default)] pub desk: Option<u8>, #[serde(default)] pub found: Vec<PersonId>,
}
impl Commission { pub fn open(&self) -> bool { self.phase == Sitting::Hearings } }
