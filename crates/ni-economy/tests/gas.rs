use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::Arc;

const ALONE: [&str; 3] = ["RWA", "NER", "AFG"];
const MONTHS: usize = 6;

fn world(fields: bool) -> (Arc<GameData>, Engine) {
    let mut d = GameData::load(&GameData::locate()).unwrap();
    if !fields { for c in d.countries.iter_mut().filter(|c| ALONE.contains(&c.iso3.as_str())) { c.production.natural_gas_twh = 0.0; } }
    let d = Arc::new(d);
    (d.clone(), Engine::new(d, vec![Box::new(Economy)], Box::new(Idle), 1, "en"))
}

#[test]
fn a_state_without_pipe_or_coast_uses_the_gas_of_its_own_field_and_no_other() {
    let ((d, mut with), (_, mut without)) = (world(true), world(false));
    let g = d.good("natural_gas").i();
    let twh = |units: f64| units * WEEKS_PER_YEAR * ni_economy::calib::gwh_gas(&d) / 1e3;
    let start: Vec<f64> = ALONE.iter().map(|k| with.world.country(d.find_country(k).unwrap()).econ.price[g]).collect();
    for k in ALONE {
        let c = with.world.country(d.find_country(k).unwrap());
        let field = d.countries[c.id.i()].production.natural_gas_twh;
        println!("{k}: field {field:.3} TWh, use at the start {:.3} TWh", twh(c.econ.demand[g]));
        assert!(field > 0.0 && twh(c.econ.demand[g]) < 2.0 * field, "{k} begins with more gas than its field gives");
        assert!(with.world.trade.shares[c.id.i()][g].is_empty() && c.econ.imports[g] == 0.0, "{k} orders gas that no way can bring");
    }
    for _ in 0..MONTHS { with.step_month(&[]); without.step_month(&[]); }
    for (k, p) in ALONE.iter().zip(start) {
        let id = d.find_country(k).unwrap();
        let (a, b) = (with.world.country(id), without.world.country(id));
        let output = |c: &Country| c.econ.m.gdp / c.econ.m.fx;
        let dear = a.econ.price[g] / p / a.econ.m.cpi;
        println!("{k} after {MONTHS} months: real price of gas {dear:.3} of the start, output {:.0} with the field and {:.0} without, filled {:.3}", output(a), output(b), a.econ.x.fill[g]);
        assert!(a.econ.x.fill[g] > 0.95 && dear < 2.0);
        assert!((output(a) / output(b) - 1.0).abs() < 0.05, "a field of a thousandth of output moved the output of {k}");
    }
}

fn started(year: i32) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).unwrap());
    (d.clone(), Engine::new(d, vec![Box::new(Economy)], Box::new(Idle), 1, "en"))
}

fn joined(e: &Engine, a: CountryId, b: CountryId) -> bool {
    e.world.trade.routes.iter().any(|r| r.from == a && r.to == b && r.cargo == Cargo::PipeGas && r.open > 0.0 && !r.edges.is_empty())
}

#[test]
fn gas_reaches_its_old_buyers_by_pipe() {
    for year in [2000, 2008] {
        let (d, e) = started(year);
        for (a, b) in [("TKM", "RUS"), ("TKM", "UKR"), ("RUS", "TUR")] { assert!(joined(&e, d.find_country(a).unwrap(), d.find_country(b).unwrap()), "{year}: no pipe from {a} to {b}"); }
    }
}
