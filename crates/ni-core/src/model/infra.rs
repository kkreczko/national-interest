use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mode { Road, Rail, Sea, PipelineOil, PipelineGas, Power }

/// Węzeł sieci: 0..regiony to regiony, dalej akweny.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub a: u16, pub b: u16, pub mode: Mode, pub km: f64,
    /// Roczna przepustowość: mln t (droga, kolej, morze), TWh (rurociąg), MW (sieć).
    pub capacity: f64,
    /// Obciążenie z ostatniego miesiąca, 1 = pełne.
    pub load: f64,
    pub damage: f64,
    pub closed: bool,
    /// Indeks nazwy w `GameData::network.edges`.
    pub def: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectKind { Road, Rail, Port, PipelineOil, PipelineGas, PowerLine, PowerPlant(IndustryId), Factory(IndustryId), Housing, Digital, Hospital, University, MilitaryBase }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub kind: ProjectKind, pub owner: CountryId, pub region: RegionId, pub to: Option<u16>,
    pub size: f64, pub cost: f64, pub spent: f64, pub started: Date, pub months: i32, pub contractor: Option<FirmId>, pub cause: CauseId, pub done: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Network { pub regions: u16, pub edges: Vec<Edge>, pub projects: Vec<Project> }
