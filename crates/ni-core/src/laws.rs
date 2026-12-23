//! Z czego składa się prawo. Tekst ustawy (gracza lub AI) zawsze sprowadza się do listy `LawOp`.
use crate::{data::GameData, ids::*, model::{Date, Regime, World}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LawOp {
    /// `policy` to id z `data/policies.json`.
    SetPolicy { policy: String, value: f64 },
    /// Cło na towar i/lub państwo; `None` = wszystkie.
    Tariff { country: Option<String>, good: Option<String>, rate: f64 },
    Embargo { country: String, good: Option<String>, on: bool },
    ExportBan { good: String, on: bool },
    /// Dotacja (dodatnia) lub dodatkowy podatek (ujemny) jako ułamek wartości produkcji branży.
    Subsidy { industry: String, rate: f64 },
    /// Zakaz albo legalizacja obrotu towarem w kraju.
    GoodLegality { good: String, legal: bool },
    PriceControl { good: String, max_price: Option<f64> },
    Nationalize { firm: FirmId, compensation: f64 },
    Privatize { firm: FirmId, share: f64 },
    /// Program społeczny lub gospodarczy: rodzaj, grupa docelowa, budżet roczny jako ułamek PKB.
    Program { name: String, kind: String, target: String, budget: f64, months: i32 },
    CancelProgram { name: String },
    ChangeRegime { regime: Regime },
    TermLength { months: i32 },
    BanParty { party: u8, on: bool },
}

/// Obowiązujący środek celowy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Measure { pub op: LawOp, pub since: Date, pub until: Option<Date>, pub cause: CauseId }

/// Sprawdza zapis ustawy względem danych gry; zwraca oczyszczoną listę albo powód odrzucenia.
pub fn validate(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Result<Vec<LawOp>, String> {
    let good = |g: &String| data.find_good(g).map(|_| ()).ok_or(format!("nieznany towar {g}"));
    let country = |k: &String| data.find_country(k).filter(|x| *x != c).map(|_| ()).ok_or(format!("nieznane państwo {k}"));
    let finite = |x: f64, lo: f64, hi: f64| if x.is_finite() { Ok(x.clamp(lo, hi)) } else { Err("wartość nie jest liczbą".to_string()) };
    ops.iter().cloned().map(|mut op| {
        match &mut op {
            LawOp::SetPolicy { policy, value } => { let p = &data.policies[data.find_policy(policy).ok_or(format!("nieznany parametr {policy}"))?.i()]; *value = finite(*value, p.min, p.max)?; if p.unit == "bool" { *value = value.round(); } }
            LawOp::Tariff { country: k, good: g, rate } => { if let Some(k) = k { country(k)?; } if let Some(g) = g { good(g)?; } *rate = finite(*rate, 0.0, 5.0)?; }
            LawOp::Embargo { country: k, good: g, .. } => { country(k)?; if let Some(g) = g { good(g)?; } }
            LawOp::ExportBan { good: g, .. } | LawOp::GoodLegality { good: g, .. } => good(g)?,
            LawOp::PriceControl { good: g, max_price } => { good(g)?; if let Some(p) = max_price { *p = finite(*p, 0.01, 1e6)?; } }
            LawOp::Subsidy { industry, rate } => { data.find_industry(industry).ok_or(format!("nieznana branża {industry}"))?; *rate = finite(*rate, -0.9, 0.9)?; }
            LawOp::Nationalize { firm, compensation: x } | LawOp::Privatize { firm, share: x } => { if firm.country() != c || w.country(c).firms.get(firm.idx()).is_none() { return Err("nieznana firma".into()); } *x = finite(*x, 0.0, 1.0)?; }
            LawOp::Program { budget, months, .. } => { *budget = finite(*budget, 0.0, 0.2)?; *months = (*months).clamp(1, 480); }
            LawOp::TermLength { months } => *months = (*months).clamp(12, 240),
            LawOp::BanParty { party, .. } => { w.country(c).politics.parties.get(*party as usize).ok_or("nieznana partia")?; }
            LawOp::CancelProgram { .. } | LawOp::ChangeRegime { .. } => {}
        }
        Ok(op)
    }).collect()
}

/// Wprowadza prawo w życie. Zwraca operacje przywracające poprzedni stan.
pub fn enact(w: &mut World, data: &GameData, c: CountryId, ops: &[LawOp], cause: CauseId) -> Vec<LawOp> {
    let date = w.date;
    let co = w.country_mut(c);
    let mut undo = vec![];
    for op in ops {
        let same = |m: &Measure| match (&m.op, op) {
            (LawOp::Tariff { country: a, good: b, .. }, LawOp::Tariff { country: x, good: y, .. }) => a == x && b == y,
            (LawOp::Embargo { country: a, good: b, .. }, LawOp::Embargo { country: x, good: y, .. }) => a == x && b == y,
            (LawOp::ExportBan { good: a, .. }, LawOp::ExportBan { good: b, .. }) | (LawOp::PriceControl { good: a, .. }, LawOp::PriceControl { good: b, .. }) | (LawOp::GoodLegality { good: a, .. }, LawOp::GoodLegality { good: b, .. }) => a == b,
            (LawOp::Subsidy { industry: a, .. }, LawOp::Subsidy { industry: b, .. }) => a == b,
            (LawOp::Program { name: a, .. }, LawOp::Program { name: b, .. } | LawOp::CancelProgram { name: b }) => a == b,
            _ => false,
        };
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = data.find_policy(policy) {
                undo.push(LawOp::SetPolicy { policy: policy.clone(), value: co.policies[p.i()] });
                co.policies[p.i()] = *value;
            },
            LawOp::Nationalize { .. } | LawOp::Privatize { .. } => co.pending_ops.push((op.clone(), cause)),
            LawOp::ChangeRegime { regime } => { undo.push(LawOp::ChangeRegime { regime: co.politics.regime }); co.politics.regime = *regime; }
            LawOp::TermLength { months } => { undo.push(LawOp::TermLength { months: co.politics.term_months }); co.politics.term_months = *months; }
            LawOp::BanParty { party, on } => { undo.push(LawOp::BanParty { party: *party, on: !on }); co.politics.parties[*party as usize].banned = *on; }
            _ => {
                let old: Vec<LawOp> = co.measures.iter().filter(|m| same(m)).map(|m| m.op.clone()).collect();
                co.measures.retain(|m| !same(m));
                // Zniesienie środka: usuwamy wpis i nie dodajemy nowego.
                let (lifted, off) = match op.clone() {
                    LawOp::Tariff { country, good, rate } => (rate <= 0.0, LawOp::Tariff { country, good, rate: 0.0 }),
                    LawOp::Embargo { country, good, on } => (!on, LawOp::Embargo { country, good, on: false }),
                    LawOp::ExportBan { good, on } => (!on, LawOp::ExportBan { good, on: false }),
                    LawOp::PriceControl { good, max_price } => (max_price.is_none(), LawOp::PriceControl { good, max_price: None }),
                    LawOp::Subsidy { industry, rate } => (rate == 0.0, LawOp::Subsidy { industry, rate: 0.0 }),
                    LawOp::GoodLegality { good, legal } => (false, LawOp::GoodLegality { good, legal: !legal }),
                    LawOp::Program { name, .. } => (false, LawOp::CancelProgram { name }),
                    o => (true, o),
                };
                if old.is_empty() { undo.push(off); } else { undo.extend(old); }
                let until = if let LawOp::Program { months, .. } = op { Some(date.plus(*months)) } else { None };
                if !lifted { co.measures.push(Measure { op: op.clone(), since: date, until, cause }); }
            }
        }
    }
    undo.reverse();
    undo
}
