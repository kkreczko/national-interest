use ni_core::prelude::*;
use ni_state::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(StateSystem)], Box::new(Idle), seed, "en") }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn c<'a>(e: &'a Engine, k: &str) -> &'a Country { e.world.country(id(k)) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn rule(e: &mut Engine, k: &str, p: &str, v: f64) { let p = data().policy(p).i(); e.world.country_mut(id(k)).policies[p] = v; }
fn order(e: &mut Engine, k: &str, action: &str, params: Value) -> Result<Outcome, String> { e.world.country_mut(id(k)).politics.capital = 100.0; e.execute(Command::new(id(k), Source::Player, action, params)) }

#[test]
fn a_state_left_alone_keeps_its_habits() {
    let mut e = engine(1);
    let start: Vec<f64> = e.world.countries.iter().map(|x| x.bureaus.clean).collect();
    for (x, s) in e.world.countries.iter().zip(&start) { let i = data().countries[x.id.i()].ind("corruption").clamp(0.02, 0.98); assert!((s - i).abs() < 0.02, "{} {s:.3} against {i:.3}", x.iso3); }
    months(&mut e, 60);
    let moved: Vec<f64> = e.world.countries.iter().zip(&start).map(|(x, s)| (x.bureaus.clean - s).abs()).collect();
    let mean = moved.iter().sum::<f64>() / moved.len() as f64;
    println!("mean change in five years with nothing done {mean:.4}, largest {:.4}", moved.iter().copied().fold(0.0, f64::max));
    assert!(mean < 0.012, "{mean}");
}

#[test]
fn corruption_answers_to_what_the_state_does() {
    let play = |set: &[(&str, f64)]| { let mut e = engine(1); months(&mut e, 4); for (k, v) in set { rule(&mut e, "BRA", k, *v); } months(&mut e, 72); let b = c(&e, "BRA").bureaus.clone(); (b.clean, b.honest(TENDERS), b.graft, b.fair) };
    let usual = play(&[]);
    let shut = play(&[("press_freedom", 0.1), ("judicial_independence", 0.1)]);
    let open = play(&[("open_tenders", 0.95)]);
    let chase = play(&[("anticorruption", 0.95)]);
    let poor = play(&[("public_wages", 0.6)]);
    for (k, x) in [("usual", usual), ("silent press and captured courts", shut), ("open tenders", open), ("prosecution", chase), ("pay down by two fifths", poor)] { println!("{k:34} clean {:.3} contracts {:.3} lost {:.4} rule of law {:.3}", x.0, x.1, x.2, x.3); }
    assert!(shut.0 < usual.0 - 0.05 && shut.3 < usual.3 - 0.05);
    assert!(open.1 > usual.1 + 0.05 && open.2 < usual.2);
    assert!(chase.0 > usual.0 + 0.02);
    assert!(poor.0 < usual.0 - 0.005 && poor.0 > usual.0 - 0.06);
}

#[test]
fn an_affair_has_a_person_a_sum_and_an_end() {
    let mut e = engine(2);
    months(&mut e, 60);
    let all: Vec<(&Country, &Affair)> = e.world.countries.iter().flat_map(|c| c.bureaus.affairs.iter().map(move |a| (c, a))).collect();
    println!("{} affairs in five years in {} states", all.len(), e.world.countries.len());
    assert!(all.len() > 60);
    for (c, a) in &all {
        let p = e.world.person(a.who);
        assert_eq!(p.country, c.id);
        assert!(a.amount > 0.0 && p.secrets.iter().any(|s| s.key == "bribe_taken" && s.public));
        assert!(affairs::WAYS.contains(&a.by.as_str()));
    }
    let told = e.world.events.iter().filter(|x| x.key == "state.affair").count();
    assert!(told > 0);
    let free: f64 = e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) > 0.7).map(|c| c.bureaus.affairs.len() as f64 / (1.0 - c.bureaus.clean)).sum::<f64>() / e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) > 0.7).count() as f64;
    let shut: f64 = e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) < 0.3).map(|c| c.bureaus.affairs.len() as f64 / (1.0 - c.bureaus.clean)).sum::<f64>() / e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) < 0.3).count() as f64;
    println!("affairs for the same corruption: free press {free:.2}, silent press {shut:.2}");
    assert!(free > 2.0 * shut);
}

#[test]
fn an_inquiry_cleans_one_body_and_can_be_ordered_once() {
    let mut e = engine(3);
    months(&mut e, 4);
    let before = c(&e, "ROU").bureaus.honest(CUSTOMS);
    order(&mut e, "ROU", "state.inquiry", json!({"body": "customs"})).unwrap();
    assert!(order(&mut e, "ROU", "state.inquiry", json!({"body": "customs"})).unwrap_err().contains("under way"));
    assert!(order(&mut e, "ROU", "state.inquiry", json!({"body": "circus"})).is_err());
    months(&mut e, 12);
    assert!(c(&e, "ROU").bureaus.honest(CUSTOMS) > before + 0.01);
}

#[test]
fn a_save_without_the_bodies_loads() {
    let mut e = engine(4);
    months(&mut e, 2);
    for x in &mut e.world.countries { x.bureaus = Bureaus::default(); }
    let bytes = e.save().unwrap();
    let mut e = Engine::load(data(), vec![Box::new(StateSystem)], Box::new(Idle), &bytes).unwrap();
    assert!(e.world.countries.iter().all(|x| x.bureaus.ready && x.clean() > 0.0));
    months(&mut e, 5);
    assert!(!c(&e, "POL").bureaus.start.is_empty());
}

#[test]
fn every_rule_of_the_bodies_has_one_mark() {
    let v = data().extra("state/rules.json").unwrap();
    let mut marked: Vec<String> = vec![];
    for (mark, list) in v["sources"].as_object().unwrap() {
        assert!(["read", "second_hand", "fitted", "physical", "estimate"].contains(&mark.as_str()), "{mark}");
        if mark != "estimate" { assert!(list.as_object().unwrap().values().all(|x| x.as_str().is_some_and(|x| !x.is_empty())), "{mark} without a source"); }
        marked.extend(list.as_object().unwrap().keys().flat_map(|k| k.split(',').map(|k| k.trim().to_string())));
    }
    let mut keys: Vec<String> = v.as_object().unwrap().keys().filter(|k| *k != "sources").cloned().collect();
    marked.sort();
    keys.sort();
    assert_eq!(marked, keys);
}
