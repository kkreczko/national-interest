use crate::{ids::*, ledger::*};
use serde::{Deserialize, Serialize};

/// Zakład: region × branża × właściciel. `owner: None` = zbiorczy sektor małych firm.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plant {
    /// Indeks regionu w `Country::regions`.
    pub region: u16,
    pub industry: IndustryId,
    pub owner: Option<FirmId>,
    /// Moc: produkcja tygodniowa (ceny bazowe) przy pełnym wykorzystaniu.
    pub capacity: f64,
    /// Wydajność względem startu.
    pub tfp: f64,
    /// Zatrudnienie w tys. osób.
    pub workers: f64,
    /// Wykorzystanie mocy 0..1 z ostatniego tygodnia.
    pub utilization: f64,
    /// Zysk z ostatniego tygodnia (mln waluty lokalnej).
    pub profit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ownership { Private, Listed, State, Foreign }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Firm {
    pub id: FirmId,
    pub name: String,
    pub industry: IndustryId,
    pub hq: RegionId,
    pub ownership: Ownership,
    pub acc: Acc,
    pub debt: f64,
    /// Udziały właścicieli (osoby, państwa, inne firmy); reszta to akcje w obrocie.
    pub owners: Vec<(EntityRef, f64)>,
    pub ceo: Option<PersonId>,
    pub share_price: f64,
    pub shares: f64,
    pub revenue_y: f64,
    pub profit_y: f64,
    pub workers: f64,
    pub bankrupt: bool,
    /// Ile firma ukrywa przed fiskusem, 0..1; ujawniają to kontrole.
    pub tax_evasion: f64,
    /// Zysk z ostatnich miesięcy, do oceny skutków decyzji.
    pub profit_hist: Vec<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RegionEcon {
    /// Zapas i cena każdego towaru w regionie.
    pub stock: Vec<f64>,
    pub price: Vec<f64>,
    pub small_acc: Option<Acc>,
    pub gdp_y: f64,
    /// Kapitał infrastruktury względem potrzeb, 1 = wystarcza.
    pub transport: f64,
    pub power: f64,
    pub digital: f64,
    pub housing: f64,
}

/// Główne wskaźniki; wszystkie roczne lub w stopach rocznych, waluta lokalna w mln.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Macro {
    pub gdp: f64, pub gdp_real: f64, pub growth: f64, pub cpi: f64, pub inflation: f64,
    pub unemployment: f64, pub wage: f64, pub policy_rate: f64, pub loan_rate: f64, pub bond_yield: f64,
    /// Waluta lokalna za 1 USD względem startu (1 = kurs startowy).
    pub fx: f64,
    pub exports: f64, pub imports: f64, pub revenue: f64, pub spending: f64, pub debt: f64, pub reserves: f64,
    pub stock_index: f64, pub gini: f64, pub shadow_share: f64,
    pub consumer_confidence: f64, pub business_confidence: f64, pub energy_security: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Econ {
    pub ledger: Ledger,
    pub gov: Acc, pub central_bank: Acc, pub bank: Acc, pub fx_dealer: Acc,
    pub plants: Vec<Plant>,
    /// Średnia cena krajowa towaru.
    pub price: Vec<f64>,
    /// Średnie tygodniowe z ostatniego miesiąca, wg towaru (jednostki bazowe).
    pub supply: Vec<f64>, pub demand: Vec<f64>, pub imports: Vec<f64>, pub exports: Vec<f64>,
    pub loans: f64, pub bad_loans: f64, pub bank_equity: f64,
    pub m: Macro,
    /// Zapasy strategiczne państwa wg towaru.
    pub reserves: Vec<f64>,
}

/// Handel między państwami. Kontrakty i udziały dostawców w rozszerzeniach modułu gospodarki.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Trade {
    /// Rzadka macierz: importer -> towar -> [(eksporter, udział 0..1)].
    pub shares: Vec<Vec<Vec<(CountryId, f32)>>>,
    /// Wartość handlu w ostatnim miesiącu (mln USD): [importer][eksporter].
    pub flow: Vec<Vec<f32>>,
    pub world_price: Vec<f64>,
    pub contracts: Vec<Contract>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contract { pub from: CountryId, pub to: CountryId, pub good: GoodId, pub weekly: f64, pub price: f64, pub until: super::Date }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Crypto {
    pub name: String, pub code: String,
    /// Cena w USD, liczba monet w obiegu, zaufanie 0..1.
    pub price: f64, pub supply: f64, pub trust: f64,
    /// Zużycie prądu przez kopalnie (jednostki towaru na tydzień).
    pub mining: f64,
    /// Kto ile ma (monety).
    pub holdings: Vec<(EntityRef, f64)>,
    pub history: Vec<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gang {
    pub id: GangId, pub name: String, pub home: CountryId,
    /// Konto w księdze państwa macierzystego.
    pub acc: Acc,
    pub power: f64, pub heat: f64,
    pub goods: Vec<GoodId>,
    pub presence: Vec<(CountryId, f64)>,
    pub boss: Option<PersonId>,
}
