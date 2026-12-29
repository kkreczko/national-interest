use ni_core::prelude::*;
use ni_economy::Economy;
use std::{path::Path, sync::Arc};

fn world(start: i32) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), start).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 7, "en");
    (d, e)
}

fn line(c: &Country, k: &str) -> f64 { let b = &c.econ.x.budget; b.revenue.iter().chain(&b.spending).filter(|i| i.key == k).map(|i| i.month).sum::<f64>().abs() / c.econ.m.fx * 12.0 }

#[test]
fn aid_starts_at_its_record_and_what_receivers_get_is_what_donors_pay() {
    let (d, mut e) = world(2000);
    let book = d.extra("economy/aid.json").unwrap();
    let (part, r) = (book["budget"].as_f64().unwrap(), &book["starts"]["2000"]);
    let recorded = |iso: &str| r["common"][iso].as_f64().unwrap_or(0.0) + r["from"].as_object().unwrap().values().map(|v| v["to"][iso].as_f64().unwrap_or(0.0)).sum::<f64>();
    for month in 0..12 {
        e.step_month(&[]);
        let paid: f64 = e.world.countries.iter().map(|c| line(c, "foreign_aid")).sum();
        let got: f64 = e.world.countries.iter().map(|c| line(c, "aid_received") / part).sum();
        assert!((got / paid - 1.0).abs() < 0.01, "month {month}: donors pay {paid:.0}, receivers get {got:.0}");
        if month == 0 {
            for iso in ["FSM", "MHL", "TLS", "RWA", "EGY"] {
                let now = line(e.world.country(d.find_country(iso).unwrap()), "aid_received") / part;
                println!("{iso}: {now:.1} against {:.1} recorded", recorded(iso));
                assert!((now / recorded(iso) - 1.0).abs() < 0.1, "{iso}: {now:.1} against {:.1} recorded", recorded(iso));
            }
            for iso in ["RWA", "ETH", "CHN"] { assert_eq!(line(e.world.country(d.find_country(iso).unwrap()), "foreign_aid"), 0.0, "{iso} gives aid it is not recorded to give"); }
        }
    }
}

#[test]
fn a_donor_that_stops_giving_is_missed_by_those_it_gave_to() {
    let (d, mut e) = world(2000);
    let (usa, k) = (d.find_country("USA").unwrap(), d.policy("spend_foreign_aid").i());
    e.step_month(&[]);
    let of = |e: &Engine, iso: &str| line(e.world.country(d.find_country(iso).unwrap()), "aid_received");
    let before = ["FSM", "TLS"].map(|i| of(&e, i));
    e.world.country_mut(usa).policies[k] = 0.0;
    e.step_month(&[]);
    let after = ["FSM", "TLS"].map(|i| of(&e, i));
    println!("Micronesia {:.2} > {:.2}, Timor-Leste {:.2} > {:.2}", before[0], after[0], before[1], after[1]);
    assert!(after[0] < 0.4 * before[0] && after[1] > 0.8 * before[1]);
}
