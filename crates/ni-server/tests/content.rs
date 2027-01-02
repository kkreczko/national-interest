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
            assert!(v.right() && v.met == v.wanted, "{}: {:?} {:?}", a["id"], v.wrong, r.faults);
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
fn what_a_measure_leaves_out_keeps_its_law() {
    let answer = |quote: &str, names: &str| json!({"title": "T", "explanation": "", "unsupported": [], "changes": [
        {"quote": "900", "names": "900", "op": "set_policy", "policy": "vat", "change": "to", "value": 10.0},
        {"quote": quote, "names": names, "op": "set_policy", "policy": "child_benefit", "change": "to", "value": 0.0}]});
    for (iso, lang, text, quote, names, kept) in [
        ("USA", "en", "Pay veterans 900 a month and the others get nothing", "the others get nothing", "the others", true),
        ("USA", "en", "Pay veterans 900 a month and the others get nothing", "the others get nothing", "child benefit", true),
        ("USA", "en", "Pay veterans 900 a month and scrap child benefit", "scrap child benefit", "child benefit", false),
        ("USA", "en", "Pay veterans 900 a month and scrap all other benefits", "scrap all other benefits", "other benefits", false),
        ("POL", "pl", "Weteranom 900 zł, a pozostałym nic", "a pozostałym nic", "pozostałym", true),
        ("POL", "pl", "Weteranom 900 zł, a pozostałym nic", "a pozostałym nic", "Weteranom", true),
        ("POL", "pl", "Weteranom 900 zł, a pozostałe zasiłki zlikwidować", "pozostałe zasiłki zlikwidować", "pozostałe zasiłki", false)] {
        let e = ni_server::new_engine(data(), 7, lang);
        let r = reader::interpret(&e, find(iso), lang, text, &answer(quote, names));
        assert_eq!((r.ops.len(), r.faults.len()), if kept { (0, 2) } else { (1, 1) }, "{text}: {names}: {:?} {:?}", r.ops, r.faults);
    }
    let e = ni_server::new_engine(data(), 7, "en");
    let scrap = |op: Value| { let mut v = json!({"quote": "Scrap every benefit", "names": "benefit"}); v.as_object_mut().unwrap().extend(op.as_object().unwrap().clone()); v };
    let none = scrap(json!({"op": "benefit", "who": "artists", "label": "", "amount": 0.0, "condition": ""}));
    let all = json!({"title": "T", "explanation": "", "unsupported": [], "changes": [none.clone(), scrap(json!({"op": "set_policy", "policy": "child_benefit", "change": "to", "value": 0.0}))]});
    let r = reader::interpret(&e, find("USA"), "en", "Scrap every benefit", &all);
    assert_eq!((r.ops.len(), r.faults.len()), (1, 0), "a benefit that is not in force needs no abolishing: {:?}", r.ops);
    let r = reader::interpret(&e, find("USA"), "en", "Scrap every benefit", &json!({"title": "T", "explanation": "", "unsupported": [], "changes": [none]}));
    assert_eq!(r.ops.len(), 1);
}
#[test]
fn a_law_read_without_a_model_changes_nothing_it_does_not_name() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("voice/held_scope.json")).unwrap();
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        let e = ni_server::new_engine(data(), 7, lang);
        let c = find(iso);
        for case in cases.iter().filter(|x| x["country"] == iso) {
            let r = reader::by_rules(&e, c, lang, case["text"].as_str().unwrap(), None).unwrap();
            let asked = |o: &Value| case["want"].as_array().unwrap().iter().flat_map(|w| w.as_array().unwrap()).any(|w| ["op", "policy", "who", "base", "subject", "good"].iter().all(|k| w[*k].is_null() || w[*k] == o[*k]) || [("unemployment_benefit", "jobless"), ("child_benefit", "families"), ("social_assistance", "social_aid")].iter().any(|(p, k)| w["policy"] == *p && (o["who"] == *k || o["institution"] == *k)));
            let loose: Vec<&Value> = r["ops"].as_array().unwrap().iter().filter(|o| !asked(o)).collect();
            println!("{}: {} changes, {} beyond the text", case["id"], r["ops"].as_array().unwrap().len(), loose.len());
            assert!(loose.is_empty(), "{}: {loose:?}", case["id"]);
        }
    }
}

#[test]
fn an_exception_that_is_not_understood_stops_the_order_it_belongs_to() {
    let e = ni_server::new_engine(data(), 7, "en");
    let read = |text: &str| reader::by_rules(&e, find("USA"), "en", text, None).unwrap();
    let zeroed = |r: &Value| r["ops"].as_array().unwrap().iter().filter_map(|o| o["policy"].as_str().map(String::from)).collect::<Vec<_>>();
    let known = read("Abolish every benefit except child benefit");
    assert!(!zeroed(&known).is_empty() && !zeroed(&known).contains(&"child_benefit".into()), "{known}");
    let unknown = read("Abolish every benefit except the one my cousin gets");
    assert_eq!((unknown["ops"].as_array().unwrap().len(), unknown["unsupported"].as_array().unwrap().len()), (0, 1), "{unknown}");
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
        let g = game(&format!("wage-{lang}"), "POL", lang, None);
        let average = g.with(|g| { let c = g.engine.world.country(c); Ok(c.econ.m.wage * c.currency.per_usd) }).unwrap();
        let r = g.translate_law(c, text).unwrap();
        let v = r["ops"][0]["value"].as_f64().unwrap();
        println!("average wage {average:.0} PLN, minimum {v:.4}");
        assert!((v * average - 6000.0).abs() < 0.001 * average, "{r}");
    }
    let down = game("down", "POL", "pl", Some(stub(|_| (400, json!({}))))).translate_law(c, "Obniżcie VAT do 15%").unwrap();
    assert_eq!((down["by"].as_str(), down["ops"] == off["ops"]), (Some("rules"), true), "{down}");
    assert!(!down["note"].as_str().unwrap().is_empty());
}

#[test]
fn a_refused_draft_is_asked_for_again_with_the_reason() {
    let url = stub(|q| {
        let again = q["messages"].to_string().contains("refused parts of this draft");
        (200, json!({"title": "VAT", "explanation": "", "unsupported": [], "changes": [{"quote": "VAT do 15%", "names": "VAT", "op": "set_policy", "policy": "vat", "change": "to", "value": if again { 15.0 } else { 1500.0 }}]}))
    });
    let r = game("again", "POL", "pl", Some(url)).translate_law(find("POL"), "Obniżcie VAT do 15%").unwrap();
    assert_eq!((r["by"].as_str(), r["ops"][0]["value"].as_f64(), r["faults"].as_array().unwrap().len()), (Some("stub"), Some(0.15), 0), "{r}");
}

fn say(reply: &str, threat: &str, commitments: Value, promised: Value) -> Value { json!({"parts": [{"text": reply, "kind": "speech", "rests_on": []}], "attitude": -0.05, "commitments": commitments, "threat": threat, "leader_promised": promised, "leader_demands": [], "leader_offers": []}) }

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
fn a_figure_moved_the_wrong_way_is_dropped_and_sent_back_when_nothing_else_is_left() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = asked.clone();
    let url = stub(move |_| {
        let before = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut v = say("Dzień dobry.", "none", json!([]), json!([]));
        if before > 0 { v["parts"].as_array_mut().unwrap().push(json!({"text": "Bezrobocie to 987654%.", "kind": "fact", "rests_on": [{"fact": "own_country_now.unemployment", "says": "none"}]})); return (200, v); }
        for says in ["up", "down", "steady"] { v["parts"].as_array_mut().unwrap().push(json!({"text": format!("Bezrobocie {says}."), "kind": "fact", "rests_on": [{"fact": "own_country_now.unemployment", "says": says}]})); }
        (200, v)
    });
    let s = game("moves", "POL", "pl", Some(url));
    s.with_idle(|g| { for _ in 0..4 { g.engine.step_month(&[]); } Ok(()) }).unwrap();
    let c = find("POL");
    let p = holder(&s, c, Office::Finance);
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Jak bezrobocie?"})).unwrap();
    let line = s.with(|g| Ok(g.engine.world.talks.iter().find(|t| t.with == p).unwrap().lines[1].clone())).unwrap();
    assert_eq!((asked.load(std::sync::atomic::Ordering::SeqCst), r["unfounded"].as_array().unwrap().len(), line.parts.len()), (1, 2, 2), "{r}");
    assert_eq!((line.parts[0].kind.as_str(), line.parts[1].kind.as_str(), line.parts[1].topics.as_slice()), ("speech", "fact", ["unemployment".to_string()].as_slice()));
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "A dokładnie?"})).unwrap();
    assert_eq!((asked.load(std::sync::atomic::Ordering::SeqCst), r["unfounded"].as_array().unwrap().len()), (3, 1), "{r}");
}

#[test]
fn an_ultimatum_to_a_foreign_leader_becomes_a_demand() {
    let mut v = say("Nie ustąpimy.", "person", json!([]), json!([]));
    v["leader_demands"] = json!([{"quote": "Oddajcie Drezno albo nałożymy sankcje", "demand": "cede_region", "means": "sanctions", "object": "Drezno", "third": "", "months": 2}]);
    let s = game("ultimatum", "POL", "pl", Some(stub(move |_| (200, v.clone()))));
    let (c, de) = (find("POL"), find("DEU"));
    let p = s.with(|g| Ok(g.engine.world.country(de).politics.leader())).unwrap();
    let region = s.with(|g| Ok(g.engine.world.name(&g.engine.data, EntityRef::Region(g.engine.world.country(de).regions.iter().find(|r| r.id != g.engine.world.country(de).capital).unwrap().id), "pl"))).unwrap();
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Oddajcie Drezno albo nałożymy sankcje!"})).unwrap();
    let waits = s.with(|g| Ok(g.engine.world.talks.iter().find(|t| t.with == p).unwrap().pending.clone())).unwrap();
    assert!(waits.iter().all(|q| q.action != "people.threaten"), "{region}: {r}");
    match waits.iter().position(|q| q.action == "nations.demand") {
        None => assert_eq!(r["refused"].as_array().unwrap().len(), 1, "{r}"),
        Some(i) => {
            assert_eq!((waits[i].params["demand"].as_str(), waits[i].params["means"].as_str()), (Some("cede_region"), Some("sanctions")));
            s.with_idle(|g| { let t = g.engine.world.talks.iter().find(|t| t.with == p).unwrap().id; g.engine.execute(Command::new(c, Source::Player, "people.confirm", json!({"talk": t, "index": i}))) }).unwrap();
            s.with(|g| { assert!(g.engine.world.diplomacy.threats.iter().any(|t| t.from == c && t.to == de)); Ok(()) }).unwrap();
        }
    }
}

#[test]
fn an_ultimatum_is_heard_without_a_model() {
    let (c, de) = (find("POL"), find("DEU"));
    let s = game("plain-ultimatum", "POL", "pl", None);
    let p = s.with(|g| Ok(g.engine.world.country(de).politics.leader())).unwrap();
    s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Dzień dobry, jak się pan miewa?"})).unwrap();
    s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Wypłacicie nam reparacje albo nałożymy sankcje!"})).unwrap();
    let waits = s.with(|g| Ok(g.engine.world.talks.iter().find(|t| t.with == p).unwrap().pending.clone())).unwrap();
    assert_eq!(waits.iter().map(|q| (q.action.as_str(), q.params["demand"].as_str(), q.params["means"].as_str())).collect::<Vec<_>>(), [("nations.demand", Some("tribute"), Some("sanctions"))]);
}

#[test]
fn an_offered_bribe_is_remembered_and_can_leak_with_and_without_a_model() {
    let mut v = say("Nie jestem na sprzedaż.", "none", json!([]), json!([]));
    v["leader_offers"] = json!([{"quote": "Dam panu 40 tysięcy złotych", "amount": 0.04}]);
    let c = find("POL");
    let p_of = |s: &Shared| s.with(|g| { let w = &g.engine.world; Ok(w.people.iter().filter(|p| p.country == c && p.active() && p.office.is_some() && w.country(c).politics.leader() != p.id).max_by(|a, b| a.traits.integrity.total_cmp(&b.traits.integrity)).unwrap().id) }).unwrap();
    for (name, url) in [("bribe", Some(stub(move |_| (200, v.clone())))), ("plain-bribe", None)] {
        let s = game(name, "POL", "pl", url);
        let p = p_of(&s);
        s.with_idle(|g| { let t = &mut g.engine.world.person_mut(p).traits; (t.integrity, t.greed) = (1.0, 0.0); Ok(()) }).unwrap();
        let text = "Proszę o poparcie. Dam panu 40 tysięcy złotych.";
        let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": text})).unwrap();
        let again = s.talk(c, &json!({"person": EntityRef::Person(p), "text": text})).unwrap();
        s.with(|g| {
            let w = &g.engine.world;
            let ops: Vec<_> = w.ops.iter().filter(|o| o.kind == "bribe" && o.target == EntityRef::Person(p)).collect();
            assert_eq!((ops.len(), ops[0].insiders[0].person, ops[0].status == OpStatus::Failed), (1, p, true), "{name}: {r} {again}");
            assert_eq!(w.person(p).memories.iter().filter(|m| m.key == "memory.bribe_offer").count(), usize::from(r["outcome"]["data"]["offer"]["insulted"] == true), "{name}");
            assert!(r["outcome"]["data"]["offer"]["op"].is_number() && again["outcome"]["data"]["offer"].is_null(), "{name}: {r} {again}");
            Ok(())
        }).unwrap();
    }
}

#[test]
fn a_question_says_first_what_never_changes() {
    let s = game("stable", "POL", "pl", None);
    let (c, us) = (find("POL"), find("USA"));
    s.with(|g| {
        let (a, b) = (reader::question(&g.engine, c, "pl", "VAT 15%"), reader::question(&g.engine, us, "pl", "Wojsko razy dwa"));
        assert_eq!((a.system == b.system, a.schema == b.schema, a.turns[0].text == b.turns[0].text), (true, true, false));
        let (p, q) = (g.engine.world.country(us).politics.leader(), g.engine.world.country(find("DEU")).politics.leader());
        let ask = |who| ni_server::dialogue::question(&g.engine, c, who, "pl", &[], "Dzień dobry").0;
        assert_eq!(ask(p).system, ask(q).system);
        Ok(())
    }).unwrap();
}

#[test]
fn an_article_with_an_invented_figure_stays_in_its_plain_version() {
    let url = stub(|q| {
        let text = q["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string();
        let ids: Vec<u64> = text.split("\"id\":").skip(1).filter_map(|x| x.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect();
        (200, json!({"articles": ids.iter().map(|i| json!({"id": i, "title": if i % 2 == 0 { "New title" } else { "It cost 987654321 lives" }, "parts": [{"text": "nothing new happened", "rests_on": [{"fact": "facts.0", "says": "none"}]}, {"text": "it cost 987654321 lives", "rests_on": [{"fact": "facts.0", "says": "none"}]}, {"text": "a sad day", "rests_on": []}]})).collect::<Vec<_>>()}))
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
            for (i, a) in list.iter().enumerate().take(16) { assert_eq!(a["title"] == "New title", i % 2 == 0, "{a}"); if i % 2 == 0 { assert_eq!((a["body"].as_str(), a["opinion"].as_str(), a["dropped"].as_array().map(Vec::len)), (Some("nothing new happened"), Some("a sad day"), Some(1)), "{a}"); } }
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{now}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_question_about_a_figure_is_answered_from_its_card_only() {
    let url = stub(|_| (200, json!({"not_modelled": "", "parts": [
        {"text": "It rests on a card.", "rests_on": [{"fact": "c0.value.now", "says": "none"}]},
        {"text": "Because of the moon.", "rests_on": []},
        {"text": "It was 987654 last week.", "rests_on": [{"fact": "c0.value", "says": "none"}]}]})));
    let c = find("POL");
    let v = Viewer { country: Some(c), omniscient: false };
    let (on, off) = (game("why", "POL", "en", Some(url)), game("why-off", "POL", "en", None));
    let r = on.why(v, "Why is unemployment what it is?").unwrap();
    assert_eq!((r["cards"][0]["topic"].as_str(), r["parts"].as_array().unwrap().len(), r["parts"][0]["topics"][0].as_str(), r["by"].as_str()), (Some("unemployment"), 1, Some("unemployment"), Some("stub")), "{r}");
    let plain = off.why(v, "Why is unemployment what it is?").unwrap();
    assert_eq!((plain["by"].as_str(), plain["cards"] == r["cards"]), (Some("rules"), true));
    assert!(!plain["cards"].as_array().unwrap().is_empty());
    let none = off.why(v, "Zxqv?").unwrap();
    assert!(none["cards"].as_array().unwrap().is_empty());
    let ask = "Co będzie, jeśli podniosę VAT do 30%?";
    off.with_idle(|g| { g.meta.mode = ni_server::game::Mode::Editor; Ok(()) }).unwrap();
    let pl = off.why(v, ask).unwrap();
    off.with_idle(|g| { g.meta.mode = ni_server::game::Mode::Play; Ok(()) }).unwrap();
    assert!(pl["cards"].as_array().unwrap().iter().any(|x| x["topic"] == "policy.vat"), "{pl}");
    let ahead = pl["forecast"]["figures"].as_array().unwrap();
    let prices = ahead.iter().find(|x| x["topic"] == "inflation").unwrap_or_else(|| panic!("{}", pl["forecast"]));
    assert!(prices["with"].as_f64() > prices["without"].as_f64(), "{prices}");
    assert!(plain["forecast"].is_null() && ahead.iter().all(|x| x["name"].as_str().is_some_and(|n| !n.is_empty())));
}

#[test]
fn every_topic_of_a_question_and_of_a_talk_has_a_card() {
    let v = Viewer { country: Some(find("POL")), omniscient: false };
    let s = game("topics", "POL", "en", None);
    let known = ni_server::content::Content::of(&data()).why.words.keys().cloned().collect::<Vec<_>>();
    s.with(|g| {
        for t in known.iter().map(String::as_str).chain(ni_server::dialogue::TOPICS.iter().map(|t| t.1)) { assert!(ni_server::cards::card(g, v, &json!({"topic": t, "months": 12})).is_ok(), "{t}"); }
        Ok(())
    }).unwrap();
}

#[test]
fn an_address_records_promises_and_moves_the_line_of_the_party() {
    let text = "Rodacy! Obniżymy VAT do 15 procent. Rynek poradzi sobie lepiej niż urzędnik.";
    let url = stub(|_| (200, json!({"topic": "reform", "promises": [{"quote": "Obniżymy VAT do 15 procent", "order": "VAT 15 procent"}, {"quote": "zamek dla każdego", "order": "VAT 5 procent"}], "positions": [{"axis": "econ", "direction": 1.0, "quote": "Rynek poradzi sobie lepiej niż urzędnik"}]})));
    let c = find("POL");
    for (name, url) in [("speech", Some(url)), ("speech-off", None)] {
        let model = url.is_some();
        let s = game(name, "POL", "pl", url);
        let r = s.read_speech(c, text).unwrap();
        assert_eq!((r["params"]["topic"].as_str(), r["params"]["ops"][0]["value"].as_f64(), r["promises"].as_array().unwrap().len(), r["positions"].as_array().unwrap().len()), (Some("reform"), Some(0.15), 1, usize::from(model)), "{r}");
        s.with_idle(|g| {
            let lead = |g: &ni_server::game::Game| { let p = &g.engine.world.country(c).politics; let l = p.government.coalition.first().copied().unwrap() as usize; (p.parties[l].views[0], p.pledges.iter().filter(|x| x.to.is_none() && x.who.is_none() && x.made == g.engine.world.date).count()) };
            let before = lead(g);
            g.engine.execute(Command::new(c, Source::Player, "politics.address", r["params"].clone()))?;
            let after = lead(g);
            assert_eq!(after.1, before.1 + 1);
            if model { assert!((after.0 - before.0 - 0.04).abs() < 1e-6 || before.0 > 0.96, "{before:?} {after:?}"); } else { assert_eq!(after.0, before.0); }
            Ok(())
        }).unwrap();
    }
}

#[test]
fn a_leader_who_plays_orders_the_estimate_from_a_minister_and_gets_a_range() {
    let c = find("POL");
    let v = Viewer { country: Some(c), omniscient: false };
    let s = game("study", "POL", "pl", None);
    let ask = "Co będzie, jeśli podniosę VAT do 30%?";
    let capital = |x: f64| s.with_idle(|g| { g.engine.world.country_mut(c).politics.capital = x; Ok(()) }).unwrap();
    let left = || s.with(|g| Ok(g.engine.world.country(c).politics.capital)).unwrap();
    let price = ni_server::content::Content::of(&data()).why.study_capital;
    capital(30.0);
    let first = s.why(v, ask).unwrap()["forecast"].clone();
    let minister = holder(&s, c, Office::Finance);
    assert_eq!((first["figures"].as_array().map(Vec::len), first["offer"]["capital"].as_f64(), first["adviser"]["id"].as_str(), left()), (Some(0), Some(price), Some(EntityRef::Person(minister).to_string().as_str()), 30.0), "{first}");
    let got = s.study(v, ask).unwrap()["forecast"].clone();
    assert_eq!((left(), got["copies"].as_u64(), got["offer"].is_null()), (30.0 - price, Some(3), true), "{got}");
    let prices = got["figures"].as_array().unwrap().iter().find(|x| x["topic"] == "inflation").unwrap_or_else(|| panic!("{got}"));
    let (low, high) = (prices["change"][0].as_f64().unwrap(), prices["change"][1].as_f64().unwrap());
    assert!(low > 0.0 && high > low, "{prices}");
    assert!(s.study(v, "Dlaczego rosną ceny?").is_err());
    capital(price - 0.5);
    assert!(s.study(v, ask).unwrap_err().contains("not enough political capital"));
    assert_eq!(left(), price - 0.5);
    s.with_idle(|g| { let w = &mut g.engine.world; w.country_mut(c).politics.offices.retain(|o| !matches!(o.0, Office::Finance | Office::Economy)); w.country_mut(c).politics.capital = 30.0; Ok(()) }).unwrap();
    assert!(s.study(v, ask).unwrap_err().contains("vacant"));
}

#[test]
fn a_minister_is_dismissed_and_replaced_by_words() {
    let s = game("staff", "POL", "pl", None);
    let c = find("POL");
    let own = Viewer { country: Some(c), omniscient: false };
    let (old, next, free) = s.with(|g| {
        let list = g.engine.query(own, "politics.candidates", &json!({"office": "finance", "limit": 3}))?;
        let id = |x: &Value| x["id"].as_str().unwrap().to_string();
        let free = list["list"].as_array().unwrap().iter().find(|x| x["problem"].is_null()).unwrap();
        Ok((id(&list["holder"]), id(free), free["name"].as_str().unwrap().to_string()))
    }).unwrap();
    s.with(|g| {
        let e = &g.engine;
        let shown = reader::question(e, c, "pl", "Zwolnij ministra finansów").turns[0].text.clone();
        assert!(shown.contains(&format!("finance: {old} ")) && shown.contains(&format!("{next} {free}")), "{shown}");
        let text = format!("Zwolnij ministra finansów. Mianuj {free} ministrem finansów.");
        let form = |action: &str, params: Value| json!({"quote": if action.ends_with("dismiss") { "Zwolnij ministra finansów".to_string() } else { format!("Mianuj {free} ministrem finansów") }, "op": "decision", "action": action, "params": params.to_string(), "refused": false});
        let read = |changes: Value| reader::interpret(e, c, "pl", &text, &json!({"title": "T", "explanation": "", "unsupported": [], "changes": changes}));
        let r = read(json!([form("politics.dismiss", json!({"office": "finance"})), form("politics.appoint", json!({"office": "finance", "person": next})), form("politics.appoint", json!({"office": "finance", "person": free})), form("politics.appoint", json!({"office": "finance", "person": "Zxqv Qwx"}))]));
        assert_eq!((r.actions.len(), r.faults.len()), (3, 1), "{:?} {:?}", r.actions, r.faults);
        assert_eq!((r.actions[1]["params"]["person"].as_str(), r.actions[2]["params"]["person"].as_str(), r.actions[1]["problem"].is_null()), (Some(next.as_str()), Some(next.as_str()), true), "{:?}", r.actions);
        assert!(r.actions[1]["name"].as_str().unwrap().contains(&free) && r.actions[1]["name"].as_str().unwrap().contains("finans"));
        Ok(())
    }).unwrap();
    let plain = |text: &str| s.translate_law(c, text).unwrap()["actions"].as_array().unwrap().iter().map(|a| (a["action"].as_str().unwrap().to_string(), a["params"].clone())).collect::<Vec<_>>();
    assert_eq!(plain("Zdymisjonuj ministra finansów"), [("politics.dismiss".to_string(), json!({"office": "finance"}))]);
    assert_eq!(plain("Fire the minister of health"), [("politics.dismiss".to_string(), json!({"office": "health"}))]);
    assert_eq!(plain(&format!("Mianuj ministrem finansów: {free}")), [("politics.appoint".to_string(), json!({"office": "finance", "person": next}))]);
    assert!(plain("Zwolnij małe firmy z podatku").is_empty());
    s.with_idle(|g| { g.engine.world.country_mut(c).politics.capital = 40.0; g.engine.execute(Command::new(c, Source::Player, "politics.appoint", json!({"office": "finance", "person": next}))) }).unwrap();
    assert_eq!(EntityRef::Person(holder(&s, c, Office::Finance)).to_string(), next);
}

#[test]
fn a_treaty_agreed_in_a_talk_is_still_weighed_by_the_other_state() {
    let c = find("POL");
    let own = |k: &str, to: CountryId| Command::new(c, Source::Player, "nations.treaty", json!({"country": EntityRef::Country(to), "kind": k}));
    let probe = ni_server::new_engine(data(), 7, "pl");
    let kinds = probe.actions().find(|a| a.id == "nations.treaty").and_then(|a| a.params.iter().find_map(|p| if let ParamKind::Choice { options } = &p.kind { Some(options.clone()) } else { None })).unwrap();
    let chances: Vec<(f64, CountryId, String)> = probe.world.country_ids().filter(|t| *t != c && probe.world.country(*t).full()).flat_map(|t| kinds.iter().map(move |k| (t, k.clone()))).filter_map(|(t, k)| Some((probe.preview(&own(&k, t)).ok()?.success?, t, k))).collect();
    let best = |up: bool| chances.iter().max_by(|a, b| if up { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) }).unwrap().clone();
    for (name, (chance, to, kind)) in [("treaty-yes", best(true)), ("treaty-no", best(false))] {
        let k = kind.clone();
        let agreed = json!([{"action": "nations.treaty", "kind": k, "secret": false, "scope": "threats", "summary": "Podpiszemy ten traktat."}]);
        let s = game(name, "POL", "pl", Some(stub(move |_| (200, say("Zgoda.", "none", agreed.clone(), json!([]))))));
        let p = s.with(|g| Ok(g.engine.world.country(to).politics.leader())).unwrap();
        let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Podpiszmy ten traktat."})).unwrap();
        s.with_idle(|g| {
            let e = &mut g.engine;
            e.world.country_mut(c).politics.capital = 50.0;
            let t = e.world.talks.iter().find(|t| t.with == p).unwrap();
            assert_eq!(t.pending.iter().map(|q| (q.action.as_str(), q.params["kind"].as_str())).collect::<Vec<_>>(), [("nations.treaty", Some(kind.as_str()))], "{r}");
            let had = e.world.diplomacy.treaties.len();
            let id = t.id;
            let expected = e.preview(&Command::new(c, Source::Player, "people.confirm", json!({"talk": id, "index": 0})))?.success.unwrap();
            let out = e.execute(Command::new(c, Source::Player, "people.confirm", json!({"talk": id, "index": 0})))?;
            assert_eq!((out.data["accepted"].as_bool(), e.world.diplomacy.treaties.len() - had), (Some(chance > 0.5), usize::from(chance > 0.5)), "{name} {chance} {expected} {kind}");
            assert!(e.world.country(c).politics.capital < 50.0, "a proposal costs capital");
            Ok(())
        }).unwrap();
    }
}

#[test]
fn a_partner_about_to_leave_says_why_and_a_promise_to_its_leader_binds_the_government() {
    let s = game("partner", "POL", "pl", None);
    let c = find("POL");
    let d = data();
    let (i, who) = s.with_idle(|g| {
        let w = &mut g.engine.world;
        let p = &mut w.country_mut(c).politics;
        let (i, who) = p.government.coalition.iter().skip(1).find_map(|i| Some((*i, p.parties[*i as usize].leader?))).expect("a partner with a leader");
        p.tenure.books.entry(i).or_default().sore = 2.0;
        p.parties[i as usize].relation = -0.2;
        Ok((i, who))
    }).unwrap();
    let place = |s: &Shared| s.with(|g| Ok(ni_server::dialogue::knowledge(&g.engine, c, who)["own_place_in_the_coalition"].clone())).unwrap();
    let v = place(&s);
    let reason = v["strongest_reason_to_leave"].as_str().unwrap_or_else(|| panic!("{v}")).to_string();
    assert!(v["speaks_for_leaving"].as_array().unwrap().iter().any(|x| x == d.text("pl", "why.tenure.pledges")) && v["what_would_keep_the_party"].is_string(), "{v}");
    let r = s.talk(c, &json!({"person": EntityRef::Person(who), "text": "Dlaczego chcecie wyjść z koalicji?"})).unwrap();
    let reply = r["outcome"]["data"]["reply"].as_str().unwrap();
    assert!(reply.contains(&reason) && !reply.contains('{'), "{reply}");
    s.with_idle(|g| {
        let e = &mut g.engine;
        let step = |p: &PolicyDef, up: f64| { let now = e.world.country(c).policies[d.find_policy(&p.id).unwrap().i()]; ni_core::laws::LawOp::SetPolicy { policy: p.id.clone(), value: (now + up * (p.max - p.min)).clamp(p.min, p.max) } };
        let law = d.policies.iter().flat_map(|p| [0.2, -0.2].map(|k| vec![step(p, k)])).find(|o| ni_politics::answers_to(&e.world, &d, c, who, o).is_some() && e.preview(&Command::new(c, Source::Player, "politics.promise", json!({"person": EntityRef::Person(who), "ops": o}))).is_ok()).expect("a law the party likes");
        let months = ni_politics::answers_to(&e.world, &d, c, who, &law).unwrap().1;
        e.execute(Command::new(c, Source::Player, "politics.promise", json!({"person": EntityRef::Person(who), "ops": law}))).unwrap();
        let today = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        let vow = p.pledges.iter_mut().find(|x| x.who == Some(who)).unwrap();
        assert_eq!((vow.to, vow.due), (Some(i), today.plus(months)));
        vow.due = today;
        Ok(())
    }).unwrap();
    assert_eq!(place(&s)["promises_still_open"].as_array().unwrap().len(), 1);
    s.with_idle(|g| { g.engine.step_month(&[]); let w = &g.engine.world; assert_eq!(w.country(c).politics.tenure.books.get(&i).map(|b| b.broken), Some(1)); assert!(w.person(who).memories.iter().any(|m| m.key == "memory.promise_broken")); Ok(()) }).unwrap();
}

#[test]
fn persons_and_papers_know_hospitals_prisons_the_debt_and_the_government() {
    let s = game("affairs", "POL", "pl", None);
    let c = find("POL");
    let p = holder(&s, c, Office::Finance);
    s.with_idle(|g| {
        for _ in 0..4 { g.engine.step_month(&[]); }
        let e = &g.engine;
        let v = ni_server::dialogue::knowledge(e, c, p);
        let h = &e.world.country(c).society.hospitals;
        assert_eq!(v["hospitals"]["wait_for_planned_treatment"]["now"], format!("{:.1} weeks", h.wait), "{}", v["hospitals"]);
        assert!(v["hospitals"]["people_waiting"]["trend"].is_string() && v["prisons"]["prisoners"]["now"].is_string() && v["public_debt"]["debt_to_gdp"]["now"].is_string() && v["government_now"]["seats_needed_for_a_majority"].is_number(), "{v}");
        let issue = json!({"articles": [{"title": "T", "body": "B.", "event": 0, "who": []}]});
        assert!(ni_server::editorial::sheets(e, c, "pl", &issue).1[0]["background"]["government"]["kind"].is_string());
        for (key, k) in [("hospital.full", "hospitals"), ("prison.riot", "prisons"), ("credit_arrears", "public_debt")] { assert!(ni_server::affairs::beside(e, c, "pl", key)[k].is_object(), "{key}"); }
        assert_eq!(ni_server::affairs::beside(e, c, "pl", "politics.court_case"), json!({}));
        Ok(())
    }).unwrap();
    let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": "Podniosę płacę minimalną o 10 procent."})).unwrap();
    s.with(|g| { let t = g.engine.world.talks.iter().find(|t| t.with == p).unwrap(); assert!(t.pending.iter().any(|q| q.action == "politics.promise"), "{r}"); Ok(()) }).unwrap();
}
