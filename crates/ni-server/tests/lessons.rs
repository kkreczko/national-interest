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

#[allow(dead_code)]
fn play(l: &Lesson, country: &str, task: usize) -> lab::Report {
    let l = Lesson { country: country.into(), setup: l.setup.iter().map(|s| lab::Step { country: None, ..s.clone() }).collect(), ..l.clone() };
    let d = data();
    let e = lesson::prepare(&l, d.clone(), "en", |_, _| {}).unwrap();
    let mut p = lesson::plan(&l, &d, &l.tasks[task], None, &[], "en", "test".into());
    p.runs = 1;
    lab::execute(d, &Engine::pack(&e.raw().unwrap()).unwrap(), e.world.date, &p, || true, |_, _, _| {}).unwrap()
}
