use ni_core::{prelude::*, why::REST};
use std::{path::Path, sync::{Arc, OnceLock}};

const SEED: u64 = 223;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone() }
fn played(months: usize, push: impl Fn(&mut Country, usize)) -> Country {
    let me = data().find_country("POL").unwrap();
    let mut e = ni_server::new_engine(data(), SEED, "en");
    for month in 0..months { push(e.world.country_mut(me), month); e.step_month(&[]); }
    e.world.country(me).clone()
}
fn plain() -> &'static Country { static C: OnceLock<Country> = OnceLock::new(); C.get_or_init(|| played(15, |_, _| {})) }
fn part(c: &Country, trail: &str, key: &str) -> f64 { c.why.change(trail, 12).unwrap_or_else(|| panic!("nothing kept of {trail}")).steps.iter().filter(|s| s.key == key).map(|s| s.value).sum() }
fn figure(c: &Country, k: &str) -> f64 { ni_core::why::figure(c, k).unwrap() }

#[test]
fn crime_leads_to_firms_homes_visitors_and_prisons() {
    let calm = plain();
    let c = played(15, |c, month| if month == 2 { c.society.anchor.as_mut().unwrap()[2] += 0.2; });
    assert!(c.society.crime > calm.society.crime * 1.1, "{} {}", c.society.crime, calm.society.crime);
    for (trail, key, up) in [("crime_toll", "why.toll.theft", true), ("crime_toll", "why.toll.guards", true), ("investment", "why.invest.crime", false), ("home.price", "why.home.crime", false), ("visitors", "why.visits.crime", false), ("prisoners", "why.prison.crime", true), ("trust", "why.trust.crime", false)] {
        let (a, b) = (part(calm, trail, key), part(&c, trail, key));
        assert!((b > a) == up && a != b, "{trail} {key}: {a} without more crime, {b} with it");
    }
    assert!(figure(&c, "crime_toll") > figure(calm, "crime_toll") && figure(&c, "prisoners") > figure(calm, "prisoners"));
    assert!((c.society.education - calm.society.education).abs() < 1e-3);
}

#[test]
fn a_fall_of_stability_reaches_firms_lenders_and_visitors() {
    let calm = plain();
    let c = played(15, |c, month| if month > 2 { c.politics.stability = (c.politics.stability - 0.1).max(0.05); });
    for (trail, key) in [("investment", "why.invest.stability"), ("business", "why.mood.stability"), ("visitors", "why.visits.stability"), ("productivity", "why.tfp.stability")] {
        let (a, b) = (part(calm, trail, key), part(&c, trail, key));
        assert!(b < a, "{trail} {key}: {a} in a calm state, {b} in a shaken one");
    }
}

#[test]
fn schooling_works_through_people_and_takes_years() {
    let calm = plain();
    let c = played(15, |c, month| if month == 2 { let p = data().policy("spend_education"); c.policies[p.i()] *= 0.5; });
    assert!(part(&c, "education", "why.school.money") < part(calm, "education", "why.school.money"));
    assert!(part(&c, "productivity", "why.tfp.education") < part(calm, "productivity", "why.tfp.education"));
    let more = part(&c, "crime", "why.crime.schooling") - part(calm, "crime", "why.crime.schooling");
    let most = -crime_rules(&data()).taught.crime * c.society.crime * 4.0 / 40.0;
    assert!(more > 0.0 && more < most, "{more}, and one class that left school with four years less would give {most}");
    let d = data();
    let taught = &crime_rules(&d).taught;
    let mut young = calm.clone();
    for r in &mut young.regions { for b in &mut r.pop.ages[4..7] { let v = b[1] * 0.5; b[1] -= v; b[2] += v; } }
    assert!(taught.mean(&young) > taught.mean(calm));
}

#[test]
fn the_three_figures_are_explained_almost_whole() {
    for f in ["crime", "education", "prison_cost"] {
        let x = plain().why.change(f, 12).unwrap();
        let rest: f64 = x.steps.iter().filter(|s| s.key == REST).map(|s| s.value.abs()).sum();
        assert!(rest <= 0.1 * x.moved() + 1e-9, "{f}: {rest} of {}", x.moved());
    }
}
