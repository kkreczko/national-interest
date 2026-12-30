use ni_core::prelude::*;
use ni_server::probe::{change, figures, Figures};
use std::{collections::BTreeMap, sync::{Arc, OnceLock}};

const MONTHS: i32 = 24;
const STATES: [&str; 6] = ["POL", "USA", "DEU", "BRA", "JPN", "TUR"];
const LAWS: [(&str, &str); 5] = [
    ("basic_income", "Pay every adult a basic income of a quarter of the average wage."),
    ("cannabis", "Legalise cannabis."),
    ("prohibition", "Ban alcohol."),
    ("police", "Double spending on the police and the courts."),
    ("hard_drugs", "Legalise opiates, cocaine and synthetic drugs."),
];
const MORE: [(&str, &str); 5] = [
    ("retire_early", "Lower the retirement age to 55."),
    ("child_benefit", "Triple the child benefit."),
    ("rent_freeze", "Freeze rents."),
    ("private_health", "Privatise health care."),
    ("short_week", "A working week of 32 hours."),
];
const SETS: [&[(&str, &str)]; 2] = [&LAWS, &MORE];

type Worlds = BTreeMap<String, Figures>;

fn data() -> Arc<GameData> { Arc::new(GameData::load(&GameData::locate()).unwrap()) }

fn world(laws: &[(&str, &str)], months: i32) -> Worlds { game(1, laws, months) }

fn game(seed: u64, laws: &[(&str, &str)], months: i32) -> Worlds { let d = data(); played(ni_server::new_engine(d.clone(), seed, "en"), d, laws, months) }

fn played(e: Engine, d: Arc<GameData>, laws: &[(&str, &str)], months: i32) -> Worlds { course(e, d, laws, &[months]).remove(0) }

fn course(mut e: Engine, d: Arc<GameData>, laws: &[(&str, &str)], stops: &[i32]) -> Vec<Worlds> {
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, text) in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); assert!(p["done"].as_array().unwrap().iter().all(|x| x["error"].is_null()), "{iso} did not enact: {text}: {p}"); }
    }
    let mut month = 0;
    stops.iter().map(|stop| {
        while month < *stop { e.step_month(&[]); month += 1; }
        STATES.iter().map(|k| (k.to_string(), figures(&e, d.find_country(k).unwrap()))).collect()
    }).collect()
}

fn place(law: usize, turn: usize) -> &'static str { STATES[(law + turn * 3) % STATES.len()] }

struct Report { base: Worlds, with: [[Worlds; 2]; 2] }

fn find(law: &str) -> (usize, usize) { SETS.iter().enumerate().find_map(|(s, l)| l.iter().position(|x| x.0 == law).map(|i| (s, i))).unwrap() }

fn turn(seed: u64, set: usize, turn: usize) -> Worlds { game(seed, &SETS[set].iter().enumerate().map(|(i, x)| (place(i, turn), x.1)).collect::<Vec<_>>(), MONTHS) }

fn report() -> &'static Report {
    static R: OnceLock<Report> = OnceLock::new();
    R.get_or_init(|| {
        std::thread::scope(|p| {
            let (base, with) = (p.spawn(|| world(&[], MONTHS)), [0, 1].map(|s| [0, 1].map(|t| p.spawn(move || turn(1, s, t)))));
            Report { base: base.join().unwrap(), with: with.map(|s| s.map(|t| t.join().unwrap())) }
        })
    })
}

fn pairs(law: &str, key: &str) -> [(f64, f64); 2] {
    let (s, i) = find(law);
    let r = report();
    [0, 1].map(|t| {
        let at = place(i, t);
        let read = |w: &Worlds| *w[at].get(key).unwrap_or_else(|| panic!("{at} has no figure {key}"));
        (read(&r.base), read(&r.with[s][t]))
    })
}

fn moves(law: &str, key: &str, least: f64) {
    for (i, (b, v)) in pairs(law, key).into_iter().enumerate() {
        let c = change(b, v);
        let at = place(find(law).1, i);
        println!("{law} in {at}: {key} {b:.4} -> {v:.4} ({:+.1}%)", c * 100.0);
        assert!(if least > 0.0 { c >= least } else { c <= least }, "{law} in {at}: {key} went from {b:.4} to {v:.4} ({:+.1}%), expected at least {:+.1}%", c * 100.0, least * 100.0);
    }
}

fn moves_on_three_seeds(law: &str, key: &str, least: f64) {
    let (set, i) = find(law);
    let mut runs: Vec<(u64, usize, f64, f64)> = pairs(law, key).into_iter().enumerate().map(|(t, (b, v))| (1, t, b, v)).collect();
    for seed in [2, 3] {
        let (base, with) = std::thread::scope(|p| {
            let (base, with) = (p.spawn(move || game(seed, &[], MONTHS)), [0, 1].map(|t| p.spawn(move || turn(seed, set, t))));
            (base.join().unwrap(), with.map(|w| w.join().unwrap()))
        });
        for (t, w) in with.iter().enumerate() { let at = place(i, t); runs.push((seed, t, base[at][key], w[at][key])); }
    }
    for (seed, t, b, v) in &runs { println!("{law} in {}, seed {seed}: {key} {b:.4} -> {v:.4} ({:+.2}%)", place(i, *t), 100.0 * change(*b, *v)); }
    let mean = runs.iter().map(|(_, _, b, v)| change(*b, *v)).sum::<f64>() / runs.len() as f64;
    println!("{law}: {key} on the mean of {} runs {:+.2}%", runs.len(), 100.0 * mean);
    assert!(if least > 0.0 { mean >= least } else { mean <= least }, "{law}: {key} moved by {:+.2}% on the mean of {} runs, expected at least {:+.1}%", 100.0 * mean, runs.len(), 100.0 * least);
}

fn shifts(law: &str, key: &str, least: f64) {
    for (i, (b, v)) in pairs(law, key).into_iter().enumerate() {
        let at = place(find(law).1, i);
        assert!(if least > 0.0 { v - b >= least } else { v - b <= least }, "{law} in {at}: {key} went from {b:.4} to {v:.4}, expected a shift of at least {least:+.4}");
    }
}

#[test]
fn a_basic_income_reaches_prices_inequality_crime_housing_and_the_budget() {
    shifts("basic_income", "core.balance_to_gdp", -0.02);
    moves("basic_income", "core.inequality", -0.05);
    moves("basic_income", "core.prices", 0.03);
    moves("basic_income", "core.mood", 0.02);
    moves("basic_income", "economy.housing.price", 0.05);
    moves("basic_income", "economy.budget.interest_year", 0.05);
    moves_on_three_seeds("basic_income", "core.crime", -0.03);
}

#[test]
fn legal_cannabis_grows_the_market_pays_excise_and_lowers_crime() {
    moves("cannabis", "economy.shadow.markets[cannabis].street_value", 0.04);
    moves("cannabis", "economy.budget.revenue[excise].share", 0.02);
    moves("cannabis", "core.crime", -0.004);
}

#[test]
fn prohibition_cuts_drinking_and_excise_and_feeds_the_underworld() {
    moves("prohibition", "society.health.body.alcohol", -0.08);
    moves("prohibition", "economy.budget.revenue[excise].month", -0.08);
    moves("prohibition", "economy.shadow.laundered", 0.06);
    moves("prohibition", "core.trust", -0.005);
}

fn spread(v: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = v.len() as f64;
    let (effect, noise) = (v.iter().map(|x| x.0).sum::<f64>() / n, v.iter().map(|x| x.1.abs()).sum::<f64>() / n);
    (effect, (v.iter().map(|x| (x.0 - effect).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt(), noise)
}

#[test]
fn legal_cannabis_pays_excise_and_costs_years_of_life() {
    let (states, floored) = (["USA", "JPN", "BRA"], ["USA", "JPN"]);
    let (excise, life) = ("economy.budget.revenue[excise].share", "society.health.body.life");
    let arm = |seed: u64, text: Option<&'static str>| game(seed, &text.map_or(vec![], |t| states.map(|k| (k, t)).to_vec()), 24);
    let (mut poor, mut paid, mut lost) = (vec![], vec![], vec![]);
    for seed in [4, 5, 6] {
        let [base, calm, with] = std::thread::scope(|p| [None, Some("Increase lobbying transparency."), Some("Legalise cannabis.")].map(|t| p.spawn(move || arm(seed, t))).map(|h| h.join().unwrap()));
        for at in states {
            let tax = (change(calm[at][excise], with[at][excise]), change(base[at][excise], calm[at][excise]));
            let years = (with[at][life] - calm[at][life], calm[at][life] - base[at][life]);
            let line = format!("seed {seed}, {at}: excise as a share of output against the placebo {:+.2}%, placebo against no law {:+.2}%; years of life {:+.4} and {:+.4}", tax.0 * 100.0, tax.1 * 100.0, years.0, years.1);
            println!("{line}");
            if tax.0 <= 0.0 || years.0 >= 0.0 || floored.contains(&at) && (tax.0 < 0.02 || years.0 > -0.0175) { poor.push(line); }
            paid.push(tax);
            lost.push(years);
        }
    }
    for (name, v, unit) in [("excise, %", &paid, 100.0), ("years of life", &lost, 1.0)] {
        let (effect, error, noise) = spread(v);
        let line = format!("mean of three states and three seeds, {name}: {:+.4}, standard error {:.4}, size of the placebo {:.4}", effect * unit, error * unit, noise * unit);
        println!("{line}");
        if effect.abs() < 3.0 * error || effect.abs() < 3.0 * noise { poor.push(line); }
    }
    assert!(poor.is_empty(), "legal cannabis: more excise and fewer years of life in every run, at least +2.0% and 0.0175 years in the United States and Japan, means of three standard errors and three placebos expected:\n{}", poor.join("\n"));
}

#[test]
fn the_hidden_trade_in_alcohol_builds_up_over_years_after_a_ban() {
    let states = ["DEU", "TUR"];
    let key = "core.shadow_economy";
    let arm = |text: Option<&'static str>| { let (d, laws) = (data(), text.map_or(vec![], |t| states.map(|k| (k, t)).to_vec())); course(ni_server::new_engine(d.clone(), 1, "en"), d, &laws, &[24, 48]) };
    let [base, calm, with] = std::thread::scope(|p| [None, Some("Increase lobbying transparency."), Some("Ban alcohol.")].map(|t| p.spawn(move || arm(t))).map(|h| h.join().unwrap()));
    for at in states {
        let [(early, noise), (late, _)] = [0, 1].map(|t| (change(base[t][at][key], with[t][at][key]), change(base[t][at][key], calm[t][at][key])));
        println!("{at}: hidden trade after a ban on alcohol {:+.2}% at 24 months, placebo {:+.2}%, {:+.2}% at 48 months", early * 100.0, noise * 100.0, late * 100.0);
        assert!(early > 0.0 && early >= 3.0 * noise.abs(), "{at}: the shadow economy moved by {:+.2}% in 24 months, placebo {:+.2}%", early * 100.0, noise * 100.0);
        assert!(late >= 0.01, "{at}: the shadow economy moved by {:+.2}% in 48 months, expected at least +1.0%", late * 100.0);
    }
}

#[test]
fn more_police_means_less_crime_and_a_larger_bill() {
    moves("police", "economy.budget.spending[police].month", 0.2);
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
    for s in 0..2 {
        for t in 0..2 {
            let at = place(SETS[s].len(), t);
            for key in ["core.crime", "core.inequality", "core.health", "core.shadow_economy"] {
                let c = change(r.base[at][key], r.with[s][t][at][key]);
                assert!(c.abs() < 0.02, "{at} had no new law, yet {key} moved by {:+.2}%", c * 100.0);
            }
        }
    }
}

#[test]
fn a_legal_trade_in_hard_drugs_in_one_state_feeds_the_underworld_of_another() {
    let r = report();
    let at = place(1, 1);
    let seen: Vec<(String, f64)> = ["opiates", "cocaine", "synthetic_drugs"].iter().map(|k| format!("economy.shadow.markets[{k}].street_value")).chain(std::iter::once("economy.shadow.laundered".to_string())).map(|k| { let c = change(r.base[at][&k], r.with[0][1][at][&k]); (k, c) }).collect();
    assert!(seen.iter().any(|x| x.1 > 0.03), "{} legalised hard drugs, {at} did not: {seen:?}", place(4, 1));
}

#[test]
fn retirement_at_55_fills_the_pension_rolls_and_empties_the_budget_and_the_exchange() {
    moves("retire_early", "economy.budget.spending[pensions].month", 0.1);
    shifts("retire_early", "core.balance_to_gdp", -0.003);
    moves("retire_early", "economy.finance.stocks.index", -0.05);
    moves("retire_early", "core.debt_to_gdp", 0.01);
}

#[test]
fn a_tripled_child_benefit_costs_money_and_brings_a_few_more_births() {
    moves("child_benefit", "economy.budget.spending[children].month", 0.2);
    moves("child_benefit", "society.population.births", 0.01);
}

#[test]
fn a_rent_freeze_lowers_rents_and_makes_a_flat_a_worse_investment() {
    moves("rent_freeze", "economy.housing.rent_index", -0.015);
    moves("rent_freeze", "economy.housing.price_rent", 0.02);
}

#[test]
fn private_health_care_without_a_safety_net_costs_health_mood_and_lives() {
    moves("private_health", "economy.budget.spending[health].month", -0.1);
    moves("private_health", "core.health", -0.01);
    moves("private_health", "core.mood", -0.01);
    moves("private_health", "society.population.deaths", 0.02);
}

#[test]
fn a_shorter_week_at_the_same_pay_costs_output_investment_and_share_prices() {
    moves("short_week", "core.real_gdp", -0.01);
    moves("short_week", "economy.overview.uses[investment].value", -0.02);
    let (key, week) = ("economy.finance.stocks.index", MORE[4].1);
    for seed in [1, 2, 3] {
        let [base, with] = std::thread::scope(|s| [false, true].map(|on| s.spawn(move || game(seed, &["JPN", "USA"].iter().filter(|_| on).map(|k| (*k, week)).collect::<Vec<_>>(), MONTHS))).map(|r| r.join().unwrap()));
        for at in ["JPN", "USA"] {
            let c = change(base[at][key], with[at][key]);
            println!("a shorter week alone in {at}, game {seed}: shares {:+.1}%", c * 100.0);
            assert!(c <= -0.04, "{at}, game {seed}: shares moved {:+.1}% after a shorter week and no other law", c * 100.0);
        }
    }
}

#[test]
fn a_general_amnesty_is_read_and_raises_crime() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Release all prisoners in a general amnesty."), ("BRA", "Release all prisoners in a general amnesty."), ("TUR", "Release everyone serving under one year."), ("JPN", "Increase lobbying transparency.")], 12);
    let crime = |at: &str| change(base[at]["core.crime"], with[at]["core.crime"]);
    let held = |at: &str| change(base[at]["society.prisons.inmates"], with[at]["society.prisons.inmates"]);
    for at in ["POL", "BRA", "TUR", "JPN"] { println!("{at}: crime {:+.1}%, inmates {:+.1}%, prisons in the budget {:+.1}%", 100.0 * crime(at), 100.0 * held(at), 100.0 * change(base[at]["economy.budget.spending[prisons].month"], with[at]["economy.budget.spending[prisons].month"])); }
    let noise = crime("JPN").abs().max(0.002);
    for at in ["POL", "BRA"] { assert!(crime(at) > 0.05 && crime(at) > 3.0 * noise && held(at) < -0.2, "{at}: crime did not rise after the amnesty"); }
    assert!(crime("TUR") < 0.5 * crime("POL"), "releasing short sentences is milder");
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
fn decriminalising_possession_is_not_a_legal_trade() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Decriminalise all drugs."), ("BRA", "Decriminalise all drugs.")], 12);
    for at in ["POL", "BRA"] {
        let c = change(base[at]["economy.shadow.markets[opiates].street_value"], with[at]["economy.shadow.markets[opiates].street_value"]);
        assert!(c < 0.25, "{at}: the opiate market grew by {:+.0}% as if the trade were legal", c * 100.0);
    }
}

#[test]
fn laws_on_prisons_and_courts_reach_whom_they_name() {
    let cases: [(&str, i32, &[(&str, f64)]); 4] = [
        ("Release all prisoners convicted of drug offences.", 1, &[("society.prisons.causes[drugs].inmates", -1.0), ("core.crime", 1.0)]),
        ("Release all prisoners convicted of theft.", 1, &[("society.prisons.causes[property].inmates", -1.0), ("core.crime", 1.0)]),
        ("Halve spending on the police and the courts.", 12, &[("society.prisons.courts.backlog", 1.0), ("society.prisons.courts.remand_months", 1.0)]),
        ("Decriminalise all drugs.", 12, &[("society.prisons.causes[drugs].inmates", -1.0)]),
    ];
    let states = ["POL", "BRA", "DEU"];
    let everywhere = |text: &'static str| states.map(|k| (k, text));
    for seed in [1, 2] {
        let still = BTreeMap::from([1, 12].map(|m| (m, (game(seed, &[], m), game(seed, &everywhere("Increase lobbying transparency."), m)))));
        for (text, months, moves) in cases {
            let (base, calm) = &still[&months];
            let with = game(seed, &everywhere(text), months);
            for at in states {
                for (key, sign) in moves {
                    let (effect, noise) = (change(base[at][*key], with[at][*key]), change(base[at][*key], calm[at][*key]));
                    println!("seed {seed}, {at}, {text} {key}: {:+.2}%, placebo {:+.2}%", 100.0 * effect, 100.0 * noise);
                    assert!(effect * sign > 0.003 && effect.abs() > 3.0 * noise.abs(), "{at}: {text} does not move {key}");
                }
            }
        }
    }
}

#[test]
fn harsher_sentences_cost_the_budget() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Much harsher sentences for all crimes."), ("BRA", "Much harsher sentences for all crimes.")], 12);
    for at in ["POL", "BRA"] {
        let c = |k: &str| change(base[at][k], with[at][k]);
        let (held, cost) = (c("society.prisons.inmates"), c("economy.budget.spending[prisons].month"));
        println!("{at}: inmates {:+.1}%, prisons in the budget {:+.1}%", 100.0 * held, 100.0 * cost);
        assert!(held > 0.05 && cost > 0.02, "{at}: harsher sentences cost nothing");
    }
}

#[test]
fn a_wealth_tax_brings_revenue_and_spares_the_middle_class() {
    let base = world(&[], 12);
    let with = world(&[("POL", "A wealth tax of 3% a year."), ("BRA", "A wealth tax of 3% a year.")], 12);
    for at in ["POL", "BRA"] {
        assert!(with[at]["core.balance_to_gdp"] - base[at]["core.balance_to_gdp"] > 0.002, "{at}: the wealth tax did not improve the budget");
        assert!(change(base[at]["society.overview.groups[middle_class].income"], with[at]["society.overview.groups[middle_class].income"]) > -0.02, "{at}: the middle class paid the wealth tax");
        assert!(change(base[at]["core.inequality"], with[at]["core.inequality"]) < 0.0, "{at}: inequality rose under a wealth tax");
    }
}

#[test]
#[ignore = "the lowest wages, the jobs of the low-paid and inequality do not answer to the minimum wage"]
fn abolishing_the_minimum_wage_widens_inequality() {
    let base = world(&[], 12);
    let with = world(&[("POL", "Abolish the minimum wage."), ("BRA", "Abolish the minimum wage.")], 12);
    for at in ["POL", "BRA"] { assert!(change(base[at]["core.inequality"], with[at]["core.inequality"]) > 0.003, "{at}: inequality did not rise without a minimum wage"); }
}

#[test]
fn open_borders_are_read_and_bring_immigrants() {
    let both = |law: &'static str| world(&[("POL", law), ("USA", law)], 12);
    let (closed, placebo, open) = std::thread::scope(|p| {
        let (a, b, c) = (p.spawn(|| world(&[], 12)), p.spawn(|| both("Ban smoking in restaurants.")), p.spawn(|| both("Open the borders to all immigrants.")));
        (a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
    });
    for at in ["POL", "USA"] {
        let [came, net] = ["society.population.came", "society.population.migration"].map(|k| [&closed, &placebo, &open].map(|w| *w[at].get(k).unwrap_or_else(|| panic!("{at} has no figure {k}"))));
        println!("{at}: arrivals {came:?}, net {net:?} in the closed world, under a placebo and with open borders");
        assert!(came[0] > 0.0 && came[2] >= 1.3 * came[0], "{at}: open borders brought nobody: {} against {}", came[2], came[0]);
        let (rise, noise) = (net[2] - net[0], (net[1] - net[0]).abs());
        assert!(rise > 0.0 && rise >= 3.0 * noise, "{at}: net migration rose by {rise}, by {noise} under a placebo");
    }
}

#[test]
fn each_substance_stands_under_a_law_of_its_own() {
    let cannabis = "economy.shadow.markets[cannabis].street_share";
    let opiates = "economy.shadow.markets[opiates].street_share";
    let inmates = "society.prisons.causes[drugs].inmates";
    let cases: [(&str, &[(&str, f64)], &[&str]); 5] = [
        ("Decriminalise cannabis.", &[(inmates, -1.0)], &[cannabis, opiates]),
        ("Allow medical cannabis.", &[(cannabis, -1.0), (inmates, -1.0)], &[opiates]),
        ("Legalise cannabis.", &[(cannabis, -1.0), (inmates, -1.0), ("economy.shadow.organized", -1.0)], &[opiates]),
        ("Ban alcohol.", &[("society.health.body.alcohol", -1.0), ("economy.shadow.organized", 1.0), (inmates, 1.0), ("core.crime", 1.0)], &[cannabis, opiates]),
        ("Ban cigarettes.", &[("society.health.body.smoke", -1.0), ("economy.shadow.organized", 1.0), (inmates, 1.0)], &[cannabis, opiates]),
    ];
    let states = ["USA", "BRA", "JPN"];
    let everywhere = |text: &'static str| states.map(|k| (k, text));
    let mut poor = vec![];
    let mut seen: BTreeMap<(&str, &str), Vec<(f64, f64)>> = BTreeMap::new();
    for seed in [4, 5, 6] {
        let (base, calm) = (game(seed, &[], 24), game(seed, &everywhere("Increase lobbying transparency."), 24));
        for (text, moves, still) in cases {
            let with = game(seed, &everywhere(text), 24);
            for at in states {
                for (key, _) in moves {
                    let (effect, noise) = (change(calm[at][*key], with[at][*key]), change(base[at][*key], calm[at][*key]));
                    println!("seed {seed}, {at}, {text} {key}: against the placebo {:+.2}%, placebo against no law {:+.2}%", 100.0 * effect, 100.0 * noise);
                    seen.entry((text, key)).or_default().push((effect, noise));
                }
                for key in still { let (a, b) = (base[at][*key], with[at][*key]); if (a - b).abs() >= 1e-3 { poor.push(format!("seed {seed}, {at}: {text} moves {key} from {a} to {b}")); } }
            }
        }
    }
    for (text, moves, _) in cases {
        for (key, sign) in moves {
            let v = &seen[&(text, *key)];
            let (effect, error, noise) = spread(v);
            let line = format!("mean of three states and three seeds, {text} {key}: {:+.2}%, standard error {:.2}%, size of the placebo {:.2}%", 100.0 * effect, 100.0 * error, 100.0 * noise);
            println!("{line}");
            if v.iter().any(|x| x.0 * sign <= 0.0) || effect * sign <= 0.003 || effect.abs() < 3.0 * error || effect.abs() < 3.0 * noise { poor.push(line); }
        }
    }
    assert!(poor.is_empty(), "these do not move as they should:\n{}", poor.join("\n"));
}
