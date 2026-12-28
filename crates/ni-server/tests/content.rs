use ni_core::prelude::*;
use ni_llm::{Config, Kind as Api, Provider};
use ni_server::{game::Shared, reader};
use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::{Arc, OnceLock}, time::{Duration, Instant}};

#[path = "voice/judge.rs"]
mod judge;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn stub(answer: impl Fn(&Value) -> (u16, Value) + Send + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || for c in l.incoming() {
        let mut c = c.unwrap();
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut len = 0;
        loop { let mut line = String::new(); r.read_line(&mut line).unwrap(); if let Some(v) = line.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); } if line.trim().is_empty() { break; } }
        let mut b = vec![0; len];
        r.read_exact(&mut b).unwrap();
        let (code, said) = answer(&serde_json::from_slice(&b).unwrap());
        let out = json!({"choices": [{"finish_reason": "stop", "message": {"content": said.to_string()}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}).to_string();
        write!(c, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).unwrap();
    });
    url
}
fn game(name: &str, iso: &str, lang: &str, url: Option<String>) -> Arc<Shared> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("content-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    let providers = url.map(|u| Provider { id: "stub".into(), label: "stub".into(), kind: Api::OpenAi, base_url: u, model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: None }).into_iter().collect();
    s.hub.set_config(Config { providers, ..Default::default() }).unwrap();
    s.new_game(&json!({"country": iso, "lang": lang, "seed": 7, "name": name})).unwrap();
    s
}
fn find(iso: &str) -> CountryId { data().find_country(iso).unwrap() }
fn holder(s: &Shared, c: CountryId, o: Office) -> PersonId { s.with(|g| Ok(g.engine.world.people.iter().find(|p| p.country == c && p.office == Some(o) && p.active()).unwrap().id)).unwrap() }

#[test]
fn recorded_answers_become_the_laws_they_were_meant_to_be() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("voice/laws.json")).unwrap();
    let answers: Vec<Value> = serde_json::from_str(include_str!("voice/answers.json")).unwrap();
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        let e = ni_server::new_engine(data(), 7, lang);
        let c = find(iso);
        for a in answers.iter().filter(|a| a["country"] == iso) {
            let case = cases.iter().find(|x| x["id"] == a["id"]).unwrap();
            let r = reader::interpret(&e, c, lang, case["text"].as_str().unwrap(), &a["answer"]);
            let v = judge::law(&e, c, case, &reader::shown(&e, c, lang, case["text"].as_str().unwrap(), &r, "recorded"));
            assert_eq!(v.met, v.wanted, "{}: {:?} {:?}", a["id"], v.wrong, r.faults);
        }
    }
}

#[test]
fn what_nobody_asked_for_and_what_cannot_be_goes_back_with_the_reason() {
    let e = ni_server::new_engine(data(), 7, "en");
    let c = find("USA");
    let text = "Set VAT to 15 percent and abolish the death penalty";
    let answer = json!({"title": "T", "explanation": "", "unsupported": [], "changes": [
        {"quote": "Set VAT to 15 percent", "op": "set_policy", "policy": "vat", "change": "to", "value": 15.0},
        {"quote": "double the army", "op": "set_policy", "policy": "spend_military", "change": "times", "value": 2.0},
        {"quote": "VAT", "op": "set_policy", "policy": "vat", "change": "to", "value": 900.0}]});
    let r = reader::interpret(&e, c, "en", text, &answer);
    assert_eq!((r.ops.len(), r.faults.len()), (1, 2), "{:?}", r.faults);
    let back = reader::complaint(&r.faults);
    assert!(back.contains("change 2 (“double the army”)") && back.contains("change 3"), "{back}");
}

#[test]
fn a_law_is_still_read_when_the_model_fails_or_is_off() {
    let c = find("POL");
    let off = game("off", "POL", "pl", None).translate_law(c, "Obniżcie VAT do 15%").unwrap();
    assert_eq!((off["by"].as_str(), off["note"].is_null(), off["ops"][0]["policy"].as_str()), (Some("rules"), true, Some("vat")), "{off}");
    for (lang, text) in [("pl", "Wprowadź sankcje na Rosję. Zbuduj 3 elektrownie jądrowe. Podnieś VAT do 25 procent. Zakaz reklamy alkoholu. Podwój liczbę syren w Bałtyku."), ("en", "Impose sanctions on Russia. Build 3 nuclear power plants. Raise VAT to 25 percent. Ban alcohol advertising. Double the number of mermaids in the Baltic.")] {
        let r = game(&format!("many-{lang}"), "POL", lang, None).translate_law(c, text).unwrap();
        let deeds: Vec<&str> = r["actions"].as_array().unwrap().iter().filter_map(|a| a["action"].as_str()).collect();
        assert_eq!((deeds, r["ops"].as_array().unwrap().len(), r["unsupported"].as_array().unwrap().len()), (vec!["nations.sanction", "economy.project"], 2, 1), "{r}");
    }
    for (lang, text) in [("pl", "Podnieś płacę minimalną do 6000 zł"), ("en", "Raise the minimum wage to 6000 PLN")] {
        let r = game(&format!("wage-{lang}"), "POL", lang, None).translate_law(c, text).unwrap();
        let v = r["ops"][0]["value"].as_f64().unwrap();
        assert!((0.70..0.76).contains(&v), "{r}");
    }
    let down = game("down", "POL", "pl", Some(stub(|_| (400, json!({}))))).translate_law(c, "Obniżcie VAT do 15%").unwrap();
    assert_eq!((down["by"].as_str(), down["ops"] == off["ops"]), (Some("rules"), true), "{down}");
    assert!(!down["note"].as_str().unwrap().is_empty());
}

#[test]
fn a_refused_draft_is_asked_for_again_with_the_reason() {
    let url = stub(|q| {
        let again = q["messages"].to_string().contains("refused parts of this draft");
        (200, json!({"title": "VAT", "explanation": "", "unsupported": [], "changes": [{"quote": "VAT do 15%", "op": "set_policy", "policy": "vat", "change": "to", "value": if again { 15.0 } else { 1500.0 }}]}))
    });
    let r = game("again", "POL", "pl", Some(url)).translate_law(find("POL"), "Obniżcie VAT do 15%").unwrap();
    assert_eq!((r["by"].as_str(), r["ops"][0]["value"].as_f64(), r["faults"].as_array().unwrap().len()), (Some("stub"), Some(0.15), 0), "{r}");
}

fn say(reply: &str, threat: &str, commitments: Value, promised: Value) -> Value { json!({"reply": reply, "attitude": -0.05, "commitments": commitments, "threat": threat, "leader_promised": promised}) }

#[test]
fn promises_and_threats_from_a_conversation_become_state() {
    let url = stub(|q| {
        let said = q["messages"].as_array().unwrap().last().unwrap()["content"].to_string();
        (200, if said.contains("minimalną") { say("Trzymam za słowo.", "none", json!([]), json!([{"quote": "Podniosę płacę minimalną o 10 procent.", "order": "płaca minimalna o 10 procent wyższa"}, {"quote": "obiecuję ci zamek", "order": "VAT 5 procent"}])) }
            else { say("To groźba.", "family", json!([]), json!([])) })
    });
    let s = game("talk", "POL", "pl", Some(url));
    let c = find("POL");
    let p = holder(&s, c, Office::Finance);
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Podniosę płacę minimalną o 10 procent."})).unwrap();
    assert_eq!((r["outcome"]["data"]["reply"].as_str(), r["outcome"]["data"]["pending"].as_u64()), (Some("Trzymam za słowo."), Some(1)), "{r}");
    s.with(|g| {
        let answer = say("Trzymam za słowo.", "none", json!([]), json!([{"quote": "Podniosę płacę minimalną o 10 procent.", "order": "płaca minimalna o 10 procent wyższa"}]));
        let heard = ni_server::dialogue::settle(&g.engine, c, p, "pl", "Podniosę płacę minimalną o 10 procent.", &json!({}), &answer);
        let line = heard.pending[0]["summary"].as_str().unwrap();
        assert!(line.contains("„Podniosę płacę minimalną o 10 procent”."), "{line}");
        Ok(())
    }).unwrap();
    let confirm = |s: &Shared| s.with_idle(|g| { let t = g.engine.world.talks.iter().find(|t| t.with == p).unwrap().id; g.engine.execute(Command::new(c, Source::Player, "people.confirm", json!({"talk": t, "index": 0}))) });
    confirm(&s).unwrap();
    s.with_idle(|g| {
        let w = &mut g.engine.world;
        let vow = w.country(c).politics.pledges.iter().find(|x| x.who == Some(p)).expect("the promise is recorded");
        assert!(vow.kept.is_none() && vow.due > w.date);
        let today = w.date;
        w.country_mut(c).politics.pledges.iter_mut().filter(|x| x.who == Some(p)).for_each(|x| x.due = today);
        Ok(())
    }).unwrap();
    s.with_idle(|g| { g.engine.step_month(&[]); assert!(g.engine.world.person(p).memories.iter().any(|m| m.key == "memory.promise_broken" && m.weight < 0.0), "a broken promise is remembered"); Ok(()) }).unwrap();
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Wiem, gdzie mieszka twoja rodzina."})).unwrap();
    s.with(|g| { let t = g.engine.world.talks.iter().find(|t| t.with == p).unwrap(); assert!(t.pending.iter().any(|q| q.action == "people.threaten") || !r["refused"].as_array().unwrap().is_empty(), "{r}"); Ok(()) }).unwrap();
}

#[test]
fn a_person_knows_the_state_of_the_own_post_and_answers_without_a_model() {
    let s = game("quiet", "POL", "pl", None);
    let c = find("POL");
    let p = holder(&s, c, Office::Finance);
    s.with(|g| {
        let k = ni_server::dialogue::knowledge(&g.engine, c, p);
        assert!(k["budget"]["debt_to_gdp"].is_string() && k["own_post"].is_object() && k["own_country_now"]["vat"].is_string(), "{k}");
        assert_eq!(k["talks_to"]["office"], "premier");
        assert!(!k.to_string().contains('¤'), "money is written in the currency of the player");
        Ok(())
    }).unwrap();
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Dzień dobry"})).unwrap();
    assert!(!r["outcome"]["data"]["reply"].as_str().unwrap().is_empty() && r["note"].is_null(), "{r}");
}

#[test]
fn an_article_with_an_invented_figure_stays_in_its_plain_version() {
    let url = stub(|q| {
        let text = q["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string();
        let ids: Vec<u64> = text.split("\"id\":").skip(1).filter_map(|x| x.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect();
        (200, json!({"articles": ids.iter().map(|i| json!({"id": i, "title": "New title", "body": if i % 2 == 0 { "nothing new happened" } else { "it cost 987654321 lives" }})).collect::<Vec<_>>()}))
    });
    let s = game("paper", "USA", "en", Some(url));
    s.with_idle(|g| { g.engine.step_month(&[]); g.engine.step_month(&[]); Ok(()) }).unwrap();
    let c = find("USA");
    let date = s.with(|g| Ok(g.engine.world.date.plus(-1))).unwrap();
    let first = s.newspaper(Viewer { country: Some(c), omniscient: false }, date).unwrap();
    let n = first["articles"].as_array().unwrap().len();
    assert!(n > 2, "an issue has articles");
    let start = Instant::now();
    loop {
        let now = s.newspaper(Viewer { country: Some(c), omniscient: false }, date).unwrap();
        let list = now["articles"].as_array().unwrap();
        if list.iter().filter(|a| a["written_by"] == "stub" || a["unfounded"] == "987654321").count() >= n.min(16) {
            for (i, a) in list.iter().enumerate().take(16) { assert_eq!(a["title"] == "New title", i % 2 == 0, "{a}"); }
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{now}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
