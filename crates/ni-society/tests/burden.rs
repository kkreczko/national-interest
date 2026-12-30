use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } }
    e.world.plagues.calm = true;
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn c<'a>(e: &'a Engine, k: &str) -> &'a Country { e.world.country(id(k)) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn years(e: &mut Engine, n: u32, mut f: impl FnMut(&mut World)) { for _ in 0..n * 12 { f(&mut e.world); e.step_month(&[]); } }
fn per(e: &Engine, k: &str, q: usize) -> f64 { c(e, k).society.ills.body.dead[q] / c(e, k).population() * 1e5 }

#[test]
fn the_start_agrees_with_the_record() {
    let mut e = engine(1);
    let d = data();
    months(&mut e, 1);
    let mut worst: Vec<(f64, String)> = vec![];
    for x in e.world.countries.iter().filter(|x| x.population() > 1000.0) {
        let b = &x.society.ills.body;
        let life = d.countries[x.id.i()].ind("life_exp");
        worst.push(((b.life0 - life).abs(), x.iso3.clone()));
        let all: f64 = b.dead.iter().sum();
        assert!((b.dead[4] / all - b.fact("comm")).abs() < 0.08, "{} infections {:.2} against {:.2}", x.iso3, b.dead[4] / all, b.fact("comm"));
        assert!((b.dead[7] / all - b.fact("injury")).abs() < 0.05, "{} injuries {:.2} against {:.2}", x.iso3, b.dead[7] / all, b.fact("injury"));
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("the largest gaps in life expectancy: {:?}", &worst[..4]);
    assert!(worst[0].0 < 0.5, "{:?}", worst[0]);
    println!("heart disease per 100k: POL {:.0} NGA {:.0}, infections: POL {:.0} NGA {:.0}", per(&e, "POL", 0), per(&e, "NGA", 0), per(&e, "POL", 4), per(&e, "NGA", 4));
    assert!(per(&e, "NGA", 4) > 4.0 * per(&e, "POL", 4) && per(&e, "POL", 0) > 2.0 * per(&e, "NGA", 0));
}

#[test]
fn lost_jobs_bring_depression_and_suicide_after_a_delay() {
    let run = |up: f64, safe: Option<f64>| {
        let mut e = engine(2);
        months(&mut e, 2);
        let k = id("ESP");
        if let Some(v) = safe { let i = data().policy("unemployment_benefit").i(); e.world.country_mut(k).policies[i] = v; e.world.country_mut(k).society.ills.body.start.insert("safety".into(), v); }
        let base = e.world.country(k).econ.m.unemployment;
        let at = |e: &Engine| { let b = &c(e, "ESP").society.ills.body; (b.suicides / c(e, "ESP").population() * 1e5, b.mind[0]) };
        let mut path = vec![];
        for m in 0..60 { e.world.country_mut(k).econ.m.unemployment = base + up; months(&mut e, 1); if matches!(m, 0 | 23 | 59) { path.push(at(&e)); } }
        path
    };
    let (calm, bad) = (run(0.0, None), run(0.08, None));
    let rise = |i: usize| (bad[i].0 / calm[i].0 - 1.0) / 8.0;
    println!("suicides per point of unemployment: first month {:.3}, two years {:.3}, five years {:.3}; workers' depression {:.3} against {:.3}", rise(0), rise(1), rise(2), bad[1].1, calm[1].1);
    assert!(rise(0) < 0.5 * rise(1), "the harm comes with a delay");
    assert!((0.004..0.03).contains(&rise(1)), "{}", rise(1));
    assert!(bad[1].1 > calm[1].1 * 1.05);
    let (poor, safe) = (run(0.08, Some(0.05)), run(0.08, Some(0.8)));
    println!("depression of workers after two years: weak safety net {:.3}, strong {:.3}", poor[1].1, safe[1].1);
    assert!(poor[1].1 > safe[1].1);
}

#[test]
fn habits_air_and_care_change_deaths_only_slowly() {
    let mut calm = engine(3);
    let mut e = engine(3);
    for x in [&mut calm, &mut e] { months(x, 2); }
    let k = id("POL");
    years(&mut e, 2, |w| { w.country_mut(k).institutions.effects.insert("smoke".into(), -0.5); });
    years(&mut calm, 2, |_| {});
    let short = per(&calm, "POL", 1) / per(&e, "POL", 1) - 1.0;
    years(&mut e, 18, |w| { w.country_mut(k).institutions.effects.insert("smoke".into(), -0.5); });
    years(&mut calm, 18, |_| {});
    let long = per(&calm, "POL", 1) / per(&e, "POL", 1) - 1.0;
    println!("half the smoking, fewer cancer deaths: two years {short:.3}, twenty years {long:.3}, life {:.2} against {:.2}", c(&e, "POL").society.ills.body.life, c(&calm, "POL").society.ills.body.life);
    assert!(short < 0.02 && long > 0.04);
    assert!(c(&e, "POL").society.ills.body.life > c(&calm, "POL").society.ills.body.life + 0.4);
}

#[test]
fn students_without_money_of_their_own_eat_at_the_table_of_their_families() {
    let (k, s) = (id("KEN"), GroupKind::Students.i());
    let mut e = engine(4);
    for r in &mut e.world.country_mut(k).regions { for (n, g) in r.groups.iter_mut().enumerate() { g.income = if n == s { 1e-4 } else { 1.0 + n as f64 }; } }
    months(&mut e, 9);
    let b = &c(&e, "KEN").society.ills.body;
    let hungry: Vec<f64> = b.floor.iter().map(|z| hunger::normal(*z)).collect();
    println!("share of the undernourished at the start by group {hungry:.2?}, in the whole country {:.2}", b.lacking0);
    assert!((hungry[s] - b.lacking0).abs() < 0.12, "{} against {}", hungry[s], b.lacking0);
    let dead = |fed: f64| {
        let mut e = engine(4);
        for r in &mut e.world.country_mut(k).regions { r.groups[s].income = 1e-4; }
        months(&mut e, 9);
        e.world.plagues.accord.members.remove(&k);
        years(&mut e, 1, |w| { for r in &mut w.country_mut(k).regions { r.econ.fed = [fed; 10]; } });
        c(&e, "KEN").society.ills.body.starved_all / c(&e, "KEN").population()
    };
    let (little, much) = (dead(0.97), dead(0.7));
    println!("dead of hunger in a year with 3% less food {:.5}, with 30% less {:.5}", little, much);
    assert!(little < 0.0005 && much > 4.0 * little);
}

#[test]
fn people_driven_from_their_fields_go_hungry_and_relief_reaches_them() {
    let k = id("COD");
    let run = |away: f64, relief: f64| {
        let mut e = engine(4);
        months(&mut e, 9);
        e.world.plagues.accord.members.remove(&k);
        years(&mut e, 1, |w| {
            let c = w.country_mut(k);
            c.society.refuge.displaced = away * c.population();
            for r in &mut c.regions { r.econ.fed = r.econ.fed0.map(|x| x * (1.0 + relief)); r.econ.own.fed = 0.7 * r.econ.fed0[GroupKind::Farmers.i()]; }
        });
        c(&e, "COD").society.ills.body.starved_all / c(&e, "COD").population()
    };
    let (home, away, helped) = (run(0.0, 0.0), run(0.1, 0.0), run(0.1, 0.25));
    println!("dead of hunger in a year: all at home {home:.6}, a tenth driven out {away:.6}, with a quarter more food bought {helped:.6}");
    assert!(away > home + 1e-5 && helped < away);
}

#[test]
fn hunger_kills_the_weakest_first_and_foreign_aid_saves_lives() {
    let k = id("ETH");
    let farmers = GroupKind::Farmers.i();
    let start = Engine::new(data(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 4, "pl");
    let harvest: Vec<f64> = c(&start, "ETH").regions.iter().map(|r| if r.econ.fed[farmers] > 0.0 { (r.econ.own.fed / r.econ.fed[farmers]).min(1.0) } else { 0.0 }).collect();
    println!("part of the plate of farmers from their own harvest, by region {harvest:.2?}");
    assert!(harvest.iter().any(|v| *v > 0.1));
    let run = |fed: f64, aid: bool| {
        let mut e = engine(4);
        months(&mut e, 9);
        let before = c(&e, "ETH").population();
        if !aid { e.world.plagues.accord.members.remove(&k); }
        years(&mut e, 1, |w| { for (r, own) in w.country_mut(k).regions.iter_mut().zip(&harvest) { r.econ.fed = [fed; 10]; r.econ.own.fed = *own; } });
        let b = c(&e, "ETH").society.ills.body.clone();
        println!("food at {fed:.2}, aid {aid}: undernourished {:.2} (usual {:.2}), dead {:.0} k of {before:.0} k, life {:.1} against {:.1}, eaten {:.0}", b.lacking, b.lacking0, b.starved_all, b.life, b.calm, b.eaten);
        (b.starved_all / before, b, c(&e, "ETH").population(), e.world.events.iter().any(|x| x.key == "hunger.famine"))
    };
    let (calm, alone, helped) = (run(1.0, true), run(0.5, false), run(0.5, true));
    assert!(calm.0 < 1e-9);
    assert!((0.0015..0.04).contains(&alone.0), "{}", alone.0);
    assert!(helped.0 < 0.75 * alone.0 && helped.1.relief > 0.0);
    assert!(alone.1.life < alone.1.calm - 1.0 && alone.1.famine.is_some() && alone.3);
    assert!(alone.2 < calm.2 - alone.1.starved_all * 0.8);
    let mut rich = engine(4);
    months(&mut rich, 9);
    let p = id("FRA");
    years(&mut rich, 1, |w| { for r in &mut w.country_mut(p).regions { r.econ.fed = [0.95; 10]; } });
    assert!(c(&rich, "FRA").society.ills.body.starved_all < 0.0005 * c(&rich, "FRA").population());
}

#[test]
fn measles_returns_when_vaccination_falls() {
    let run = |cut: f64| {
        let mut e = engine(5);
        months(&mut e, 2);
        let k = id("ITA");
        years(&mut e, 14, |w| { w.country_mut(k).institutions.effects.insert("vaccines".into(), -cut); });
        let s = &c(&e, "ITA").society.ills.known[scourge::MEASLES];
        (s.cover, e.world.events.iter().filter(|x| x.key == "disease.measles" && x.countries.contains(&k)).count())
    };
    let (good, bad) = (run(0.0), run(0.35));
    println!("measles in Italy in 14 years: coverage {:.2} epidemics {}, coverage {:.2} epidemics {}", good.0, good.1, bad.0, bad.1);
    assert!(bad.1 >= 1 && bad.1 > good.1);
}

#[test]
fn a_campaign_beats_malaria_back_and_costs_money() {
    let go = |money: f64| {
        let mut e = engine(6);
        months(&mut e, 2);
        for _ in 0..6 {
            if money > 0.0 { let k = id("UGA"); let c = Command::new(k, Source::Player, "society.disease_campaign", json!({"disease": "malaria", "budget": money})); let gov = e.world.country(k).econ.gov; e.world.country_mut(k).econ.ledger.issue(gov, 1e9, Flow::Other); e.execute(c).unwrap(); months(&mut e, 12); } else { months(&mut e, 12); }
        }
        c(&e, "UGA").society.ills.known[scourge::MALARIA].cases
    };
    let (idle, busy) = (go(0.0), go(0.005));
    println!("malaria cases in Uganda after six years: {idle:.0} k, with a campaign {busy:.0} k");
    assert!(busy < 0.75 * idle);
}

#[test]
fn the_accord_shares_doses_and_a_save_keeps_everything() {
    let mut e = engine(7);
    months(&mut e, 2);
    assert!(e.world.plagues.accord.members.len() > 150);
    let few = pact::doses(&e.world);
    e.world.plagues.accord.teeth = 0.9;
    assert!(pact::doses(&e.world) > few + 0.1);
    let bytes = e.save().unwrap();
    let mut back = Engine::load(data(), vec![Box::new(SocietySystem)], Box::new(Idle), &bytes).unwrap();
    assert_eq!(back.world.country(id("POL")).society.ills.body.life, c(&e, "POL").society.ills.body.life);
    for x in &mut back.world.countries { x.society.ills = Ills::default(); }
    back.world.plagues.accord = Default::default();
    months(&mut back, 2);
    let b = &back.world.country(id("POL")).society.ills.body;
    assert!(b.ready && (b.life - c(&e, "POL").society.ills.body.life).abs() < 2.5, "an old save gets a health model: {} {}", b.life, c(&e, "POL").society.ills.body.life);
    let q = e.query(Viewer { country: Some(id("POL")), omniscient: false }, "society.health", &json!({})).unwrap();
    assert_eq!(q["body"]["causes"].as_array().unwrap().len(), 9);
    assert_eq!(q["body"]["known"].as_array().unwrap().len(), 8);
    let d = data();
    for x in &e.world.events { assert!(d.has_text(&format!("event.{}.title", x.key)) && d.has_text(&format!("event.{}.body", x.key)), "{}", x.key); }
}
