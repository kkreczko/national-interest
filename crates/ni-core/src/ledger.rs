//! Księga państwa. Jedyne miejsce, w którym zmienia się stan pieniędzy.
//! Kwoty w API to miliony jednostek waluty lokalnej (f64), w środku i64 (1 jednostka).
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Acc(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccKind { Gov, CentralBank, Bank, FxDealer, Group, SmallFirms, Firm, Gang, Person, Fund, Other }

macro_rules! flows {
    ($($n:ident),* $(,)?) => {
        /// Rodzaj przepływu; sumy miesięczne tworzą rachunki narodowe i budżet.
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
    Loan, Repayment, BondSale, BondRedemption, Bailout, Bribe, Crime, CryptoTrade, Seizure, Remittance, Fee, AssetSale, Program, Other,
);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
    bal: Vec<i64>,
    kind: Vec<AccKind>,
    overdraft: Vec<bool>,
    /// Suma wyemitowanego pieniądza; zawsze równa sumie sald.
    issued: i64,
    /// Przepływy w bieżącym miesiącu wg `Flow`.
    month: Vec<i64>,
    last_month: Vec<i64>,
}
pub const SCALE: f64 = 1e6;
fn to_i(x: f64) -> i64 { if x.is_finite() { (x * SCALE).round() as i64 } else { 0 } }

impl Ledger {
    pub fn new() -> Self { Ledger { month: vec![0; Flow::COUNT], last_month: vec![0; Flow::COUNT], ..Default::default() } }
    /// `overdraft`: konto może zejść poniżej zera (skarb, bank centralny, dealer walutowy, bank).
    pub fn open(&mut self, kind: AccKind, overdraft: bool) -> Acc {
        self.bal.push(0);
        self.kind.push(kind);
        self.overdraft.push(overdraft);
        Acc(self.bal.len() as u32 - 1)
    }
    pub fn balance(&self, a: Acc) -> f64 { self.bal[a.0 as usize] as f64 / SCALE }
    pub fn kind(&self, a: Acc) -> AccKind { self.kind[a.0 as usize] }
    /// Przelew. Bez prawa do debetu przechodzi najwyżej tyle, ile jest na koncie. Zwraca kwotę przelaną.
    pub fn pay(&mut self, from: Acc, to: Acc, amount: f64, flow: Flow) -> f64 {
        let (f, t) = (from.0 as usize, to.0 as usize);
        let mut a = to_i(amount);
        if a <= 0 { return 0.0; }
        if !self.overdraft[f] { a = a.min(self.bal[f].max(0)); }
        self.bal[f] -= a;
        self.bal[t] += a;
        self.month[flow as usize] += a;
        a as f64 / SCALE
    }
    /// Emisja: kredyt bankowy albo bank centralny. Tylko `ni-economy`.
    pub fn issue(&mut self, to: Acc, amount: f64, flow: Flow) -> f64 {
        let a = to_i(amount).max(0);
        self.bal[to.0 as usize] += a;
        self.issued += a;
        self.month[flow as usize] += a;
        a as f64 / SCALE
    }
    /// Umorzenie: spłata kredytu, sterylizacja.
    pub fn retire(&mut self, from: Acc, amount: f64, flow: Flow) -> f64 {
        let f = from.0 as usize;
        let mut a = to_i(amount).max(0);
        if !self.overdraft[f] { a = a.min(self.bal[f].max(0)); }
        self.bal[f] -= a;
        self.issued -= a;
        self.month[flow as usize] += a;
        a as f64 / SCALE
    }
    pub fn issued(&self) -> f64 { self.issued as f64 / SCALE }
    pub fn flow_month(&self, f: Flow) -> f64 { self.month[f as usize] as f64 / SCALE }
    pub fn flow_last(&self, f: Flow) -> f64 { self.last_month[f as usize] as f64 / SCALE }
    pub fn close_month(&mut self) {
        self.last_month.clone_from(&self.month);
        self.month.iter_mut().for_each(|x| *x = 0);
    }
    /// Niezmiennik: suma sald = emisja. Dokładnie, bo liczymy na liczbach całkowitych.
    pub fn check(&self) -> Result<(), String> {
        let sum: i128 = self.bal.iter().map(|x| *x as i128).sum();
        if sum != self.issued as i128 { return Err(format!("księga: suma sald {sum} != emisja {}", self.issued)); }
        match self.bal.iter().zip(&self.overdraft).position(|(b, o)| *b < 0 && !o) {
            Some(i) => Err(format!("księga: konto {i} ({:?}) ma niedozwolony debet {}", self.kind[i], self.bal[i])),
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
}
