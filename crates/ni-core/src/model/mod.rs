//! Stan świata. Każdy moduł ma swój plik; wspólne kontrakty opisuje `docs/SPEC.md`.
pub mod economy;
pub mod events;
pub mod infra;
pub mod nations;
pub mod people;
pub mod politics;
pub mod society;
pub use economy::*;
pub use events::*;
pub use infra::*;
pub use nations::*;
pub use people::*;
pub use politics::*;
pub use society::*;

use crate::{data::*, ids::*, laws::Measure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const WEEKS_PER_MONTH: u32 = 4;
pub const WEEKS_PER_YEAR: f64 = 48.0;

/// Miesiące od stycznia roku 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Date(pub i32);
impl Date {
    pub fn new(year: i32, month: u32) -> Self { Date(year * 12 + month as i32 - 1) }
    pub fn year(self) -> i32 { self.0.div_euclid(12) }
    /// 1..=12
    pub fn month(self) -> u32 { self.0.rem_euclid(12) as u32 + 1 }
    pub fn plus(self, months: i32) -> Self { Date(self.0 + months) }
    pub fn months_since(self, o: Date) -> i32 { self.0 - o.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tier { Full, Simple }

/// Kto podejmuje decyzje za państwo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Controller {
    Algorithm,
    /// Profil dostawcy modelu z ustawień serwera; gdy model zawiedzie, decyduje algorytm.
    Llm { profile: String },
    Player { player: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub lang: String,
    /// Partia, w której użyto edytora; bez oceny końcowej.
    pub edited: bool,
    pub start: Date,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Country {
    pub id: CountryId,
    pub iso3: String,
    pub tier: Tier,
    pub color: String,
    pub capital: RegionId,
    pub currency: CurrencyDef,
    pub blocs: Vec<String>,
    pub controller: Controller,
    /// Wartości polityk wg `GameData::policies`.
    pub policies: Vec<f64>,
    /// Środki celowe: cła na państwo, embarga, dotacje, zakazy, programy.
    pub measures: Vec<Measure>,
    /// Jednorazowe skutki ustaw czekające na `ni-economy` (nacjonalizacja, prywatyzacja).
    pub pending_ops: Vec<(crate::laws::LawOp, CauseId)>,
    pub regions: Vec<Region>,
    pub firms: Vec<Firm>,
    pub econ: Econ,
    pub society: Society,
    pub politics: Politics,
    pub services: Services,
    pub military: Military,
    pub media: Vec<MediaOutlet>,
    pub ai: AiState,
    /// Miesięczne szeregi wskaźników do wykresów; klucze w `metrics`.
    pub history: BTreeMap<String, Vec<f32>>,
    /// Co zmieniło wskaźniki w tym i poprzednich miesiącach.
    pub explain: crate::explain::Explain,
}
impl Country {
    pub fn full(&self) -> bool { self.tier == Tier::Full }
    pub fn policy(&self, p: PolicyId) -> f64 { self.policies[p.i()] }
    pub fn population(&self) -> f64 { self.regions.iter().map(|r| r.pop.total()).sum() }
    pub fn in_bloc(&self, b: &str) -> bool { self.blocs.iter().any(|x| x == b) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub lat: f64,
    pub lon: f64,
    pub area: f64,
    pub coastal: bool,
    /// Państwo faktycznie kontrolujące region, jeśli inne niż właściciel.
    pub occupied_by: Option<CountryId>,
    pub pop: Population,
    /// Grupy społeczne w kolejności `GroupKind::ALL`.
    pub groups: Vec<Group>,
    pub econ: RegionEcon,
    /// Zniszczenia wojenne i sabotaż, 0..1.
    pub damage: f64,
    /// Natężenie protestów i zamieszek, 0..1.
    pub unrest: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub date: Date,
    /// 0..4 w obrębie miesiąca.
    pub week: u32,
    pub settings: Settings,
    pub countries: Vec<Country>,
    /// RegionId -> (państwo, indeks w `Country::regions`).
    pub region_loc: Vec<(CountryId, u16)>,
    pub people: Vec<Person>,
    pub ties: Ties,
    pub network: Network,
    pub trade: Trade,
    pub diplomacy: Diplomacy,
    pub crypto: Vec<Crypto>,
    pub gangs: Vec<Gang>,
    pub ops: Vec<Operation>,
    pub wars: Vec<War>,
    pub causes: Vec<Cause>,
    pub events: Vec<Event>,
    /// Skutki decyzji czekające na rozprowadzenie po sieci interesów (opróżnia `ni-people`).
    pub impacts: Vec<Impact>,
    pub talks: Vec<Conversation>,
}

impl World {
    pub fn country(&self, id: CountryId) -> &Country { &self.countries[id.i()] }
    pub fn country_mut(&mut self, id: CountryId) -> &mut Country { &mut self.countries[id.i()] }
    pub fn region(&self, id: RegionId) -> &Region { let (c, i) = self.region_loc[id.i()]; &self.countries[c.i()].regions[i as usize] }
    pub fn region_mut(&mut self, id: RegionId) -> &mut Region { let (c, i) = self.region_loc[id.i()]; &mut self.countries[c.i()].regions[i as usize] }
    pub fn person(&self, id: PersonId) -> &Person { &self.people[id.i()] }
    pub fn person_mut(&mut self, id: PersonId) -> &mut Person { &mut self.people[id.i()] }
    pub fn firm(&self, id: FirmId) -> &Firm { &self.countries[id.country().i()].firms[id.idx()] }
    pub fn firm_mut(&mut self, id: FirmId) -> &mut Firm { &mut self.countries[id.country().i()].firms[id.idx()] }
    pub fn country_ids(&self) -> impl Iterator<Item = CountryId> + use<> { (0..self.countries.len() as u16).map(CountryId) }

    /// Rejestruje przyczynę i zwraca jej numer do użycia w zdarzeniach, skutkach i wyjaśnieniach.
    pub fn cause(&mut self, actor: Option<CountryId>, key: &str, args: Args, secret: bool) -> CauseId {
        self.causes.push(Cause { date: self.date, actor, key: key.into(), args, secret });
        CauseId(self.causes.len() as u32 - 1)
    }
    pub fn emit(&mut self, mut e: Event) -> u32 {
        e.id = self.events.len() as u32;
        e.date = self.date;
        self.events.push(e);
        self.events.len() as u32 - 1
    }
    pub fn impact(&mut self, target: EntityRef, magnitude: f64, money: f64, cause: CauseId) {
        if magnitude.abs() > 1e-4 || money.abs() > 1e-6 { self.impacts.push(Impact { target, magnitude, money, cause }); }
    }
    /// Przenosi region do innego państwa (aneksja, secesja).
    pub fn reindex_regions(&mut self) {
        for (ci, c) in self.countries.iter().enumerate() {
            for (ri, r) in c.regions.iter().enumerate() { self.region_loc[r.id.i()] = (CountryId(ci as u16), ri as u16); }
        }
    }
    /// Nazwa podmiotu do wyświetlenia.
    pub fn name(&self, data: &GameData, e: EntityRef, lang: &str) -> String {
        let pl = lang == "pl";
        let pick = |a: &str, b: &str| if pl { a.to_string() } else { b.to_string() };
        match e {
            EntityRef::Country(c) => data.countries.get(c.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Region(r) => data.regions.get(r.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Firm(f) => self.countries.get(f.country().i()).and_then(|c| c.firms.get(f.idx())).map(|f| f.name.clone()),
            EntityRef::Person(p) => self.people.get(p.i()).map(|p| p.name()),
            EntityRef::Party(c, i) => self.countries.get(c.i()).and_then(|c| c.politics.parties.get(i as usize)).map(|p| pick(&p.name_pl, &p.name_en)),
            EntityRef::Media(c, i) => self.countries.get(c.i()).and_then(|c| c.media.get(i as usize)).map(|m| m.name.clone()),
            EntityRef::Agency(_, i) => Some(data.text(lang, &format!("agency.{i}")).to_string()),
            EntityRef::Group(_, i) => GroupKind::ALL.get(i as usize).map(|g| data.text(lang, &format!("group.{}", g.id())).to_string()),
            EntityRef::Industry(_, i) => data.industries.get(i.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Gang(g) => self.gangs.get(g.i()).map(|g| g.name.clone()),
        }.unwrap_or_else(|| e.to_string())
    }
    /// Tekst z kluczem i parametrami. `{x}` bierze argument; wartość typu "person:12" zamienia na nazwę.
    pub fn render(&self, data: &GameData, lang: &str, key: &str, args: &Args) -> String {
        let mut out = data.text(lang, key).to_string();
        for (k, v) in args {
            let s = match v {
                serde_json::Value::String(s) => match s.parse::<EntityRef>() {
                    Ok(e) => self.name(data, e, lang),
                    Err(_) => s.strip_prefix('#').map_or_else(|| s.clone(), |key| data.text(lang, key).to_string()),
                },
                v => v.to_string(),
            };
            out = out.replace(&format!("{{{k}}}"), &s);
        }
        out
    }
}
