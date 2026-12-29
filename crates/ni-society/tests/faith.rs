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
fn ban(e: &mut Engine, c: &str, subject: &str) {
    let cause = e.world.cause(Some(id(c)), "cause.relief", args! {}, false);
    let since = e.world.date;
    e.world.country_mut(id(c)).measures.push(Measure { op: LawOp::Ban { subject: subject.into(), label: String::new(), on: true, penalty: Penalty::Prison, enforcement: 0.8, months: 0 }, since, until: None, cause });
}
fn at(k: &str) -> usize { faith_index(k).unwrap() }

#[test]
fn composition_covers_the_world_in_every_start_year() {
    for y in [2000, 2008, 2014, 2022, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), y).unwrap());
        let e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), 1, "pl");
        for r in e.world.countries.iter().flat_map(|c| &c.regions) {
            let f = &r.pop.faith;
            assert!((f.share.iter().sum::<f64>() - 1.0).abs() < 1e-9 && f.share.iter().all(|x| *x >= 0.0), "{}", d.regions[r.id.i()].id);
            assert!((0.0..1.0).contains(&f.practice));
        }
        let c = |k: &str| e.world.country(d.find_country(k).unwrap());
        println!("{y}: USA without religion {:.2}, practice POL {:.2} USA {:.2} TUR {:.2}", faith::flock(c("USA"))[SECULAR], faith::practice(c("POL")), faith::practice(c("USA")), faith::practice(c("TUR")));
        assert!(faith::flock(c("USA"))[SECULAR] < if y == 2000 { 0.17 } else { 0.32 });
    }
}

#[test]
fn banning_a_minority_faith_raises_tension_drives_people_out_and_sours_kin() {
    let run = |law: bool| {
        let mut e = engine(5);
        if law { ban(&mut e, "FRA", "islam"); }
        months(&mut e, 36);
        e
    };
    let (quiet, harsh) = (run(false), run(true));
    let look = |e: &Engine| { let c = e.world.country(id("FRA")); (c.society.faith.sectarian, faith::flock(c)[at("sunni")] * c.population(), faith::flock(e.world.country(id("DZA")))[SECULAR], e.world.diplomacy.score(id("FRA"), id("DZA")), e.world.diplomacy.score(id("FRA"), id("DEU")), c.society.faith.zeal[at("sunni")]) };
    let (a, b) = (look(&quiet), look(&harsh));
    println!("without a ban {a:?}\nwith a ban {b:?}");
    assert!(b.0 > a.0 + 0.05, "tensions");
    assert!(b.1 < a.1 * 0.93, "emigration");
    assert!(b.3 < a.3 - 12.0, "relations with the country of fellow believers");
    assert!((b.4 - a.4).abs() < 1.0, "other relations");
    assert!(b.5 > a.5 + 0.1, "radicalisation");
    assert!(harsh.world.events.iter().any(|x| x.key == "faith.exodus" && x.cause.is_some()));
    let total = |e: &Engine| e.world.countries.iter().map(|c| c.population()).sum::<f64>();
    assert!((total(&quiet) / total(&harsh) - 1.0).abs() < 1e-3);
}

#[test]
fn practice_falls_with_cities_and_schooling_over_decades_not_overnight() {
    let run = |modern: bool| {
        let mut e = engine(6);
        let mut path = vec![];
        for m in 0..240 {
            if modern {
                let c = e.world.country_mut(id("NGA"));
                let k = (m as f64 / 240.0).min(1.0);
                c.society.education = 0.35 + 0.4 * k;
                for r in &mut c.regions { let move_out = r.groups[GroupKind::Farmers.i()].size * 0.006; r.groups[GroupKind::Farmers.i()].size -= move_out; r.groups[GroupKind::ServiceWorkers.i()].size += move_out; }
            }
            months(&mut e, 1);
            path.push(faith::practice(e.world.country(id("NGA"))));
        }
        path
    };
    let (still, modern) = (run(false), run(true));
    let jump = modern.windows(2).map(|x| (x[1] - x[0]).abs()).fold(0.0, f64::max);
    println!("practice after 20 years: no change {:.3}, modernisation {:.3}, largest monthly jump {jump:.4}", still[239], modern[239]);
    assert!(modern[239] < still[239] - 0.05 && jump < 0.004);
    assert!((still[239] - still[0]).abs() < 0.08);
}

#[test]
fn quiet_world_keeps_faith_steady_for_twenty_years() {
    let mut e = engine(7);
    let before: Vec<(f64, f64, f64)> = e.world.countries.iter().map(|c| (faith::practice(c), c.society.faith.sectarian, faith::flock(c)[SECULAR])).collect();
    months(&mut e, 240);
    let mut worst = [(0.0, String::new()), (0.0, String::new()), (0.0, String::new())];
    for (c, b) in e.world.countries.iter().zip(before) {
        let now = (faith::practice(c), c.society.faith.sectarian, faith::flock(c)[SECULAR]);
        for (w, x) in worst.iter_mut().zip([now.0 - b.0, now.1 - b.1, now.2 - b.2]) { if x.abs() > w.0 { *w = (x.abs(), c.iso3.clone()); } }
    }
    let n = |k: &str| e.world.events.iter().filter(|x| x.key == k).count();
    println!("largest changes in 20 years: practice, tension, without religion {worst:?}; attacks {}, clashes {}, riots {}", n("faith.attack"), n("faith.clash"), n("faith.riots"));
    assert!(worst[0].0 < 0.12 && worst[1].0 < 0.12 && worst[2].0 < 0.12);
    assert!(n("faith.attack") < 1400 && n("faith.brink") == 0);
}

#[test]
fn clergy_can_be_courted_bought_and_repressed() {
    let mut e = engine(8);
    let stance = |e: &Engine| e.world.country(id("POL")).society.faith.churches[0].stance;
    let start = stance(&e);
    let act = |e: &mut Engine, how: &str, budget: f64| e.execute(Command::new(id("POL"), Source::Player, "society.clergy", json!({"faith": "catholic", "method": how, "budget": budget}))).unwrap();
    e.world.country_mut(id("POL")).econ.m.gdp = 1e6;
    act(&mut e, "fund", 0.001);
    months(&mut e, 24);
    let bought = stance(&e);
    act(&mut e, "fund", 0.0);
    act(&mut e, "repress", 0.0);
    months(&mut e, 12);
    let hurt = stance(&e);
    println!("attitude of the hierarchy: start {start:.2}, after funding {bought:.2}, after repression {hurt:.2}");
    assert!(bought > start + 0.1 && hurt < start - 0.2);
    assert!(e.execute(Command::new(id("POL"), Source::Player, "society.clergy", json!({"faith": "hindu", "method": "dialogue"}))).is_err());
}

#[test]
fn foreign_money_feeds_extremism_and_every_text_exists() {
    let mut e = engine(9);
    let zeal = |e: &Engine| e.world.country(id("LBN")).society.faith.zeal[at("shia")];
    let start = zeal(&e);
    e.world.country_mut(id("LBN")).econ.m.gdp = 2e4;
    e.world.country_mut(id("IRN")).econ.m.gdp = 4e5;
    e.world.country_mut(id("IRN")).services.points = 50.0;
    e.execute(Command::new(id("IRN"), Source::Player, "society.sponsor", json!({"country": EntityRef::Country(id("LBN")), "faith": "shia", "budget": 0.0002}))).unwrap();
    months(&mut e, 10);
    assert!(zeal(&e) > start + 0.05, "{} {start}", zeal(&e));
    let d = data();
    for x in &e.world.events { assert!(d.has_text(&format!("event.{}.title", x.key)) && d.has_text(&format!("event.{}.body", x.key)), "{}", x.key); }
    for k in ["incidents", "riots", "violence", "clash", "brink", "attack", "clergy_protest", "believers_protest", "solidarity", "exodus", "sponsor", "sponsor_exposed", "clergy_dialogue", "clergy_fund", "clergy_control", "clergy_repress"] { assert!(d.has_text(&format!("event.faith.{k}.title")), "{k}"); }
    for x in FAITHS { assert!(d.has_text(&format!("faith.{x}"))); }
    let q = e.query(Viewer { country: Some(id("POL")), omniscient: false }, "society.faith", &json!({})).unwrap();
    assert!(q["faiths"].as_array().unwrap().len() > 2 && q["churches"][0]["captured"].is_number());
}

#[test]
fn a_small_host_beside_a_large_source_takes_no_more_than_it_can_hold() {
    let run = |law: bool| {
        let mut e = engine(5);
        let start: f64 = e.world.countries.iter().map(|c| c.population()).sum();
        if law { ban(&mut e, "IND", "hinduism"); }
        let (mut year, mut most, mut natural) = (0.0f64, 0.0f64, 0.0f64);
        for _ in 0..144 {
            months(&mut e, 1);
            natural += e.world.countries.iter().flat_map(|c| &c.regions).map(|r| r.pop.births_y - r.pop.deaths_y).sum::<f64>() / 12.0;
            for c in e.world.countries.iter().filter(|c| c.alive()) {
                let r = &c.society.refuge;
                year = year.max(r.year / c.population());
                most = most.max((r.guests() + r.settled) / c.population());
            }
        }
        let now: f64 = e.world.countries.iter().map(|c| c.population()).sum();
        let look = |k: &str| { let c = e.world.country(id(k)); (c.population(), c.society.refuge.settled) };
        (look("IND"), look("NPL"), year, most, (now - start - natural) / start)
    };
    let (calm, harsh) = (run(false), run(true));
    println!("without a ban {calm:?}\nwith a ban {harsh:?}");
    assert!(harsh.0.0 < calm.0.0 && harsh.1.1 > 0.1 * harsh.1.0, "nobody left for the neighbour");
    assert!(harsh.2 < 0.137 * 1.02, "{}", harsh.2);
    assert!(harsh.3 < 0.2 * 1.02, "{}", harsh.3);
    assert!((harsh.4 - calm.4).abs() < 1e-4, "people vanished or appeared: {} {}", harsh.4, calm.4);
}

#[test]
fn a_faith_that_loses_the_favour_of_the_state_but_is_not_hindered_sends_nobody_abroad() {
    let run = |favour: Option<f64>| {
        let mut e = engine(5);
        let p = data().policy("religion_state");
        months(&mut e, 1);
        if let Some(v) = favour { e.world.country_mut(id("SAU")).policies[p.i()] = v; }
        let people = |e: &Engine| e.world.countries.iter().map(|c| c.population()).sum::<f64>();
        let (start, mut natural) = (people(&e), 0.0);
        for _ in 0..24 { months(&mut e, 1); natural += e.world.countries.iter().flat_map(|c| &c.regions).map(|r| r.pop.births_y - r.pop.deaths_y).sum::<f64>() / 12.0; }
        let odd = (people(&e) - start - natural) / start;
        let c = e.world.country(id("SAU"));
        (c.society.faith.pressure[at("sunni")], c.society.faith.pressure0[at("sunni")], c.society.faith.apart[at("sunni")], odd)
    };
    let (calm, cold) = (run(None), run(Some(0.0)));
    println!("the state as it was {calm:?}, without favour {cold:?}");
    assert!(cold.0 > calm.0 + 0.11 && cold.0 < 0.1, "{cold:?}");
    assert!(cold.2 <= calm.2 + 1e-9, "{cold:?}");
    assert!((cold.3 - calm.3).abs() < 1e-4, "people vanished or appeared: {cold:?} {calm:?}");
}
