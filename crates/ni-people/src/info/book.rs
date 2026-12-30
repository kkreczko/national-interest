use crate::rules::rules;
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const FACTS: [&str; 25] = ["inflation", "unemployment", "slump", "boom", "inequality", "crime", "corruption", "scandal", "fraud", "threat", "exhaustion", "losing", "winning", "atrocity", "betrayal", "disaster", "coverup", "epidemic", "doubt", "banks", "refugees", "sectarian", "separatism", "illness", "cult"];
pub const EXTRA: [&str; 3] = ["puppet", "meddling", "shabby"];
pub const STORIES: [&str; 26] = ["prices", "jobs", "elites", "crime_wave", "corruption", "stolen_election", "cover_up", "neglect", "sick_leader", "foreign_puppet", "fifth_column", "enemy_gates", "ally_betrayal", "war_guilt", "peace_now", "victory_near", "invincible_foe", "foreign_model", "newcomers", "faith_scapegoat", "separatism", "health_scare", "bank_panic", "leader_cult", "good_times", "foreign_meddling"];
pub const PLANTABLE: [&str; 17] = ["prices", "jobs", "elites", "corruption", "stolen_election", "cover_up", "sick_leader", "foreign_puppet", "ally_betrayal", "peace_now", "invincible_foe", "foreign_model", "newcomers", "faith_scapegoat", "separatism", "health_scare", "bank_panic"];
pub const COUNT: usize = FACTS.len() + EXTRA.len();
pub type Facts = [f64; COUNT];
pub fn fact(k: &str) -> usize { FACTS.iter().chain(&EXTRA).position(|x| *x == k).unwrap_or_else(|| panic!("data/people/narratives.json: unknown condition {k}")) }

#[derive(serde::Deserialize)]
struct Raw { id: String, subject: String, side: f64, axes: Views, feel: BTreeMap<String, f64>, when: BTreeMap<String, f64>, truth: BTreeMap<String, f64>, groups: BTreeMap<String, f64>, events: BTreeMap<String, f64>, heat: f64, life: f64, travels: f64, toward: f64, plant: bool, tell: bool, actors: Vec<String> }

pub struct Kind {
    pub id: String, pub subject: String, pub side: f64, pub axes: Views, pub length: f64,
    pub feel: [f64; 9], pub when: Vec<(usize, f64)>, pub truth: Vec<(usize, f64)>, pub groups: Tally,
    pub heat: f64, pub life: f64, pub travels: f64, pub toward: f64, pub plant: bool, pub tell: bool, pub actors: Vec<String>,
}
pub struct Book { pub kinds: Vec<Kind>, pub by_id: BTreeMap<String, usize>, pub events: BTreeMap<String, Vec<(usize, f64)>> }

fn list(m: BTreeMap<String, f64>) -> Vec<(usize, f64)> { m.into_iter().map(|(k, x)| (fact(&k), x)).collect() }
pub fn whole(f: &Facts, v: &[(usize, f64)]) -> f64 { 1.0 - v.iter().map(|(i, x)| 1.0 - (f[*i] * x).clamp(0.0, 1.0)).product::<f64>() }

pub fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        let v = d.extra("people/narratives.json").unwrap_or_else(|| panic!("missing or broken file data/people/narratives.json"));
        let raw: Vec<Raw> = serde_json::from_value(v["kinds"].clone()).unwrap_or_else(|e| panic!("data/people/narratives.json: {e}"));
        let mut events: BTreeMap<String, Vec<(usize, f64)>> = BTreeMap::new();
        for (i, r) in raw.iter().enumerate() { for (k, x) in &r.events { events.entry(k.clone()).or_default().push((i, *x)); } }
        let kinds: Vec<Kind> = raw.into_iter().map(|r| Kind {
            length: r.axes.iter().map(|x| x * x).sum::<f64>().sqrt(),
            feel: std::array::from_fn(|i| r.feel.get(Feel::ALL[i].id()).copied().unwrap_or(0.0)),
            groups: std::array::from_fn(|i| r.groups.get(GroupKind::ALL[i].id()).copied().unwrap_or(1.0)),
            when: list(r.when), truth: list(r.truth), id: r.id, subject: r.subject, side: r.side, axes: r.axes, heat: r.heat, life: r.life, travels: r.travels, toward: r.toward, plant: r.plant, tell: r.tell, actors: r.actors,
        }).collect();
        Book { by_id: kinds.iter().enumerate().map(|(i, k)| (k.id.clone(), i)).collect(), kinds, events }
    })
}
impl Book {
    pub fn find(&self, id: &str) -> Option<usize> { self.by_id.get(id).copied() }
    pub fn kind(&self, id: &str) -> &Kind { &self.kinds[self.find(id).unwrap_or(0)] }
}

pub fn near(d: &GameData) -> Vec<Vec<(CountryId, f64)>> {
    let rule = &rules(d).book;
    let v = d.extra("people/cultures.json").unwrap_or_default();
    let speech: Vec<BTreeMap<String, f64>> = d.countries.iter().map(|c| serde_json::from_value(v["countries"][&c.iso3].clone()).or_else(|_| serde_json::from_value(v["continents"][&c.continent].clone())).unwrap_or_default()).collect();
    let mut at = vec![(0.0, 0.0); d.countries.len()];
    for (i, c) in d.countries.iter().enumerate() { if let Some(r) = d.find_region(&c.capital_region) { let r = &d.regions[r.i()]; at[i] = (r.lat, r.lon); } }
    (0..d.countries.len()).map(|a| {
        let mut out: Vec<(CountryId, f64)> = (0..d.countries.len()).filter(|b| *b != a).map(|b| {
            let shared: f64 = speech[a].iter().map(|(k, x)| speech[b].get(k).map_or(0.0, |y| x.min(*y))).sum();
            let far = (at[a].0 - at[b].0).hypot((at[a].1 - at[b].1) * at[a].0.to_radians().cos());
            (CountryId(b as u16), rule.near[0] * shared + rule.near[1] * (1.0 - far / rule.near_degrees).max(0.0) + if d.countries[a].blocs.iter().any(|k| d.countries[b].blocs.contains(k)) { rule.near[2] } else { 0.0 })
        }).filter(|x| x.1 > rule.near_least).collect();
        out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        out.truncate(rule.near_most);
        out
    }).collect()
}
