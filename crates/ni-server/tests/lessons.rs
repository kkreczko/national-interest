use ni_core::prelude::*;
use ni_server::{lab, lesson::{self, Lesson, format}, probe};
use std::{collections::BTreeSet, path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone()
}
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
            for topic in t.path.iter().chain(t.figures.iter().map(|f| &f.topic)) { assert!(d.has_text(&format!("concept.{topic}")), "{} {}: no concept {topic}", l.id, t.id); }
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
    let d = data();
    let e = ni_server::new_engine(d.clone(), 1, "en");
    for l in all() {
        let c = d.find_country(&l.country).unwrap();
        let known = probe::figures(&e, c);
        let own: Vec<&str> = ni_core::engine::metrics(e.world.country(c)).iter().map(|x| x.0).collect();
        for f in l.tasks.iter().flat_map(|t| &t.figures) { assert!(known.contains_key(&f.key) || own.contains(&f.key.as_str()), "{}: no figure {}", l.id, f.key); }
    }
}

fn play(id: &str, country: &str, task: usize) -> lab::Report {
    let l = all().into_iter().find(|l| l.id == id).unwrap();
    let moved = serde_json::to_string(&l.setup).unwrap().replace(&format!("\"{}\"", l.country), &format!("\"{country}\""));
    let l = Lesson { country: country.into(), setup: serde_json::from_str(&moved).unwrap(), ..l };
    let d = data();
    let e = lesson::prepare(&l, d.clone(), "en", |_, _| {}).unwrap();
    let mut p = lesson::plan(&l, &d, &l.tasks[task], None, &[], "en", "test".into());
    p.runs = 1;
    let r = lab::execute(d, &Engine::pack(&e.raw().unwrap()).unwrap(), e.world.date, &p, || true, |_, _, _| {}).unwrap();
    for x in &r.runs { assert!(x.refused.is_empty(), "{id} {country}: {:?}", x.refused); }
    r
}
fn moved(r: &lab::Report, country: &str, branch: usize, key: &str) -> f64 {
    let last = |b: usize| *r.runs.iter().find(|x| x.branch == b).unwrap().series[country][key].last().unwrap();
    last(branch) - last(0)
}

#[test]
fn money_for_the_budget_raises_prices_more_than_a_swap_for_bonds() {
    for country in ["JPN", "TUR"] {
        let r = play("printing_money", country, 0);
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        assert!(of(1, "inflation").abs() < 0.005, "{country}: placebo {}", of(1, "inflation"));
        assert!(of(2, "inflation") > 0.03, "{country}: printed {}", of(2, "inflation"));
        assert!(of(2, "inflation") > 2.0 * of(3, "inflation"), "{country}: printed {} bonds {}", of(2, "inflation"), of(3, "inflation"));
        assert!(of(2, "core.expected_inflation") > 0.015 && of(2, "fx") > 0.02, "{country}: expected {} dollar {}", of(2, "core.expected_inflation"), of(2, "fx"));
        assert!(of(3, "core.central_bank_bonds") > 0.05, "{country}: bonds {}", of(3, "core.central_bank_bonds"));
    }
}

#[test]
fn a_high_rate_costs_jobs_first_and_holds_prices() {
    for country in ["USA", "POL"] {
        let r = play("stopping_inflation", country, 0);
        let of = |b: usize, key: &str| moved(&r, country, b, key);
        assert!(of(1, "inflation").abs() < 0.003 && of(1, "unemployment").abs() < 0.003, "{country}: placebo");
        assert!(of(2, "unemployment") > 0.01, "{country}: jobs {}", of(2, "unemployment"));
        assert!(of(3, "inflation") - of(2, "inflation") > 0.008, "{country}: easy {} hard {}", of(3, "inflation"), of(2, "inflation"));
        assert!(of(2, "economy.housing.price") < of(3, "economy.housing.price"), "{country}: homes");
    }
}

#[test]
fn branches_counted_early_are_not_counted_again() {
    let step = |v: Value| lab::Step { action: "economy.print_money".into(), params: v, after: 0, country: Some("JPN".into()) };
    let branch = |name: &str, steps: Vec<lab::Step>| lab::Branch { name: name.into(), steps, ..Default::default() };
    let plan = |branches: Vec<lab::Branch>| lab::Plan { name: "p".into(), years: 1, runs: 1, branches, ..Default::default() };
    let run = |branch: usize, seconds: f64| lab::Run { branch, seed: 1, series: Default::default(), events: vec![], refused: vec![], seconds };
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
