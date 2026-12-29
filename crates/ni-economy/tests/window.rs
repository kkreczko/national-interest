use ni_core::prelude::*;
use ni_economy::Economy;
use serde_json::{json, Value};
use std::sync::Arc;

#[test]
fn the_last_twelve_months_of_public_debt_add_up_to_its_change() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let watch = ["TUR", "NGA", "DEU"].map(|k| d.find_country(k).unwrap());
    let look = |e: &Engine, c: CountryId| -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "economy.budget", &json!({})).unwrap()["debt_window"].clone() };
    let num = |v: &Value, k: &str| v[k].as_f64().unwrap();
    let end = |v: &Value| num(v, "start") + ["deficit", "cash", "currency", "assets", "assumed", "rest"].iter().map(|k| num(v, k)).sum::<f64>() - num(v, "relief");
    let first = e.world.date;
    let mut debts = watch.map(|c| vec![e.world.country(c).econ.x.owing.debt]);
    let mut deficits = watch.map(|_| vec![]);
    for c in watch { assert_eq!(num(&look(&e, c), "months"), 0.0); }
    for month in 1..=14usize {
        e.step_month(&[]);
        for (i, c) in watch.iter().enumerate() {
            let x = &e.world.country(*c).econ.x;
            debts[i].push(x.owing.debt);
            deficits[i].push(x.owing.month.deficit);
            let (v, scale) = (look(&e, *c), debts[i][0]);
            let months = month.min(12);
            assert_eq!(num(&v, "months"), months as f64);
            assert_eq!(num(&v, "since"), f64::from(first.0) + (month - months) as f64);
            assert!((end(&v) - e.world.country(*c).econ.m.debt).abs() < 1e-9 * scale, "{v}");
            assert!((num(&v, "start") - debts[i][month - months]).abs() < 1e-9 * scale);
            assert!((num(&v, "deficit") - deficits[i][month - months..].iter().sum::<f64>()).abs() < 1e-9 * scale);
        }
    }
    let c = watch[0];
    let before = look(&e, c);
    ni_economy::money::rescale(&mut e.world, c, 1000.0);
    let after = look(&e, c);
    for k in ["start", "deficit", "currency"] { assert!((num(&after, k) * 1000.0 - num(&before, k)).abs() < 1e-9 * debts[0][0], "{k}"); }
    assert!((end(&after) - e.world.country(c).econ.m.debt).abs() < 1e-9 * debts[0][0]);
}
