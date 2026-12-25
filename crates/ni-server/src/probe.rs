use ni_core::prelude::*;
use std::collections::BTreeMap;

pub type Figures = BTreeMap<String, f64>;

pub const VIEWS: [&str; 10] = ["economy.overview", "economy.budget", "economy.shadow", "economy.housing", "economy.finance", "society.overview", "society.population", "society.health", "politics.government", "politics.parties"];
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

pub fn positional(key: &str) -> bool { key.as_bytes().windows(2).any(|w| w[0] == b'[' && w[1].is_ascii_digit()) }

pub fn figures(e: &Engine, c: CountryId) -> Figures {
    let x = e.world.country(c);
    let m = &x.econ.m;
    let g = m.gdp.max(1e-9);
    let mut out: Figures = [("core.real_gdp", m.gdp_real), ("core.prices", m.cpi), ("core.unemployment", m.unemployment), ("core.real_wage", m.wage / m.cpi.max(1e-9)), ("core.debt_to_gdp", m.debt / g), ("core.balance_to_gdp", (m.revenue - m.spending) / g),
        ("core.inequality", m.gini), ("core.shadow_economy", m.shadow_share), ("core.population", x.population()), ("core.health", x.society.health), ("core.education", x.society.education), ("core.crime", x.society.crime),
        ("core.mood", x.society.mood), ("core.trust", x.society.trust), ("core.cohesion", x.society.cohesion), ("core.strikes", x.society.strikes), ("core.approval", x.politics.approval), ("core.stability", x.politics.stability),
        ("core.legitimacy", x.politics.legitimacy), ("core.unrest", x.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / x.population().max(1e-9))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    for view in VIEWS { if let Ok(v) = e.query(Viewer { country: Some(c), omniscient: true }, view, &json!({})) { flatten(view, &v, 0, &mut out); } }
    out.retain(|k, _| !positional(k));
    out
}

pub fn change(before: f64, after: f64) -> f64 { (after - before) / before.abs().max(after.abs()).max(1e-9) }
