use ni_core::prelude::*;
use std::sync::Arc;

const STATES: [&str; 3] = ["POL", "BRA", "JPN"];

fn run(d: &Arc<GameData>, seed: u64, law: Option<&str>) -> Vec<[f64; 5]> {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if let Some(text) = law { for iso in STATES {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()), "{iso} could not read: {text}: {p}"); }
    } }
    let mut out = vec![];
    for month in 1..=48 {
        e.step_month(&[]);
        if month != 6 && month != 48 { continue; }
        for iso in STATES {
            let c = e.world.country(d.find_country(iso).unwrap());
            let x = &c.society.insurers;
            if x.open { let held = c.econ.ledger.balance(x.acc.unwrap()); assert!((held - x.balance).abs() < 1e-6 * held.abs().max(1.0) && held >= -1e-9, "{iso}: the reserve is {held}, the insurers report {}", x.balance); }
            out.push([c.society.ills.body.life, if x.open { x.claims / c.econ.m.gdp } else { 0.0 }, x.months(), if x.open { (0..10).map(|g| x.covered(g)).fold(1.0, f64::min) } else { 1.0 }, x.premiums - x.claims - x.costs]);
        }
    }
    out
}

#[test]
fn states_with_insurance_start_with_the_uninsured_they_have() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    for _ in 0..2 { e.step_month(&[]); }
    let without = |iso: &str| {
        let c = e.world.country(d.find_country(iso).unwrap());
        assert!(c.society.insurers.open, "{iso}");
        let mut size = [0.0; 10];
        for r in &c.regions { for (g, x) in r.groups.iter().enumerate().take(10) { size[g] += x.size; } }
        (0..10).map(|g| size[g] * (1.0 - c.society.insurers.covered(g))).sum::<f64>() / size.iter().sum::<f64>()
    };
    let (usa, che, nld) = (without("USA"), without("CHE"), without("NLD"));
    println!("without cover: USA {usa:.3}, CHE {che:.3}, NLD {nld:.3}");
    assert!((0.05..0.12).contains(&usa) && che < 0.04 && nld < 0.04);
}

#[test]
fn a_market_for_insurance_harms_over_years_and_not_months() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    for seed in [1, 2] {
        let base = run(&d, seed, None);
        let same = run(&d, seed, Some("Declare a new national holiday."));
        let with = run(&d, seed, Some("Privatise health care."));
        for (k, iso) in STATES.iter().enumerate() {
            let life = |v: &[[f64; 5]], late: usize| v[k + 3 * late][0] - base[k + 3 * late][0];
            println!("seed {seed} {iso}: life {:+.2} after half a year, {:+.2} after four years, placebo {:+.2}; claims {:.3} of GDP, reserve {:.1} months, lowest cover {:.2}", life(&with, 0), life(&with, 1), life(&same, 1), with[k + 3][1], with[k + 3][2], with[k + 3][3]);
            assert!(life(&with, 1) < -3.0 * life(&same, 1).abs() && life(&with, 1) < -0.1, "{iso}: harm");
            assert!(life(&with, 0) > 0.5 * life(&with, 1), "{iso}: the harm came at once");
            assert!(with[k + 3][1] > 0.005 && with[k + 3][2] > 0.5, "{iso}: insurers without money");
        }
    }
}

#[test]
fn a_part_that_leaves_takes_its_share_of_the_reserve() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    e.paranoid = true;
    for _ in 0..4 { e.step_month(&[]); }
    let usa = d.find_country("USA").unwrap();
    let c = e.world.country(usa);
    let region = c.regions.iter().filter(|r| r.id != c.capital).max_by(|a, b| a.pop.total().total_cmp(&b.pop.total())).unwrap();
    let (id, share) = (region.id, region.pop.total() / c.population());
    let before = c.econ.ledger.balance(c.society.insurers.acc.unwrap());
    let n = e.world.countries.len();
    e.execute(Command::new(CountryId(0), Source::Editor, "editor.border", serde_json::json!({"regions": [d.regions[id.i()].id], "state": "Nowe|New", "coin": "keep", "basis": "consent", "army": 0.5, "support": 0.6}))).unwrap();
    e.step_month(&[]);
    assert_eq!(e.world.countries.len(), n + 1);
    let old = e.world.country(usa).society.insurers.clone();
    let new = e.world.countries[n].society.insurers.clone();
    let held = e.world.countries[n].econ.ledger.balance(new.acc.unwrap());
    let left = e.world.country(usa).econ.ledger.balance(old.acc.unwrap());
    println!("reserve {before:.1}: {left:.1} stays, {held:.1} leaves with {:.1}% of the people", 100.0 * share);
    assert!(held > 0.0 && (held / (held + left) - share).abs() < 0.03 && (new.claims / (new.claims + old.claims) - share).abs() < 0.03);
    for _ in 0..3 { e.step_month(&[]); }
    let c = &e.world.countries[n];
    assert!(c.society.insurers.open && (c.econ.ledger.balance(c.society.insurers.acc.unwrap()) - c.society.insurers.balance).abs() < 1e-3);
}
