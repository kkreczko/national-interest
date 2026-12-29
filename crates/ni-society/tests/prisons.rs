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
fn grow(before: f64, after: f64) -> f64 { after / before - 1.0 }
fn release(e: &mut Engine, k: &str, who: &str, share: f64, term: i32) { let cause = e.world.cause(None, "cause.amnesty", args! {}, false); ni_core::laws::amnesty(&mut e.world, &data(), id(k), who, share, term, cause); }

#[test]
fn the_prisons_are_known_before_the_first_month() {
    let mut e = engine(1);
    let ask = |e: &Engine, k: &str| e.query(Viewer { country: Some(id(k)), omniscient: true }, "society.prisons", &serde_json::json!({})).unwrap();
    let before: Vec<serde_json::Value> = ["POL", "USA", "BRA"].iter().map(|k| ask(&e, k)).collect();
    months(&mut e, 1);
    for (k, x) in ["POL", "USA", "BRA"].iter().zip(&before) {
        let after = ask(&e, k);
        for field in ["inmates", "capacity", "crowding", "stay", "reoffend", "entered"] {
            let (a, b) = (x[field].as_f64().unwrap_or(0.0), after[field].as_f64().unwrap());
            assert!(a > 0.0 && grow(a, b).abs() < 0.02, "{k}: {field} is {a} at the opening and {b} after a month");
        }
    }
}

#[test]
fn the_start_agrees_with_the_record_and_holds() {
    let mut e = engine(1);
    months(&mut e, 1);
    let year = e.world.date.year();
    println!("start of {year}");
    let facts: serde_json::Value = data().extra("society/prisons.json").unwrap();
    let near = facts["starts"].as_object().unwrap().keys().min_by_key(|y| (y.parse::<i32>().unwrap() - year).abs()).unwrap().clone();
    let first: Vec<(String, f64)> = e.world.countries.iter().filter(|x| x.population() > 300.0).map(|x| (x.iso3.clone(), x.society.prisons.total())).collect();
    for (k, rate) in &first {
        let Some(says) = facts["starts"][&near][k][0].as_f64() else { continue };
        let political = c(&e, k).society.prisons.held[4];
        assert!((rate - political - says).abs() < 0.03 * says + 0.5, "{k}: {rate:.0} against {says:.0}");
    }
    months(&mut e, 120);
    let mut far: Vec<(f64, String)> = first.iter().map(|(k, rate)| (grow(*rate, c(&e, k).society.prisons.total()), k.clone())).collect();
    far.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    println!("largest drift in ten calm years: {:?}", &far[..6]);
    assert!(far.iter().filter(|x| x.0.abs() > 0.35).count() < first.len() / 20, "{:?}", &far[..10]);
    months(&mut e, 360);
    let mut now: Vec<(f64, String)> = first.iter().map(|(k, rate)| (c(&e, k).society.prisons.total() / rate, k.clone())).collect();
    now.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("after forty years: lowest {:?}, highest {:?}", &now[..4], &now[now.len() - 4..]);
    assert!(now[0].0 > 0.3 && now[now.len() - 1].0 < 3.0);
}

#[test]
fn a_release_raises_crime_like_the_italian_pardon() {
    let run = |who: &str, share: f64, term: i32, k: &str| { let mut e = engine(3); months(&mut e, 6); let was = c(&e, k).society.prisons.total(); if share > 0.0 { release(&mut e, k, who, share, term); } let now = c(&e, k).society.prisons.total(); let mut path = vec![]; for _ in 0..36 { months(&mut e, 1); path.push((c(&e, k).society.crime, c(&e, k).society.prisons.total())); } (now / was, path) };
    let calm = run("all", 0.0, 0, "ITA");
    let pardon = run("all", 0.36, 0, "ITA");
    let effect = |p: &[(f64, f64)], m: usize| grow(calm.1[m].0, p[m].0);
    println!("Italy, 36% released: crime {:+.1}% in the first month, {:+.1}% after a year, {:+.1}% after three; inmates {:.2} then {:.2}", 100.0 * effect(&pardon.1, 0), 100.0 * effect(&pardon.1, 11), 100.0 * effect(&pardon.1, 35), pardon.0, pardon.1[35].1 / calm.1[35].1);
    assert!((0.05..0.16).contains(&effect(&pardon.1, 0)), "{}", effect(&pardon.1, 0));
    assert!(effect(&pardon.1, 35) < 0.6 * effect(&pardon.1, 0), "prisons fill again");
    for k in ["POL", "BRA"] {
        let (calm, all, short) = (run("all", 0.0, 0, k), run("all", 1.0, 0, k), run("all", 1.0, 12, k));
        let at = |p: &Vec<(f64, f64)>, m: usize| grow(calm.1[m].0, p[m].0);
        println!("{k}: everybody {:+.1}% and {:+.1}% after a year; sentences under a year ({:.0}% of inmates) {:+.1}% and {:+.1}%", 100.0 * at(&all.1, 0), 100.0 * at(&all.1, 11), 100.0 * (1.0 - short.0), 100.0 * at(&short.1, 0), 100.0 * at(&short.1, 11));
        assert!(at(&all.1, 0) > 2.5 * at(&short.1, 0) && at(&short.1, 0) > 0.003);
    }
}

#[test]
fn harsher_sentences_fill_the_cells_and_barely_deter() {
    let run = |up: f64, k: &str| { let mut e = engine(4); months(&mut e, 2); let i = data().policy("sentencing").i(); let v = c(&e, k).policies[i]; e.world.country_mut(id(k)).policies[i] = (v + up).min(1.0); let mut path = vec![]; for _ in 0..180 { months(&mut e, 1); let x = c(&e, k); path.push((x.society.crime, x.society.prisons.total(), x.society.prisons.cost(prison_rules(&data())), x.society.prisons.crowd())); } path };
    for k in ["POL", "FRA"] {
        let (calm, hard) = (run(0.0, k), run(0.2, k));
        for m in [11, 59, 179] { println!("{k} month {}: crime {:+.2}%, inmates {:+.1}%, cost {:+.1}%, occupancy {:.2} against {:.2}", m + 1, 100.0 * grow(calm[m].0, hard[m].0), 100.0 * grow(calm[m].1, hard[m].1), 100.0 * grow(calm[m].2, hard[m].2), hard[m].3, calm[m].3); }
        assert!(grow(calm[179].1, hard[179].1) > 0.35 && grow(calm[179].2, hard[179].2) > 0.2);
        let bend = grow(calm[179].0, hard[179].0).ln_1p() / grow(calm[179].1, hard[179].1).ln_1p();
        println!("{k}: elasticity of crime to the number of inmates {bend:.2}");
        assert!((-0.5..-0.05).contains(&bend));
    }
}

#[test]
fn full_cells_riot_and_spread_disease() {
    let mut e = engine(5);
    months(&mut e, 2);
    for k in ["POL", "ESP"] { let x = &mut e.world.country_mut(id(k)).society.prisons; x.room *= 0.4; }
    let tb = |e: &Engine| c(e, "POL").society.ills.known[scourge::TB].cases;
    let before = tb(&e);
    months(&mut e, 120);
    let mut calm = engine(5);
    months(&mut calm, 122);
    println!("riots POL {} ESP {}; tuberculosis {:.2} against {:.2} at the start and {:.2} without crowding", c(&e, "POL").society.prisons.riots, c(&e, "ESP").society.prisons.riots, tb(&e), before, tb(&calm));
    assert!(c(&e, "POL").society.prisons.riots > 0 && c(&calm, "POL").society.prisons.riots == 0);
    assert!(tb(&e) > tb(&calm));
}

#[test]
fn every_rule_of_the_prisons_has_one_mark() {
    let v = data().extra("society/prison_rules.json").unwrap();
    let mut marked: Vec<String> = vec![];
    for (mark, list) in v["sources"].as_object().unwrap() {
        assert!(["read", "fitted", "physical", "estimate"].contains(&mark.as_str()), "{mark}");
        let keys: Vec<String> = list.as_object().unwrap().keys().flat_map(|k| k.split(',').map(|k| k.trim().to_string()).collect::<Vec<_>>()).collect();
        println!("{mark}: {} rules, {} numbers", keys.len(), keys.iter().map(|k| v[k].as_array().map_or(1, Vec::len)).sum::<usize>());
        if mark != "estimate" { assert!(list.as_object().unwrap().values().all(|x| x.as_str().is_some_and(|x| !x.is_empty())), "{mark} without a source"); }
        marked.extend(keys);
    }
    let mut keys: Vec<String> = v.as_object().unwrap().keys().filter(|k| *k != "sources").cloned().collect();
    marked.sort();
    keys.sort();
    assert_eq!(marked, keys);
}

#[test]
fn who_is_released_decides_who_comes_back() {
    let run = |who: &str, k: &str| { let mut e = engine(6); months(&mut e, 3); let was = c(&e, k).society.prisons.total(); if !who.is_empty() { release(&mut e, k, who, 1.0, 0); } let out = was - c(&e, k).society.prisons.total(); let start = c(&e, k).society.prisons.back; months(&mut e, 1); let first = (c(&e, k).society.crime, c(&e, k).society.prisons.back - start); (out, first) };
    for k in ["POL", "BRA", "USA"] {
        let (_, calm) = run("", k);
        let per = |who: &str| { let (out, first) = run(who, k); (100.0 * first.1 / out, 100.0 * grow(calm.0, first.0) / out, out) };
        let (theft, drugs, violent) = (per("property"), per("drugs"), per("violent"));
        for (name, x) in [("property", theft), ("drugs", drugs), ("violent", violent)] { println!("{k}, {name}: {:.0} released of 100,000 people; for each hundred of them {:.2} return in the first month, crime {:+.1}%", x.2, x.0, 100.0 * x.1); }
        assert!(theft.0 > 1.5 * drugs.0 && theft.0 > violent.0, "{k}");
        assert!(violent.1 > drugs.1 && drugs.1 > 0.0, "{k}");
    }
}

#[test]
fn money_and_service_of_the_courts_move_the_backlog_and_the_wait() {
    let money = data().policy("spend_police").i();
    let run = |times: f64, k: &str| { let mut e = engine(7); months(&mut e, 3); let x = e.world.country_mut(id(k)); x.policies[money] *= times; months(&mut e, 24); let x = &c(&e, k).society.prisons; (x.backlog(), x.stay, x.remand() / x.total()) };
    for k in ["POL", "ITA", "BRA"] {
        let (calm, more, less) = (run(1.0, k), run(2.0, k), run(0.5, k));
        println!("{k}: backlog {:.2} months, {:.2} with twice the money, {:.2} with half; wait {:.2}, {:.2}, {:.2}; on remand {:.3}, {:.3}, {:.3}", calm.0, more.0, less.0, calm.1, more.1, less.1, calm.2, more.2, less.2);
        assert!(more.0 < calm.0 && calm.0 < less.0, "{k}: the backlog does not follow the money");
        assert!(more.1 < calm.1 && calm.1 < less.1, "{k}: the wait does not follow the backlog");
    }
}

#[test]
fn courts_rule_against_crowded_cells_only_where_they_are_free() {
    let law = data().policy("judicial_independence").i();
    let run = |free: f64, room: f64| { let mut e = engine(8); months(&mut e, 2); let x = e.world.country_mut(id("POL")); x.policies[law] = free; x.society.prisons.room *= room; months(&mut e, 48); let x = &c(&e, "POL").society.prisons; (x.rulings, x.redress, x.crowd(), x.died / x.total(), x.total()) };
    let (free, bound, calm) = (run(0.9, 0.5), run(0.2, 0.5), run(0.9, 1.0));
    println!("rulings {} {} {}; occupancy {:.2} {:.2} {:.2}; deaths a year per 1,000 {:.2} {:.2} {:.2}", free.0, bound.0, calm.0, free.2, bound.2, calm.2, 12e3 * free.3, 12e3 * bound.3, 12e3 * calm.3);
    assert!(free.0 > 0 && free.1 > 0.0 && bound.0 == 0 && calm.0 == 0);
    assert!(free.2 < bound.2, "a ruling must relieve the cells");
    assert!(free.3 > calm.3 && bound.3 > calm.3, "full cells kill");
}

#[test]
fn an_amnesty_saves_the_upkeep_but_not_the_staff() {
    let r = prison_rules(&data()).clone();
    let run = |who: &str| { let mut e = engine(9); months(&mut e, 3); if !who.is_empty() { release(&mut e, "POL", who, 1.0, 0); } months(&mut e, 1); let x = &c(&e, "POL").society.prisons; (x.total(), x.cost(&r)) };
    let (calm, all) = (run(""), run("all"));
    let (people, money) = (grow(calm.0, all.0), grow(calm.1, all.1));
    println!("inmates {:+.1}%, cost {:+.1}%", 100.0 * people, 100.0 * money);
    assert!(people < -0.8 && money < -0.2 && money > 0.6 * people);
}

#[test]
fn the_forecast_of_a_release_is_the_measured_first_month() {
    for k in ["POL", "ITA", "BRA", "USA"] {
        let mut calm = engine(10);
        months(&mut calm, 3);
        let view = calm.query(Viewer { country: Some(id(k)), omniscient: false }, "society.prisons", &serde_json::json!({})).unwrap();
        months(&mut calm, 1);
        for o in view["options"].as_array().unwrap() {
            let (who, term, says) = (o["who"].as_str().unwrap(), o["months"].as_i64().unwrap() as i32, o["crime"].as_f64().unwrap());
            if says < 0.01 { continue; }
            let mut e = engine(10);
            months(&mut e, 3);
            release(&mut e, k, who, 1.0, term);
            months(&mut e, 1);
            let is = grow(c(&calm, k).society.crime, c(&e, k).society.crime);
            println!("{k}, {who} {term}: forecast {:+.1}%, measured {:+.1}%", 100.0 * says, 100.0 * is);
            assert!((is - says).abs() < 0.12 * says + 0.003, "{k} {who} {term}");
        }
    }
}

#[test]
fn a_stay_shorter_than_a_month_is_not_a_month() {
    let d = Arc::new(GameData::load_start(&GameData::locate(), 2000).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), 1, "en");
    e.world.plagues.calm = true;
    months(&mut e, 1);
    let r = prison_rules(&d);
    let brief = |x: &Prisons| x.stay < 1.0 || (0..4).any(|k| r.brief_times() * x.term[k] < 1.0);
    let first: Vec<(CountryId, f64)> = e.world.countries.iter().filter(|c| brief(&c.society.prisons)).map(|c| (c.id, c.society.prisons.total())).collect();
    assert!(first.len() > 20, "only {} states have so short a stay", first.len());
    months(&mut e, 1);
    let mut far: Vec<(f64, &str)> = first.iter().map(|(c, was)| { let c = e.world.country(*c); (grow(*was, c.society.prisons.total()), c.iso3.as_str()) }).collect();
    far.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    println!("{} states, furthest after a month: {:?}", far.len(), &far[..5]);
    assert!(far[0].0.abs() < 0.03, "{} moves by {:.1}% in a month in which nothing happens", far[0].1, 100.0 * far[0].0);
}
