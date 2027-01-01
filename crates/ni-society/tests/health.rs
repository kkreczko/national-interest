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
    println!("open borders: DEU {:?} BRA {:?}, countries {free_n}, deaths {free_dead:.0} k", open.0, open.1);
    println!("closed borders: DEU {:?} BRA {:?}, countries {shut_n}, deaths {shut_dead:.0} k", shut.0, shut.1);
    assert!(free_n > 150 && open.0.is_some() && open.1.is_some());
    assert!(shut.0.unwrap_or(99) > open.0.unwrap() && shut_n > 60, "closing borders should delay, not stop");
    assert!(shut_dead < free_dead * 1.3, "closing borders alone does not save: {shut_dead} {free_dead}");
}

#[test]
fn lockdown_saves_lives_costs_activity_and_drags_down_trust() {
    let run = |lock: f64, cut: u32| {
        let mut e = engine(12);
        let i = outbreak(&mut e, "coronavirus", "FRA-IDF");
        let mut low: f64 = 1.0;
        let (mut toll, mut moment) = (0.0, 0.0);
        let mut early: f64 = 1.0;
        let mut since = 0;
        for m in 0..30 {
            let open = e.world.plagues.list[i].known.is_some();
            let q = &mut e.world.country_mut(id("FRA")).society.response;
            if open && since < cut { q.lockdown = lock; q.masks = lock; since += 1; } else { q.lockdown = 0.0; q.masks = 0.0; }
            months(&mut e, 1);
            let c = e.world.country(id("FRA"));
            low = low.min(c.society.response.activity);
            toll += c.society.response.dead;
            moment += c.society.response.dead * f64::from(m);
            if since > 0 && since <= 3 { early = early.min(c.society.response.activity); }
        }
        let c = e.world.country(id("FRA"));
        (e.world.plagues.list[i].spots.iter().enumerate().filter(|(k, _)| e.world.region_loc[*k].0 == id("FRA")).map(|(_, s)| s.dead).sum::<f64>(), low, c.society.trust, c.society.response.fatigue, moment / toll, early)
    };
    let free = run(0.0, 0);
    let short = run(0.8, 4);
    let long = run(0.8, 28);
    println!("no lockdown {free:?}\nshort {short:?}\nlong {long:?}");
    assert!(long.0 < free.0 * 0.85, "long restrictions should save lives: {} {}", long.0, free.0);
    assert!(short.4 > free.4 + 0.25, "a short lockdown should delay the deaths: {} {}", short.4, free.4);
    assert!(short.5 < free.5 - 0.08 && free.5 > 0.9, "a lockdown should cost activity: {short:?} {free:?}");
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
    println!("vaccine {:?}, vaccinated {:.2}, peak {:.1}, now {:.1}", g.vaccine, dosed, g.peak, g.killed);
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
    println!("deaths per infection: good health care {good:.4}, weak {bad:.4}");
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
    println!("countries reacting {acting}, hard lockdowns {hard:?}, deaths {:.0} k", dead(&e, i));
    assert!(acting > 8, "{acting}");
    let bytes = e.save().unwrap();
    let back = Engine::load(data(), vec![Box::new(SocietySystem)], Box::new(Idle), &bytes).unwrap();
    assert_eq!(back.world.plagues.list.len(), e.world.plagues.list.len());
    assert!((back.world.plagues.list[i].cases - e.world.plagues.list[i].cases).abs() < 1e-9);
    assert_eq!(back.world.country(id("ITA")).society.response.lockdown, e.world.country(id("ITA")).society.response.lockdown);
}

#[test]
fn a_lethal_disease_far_away_closes_borders_and_not_shops() {
    let mut e = engine(14);
    let i = outbreak(&mut e, "filovirus", "COD-00");
    let origin = e.world.plagues.list[i].origin;
    let d = data();
    let near = e.world.network.edges.iter().filter_map(|x| if x.a == origin.0 { Some(x.b) } else if x.b == origin.0 { Some(x.a) } else { None }).filter(|r| (*r as usize) < e.world.region_loc.len()).map(|r| e.world.region_loc[r as usize].0).find(|c| *c != id("COD")).unwrap();
    let ctx = Ctx { data: &d, seed: 14, tick: 0, systems: &[] };
    let keys = |e: &Engine, c: CountryId| plague::candidates(&e.world, &ctx, c).into_iter().map(|x| x.key).collect::<Vec<_>>();
    let shuts = |v: &[String]| v.iter().any(|k| ["option.health_light", "option.health_medium", "option.health_hard"].contains(&k.as_str()));
    let now = e.world.date;
    e.world.plagues.list[i].known = Some(now);
    let kept = e.world.countries.len();
    e.world.plagues.list[i].knocks = vec![0.0; kept];
    e.world.plagues.list[i].knocks[near.i()] = 0.5;
    let (far, door) = (keys(&e, id("CAN")), keys(&e, near));
    println!("far {far:?}, at the border {door:?}");
    assert!(!shuts(&far) && !far.contains(&"option.health_borders".to_string()));
    assert!(!shuts(&door) && door.contains(&"option.health_borders".to_string()));
    let q = &mut e.world.country_mut(near).society.response;
    (q.borders, q.testing) = (0.5, 0.3);
    assert!(!keys(&e, near).contains(&"option.health_ease".to_string()), "a guarded border is held while the disease is at it");
    e.world.plagues.list[i].knocks[near.i()] = 0.0;
    assert!(keys(&e, near).contains(&"option.health_ease".to_string()), "and opened when it is gone");
    let people = e.world.country(id("CAN")).population();
    let sick = |e: &mut Engine, before: f64, cases: f64| { let q = &mut e.world.country_mut(id("CAN")).society.response; (q.before, q.cases, q.dead) = (before * people, cases * people, 0.45 * cases * people); };
    sick(&mut e, 1e-7, 1e-7);
    let few = keys(&e, id("CAN"));
    sick(&mut e, 1e-5, 2e-5);
    let grows = keys(&e, id("CAN"));
    sick(&mut e, 2e-5, 2e-5);
    let level = keys(&e, id("CAN"));
    println!("few at home {few:?}\ngrowing {grows:?}\nlevel {level:?}");
    assert!(!shuts(&few) && grows.contains(&"option.health_medium".to_string()) && !level.contains(&"option.health_medium".to_string()));
}

#[test]
fn vaccines_are_ordered_before_a_disease_that_will_come_and_not_against_one_that_will_not() {
    let d = data();
    let ctx = Ctx { data: &d, seed: 14, tick: 0, systems: &[] };
    let world = |kind: &str| {
        let mut e = engine(14);
        let i = outbreak(&mut e, kind, "COD-00");
        let (now, n) = (e.world.date, e.world.countries.len());
        let g = &mut e.world.plagues.list[i];
        (g.known, g.vaccine, g.knocks) = (Some(now), Some(now), vec![0.0; n]);
        (e, i)
    };
    let orders = |e: &Engine| e.world.countries.iter().filter(|c| plague::candidates(&e.world, &ctx, c.id).iter().any(|x| x.key == "option.vaccines_buy")).count();
    let (mut fever, f) = world("filovirus");
    let (mut virus, v) = world("coronavirus");
    let all = virus.world.countries.len();
    let still = [orders(&fever), orders(&virus)];
    for (e, i) in [(&mut fever, f), (&mut virus, v)] { e.world.plagues.list[i].knocks = vec![0.5; all]; }
    let coming = [orders(&fever), orders(&virus)];
    for r in &mut virus.world.plagues.list[v].spots { (r.r, r.primed) = (0.9, 0.9); }
    let immune = orders(&virus);
    println!("states of {all} that order against a fever and a coronavirus: nobody arrives {still:?}, the sick arrive {coming:?}, all are immune {immune}");
    assert!(still[0] <= 1 && still[1] <= 1, "only the state where it broke out has a reason: {still:?}");
    assert!(coming[1] > all / 2 && coming[0] < all / 10 && immune == 0, "{coming:?} {immune}");
}

#[test]
fn few_shut_down_for_a_small_outbreak_and_many_for_a_pandemic() {
    let run = |kind: &str, region: &str, n: u32, cure: bool| {
        let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(ni_nations::Strategist), 14, "pl");
        for c in &mut e.world.countries { c.politics.capital = 100.0; c.tech.level.insert("biotech".into(), 2019.0); }
        e.world.plagues.calm = true;
        let i = outbreak(&mut e, kind, region);
        let (mut shut, mut guarded, mut ordered) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        for _ in 0..n {
            if cure && let Some(g) = e.world.plagues.list.get_mut(i) && g.vaccine.is_none() { g.vaccine = g.known; }
            months(&mut e, 1);
            for c in &e.world.countries { let q = &c.society.response; if q.lockdown > 0.05 { shut.insert(c.id); } if q.borders > 0.2 { guarded.insert(c.id); } if q.orders > 0.0 { ordered.insert(c.id); } }
        }
        let g = &e.world.plagues.list[i];
        println!("{kind}: known {:?}, cases {:.0}, dead {:.0}, reached {}, shut down {}, borders guarded {}, vaccines ordered {}", g.known, g.cases * 1000.0, g.dead * 1000.0, g.reached.len(), shut.len(), guarded.len(), ordered.len());
        for c in &e.world.countries { let (sick, gone) = c.regions.iter().map(|r| &g.spots[r.id.i()]).fold((0.0, 0.0), |a, s| (a.0 + s.cases, a.1 + s.dead)); assert!(gone <= sick, "{kind} in {}: {gone} dead of {sick} cases", c.iso3); }
        assert!(g.dead < g.cases, "{kind}: {} dead of {} cases", g.dead, g.cases);
        (shut.len(), g.reached.len(), g.known.is_some(), ordered.len())
    };
    let small = run("filovirus", "COD-00", 14, false);
    let wide = run("coronavirus", "ITA-LOM", 14, false);
    assert!(small.2 && small.0 <= small.1, "a shut-down where the disease never came: {small:?}");
    assert!(wide.0 > 60, "{wide:?}");
    let (small, wide) = (run("filovirus", "COD-00", 14, true), run("coronavirus", "ITA-LOM", 14, true));
    assert!(small.3 <= small.1 && wide.3 > 60, "orders of vaccines: {small:?} {wide:?}");
}

#[test]
fn hiding_the_data_can_be_exposed_and_texts_exist() {
    let mut e = engine(15);
    let i = outbreak(&mut e, "filovirus", "COD-00");
    set_policy(&mut e, "COD", "press_freedom", 0.8);
    for _ in 0..24 { e.world.country_mut(id("COD")).society.response.secrecy = 0.8; months(&mut e, 1); }
    println!("disclosed {}, known since {:?}", e.world.events.iter().filter(|x| x.key == "plague.hidden_exposed").count(), e.world.plagues.list[i].known);
    let d = data();
    for x in &e.world.events { assert!(d.has_text(&format!("event.{}.title", x.key)) && d.has_text(&format!("event.{}.body", x.key)), "{}", x.key); }
    for k in ["plague.alarm", "plague.leak", "plague.known", "plague.variant", "plague.variant_worse", "plague.vaccine", "plague.over", "plague.endemic", "plague.hidden_exposed", "plague.lab_exposed", "plague.toll_blamed", "plague.overload", "plague.protest", "plague.doubt", "plague.lifted", "plague.shared", "ills.addiction", "ills.resistance", "ills.elder"] { assert!(d.has_text(&format!("event.{k}.title")) && d.has_text(&format!("event.{k}.body")), "{k}"); }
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
    println!("diseases in 30 years {}, global {big}: {:?}", seen.len(), seen.iter().take(12).collect::<Vec<_>>());
    assert!((1..12).contains(&seen.len()), "{}", seen.len());
    assert!(big <= 5, "{big}");
    let worst = e.world.plagues.list.iter().map(|g| g.dead * 1000.0).fold(0.0, f64::max);
    println!("the worst epidemic killed {worst:.0} people");
    assert!(worst < 3.5e8, "{worst}");
}

#[test]
fn repeated_runs_with_one_seed_give_one_result() {
    let go = || { let mut e = engine(17); e.world.plagues.calm = false; outbreak(&mut e, "influenza", "USA-NY"); months(&mut e, 24); (e.fingerprint(), e.world.plagues.list.iter().map(|g| g.dead).sum::<f64>()) };
    assert_eq!(go(), go());
}

#[test]
fn the_first_sick_are_cases_and_may_die_of_it() {
    let mut e = engine(3);
    let i = outbreak(&mut e, "filovirus", "COD-00");
    let at = e.world.plagues.list[i].origin;
    let first = e.world.plagues.list[i].spots[at.i()].i * e.world.region(at).pop.total();
    e.world.plagues.list[i].r0 = 0.0;
    months(&mut e, 1);
    let g = &e.world.plagues.list[i];
    println!("{:.1} fell ill first, {:.1} cases, {:.1} dead", first * 1000.0, g.cases * 1000.0, g.dead * 1000.0);
    assert!((g.cases / first - 1.0).abs() < 0.02 && g.dead > 0.1 * first && g.dead < g.cases, "{} {} {}", first, g.cases, g.dead);
}

#[test]
fn everyone_a_disease_kills_is_among_the_deaths() {
    let mut e = engine(11);
    let sum = |e: &Engine, f: fn(&Population) -> f64| e.world.countries.iter().flat_map(|c| &c.regions).map(|r| f(&r.pop)).sum::<f64>();
    months(&mut e, 1);
    let i = outbreak(&mut e, "influenza", "CHN-GD");
    let (start, dead0, left0) = (sum(&e, |p| p.deaths_y), sum(&e, |p| p.tally[1]), sum(&e, |p| p.killed));
    let mut told = 0.0;
    for _ in 0..30 { months(&mut e, 1); told += sum(&e, |p| p.deaths_y); }
    let end = sum(&e, |p| p.deaths_y);
    let shown = (told + 5.0 * (end - start)) / 12.0 + sum(&e, |p| p.killed) - left0;
    let (real, sick) = (sum(&e, |p| p.tally[1]) - dead0, dead(&e, i));
    println!("{shown:.1} thousand deaths shown, {real:.1} in the count of people, {sick:.1} of the disease");
    assert!(sick > 1000.0 && (shown / real - 1.0).abs() < 1e-6, "{shown} {real} {sick}");
}
