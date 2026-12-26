use ni_core::prelude::*;
use ni_server::probe::{change, figures, Figures};
use std::{collections::BTreeMap, path::Path, sync::{Arc, OnceLock}};

const MONTHS: i32 = 24;
const STATES: [&str; 6] = ["POL", "USA", "DEU", "BRA", "JPN", "TUR"];
const LAWS: [(&str, &str); 5] = [
    ("basic_income", "Pay every adult a basic income of a quarter of the average wage."),
    ("cannabis", "Legalise cannabis."),
    ("prohibition", "Ban alcohol."),
    ("police", "Double spending on the police and the courts."),
    ("hard_drugs", "Legalise opiates, cocaine and synthetic drugs."),
];

type Worlds = BTreeMap<String, Figures>;

fn data() -> Arc<GameData> { Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap()) }

fn world(laws: &[(&str, &str)], months: i32) -> Worlds {
    let d = data();
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, text) in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    }
    for _ in 0..months { e.step_month(&[]); }
    STATES.iter().map(|k| (k.to_string(), figures(&e, d.find_country(k).unwrap()))).collect()
}

fn place(law: usize, turn: usize) -> &'static str { STATES[(law + turn * 3) % STATES.len()] }

struct Report { base: Worlds, with: [Worlds; 2] }

fn report() -> &'static Report {
    static R: OnceLock<Report> = OnceLock::new();
    R.get_or_init(|| {
        let turn = |t: usize| world(&LAWS.iter().enumerate().map(|(i, x)| (place(i, t), x.1)).collect::<Vec<_>>(), MONTHS);
        Report { base: world(&[], MONTHS), with: [turn(0), turn(1)] }
    })
}

fn pairs(law: &str, key: &str) -> [(f64, f64); 2] {
    let i = LAWS.iter().position(|x| x.0 == law).unwrap();
    let r = report();
    [0, 1].map(|t| {
        let at = place(i, t);
        let read = |w: &Worlds| *w[at].get(key).unwrap_or_else(|| panic!("{at} has no figure {key}"));
        (read(&r.base), read(&r.with[t]))
    })
}

fn moves(law: &str, key: &str, least: f64) {
    for (i, (b, v)) in pairs(law, key).into_iter().enumerate() {
        let c = change(b, v);
        let at = place(LAWS.iter().position(|x| x.0 == law).unwrap(), i);
        assert!(if least > 0.0 { c >= least } else { c <= least }, "{law} in {at}: {key} went from {b:.4} to {v:.4} ({:+.1}%), expected at least {:+.1}%", c * 100.0, least * 100.0);
    }
}

fn shifts(law: &str, key: &str, least: f64) {
    for (i, (b, v)) in pairs(law, key).into_iter().enumerate() {
        let at = place(LAWS.iter().position(|x| x.0 == law).unwrap(), i);
        assert!(if least > 0.0 { v - b >= least } else { v - b <= least }, "{law} in {at}: {key} went from {b:.4} to {v:.4}, expected a shift of at least {least:+.4}");
    }
}

#[test]
fn a_basic_income_reaches_prices_inequality_crime_housing_and_the_budget() {
    shifts("basic_income", "core.balance_to_gdp", -0.02);
    moves("basic_income", "core.inequality", -0.05);
    moves("basic_income", "core.prices", 0.03);
    moves("basic_income", "core.crime", -0.03);
    moves("basic_income", "core.mood", 0.02);
    moves("basic_income", "economy.housing.price", 0.05);
    moves("basic_income", "economy.budget.interest_year", 0.05);
}

#[test]
fn legal_cannabis_grows_the_market_pays_excise_and_lowers_crime() {
    moves("cannabis", "economy.shadow.markets[cannabis].street_value", 0.04);
    moves("cannabis", "economy.budget.revenue[excise].share", 0.02);
    moves("cannabis", "core.crime", -0.004);
    shifts("cannabis", "core.health", -0.0005);
}

#[test]
fn prohibition_cuts_drinking_and_excise_and_feeds_the_underworld() {
    moves("prohibition", "society.health.body.alcohol", -0.08);
    moves("prohibition", "economy.budget.revenue[excise].month", -0.08);
    moves("prohibition", "economy.shadow.laundered", 0.06);
    moves("prohibition", "core.shadow_economy", 0.01);
    moves("prohibition", "core.trust", -0.005);
}

#[test]
fn more_police_means_less_crime_and_a_larger_bill() {
    moves("police", "economy.budget.spending[police].month", 0.3);
    moves("police", "core.crime", -0.025);
}

#[test]
fn a_legal_trade_in_hard_drugs_ruins_health_and_mood_and_starves_the_launderers() {
    moves("hard_drugs", "economy.shadow.laundered", -0.15);
    shifts("hard_drugs", "core.health", -0.02);
    shifts("hard_drugs", "core.mood", -0.02);
    moves("hard_drugs", "core.approval", -0.03);
}

#[test]
fn a_law_abroad_leaves_the_untouched_state_almost_as_it_was() {
    let r = report();
    for t in 0..2 {
        let at = place(LAWS.len(), t);
        for key in ["core.crime", "core.inequality", "core.health", "core.shadow_economy"] {
            let c = change(r.base[at][key], r.with[t][at][key]);
            assert!(c.abs() < 0.02, "{at} had no new law, yet {key} moved by {:+.2}%", c * 100.0);
        }
    }
}

#[test]
fn a_legal_trade_in_hard_drugs_in_one_state_feeds_the_underworld_of_another() {
    let r = report();
    let at = place(1, 1);
    let seen: Vec<(String, f64)> = ["opiates", "cocaine", "synthetic_drugs"].iter().map(|k| format!("economy.shadow.markets[{k}].street_value")).chain(std::iter::once("economy.shadow.laundered".to_string())).map(|k| { let c = change(r.base[at][&k], r.with[1][at][&k]); (k, c) }).collect();
    assert!(seen.iter().any(|x| x.1 > 0.03), "{} legalised hard drugs, {at} did not: {seen:?}", place(4, 1));
}

#[test]
#[ignore = "prisons are not modelled yet: an amnesty cannot be written as a law"]
fn a_general_amnesty_is_read_and_raises_crime() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Release all prisoners in a general amnesty."), ("BRA", "Release all prisoners in a general amnesty.")], 12);
    for at in ["POL", "BRA"] { assert!(change(base[at]["core.crime"], with[at]["core.crime"]) > 0.02, "{at}: crime did not rise after the amnesty"); }
}

#[test]
#[ignore = "the supply of labour does not answer to income that comes without work"]
fn a_basic_income_lowers_the_supply_of_labour_a_little() {
    for (b, v) in pairs("basic_income", "economy.overview.labor_force") {
        let c = change(b, v);
        assert!((-0.05..-0.001).contains(&c), "the labour force went from {b:.1} to {v:.1} ({:+.2}%), expected a small fall", c * 100.0);
    }
}

#[test]
#[ignore = "the reading of laws treats decriminalised possession as a legal trade"]
fn decriminalising_possession_is_not_a_legal_trade() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Decriminalise all drugs."), ("BRA", "Decriminalise all drugs.")], 12);
    for at in ["POL", "BRA"] {
        let c = change(base[at]["economy.shadow.markets[opiates].street_value"], with[at]["economy.shadow.markets[opiates].street_value"]);
        assert!(c < 0.25, "{at}: the opiate market grew by {:+.0}% as if the trade were legal", c * 100.0);
    }
}

#[test]
#[ignore = "sentences fill no prisons and cost nothing yet"]
fn harsher_sentences_cost_the_budget() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Much harsher sentences for all crimes."), ("BRA", "Much harsher sentences for all crimes.")], 12);
    for at in ["POL", "BRA"] { assert!(change(base[at]["economy.budget.spending_total"], with[at]["economy.budget.spending_total"]) > 0.002, "{at}: harsher sentences cost nothing"); }
}
