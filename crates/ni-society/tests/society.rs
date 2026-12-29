use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn set(e: &mut Engine, c: &str, p: &str, v: f64) { let i = data().policy(p).i(); e.world.country_mut(id(c)).policies[i] = v; }
fn mean(c: &Country, f: impl Fn(&Group) -> f64) -> f64 { let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().flat_map(|r| &r.groups) { s += f(g) * g.size; n += g.size; } s / n }

#[test]
fn population_follows_statistics() {
    let mut e = engine(1);
    let total = |e: &Engine| e.world.countries.iter().map(|c| c.population()).sum::<f64>();
    let (world, d) = (total(&e), data());
    let start: Vec<f64> = e.world.countries.iter().map(|c| c.population()).collect();
    months(&mut e, 60);
    for k in ["POL", "DEU", "USA", "JPN", "NGA", "IND"] {
        let x = &d.countries[id(k).i()];
        let expected = (x.ind("birth_rate") - x.ind("death_rate")) * 5.0 + x.ind("net_migration") / x.ind("population") * 5.0;
        let real = e.world.country(id(k)).population() / start[id(k).i()] - 1.0;
        println!("{k}: 5 years {:+.2}%, from data {:+.2}%", real * 100.0, expected * 100.0);
        assert!((real - expected).abs() < 0.02, "{k}");
    }
    let growth = (total(&e) / world).powf(0.2) - 1.0;
    assert!((0.005..0.012).contains(&growth), "world {growth}");
}

#[test]
fn quiet_year_keeps_opinion_stable() {
    let mut e = engine(2);
    let before: Vec<f64> = e.world.countries.iter().map(|c| mean(c, |g| g.approval)).collect();
    months(&mut e, 12);
    let mut worst = (0.0, "");
    for c in e.world.countries.iter().filter(|c| c.full()) {
        let now = mean(c, |g| g.approval);
        if (now - before[c.id.i()]).abs() > worst.0 { worst = ((now - before[c.id.i()]).abs(), &c.iso3); }
        if !(0.2..0.75).contains(&now) { println!("{} {now:.2} {:?}", c.iso3, c.society.drivers); }
        assert!((0.08..0.85).contains(&now), "{} {now}", c.iso3);
    }
    println!("largest change {worst:?}");
    let show: Vec<String> = ["POL", "DEU", "RUS", "USA", "FRA", "CHN", "SAU", "UKR"].iter().map(|k| { let c = e.world.country(id(k)); format!("{k} {:.2}/{:.2}/{:.2}", mean(c, |g| g.approval), mean(c, |g| g.radicalism), c.regions.iter().map(|r| r.unrest).fold(0.0, f64::max)) }).collect();
    println!("approval/radicalism/unrest: {show:?}");
    let riots = e.world.events.iter().filter(|x| x.key == "riots" || x.key == "uprising").count();
    assert!(riots < 8, "{riots}");
}

#[test]
fn raising_retirement_age_angers_workers_not_students() {
    let e = engine(3);
    let x = e.ctx().exposure(&e.world, id("POL"), &[LawOp::SetPolicy { policy: "retirement_age".into(), value: 70.0 }]);
    let hit = |g: GroupKind| x.iter().filter(|x| x.target == EntityRef::Group(id("POL"), g.i() as u8) && x.key == "why.own_interest").map(|x| x.magnitude).sum::<f64>();
    assert!(hit(GroupKind::Workers) < -0.1 && hit(GroupKind::Students) == 0.0);
}

#[test]
fn falling_incomes_bring_protests_and_calming_helps() {
    let mut e = engine(4);
    for g in e.world.country_mut(id("FRA")).regions.iter_mut().flat_map(|r| &mut r.groups) { g.income_ref = 1.0; }
    let mut calm = None;
    for m in 0..36 {
        let k = (1.0 - 0.02 * m as f64).max(0.6);
        for g in e.world.country_mut(id("FRA")).regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = k; }
        e.world.country_mut(id("FRA")).econ.m.inflation = 0.18;
        e.world.country_mut(id("FRA")).econ.m.unemployment = 0.16;
        months(&mut e, 1);
        let c = e.world.country(id("FRA"));
        if calm.is_none() { calm = c.regions.iter().find(|r| r.unrest > 0.3).map(|r| (r.id, m)); }
    }
    let c = e.world.country(id("FRA"));
    println!("approval {:.2}, radicalism {:.2}, strikes {:.2}, first revolt {calm:?}", mean(c, |g| g.approval), mean(c, |g| g.radicalism), c.society.strikes);
    let (r, _) = calm.expect("no protests despite the collapse");
    let before = e.world.region(r).unrest;
    let out = e.execute(Command::new(id("FRA"), Source::Player, "society.calm", json!({"region": EntityRef::Region(r), "method": "dialogue"}))).unwrap();
    assert!(e.world.region(r).unrest < before * 0.7);
    assert!(data().has_text(&out.key));
    let parts = e.world.country(id("FRA")).explain.sum("approval", 12);
    assert!(parts.iter().any(|p| p.key == "why.prices" || p.key == "why.income"), "{parts:?}");
}

#[test]
fn unchanged_policy_keeps_health_and_crime_where_statistics_put_them() {
    let mut e = engine(4);
    let look = |e: &Engine, k: &str| { let s = &e.world.country(id(k)).society; (s.health, s.crime) };
    let list = ["POL", "DEU", "USA", "JPN", "NGA", "IND", "BRA", "RUS"];
    let start: Vec<_> = list.iter().map(|k| look(&e, k)).collect();
    months(&mut e, 60);
    for (k, a) in list.iter().zip(&start) {
        let b = look(&e, k);
        assert!((-0.005..0.035).contains(&(b.0 - a.0)) && (b.1 - a.1).abs() < 0.03, "medicine may add up to a quarter of a year of life a year, nothing else moves: {k} {a:?} {b:?}");
    }
    let before = look(&e, "POL").0;
    set(&mut e, "POL", "spend_health", 0.08);
    months(&mut e, 60);
    let after = look(&e, "POL").0;
    assert!(after > before + 0.02, "{before} {after}");
}

#[test]
fn schools_and_campaigns_change_people_slowly() {
    let run = |spend: f64| { let mut e = engine(5); set(&mut e, "POL", "spend_education", spend); set(&mut e, "POL", "engineering_focus", 0.9); months(&mut e, 120); e.world.country(id("POL")).society.education };
    assert!(run(0.09) > run(0.02) + 0.02);
    let mut e = engine(6);
    let v = |e: &Engine| mean(e.world.country(id("POL")), |g| g.views[1]);
    let before = v(&e);
    e.execute(Command::new(id("POL"), Source::Player, "society.campaign", json!({"topic": "tolerance", "budget": 0.002}))).unwrap();
    assert!(v(&e) < before - 0.005 && v(&e) > before - 0.1);
}

#[test]
fn texts_and_repeatability() {
    let run = || { let mut e = engine(8); set(&mut e, "POL", "assembly_rights", 1.0); months(&mut e, 60); e };
    let (a, b) = (run(), run());
    assert_eq!(a.fingerprint(), b.fingerprint());
    let d = data();
    for x in &a.world.events { assert!(d.has_text(&format!("event.{}.title", x.key)) && d.has_text(&format!("event.{}.body", x.key)), "{}", x.key); }
    for x in a.actions() { assert!(d.has_text(&format!("action.{}", x.id)) && d.has_text(&format!("action.{}.desc", x.id))); }
    for c in &a.world.countries { for (k, _) in &c.society.issues { assert!(d.has_text(k), "{k}"); } for k in c.society.drivers.keys() { assert!(d.has_text(k), "{k}"); } }
    let q = a.query(Viewer { country: Some(id("POL")), omniscient: false }, "society.overview", &json!({"country": "POL"})).unwrap();
    println!("{}", serde_json::to_string(&json!({"stance": q["stance"], "issues": q["issues"], "drivers": q["drivers"]})).unwrap());
}

#[test]
fn the_same_grievance_is_felt_once_but_different_ones_add_up() {
    let shock = |causes: usize, size: f64| {
        let mut e = engine(3);
        months(&mut e, 1);
        let c = id("POL");
        let list: Vec<CauseId> = (0..causes).map(|i| e.world.cause(Some(c), "cause.law", args! {"title" => format!("law {i}")}, false)).collect();
        let start = mean(e.world.country(c), |g| g.shock);
        for _ in 0..24 { e.world.impacts.clear(); for x in &list { for g in 0..10 { e.world.impact(EntityRef::Group(c, g), size, 0.0, *x); } } months(&mut e, 1); }
        mean(e.world.country(c), |g| g.shock) - start
    };
    let (one, three, harder) = (shock(1, -0.12), shock(3, -0.12), shock(1, -0.36));
    assert!((-0.06..-0.03).contains(&one), "a constant loss does not build up from month to month: {one}");
    assert!((three / one - 3.0).abs() < 0.3 && (harder / one - 3.0).abs() < 0.3, "{one} {three} {harder}");
}

fn told(c: &Country, metric: &str, months: usize) -> f64 { c.explain.sum(metric, months).iter().map(|p| p.value).sum() }

#[test]
fn the_causes_of_trust_and_unrest_add_up_to_what_changed() {
    let mut e = engine(4);
    months(&mut e, 2);
    let look = |e: &Engine| { let c = e.world.country(id("FRA")); (c.society.trust, c.unrest()) };
    let start = look(&e);
    set(&mut e, "FRA", "judicial_independence", 0.1);
    for g in e.world.country_mut(id("FRA")).regions.iter_mut().flat_map(|r| &mut r.groups) { g.income_ref = 1.0; }
    for _ in 0..10 {
        for g in e.world.country_mut(id("FRA")).regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 0.65; }
        e.world.country_mut(id("FRA")).econ.m.inflation = 0.18;
        months(&mut e, 1);
    }
    let end = look(&e);
    let c = e.world.country(id("FRA"));
    println!("trust {start:?} to {end:?}: {:?}; unrest: {:?}", c.explain.sum("trust", 10), c.explain.sum("unrest", 10));
    assert!((told(c, "trust", 10) - (end.0 - start.0)).abs() < 1e-4 && (told(c, "unrest", 10) - (end.1 - start.1)).abs() < 1e-4);
    let part = |metric: &str, key: &str| c.explain.sum(metric, 10).iter().filter(|p| p.key == key).map(|p| p.value).sum::<f64>();
    assert!(part("trust", "why.trust.courts") < -0.01 && part("trust", "why.trust.approval") < 0.0);
    assert!(end.1 > start.1 + 0.02 && part("unrest", "why.unrest.radicalism") + part("unrest", "why.unrest.disapproval") > 0.0);
    assert!(part("unrest", "why.unrest.events").abs() < 0.3 * (end.1 - start.1));
    for p in c.explain.sum("trust", 10).iter().chain(&c.explain.sum("unrest", 10)) { assert!(data().has_text(&p.key), "{}", p.key); }
}

#[test]
fn a_protest_calmed_by_the_state_is_named_with_its_cause() {
    let mut e = engine(4);
    months(&mut e, 2);
    let r = e.world.country(id("FRA")).regions[0].id;
    let start = e.world.country(id("FRA")).unrest();
    e.world.region_mut(r).unrest = 0.6;
    let before = e.world.country(id("FRA")).unrest();
    let out = e.execute(Command::new(id("FRA"), Source::Player, "society.calm", json!({"region": EntityRef::Region(r), "method": "dialogue"}))).unwrap();
    let now = e.world.country(id("FRA")).unrest();
    months(&mut e, 1);
    let parts = e.world.country(id("FRA")).explain.sum("unrest", 1);
    let calm = parts.iter().find(|p| p.key == "why.unrest.dialogue").expect("the talks are not named");
    assert!(calm.cause.is_some() && calm.cause == out.cause && calm.value < 0.0 && calm.value > now - before, "the talks fade month by month: {parts:?}");
    assert!((told(e.world.country(id("FRA")), "unrest", 1) - (e.world.country(id("FRA")).unrest() - start)).abs() < 1e-4);
}

#[test]
fn unrest_from_outside_is_named_and_fades_in_every_state() {
    let mut e = engine(4);
    months(&mut e, 2);
    for k in ["FRA", "LUX"] {
        let r = e.world.country(id(k)).regions[0].id;
        let start = e.world.country(id(k)).unrest();
        e.world.stir(r, 0.5, "why.unrest.disaster", None);
        let hit = e.world.country(id(k)).unrest() - start;
        months(&mut e, 1);
        let part = |e: &Engine, n: usize| e.world.country(id(k)).explain.sum("unrest", n).iter().find(|p| p.key == "why.unrest.disaster").map_or(0.0, |p| p.value);
        let first = part(&e, 1);
        assert!(first > 0.6 * hit && first < hit, "{k}: {first} of {hit}");
        months(&mut e, 23);
        assert!(part(&e, 24).abs() < 0.1 * hit, "{k}: {} of {hit} is left", part(&e, 24));
        let c = e.world.country(id(k));
        assert!((told(c, "unrest", 24) - (c.unrest() - start)).abs() < 2e-4, "{k}");
    }
}
