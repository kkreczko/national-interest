use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine() -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), 7, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    let n = e.world.countries.len();
    e.world.info.lands.resize_with(n, InfoLand::default);
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn press(e: &mut Engine, k: &str, f: Feel, x: f64) { let s = &mut e.world.info.lands[id(k).i()].sway; s.feel[f as usize] = [x; 10]; s.whole[f as usize] = x; }
fn mean(e: &Engine, k: &str, f: impl Fn(&Group) -> f64) -> f64 { let c = e.world.country(id(k)); let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().flat_map(|r| &r.groups) { s += f(g) * g.size; n += g.size; } s / n }

#[test]
fn stories_move_opinion_only_where_they_circulate() {
    let (mut calm, mut loud) = (engine(), engine());
    for (f, x) in [(Feel::Approval, -0.09), (Feel::Trust, -0.08), (Feel::Radicalism, 0.05), (Feel::Fear, 0.1)] { press(&mut loud, "POL", f, x); }
    loud.world.info.lands[id("POL").i()].sway.views = [[0.0, 0.0, 0.15, 0.2]; 10];
    for _ in 0..24 { calm.step_month(&[]); loud.step_month(&[]); }
    let gap = |k: &str, f: &dyn Fn(&Group) -> f64| mean(&loud, k, f) - mean(&calm, k, f);
    let approval = gap("POL", &|g| g.approval);
    assert!((-0.11..-0.05).contains(&approval), "{approval}");
    assert!(gap("POL", &|g| g.radicalism) > 0.02 && gap("POL", &|g| g.fear) > 0.01);
    assert!(gap("POL", &|g| g.views[3]) > 0.02 && gap("POL", &|g| g.views[2]) > 0.02);
    assert!(loud.world.country(id("POL")).society.trust < calm.world.country(id("POL")).society.trust - 0.02);
    assert!(gap("CZE", &|g| g.approval).abs() < 0.005);
    assert!(loud.world.country(id("POL")).society.drivers["why.narratives"] < -0.05);
}

#[test]
fn rumours_feed_vaccine_doubt_and_tension() {
    let (mut calm, mut loud) = (engine(), engine());
    press(&mut loud, "DEU", Feel::Tension, 0.12);
    press(&mut loud, "DEU", Feel::Vaccine, -0.2);
    for e in [&mut calm, &mut loud] { e.world.country_mut(id("DEU")).society.response.testing = 0.3; e.world.country_mut(id("DEU")).society.response.fatigue = 0.1; }
    for _ in 0..12 { calm.step_month(&[]); loud.step_month(&[]); }
    let of = |e: &Engine| { let s = &e.world.country(id("DEU")).society; (s.response.doubt, s.faith.sectarian) };
    let (a, b) = (of(&calm), of(&loud));
    println!("{a:?} {b:?}");
    assert!(b.0 > a.0 + 0.01, "{a:?} {b:?}");
    assert!(b.1 > a.1 + 0.01, "{a:?} {b:?}");
}

#[test]
fn angry_people_protest_more_when_stirred() {
    let (mut calm, mut loud) = (engine(), engine());
    press(&mut loud, "FRA", Feel::Protest, 0.15);
    let mut top = [0.0f64; 2];
    for _ in 0..10 { for (i, e) in [&mut calm, &mut loud].into_iter().enumerate() {
        for g in e.world.country_mut(id("FRA")).regions.iter_mut().flat_map(|r| &mut r.groups) { g.approval = 0.22; g.radicalism = 0.18; }
        e.step_month(&[]);
        top[i] = top[i].max(e.world.country(id("FRA")).regions.iter().map(|r| r.unrest).sum::<f64>());
    } }
    assert!(top[1] > 1.1 * top[0], "{top:?}");
}
