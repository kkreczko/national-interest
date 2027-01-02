use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Acc(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccKind { Gov, CentralBank, Bank, FxDealer, Group, SmallFirms, Firm, Gang, Person, Fund, Other, Locked }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purse { State, Central, Banks, Abroad, Homes, Firms }
impl Purse { pub const COUNT: usize = 6; pub const ALL: [Purse; 6] = [Purse::State, Purse::Central, Purse::Banks, Purse::Abroad, Purse::Homes, Purse::Firms]; }
impl AccKind {
    pub fn sector(self) -> Purse {
        match self { AccKind::Gov => Purse::State, AccKind::CentralBank => Purse::Central, AccKind::Bank | AccKind::Fund => Purse::Banks, AccKind::FxDealer | AccKind::Locked => Purse::Abroad, AccKind::Group | AccKind::Gang | AccKind::Person => Purse::Homes, AccKind::SmallFirms | AccKind::Firm | AccKind::Other => Purse::Firms }
    }
}

macro_rules! flows {
    ($($n:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Flow { $($n),* }
        impl Flow {
            pub const ALL: &'static [Flow] = &[$(Flow::$n),*];
            pub const COUNT: usize = Self::ALL.len();
            pub fn name(self) -> &'static str { match self { $(Flow::$n => stringify!($n)),* } }
        }
    };
}
flows!(
    Wages, Consumption, Intermediate, Investment, Export, Import, Tariff, IncomeTax, SocialContrib, CorporateTax, Vat, Excise,
    PropertyTax, WealthTax, CapitalTax, BankLevy, Royalty, CarbonTax, WindfallTax, AuditFines, Pension, UnemploymentBenefit,
    FamilyBenefit, SocialAid, PublicWages, GovPurchase, GovInvestment, Subsidy, MilitarySpend, ForeignAid, Dividend, Interest,
    Loan, Repayment, BondSale, BondRedemption, Bailout, Bribe, Crime, CryptoTrade, Seizure, Remittance, Fee, AssetSale, Program, Other, Shares,
);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
    bal: Vec<i64>,
    kind: Vec<AccKind>,
    overdraft: Vec<bool>,
    issued: i64,
    month: Vec<i64>,
    last_month: Vec<i64>,
    #[serde(default)]
    treasury: Vec<i64>,
    #[serde(default)]
    sides: Vec<i64>,
    #[serde(skip)]
    last_sides: Vec<i64>,
}
pub const SCALE: f64 = 1e6;
const LIMIT: i64 = i64::MAX / 4;
fn to_i(x: f64) -> i64 { if x.is_finite() { (x * SCALE).round() as i64 } else { 0 } }

impl Ledger {
    pub fn new() -> Self { Ledger { month: vec![0; Flow::COUNT], last_month: vec![0; Flow::COUNT], ..Default::default() } }
    pub fn open(&mut self, kind: AccKind, overdraft: bool) -> Acc {
        self.bal.push(0);
        self.kind.push(kind);
        self.overdraft.push(overdraft);
        Acc(self.bal.len() as u32 - 1)
    }
    pub fn balance(&self, a: Acc) -> f64 { self.bal[a.0 as usize] as f64 / SCALE }
    pub fn kind(&self, a: Acc) -> AccKind { self.kind[a.0 as usize] }
    pub fn pay(&mut self, from: Acc, to: Acc, amount: f64, flow: Flow) -> f64 {
        let (f, t) = (from.0 as usize, to.0 as usize);
        let mut a = to_i(amount);
        if a <= 0 { return 0.0; }
        if !self.overdraft[f] { a = a.min(self.bal[f].max(0)); }
        if f != t { a = a.min(LIMIT.saturating_sub(self.bal[t])).min(self.bal[f].saturating_add(LIMIT)).max(0); }
        self.bal[f] -= a;
        self.bal[t] += a;
        if f != t { self.tally(f, flow, -a); self.tally(t, flow, a); }
        self.turnover(flow, a);
        a as f64 / SCALE
    }
    pub fn issue(&mut self, to: Acc, amount: f64, flow: Flow) -> f64 {
        let a = to_i(amount).min(LIMIT.saturating_sub(self.bal[to.0 as usize])).min(LIMIT.saturating_sub(self.issued)).max(0);
        self.bal[to.0 as usize] += a;
        self.issued += a;
        self.tally(to.0 as usize, flow, a);
        self.turnover(flow, a);
        a as f64 / SCALE
    }
    pub fn retire(&mut self, from: Acc, amount: f64, flow: Flow) -> f64 {
        let f = from.0 as usize;
        let mut a = to_i(amount).max(0);
        if !self.overdraft[f] { a = a.min(self.bal[f].max(0)); }
        a = a.min(self.bal[f].saturating_add(LIMIT)).min(self.issued.saturating_add(LIMIT)).max(0);
        self.bal[f] -= a;
        self.issued -= a;
        self.tally(f, flow, -a);
        self.turnover(flow, a);
        a as f64 / SCALE
    }
    fn turnover(&mut self, flow: Flow, a: i64) {
        if self.month.len() < Flow::COUNT { self.month.resize(Flow::COUNT, 0); }
        self.month[flow as usize] = self.month[flow as usize].saturating_add(a);
    }
    fn tally(&mut self, acc: usize, flow: Flow, a: i64) {
        if self.sides.len() < Flow::COUNT * Purse::COUNT { self.sides.resize(Flow::COUNT * Purse::COUNT, 0); }
        let at = flow as usize * Purse::COUNT + self.kind[acc].sector() as usize;
        self.sides[at] = self.sides[at].saturating_add(a);
        if self.kind[acc] != AccKind::Gov { return; }
        if self.treasury.len() < Flow::COUNT { self.treasury.resize(Flow::COUNT, 0); }
        self.treasury[flow as usize] = self.treasury[flow as usize].saturating_add(a);
    }
    pub fn take_treasury(&mut self) -> Vec<f64> {
        let v = std::mem::take(&mut self.treasury);
        (0..Flow::COUNT).map(|f| v.get(f).copied().unwrap_or(0) as f64 / SCALE).collect()
    }
    pub fn side(&self, flow: Flow, sector: Purse) -> f64 { self.sides.get(flow as usize * Purse::COUNT + sector as usize).copied().unwrap_or(0) as f64 / SCALE }
    pub fn side_last(&self, flow: Flow, sector: Purse) -> f64 { self.last_sides.get(flow as usize * Purse::COUNT + sector as usize).copied().unwrap_or(0) as f64 / SCALE }
    pub fn clear_sides(&mut self) { self.last_sides = std::mem::take(&mut self.sides); }
    pub fn held(&self, sector: Purse) -> f64 { self.bal.iter().zip(&self.kind).filter(|v| v.1.sector() == sector).map(|v| *v.0 as i128).sum::<i128>() as f64 / SCALE }
    pub fn put_treasury(&mut self, v: &[f64]) { self.treasury = v.iter().map(|x| to_i(*x)).collect(); }
    pub fn issued(&self) -> f64 { self.issued as f64 / SCALE }
    pub fn flow_month(&self, f: Flow) -> f64 { self.month.get(f as usize).copied().unwrap_or(0) as f64 / SCALE }
    pub fn flow_last(&self, f: Flow) -> f64 { self.last_month.get(f as usize).copied().unwrap_or(0) as f64 / SCALE }
    pub fn close_month(&mut self) {
        self.last_month.clone_from(&self.month);
        self.month.iter_mut().for_each(|x| *x = 0);
    }
    pub fn check(&self) -> Result<(), String> {
        let sum: i128 = self.bal.iter().map(|x| *x as i128).sum();
        if sum != self.issued as i128 { return Err(format!("ledger: sum of balances {sum} != issued {}", self.issued)); }
        match self.bal.iter().zip(&self.overdraft).position(|(b, o)| *b < 0 && !o) {
            Some(i) => Err(format!("ledger: account {i} ({:?}) has a forbidden overdraft {}", self.kind[i], self.bal[i])),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conserves_money_and_blocks_overdraft() {
        let mut l = Ledger::new();
        let (a, b, g) = (l.open(AccKind::Group, false), l.open(AccKind::Firm, false), l.open(AccKind::Gov, true));
        l.issue(a, 10.0, Flow::Loan);
        assert_eq!(l.pay(a, b, 25.0, Flow::Consumption), 10.0);
        assert_eq!(l.pay(g, a, 3.0, Flow::Pension), 3.0);
        assert_eq!(l.pay(b, a, -5.0, Flow::Other), 0.0);
        assert_eq!(l.pay(b, a, f64::NAN, Flow::Other), 0.0);
        l.retire(b, 4.0, Flow::Repayment);
        assert_eq!((l.balance(a), l.balance(b), l.balance(g), l.issued()), (3.0, 6.0, -3.0, 6.0));
        l.check().unwrap();
    }
    #[test]
    fn huge_sums_saturate_instead_of_wrapping() {
        let mut l = Ledger::new();
        let (a, b, g) = (l.open(AccKind::Group, false), l.open(AccKind::Firm, false), l.open(AccKind::Gov, true));
        for _ in 0..12 { l.issue(a, 1e13, Flow::Loan); l.pay(a, b, 1e13, Flow::Consumption); l.pay(g, a, 1e13, Flow::Pension); l.retire(g, 1e13, Flow::Repayment); }
        for x in [a, b, g] { assert!(l.balance(x).abs() < 3e12, "{}", l.balance(x)); }
        l.check().unwrap();
    }
}
