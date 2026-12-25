use ni_core::prelude::*;
use ni_server::{game::Shared, scenario::{self, format, run, shelf, step, Scenario}, views::handle};
use std::{path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

fn data() -> Arc<GameData> { Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap()) }
fn take(v: Value) -> Scenario { scenario::take(v).unwrap() }
fn base(steps: Value, timeline: Value) -> Value { json!({"format": 1, "name": {"pl": "Próba", "en": "Trial"}, "country": "POL", "seed": 7, "steps": steps, "timeline": timeline}) }
fn desk(name: &str) -> (Arc<Shared>, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("scenario-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    (s, dir)
}

#[test]
fn a_file_that_is_not_a_sound_scenario_is_refused_with_a_reason() {
    let long = format!("{{{}}}", " ".repeat(format::MAX_BYTES));
    let many: Vec<Value> = (0..401).map(|_| json!({"law": "a"})).collect();
    for (t, why) in [
        ("{\"format\": 1,".to_string(), "the scenario cannot be read"), ("{}".into(), "this is not a scenario file"), (long, "a scenario file may have at most 256 KB"),
        (json!({"format": 2, "name": "x", "shiny": true}).to_string(), "this scenario was made for a newer version of the game (format 2, this game reads 1)"),
        (json!({"format": 1, "name": "x", "shiny": true}).to_string(), "the scenario cannot be read: unknown field `shiny`"),
        (json!({"format": 1, "name": "x", "steps": [{"do": "god.cure", "path": "/etc"}]}).to_string(), "the scenario cannot be read: unknown field `path`"),
        (json!({"format": 1}).to_string(), "give the scenario a name"), (json!({"format": 1, "name": "x", "steps": many}).to_string(), "a scenario may have at most 400 steps"),
        ("NI1-zzz!".into(), "this is neither a scenario file nor a share code"), ("NI1-AAAA".into(), "the share code is damaged"),
    ] { let e = shelf::receive(&t).unwrap_err(); assert!(e.starts_with(why), "{e} instead of {why}"); }
    let deep = (0..20).fold(json!(1), |v, _| json!([v]));
    assert_eq!(scenario::take(json!({"format": 1, "name": "x", "steps": [{"do": "god.cure", "with": {"target": deep}}]})).unwrap_err(), "a step is nested too deeply");
}

#[test]
fn a_share_code_carries_the_whole_scenario_and_brackets_are_disarmed() {
    let mut v = base(json!([{"do": "god.climate", "with": {"degrees": 1.0}, "note": "why"}]), json!([{"after": 3, "steps": [{"law": {"pl": "Zakaz palenia", "en": "A smoking ban"}, "by": "POL"}]}]));
    v["about"] = json!("see [url=http://bad]this[/url]");
    v["sources"] = json!(["https://example.org/a", "file:///etc/passwd", "javascript:alert(1)"]);
    let s = take(v);
    assert!(!s.about.en.contains('[') && s.sources == ["https://example.org/a"]);
    let code = shelf::code(&s).unwrap();
    assert!(code.starts_with("NI1-") && code.len() < 900 && code.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)));
    let broken: String = code.as_bytes().chunks(40).map(|c| format!("  {}\n", std::str::from_utf8(c).unwrap())).collect();
    assert_eq!(shelf::receive(&broken).unwrap(), s);
    assert_eq!(shelf::receive(&scenario::write(&s)).unwrap(), s);
    for n in 0..40u8 { let raw: Vec<u8> = (0..n).map(|x| x.wrapping_mul(37) ^ n).collect(); assert_eq!(shelf::decode(&shelf::encode(&raw)).unwrap(), raw); }
}

#[test]
fn the_checker_names_every_step_that_cannot_be_applied() {
    let s = take(base(json!([
        {"do": "god.relations", "with": {"target": "DEU", "with": "POL", "score": 90}}, {"do": "god.nothing"}, {"do": "editor.set", "with": {"path": "x", "value": 1}}, {"do": "god.army", "with": {"target": "DEU", "factor": 9}},
        {"do": "god.army", "with": {"target": "ATL"}}, {"do": "nations.sanction", "with": {"country": "DEU", "scope": "colour"}}, {"do": "politics.withdraw", "with": {"bill": 1}}, {"do": "people.talk", "with": {"person": "leader:POL", "text": "hi"}},
        {"law": "Bzdurne kwiatki śpiewają", "by": "POL"}, {"do": "god.peace", "with": {"target": "POL"}}, {"do": "god.cure", "by": "POL"}, {}
    ]), json!([{"steps": [{"do": "god.cure"}]}, {"at": "2020-01", "steps": [{"do": "god.cure"}]}, {"after": 2, "when": [{"figure": "luck", "of": "POL", "above": 1}], "steps": [{"do": "god.cure"}]}, {"after": 2, "steps": [{"do": "god.army", "with": {"target": "DEU", "factor": 0.5}}, {"do": "god.army"}]}])));
    let (_, r, _) = run::prepare(data(), &s, 7, "en").unwrap();
    let got: Vec<&str> = r.steps.iter().map(|x| x.error.as_deref().unwrap_or("")).collect();
    assert_eq!(got, ["", "unknown action god.nothing", "unknown action editor.set", "“factor” must lie between 0 and 5", "unknown country ATL", "“scope” has no option colour", "the action politics.withdraw cannot be used in a scenario", "the action people.talk cannot be used in a scenario",
        "the law was not understood", "these states are not at war", "an intervention has no author; leave out “by”", "this step does nothing"]);
    let late: Vec<&str> = r.moments.iter().map(|m| m["error"].as_str().unwrap_or("")).collect();
    assert_eq!(late, ["say when this happens: a date, a number of months or a condition", "this date is not after the start of the game", "unknown figure luck", ""]);
    assert_eq!(r.moments[3]["steps"][1]["error"], "name the regions");
    assert!(!r.ok && r.failed == 11 + 3 + 1, "{}", r.failed);
}

#[test]
fn steps_are_applied_before_the_first_turn_and_the_rest_waits_for_its_moment() {
    let s = take(base(json!([
        {"do": "god.found", "with": {"target": {"regions": ["DEU-BY"]}, "name_pl": "Bawaria", "name_en": "Bavaria", "regime": "constitutional_monarchy"}},
        {"do": "god.throne", "with": {"target": "Bavaria", "regime": "constitutional_monarchy", "name": "Otto Weissenfels"}},
        {"do": "god.bloc_found", "with": {"target": {"states": ["Bavaria", "AUT"]}, "name": "Liga Alpejska|Alpine League"}},
        {"do": "god.war", "with": {"target": "BLR", "by": "UKR"}}, {"do": "god.occupy", "with": {"target": {"regions": ["BLR-HO"]}, "by": "UKR"}},
        {"do": "nations.sanction", "with": {"country": "BLR", "scope": "energy"}, "by": {"states": ["POL", "LTU"]}}, {"law": {"pl": "Podatek VAT 15 procent", "en": "VAT at 15 per cent"}}
    ]), json!([
        {"at": "2027-03", "steps": [{"do": "god.withdraw", "with": {"target": "UKR"}}, {"do": "god.peace", "with": {"target": "BLR", "terms": "white"}}]},
        {"when": [{"war": ["UKR", "BLR"], "on": false}], "steps": [{"do": "god.relations", "with": {"target": "BLR", "with": "UKR", "score": 60}}]},
        {"after": 1, "when": [{"event": "peace", "of": "BLR"}, {"figure": "population", "of": "POL", "above": 1000}], "within": 12, "steps": [{"do": "god.army", "with": {"target": "BLR", "factor": 0.5}}]},
        {"after": 1, "when": [{"regime": "junta", "of": "POL"}], "within": 2, "steps": [{"do": "god.army", "with": {"target": "POL", "factor": 0}}]},
    ])));
    let (mut e, r, mut run) = run::prepare(data(), &s, 7, "en").unwrap();
    assert!(r.ok, "{:?}", scenario::first_trouble(&r));
    e.paranoid = true;
    let find = |e: &Engine, k: &str| ni_god::target::state(&e.world, &e.data, k).unwrap();
    let (bav, ukr, blr, pol) = (find(&e, "Bavaria"), find(&e, "UKR"), find(&e, "BLR"), find(&e, "POL"));
    let king = e.world.country(bav).politics.ruler.clone().unwrap();
    assert_eq!(king.name, "Otto Weissenfels");
    assert!(e.world.country(bav).in_bloc("Alpine League") && e.world.country(find(&e, "AUT")).in_bloc("Alpine League"));
    assert!((e.world.country(pol).policy(e.data.policy("vat")) - 0.15).abs() < 1e-9);
    assert_eq!((r.before["states"].as_u64().unwrap() + 1, r.after["occupied"].as_u64().unwrap()), (r.after["states"].as_u64().unwrap(), r.before["occupied"].as_u64().unwrap() + 1));
    assert!(!r.headlines.is_empty() && r.states.iter().any(|x| x["name"]["en"] == "Bavaria"));
    let calm = |e: &Engine| e.world.wars.iter().filter(|x| x.until.is_none() && x.attackers.contains(&ukr) && x.defenders.contains(&blr)).count() == 0;
    let men = |e: &Engine, c: CountryId| e.world.country(c).military.regular;
    e.step_month(&[]);
    assert!(scenario::tick(&mut e, &mut run).is_empty() && !calm(&e));
    e.step_month(&[]);
    let before = men(&e, blr);
    let told = scenario::tick(&mut e, &mut run);
    assert!(told.iter().all(|m| m["steps"].as_array().unwrap().iter().all(|x| x["error"].is_null())), "{told:?}");
    assert!(calm(&e) && e.world.diplomacy.score(ukr, blr) > 55.0);
    for _ in 0..2 { e.step_month(&[]); scenario::tick(&mut e, &mut run); }
    assert!(men(&e, blr) < 0.7 * before && men(&e, pol) > 0.0 && run.waiting.is_empty(), "{:?}", run.waiting.iter().map(|x| &x.moment.when).collect::<Vec<_>>());
    let log = e.log.clone();
    let again = Engine::replay(data(), ni_server::systems(), ni_server::brain(), 7, "en", &log, e.world.date).unwrap();
    let print = |e: &Engine| e.world.countries.iter().map(|c| (c.econ.m.gdp, c.population())).collect::<Vec<_>>();
    assert_eq!(print(&again), print(&e), "the log of commands must rebuild the same world");
}

#[test]
fn what_the_editor_does_becomes_a_step_that_means_the_same_in_another_world() {
    let d = data();
    let e = ni_server::new_engine(d.clone(), 3, "en");
    let id = |k: &str| d.find_country(k).unwrap();
    let (deu, pol) = (id("DEU"), id("POL"));
    let chief = e.world.country(deu).politics.leader();
    let land = e.world.country(deu).capital;
    let s = step::record(&e, "god.death", &json!({"target": {"subject": format!("person:{}", chief.0)}}), pol, None).unwrap();
    assert_eq!(s.with, json!({"target": {"subject": "leader:DEU"}}));
    let s = step::record(&e, "god.nuke", &json!({"target": {"regions": [format!("region:{}", land.0)]}, "by": format!("country:{}", id("USA").0), "scale": "tactical"}), pol, None).unwrap();
    assert_eq!(s.with, json!({"target": {"regions": [d.regions[land.i()].id]}, "by": "USA", "scale": "tactical"}));
    let s = step::record(&e, "nations.treaty", &json!({"country": deu.0, "kind": "alliance", "secret": null}), pol, None).unwrap();
    assert_eq!((s.by.clone(), s.with.clone()), (json!("POL"), json!({"country": "DEU", "kind": "alliance"})));
    assert!(step::check(&e, &s, None).is_ok());
    assert_eq!(step::record(&e, "nations.treaty", &json!({"country": "DEU", "kind": "alliance"}), pol, Some(pol)).unwrap().by, Value::Null);
    assert!(step::record(&e, "editor.set", &json!({"path": "date"}), pol, None).is_err() && step::record(&e, "politics.repeal", &json!({"law": 3}), pol, None).is_err());
    let minister = e.world.country(pol).politics.holder(Office::Finance).unwrap();
    let s = step::record(&e, "people.probe", &json!({"person": format!("person:{}", minister.0)}), pol, None).unwrap();
    assert_eq!(s.with["person"], "office:POL:finance");
    let nobody = e.world.people.iter().find(|p| p.country == pol && p.active() && p.office.is_none() && ni_god::target::portable(&e.world, &e.data, EntityRef::Person(p.id)).starts_with("person:")).unwrap().id;
    let s = step::record(&e, "god.death", &json!({"target": format!("person:{}", nobody.0)}), pol, None).unwrap();
    assert!(step::personal(&s));
    let mut v = base(json!([s]), json!([]));
    v["seed"] = Value::Null;
    let (_, r, _) = run::prepare(d, &take(v), 5, "en").unwrap();
    assert_eq!(r.problems, ["a step names a person or a firm by number; fix the seed or name the office instead"]);
}

#[test]
fn a_scenario_is_kept_shared_and_played_from_the_menu() {
    let (s, dir) = desk("menu");
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p);
    let good = base(json!([{"do": "god.throne", "with": {"target": "POL", "regime": "constitutional_monarchy"}}]), json!([{"after": 1, "steps": [{"do": "god.crash", "with": {"target": "USA", "fall": 0.4}}]}]));
    let id = ask("scenario.save", json!({"scenario": good})).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(id, "trial");
    assert_eq!(ask("scenario.save", json!({"scenario": good})).unwrap()["id"], "trial-2");
    assert_eq!(ask("scenario.save", json!({"scenario": good, "replace": "trial-2"})).unwrap()["id"], "trial-2");
    let sly = json!({"scenario": {"id": "../../escape", "mine": true}});
    assert_eq!(ask("scenario.get", sly).unwrap_err(), "there is no such scenario");
    ask("scenario.remove", json!({"id": "trial-2"})).unwrap();
    std::fs::write(dir.join("scenarios/broken.json"), "{").unwrap();
    let l = ask("scenario.list", json!({})).unwrap();
    assert_eq!((l["mine"].as_array().unwrap().len(), l["mine"][0]["steps"].as_u64(), l["broken"][0]["id"].as_str()), (1, Some(1), Some("broken")));
    let share = ask("scenario.share", json!({"scenario": {"id": "trial", "mine": true}})).unwrap();
    let back = ask("scenario.receive", json!({"text": share["code"]})).unwrap();
    assert_eq!(back["scenario"]["steps"], good["steps"]);

    let bad = base(json!([{"do": "god.army", "with": {"target": "DEU", "factor": 0.5}}, {"do": "god.peace", "with": {"target": "POL"}}]), json!([]));
    assert_eq!(ask("game.new", json!({"scenario": bad, "lang": "en"})).unwrap_err(), "step 2: these states are not at war");
    assert!(s.read().is_none(), "nothing is started when a step fails");
    let st = ask("game.new", json!({"scenario": "trial", "lang": "en", "name": "crowned", "turn_months": 1})).unwrap();
    assert_eq!((st["meta"]["mode"].as_str(), st["meta"]["scenario"]["waiting"].as_array().unwrap().len()), (Some("play"), 1));
    s.with(|g| { let p = g.engine.data.find_country("POL").unwrap(); assert!(g.engine.world.country(p).politics.ruler.is_some() && matches!(g.engine.world.country(p).controller, Controller::Player { .. })); s.save(g, "crowned") }).unwrap();
    s.end_turn(0).unwrap();
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(120)); std::thread::sleep(Duration::from_millis(20)); }
    s.with(|g| { let r = g.meta.scenario.as_ref().unwrap(); assert!(r.waiting.is_empty() && r.told.len() == 1 && r.told[0]["steps"][0]["error"].is_null()); Ok(()) }).unwrap();
    assert_eq!(s.load("crowned").unwrap()["meta"]["scenario"]["waiting"].as_array().unwrap().len(), 1);

    assert!(ask("save.code", json!({"file": "crowned"})).unwrap_err().ends_with("too much for a share code; export it to a file"));
    let (mut raw, mut from) = (vec![], 0);
    loop {
        let p = ask("save.read", json!({"file": "crowned", "from": from})).unwrap();
        raw.push(p["piece"].as_str().unwrap().to_string());
        from = p["to"].as_u64().unwrap();
        if from == p["size"].as_u64().unwrap() { break; }
    }
    let mut at = 0;
    let mut got = Value::Null;
    for (i, p) in raw.iter().enumerate() { let r = ask("save.write", json!({"from": at, "piece": p, "last": i + 1 == raw.len()})).unwrap(); at = r["to"].as_u64().unwrap_or(0); got = r; }
    assert_eq!(got["file"], "crowned 2");
    assert!(ask("save.write", json!({"from": 0, "piece": shelf::encode(b"rubbish"), "last": true})).is_err());
    assert_eq!(s.load("crowned 2").unwrap()["meta"]["name"], "crowned");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn every_scenario_of_the_library_is_complete() {
    let d = data();
    let all = shelf::library(&d);
    let files = std::fs::read_dir(d.root.join("library")).unwrap().flatten().filter(|f| f.file_name() != "index.json" && f.file_name() != "families.json").count();
    assert_eq!(all.len(), files, "index.json must name every readable file");
    for f in shelf::families(&d) {
        assert!(!f.name.pl.is_empty() && !f.name.en.is_empty() && !f.about.pl.is_empty() && !f.about.en.is_empty() && !f.limits.pl.is_empty() && !f.limits.en.is_empty(), "{}: missing texts", f.id);
        assert!(f.scenarios.len() > 1 && f.scenarios.iter().all(|k| all.iter().any(|s| s.id == *k && s.start == f.start)), "{}: every member is a scenario of the same start", f.id);
        assert!(f.countries.iter().all(|c| d.find_country(c).is_some()), "{}", f.id);
    }
    for s in &all {
        for w in [&s.name, &s.about] { assert!(!w.pl.trim().is_empty() && !w.en.trim().is_empty(), "{}: missing texts", s.id); }
        assert!(s.kind == scenario::Kind::Programme || !s.limits.pl.is_empty() && !s.limits.en.is_empty(), "{}: say what is not modelled", s.id);
        assert!(!s.steps.is_empty() && d.root.join("library").join(format!("{}.json", s.id)).exists());
    }
}

#[test]
fn a_step_can_keep_what_it_sets_out_of_the_ministers_hands() {
    let s = take(base(json!([
        {"do": "nations.sanction", "with": {"country": "BLR", "scope": "energy"}, "pin": true},
        {"do": "nations.sanction", "with": {"country": "SRB", "scope": "energy"}},
        {"do": "god.policy", "with": {"target": "POL", "policy": "spend_health", "value": 0.07}, "pin": true},
        {"law": {"pl": "Podatek VAT 15 procent", "en": "VAT at 15 per cent"}, "pin": true},
        {"law": {"pl": "Podatek CIT 12 procent", "en": "corporate tax at 12 per cent"}}
    ]), json!([])));
    let (e, r, _) = run::prepare(data(), &s, 7, "en").unwrap();
    assert!(r.ok, "{:?}", r.steps.iter().map(|x| (&x.error, &x.warnings)).collect::<Vec<_>>());
    let pol = e.data.find_country("POL").unwrap();
    let levers: Vec<&str> = e.world.country(pol).politics.cabinet.pins.iter().map(|p| p.lever.as_str()).collect();
    for x in ["sanction:BLR", "policy:spend_health", "policy:vat"] { assert!(levers.contains(&x), "{x} is not among {levers:?}"); }
    for x in ["sanction:SRB", "policy:corporate_tax"] { assert!(!levers.contains(&x), "{x} was not to be kept: {levers:?}"); }
    assert_eq!(serde_json::to_value(&s.steps[1]).unwrap().get("pin"), None);
}

#[test]
fn a_step_that_sets_no_lever_of_the_led_state_cannot_be_kept() {
    let s = take(base(json!([
        {"do": "god.army", "with": {"target": "DEU", "factor": 2}, "pin": true},
        {"do": "nations.sanction", "with": {"country": "BLR", "scope": "energy"}, "by": "DEU", "pin": true},
        {"do": "cabinet.priorities", "with": {"first": "jobs"}, "pin": true}
    ]), json!([])));
    let (_, r, _) = run::prepare(data(), &s, 7, "en").unwrap();
    assert!(r.steps.iter().all(|x| x.error.as_deref() == Some("this step sets nothing that could be kept in place")), "{:?}", r.steps.iter().map(|x| &x.error).collect::<Vec<_>>());
}
