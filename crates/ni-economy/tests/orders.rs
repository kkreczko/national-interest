use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::Arc;

fn health(e: &Engine, d: &GameData, me: CountryId) -> [f64; 3] {
    let c = e.world.country(me);
    let (plant, care, drug) = (d.find_industry("healthcare_ind"), d.good("healthcare").i(), d.good("pharmaceuticals").i());
    [c.econ.x.dem[care], c.econ.plants.iter().filter(|p| Some(p.industry) == plant).map(|p| p.workers).sum::<f64>(), c.econ.x.dem[drug]]
}

#[test]
fn money_moved_from_the_budget_to_insurers_buys_the_same_care() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let me = d.find_country("POL").unwrap();
    let start = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 7, "en").save().unwrap();
    let policy = d.policy("spend_health").i();
    let run = |cut: bool, insured: bool| {
        let mut e = Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &start).unwrap();
        e.paranoid = true;
        let share = 0.5 * e.world.country(me).policies[policy];
        let fund = e.world.country_mut(me).econ.ledger.open(ni_core::ledger::AccKind::Fund, false);
        if cut { e.world.country_mut(me).policies[policy] -= share; }
        for month in 1..=12 {
            if insured && month > 1 {
                let c = e.world.country_mut(me);
                let year = share * if c.econ.x.plan_gdp > 0.0 { c.econ.x.plan_gdp } else { c.econ.m.gdp };
                let gov = c.econ.gov;
                let got = c.econ.ledger.pay(gov, fund, year / 12.0, Flow::Fee);
                assert!((got - year / 12.0).abs() < 1e-6 * year);
                c.econ.x.orders = [("healthcare", 0.95), ("construction", 0.05)].map(|(g, k)| PaidOrder { payer: fund, good: d.good(g), weekly: year * k / WEEKS_PER_YEAR, paid: 0.0 }).to_vec();
            }
            e.step_month(&[]);
        }
        let c = e.world.country(me);
        if insured { let spent: f64 = c.econ.x.orders.iter().map(|o| o.paid).sum(); assert!(spent > 0.9 * share * c.econ.m.gdp / 12.0 && spent < 1.1 * share * c.econ.m.gdp / 12.0, "{spent}"); }
        health(&e, &d, me)
    };
    let (whole, less, moved) = (run(false, false), run(true, false), run(true, true));
    for (k, name) in ["health services", "staff", "medicines"].iter().enumerate() {
        let (a, b) = (less[k] / whole[k] - 1.0, moved[k] / whole[k] - 1.0);
        println!("{name}: budget halved {:+.1}%, the same money through insurers {:+.2}%", 100.0 * a, 100.0 * b);
        assert!(a < -0.05 && b.abs() < 0.02);
    }
}
