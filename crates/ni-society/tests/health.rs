use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; c.tech.level.insert("biotech".into(), 2019.0); for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e.world.plagues.calm = true;
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn outbreak(e: &mut Engine, kind: &str, region: &str) -> usize { plague::unleash(&mut e.world, &data(), kind, data().find_region(region).unwrap()).unwrap() }
fn hit(e: &Engine, i: usize, c: &str) -> f64 { let g = &e.world.plagues.list[i]; e.world.country(id(c)).regions.iter().map(|r| g.spots[r.id.i()].cases).sum() }
fn dead(e: &Engine, i: usize) -> f64 { e.world.plagues.list[i].dead }
fn set_policy(e: &mut Engine, c: &str, p: &str, v: f64) { let i = data().policy(p).i(); e.world.country_mut(id(c)).policies[i] = v; }

#[test]
fn a_contagious_disease_travels_the_world_and_closed_borders_only_delay_it() {
    let run = |shut: bool| {
        let mut e = engine(11);
        let i = outbreak(&mut e, "influenza", "CHN-GD");
        let mut when = (None, None);
        for m in 0..30 {
            if shut { for c in &mut e.world.countries { c.society.response.borders = 0.95; } }
            months(&mut e, 1);
            let big = |k: &str| hit(&e, i, k) > 0.01 * e.world.country(id(k)).population();
            if when.0.is_none() && big("DEU") { when.0 = Some(m); }
            if when.1.is_none() && big("BRA") { when.1 = Some(m); }
        }
        (when, e.world.plagues.list[i].reached.len(), dead(&e, i))
    };
    let (open, free_n, free_dead) = run(false);
    let (shut, shut_n, shut_dead) = run(true);
    println!("otwarte granice: DEU {:?} BRA {:?}, państwa {free_n}, zgony {free_dead:.0} tys.", open.0, open.1);
    println!("zamknięte granice: DEU {:?} BRA {:?}, państwa {shut_n}, zgony {shut_dead:.0} tys.", shut.0, shut.1);
    assert!(free_n > 150 && open.0.is_some() && open.1.is_some());
    assert!(shut.0.unwrap_or(99) > open.0.unwrap() && shut_n > 60, "zamknięcie granic ma opóźniać, nie zatrzymywać");
    assert!(shut_dead < free_dead * 1.3, "samo zamknięcie granic nie ratuje: {shut_dead} {free_dead}");
}

#[test]
fn lockdown_saves_lives_costs_activity_and_drags_down_trust() {
    let run = |lock: f64, cut: u32| {
        let mut e = engine(12);
        let i = outbreak(&mut e, "coronavirus", "FRA-IDF");
        let mut low: f64 = 1.0;
        let mut peak: f64 = 0.0;
        let mut when_peak = 0;
        let mut early: f64 = 1.0;
        let mut since = 0;
        for m in 0..30 {
            let open = e.world.plagues.list[i].known.is_some();
            let q = &mut e.world.country_mut(id("FRA")).society.response;
            if open && since < cut { q.lockdown = lock; q.masks = lock; since += 1; } else { q.lockdown = 0.0; q.masks = 0.0; }
            months(&mut e, 1);
            let c = e.world.country(id("FRA"));
            low = low.min(c.society.response.activity);
            if c.society.response.dead > peak { peak = c.society.response.dead; when_peak = m; }
            if since > 0 && since <= 3 { early = early.min(c.society.response.activity); }
        }
        let c = e.world.country(id("FRA"));
        (e.world.plagues.list[i].spots.iter().enumerate().filter(|(k, _)| e.world.region_loc[*k].0 == id("FRA")).map(|(_, s)| s.dead).sum::<f64>(), low, c.society.trust, c.society.response.fatigue, when_peak, early)
    };
    let free = run(0.0, 0);
    let short = run(0.8, 4);
    let long = run(0.8, 28);
    println!("bez lockdownu {free:?}\nkrótki {short:?}\ndługi {long:?}");
    assert!(long.0 < free.0 * 0.85, "długie obostrzenia mają ratować życie: {} {}", long.0, free.0);
    assert!(short.4 > free.4, "krótki lockdown ma przesunąć szczyt zgonów: {} {}", short.4, free.4);
    assert!(short.5 < free.5 - 0.08 && free.5 > 0.9, "lockdown ma kosztować aktywność: {short:?} {free:?}");
    assert!(long.2 < short.2 - 0.01 && long.3 > 0.5);
}

#[test]
fn vaccination_ends_the_wave_and_weak_health_care_dies_more() {
    let mut e = engine(13);
    let i = outbreak(&mut e, "coronavirus", "IND-MH");
    for m in 0..26 {
        months(&mut e, 1);
        if m == 6 { for c in &mut e.world.countries { c.society.response.research = 0.001; } }
    }
    let g = &e.world.plagues.list[i];
    let dosed = e.world.countries.iter().map(|c| c.society.response.dosed * c.population()).sum::<f64>() / e.world.countries.iter().map(|c| c.population()).sum::<f64>();
    println!("szczepionka {:?}, zaszczepieni {:.2}, szczyt {:.1}, teraz {:.1}", g.vaccine, dosed, g.peak, g.killed);
    assert!(g.vaccine.is_some() && dosed > 0.1);
    assert!(g.killed < g.peak * 0.5 || g.over.is_some());
    let one = |health: f64| {
        let mut x = engine(13);
        let j = outbreak(&mut x, "coronavirus", "BRA-SP");
        for c in &mut x.world.countries { c.society.health = health; }
        for _ in 0..14 { for c in &mut x.world.countries { c.society.health = health; } months(&mut x, 1); }
        let g = &x.world.plagues.list[j];
        g.dead / g.cases.max(1e-9)
    };
    let (good, bad) = (one(0.92), one(0.3));
    println!("zgony na zakażenie: sprawna ochrona zdrowia {good:.4}, słaba {bad:.4}");
    assert!(bad > good * 1.3, "{bad} {good}");
}

#[test]
fn ai_reacts_to_an_epidemic_and_saving_measures_survives_a_save() {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(ni_nations::Strategist), 14, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.tech.level.insert("biotech".into(), 2019.0); }
    e.world.plagues.calm = true;
    let i = outbreak(&mut e, "coronavirus", "ITA-LOM");
    months(&mut e, 14);
    let acting = e.world.countries.iter().filter(|c| c.society.response.lockdown + c.society.response.borders + c.society.response.testing > 0.2).count();
    let hard: Vec<&str> = e.world.countries.iter().filter(|c| c.society.response.lockdown > 0.3).map(|c| c.iso3.as_str()).take(8).collect();
    println!("reagujące państwa {acting}, twarde lockdowny {hard:?}, zgony {:.0} tys.", dead(&e, i));
    assert!(acting > 8, "{acting}");
    let bytes = e.save().unwrap();
    let back = Engine::load(data(), vec![Box::new(SocietySystem)], Box::new(Idle), &bytes).unwrap();
    assert_eq!(back.world.plagues.list.len(), e.world.plagues.list.len());
    assert!((back.world.plagues.list[i].cases - e.world.plagues.list[i].cases).abs() < 1e-9);
    assert_eq!(back.world.country(id("ITA")).society.response.lockdown, e.world.country(id("ITA")).society.response.lockdown);
}

#[test]
fn hiding_the_data_can_be_exposed_and_texts_exist() {
    let mut e = engine(15);
    let i = outbreak(&mut e, "filovirus", "COD-00");
    set_policy(&mut e, "COD", "press_freedom", 0.8);
    for _ in 0..24 { e.world.country_mut(id("COD")).society.response.secrecy = 0.8; months(&mut e, 1); }
    println!("ujawnione {}, znane od {:?}", e.world.events.iter().filter(|x| x.key == "plague.hidden_exposed").count(), e.world.plagues.list[i].known);
    let d = data();
    for x in &e.world.events { assert!(d.has_text(&format!("event.{}.title", x.key)) && d.has_text(&format!("event.{}.body", x.key)), "{}", x.key); }
    for k in ["plague.alarm", "plague.leak", "plague.known", "plague.variant", "plague.variant_worse", "plague.vaccine", "plague.over", "plague.endemic", "plague.hidden_exposed", "plague.lab_exposed", "plague.overload", "plague.protest", "plague.doubt", "plague.lifted", "plague.shared", "ills.addiction", "ills.resistance", "ills.elder"] { assert!(d.has_text(&format!("event.{k}.title")) && d.has_text(&format!("event.{k}.body")), "{k}"); }
    let q = e.query(Viewer { country: Some(id("POL")), omniscient: false }, "society.health", &json!({})).unwrap();
    assert!(q["plagues"].as_array().unwrap().len() <= 1 && q["ills"]["addiction"].is_number());
}

#[test]
fn an_epidemic_appears_on_its_own_but_not_too_often() {
    let mut e = engine(16);
    e.world.plagues.calm = false;
    let mut seen = vec![];
    for y in 0..30 {
        months(&mut e, 12);
        for g in &e.world.plagues.list { if g.since.year() == e.world.date.year() - 1 { seen.push((g.name.clone(), g.kind.clone(), g.lab, g.reached.len(), (g.dead * 1000.0).round(), y)); } }
    }
    let big = seen.iter().filter(|x| x.3 > 40 && x.4 > 1e6).count();
    println!("w 30 lat chorób {}, globalnych {big}: {:?}", seen.len(), seen.iter().take(12).collect::<Vec<_>>());
    assert!((1..12).contains(&seen.len()), "{}", seen.len());
    assert!(big <= 5, "{big}");
    let worst = e.world.plagues.list.iter().map(|g| g.dead * 1000.0).fold(0.0, f64::max);
    println!("najgorsza epidemia zabiła {worst:.0} osób");
    assert!(worst < 3.5e8, "{worst}");
}

#[test]
fn repeated_runs_with_one_seed_give_one_result() {
    let go = || { let mut e = engine(17); e.world.plagues.calm = false; outbreak(&mut e, "influenza", "USA-NY"); months(&mut e, 24); (e.fingerprint(), e.world.plagues.list.iter().map(|g| g.dead).sum::<f64>()) };
    assert_eq!(go(), go());
}
