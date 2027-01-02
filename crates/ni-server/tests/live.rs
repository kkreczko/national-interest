use ni_core::prelude::*;
use ni_llm::{Config, Kind as Api, Provider};
use ni_server::{game::Shared, live::Tell, views};
use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::{Arc, Mutex, OnceLock, atomic::Ordering}, time::{Duration, Instant}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn slow(pieces: Vec<String>, whole: bool) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || for c in l.incoming() {
        let (mut c, pieces) = (c.unwrap(), pieces.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut len = 0;
            loop { let mut line = String::new(); if r.read_line(&mut line).unwrap_or(0) == 0 { return; } if let Some(v) = line.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); } if line.trim().is_empty() { break; } }
            let _ = r.read_exact(&mut vec![0; len]);
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            for p in &pieces {
                if write!(c, "data: {}\n\n", json!({"choices": [{"delta": {"content": p}}]})).and_then(|_| c.flush()).is_err() { return; }
                std::thread::sleep(Duration::from_millis(150));
            }
            if whole { let _ = write!(c, "data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}})); }
        });
    });
    url
}
fn game(name: &str, lang: &str, url: Option<String>) -> Arc<Shared> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    let providers = url.map(|u| Provider { id: "stub".into(), label: "stub".into(), kind: Api::OpenAi, base_url: u, model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: None }).into_iter().collect();
    s.hub.set_config(Config { providers, ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": lang, "seed": 7, "name": name})).unwrap();
    s
}
fn world(s: &Shared) -> Vec<u8> { s.with(|g| Engine::pack(&g.engine.raw()?)).unwrap() }
fn words() -> Vec<String> {
    vec![r#"{"parts": [{"kind": "speech", "text": "Good morning.", "rests_on": []}"#.into(), r#", {"kind": "speech", "text": "I am listening.", "rests_on": []}"#.into(), r#", {"kind": "speech", "text": "Go on.", "rests_on": []}], "attitude": 0.0, "#.into(), r#""commitments": [], "intents": []}"#.into()]
}
fn minister(s: &Shared) -> Value {
    let c = data().find_country("POL").unwrap();
    s.with(|g| Ok(json!(EntityRef::Person(g.engine.world.people.iter().find(|p| p.country == c && p.office.is_some() && p.active() && p.id != g.engine.world.country(c).politics.leader()).unwrap().id)))).unwrap()
}

#[test]
fn a_talk_is_heard_as_it_is_written_and_a_stop_leaves_the_world_as_it_was() {
    let s = game("stop", "en", Some(slow(words(), true)));
    let (who, before) = (minister(&s), world(&s));
    let heard = Mutex::new(vec![]);
    let start = Instant::now();
    let say = |kind: &str, v: Value| {
        heard.lock().unwrap().push((kind.to_string(), v["step"].as_str().unwrap().to_string(), v["parts"].as_array().map_or(0, Vec::len)));
        if v["step"] == "speaking" { views::handle(&s, 0, "ask.stop", &json!({"of": "talk"})).unwrap(); }
    };
    let r = views::handle_live(&s, 0, "talk.send", &json!({"person": who, "text": "Good morning"}), &say);
    assert_eq!(r.unwrap_err(), "stopped by the player");
    assert!(start.elapsed() < Duration::from_millis(550), "the rest of the answer is not waited for: {:?}", start.elapsed());
    assert_eq!(*heard.lock().unwrap(), [("talk".into(), "asked".to_string(), 0), ("talk".into(), "speaking".into(), 1)]);
    assert!(before == world(&s));
    let heard = Mutex::new(vec![]);
    let r = views::handle_live(&s, 0, "talk.send", &json!({"person": who, "text": "Good morning"}), &|_, v| heard.lock().unwrap().push(v["parts"].as_array().unwrap().len())).unwrap();
    assert_eq!((r["by"].as_str(), heard.lock().unwrap().as_slice()), (Some("stub"), &[0, 1, 2, 3][..]), "{r}");
    assert!(before != world(&s));
}

#[test]
fn an_answer_that_breaks_off_is_not_half_taken() {
    let s = game("cut", "en", Some(slow(words()[..2].to_vec(), false)));
    let r = views::handle(&s, 0, "talk.send", &json!({"person": minister(&s), "text": "Good morning"})).unwrap();
    assert_eq!(r["by"], "rules", "{r}");
    assert!(!r["note"].is_null() && !r.to_string().contains("I am listening."), "{r}");
    let before = world(&s);
    let law = s.translate_law_live(data().find_country("POL").unwrap(), "VAT 15%", &Tell::nobody()).unwrap();
    assert!(!law["ops"].as_array().unwrap().is_empty() && before == world(&s), "{law}");
    let stopped = Tell::nobody();
    stopped.stop.store(true, Ordering::SeqCst);
    assert_eq!(s.translate_law_live(data().find_country("POL").unwrap(), "VAT 15%", &stopped).unwrap_err(), "stopped by the player");
}

#[test]
fn the_first_day_has_its_paper_with_and_without_a_model() {
    for (lang, url) in [("pl", None), ("en", None), ("en", Some("http://127.0.0.1:9".to_string()))] {
        let s = game(&format!("first-{lang}-{}", url.is_some()), lang, url);
        let start = Instant::now();
        let issue = views::handle(&s, 0, "press.issue", &json!({})).unwrap();
        println!("{:?}", start.elapsed());
        let list = issue["articles"].as_array().unwrap();
        assert!(issue["opening"] == true && issue["writing"] == 0 && issue["note"].is_null() && list.len() > 3, "{issue}");
        for a in list {
            println!("{} | {} | {}", a["section"], a["title"], a["body"]);
            for k in ["title", "body", "rich", "outlet"] { let t = a[k].as_str().unwrap(); assert!(!t.trim().is_empty() && !t.contains(['{', '}', '#']) && !t.contains("press.opening") && !t.contains("guide."), "{k} of {a}"); }
        }
        assert!(!list[0]["photo"].is_null());
    }
}
