use crate::ledger::Acc;
use serde::{Deserialize, Serialize};

/// Wiek co 5 lat: 0-4, …, 80+ (17 grup) × wykształcenie: podstawowe, średnie, wyższe. W tysiącach osób.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Population {
    pub ages: Vec<[f64; 3]>,
    pub health: f64,
    pub births_y: f64, pub deaths_y: f64, pub migration_y: f64,
}
pub const AGE_BANDS: usize = 17;
impl Population {
    pub fn total(&self) -> f64 { self.ages.iter().flatten().sum() }
    /// Suma dla wieku od `lo` do `hi` lat (wyłącznie), wielokrotności 5.
    pub fn aged(&self, lo: usize, hi: usize) -> f64 { self.ages.iter().take(hi / 5).skip(lo / 5).flatten().sum() }
}

macro_rules! groups { ($($v:ident = $id:literal),*) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[repr(u8)]
    pub enum GroupKind { $($v),* }
    impl GroupKind {
        pub const ALL: [GroupKind; 10] = [$(GroupKind::$v),*];
        pub fn id(self) -> &'static str { match self { $(GroupKind::$v => $id),* } }
        pub fn i(self) -> usize { self as usize }
    }
}}
groups!(Workers = "workers", Farmers = "farmers", ServiceWorkers = "service_workers", MiddleClass = "middle_class", Professionals = "professionals",
    PublicServants = "public_servants", Entrepreneurs = "entrepreneurs", Students = "students", Retirees = "retirees", Jobless = "jobless");

/// Poglądy na 4 osiach od -1 do 1: econ, social, auth, foreign.
pub type Views = [f64; 4];
pub fn view_distance(a: &Views, b: &Views) -> f64 { (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 16.0).sqrt() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    /// Liczebność w tys. (dorośli i ich gospodarstwa).
    pub size: f64,
    pub acc: Acc,
    /// Dochód i wydatki z ostatniego miesiąca na osobę, w walucie lokalnej w cenach stałych.
    pub income: f64,
    pub spending: f64,
    pub debt: f64,
    pub views: Views,
    pub view_spread: f64,
    /// 0..1
    pub approval: f64, pub mood: f64, pub radicalism: f64, pub fear: f64,
    /// Poparcie partii wg indeksu partii; suma ≤ 1, reszta to niezdecydowani.
    pub party_support: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Society {
    /// 0..1: ogólny nastrój, zaufanie do państwa, spójność.
    pub mood: f64, pub trust: f64, pub cohesion: f64,
    pub education: f64, pub health: f64, pub crime: f64,
    /// Podaż absolwentów wg kierunku: technika, medycyna, nauki społeczne, zawodowe.
    pub graduates: [f64; 4],
    /// Najważniejsze problemy zdaniem ludzi: (klucz, waga).
    pub issues: Vec<(String, f64)>,
    pub strikes: f64,
}
