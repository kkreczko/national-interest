use ni_core::prelude::*;
use ni_server::{lab, lesson::{self, Lesson, format}, probe};
use std::{collections::BTreeSet, path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone()
}
fn world(start: i32) -> Arc<GameData> { if data().start == start { data() } else { Arc::new(GameData::load_start(&data().root, start).unwrap()) } }
fn all() -> Vec<Lesson> { lesson::shelf(&data(), None) }

#[test]
fn every_lesson_can_be_opened_and_has_both_languages() {
    let d = data();
    let files = std::fs::read_dir(d.root.join("lessons")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count();
    let list = all();
    assert_eq!(files, list.len(), "a lesson could not be read");
    for l in &list {
        l.check(&d).unwrap_or_else(|e| panic!("{}: {e}", l.id));
        for t in &l.tasks {
            for topic in t.path.iter().chain(t.figures.iter().map(|f| &f.topic)) { let topic = topic.split('/').next().unwrap(); assert!(d.has_text(&format!("concept.{topic}")), "{} {}: no concept {topic}", l.id, t.id); }
            for f in &t.figures { assert!(d.has_text(&format!("lesson.figure.{}", f.key)), "no name for the figure {}", f.key); }
            assert!(t.limits.iter().all(|i| (1..=l.limits).contains(i)) && t.debates.iter().all(|i| (1..=l.debates).contains(i)), "{} {}: a missing text of honesty", l.id, t.id);
            if let Some(b) = &t.beside {
                assert!(d.has_text(&format!("history.{}.name", b.case)));
                for x in lesson::beside(&d, l, b).unwrap() { assert!(x["points"].as_array().unwrap().len() > 1, "{} {}: the record of {} is empty in this window", l.id, t.id, x["series"]); }
            }
        }
        assert!(l.limits > 0 && l.sandbox == 3, "{}: say what the model simplifies and give three things to try", l.id);
    }
}

#[test]
fn every_series_of_the_record_names_its_source() {
    let d = data();
    let book = std::fs::read_to_string(d.root.join("SOURCES.md")).unwrap();
    for e in std::fs::read_dir(d.root.join("lessons/history")).unwrap().flatten() {
        let id = e.path().file_stem().unwrap().to_string_lossy().into_owned();
        let case = format::case(&d, &id).unwrap();
        assert_eq!(case.id, id);
        assert!(book.contains(&id), "{id} is not in SOURCES.md");
        let mut seen = BTreeSet::new();
        for s in &case.series {
            assert!(seen.insert(s.id.clone()) && format::month(&s.from).is_some() && s.every > 0 && s.values.iter().flatten().count() > 1, "{id} {}", s.id);
            assert!(!s.source.is_empty() && s.address.starts_with("https://") && !s.code.is_empty() && s.fetched.len() == 10, "{id} {}: source", s.id);
            assert!(d.has_text(&format!("history.{id}.{}", s.id)), "{id} {}: no name in both languages", s.id);
        }
    }
}

#[test]
fn figures_of_the_lessons_exist_in_the_simulation() {
    let mut worlds = std::collections::BTreeMap::new();
    for l in all() {
        let e = worlds.entry(l.start).or_insert_with(|| ni_server::new_engine(world(l.start), 1, "en"));
        let d = e.data.clone();
        let c = d.find_country(&l.country).unwrap();
        let known = probe::figures(e, c);
        let own: Vec<&str> = ni_core::engine::metrics(e.world.country(c)).iter().map(|x| x.0).collect();
        for f in l.tasks.iter().flat_map(|t| &t.figures) { assert!(known.contains_key(&f.key) || own.contains(&f.key.as_str()) || f.key.starts_with("good.") && probe::pick(e, c, std::slice::from_ref(&f.key))[&f.key] > 0.0, "{}: no figure {}", l.id, f.key); }
    }
}

fn shift<T: serde::Serialize + serde::de::DeserializeOwned>(x: &T, from: &str, to: &str) -> T { serde_json::from_str(&serde_json::to_string(x).unwrap().replace(&format!("\"{from}\""), &format!("\"{to}\""))).unwrap() }
fn play(id: &str, countries: [&str; 2], months: u32, keep: &[usize]) -> lab::Report { played(id, None, countries, months, keep) }
fn played(id: &str, seed: Option<u64>, countries: [&str; 2], months: u32, keep: &[usize]) -> lab::Report {
    let mut l = all().into_iter().find(|l| l.id == id).unwrap();
    l.seed = seed.unwrap_or(l.seed);
    let at = |s: &lab::Step| lab::Step { country: s.country.clone().or(Some(l.country.clone())), ..s.clone() };
    let both = |steps: &[lab::Step]| -> Vec<lab::Step> { countries.iter().flat_map(|c| steps.iter().map(|s| shift(&at(s), &l.country, c))).collect() };
    let d = world(l.start);
    let e = lesson::prepare(&Lesson { setup: both(&l.setup), ..l.clone() }, d.clone(), "en", |_, _, _| {}).unwrap();
    let mut p = lesson::plan(&l, &d, &l.tasks[0], None, &[], "en", "test".into());
    p.branches = keep.iter().map(|i| { let b = &p.branches[*i]; lab::Branch { steps: both(&b.steps), ..b.clone() } }).collect();
    p.countries = countries.map(String::from).to_vec();
    p.years = months / 12;
    p.runs = 1;
    let r = lab::execute(d, &Engine::pack(&e.raw().unwrap()).unwrap(), e.world.date, &p, || true, |_, _, _| {}).unwrap();
    for x in &r.runs { assert!(x.refused.is_empty(), "{id}: {:?}", x.refused); }
    r
}
fn moved(r: &lab::Report, country: &str, branch: usize, key: &str) -> f64 {
    let last = |b: usize| *r.runs.iter().find(|x| x.branch == b).unwrap().series[country][key].last().unwrap();
    last(branch) - last(0)
}

#[test]
fn money_for_the_budget_raises_prices_more_than_a_swap_for_bonds() {
    let states = ["JPN", "TUR"];
    let r = play("printing_money", states, 12, &[0, 2, 3]);
    for country in states {
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        assert!(of(1, "inflation") > 0.03, "{country}: printed {}", of(1, "inflation"));
        assert!(of(1, "inflation") > 2.0 * of(2, "inflation"), "{country}: printed {} bonds {}", of(1, "inflation"), of(2, "inflation"));
        assert!(of(1, "core.expected_inflation") > 0.015 && of(1, "fx") > 0.02, "{country}: expected {} dollar {}", of(1, "core.expected_inflation"), of(1, "fx"));
        assert!(of(2, "core.central_bank_bonds") > 0.05, "{country}: bonds {}", of(2, "core.central_bank_bonds"));
    }
}

#[test]
fn a_high_rate_costs_jobs_first_and_holds_prices() {
    let states = ["USA", "POL"];
    let r = play("stopping_inflation", states, 12, &[0, 1, 2]);
    for country in states {
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        assert!(of(1, "inflation").abs() < 0.003 && of(1, "unemployment").abs() < 0.003, "{country}: placebo");
        assert!(of(2, "unemployment") > 0.01, "{country}: jobs {}", of(2, "unemployment"));
        assert!(of(2, "inflation") < -0.008, "{country}: prices {}", of(2, "inflation"));
        assert!(of(2, "economy.housing.price") < 0.0, "{country}: homes {}", of(2, "economy.housing.price"));
    }
}

#[test]
fn leaving_a_rate_that_is_too_strong_brings_jobs_and_dearer_imports() {
    let states = ["SWE", "HUN"];
    let games: Vec<lab::Report> = std::thread::scope(|s| [1, 2, 3].map(|seed| s.spawn(move || played("fixed_rate", Some(seed), states, 24, &[0, 2]))).map(|r| r.join().unwrap()).into());
    for (game, r) in games.iter().enumerate() {
        for country in states {
            let of = |key: &str| moved(r, country, 1, key);
            let told = format!("{country} in game {}", game + 1);
            println!("{told}: dollar {:+.4} jobs {:+.4} rate {:+.4} prices {:+.4}", of("fx"), of("unemployment"), of("policy_rate"), of("inflation"));
            assert!(of("unemployment") < -0.01, "{told}: jobs {}", of("unemployment"));
            assert!(of("policy_rate") < -0.01 && of("fx") > 0.03, "{told}: rate {} dollar {}", of("policy_rate"), of("fx"));
            assert!(of("inflation") > 0.01, "{told}: prices {}", of("inflation"));
        }
    }
}

#[test]
fn a_rescue_of_the_banks_keeps_credit_and_jobs() {
    let states = ["USA", "GBR"];
    let r = play("bank_run", states, 12, &[0, 2]);
    for country in states {
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        assert!(of(1, "core.credit") > 0.1, "{country}: credit {}", of(1, "core.credit"));
        assert!(of(1, "unemployment") < -0.004, "{country}: jobs {}", of(1, "unemployment"));
    }
}

#[test]
fn a_tariff_is_paid_by_the_buyers_at_home() {
    let states = ["USA", "BRA"];
    let r = play("tariffs", states, 12, &[0, 1, 2, 3]);
    for country in states {
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        let level = |key: &str| r.runs[0].series[country][key].last().unwrap();
        let part = |b: usize, key: &str| of(b, key) / level(key);
        assert!(part(1, "core.prices").abs() < 0.002, "{country}: placebo");
        assert!(part(2, "good.appliances.price") > 0.02 && of(2, "good.appliances.import_share") < 0.0, "{country}: appliances {} imports {}", part(2, "good.appliances.price"), of(2, "good.appliances.import_share"));
        assert!(part(3, "core.prices") > 0.01 && part(3, "core.real_wage") < -0.003, "{country}: prices {} wages {}", part(3, "core.prices"), part(3, "core.real_wage"));
        assert!(part(2, "core.prices") < 0.5 * part(3, "core.prices"), "{country}: one good costs less than all");
    }
}

#[test]
fn branches_counted_early_are_not_counted_again() {
    let step = |v: Value| lab::Step { action: "economy.print_money".into(), params: v, after: 0, country: Some("JPN".into()) };
    let branch = |name: &str, steps: Vec<lab::Step>| lab::Branch { name: name.into(), steps, ..Default::default() };
    let plan = |branches: Vec<lab::Branch>| lab::Plan { name: "p".into(), years: 1, runs: 1, branches, ..Default::default() };
    let run = |branch: usize, seconds: f64| lab::Run { branch, seed: 1, series: Default::default(), events: vec![], refused: vec![], decisions: vec![], seconds };
    let report = |plan: lab::Plan, runs: Vec<lab::Run>| lab::Report { plan, start: 0, months: 12, runs, cancelled: false };
    let early = report(plan(vec![branch("nothing", vec![]), branch("twelve", vec![step(json!({"amount": 0.2, "months": 12}))]), branch("small", vec![step(json!({"amount": 0.1}))])]), vec![run(0, 10.0), run(1, 11.0), run(2, 12.0)]);
    let usual = plan(vec![branch("nothing", vec![]), branch("mine", vec![step(json!({"amount": 0.2, "months": 12.0}))]), branch("small", vec![step(json!({"amount": 0.1}))])]);
    let r = lesson::finish(&usual, &early, |_| panic!("nothing was left to count")).unwrap();
    assert_eq!(r.runs.iter().map(|x| (x.branch, x.seconds)).collect::<Vec<_>>(), [(0, 10.0), (1, 11.0), (2, 12.0)]);
    let own = plan(vec![branch("nothing", vec![]), branch("mine", vec![step(json!({"amount": 0.05}))]), branch("small", vec![step(json!({"amount": 0.1}))])]);
    let r = lesson::finish(&own, &early, |rest| { assert_eq!(rest.branches.len(), 1); Ok(report(rest.clone(), vec![run(0, 99.0)])) }).unwrap();
    assert_eq!(r.runs.iter().map(|x| (x.branch, x.seconds)).collect::<Vec<_>>(), [(0, 10.0), (2, 12.0), (1, 99.0)]);
    assert_eq!(r.plan.branches[1].name, "mine");
}

#[test]
fn a_replay_may_leave_a_fixed_rate_like_the_player() {
    let d = data();
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    let c = e.world.country_ids().find(|c| { let x = e.world.country(*c); x.full() && x.econ.x.cur.regime == FxRegime::Peg && x.econ.x.cur.threat < 0.5 }).unwrap();
    let step = lab::Step { action: "economy.currency_regime".into(), params: json!({"regime": "float"}), after: 0, country: Some(d.countries[c.i()].iso3.clone()) };
    e.world.country_mut(c).controller = Controller::Algorithm;
    lab::perform(&mut e, &step).unwrap();
    assert!(e.world.country(c).controller == Controller::Algorithm && e.world.country(c).econ.x.cur.moving.is_some());
}

#[test]
fn time_in_a_lesson_is_not_stopped_and_leaves_no_saves() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lesson-{}", std::process::id()));
    let s = ni_server::game::Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let ask = |method: &str, p: Value| ni_server::views::handle(&s, 0, method, &p).unwrap();
    ask("lesson.open", json!({"id": "printing_money", "lang": "en"}));
    let since = s.with(|g| Ok(g.engine.world.date.0)).unwrap();
    ask("action.execute", json!({"action": "economy.print_money", "params": {"amount": 0.2}}));
    ask("lesson.run", json!({"choice": "print"}));
    lab::cancel(&s);
    let began = std::time::Instant::now();
    while s.busy() || s.with(|g| Ok(g.engine.world.date.0)).unwrap() < since + 12 { assert!(began.elapsed().as_secs() < 240, "the year did not pass"); std::thread::sleep(std::time::Duration::from_millis(100)); }
    ask("lesson.leave", json!({}));
    assert_eq!(s.with(|g| Ok(g.engine.world.date.0)).unwrap(), since + 12);
    let kept = std::fs::read_dir(dir.join("saves")).into_iter().flatten().flatten().filter(|e| e.path().is_file()).count();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(kept, 0, "a lesson was saved");
}
