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

fn played(mut e: Engine, d: Arc<GameData>, laws: &[(&str, &str)], months: i32) -> Worlds {
    for _ in 0..3 { e.step_month(&[]); }
    for (iso, text) in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    }
    for _ in 0..months { e.step_month(&[]); }
    STATES.iter().map(|k| (k.to_string(), figures(&e, d.find_country(k).unwrap()))).collect()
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
fn retirement_at_55_fills_the_pension_rolls_and_empties_the_exchange() {
    moves("retire_early", "economy.budget.spending[pensions].month", 0.1);
    moves("retire_early", "economy.finance.stocks.index", -0.05);
    moves("retire_early", "core.debt_to_gdp", 0.01);
}

const RETIRED: [&str; 2] = ["POL", "BRA"];

fn balances(seed: u64, on: bool) -> [f64; 2] {
    let d = data();
    let at = RETIRED.map(|k| d.find_country(k).unwrap());
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if on { for c in at { ni_server::programme::enact(&mut e, c, MORE[0].1).unwrap(); } }
    let mut kept = None;
    for n in 0..MONTHS {
        month_under_the_same_laws(&mut e, &at, &mut kept);
        if n == 0 && on { for laws in kept.iter_mut().flatten() { laws[d.policy("retirement_age").i()] = 55.0; } }
    }
    at.map(|c| figures(&e, c)["core.balance_to_gdp"])
}

#[test]
fn retirement_at_55_empties_the_budget_while_the_government_mends_nothing() {
    let games = std::thread::scope(|s| [4, 5].map(|seed| (seed, [false, true].map(|on| s.spawn(move || balances(seed, on))))).map(|(seed, runs)| (seed, runs.map(|r| r.join().unwrap()))));
    for (seed, [base, with]) in &games { for (k, at) in RETIRED.iter().enumerate() { println!("retirement at 55 alone in {at}, game {seed}: balance {:.4} -> {:.4}", base[k], with[k]); } }
    for (seed, [base, with]) in games { for (k, at) in RETIRED.iter().enumerate() { assert!(with[k] - base[k] <= -0.003, "{at}, game {seed}: balance went from {:.4} to {:.4}", base[k], with[k]); } }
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

#[derive(serde::Deserialize)]
struct Hours { worth: f64, pace: f64 }

struct Work { output: [f64; 2], months: Vec<[[f64; 3]; 2]> }

const SHORT: [&str; 2] = ["JPN", "USA"];

fn month_under_the_same_laws<const N: usize>(e: &mut Engine, at: &[CountryId; N], kept: &mut Option<[Vec<f64>; N]>) {
    e.step(&[]);
    for (c, laws) in at.iter().zip(kept.iter().flatten()) { let c = e.world.country_mut(*c); c.policies.clone_from(laws); c.institutions.phases.clear(); }
    e.step_month(&[]);
    kept.get_or_insert_with(|| at.map(|c| e.world.country(c).policies.clone()));
}

fn work(seed: u64, on: bool) -> Work {
    let d = data();
    let at = SHORT.map(|k| d.find_country(k).unwrap());
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if on { for c in at { ni_server::programme::enact(&mut e, c, MORE[4].1).unwrap(); } }
    let mut kept = None;
    let months = (0..MONTHS).map(|_| {
        month_under_the_same_laws(&mut e, &at, &mut kept);
        at.map(|c| {
            let c = e.world.country(c);
            let (jobs, made) = c.econ.plants.iter().fold((0.0, 0.0), |s, p| (s.0 + p.workers, s.1 + p.workers * p.tfp));
            [c.policies[d.policy("working_week").i()], made / jobs, jobs]
        })
    }).collect();
    Work { output: at.map(|c| e.world.country(c).econ.m.gdp_real), months }
}

#[test]
fn a_shorter_week_at_the_same_pay_costs_the_output_that_hours_and_jobs_give() {
    let hours: Hours = serde_json::from_value(data().extra("economy/labour.json").unwrap()["hours"].clone()).unwrap();
    let mut games = vec![];
    for seed in [1, 2, 3, 4] {
        let [base, with] = std::thread::scope(|s| [false, true].map(|on| s.spawn(move || work(seed, on))).map(|r| r.join().unwrap()));
        for (k, at) in SHORT.iter().enumerate() {
            let shift = |n: usize, what: usize| change(base.months[n][k][what], with.months[n][k][what]);
            let mut due = 1.0;
            for n in 0..base.months.len() { due += ((with.months[n][k][0] / base.months[n][k][0]).powf(hours.worth) - due) * hours.pace; }
            let last = base.months.len() - 1;
            let year: Vec<usize> = (last - 11..=last).collect();
            let fall = -year.iter().map(|n| shift(*n, 1) + shift(*n, 2)).sum::<f64>() / year.len() as f64;
            let made = -change(base.output[k], with.output[k]);
            println!("a shorter week alone in {at}, game {seed}: {:.0} hours at the end, output per worker -{:.2}% where the rule gives -{:.2}%, jobs {:+.2}%, output of the year -{:.2}% where both give -{:.2}%",
                with.months[last][k][0], -100.0 * shift(last, 1), 100.0 * (1.0 - due), 100.0 * shift(last, 2), 100.0 * made, 100.0 * fall);
            games.push((seed, *at, -shift(last, 1), 1.0 - due, made, fall));
        }
    }
    for (seed, at, less, due, made, fall) in games {
        assert!((less / due - 1.0).abs() < 0.1, "{at}, game {seed}: output per worker fell by {less:.4}, the rule gives {due:.4}");
        assert!(made > 0.0 && (0.5..=1.5).contains(&(made / fall)), "{at}, game {seed}: output fell by {made:.4}, hours and jobs give {fall:.4}");
    }
}

const FREED: [(&str, &str); 4] = [("POL", "Release all prisoners in a general amnesty."), ("BRA", "Release all prisoners in a general amnesty."), ("TUR", "Release everyone serving under one year."), ("JPN", "Declare a new national holiday.")];

fn freed(seed: u64, on: bool) -> Vec<[(Prisons, f64); 4]> {
    let d = data();
    let at = FREED.map(|x| d.find_country(x.0).unwrap());
    let look = |e: &Engine| at.map(|c| { let c = e.world.country(c); (c.society.prisons.clone(), c.society.crime) });
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    let mut months = vec![look(&e)];
    if on { for (c, x) in at.iter().zip(FREED) { ni_server::programme::enact(&mut e, *c, x.1).unwrap(); } }
    let mut kept = None;
    for _ in 0..12 { month_under_the_same_laws(&mut e, &at, &mut kept); months.push(look(&e)); }
    months
}

#[test]
fn a_general_amnesty_is_read_and_raises_crime() {
    let d = data();
    let r = prison_rules(&d);
    let mut wrong = vec![];
    for seed in [16, 17, 18] {
        let (base, with) = std::thread::scope(|s| { let (a, b) = (s.spawn(|| freed(seed, false)), s.spawn(|| freed(seed, true))); (a.join().unwrap(), b.join().unwrap()) });
        let crime = [0, 1, 2, 3].map(|i| change(base[12][i].1, with[12][i].1));
        let noise = crime[3].abs().max(0.002);
        for (i, (at, _)) in FREED.iter().enumerate() {
            let fewer = -change(base[12][i].0.total(), with[12][i].0.total());
            print!("game {seed}, {at}: crime {:+.1}%, inmates {:+.1}%", 100.0 * crime[i], -100.0 * fewer);
            if i < 2 {
                let (usual, empty) = (&base[0][i].0, &with[1][i].0);
                let cases: Vec<f64> = (2..13).map(|m| with[m][i].0.judged / base[m][i].0.judged).collect();
                let path = stock(r, usual, empty, &vec![usual.at("harsh"); 11], &cases, &vec![0.0; 11]);
                let due = 1.0 - path[10] / base[12][i].0.total();
                print!(" where the cases closed, the terms and the returns give {:+.1}%; {:.1} of {:.1} inside after the amnesty, {:.1} brought in that month", -100.0 * due, empty.total(), usual.total(), empty.entered);
                if empty.total() > 1.001 * empty.entered { wrong.push(format!("game {seed}, {at}: {:.1} inside after the amnesty", empty.total())); }
                if (fewer - due).abs() > due / 3.0 { wrong.push(format!("game {seed}, {at}: {fewer:.3} fewer inmates, expected {due:.3}")); }
                if crime[i] <= 0.05 || crime[i] <= 3.0 * noise { wrong.push(format!("game {seed}, {at}: crime did not rise after the amnesty")); }
            }
            println!();
        }
        if crime[2] >= 0.5 * crime[0] { wrong.push(format!("game {seed}: releasing short sentences is milder")); }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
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

struct Cells { prisons: Prisons, harsh: f64, gdp: f64, paid: f64 }

const JAILED: [&str; 3] = ["POL", "BRA", "DEU"];

fn cells(seed: u64, law: &str) -> Vec<Vec<Cells>> {
    let d = data();
    let at = JAILED.map(|k| d.find_country(k).unwrap());
    let look = |e: &Engine| at.iter().map(|c| {
        let c = e.world.country(*c);
        Cells { prisons: c.society.prisons.clone(), harsh: c.policies[d.policy("sentencing").i()], gdp: c.econ.m.gdp, paid: c.econ.x.budget.spending.iter().find(|i| i.key == "prisons").map_or(0.0, |i| i.month) }
    }).collect::<Vec<_>>();
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    let mut months = vec![look(&e)];
    if !law.is_empty() { for c in at { ni_server::programme::enact(&mut e, c, law).unwrap(); } }
    for _ in 0..12 { e.step_month(&[]); months.push(look(&e)); }
    months
}

fn pardoned(run: &[&Cells]) -> Vec<f64> { run.windows(2).map(|w| if w[1].prisons.amnesty != w[0].prisons.amnesty { w[1].prisons.freed } else { 0.0 }).collect() }

fn stock(r: &PrisonRules, start: &Prisons, from: &Prisons, harsh: &[f64], cases: &[f64], freed: &[f64]) -> Vec<f64> {
    let mut x = from.clone();
    let caught: [f64; 4] = std::array::from_fn(|k| start.returning(r, k) * start.out[k]);
    harsh.iter().zip(cases).zip(freed).map(|((h, brought), pardoned)| {
        let more = h - start.at("harsh");
        for k in 0..4 {
            let back = x.returning(r, k) * x.out[k];
            let judged = x.wait[k] / start.stay;
            let [brief, long] = x.leaving(r, k);
            x.wait[k] += (start.wait[k] / start.stay - caught[k]) * brought + start.first[k] * ((r.oftener * more).exp() - 1.0) + back - judged;
            x.term[k] += (start.term0[k] * (r.longer * more).exp() - x.term[k]) * judged / (x.held[k] + judged);
            x.held[k] += judged - brief - long;
            x.long[k] += judged * r.long_entries() - long;
            x.out[k] += brief + long - back - x.out[k] / r.watched;
        }
        let short: f64 = (0..4).map(|k| x.held[k] - x.long[k]).sum();
        for k in 0..4 { x.held[k] -= pardoned * (x.held[k] - x.long[k]) / short; }
        (0..4).map(|k| x.cause(k)).sum()
    }).collect()
}

#[test]
fn harsher_sentences_cost_the_budget() {
    let d = data();
    let r = prison_rules(&d);
    let mut effects = [vec![], vec![]];
    let mut wrong = vec![];
    for seed in [13, 14, 15] {
        let [base, calm, with] = std::thread::scope(|s| ["", "Increase lobbying transparency.", "Much harsher sentences for all crimes."].map(|law| s.spawn(move || cells(seed, law))).map(|x| x.join().unwrap()));
        for (k, at) in JAILED.iter().enumerate() {
            let [base, calm, with] = [&base, &calm, &with].map(|run| run.iter().map(|m| &m[k]).collect::<Vec<_>>());
            let start = &calm[0].prisons;
            let path = |run: &[&Cells], pardons: bool| stock(r, start, start, &run[..run.len() - 1].iter().map(|m| m.harsh).collect::<Vec<_>>(), &vec![1.0; run.len() - 1], &if pardons { pardoned(run) } else { vec![0.0; run.len() - 1] });
            let rise = |pardons: bool| path(&with, pardons).iter().zip(path(&calm, pardons)).map(|(a, b)| a / b - 1.0).collect::<Vec<_>>();
            let (due, law) = (rise(true), rise(false));
            let last = due.len() - 1;
            let held = |run: &[&Cells]| run[last + 1].prisons.total();
            let (more, noise) = (change(held(&calm), held(&with)), change(held(&base), held(&calm)));

            let year = |run: &[&Cells]| run[1..].iter().map(|m| m.paid).sum::<f64>();
            let bill = |run: &[&Cells]| run.windows(2).enumerate().map(|(n, w)| {
                let was = &run[n.saturating_sub(1)].prisons;
                let now = &w[0].prisons;
                (now.cost(r) / 12.0 + (now.room - was.room).max(0.0) * r.place_price * now.price * 1e-5) * w[1].gdp
            }).sum::<f64>();
            let keep = |rise: &[f64]| calm[1..].iter().zip(std::iter::once(&0.0).chain(rise)).map(|(m, x)| m.prisons.total() * x * r.keep * 1e-5 / 12.0 * m.gdp).sum::<f64>();
            let whole = year(&calm);
            let (paid, owed) = ((year(&with) - whole) / whole, (bill(&with) - bill(&calm)) / whole);
            let (own, spared) = (keep(&law) / whole, (keep(&due) - keep(&law)) / whole);
            let still = (whole - year(&base)) / year(&base);

            println!("game {seed}, {at}: inmates {:+.2}% where the law and pardons give {:+.2}% and the law alone {:+.2}%, placebo {:+.2}%; bill of the year {:+.2}% where inmates, staff and places give {:+.2}% and the law's inmates alone {:+.2}%, placebo {:+.2}%; pardoned {:.1} with the law and {:.1} without",
                100.0 * more, 100.0 * due[last], 100.0 * law[last], 100.0 * noise, 100.0 * paid, 100.0 * owed, 100.0 * own, 100.0 * still, pardoned(&with).iter().sum::<f64>(), pardoned(&calm).iter().sum::<f64>());
            if (more - due[last]).abs() > law[last] / 3.0 { wrong.push(format!("game {seed}, {at}: inmates {more:+.4}, expected {:+.4}", due[last])); }
            if (paid - owed).abs() > own / 3.0 { wrong.push(format!("game {seed}, {at}: bill {paid:+.4}, expected {owed:+.4}")); }
            effects[0].push((more - due[last] + law[last], noise));
            effects[1].push((paid - spared, still));
        }
    }
    for (name, list) in ["inmates", "the bill"].iter().zip(&effects) {
        let n = list.len() as f64;
        let mean = list.iter().map(|x| x.0).sum::<f64>() / n;
        let error = (list.iter().map(|x| (x.0 - mean).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
        let noise = list.iter().map(|x| x.1.abs()).sum::<f64>() / n;
        println!("mean of {name} without the part of pardons: {:+.2}%, standard error {:.2}, size of the placebo {:.2}", 100.0 * mean, 100.0 * error, 100.0 * noise);
        if !(list.iter().all(|x| x.0 > 0.0) && mean > 3.0 * error && mean > 3.0 * noise) { wrong.push(format!("{name} does not clear the bar")); }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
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

const FRESH: [u64; 3] = [141, 142, 143];

fn begun(seed: u64, months: usize) -> Engine { let mut e = ni_server::new_engine(data(), seed, "en"); for _ in 0..months { e.step_month(&[]); } e }

#[test]
fn allies_who_pay_by_treaty_rest_a_state_at_war() {
    let d = data();
    let (ua, spend, home) = (d.find_country("UKR").unwrap(), d.policy("spend_military").i(), ni_military::book::book(&d));
    let run = |seed: u64, uncounted: &[f64]| {
        let mut e = begun(seed, 1);
        let at = e.world.wars.iter().position(|x| x.until.is_none() && x.defenders.first() == Some(&ua)).unwrap();
        let (mut due, mut sums) = (0.0, vec![]);
        for m in 0..6 {
            e.world.country_mut(ua).forces.aided -= uncounted.get(m).copied().unwrap_or(0.0);
            e.step_month(&[]);
            let c = e.world.country(ua);
            let got: f64 = c.econ.x.month_budget.iter().filter(|x| x.0 == "support_received").map(|x| x.1).sum();
            let heat = ni_military::front::scale(&e.world, home, at).heat;
            due += home.home.wear.cost * heat * (got / ni_military::front::bill(c, spend)).min(home.home.rest) * home.home.wear.home;
            sums.push(got);
        }
        (e.world.wars[at].exhaustion[1], due, sums)
    };
    let gaps = std::thread::scope(|s| FRESH.map(|seed| s.spawn({ let run = &run; move || {
        let counted = run(seed, &[]);
        let plain = run(seed, &counted.2);
        println!("game {seed}: weariness of Ukraine after six months {:.4} with the money of treaties counted and {:.4} without; the rule gives {:.4} between them", counted.0, plain.0, counted.1);
        (plain.0 - counted.0, counted.1)
    } })).map(|x| x.join().unwrap()));
    let [gap, due] = [gaps.iter().map(|x| x.0).sum::<f64>(), gaps.iter().map(|x| x.1).sum::<f64>()];
    assert!(due > 0.0 && gaps.iter().all(|x| x.0 > 0.0) && (gap / due - 1.0).abs() < 1.0 / 3.0, "{gap:.5} where the rule gives {due:.5}");
}

#[test]
fn an_attack_on_the_offices_of_a_state_stops_their_work() {
    let d = data();
    let (de, offices) = (d.find_country("DEU").unwrap(), d.industry("public_ind").i());
    let part = ni_people::hold::rules(&d).wired["public_ind"];
    for seed in FRESH {
        let run = |days: f64| {
            let mut e = begun(seed, 2);
            ni_people::hold::outage(&mut e.world, &d, de, "government", days);
            e.step_month(&[]);
            e.world.country(de).econ.x.output[offices]
        };
        let (calm, week, month) = (run(0.0), run(7.0), run(28.0));
        let lost = [week, month].map(|x| 1.0 - x / calm);
        println!("game {seed}: work of the offices lost in the month of an attack: {:.4} after a week of outage, {:.4} after four; the days give {:.4} and {:.4}", lost[0], lost[1], part * 7.0 * 12.0 / 365.25, part * 28.0 * 12.0 / 365.25);
        assert!(lost[0] > 0.0 && lost[1] > 3.0 * lost[0]);
    }
}

#[test]
fn a_state_whose_owners_lose_a_firm_for_nothing_turns_away() {
    let d = data();
    let k = ni_nations::reprisal::rules(&d);
    for seed in FRESH {
        let e = begun(seed, 2);
        let w = &e.world;
        let income = |f: &Firm, o: &(EntityRef, f64)| f.profit_y * o.1 / w.country(f.id.country()).econ.m.fx;
        let (firm, home, pain) = w.countries.iter().flat_map(|c| &c.firms).filter(|f| !f.bankrupt && f.profit_y > 0.0).flat_map(|f| f.owners.iter().filter_map(move |o| match o.0 { EntityRef::Firm(x) if x.country() != f.id.country() => Some((f.id, x.country(), income(f, o) / ni_nations::barter::gdp(w, x.country()))), _ => None }))
            .filter(|x| w.diplomacy.score(x.0.country(), x.1) > 0.0).max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let host = firm.country();
        let save = e.save().unwrap();
        let after = |compensation: Option<f64>| {
            let mut e = Engine::load(d.clone(), ni_server::systems(), Box::new(Idle), &save).unwrap();
            if let Some(x) = compensation {
                let cause = e.world.cause(Some(host), "cause.law", Default::default(), false);
                e.world.country_mut(host).pending_ops.push((ni_core::laws::LawOp::Nationalize { firm, compensation: x }, cause));
            }
            e.step_month(&[]);
            (e.world.diplomacy.score(host, home), e.world.events.iter().any(|x| x.key == "firms_taken" && x.countries == [home, host]))
        };
        let (still, paid, robbed) = (after(None), after(Some(1.0)), after(Some(0.0)));
        let due = (k.relations * pain.sqrt()).min(k.worst);
        println!("game {seed}: {} takes a firm of {} worth {:.3}% of its output a year: relations {:.1} without it, {:.1} at full price, {:.1} for nothing; the rule takes {due:.1}", d.countries[host.i()].iso3, d.countries[home.i()].iso3, 100.0 * pain, still.0, paid.0, robbed.0);
        assert!(robbed.1 && !paid.1 && (paid.0 - robbed.0 - due).abs() < 0.2 * due);
    }
}
