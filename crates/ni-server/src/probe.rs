use crate::office;
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub type Figures = BTreeMap<String, f64>;

pub const VIEWS: [&str; 12] = ["economy.overview", "economy.budget", "economy.shadow", "economy.housing", "economy.finance", "society.overview", "society.population", "society.health", "society.prisons", "society.hospitals", "politics.government", "politics.parties"];
const SKIP: [&str; 9] = ["date", "year", "since", "id", "seed", "face", "person", "color", "next"];

fn flatten(path: &str, v: &Value, depth: usize, out: &mut Figures) {
    match v {
        Value::Number(n) => { if let Some(x) = n.as_f64().filter(|x| x.is_finite()) { out.insert(path.to_string(), x); } }
        Value::Object(m) if depth < 5 => for (k, x) in m { if !SKIP.contains(&k.as_str()) { flatten(&format!("{path}.{k}"), x, depth + 1, out); } },
        Value::Array(a) if depth < 5 && a.len() <= 60 => for (i, x) in a.iter().enumerate() {
            let tag = ["id", "key", "kind", "short", "name"].iter().find_map(|k| x.get(*k).and_then(|t| t.as_str()).map(str::to_string)).unwrap_or_else(|| i.to_string());
            flatten(&format!("{path}[{tag}]"), x, depth + 1, out);
        },
        _ => {}
    }
}

pub const BALANCE: &str = "flow.balance";
pub const TRADE: &str = "flow.trade";
pub fn positional(key: &str) -> bool { key.as_bytes().windows(2).any(|w| w[0] == b'[' && w[1].is_ascii_digit()) }

pub fn core(e: &Engine, c: CountryId) -> Figures {
    let x = e.world.country(c);
    let m = &x.econ.m;
    let g = m.gdp.max(1e-9);
    let k = &x.econ.x;
    [("core.expected_inflation", k.expected), ("core.credibility", k.cur.credibility), ("core.loan_rate", m.loan_rate), ("core.currency_gap", k.cur.gap), ("core.run_on_the_currency", k.cur.threat), ("core.reserves_in_months", ni_economy::money::months_of_imports(x)), ("core.bank_panic", k.panic), ("core.bank_trust", k.trust_bank), ("core.credit", k.credit), ("core.bank_capital", cushion(x)), ("core.central_bank_bonds", k.bonds.central / g), ("core.printed", k.printed / g), ("core.market_access", k.funding), ("core.in_default", f64::from(k.default_months > 0)), ("core.real_exchange_rate", (m.cpi / k.ext_value.max(1e-12)).ln()), ("core.money", ni_economy::money::deposits(x) / g), ("core.empty_shelves", emptiness(x)),
        ("core.real_gdp", m.gdp_real), ("core.prices", m.cpi), ("core.unemployment", m.unemployment), ("core.real_wage", m.wage / m.cpi.max(1e-9)), ("core.debt_to_gdp", m.debt / g), ("core.debt_from_deficit", k.owing.year.deficit / g), ("core.debt_from_currency", k.owing.year.currency / g), ("core.debt_assumed", k.owing.year.assumed / g), ("core.debt_forgiven", k.owing.year.relief / g), ("core.debt_for_assets", (k.owing.year.assets + k.owing.year.cash) / g), ("core.debt_unexplained", k.owing.year.rest / g), ("core.balance_to_gdp", (m.revenue - m.spending) / g), ("core.real_revenue", m.revenue / m.cpi.max(1e-9)), ("core.real_spending", m.spending / m.cpi.max(1e-9)), ("core.real_deposits", ni_economy::money::deposits(x) / m.cpi.max(1e-9)), ("core.real_loans", x.econ.loans / m.cpi.max(1e-9)), ("core.exports_to_gdp", m.exports / g), ("core.imports_to_gdp", m.imports / g),
        ("core.inequality", m.gini), ("core.shadow_economy", m.shadow_share), ("core.population", x.population()), ("core.health", x.society.health), ("core.education", x.society.education), ("core.crime", x.society.crime),
        ("core.mood", x.society.mood), ("core.trust", x.society.trust), ("core.cohesion", x.society.cohesion), ("core.strikes", x.society.strikes), ("core.approval", x.politics.approval), ("core.stability", x.politics.stability),
        ("core.legitimacy", x.politics.legitimacy), ("core.unrest", x.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / x.population().max(1e-9))].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn cushion(c: &Country) -> f64 { let e = &c.econ; e.ledger.balance(e.bank) / (0.105 * (e.loans + 0.15 * e.x.bonds.bank)).max(1e-9) }
fn emptiness(c: &Country) -> f64 {
    let x = &c.econ.x;
    let (lost, all) = x.fill.iter().zip(&x.dem).zip(&c.econ.price).fold((0.0, 0.0), |s, ((f, d), p)| (s.0 + (1.0 - f.clamp(0.0, 1.0)) * d * p, s.1 + d * p));
    lost / all.max(1e-9)
}

pub fn pick(e: &Engine, c: CountryId, keys: &[String]) -> Figures {
    let mut all = core(e, c);
    for view in VIEWS { if keys.iter().any(|k| k.starts_with(view)) && let Ok(v) = e.query(Viewer { country: Some(c), omniscient: true }, view, &json!({})) { flatten(view, &v, 0, &mut all); } }
    let x = &e.world.country(c).econ;
    for k in keys.iter().filter(|k| k.starts_with("good.")) {
        let Some((g, what)) = k[5..].split_once('.').and_then(|(g, w)| Some((e.data.find_good(g)?.i(), w))) else { continue };
        let v = match what { "price" => x.price[g], "import_share" => x.x.mu[g], "unmet" => 1.0 - x.x.fill[g].clamp(0.0, 1.0), _ => continue };
        all.insert(k.clone(), v);
    }
    for k in keys.iter().filter(|k| k.starts_with("world.price.")) { if let Some(v) = e.data.find_good(&k[12..]).and_then(|g| e.world.trade.world_price.get(g.i())) { all.insert(k.clone(), *v); } }
    let own = e.world.country(c);
    let year = own.econ.m.gdp.max(1e-9);
    let flow = |v: &[BudgetItem], k: &str| v.iter().filter(|i| k.is_empty() || i.key == k).map(|i| i.month).sum::<f64>() * 12.0 / year;
    for k in keys {
        let v = if let Some(t) = k.strip_prefix("card.") { office::figure(e, c, t) }
            else if let Some(p) = k.strip_prefix("policy.") { e.data.find_policy(p).map(|p| own.policy(p)) }
            else if k == TRADE { Some((own.econ.m.exports - own.econ.m.imports) / year) }
            else if k == BALANCE { Some(flow(&own.econ.x.budget.revenue, "") - flow(&own.econ.x.budget.spending, "")) }
            else if let Some(i) = k.strip_prefix("line.") { Some(flow(&own.econ.x.budget.revenue, i) + flow(&own.econ.x.budget.spending, i)) }
            else { None };
        if let Some(v) = v { all.insert(k.clone(), v); }
    }
    keys.iter().map(|k| (k.clone(), all.get(k).copied().unwrap_or(0.0))).collect()
}

pub fn figures(e: &Engine, c: CountryId) -> Figures {
    let mut out = core(e, c);
    for view in VIEWS { if let Ok(v) = e.query(Viewer { country: Some(c), omniscient: true }, view, &json!({})) { flatten(view, &v, 0, &mut out); } }
    out.retain(|k, _| !positional(k));
    out
}

pub fn change(before: f64, after: f64) -> f64 { (after - before) / before.abs().max(after.abs()).max(1e-9) }
