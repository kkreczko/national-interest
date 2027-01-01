use super::Chamber;
use crate::{data::GameData, ids::RegionId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Booth { pub region: RegionId, pub kind: u8, pub voters: f64, pub votes: Vec<f64>, pub asked: u32, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub exit: Vec<f32>, #[serde(default)] pub closes: f64 }
impl Booth { pub fn cast(&self) -> f64 { self.votes.iter().sum() } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Night {
    pub places: Vec<Booth>, pub chamber: Chamber, pub seats: u32, pub lists: Vec<Option<u8>>, pub ruled: Vec<u8>, pub seed: u64, pub answers: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub first: Vec<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NightRules {
    pub stations: [[f64; 2]; 3], pub most: f64, pub open: f64, pub ballot: f64, pub lean: [f64; 3], pub drift: [f64; 3],
    pub sample: [u32; 2], pub cluster: f64, pub answers: f64, pub refusal: f64, pub record: f64, pub voice: f64,
    pub draws: usize, pub steps: usize, pub band: f64, pub kept: usize, pub zones: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doors { pub open: Vec<String>, pub kept: Vec<String>, pub share: f64, pub least: f64 }
impl Doors { pub fn of(&self, iso3: &str) -> Option<[f64; 2]> { self.open.iter().chain(&self.kept).any(|x| x == iso3).then_some([self.share, self.least]) } }
pub fn doors(d: &GameData) -> &'static Doors {
    d.table(|d| {
        let mut v = d.extra("politics/doors.json").expect("data/politics/doors.json is missing").clone();
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/doors.json does not hold every rule")
    })
}
pub fn night_rules(d: &GameData) -> &'static NightRules {
    d.table(|d| {
        let mut v = d.extra("politics/night.json").expect("data/politics/night.json is missing").clone();
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/night.json does not hold every rule of an election night")
    })
}
