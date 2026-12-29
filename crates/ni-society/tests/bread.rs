use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn country<'a>(e: &'a mut Engine, who: &str) -> &'a mut Country { let c = data().find_country(who).unwrap(); e.world.country_mut(c) }

fn half_a_year(who: &str, dear: f64) -> (f64, f64, f64) {
    let d = data();
    let plate = &bread::table(&d).plate;
    let mut e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), 4, "en");
    let c = country(&mut e, who);
    assert!(c.full(), "{who} is not followed in full detail");
    let need = 0.3 * c.econ.m.gdp / c.population() / WEEKS_PER_YEAR / plate.len() as f64;
    let ng = d.goods.len();
    (c.econ.price, c.econ.x.price0, c.econ.x.gamma) = (vec![1.0; ng], vec![1.0; ng], vec![0.0; ng]);
    for k in plate { c.econ.x.gamma[d.good(k).i()] = need; }
    for _ in 0..2 { e.step_month(&[]); }
    let start = country(&mut e, who).unrest();
    for k in plate { country(&mut e, who).econ.price[d.good(k).i()] = dear; }
    for _ in 0..6 { e.step_month(&[]); }
    let c = country(&mut e, who);
    let parts = c.explain.sum("unrest", 6);
    println!("{who}, food at {dear}: unrest {start:.4} to {:.4}, {:?}", c.unrest(), parts.iter().map(|p| (p.key.clone(), p.value)).collect::<Vec<_>>());
    for p in &parts { assert!(d.has_text(&p.key), "{}", p.key); }
    (c.unrest() - start, parts.iter().map(|p| p.value).sum(), parts.iter().filter(|p| p.key == "why.unrest.bread").map(|p| p.value).sum())
}

#[test]
fn dear_food_is_named_among_the_causes_of_unrest_and_they_still_add_up() {
    let seen: Vec<_> = ["IND", "EGY", "NGA"].into_iter().map(|who| (who, half_a_year(who, 1.0), half_a_year(who, 1.5))).collect();
    for (who, usual, dear) in seen {
        assert!((usual.0 - usual.1).abs() < 1e-4 && (dear.0 - dear.1).abs() < 1e-4, "{who}: {usual:?} {dear:?}");
        assert!(usual.2.abs() < 1e-9 && dear.2 > 0.0 && dear.0 > usual.0, "{who}: {usual:?} {dear:?}");
    }
}
