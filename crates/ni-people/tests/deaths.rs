mod common;
use common::*;
use ni_core::prelude::*;
use ni_people::{deaths, vitals};
use std::collections::BTreeMap;

fn living(e: &Engine) -> Vec<PersonId> { e.world.people.iter().filter(|p| !matches!(p.status, LifeStatus::Dead | LifeStatus::Missing)).map(|p| p.id).collect() }

#[test]
fn risks_of_one_age_add_up_to_the_life_table() {
    let e = engine(21);
    let followed = vitals::notables(&e.world);
    let mut groups: BTreeMap<(bool, usize), [f64; 2]> = BTreeMap::new();
    let risks = deaths::risks(&e.world, &e.data);
    assert_eq!(risks.len(), living(&e).len());
    for (x, yearly, _) in risks {
        let p = e.world.person(x);
        let group = Folk::age(p.age(e.world.date).max(0) as usize + 1, 0.0)[0].0;
        let sum = groups.entry((followed.contains(&x), group)).or_default();
        sum[0] += yearly;
        sum[1] += deaths::table(&e.world, &e.data, p) * deaths::standing(&e.data, p);
    }
    assert!(groups.len() > 10, "{}", groups.len());
    for (k, [risk, table]) in groups { assert!((risk / table - 1.0).abs() < 1e-9, "{k:?}: {risk} against {table}"); }
}

#[test]
fn sickness_says_who_of_one_age_dies() {
    let mut e = engine(22);
    let usa = id("USA");
    let year = e.world.date.year();
    let pair: Vec<PersonId> = vitals::notables(&e.world).into_iter().filter(|x| e.world.person(*x).country == usa).take(2).collect();
    let now = e.world.date;
    for (n, x) in pair.iter().enumerate() {
        let p = e.world.person_mut(*x);
        (p.born, p.female, p.health, p.stress) = (year - 66, false, 0.8, 0.2);
        p.vitals = Vitals { seeded: true, ills: if n == 0 { vec![] } else { vec![Ill { kind: "cancer".into(), since: now, grade: 0.7 }] }, ..Default::default() };
    }
    let risks = deaths::risks(&e.world, &e.data);
    let of = |x: PersonId| risks.iter().find(|r| r.0 == x).unwrap();
    let (well, ill) = (of(pair[0]), of(pair[1]));
    println!("aged 66: well {:.4}, with cancer {:.4}", well.1, ill.1);
    assert!(ill.1 > 3.0 * well.1);
    let main = ill.2.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert_eq!(main.0, "cancer");
}

#[test]
fn a_state_with_a_heavier_table_loses_more_people() {
    let mut e = engine(23);
    let year = e.world.date.year();
    for p in &mut e.world.people { (p.born, p.female) = (year - 66, false); }
    let mean = |iso: &str| {
        let c = id(iso);
        let all: Vec<f64> = deaths::risks(&e.world, &e.data).into_iter().filter(|r| e.world.person(r.0).country == c).map(|r| r.1).collect();
        all.iter().sum::<f64>() / all.len() as f64
    };
    let (japan, nigeria) = (mean("JPN"), mean("NGA"));
    println!("men aged 66: Japan {japan:.4}, Nigeria {nigeria:.4}");
    assert!(nigeria > 2.0 * japan);
}

#[test]
fn national_office_lowers_the_risk_for_life() {
    let mut e = engine(24);
    let year = e.world.date.year();
    for p in &mut e.world.people { (p.born, p.female) = (year - 66, false); }
    let member = |e: &Engine, iso: &str| e.world.people.iter().find(|p| p.country == id(iso) && p.active() && p.roles.contains(&Role::Mp)).unwrap().id;
    let (italian, pole) = (member(&e, "ITA"), member(&e, "POL"));
    let ordinary = e.world.people.iter().find(|p| p.country == id("ITA") && p.active() && !p.governs()).unwrap().id;
    let factor = |e: &Engine, x: PersonId| deaths::standing(&e.data, e.world.person(x));
    assert_eq!((factor(&e, italian), factor(&e, pole), factor(&e, ordinary)), (0.45, 0.70, 1.0));
    e.step_month(&[]);
    let p = e.world.person_mut(italian);
    (p.roles, p.office, p.status) = (vec![Role::Politician], None, LifeStatus::Retired);
    assert!(p.served && !p.governs());
    assert_eq!(factor(&e, italian), 0.45);
}
