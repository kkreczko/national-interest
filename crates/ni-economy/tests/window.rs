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
    let end = |v: &Value| num(v, "start") + ["deficit", "cash", "currency", "assets", "assumed", "rest", "late"].iter().map(|k| num(v, k)).sum::<f64>() - num(v, "relief");
    let first = e.world.date;
    let mut debts = watch.map(|c| vec![e.world.country(c).econ.x.owing.debt]);
    let mut deficits = watch.map(|_| vec![]);
    let items = |e: &Engine, c: CountryId| -> Vec<Value> {
        let v = e.query(Viewer { country: Some(c), omniscient: false }, "economy.budget", &json!({})).unwrap();
        ["revenue", "spending"].iter().flat_map(|k| v[k].as_array().unwrap().clone()).collect()
    };
    let whole = |list: &[Value]| {
        let split: Vec<&Value> = list.iter().filter(|i| i["parts"].is_array()).collect();
        for i in &split {
            let sum: f64 = i["parts"].as_array().unwrap().iter().map(|p| num(p, "year")).sum();
            assert!((sum - num(i, "year")).abs() < 2e-5 * num(i, "year"), "{i}");
            if i["id"] != "social" { assert!(!i["parts"].as_array().unwrap().iter().any(|p| p["id"] == "other"), "{i}"); }
        }
        for k in ["income_tax", "social_contributions", "children"] { assert!(split.iter().any(|i| i["id"] == k), "{k} has no parts"); }
        assert!(!split.iter().any(|i| i["id"] == "pensions" || i["id"] == "health"));
    };
    let opening = watch.map(|c| items(&e, c));
    for l in &opening { whole(l); assert!(l.iter().all(|i| i["year_ago"].is_null())); }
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
            let list = items(&e, *c);
            whole(&list);
            assert_eq!(list.iter().all(|i| i["year_ago"].is_null()), month < 12);
            if month == 12 { for i in &opening[i] { if let Some(now) = list.iter().find(|n| n["id"] == i["id"]) { assert!((num(now, "year_ago") - num(i, "year")).abs() < 1e-9 * scale, "{now}"); } } }
            let y = e.world.country(*c).econ.m.gdp;
            let since = num(&v, "deficit") - deficits[i][month - months..].iter().sum::<f64>();
            assert!(since.abs() < 1e-9 * y, "{since} {v}");
            assert!(num(&v, "late").abs() < 0.01 * y, "{v}");
            if month >= 12 {
                let page = e.query(Viewer { country: Some(*c), omniscient: false }, "economy.budget", &json!({})).unwrap();
                assert!((num(&page, "balance") + num(&v, "deficit")).abs() < 1e-9 * y, "month {month}: the flow is short of {} and the window counts {}", -num(&page, "balance"), num(&v, "deficit"));
            }
        }
    }
    let c = watch[0];
    let old = items(&e, c);
    let before = look(&e, c);
    ni_economy::money::rescale(&mut e.world, c, 1000.0);
    let after = look(&e, c);
    let new = items(&e, c);
    whole(&new);
    for i in &new { let o = old.iter().find(|o| o["id"] == i["id"]).unwrap(); assert!((num(i, "year_ago") * 1000.0 - num(o, "year_ago")).abs() < 1e-9 * debts[0][0]); }
    for k in ["start", "deficit", "currency"] { assert!((num(&after, k) * 1000.0 - num(&before, k)).abs() < 1e-9 * debts[0][0], "{k}"); }
    assert!((end(&after) - e.world.country(c).econ.m.debt).abs() < 1e-9 * debts[0][0]);
}

#[test]
fn public_services_stand_among_firms_only_when_asked_for() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let me = d.find_country("USA").unwrap();
    let list = |p: Value| -> (u64, Vec<Value>) { let v = e.query(Viewer { country: Some(me), omniscient: false }, "economy.firms", &p).unwrap(); (v["total"].as_u64().unwrap(), v["firms"].as_array().unwrap().clone()) };
    let public = |v: &[Value]| v.iter().filter(|f| f["sector"] == "public").count() as u64;
    let (all, whole) = list(json!({"limit": 300}));
    let (left, firms) = list(json!({"limit": 300, "services": false}));
    assert!(public(&whole) >= 3 && public(&firms) == 0, "{} {}", public(&whole), public(&firms));
    assert_eq!(all - public(&whole), left);
}
