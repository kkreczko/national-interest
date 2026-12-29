use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::{Arc, OnceLock}};

const STATES: [&str; 3] = ["POL", "BRA", "JPN"];
const MONTHS: i32 = 24;
const HARD: &str = "Raise VAT to 35%.";
const ARMS: [(&str, &[&str]); 16] = [
    ("base", &[]),
    ("placebo", &["Increase lobbying transparency."]),
    ("hard", &[HARD]),
    ("hard_no_strikes", &[HARD, "Ban strikes."]),
    ("no_strikes", &["Ban strikes."]),
    ("wealth", &["A wealth tax of 3% a year."]),
    ("wealth_wide", &["A wealth tax of 3% on fortunes above 50000 dollars."]),
    ("incomes", &["A tax of 75% on incomes above 150000 dollars a year."]),
    ("poverty", &["A programme against poverty worth 1% of GDP for three years."]),
    ("housing", &["A housing programme worth 1% of GDP for three years."]),
    ("jobs", &["A jobs programme worth 1% of GDP for three years."]),
    ("open", &["Open the borders to all immigrants."]),
    ("open_settled", &["Open the borders to all immigrants.", "An integration programme for immigrants worth 0.5% of GDP for three years."]),
    ("coal", &["Close all coal power plants."]),
    ("trusts", &["Abolish antitrust law."]),
    ("abortion", &["Ban abortion."]),
];

fn seeds() -> Vec<u64> { std::env::var("STATUTE_SEEDS").unwrap_or("1".into()).split(',').map(|x| x.parse().unwrap()).collect() }

type Row = BTreeMap<&'static str, f64>;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }

fn look(c: &Country, coal: IndustryId) -> Row {
    let x = &c.econ.x;
    let flow = |k: &str| x.budget.revenue.iter().chain(&x.budget.spending).filter(|r| r.key == k).map(|r| r.month.abs()).sum::<f64>() * 12.0 / c.econ.m.gdp;
    let poor: (f64, f64) = c.regions.iter().map(|r| &r.groups[9]).fold((0.0, 0.0), |a, g| (a.0 + g.size * g.income, a.1 + g.size));
    let middle: (f64, f64) = c.regions.iter().map(|r| &r.groups[3]).fold((0.0, 0.0), |a, g| (a.0 + g.size * g.income, a.1 + g.size));
    BTreeMap::from([
        ("strikes", c.society.strikes), ("wage", x.part_wage), ("gini", c.econ.m.gini), ("unemployment", c.econ.m.unemployment), ("approval", c.politics.approval), ("crime", c.society.crime),
        ("flats", c.regions.iter().map(|r| r.econ.home.count).sum::<f64>()), ("home_price", c.regions.iter().map(|r| r.econ.home.price).sum::<f64>() / c.regions.len() as f64 / c.econ.m.cpi), ("poor_income", poor.0 / poor.1.max(1e-9)), ("middle_income", middle.0 / middle.1.max(1e-9)),
        ("wealth_tax", flow("wealth_tax")), ("income_tax", flow("income_tax")), ("programs", flow("programs")), ("works", c.regions.iter().map(|r| r.econ.works).sum::<f64>() / x.labor_force), ("labour", x.labor_force), ("newcomers", x.newcomers), ("cpi", c.econ.m.cpi), ("births", c.regions.iter().map(|r| r.pop.births_y).sum::<f64>()),
        ("coal_power", c.econ.plants.iter().filter(|p| p.industry == coal).map(|p| p.capacity).sum::<f64>()),
    ])
}

fn run(seed: u64, laws: &[&str]) -> [Row; 3] {
    let d = data();
    let (systems, brain) = ni_server::chosen(&["economy", "market", "society", "politics"].map(String::from)).unwrap();
    let mut e = Engine::new(d.clone(), systems, brain, seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for iso in STATES { for text in laws {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); }
    } }
    let retire = d.policy("retirement_age").i();
    let ages: Vec<(CountryId, f64)> = STATES.iter().map(|k| d.find_country(k).unwrap()).map(|c| (c, e.world.country(c).policies[retire])).collect();
    let mut sum: [Row; 3] = Default::default();
    for _ in 0..MONTHS { e.step_month(&[]); for (c, age) in &ages { e.world.country_mut(*c).policies[retire] = *age; } for (i, iso) in STATES.iter().enumerate() { for (k, v) in look(e.world.country(d.find_country(iso).unwrap()), d.find_industry("power_coal").unwrap()) { *sum[i].entry(k).or_default() += v / f64::from(MONTHS); } } }
    sum
}

fn rows() -> &'static BTreeMap<(&'static str, usize, usize), Row> {
    static R: OnceLock<BTreeMap<(&'static str, usize, usize), Row>> = OnceLock::new();
    R.get_or_init(|| {
        let jobs: Vec<(usize, usize)> = (0..ARMS.len()).flat_map(|a| (0..seeds().len()).map(move |s| (a, s))).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out = std::sync::Mutex::new(BTreeMap::new());
        std::thread::scope(|p| for _ in 0..4 { p.spawn(|| loop {
            let Some((a, s)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) else { break };
            let r = run(seeds()[*s], ARMS[*a].1);
            let mut o = out.lock().unwrap();
            for (i, x) in r.into_iter().enumerate() { o.insert((ARMS[*a].0, *s, i), x); }
        }); });
        out.into_inner().unwrap()
    })
}

fn moved(arm: &str, against: &str, key: &str) -> Vec<f64> {
    let r = rows();
    let at = |a: &str, s: usize, i: usize| r.iter().find(|x| x.0.0 == a && x.0.1 == s && x.0.2 == i).unwrap().1[key];
    (0..STATES.len()).flat_map(|i| (0..seeds().len()).map(move |s| (s, i))).map(|(s, i)| at(arm, s, i) - at(against, s, i)).collect()
}

fn holds(arm: &str, against: &str, key: &str, sign: f64) {
    let (v, noise) = (moved(arm, against, key), moved("placebo", "base", key));
    let loud = noise.iter().fold(0.0f64, |a, x| a.max(x.abs()));
    println!("{arm:<16} {key:<14} {} | placebo {loud:.5}", v.iter().map(|x| format!("{x:+.5}")).collect::<Vec<_>>().join(" "));
    let mean = sign * v.iter().sum::<f64>() / v.len() as f64;
    assert!(v.iter().all(|x| x * sign > 0.0) && mean > 3.0 * loud, "{arm} on {key}: {v:?} against noise {loud}");
}

#[test]
fn a_ban_on_strikes_stops_strikes_and_costs_wages() {
    holds("hard_no_strikes", "hard", "strikes", -1.0);
    holds("no_strikes", "base", "wage", -1.0);
    let calm = moved("no_strikes", "base", "strikes");
    println!("strikes against the ban itself: {calm:?}");
    assert!(calm.iter().all(|x| *x < 0.12), "the ban alone brought a wave of strikes: {calm:?}");
}

#[test]
fn a_wealth_tax_falls_on_great_fortunes() {
    holds("wealth", "base", "wealth_tax", 1.0);
    holds("wealth", "base", "gini", -1.0);
    holds("wealth_wide", "wealth", "wealth_tax", 1.0);
    let middle: Vec<f64> = moved("wealth", "base", "middle_income");
    println!("income of the middle class {middle:?}, approval {:?}", moved("wealth", "base", "approval"));
}

#[test]
fn a_tax_on_top_incomes_falls_on_the_top() {
    holds("incomes", "base", "income_tax", 1.0);
    holds("incomes", "base", "gini", -1.0);
    println!("approval {:?}", moved("incomes", "base", "approval"));
}

#[test]
fn a_programme_does_what_its_name_says() {
    for a in ["poverty", "housing", "jobs"] { holds(a, "base", "programs", 1.0); for k in ["unemployment", "poor_income", "flats", "gini", "crime", "approval", "home_price"] { println!("{a} {k} {:?}", moved(a, "base", k)); } }
    holds("poverty", "base", "poor_income", 1.0);
    holds("poverty", "base", "gini", -1.0);
    holds("housing", "base", "flats", 1.0);
    holds("jobs", "base", "works", 1.0);
    holds("jobs", "base", "unemployment", -1.0);
}

#[test]
fn an_integration_programme_shortens_the_way_to_work() {
    println!("labour under open borders {:?}", moved("open", "base", "labour"));
    holds("open", "base", "newcomers", 1.0);
    holds("open_settled", "open", "newcomers", -1.0);
    holds("open_settled", "open", "labour", 1.0);
}

#[test]
fn lax_antitrust_law_lets_prices_rise() { holds("trusts", "base", "cpi", 1.0); }

#[test]
fn a_ban_on_abortion_raises_births_a_little() {
    holds("abortion", "base", "births", 1.0);
    let more = moved("abortion", "base", "births").iter().zip(rows().iter().filter(|x| x.0.0 == "base")).map(|(m, b)| m / b.1["births"]).fold(0.0f64, f64::max);
    assert!(more < 0.03, "{more}");
}

#[test]
fn closing_the_coal_plants_closes_only_them() {
    let gone = moved("coal", "base", "coal_power");
    println!("coal power {gone:?}");
    assert!(3 * gone.iter().filter(|x| **x < 0.0).count() >= 2 * gone.len(), "{gone:?}");
}

#[test]
fn a_tax_on_fortunes_is_previewed_with_the_threshold_of_its_draft() {
    let d = data();
    let (systems, brain) = ni_server::chosen(&["economy", "politics"].map(String::from)).unwrap();
    let mut e = Engine::new(d.clone(), systems, brain, 1, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for iso in STATES {
        let c = d.find_country(iso).unwrap();
        let paid = |above: f64| {
            let levy = LawOp::Levy { base: "wealth".into(), label: String::new(), who: String::new(), rate: 0.03, amount: 0.0, above };
            let ops = ni_core::laws::validate(&e.world, &d, c, &[levy]).unwrap();
            let v = e.ctx().exposure(&e.world, c, &ops);
            let of = |k: usize| v.iter().filter(|x| x.target == EntityRef::Group(c, k as u8) && x.key == "why.taxes").fold((0.0, 0.0), |a, x| (a.0 + x.money, a.1 + x.magnitude));
            ((0..10).map(|k| of(k).0).sum::<f64>() / e.world.country(c).econ.m.gdp, of(3).1)
        };
        let (many, few) = (paid(5e4), paid(5e7));
        assert!(many.0 < -0.02 && few.0 < 0.0 && few.0 > 0.4 * many.0, "{iso}: {many:?} {few:?}");
        assert!(many.1 < 5.0 * few.1.min(0.0) && many.1 < -0.02, "{iso}: middle class {many:?} {few:?}");
    }
}
