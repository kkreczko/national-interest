use ni_core::prelude::*;
use ni_society::SocietySystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    for c in &mut e.world.countries { c.econ.m.wage = 1.0; c.econ.m.cpi = 1.0; c.econ.x.fill = vec![1.0; e.data.goods.len()]; c.econ.x.dem = vec![c.population(); e.data.goods.len()]; c.politics.capital = 100.0; c.politics.stability = 0.6; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } }
    e.world.plagues.calm = true;
    months(&mut e, 4);
    e
}
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn id(e: &Engine, k: &str) -> CountryId { e.data.find_country(k).unwrap() }
fn rate(e: &Engine, k: &str) -> f64 { e.world.country(id(e, k)).society.roads.rate }
fn law(e: &mut Engine, k: &str, laws: &[(&str, f64)]) { let c = id(e, k); for (p, v) in laws { let p = e.data.policy(p).i(); e.world.country_mut(c).policies[p] = *v; } }
const STATES: [&str; 4] = ["POL", "USA", "THA", "NGA"];

fn after(laws: &[(&str, f64)], seed: u64) -> Vec<f64> {
    let mut e = engine(seed);
    for k in STATES { law(&mut e, k, laws); }
    months(&mut e, 24);
    STATES.iter().map(|k| rate(&e, k)).collect()
}

#[test]
fn the_start_agrees_with_the_record() {
    let e = engine(1);
    let book = data().extra("society/roads.json").unwrap();
    for c in e.world.countries.iter().filter(|c| c.society.roads.ready) {
        let told = book["starts"]["2027"][&c.iso3].as_f64().unwrap();
        assert!((c.society.roads.base - told).abs() < 1e-6 && (c.society.roads.rate / told - 1.0).abs() < 0.15, "{}: {} against {told}", c.iso3, c.society.roads.rate);
    }
}

#[test]
fn rules_save_lives_only_as_far_as_they_are_kept() {
    for seed in [1, 2] {
        let strict = [("speed_limits", 1.0), ("drink_driving", 1.0), ("vehicle_standards", 1.0)];
        let (base, same, paper, kept) = (after(&[], seed), after(&[("spend_culture", 0.01)], seed), after(&[strict[0], strict[1], strict[2], ("road_policing", 0.0)], seed), after(&[strict[0], strict[1], strict[2], ("road_policing", 0.9)], seed));
        for (i, k) in STATES.iter().enumerate() {
            let change = |v: &[f64]| v[i] / base[i] - 1.0;
            println!("seed {seed} {k}: {:.1} per 100,000; placebo {:+.2}%, strict rules without checks {:+.0}%, with checks {:+.0}%", base[i], 100.0 * change(&same), 100.0 * change(&paper), 100.0 * change(&kept));
            assert!(change(&kept) < -0.15 && change(&kept) > -0.65 && change(&kept) < change(&paper) - 0.1 && change(&kept).abs() > 3.0 * change(&same).abs(), "{k}");
        }
    }
}

#[test]
fn less_fuel_means_fewer_deaths_and_fewer_patients() {
    for k in ["POL", "THA"] {
        let run = |part: f64| {
            let mut e = engine(1);
            let (c, g) = (id(&e, k), e.data.good("motor_fuels").i());
            e.world.country_mut(c).econ.x.dem[g] *= part;
            months(&mut e, 12);
            let x = e.world.country(c);
            (rate(&e, k), x.society.ills.body.dead[7], x.regions.iter().map(|r| r.ward.need * r.pop.total()).sum::<f64>())
        };
        let (a, same, b) = (run(1.0), run(1.001), run(0.5));
        println!("{k}: half the fuel, road deaths {:+.0}%, deaths by injury {:+.1}%, need for care {:+.2}%; placebo {:+.2}%", 100.0 * (b.0 / a.0 - 1.0), 100.0 * (b.1 / a.1 - 1.0), 100.0 * (b.2 / a.2 - 1.0), 100.0 * (same.0 / a.0 - 1.0));
        assert!(b.0 < 0.75 * a.0 && b.1 < a.1 && b.2 < a.2);
    }
}

#[test]
fn large_crashes_reach_the_news_and_the_wards() {
    let mut e = engine(3);
    months(&mut e, 24);
    let all: Vec<&Event> = e.world.events.iter().filter(|x| x.key == "roads.crash").collect();
    println!("{} large crashes in two years", all.len());
    assert!(all.len() > 20);
    for lang in ["title", "body"] { assert!(data().has_text(&format!("event.roads.crash.{lang}"))); }
}
