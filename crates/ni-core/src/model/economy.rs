use super::{Date, World};
use crate::{ids::*, ledger::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plant {
    pub region: u16,
    pub industry: IndustryId,
    pub owner: Option<FirmId>,
    pub capacity: f64,
    pub tfp: f64,
    pub workers: f64,
    pub utilization: f64,
    pub profit: f64,
    #[serde(default)]
    pub building: f64,
    #[serde(default)]
    pub fitting: f64,
    #[serde(default)]
    pub broken: f64,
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
    pub owners: Vec<(EntityRef, f64)>,
    pub ceo: Option<PersonId>,
    pub share_price: f64,
    pub shares: f64,
    pub revenue_y: f64,
    pub profit_y: f64,
    pub workers: f64,
    pub bankrupt: bool,
    pub tax_evasion: f64,
    pub profit_hist: Vec<f32>,
    #[serde(default)]
    pub pnl: Pnl,
    #[serde(default)]
    pub pnl_avg: Pnl,
    #[serde(default)]
    pub hidden: f64,
    #[serde(default)]
    pub since: Option<Date>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pnl { pub revenue: f64, pub inputs: f64, pub energy: f64, pub wages: f64, pub tax: f64, pub audit: f64, pub subsidy: f64, pub interest: f64, pub carbon: f64, pub other: f64, #[serde(default)] pub crime: f64 }
impl Pnl {
    pub fn profit(&self) -> f64 { self.revenue + self.subsidy - self.inputs - self.energy - self.wages - self.tax - self.audit - self.interest - self.carbon - self.other - self.crime }
    pub fn items(&self) -> [(&'static str, f64); 11] { [("revenue", self.revenue), ("subsidy", self.subsidy), ("inputs", -self.inputs), ("energy", -self.energy), ("wages", -self.wages), ("tax", -self.tax), ("audit", -self.audit), ("interest", -self.interest), ("carbon", -self.carbon), ("other", -self.other), ("crime", -self.crime)] }
    pub fn blend(&mut self, o: &Pnl, k: f64) {
        for (a, b) in [(&mut self.revenue, o.revenue), (&mut self.inputs, o.inputs), (&mut self.energy, o.energy), (&mut self.wages, o.wages), (&mut self.tax, o.tax), (&mut self.audit, o.audit), (&mut self.subsidy, o.subsidy), (&mut self.interest, o.interest), (&mut self.carbon, o.carbon), (&mut self.other, o.other), (&mut self.crime, o.crime)] { *a += (b - *a) * k; }
    }
    pub fn add(&mut self, o: &Pnl) { self.blend_add(o) }
    fn blend_add(&mut self, o: &Pnl) {
        self.revenue += o.revenue; self.inputs += o.inputs; self.energy += o.energy; self.wages += o.wages; self.tax += o.tax; self.audit += o.audit; self.subsidy += o.subsidy; self.interest += o.interest; self.carbon += o.carbon; self.other += o.other; self.crime += o.crime;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RegionEcon {
    #[serde(default)]
    pub cut: f64,
    #[serde(default)]
    pub bonds: [f64; 10],
    pub stock: Vec<f64>,
    pub price: Vec<f64>,
    pub small_acc: Option<Acc>,
    pub gdp_y: f64,
    pub transport: f64,
    pub power: f64,
    pub digital: f64,
    pub housing: f64,
    #[serde(default)]
    pub assets: [super::Built; 5],
    #[serde(default)]
    pub home: Home,
    #[serde(default)]
    pub demand: Vec<f64>,
    #[serde(default)]
    pub participation: f64,
    #[serde(default)]
    pub wage_rel: f64,
    #[serde(default)]
    pub works: f64,
    #[serde(default)]
    pub employed: f64,
    #[serde(default)]
    pub unemployment: f64,
    #[serde(default)]
    pub plan: [f64; 10],
    #[serde(default)]
    pub earned: [f64; 10],
    #[serde(default)]
    pub other_income: [f64; 10],
    #[serde(default)]
    pub steady: [f64; 10],
    #[serde(default)]
    pub spent: [f64; 10],
    #[serde(default)]
    pub labor: f64,
    #[serde(default)]
    pub eff: f64,
    #[serde(default)]
    pub eff0: f64,
    #[serde(default)]
    pub damage0: f64,
    #[serde(default)]
    pub gdp_m: f64,
    #[serde(default)]
    pub small_debt: f64,
    #[serde(default)]
    pub small_lever: f64,
    #[serde(default)]
    pub small_pnl: Pnl,
    #[serde(default)]
    pub small_avg: Pnl,
    #[serde(default)]
    pub small_by: [f64; 7], pub idle0: f64,
    #[serde(default)]
    pub nest: [f64; 10],
    #[serde(default)]
    pub nest0: [f64; 10],
    #[serde(default)]
    pub quality: [f64; 4],
    #[serde(default)]
    pub capex: f64,
    #[serde(default)]
    pub shipped: [f64; 2],
    #[serde(default)]
    pub fed: [f64; 10],
    #[serde(default)]
    pub fed0: [f64; 10],
    #[serde(default)]
    pub own: OwnWork,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnWork { pub people: [f64; 2], pub land: f64, pub tilled: f64, pub odds: [f64; 2], pub lean: [f64; 2], pub pay: [f64; 2], pub cash: [f64; 3], pub eaten: Vec<f64>, pub hands: f64, pub seen: [f64; 2], pub fed: f64, pub kept: [f64; 2], #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub scaled: BTreeMap<u16, f64> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkSupply { pub gain0: f64, pub free0: f64, pub old0: f64, pub will: f64, pub late: f64, pub low: f64, pub floor0: Vec<f64>, pub lift: Vec<f64>, pub staff: Vec<f64> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnTrades {
    pub away: f64,
    pub unit: Vec<f64>, pub weight: Vec<f64>, pub feed: Vec<f64>, pub out: Vec<f64>, pub table: Vec<f64>, pub part: Vec<f64>, pub part0: Vec<f64>,
    pub edge: f64, pub loose: f64, pub sellers: f64, pub idle: [f64; 2], pub market: Vec<f64>, pub room: Vec<f64>, pub plate: [f64; 2], pub drawn: f64, pub path: [f64; 2], pub value: [f64; 2], pub year: [f64; 2],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Macro {
    pub gdp: f64, pub gdp_real: f64, pub growth: f64, pub cpi: f64, pub inflation: f64,
    pub unemployment: f64, pub wage: f64, pub policy_rate: f64, pub loan_rate: f64, pub bond_yield: f64,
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
    pub price: Vec<f64>,
    pub supply: Vec<f64>, pub demand: Vec<f64>, pub imports: Vec<f64>, pub exports: Vec<f64>,
    pub loans: f64, pub bad_loans: f64, pub bank_equity: f64,
    pub m: Macro,
    pub reserves: Vec<f64>,
    #[serde(default)]
    pub x: EconX,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GoodsBook { pub stock: Vec<f64>, pub made: Vec<f64>, pub imported: Vec<f64>, pub used: Vec<f64>, pub exported: Vec<f64>, pub lost: Vec<f64> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BudgetItem { pub key: String, pub month: f64, pub year: f64, pub parts: Vec<f64>, pub past: Vec<f64>, pub months: Vec<f64>, pub split: Vec<Vec<f64>> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Budget { pub revenue: Vec<BudgetItem>, pub spending: Vec<BudgetItem> }

impl BudgetItem {
    pub fn close(&mut self, parts: Option<&[f64]>, frozen: bool) {
        if !frozen {
            if self.past.len() >= 12 { self.past.remove(0); }
            self.past.push(self.year);
        }
        if let Some(p) = parts && self.parts.is_empty() {
            let whole = p.iter().sum::<f64>().max(1e-12);
            self.parts = p.iter().map(|v| v / whole * self.year).chain([0.0]).collect();
        }
        let other = self.month - parts.map_or(0.0, |p| p.iter().sum());
        let last = self.parts.len().max(1) - 1;
        let row: Vec<f64> = (0..self.parts.len()).map(|k| if k == last { other } else { parts.map_or(0.0, |p| p[k]) }).collect();
        if frozen { (self.months, self.split) = (vec![self.month; 12], vec![row; 12]); } else {
            if self.months.len() != 12 { self.months = vec![self.year / 12.0; 12]; }
            if self.split.len() != 12 || self.split[0].len() != row.len() { self.split = vec![self.parts.iter().map(|v| v / 12.0).collect(); 12]; }
            self.months.remove(0);
            self.months.push(self.month);
            self.split.remove(0);
            self.split.push(row);
        }
        self.year = self.months.iter().sum();
        for (k, v) in self.parts.iter_mut().enumerate() { *v = self.split.iter().map(|m| m[k]).sum(); }
    }
    pub fn year_ago(&self) -> Option<f64> { if self.past.len() >= 12 { self.past.first().copied() } else { None } }
    pub fn cells(&mut self) -> impl Iterator<Item = &mut f64> { [&mut self.month, &mut self.year].into_iter().chain(&mut self.parts).chain(&mut self.past).chain(&mut self.months).chain(self.split.iter_mut().flatten()) }
    pub fn cede(&mut self, key: &str, share: f64) -> BudgetItem {
        let mut other = self.clone();
        other.key = key.into();
        for (a, b) in self.cells().zip(other.cells()) { *b *= share; *a -= *b; }
        other
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Bonds { pub bank: f64, pub central: f64, pub foreign: f64, pub domestic: f64 }
impl Bonds {
    pub fn cells(&mut self) -> [&mut f64; 4] { [&mut self.bank, &mut self.central, &mut self.foreign, &mut self.domestic] }
    pub fn held(&self) -> f64 { self.total() - self.central }
    pub fn total(&self) -> f64 { self.bank + self.central + self.foreign + self.domestic }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Books {
    pub owed: f64, pub owed0: f64, pub seen: f64, pub part: f64, pub late: f64, pub union: f64, pub swaps: f64, pub shares: f64,
    pub known: bool, pub held: [f64; 3], pub parts: [f64; 3], pub capital: f64, pub run: Vault, pub month: Vault,
    pub abroad: f64, pub sent: f64, pub passed: f64, pub drawn: f64, pub via: f64, pub traded: Sides, pub coupon: Bonds, pub paid: Vec<Bonds>, pub years: Vec<[f32; 3]>,
    pub balance: Sides, pub revalued: Sides, pub rest: f64, pub past: Vec<Sides>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sides { pub state: f64, pub central: f64, pub private: f64, pub abroad: f64, pub homes: f64, pub firms: f64, pub banks: f64 }
impl Sides {
    pub fn cells(&mut self) -> [&mut f64; 7] { [&mut self.state, &mut self.central, &mut self.private, &mut self.abroad, &mut self.homes, &mut self.firms, &mut self.banks] }
    pub fn with(mut self, other: &Sides, k: f64) -> Sides { let mut o = *other; for (a, b) in self.cells().into_iter().zip(o.cells()) { *a += *b * k; } self }
    pub fn sum(&self) -> f64 { self.state + self.central + self.private + self.abroad }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vault { pub reserves: f64, pub swaps: f64, pub relief: f64, pub unpaid: f64, pub decree: f64, pub currency: f64, pub assets: f64, pub found: f64, pub firms: f64, pub savings: f64, pub coupons: f64, pub remitted: f64, pub lent: f64 }
impl Vault {
    pub fn cells(&mut self) -> [&mut f64; 13] { [&mut self.reserves, &mut self.swaps, &mut self.relief, &mut self.unpaid, &mut self.decree, &mut self.currency, &mut self.assets, &mut self.found, &mut self.firms, &mut self.savings, &mut self.coupons, &mut self.remitted, &mut self.lent] }
    pub fn earned(&self) -> f64 { self.coupons + self.remitted + self.reserves + self.swaps + self.relief + self.unpaid + self.decree }
    pub fn revalued(&self) -> f64 { self.currency + self.assets + self.found }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Shadow {
    pub undeclared: f64, pub undeclared0: f64,
    pub interdiction: f64,
    pub markup: Vec<f64>,
    pub revenue: f64, pub laundered: f64, pub bribes: f64, pub seized: f64,
    pub value_added: f64,
    pub transit: f64, pub organized: f64,
    #[serde(default)]
    pub organized0: f64,
    pub black_market: Vec<f64>,
    #[serde(default)]
    pub banned: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxRegime { #[default] Float, Managed, Peg, Board, Adopted, Union }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Swap { pub from: CountryId, pub usd: f64, pub until: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Move { pub to: FxRegime, pub anchor: String, pub band: f64, pub ready: Date, pub cause: CauseId }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Moves { pub debt: f64, pub deficit: f64, pub cash: f64, pub currency: f64, pub assets: f64, pub assumed: f64, pub relief: f64, pub rest: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DebtBook { pub known: bool, pub debt: f64, pub cash: f64, pub hard: f64, pub named: Vec<f64>, pub run: Moves, pub month: Moves, pub year: Moves, pub past: Vec<Moves> }

impl Moves {
    pub fn cells(&mut self) -> [&mut f64; 8] { [&mut self.debt, &mut self.deficit, &mut self.cash, &mut self.currency, &mut self.assets, &mut self.assumed, &mut self.relief, &mut self.rest] }
}

impl DebtBook {
    pub fn open(&mut self, debt: f64, cash: f64) {
        self.named.clear();
        self.run = Moves::default();
        if !self.known { self.past.clear(); }
        self.known = true;
        self.debt = debt;
        self.cash = cash;
    }
    pub fn window(&self, debt: f64, cash: f64) -> (usize, f64, Moves, f64) {
        if !self.known { return (0, debt, Moves::default(), 0.0); }
        let mut sum = Moves { debt: debt - self.debt, cash: cash - self.cash, ..self.run };
        sum.deficit = sum.debt - sum.cash - sum.currency - sum.assets - sum.assumed + sum.relief;
        let late = std::mem::take(&mut sum.deficit);
        for mut m in self.past.iter().copied() { for (s, v) in sum.cells().into_iter().zip(m.cells()) { *s += *v; } }
        (self.past.len(), debt - sum.debt, sum, late)
    }
    pub fn close(&mut self, debt: f64, cash: f64, deficit: f64) {
        if self.known {
            let mut m = Moves { debt: debt - self.debt, deficit, cash: cash - self.cash, ..self.run };
            m.rest = m.debt - m.deficit - m.cash - m.currency - m.assets - m.assumed + m.relief;
            for (y, v) in self.year.cells().into_iter().zip(m.cells()) { *y = *y * 11.0 / 12.0 + *v; }
            self.month = m;
            if self.past.len() >= 12 { self.past.remove(0); }
            self.past.push(m);
        }
        self.open(debt, cash);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Drawn { pub works: [f64; 4], pub arms: f64, pub science: f64, pub weapons: f64, pub taken: [f64; 4], pub room: [f64; 4], pub projects: [f64; 2] }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Purchase { pub want: Vec<f64>, pub plan: Vec<f64>, pub got: Vec<f64>, pub paid: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Army { pub keep: Purchase, pub build: Purchase, pub rest: Purchase, pub granted: f64, pub unlisted: f64, pub stake: f64, pub ordered: bool }

impl Army {
    pub fn orders(&mut self) -> [&mut Purchase; 3] { [&mut self.keep, &mut self.build, &mut self.rest] }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fiscal { pub known: bool, pub by_law: bool, pub now: f64, pub limit: f64, pub from: f64, pub since: Option<Date>, pub cut: f64, pub held: f64, pub relief: f64, pub group: String, pub level: f64, pub procedure: Option<Procedure>, pub effort0: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Procedure { pub since: Date, pub set: Date, pub due: Date, pub opening: bool, pub from: f64, pub base: f64, pub trend: f64, pub path: f64, pub rates: Vec<f64>, pub raised: f64, pub over: f64, pub pace: f64, pub guns: f64, pub gap: f64, pub judged: Option<Date>, pub notice: bool, pub failures: u32, pub fined: bool, pub held: f64, pub holds: Option<Date>, pub paying: [f64; 2], pub paid: f64, pub stake: f64 }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lent { pub shared: bool, pub first: [f64; 3], pub since: [f64; 3] }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub count: f64, pub price: f64, pub base: f64, pub pipeline: Vec<f64>, pub started: f64, pub done: f64, pub extra: f64,
    pub income0: f64, pub space0: f64, pub loan0: f64, pub drift: f64, pub hope: f64, pub step: f64, pub pull: f64, pub built: f64,
    pub contract: f64, pub loans: [f64; 10], pub aided: [f64; 10], pub weight: [f64; 10], pub plain: [f64; 10], pub distress: f64, pub strain: f64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Visit { pub first: Option<[f64; 2]>, pub draw: [f64; 3] }
impl Visit { pub fn pull(&self) -> f64 { (self.draw[0] + self.draw[1]).exp() } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Homes {
    pub fixed: f64, pub owners: f64, pub margin: f64, pub rate0: f64, pub first: f64, pub calm: f64, pub fear: f64, pub cost0: f64,
    pub over: f64, pub lent: f64, pub lost: f64, pub taxed: f64, pub covered: f64, pub pantry: Vec<f64>, pub tilt: Vec<f64>, pub history: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Monetary {
    pub regime: FxRegime, pub anchor: String, pub parity: f64, pub band: f64, pub since: Option<Date>, pub cause: Option<CauseId>, pub moving: Option<Move>,
    pub credibility: f64, pub gap: f64, pub threat: f64, pub cover: f64, pub jolt: f64, pub flight: f64, pub foreign_flow: f64, pub open0: f64,
    pub assets: [f64; 5], pub blocked: [bool; 5], pub frozen: f64, pub gold: f64,
    pub dollar: f64, pub fx_debt: f64, pub debt_gain: f64, pub freeze: i32,
    pub governor: Option<PersonId>, pub hawk: f64, pub loyal: f64, pub lean: f64,
    pub forced: Option<f64>, pub forced_left: i32, pub premium0: f64, pub basis: f64, pub next: f64, pub reasons: Vec<(String, f64)>,
    pub guide: f64, pub guide_from: f64, pub guide_until: Option<Date>,
    pub intervene: f64, pub intervene_left: i32, pub quiet: bool,
    #[serde(default)]
    pub yields: i32,
    pub qe: f64, pub qe_left: i32, pub auto: f64, pub central0: f64,
    pub swaps: Vec<Swap>,
    pub history: Vec<[f64; 4]>,
    #[serde(default)]
    pub carry: f64,
    #[serde(default)]
    pub path: f64,
    #[serde(default)]
    pub usual: Option<f64>,
    #[serde(default)]
    pub invoice: [f64; 2],
    #[serde(default)]
    pub pact: i32,
    #[serde(default)]
    pub transfers: [f64; 2],
    #[serde(default)]
    pub hoard: f64,
    #[serde(default)]
    pub nest: f64,
    #[serde(default)]
    pub broke: Option<Date>,
    #[serde(default)]
    pub cover0: f64,
    #[serde(default)]
    pub street: f64,
    #[serde(default)]
    pub shy: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EconX {
    #[serde(default)]
    pub wish: f64,
    #[serde(default)]
    pub toll: [f64; 2],
    #[serde(default)]
    pub visit: Visit,
    #[serde(default)]
    pub cur: Monetary,
    pub merchant: Option<Acc>,
    pub locked: Option<Acc>,
    pub pd: Vec<f64>, pub landed: Vec<f64>, pub landed0: Vec<f64>, pub price0: Vec<f64>,
    pub swing: f64, pub lift: Vec<f64>, pub rise: Vec<f64>, pub short: Vec<f64>, pub parity: Vec<f64>,
    pub dem: Vec<f64>, pub dem_ex: Vec<f64>, pub dem0: Vec<f64>,
    pub pool: Vec<f64>,
    pub payout: Vec<f64>,
    pub import_bill: Vec<f64>, pub import_duty: Vec<f64>, pub import_freight: Vec<f64>, pub import_qty: Vec<f64>, pub order: Vec<f64>,
    pub ex_order: Vec<f64>, pub ex_out: Vec<f64>, pub ex_fill: Vec<f64>, pub ex_paid: Vec<f64>,
    pub import_ref: Vec<f64>,
    pub month_imports: f64, pub month_exports: f64,
    pub mu: Vec<f64>, pub mu0: Vec<f64>,
    #[serde(default)]
    pub range: f64,
    #[serde(default)]
    pub load: Vec<f64>,
    #[serde(default)]
    pub rivals: Vec<f64>,
    #[serde(default)]
    pub force0: f64,
    pub intensity: Vec<f64>, pub intensity0: Vec<f64>, #[serde(default)] pub gasless: f64,
    pub gamma: Vec<f64>, pub beta: Vec<f64>,
    pub fill: Vec<f64>,
    pub book: GoodsBook,
    pub cost: Vec<f64>,
    pub mix: Vec<Vec<f64>>,
    pub crew: Vec<f64>, pub pay: Vec<f64>,
    pub margin0: Vec<f64>, pub margin: Vec<f64>, pub outlook: Vec<f64>,
    pub output: Vec<f64>, pub output0: Vec<f64>, pub knowhow: Vec<f64>,
    pub ind_pnl: Vec<Pnl>, pub ind_avg: Vec<Pnl>,
    pub wage: [f64; 3],
    pub u_natural: f64, pub tfp_trend: f64, pub tfp_index: f64,
    pub cap_scale: f64, pub depreciation: f64,
    pub labor_force: f64, pub vacancies: f64,
    pub expected: f64,
    pub bonds: Bonds, pub avg_yield: f64, pub neutral: f64,
    #[serde(default)]
    pub lesson: f64,
    #[serde(default)]
    pub idle: f64,
    pub hh_loans: f64, pub credit: f64,
    pub funding: f64, pub default_months: i32,
    pub capital_flow: f64, pub foreign_assets: f64, pub fund_assets: f64,
    pub panic: f64, pub trust_bank: f64,
    pub mpc: f64, pub wealth0: f64,
    pub capex: Option<Acc>, pub capex_plan: Vec<f64>, pub gov_plan: Vec<f64>,
    pub extra_use: Vec<(u16, f64)>,
    pub infeed: Vec<f64>, pub cost0: Vec<f64>, pub va_base: Vec<f64>, pub cpi_base: Vec<f64>,
    pub policy_ref_corporate: f64, pub dispatch: [f64; 4], pub fuel_ref: [f64; 2],
    pub new_loans: f64, pub energy_sub: f64, pub product_tax: f64, pub freight_fill: f64, pub real_month: f64, pub cpi_now: f64, pub real_rate0: f64,
    pub budget: Budget, pub other_exp: f64, pub distress: f64, pub debt_ref: f64, pub value: f64, pub ext_value: f64, pub hh_ratio: f64, pub hh_rate: f64, pub skill0: [f64; 3], pub growth_gap: f64, pub participation: f64, pub retire0: f64, pub hours0: f64, pub employed0: f64, pub index0: f64, pub capex_mix: Vec<f64>, pub capex_done: f64, pub capex_goal: f64, pub flows: [f64; 4], pub capital_in: f64, pub research: f64, pub alarm: f64, pub buyout: f64, pub printed: f64, pub pw0: f64, pub invest_tilt: Vec<f64>, pub norm: Vec<f64>, pub run0: Vec<f64>, pub plan_gdp: f64, pub plan_k: f64, pub mood0: [f64; 2], pub busy: Vec<f64>, pub drive0: f64, pub calm0: f64, pub rate_gap: f64,
    pub month_budget: Vec<(String, f64)>, pub month_parts: Vec<(String, Vec<f64>)>, pub gov_keys: Vec<(String, f64)>, pub risk0: f64, pub lent: Option<Lent>, pub spread: f64, pub mil0: f64, pub score0: f64, pub benefits: f64, pub program_goods: Vec<f64>, pub sales_ref: Vec<f64>, pub part_wage: f64, pub month_wages: f64, pub profits: f64, pub profits0: f64, pub inflows: Vec<(u16, f64)>, pub cb_loss: f64, pub price_prev: Vec<f64>, pub world_real0: f64, pub spread_base: f64, pub index_base: f64, pub infra0: [f64; 2], pub group_ref: [f64; 10], pub known: Vec<(String, CauseId, super::Date)>, pub embargo: Option<CauseId>, pub mining: f64, pub state_mining: f64, pub state_coin: u16, pub enforcement0: f64, pub shortage: Vec<u8>, pub tax_wage_base: f64, pub trust0: f64, pub audit0: f64, pub capped: Vec<bool>, pub gdp0: f64,
    pub tax_effort: f64, pub welfare_cov: f64, pub other_rev: f64,
    #[serde(default)]
    pub ore: f64,
    #[serde(default)]
    pub named: Drawn,
    pub policy_prev: Vec<f64>, pub policy_cause: Vec<Option<CauseId>>,
    pub vat_due: f64, pub excise_due: f64,
    pub lng_in: f64, pub lng_out: f64,
    #[serde(default)]
    pub fuel_rule: f64,
    #[serde(default)]
    pub fuel_gap: [f64; 2],
    pub lng_need: [f64; 2],
    pub gwh: f64,
    pub crime: Option<Acc>,
    pub logistics: f64, pub logistics0: f64, pub haul: f64, pub fund: f64, pub reserve_pay: f64, pub weak_bank: i32, pub bank_float: f64, pub mix0: Vec<Vec<f64>>, pub energy_sub0: f64, pub freight_abroad: f64,
    pub va_month: [f64; 6], pub va_year: Vec<[f64; 6]>, pub gdp_months: Vec<f64>, pub gdp_real_months: Vec<f64>, #[serde(default)] pub real_years: Vec<f64>, pub cpi_months: Vec<f64>, #[serde(default)] pub core_months: Vec<f64>, #[serde(default)] pub core_now: f64,
    pub final_use: [f64; 5], pub final_year: Vec<[f64; 5]>,
    pub shadow: Shadow,
    #[serde(default)]
    pub books: Books,
    #[serde(default)]
    pub own: OwnTrades,
    #[serde(default)]
    pub supply: WorkSupply,
    #[serde(default)]
    pub upkeep: super::Upkeep,
    pub quiet: Vec<(String, super::Date)>,
    pub homes: Homes,
    pub real_slow: f64,
    pub reach: [f64; 6],
    pub cheap: [f64; 3],
    pub lever: Vec<f64>,
    pub fiscal: Fiscal,
    pub union: f64,
    pub access: f64,
    pub friction: f64,
    pub gini_known: bool, #[serde(default)] pub fled: [f64; 2], #[serde(default)] pub top_taken: f64, #[serde(default)] pub top_taken0: f64, #[serde(default)] pub pull0: f64, #[serde(default)] pub newcomers: f64, #[serde(default)] pub newcomers0: f64, #[serde(default)] pub settled: bool, #[serde(default)] pub rivals0: Option<f64>,
    pub reserve_plan: Vec<(GoodId, f64)>,
    #[serde(default)]
    pub arms: Armoury,
    #[serde(default)]
    pub credits: Vec<Credit>,
    #[serde(default)]
    pub curb: Curb,
    #[serde(default)]
    pub halt: Vec<f64>,
    pub offline: f64, pub rumour: f64, pub equity: Vec<f64>, pub stake: f64,
    pub unfit: f64, pub sick: f64,
    #[serde(default)]
    pub coped: f64,
    #[serde(default)]
    pub ahead: Ahead,
    #[serde(default)]
    pub shield: [f64; 2],
    #[serde(default)]
    pub adopt: Vec<f64>,
    #[serde(default)]
    pub chase: Chase,
    #[serde(default)]
    pub army: Army,
    #[serde(default)]
    pub owing: DebtBook,
    #[serde(default)]
    pub ground: Vec<f64>,
    #[serde(default)]
    pub legacy: Vec<f64>,
    #[serde(default)]
    pub grid: Vec<f64>,
    #[serde(default)]
    pub grid0: Vec<f64>,
    #[serde(default)]
    pub spoils: [f64; 2],
    #[serde(default)]
    pub crowd: f64, pub u_base: f64,
    #[serde(default)]
    pub force1: f64,
    pub grip: [f64; 4],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chase { pub known: bool, pub level0: f64, pub level: f64, pub real0: f64, pub invest0: f64, pub farm0: f64, pub school0: f64, pub lag0: f64, pub trade0: f64, pub stable0: f64, pub wide0: f64, pub gap: f64, pub catchup: f64, pub rebound: f64, pub under: f64, pub worth: f64, pub parts: [f64; 6], pub due: [f64; 5] }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ahead { pub kind: String, pub part: f64, pub left: i32, pub owed: f64, pub monthly: f64, pub cause: Option<CauseId> }
impl Ahead { pub fn runs(&self) -> bool { self.left > 0 || self.owed > 0.0 } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Curb { pub contact: f64, pub other: f64, pub industry: f64, pub absent: f64, pub borders: f64 }
impl Curb {
    pub fn lockdown(activity: f64, absent: f64, borders: f64) -> Self {
        let loss = (1.0 - activity).clamp(0.0, 0.9);
        Curb { contact: (3.0 * loss).min(0.92), other: 0.7 * loss, industry: 0.45 * loss, absent: absent.clamp(0.0, 0.5), borders: borders.clamp(0.0, 1.0) }
    }
    pub fn calm(&self) -> bool { *self == Curb::default() }
    pub fn eased(&self, coped: f64) -> Self { let k = 1.0 - coped.clamp(0.0, 1.0); Curb { contact: self.contact * k, other: self.other * k, industry: self.industry * k, absent: self.absent, borders: self.borders * (1.0 - 0.6 * coped.clamp(0.0, 1.0)) } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderState { #[default] Open, Blocked, Done, Cancelled }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArmsOrder {
    pub id: u32, pub class: String, pub good: GoodId, pub seller: Option<CountryId>, pub firm: Option<FirmId>,
    pub count: f64, pub ready: f64, pub handed: f64, pub unit: f64, pub paid: f64, pub placed: Date, pub months: i32, pub lead: i32,
    pub offset: f64, pub licence: bool, pub state: OrderState, pub stalled: i32, pub rate: f64, pub value: f64, pub cause: Option<CauseId>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Armoury {
    pub next: u32, pub orders: Vec<ArmsOrder>, pub depot: BTreeMap<String, f64>, pub licences: Vec<String>,
    pub level: f64, pub shift: f64, pub taken: Vec<(u16, f64)>, pub sold: f64,
}
impl EconX {
    pub fn felt(&self) -> Curb { self.curb.eased(self.coped) }
    pub fn collect_arms(&mut self) -> BTreeMap<String, f64> { std::mem::take(&mut self.arms.depot) }
    pub fn settle(&mut self, value: f64, flow: Flow) {
        if self.owing.named.is_empty() { self.owing.named = vec![0.0; Flow::COUNT]; }
        self.owing.named[flow as usize] += value;
    }
    pub fn enter(&mut self, key: &str, value: f64, flow: Flow) {
        self.settle(value, flow);
        self.month_budget.push((key.into(), value));
    }
    pub fn split(&mut self, key: &str, parts: &[f64]) {
        match self.month_parts.iter_mut().find(|p| p.0 == key) {
            Some(p) => for (a, b) in p.1.iter_mut().zip(parts) { *a += b; },
            None => self.month_parts.push((key.into(), parts.to_vec())),
        }
    }
    pub fn debt(&self, fx: f64) -> f64 { self.bonds.total() + self.owed_abroad() * fx }
    pub fn owed_abroad(&self) -> f64 { self.credits.iter().map(|c| c.owed).sum() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lender { #[default] Fund, Bank, State }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Credit {
    pub kind: Lender, pub tag: u32, pub lenders: Vec<(CountryId, f64)>, pub total: f64, pub drawn: f64, pub owed: f64, pub rate: f64,
    pub since: Date, pub grace: i32, pub months: i32, pub senior: bool, pub missed: i32, pub last: Date, pub cause: Option<CauseId>,
}
#[derive(Clone, Copy, Debug)]
pub struct Terms { pub rate: f64, pub grace: i32, pub months: i32, pub senior: bool }
impl Terms {
    pub fn fund() -> Self { Terms { rate: 0.035, grace: 40, months: 60, senior: true } }
    pub fn bank() -> Self { Terms { rate: 0.015, grace: 60, months: 180, senior: true } }
    pub fn state() -> Self { Terms { rate: 0.03, grace: 24, months: 120, senior: false } }
}

impl World {
    pub fn lend(&mut self, to: CountryId, usd: f64, lenders: &[(CountryId, f64)], kind: Lender, tag: u32, terms: Terms, cause: Option<CauseId>) -> f64 {
        let mut got = 0.0;
        if lenders.is_empty() { got = usd.max(0.0); }
        for (l, k) in lenders {
            if *l == to { continue; }
            let e = &mut self.countries[l.i()].econ;
            let (gov, dealer, fx) = (e.gov, e.fx_dealer, e.m.fx.max(1e-12));
            let v = e.ledger.pay(gov, dealer, usd * k * fx, Flow::Loan);
            e.x.owing.run.assets += v;
            got += v / fx;
        }
        if got <= 0.0 { return 0.0; }
        let date = self.date;
        let e = &mut self.countries[to.i()].econ;
        let (gov, dealer, fx) = (e.gov, e.fx_dealer, e.m.fx.max(1e-12));
        e.ledger.pay(dealer, gov, got * fx, Flow::Loan);
        e.m.debt += got * fx;
        match e.x.credits.iter_mut().find(|c| c.kind == kind && c.tag == tag) {
            Some(c) => { c.total += got; c.drawn += got; c.owed += got; c.last = date; }
            None => e.x.credits.push(Credit { kind, tag, lenders: lenders.to_vec(), total: got, drawn: got, owed: got, rate: terms.rate, since: date, grace: terms.grace, months: terms.months, senior: terms.senior, missed: 0, last: date, cause }),
        }
        got
    }
    pub fn owed_on(&self, who: CountryId, kind: Lender, tag: u32) -> f64 { self.country(who).econ.x.credits.iter().find(|c| c.kind == kind && c.tag == tag).map_or(0.0, |c| c.owed) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Trade {
    #[serde(default)]
    pub asset_price: [f64; 5],
    pub shares: Vec<Vec<Vec<(CountryId, f32)>>>,
    pub flow: Vec<Vec<f32>>,
    pub world_price: Vec<f64>,
    pub contracts: Vec<Contract>,
    #[serde(default)]
    pub pref: Vec<Vec<Vec<(CountryId, f32)>>>,
    #[serde(default)]
    pub plan: Vec<Vec<Vec<f32>>>,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub lost: Vec<f64>,
    #[serde(default)]
    pub world_value: Vec<(f64, f64)>,
    #[serde(default)]
    pub net_stamp: u64,
    #[serde(default)]
    pub wear: Vec<u8>,
    #[serde(default)]
    pub gwh_per_unit: f64,
    #[serde(default)]
    pub earn: Vec<Vec<f32>>,
    #[serde(default)]
    pub held: Vec<Held>,
    #[serde(default)]
    pub needs: Vec<Vec<Need>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Need { pub from: CountryId, pub good: GoodId, pub share: f32, pub gap: f32, pub weeks: f32, pub loss: f32, pub bare: f32, pub next: Option<(CountryId, f32)> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Held { pub by: CountryId, pub to: EntityRef, pub sum: f64, pub since: Date, #[serde(default)] pub told: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cargo { General, Liquid, PipeGas, Lng, Power }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Route { pub from: CountryId, pub to: CountryId, pub cargo: Cargo, pub edges: Vec<u32>,
    pub cost: f64, pub cost0: f64,
    pub open: f64,
    #[serde(default)]
    pub shy: f64,
    pub load: f64,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub toll: f64,
    #[serde(default)]
    pub risk: f64,
    #[serde(default)]
    pub stop: f64,
    #[serde(default)]
    pub held: Vec<(GoodId, f64)>,
    #[serde(default)]
    pub lost: f64,
    #[serde(default)]
    pub days: f64,
    #[serde(default)]
    pub late: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contract { pub from: CountryId, pub to: CountryId, pub good: GoodId, pub weekly: f64, pub price: f64, pub until: super::Date }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Crypto {
    pub name: String, pub code: String,
    pub price: f64, pub supply: f64, pub trust: f64,
    pub mining: f64,
    pub holdings: Vec<(EntityRef, f64)>,
    pub history: Vec<f32>,
    #[serde(default)]
    pub privacy: f64,
    #[serde(default)]
    pub proof_of_work: f64,
    #[serde(default)]
    pub appeal: f64,
    #[serde(default)]
    pub price0: f64,
    #[serde(default)]
    pub held: f64,
    #[serde(default)]
    pub base: [f64; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gang {
    pub id: GangId, pub name: String, pub home: CountryId,
    pub acc: Acc,
    pub power: f64, pub heat: f64,
    pub goods: Vec<GoodId>,
    pub presence: Vec<(CountryId, f64)>,
    pub boss: Option<PersonId>,
    #[serde(default)]
    pub revenue: f64,
    #[serde(default)]
    pub bribes: f64,
    #[serde(default)]
    pub laundered: f64,
    #[serde(default)]
    pub fronts: Vec<FirmId>,
}
