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
    let run = |up: f64, k: &str| { let mut e = engine(4); months(&mut e, 2); let i = data().policy("sentencing").i(); let v = c(&e, k).policies[i]; e.world.country_mut(id(k)).policies[i] = (v + up).min(1.0); let mut path = vec![]; for _ in 0..180 { months(&mut e, 1); let x = c(&e, k); path.push((x.society.crime, x.society.prisons.total(), prison::cost(&x.society.prisons, prison_rules(&data())), x.society.prisons.crowd())); } path };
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
