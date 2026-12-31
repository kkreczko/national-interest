use ni_core::prelude::*;
use ni_society::homefront::{backing, lift};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn fight(months: f64, attacked: bool, hurt: f64, winning: f64) -> Fight { Fight { war: 0, months, attacked, leads: true, hurt, civil: 0.0, winning } }
fn state() -> Country {
    let e = Engine::new(data(), vec![Box::new(ni_society::SocietySystem)], Box::new(Idle), 1, "en");
    let mut c = e.world.country(data().find_country("POL").unwrap()).clone();
    c.regions.truncate(2);
    c.regions[1].pop = c.regions[0].pop.clone();
    c.regions[0].econ.gdp_y = 20.0;
    c.regions[1].econ.gdp_y = 5.0;
    c.forces = Forces::default();
    c
}

#[test]
fn every_tenfold_of_casualties_takes_the_same_from_support() {
    let d = data();
    let h = home_rules(&d);
    let at = |n: f64| backing(&fight(24.0, false, n, 0.0), 1.0, h);
    let (a, b) = (at(50.0) - at(500.0), at(500.0) - at(5000.0));
    println!("from 50 to 500 per million {a:.3}, from 500 to 5000 {b:.3}");
    assert!((a - b).abs() < 0.005 && (b - h.per_decade * h.pass).abs() < 0.005);
}

#[test]
fn defenders_bear_more_winners_bear_more_and_a_muzzled_press_hides_the_dead() {
    let d = data();
    let h = home_rules(&d);
    let worn = |attacked, winning, press| backing(&fight(24.0, attacked, 0.0, winning), press, h) - backing(&fight(24.0, attacked, 3000.0, winning), press, h);
    assert!(worn(true, 0.0, 0.8) < worn(false, 0.0, 0.8));
    assert!(worn(false, 0.6, 0.8) < worn(false, 0.0, 0.8) && worn(false, 0.0, 0.8) < worn(false, -0.6, 0.8));
    assert!(worn(false, 0.0, 0.2) < worn(false, 0.0, 0.9));
    assert!(backing(&fight(0.0, true, 0.0, 0.0), 0.8, h) > backing(&fight(0.0, false, 0.0, 0.0), 0.8, h));
    assert!(backing(&fight(36.0, false, 3000.0, 0.0), 0.9, h) < 0.0);
}

#[test]
fn the_dead_and_the_maimed_are_counted_once_and_come_from_men_of_military_age_in_poorer_places() {
    let d = data();
    let h = home_rules(&d);
    let mut c = state();
    let before = c.population();
    let old = c.regions[0].pop.aged(65, 85);
    c.mourn(h, 10_000.0);
    c.maim(h, 6_000.0);
    let gone = before - c.population();
    let lame: f64 = c.regions.iter().map(|r| r.pop.maimed.iter().sum::<f64>()).sum();
    println!("gone {gone:.3} thousand, maimed {lame:.3}, fallen by region {:.2} and {:.2}", c.regions[0].pop.fallen, c.regions[1].pop.fallen);
    assert!((gone - 10.0).abs() < 1e-6 && (lame - 6.0).abs() < 1e-6 && c.forces.dead == 10_000.0 && c.forces.disabled == 6_000.0);
    assert!((c.regions[0].pop.aged(65, 85) - old).abs() < 1e-9);
    assert!(c.regions[1].pop.fallen > 1.2 * c.regions[0].pop.fallen);
}

#[test]
fn a_region_under_occupation_gives_no_soldiers() {
    let d = data();
    let h = home_rules(&d);
    let mut c = state();
    c.regions[1].occupied_by = Some(CountryId(1));
    c.mourn(h, 1000.0);
    assert!(c.regions[1].pop.fallen == 0.0 && (c.regions[0].pop.fallen - 1.0).abs() < 1e-9);
}

#[test]
fn what_a_war_did_to_approval_fades_over_months_once_it_is_over() {
    let d = data();
    let h = home_rules(&d);
    let mut c = state();
    let held = lift(&mut c, &[fight(3.0, true, 100.0, 0.0)], 0.8, h);
    let after: Vec<f64> = (0..36).map(|_| lift(&mut c, &[], 0.8, h)).collect();
    println!("in the war {held:.3}, one month after {:.3}, half a year {:.3}, two years {:.3}", after[0], after[5], after[23]);
    assert!(after[0] > 0.8 * held && after[5] < 0.45 * held && after[23] < 0.02 * held && c.society.wars.is_empty());
}
