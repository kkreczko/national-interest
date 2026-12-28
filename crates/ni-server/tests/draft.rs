use ni_core::prelude::*;
use ni_llm::{Config, Hub, Kind as Api, Provider};
use ni_server::scenario::{self, draft};
use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::{Arc, Mutex, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone() }
fn world() -> &'static Mutex<Engine> { static E: OnceLock<Mutex<Engine>> = OnceLock::new(); E.get_or_init(|| Mutex::new(ni_server::new_engine(data(), 1, "en"))) }
fn cases() -> Vec<Value> { serde_json::from_str(include_str!("premises.json")).unwrap() }

fn stub(name: &str, answers: Vec<Value>) -> (Hub, Arc<Mutex<Vec<Value>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || for (n, c) in l.incoming().enumerate() {
        let mut c = c.unwrap();
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut len = 0;
        loop { let mut line = String::new(); r.read_line(&mut line).unwrap(); if let Some(v) = line.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); } if line.trim().is_empty() { break; } }
        let mut b = vec![0; len];
        r.read_exact(&mut b).unwrap();
        log.lock().unwrap().push(serde_json::from_slice(&b).unwrap());
        let out = json!({"choices": [{"finish_reason": "stop", "message": {"content": answers[n.min(answers.len() - 1)].to_string()}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}).to_string();
        write!(c, "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).unwrap();
    });
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("draft-{}-{name}", std::process::id()));
    let hub = Hub::open(dir);
    hub.set_config(Config { providers: vec![Provider { id: "stub".into(), label: "stub".into(), kind: Api::OpenAi, base_url: url, model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: None }], ..Default::default() }).unwrap();
    (hub, seen)
}

fn run(part: usize) {
    for c in cases().iter().enumerate().filter(|x| x.0 % 4 == part).map(|x| x.1) {
        let id = c["id"].as_str().unwrap();
        let (hub, seen) = stub(id, c["answers"].as_array().unwrap().clone());
        let brief = draft::brief(&world().lock().unwrap(), c["premise"].as_str().unwrap(), false);
        let r = draft::draft(&hub, data(), brief, c["premise"].as_str().unwrap(), None, c["lang"].as_str().unwrap()).unwrap_or_else(|e| panic!("{id}: {e}"));
        let want = &c["expect"];
        println!("{id}: rounds {}, sound {}, impossible {}", r["rounds"], r["sound"], r["impossible"]);
        assert_eq!(r["rounds"], want["rounds"], "{id}: {r:#}");
        assert_eq!(r["sound"], want.get("sound").cloned().unwrap_or(json!(true)), "{id}: {r:#}");
        assert_eq!(r["scenario"]["country"], want["country"], "{id}");
        assert_eq!(r["unaided"], json!(want["rounds"] == 1), "{id}");
        assert_eq!(draft::missing(&r["scenario"], &want["steps"]), Vec::<String>::new(), "{id}: {}", r["scenario"]);
        assert_eq!(r["scenario"]["timeline"].as_array().map_or(0, Vec::len), want["later"].as_u64().unwrap_or(0) as usize, "{id}");
        assert!(r["impossible"].as_array().unwrap().len() >= want["impossible"].as_u64().unwrap_or(0) as usize, "{id}");
        let seen = seen.lock().unwrap();
        assert!(seen[0].to_string().contains("god.nuke") && seen[0]["messages"].to_string().contains(&c["premise"].as_str().unwrap()[..20]), "{id}: the model has to see the premise and the vocabulary");
        if let Some(t) = want["told"].as_str() { assert!(seen[1]["messages"].to_string().contains(t), "{id}: the reason of the refusal goes back to the model"); }
        ni_server::scenario::take(r["scenario"].clone()).unwrap();
    }
}
#[test]
fn a_premise_becomes_a_scenario_that_passes_the_checker() { run(0); }
#[test]
fn a_question_about_two_states_or_a_whole_continent() { run(1); }
#[test]
fn civil_war_and_a_premise_the_game_cannot_express() { run(2); }
#[test]
fn a_faulty_draft_goes_back_with_the_reasons_and_nothing_foreign_gets_in() { run(3); }

#[test]
fn answers_of_the_player_and_a_missing_model() {
    let c = &cases()[1];
    let (hub, seen) = stub("answers", c["answers"].as_array().unwrap().clone());
    let brief = || draft::brief(&world().lock().unwrap(), "Poland", false);
    let past = c["answers"][0].to_string();
    draft::draft(&hub, data(), brief(), c["premise"].as_str().unwrap(), Some((&past, &[json!({"question": "Separate promises?", "answer": "none are left"})])), "en").unwrap();
    let said = seen.lock().unwrap()[0]["messages"].to_string();
    assert!(said.contains("none are left") && said.contains("Separate promises?"));
    let empty = Hub::open(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("draft-{}-none", std::process::id())));
    let e = draft::draft(&empty, data(), brief(), "What if?", None, "en").unwrap_err();
    assert!(e.contains("needs a language model"), "{e}");
}
#[test]
fn states_are_recognised_in_inflected_names() {
    let e = world().lock().unwrap();
    let d = data();
    for (text, want) in [("Rosja wycofa wojska z Ukrainy", vec!["RUS", "UKR"]), ("wojna w Niemczech i we Francji", vec!["DEU", "FRA"]), ("What if Poland left the EU?", vec!["POL"]), ("Chiny zajmą Tajwan", vec!["CHN", "TWN"])] {
        let got: Vec<String> = draft::mentioned(&e, text).into_iter().map(|c| d.countries[c.i()].iso3.clone()).collect();
        for w in &want { assert!(got.iter().any(|g| g == w), "{text}: {got:?}"); }
        assert!(got.len() <= want.len() + 4, "{text}: {got:?}");
    }
}

#[test]
fn the_brief_fits_the_window_of_a_small_model() {
    let e = world().lock().unwrap();
    let size = |small: bool| { let b = draft::brief(&e, "Co jeśli Rosja zakończy wojnę na Ukrainie?", small); println!("small {small}: vocabulary {}, facts {}, regions {}", b.vocabulary.len(), b.facts.len(), b.regions.len()); b.vocabulary.len() + b.facts.len() + b.regions.len() };
    let (whole, small) = (size(false), size(true));
    assert!(small < whole);
    assert!(small < 56_000, "{small} characters");
}

#[test]
fn the_model_sees_every_power_and_every_decision() {
    let e = world().lock().unwrap();
    let words = draft::vocabulary(&e, false);
    let missing: Vec<&str> = scenario::step::catalogue(&e).into_iter().map(|a| a.id.as_str()).chain(["Straits and canals: ", "taiwan", "outbreak", "eradicate"]).filter(|k| !words.contains(k)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}
