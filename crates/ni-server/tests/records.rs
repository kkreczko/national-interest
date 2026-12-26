use ni_core::prelude::*;
use ni_server::records::{self, Bench, Read};
use std::{collections::BTreeSet, path::Path};

const CHEAP: [&str; 2] = ["tariffs", "banks_2008"];

#[test]
fn every_record_names_a_source_that_is_in_the_book() {
    let book = std::fs::read_to_string(GameData::locate().join("SOURCES.md")).unwrap();
    let b = Bench::new(records::cases(&records::home().join("cases")).unwrap(), Path::new("."));
    let kept = records::verdicts();
    let mut keys = BTreeSet::new();
    for c in &b.cases {
        let d = GameData::load_start(&GameData::locate(), c.start).unwrap();
        for s in &c.states { assert!(d.find_country(s).is_some(), "{}: {s}", c.id); }
        for l in &c.lines {
            let k = records::known(&d, l).unwrap_or_else(|e| panic!("{}: {e}", c.id));
            if k.read != Read::Memory { assert!(k.address.starts_with("https://") && k.fetched.len() == 10, "{} {}: address and date", c.id, l.id); }
            if l.record.past.is_none() && k.read != Read::Memory { assert!(book.contains(&k.address), "{} {}: {} is not in SOURCES.md", c.id, l.id, k.address); }
            for s in &c.settings { keys.insert(format!("{}/{}/{}", c.id, l.id, s.id())); }
        }
    }
    assert_eq!(keys, kept.keys().cloned().collect(), "run the cases and accept the table");
}

#[test]
fn the_cheapest_cases_still_give_the_verdicts_of_the_repository() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("records-{}", std::process::id()));
    let cases = records::cases(&records::home().join("cases")).unwrap().into_iter().filter(|c| CHEAP.contains(&c.id.as_str())).map(|c| records::Case { seeds: 1, settings: vec![records::Setting::Asleep], ..c }).collect();
    let b = Bench::new(cases, &folder);
    let left = b.run(None, 600.0, 4, |x| println!("{x}")).unwrap();
    let rows = b.rows().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(left, 0);
    let kept = records::verdicts();
    let moved: Vec<String> = rows.iter().filter_map(|r| { let j = r.result.as_ref().unwrap(); let was = &kept[&r.key]; (was.verdict != j.verdict).then(|| format!("{}: was {}, now {} ({:.4}, before {:.4})", r.key, was.verdict.say(), j.verdict.say(), j.model, was.model)) }).collect();
    assert!(moved.is_empty(), "verdicts moved; if the change is meant, accept the new table:\n{}", moved.join("\n"));
}
