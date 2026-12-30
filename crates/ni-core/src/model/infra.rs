use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mode { Road, Rail, Sea, PipelineOil, PipelineGas, Power }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub a: u16, pub b: u16, pub mode: Mode, pub km: f64,
    pub capacity: f64,
    pub load: f64,
    pub damage: f64,
    pub closed: bool,
    pub def: Option<u32>,
    #[serde(default)]
    pub hold: f64,
    #[serde(default)]
    pub narrow: bool,
    #[serde(default)]
    pub dues: f64,
    #[serde(default)]
    pub keeper: Option<RegionId>,
    #[serde(default)]
    pub shoal: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectKind { Road, Rail, Port, PipelineOil, PipelineGas, PowerLine, PowerPlant(IndustryId), Factory(IndustryId), Housing, Digital, Hospital, University, MilitaryBase, Lng }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub kind: ProjectKind, pub owner: CountryId, pub region: RegionId, pub to: Option<u16>,
    pub size: f64, pub cost: f64, pub spent: f64, pub started: Date, pub months: i32, pub contractor: Option<FirmId>, pub cause: CauseId, pub done: bool,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub cancelled: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Network { pub regions: u16, pub edges: Vec<Edge>, pub projects: Vec<Project> }
