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
    /// Rachunek wyników: bieżący miesiąc i średnia z ostatniego roku (na miesiąc).
    #[serde(default)]
    pub pnl: Pnl,
    #[serde(default)]
    pub pnl_avg: Pnl,
    /// Pieniądze ukryte przed fiskusem, które może wykryć kontrola (ostatnie 3 lata).
    #[serde(default)]
    pub hidden: f64,
}

/// Składniki wyniku firmy (mln waluty lokalnej). Koszty dodatnie.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pnl { pub revenue: f64, pub inputs: f64, pub energy: f64, pub wages: f64, pub tax: f64, pub audit: f64, pub subsidy: f64, pub interest: f64, pub carbon: f64, pub other: f64 }
impl Pnl {
    pub fn profit(&self) -> f64 { self.revenue + self.subsidy - self.inputs - self.energy - self.wages - self.tax - self.audit - self.interest - self.carbon - self.other }
    /// Składniki ze znakiem wpływu na zysk.
    pub fn items(&self) -> [(&'static str, f64); 10] { [("revenue", self.revenue), ("subsidy", self.subsidy), ("inputs", -self.inputs), ("energy", -self.energy), ("wages", -self.wages), ("tax", -self.tax), ("audit", -self.audit), ("interest", -self.interest), ("carbon", -self.carbon), ("other", -self.other)] }
    pub fn blend(&mut self, o: &Pnl, k: f64) {
        for (a, b) in [(&mut self.revenue, o.revenue), (&mut self.inputs, o.inputs), (&mut self.energy, o.energy), (&mut self.wages, o.wages), (&mut self.tax, o.tax), (&mut self.audit, o.audit), (&mut self.subsidy, o.subsidy), (&mut self.interest, o.interest), (&mut self.carbon, o.carbon), (&mut self.other, o.other)] { *a += (b - *a) * k; }
    }
    pub fn add(&mut self, o: &Pnl) { self.blend_add(o) }
    fn blend_add(&mut self, o: &Pnl) {
        self.revenue += o.revenue; self.inputs += o.inputs; self.energy += o.energy; self.wages += o.wages; self.tax += o.tax; self.audit += o.audit; self.subsidy += o.subsidy; self.interest += o.interest; self.carbon += o.carbon; self.other += o.other;
    }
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
    /// Wygładzony popyt tygodniowy regionu wg towaru (jednostki bazowe).
    #[serde(default)]
    pub demand: Vec<f64>,
    /// Aktywni zawodowo jako udział ludności 15-64 i płace względem średniej krajowej.
    #[serde(default)]
    pub participation: f64,
    #[serde(default)]
    pub wage_rel: f64,
    /// Pracujący (tys.) i stopa bezrobocia.
    #[serde(default)]
    pub employed: f64,
    #[serde(default)]
    pub unemployment: f64,
    /// Przeładunek regionu w ostatnim tygodniu (tys. t): wysłane i przyjęte z reszty kraju.
    #[serde(default)]
    pub shipped: [f64; 2],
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
    /// Stan wewnętrzny modułu gospodarki.
    #[serde(default)]
    pub x: EconX,
}

/// Rejestr przepływów towaru w tygodniu; bilans: zapas = poprzedni + made + imported − used − exported − lost.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GoodsBook { pub stock: Vec<f64>, pub made: Vec<f64>, pub imported: Vec<f64>, pub used: Vec<f64>, pub exported: Vec<f64>, pub lost: Vec<f64> }

/// Pozycja budżetu państwa: klucz `budget.<key>`, kwota w ostatnim miesiącu i suma z 12 miesięcy.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BudgetItem { pub key: String, pub month: f64, pub year: f64 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Budget { pub revenue: Vec<BudgetItem>, pub spending: Vec<BudgetItem> }

/// Kto trzyma dług państwa (mln waluty lokalnej).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Bonds { pub bank: f64, pub central: f64, pub foreign: f64, pub domestic: f64 }
impl Bonds { pub fn total(&self) -> f64 { self.bank + self.central + self.foreign + self.domestic } }

/// Szara strefa państwa.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Shadow {
    /// Udział pracy i sprzedaży poza ewidencją w legalnych branżach, 0..1; wartość startowa.
    pub undeclared: f64, pub undeclared0: f64,
    /// Udział przemycanego towaru zatrzymywanego na granicy, 0..1.
    pub interdiction: f64,
    /// Narzut uliczny nad cenę hurtową wg towaru (tylko nielegalne).
    pub markup: Vec<f64>,
    /// Miesięczne: przychód grup, wyprane pieniądze, łapówki, przejęcia.
    pub revenue: f64, pub laundered: f64, pub bribes: f64, pub seized: f64,
    /// Wartość dodana branż nielegalnych (rok).
    pub value_added: f64,
    /// Sprzedaż na czarnym rynku towarów z ceną urzędową wg towaru (ostatni tydzień, jednostki).
    pub black_market: Vec<f64>,
}

/// Stan wewnętrzny gospodarki państwa. Wektory wg towaru albo branży.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EconX {
    /// Konto hurtu: zbiera zapłatę za towar i rozlicza dostawców.
    pub merchant: Option<Acc>,
    // --- towary ---
    /// Cena producenta w kraju i średnia cena importu po cle i transporcie.
    pub pd: Vec<f64>, pub landed: Vec<f64>,
    /// Wygładzony popyt krajowy i eksportowy (tygodniowo).
    pub dem: Vec<f64>, pub dem_ex: Vec<f64>, pub dem0: Vec<f64>,
    /// Pieniądze hurtu czekające na podział między dostawców.
    pub pool: Vec<f64>,
    /// Ile hurt zapłacił ostatnio na jednostkę należności (1 = pełna cena).
    pub payout: Vec<f64>,
    /// Należność za ostatnią dostawę importu (w cenie z cłem) i zamówienie importu na ten tydzień.
    pub import_bill: Vec<f64>, pub import_qty: Vec<f64>, pub order: Vec<f64>,
    /// Zamówienia zagranicy, wydany eksport i zapłata z zagranicy z ostatniego tygodnia.
    pub ex_order: Vec<f64>, pub ex_out: Vec<f64>, pub ex_fill: Vec<f64>,
    /// Udział importu w podaży na kraj: bieżący i startowy.
    pub mu: Vec<f64>, pub mu0: Vec<f64>,
    /// Energochłonność względem średniej światowej (tylko nośniki energii): bieżąca i startowa.
    pub intensity: Vec<f64>, pub intensity0: Vec<f64>,
    /// Koszyk gospodarstw: ilość niezbędna na 1000 osób tygodniowo i krańcowe udziały wydatków.
    pub gamma: Vec<f64>, pub beta: Vec<f64>,
    /// Część zapotrzebowania zaspokojona w ostatnich tygodniach (średnia).
    pub fill: Vec<f64>,
    pub book: GoodsBook,
    /// Koszt jednostkowy względem startu (branże).
    pub cost: Vec<f64>,
    // --- branże ---
    /// Udziały towarów w produkcji branży (kolejność jak `IndustryDef::outputs`).
    pub mix: Vec<Vec<f64>>,
    /// Pracownicy (tys.) na jednostkę produkcji tygodniowej i płaca tygodniowa (mln na 1000 osób) na starcie.
    pub crew: Vec<f64>, pub pay: Vec<f64>,
    /// Marża operacyjna: startowa i bieżąca (średnia), oczekiwany wzrost sprzedaży (rok).
    pub margin0: Vec<f64>, pub margin: Vec<f64>, pub outlook: Vec<f64>,
    /// Produkcja tygodniowa branż (średnia miesięczna, ceny bazowe), startowa i skok technologii ponad trend.
    pub output: Vec<f64>, pub output0: Vec<f64>, pub knowhow: Vec<f64>,
    /// Wynik branży: bieżący miesiąc i średnia.
    pub ind_pnl: Vec<Pnl>, pub ind_avg: Vec<Pnl>,
    // --- praca i kapitał ---
    /// Indeks płac wg kwalifikacji (1 = start).
    pub wage: [f64; 3],
    pub u_natural: f64, pub tfp_trend: f64, pub tfp_index: f64,
    /// Skala kapitałochłonności i roczna amortyzacja.
    pub cap_scale: f64, pub depreciation: f64,
    pub labor_force: f64, pub vacancies: f64,
    // --- pieniądz ---
    pub expected: f64,
    pub bonds: Bonds, pub avg_yield: f64, pub neutral: f64,
    /// Kredyty gospodarstw (część `loans`), dostępność kredytu 0..1.
    pub hh_loans: f64, pub credit: f64,
    /// Część planowanych wydatków, na którą państwo ma finansowanie, 0..1; ostatnia niewypłacalność.
    pub funding: f64, pub default_months: i32,
    /// Trwały odpływ (+) kapitału jako ułamek PKB rocznie; aktywa zagraniczne mieszkańców i państwa (mln USD).
    pub capital_flow: f64, pub foreign_assets: f64, pub fund_assets: f64,
    pub panic: f64, pub trust_bank: f64,
    /// Skłonność do konsumpcji z dochodu i z oszczędności, zysk hurtu.
    pub mpc: f64, pub wealth0: f64,
    // --- państwo ---
    pub budget: Budget,
    /// Skuteczność poboru podatków i pokrycie świadczeń dopasowane do danych startowych.
    pub tax_effort: f64, pub welfare_cov: f64, pub other_rev: f64,
    /// Polityki z poprzedniego miesiąca i przyczyny ostatnich zmian.
    pub policy_prev: Vec<f64>, pub policy_cause: Vec<Option<CauseId>>,
    /// Podstawy opodatkowania zebrane w miesiącu: płace wg grupy, zyski itd.
    pub vat_due: f64, pub excise_due: f64,
    // --- energia i transport ---
    /// Udziały elektrowni: węgiel, gaz, atom, odnawialne; moc importu LNG i eksportu (jednostki gazu na tydzień).
    pub lng_in: f64, pub lng_out: f64,
    /// Wskaźnik kosztu transportu w kraju (1 = start) i produkcji realnej wg sektorów (miesiąc).
    pub logistics: f64,
    pub va_month: [f64; 6], pub va_year: Vec<[f64; 6]>, pub gdp_months: Vec<f64>, pub gdp_real_months: Vec<f64>, pub cpi_months: Vec<f64>,
    pub final_use: [f64; 5], pub final_year: Vec<[f64; 5]>,
    pub shadow: Shadow,
    /// Ostatnie zdarzenia, żeby nie powtarzać ich co miesiąc: (klucz, do kiedy).
    pub quiet: Vec<(String, super::Date)>,
    /// Pobór z zapasów strategicznych (+) lub zakupy (−) na miesiąc wg towaru.
    pub reserve_plan: Vec<(GoodId, f64)>,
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
    /// Trwałe preferencje dostawców z danych startowych (układ jak `shares`).
    #[serde(default)]
    pub pref: Vec<Vec<Vec<(CountryId, f32)>>>,
    /// Trasy między państwami.
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Towar w drodze w tym tygodniu, suma strat w drodze (kontrola bilansu świata).
    #[serde(default)]
    pub lost: Vec<f64>,
    /// Odcisk sieci, dla którego policzono trasy.
    #[serde(default)]
    pub net_stamp: u64,
    /// Ile godzin energii w jednostce prądu (GWh) i skala innych nośników.
    #[serde(default)]
    pub gwh_per_unit: f64,
}
/// Rodzaj ładunku: wybiera środki transportu i koszt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cargo { General, Liquid, PipeGas, Lng, Power }
/// Trasa eksporter -> importer dla rodzaju ładunku; `edges` to indeksy krawędzi sieci.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Route { pub from: CountryId, pub to: CountryId, pub cargo: Cargo, pub edges: Vec<u32>, /// USD za tonę.
    pub cost: f64, pub cost0: f64, /// Jaka część ładunku przejdzie, 0..1.
    pub open: f64, /// Tonaż ostatniego tygodnia (tys. t; prąd: GWh).
    pub load: f64 }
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
    /// Cechy: anonimowość (pranie, sankcje), prądochłonność emisji, udział popytu startowego.
    #[serde(default)]
    pub privacy: f64,
    #[serde(default)]
    pub proof_of_work: f64,
    #[serde(default)]
    pub appeal: f64,
    #[serde(default)]
    pub price0: f64,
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
    /// Przychód, koszty łapówek i wyprane pieniądze w ostatnim miesiącu (mln waluty kraju macierzystego).
    #[serde(default)]
    pub revenue: f64,
    #[serde(default)]
    pub bribes: f64,
    #[serde(default)]
    pub laundered: f64,
    /// Legalne firmy kupione za wyprane pieniądze i nielegalny majątek poza bankiem w USD.
    #[serde(default)]
    pub fronts: Vec<FirmId>,
}
