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

const CASPIAN: [&str; 3] = ["TKM", "KAZ", "AZE"];

fn started(year: i32) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).unwrap());
    (d.clone(), Engine::new(d, vec![Box::new(Economy)], Box::new(Idle), 1, "en"))
}

fn joined(e: &Engine, a: CountryId, b: CountryId) -> bool {
    e.world.trade.routes.iter().any(|r| r.from == a && r.to == b && r.cargo == Cargo::PipeGas && r.open > 0.0 && !r.edges.is_empty())
}

#[test]
fn no_gas_ship_sails_from_a_sea_closed_by_locks() {
    for year in [2000, 2008, 2014, 2022, 2027] {
        let (d, e) = started(year);
        let w = &e.world;
        let g = d.good("natural_gas").i();
        let shipped = |c: CountryId| w.trade.routes.iter().filter(|r| r.cargo == Cargo::Lng && !r.edges.is_empty() && (r.from == c || r.to == c)).count();
        for k in CASPIAN {
            let me = d.find_country(k).unwrap();
            let mut sold: Vec<(f64, bool, &str)> = w.countries.iter().map(|c| {
                let part = w.trade.shares[c.id.i()][g].iter().find(|s| s.0 == me).map_or(0.0, |s| f64::from(s.1));
                (c.econ.imports[g] * part * WEEKS_PER_YEAR * ni_economy::calib::gwh_gas(&d) / 1e3, joined(&e, me, c.id), c.iso3.as_str())
            }).filter(|x| x.0 > 0.0).collect();
            sold.sort_by(|a, b| b.0.total_cmp(&a.0));
            let sum = |pipe: bool| sold.iter().filter(|x| x.1 == pipe).map(|x| x.0).sum::<f64>();
            println!("{year} {k}: {:.1} TWh sold where a pipe leads, {:.1} where none does; {:?}", sum(true), sum(false), sold.iter().take(6).map(|x| format!("{} {:.1}{}", x.2, x.0, if x.1 { "" } else { " no pipe" })).collect::<Vec<_>>());
            assert_eq!(shipped(me), 0, "{year}: a gas ship sails from or to {k}");
        }
        let (qat, jpn) = (d.find_country("QAT").unwrap(), d.find_country("JPN").unwrap());
        assert!(w.trade.routes.iter().any(|r| r.cargo == Cargo::Lng && r.from == qat && r.to == jpn && r.open > 0.0 && !r.edges.is_empty()), "{year}: the open sea is closed too");
    }
}

#[test]
fn gas_reaches_its_old_buyers_by_pipe() {
    for year in [2000, 2008] {
        let (d, e) = started(year);
        for (a, b) in [("TKM", "RUS"), ("TKM", "UKR"), ("RUS", "TUR")] { assert!(joined(&e, d.find_country(a).unwrap(), d.find_country(b).unwrap()), "{year}: no pipe from {a} to {b}"); }
    }
}

struct Shipped { from: usize, to: usize, twh: f64 }

fn shipped(d: &GameData, e: &Engine) -> Vec<Shipped> {
    let (st, g, w) = (ni_economy::stat::Stat::new(d), d.good("natural_gas").i(), &e.world);
    let twh = WEEKS_PER_YEAR * ni_economy::calib::gwh_gas(d) / 1e3;
    w.countries.iter().flat_map(|c| w.trade.shares[c.id.i()][g].iter().zip(&w.trade.plan[c.id.i()][g]).map(|((from, _), q)| Shipped { from: from.i(), to: c.id.i(), twh: f64::from(*q) * ni_economy::trade::way(&st, w, *from, c.id, g).lng * twh }).collect::<Vec<_>>()).filter(|s| s.twh > 0.0).collect()
}

#[test]
fn liquefied_gas_goes_from_plants_to_terminals_and_no_further_than_they_can_bear() {
    let register: serde_json::Value = serde_json::from_slice(&std::fs::read(GameData::locate().join("world/lng.json")).unwrap()).unwrap();
    let mut bad = vec![];
    for year in [2000, 2008, 2014, 2022, 2027] {
        let (d, mut e) = started(year);
        for month in 0..=3 {
            let all = shipped(&d, &e);
            let mut total = 0.0;
            for (side, of) in [("sells", (|s| s.from) as fn(&Shipped) -> usize), ("lands", |s| s.to)] {
                for (i, c) in d.countries.iter().enumerate() {
                    let room = register["starts"][year.to_string()][&c.iso3][side].as_f64().unwrap_or(0.0);
                    let sum: f64 = all.iter().filter(|s| of(s) == i).map(|s| s.twh).sum();
                    total += sum;
                    if sum > 1.02 * room + 0.01 { bad.push(format!("{year} month {month}: {} {side} {sum:.1} TWh with plants for {room:.1}", c.iso3)); }
                }
            }
            if month == 0 { println!("{year}: {:.0} TWh of liquefied gas", total / 2.0); assert!(total > 0.0); }
            e.step_month(&[]);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_first_terminal_lets_a_state_buy_what_its_pipe_no_longer_brings() {
    let bought = |terminal: bool| {
        let (d, mut e) = started(2027);
        let (me, g) = (d.find_country("IRL").unwrap(), d.good("natural_gas").i());
        assert_eq!(e.world.country(me).econ.x.lng_in, 0.0);
        let home: Vec<u16> = e.world.country(me).regions.iter().map(|r| r.id.0).collect();
        for x in &mut e.world.network.edges { if x.mode == Mode::PipelineGas && (home.contains(&x.a) != home.contains(&x.b)) { x.damage = 1.0; } }
        if terminal { e.world.country_mut(me).econ.x.lng_in = e.world.country(me).econ.x.dem[g]; }
        for _ in 0..9 { for x in &mut e.world.network.edges { if x.mode == Mode::PipelineGas && (home.contains(&x.a) != home.contains(&x.b)) { x.damage = 1.0; } } e.step_month(&[]); }
        let c = e.world.country(me);
        println!("terminal {terminal}: bought {:.2} of {:.2} a week, filled {:.2}", c.econ.imports[g], c.econ.x.dem[g], c.econ.x.fill[g]);
        c.econ.imports[g] / c.econ.x.dem[g]
    };
    let (without, with) = (bought(false), bought(true));
    assert!(without < 0.05 && with > 0.3, "{without} without a terminal, {with} with one");
}
