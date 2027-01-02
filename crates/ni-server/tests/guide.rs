use ni_core::prelude::*;
use ni_server::{game::Shared, guide::{actions, alerts, briefing, compendium, tasks, trial, turn::Rules}, views::handle};
use std::{path::Path, sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};

fn data() -> Arc<GameData> { Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap()) }
fn game(name: &str) -> Arc<Shared> {
    let dir = std::env::temp_dir().join(format!("ni-{name}-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    s
}
fn ask(s: &Arc<Shared>, m: &str, p: Value) -> Value { handle(s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}")) }
fn turn(s: &Arc<Shared>) {
    ask(s, "game.end_turn", json!({}));
    let began = Instant::now();
    while s.pending.load(Ordering::SeqCst) > 0 || s.running.load(Ordering::SeqCst) { assert!(began.elapsed() < Duration::from_secs(120), "the turn does not end"); std::thread::sleep(Duration::from_millis(20)); }
}

#[test]
fn the_rules_of_the_page_name_events_figures_and_pages_that_exist() {
    let d = data();
    let r = Rules::of(&d);
    let mut bad: Vec<String> = r.bodies.iter().flat_map(|b| &b.events).chain(&r.states).filter(|k| !d.has_text(&format!("event.{k}.title"))).map(|k| format!("no event {k}")).collect();
    bad.extend(r.bodies.iter().map(|b| b.id.as_str()).chain(["neighbours", "abroad"]).filter(|k| !d.has_text(&format!("guide.body.{k}"))).map(|k| format!("no name of {k}")));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_page_of_a_turn_tells_what_moved_who_decided_and_what_an_order_did() {
    let s = game("guide");
    let before = ask(&s, "guide.turn", json!({}));
    assert_eq!((before["months"].as_u64(), before["orders"].as_array().map(Vec::len)), (Some(0), Some(0)));
    assert!(before["waits"].as_array().is_some_and(|x| x.iter().all(|w| w["title"].is_string() || w["kind"] == "election")), "{}", before["waits"]);
    ask(&s, "action.execute", json!({"action": "politics.bill", "params": {"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.24}]}}));
    turn(&s);
    let x = ask(&s, "guide.turn", json!({}));
    assert_eq!(x["months"], 1);
    let list = x["figures"]["list"].as_array().unwrap();
    assert!(!list.is_empty() && list.iter().all(|f| f["times"].as_f64().unwrap() >= 1.0 && f["from"] != f["to"]), "{list:?}");
    let o = &x["orders"][0];
    assert_eq!((o["action"].as_str(), o["state"].as_str(), o["fresh"].as_bool()), (Some("politics.bill"), Some("debate"), Some(true)), "{o}");
    assert!(x["waits"].as_array().unwrap().iter().any(|w| w["kind"] == "bill" && w["title"] == "A higher VAT"), "{}", x["waits"]);
    println!("{}", serde_json::to_string_pretty(&x).unwrap());
    for _ in 0..4 { turn(&s); }
    println!("{}", serde_json::to_string_pretty(&ask(&s, "guide.turn", json!({"lang": "pl"}))).unwrap());
    let began = Instant::now();
    let all = ask(&s, "world.events", json!({"country": "POL"}));
    println!("{} events in {} ms", all.as_array().unwrap().len(), began.elapsed().as_millis());
    let told: Vec<Value> = all.as_array().unwrap().iter().filter(|x| x["explained"] == true).cloned().collect();
    println!("{} events lead to the compendium", told.len());
    assert!(!told.is_empty());
    for x in told.iter().take(20) { assert!(!ask(&s, "guide.index", json!({"event": x["id"]}))["entries"].as_array().unwrap().is_empty(), "{x}"); println!("{}: {:?}", x["title"], ask(&s, "guide.index", json!({"event": x["id"]}))["entries"].as_array().unwrap().iter().map(|k| k["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()); }
}

#[test]
fn every_task_of_a_first_game_has_its_words_figures_and_orders() {
    let d = data();
    let mut bad = vec![];
    let tabs: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../client/ui/shell/book.gd")).unwrap().split_once("const DOMAINS := ").and_then(|x| x.1.split_once("\n]\n")).map(|x| format!("{}]", x.0.trim_end().trim_end_matches(',')).replace(",\n\t]", "]")).unwrap()).unwrap();
    let pages: Vec<String> = tabs.as_array().unwrap().iter().flat_map(|x| x["areas"].as_array().unwrap()).flat_map(|a| a["tabs"].as_array().unwrap().iter().map(|t| format!("{}/{}", a["of"].as_str().unwrap(), t.as_str().unwrap()))).collect();
    for t in &tasks::Rules::of(&d).tasks {
        bad.extend(["", ".about", ".how"].iter().map(|k| format!("guide.task.{}{k}", t.id)).filter(|k| !d.has_text(k)));
        bad.extend(t.facts.iter().filter(|k| d.concepts.find(k).is_none()).cloned());
        bad.extend(t.look.iter().filter(|k| !pages.contains(k)).cloned());
        for x in t.when.iter().chain(&t.hold).chain(&t.done) {
            let other = match &x.2 { tasks::Side::Fact(f) => Some(f.trim_start_matches("was:")), tasks::Side::Number(_) => None };
            bad.extend([Some(x.0.as_str()), other].into_iter().flatten().filter(|k| !k.starts_with("given:") && !tasks::BUILT.contains(k) && d.concepts.find(k).is_none()).map(String::from));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_first_game_begins_with_tasks_of_its_state_and_a_law_ticks_one() {
    let s = game("tasks");
    let ids = |x: &Value, done: bool| x["tasks"].as_array().unwrap().iter().filter(|t| t["done"].is_null() != done).map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let first = ask(&s, "guide.tasks", json!({}));
    println!("POL {}", serde_json::to_string_pretty(&first).unwrap());
    for k in ["turn", "procedure", "law", "coalition", "war_near", "election"] { assert!(ids(&first, false).iter().any(|x| x == k), "{k} is not among {:?}", ids(&first, false)); }
    assert!(ids(&first, true).is_empty(), "{:?}", ids(&first, true));
    for t in first["tasks"].as_array().unwrap() { assert!(!t["look"].as_array().unwrap().is_empty() && t["title"] != json!(format!("guide.task.{}", t["id"].as_str().unwrap())), "{t}"); }

    raise_vat(&s);
    turn(&s);
    let then = ask(&s, "guide.tasks", json!({"lang": "pl"}));
    println!("{:?} done, {:?} open", ids(&then, true), ids(&then, false));
    for k in ["turn", "law"] { assert!(ids(&then, true).iter().any(|x| x == k), "{k} is not done: {then}"); }
}

fn raise_vat(s: &Arc<Shared>) {
    s.with_idle(|g| { let c = g.engine.data.find_country("POL").unwrap(); g.engine.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": "A higher VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}))).map(|_| ()) }).unwrap();
}
fn ni_core_matter(s: &Arc<Shared>) -> String { s.with(|g| Ok(g.engine.data.book.of("declaration").next().unwrap().id.clone())).unwrap() }

#[test]
fn the_compendium_holds_every_card_law_and_order_and_leads_both_ways() {
    let s = game("compendium");
    let d = data();
    let r = compendium::Rules::of(&d);
    let known: Vec<String> = ni_politics::drafting::schema(&d, &[])["properties"]["changes"]["items"]["anyOf"].as_array().unwrap().iter().map(|x| x["properties"]["op"]["enum"][0].as_str().unwrap().to_string()).collect();
    let lost: Vec<&String> = known.iter().filter(|k| !r.laws.contains(k)).collect();
    assert!(lost.is_empty(), "{lost:?}");
    for lang in ["pl", "en"] {
        let all = ask(&s, "guide.index", json!({"lang": lang}));
        let list = all["entries"].as_array().unwrap();
        let bad: Vec<&Value> = list.iter().filter(|e| { let (n, a) = (e["name"].as_str().unwrap(), e["about"].as_str().unwrap()); n.is_empty() || a.is_empty() || n.starts_with("guide.") || n.starts_with("action.") || n.starts_with("concept.") || a.starts_with("concept.") || a.starts_with("action.") }).map(|e| &e["id"]).collect();
        println!("{lang}: {} entries, {} bytes", list.len(), all.to_string().len());
        assert!(bad.is_empty(), "{bad:?}");
        let ids: std::collections::BTreeSet<&str> = list.iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), list.len(), "an entry stands twice");
        for p in &d.policies { assert!(ids.contains(format!("policy.{}", p.id).as_str()), "{}", p.id); }
        for id in ids.iter().step_by(23) { let e = ask(&s, "guide.entry", json!({"id": id, "lang": lang})); assert!(!e["card"]["name"].as_str().unwrap().is_empty(), "{e}"); }
    }
    let card = ask(&s, "explain.card", json!({"topic": "policy.vat"}));
    assert_eq!(card["entry"]["entry"], "policy.vat", "{card}");
}

#[test]
fn an_order_says_before_it_is_sent_what_the_budget_gains() {
    let s = game("offer");
    let offer = ask(&s, "guide.offer", json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}]}));
    let y = &offer["yield"];
    assert!(offer["touches"] == true && y["own"] == true && y["clear"] == true && y["low"].as_f64().unwrap() > 0.0 && y["high"].as_f64() > y["low"].as_f64(), "{offer}");
    assert_eq!(ask(&s, "guide.offer", json!({"action": "politics.address", "params": {"topic": "economy"}}))["touches"], false);
    for a in &trial::Rules::of(&s.data).weighed { assert!(s.data.has_text(&format!("action.{a}")), "{a}"); assert!(ask(&s, "guide.offer", json!({"action": a, "params": {}}))["touches"] == true, "{a}"); }
    let mixed = ask(&s, "guide.offer", json!({"ops": [{"op": "export_ban", "good": "small_arms", "on": true}, {"op": "declaration", "matter": ni_core_matter(&s), "on": true}]}));
    assert_eq!((mixed["yield"]["clear"].as_bool(), mixed["yield"]["unknown"].as_array().map(Vec::len), mixed["yield"]["quiet"].as_array().map(Vec::len)), (Some(false), Some(1), Some(1)), "{mixed}");
    assert!(handle(&s, 0, "guide.try", &json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.25}], "years": 2})).is_err());
    raise_vat(&s);
    turn(&s);
    let law = s.with(|g| Ok(g.engine.world.country(g.engine.data.find_country("POL").unwrap()).politics.laws.iter().find(|l| l.title == "A higher VAT").unwrap().cause.0)).unwrap();
    let undone = ask(&s, "guide.offer", json!({"action": "politics.repeal", "params": {"law": law}}));
    assert!(undone["touches"] == true && undone["yield"]["high"].as_f64().unwrap() < 0.0, "{undone}");
}

#[test]
fn a_law_and_its_entry_lead_to_each_other() {
    let s = game("links");
    raise_vat(&s);
    turn(&s);
    let e = ask(&s, "guide.entry", json!({"id": "policy.vat"}));
    let law = &e["laws"][0];
    assert_eq!(law["title"], "A higher VAT", "{e}");
    let back = ask(&s, "guide.index", json!({"law": law["id"]}));
    assert!(back["of"] == "A higher VAT" && ["policy.vat", "law.set_policy"].iter().all(|k| back["entries"].as_array().unwrap().iter().any(|x| x["id"] == *k)), "{back}");
}

#[test]
#[ignore = "calculates nine worlds for a year"]
fn an_order_is_tried_beside_worlds_without_it() {
    let s = game("trial");
    let r = ask(&s, "guide.try", json!({"ops": [{"op": "set_policy", "policy": "vat", "value": 0.265}], "years": 1}));
    let began = Instant::now();
    while ask(&s, "lab.status", json!({}))["running"] == true { assert!(began.elapsed() < Duration::from_secs(1800), "the trial does not end"); std::thread::sleep(Duration::from_secs(1)); }
    let name = ask(&s, "lab.status", json!({}))["result"].as_str().unwrap_or(r["name"].as_str().unwrap()).to_string();
    let x = ask(&s, "guide.tried", json!({"name": name}));
    println!("{:.0} s, {}", began.elapsed().as_secs_f64(), serde_json::to_string_pretty(&x).unwrap());
    assert_eq!((x["months"].as_i64(), x["refused"].is_null()), (Some(12), true), "{x}");
    let balance = x["rows"].as_array().unwrap().iter().find(|r| r["topic"] == "balance_gdp").unwrap();
    assert!(balance["real"] == true && balance["value"].as_f64().unwrap() > 0.0, "{balance}");
}

#[test]
fn the_budget_forecast_is_our_own_where_measured_and_wide_where_not() {
    let s = game("yields");
    let d = s.data.clone();
    s.with(|g| {
        let w = &g.engine.world;
        let (mut own, mut wide) = (0, 0);
        for c in w.countries.iter().filter(|c| c.alive()) {
            let vat = c.policy(d.policy("vat"));
            let y = ni_politics::yields::expected(c, &d, &[LawOp::SetPolicy { policy: "vat".into(), value: vat + 0.01 }]);
            assert!(y.low <= y.high && y.low.is_finite() && y.high.is_finite(), "{} {y:?}", c.iso3);
            if y.own { own += 1; } else { wide += 1; }
            assert_eq!(y.own, c.full(), "{}", c.iso3);
        }
        println!("{own} states measured, {wide} by the others");
        Ok(())
    }).unwrap();
}

#[test]
fn every_order_of_the_table_is_offered_with_its_page_and_alerts_lead_somewhere() {
    let s = game("offered");
    let table: Vec<String> = s.with(|g| Ok(actions::given(g).map(|a| a.id.clone()).collect())).unwrap();
    let rule = actions::Rules::of(&data()).clone();
    let lost: Vec<&String> = table.iter().filter(|a| rule.page(a).is_none()).collect();
    assert!(lost.is_empty(), "no page gives {lost:?}");
    let unknown: Vec<&String> = rule.pages.values().flatten().filter(|a| !table.contains(a)).collect();
    assert!(unknown.is_empty(), "the table has no {unknown:?}");
    let began = Instant::now();
    let all = ask(&s, "guide.actions", json!({}));
    let list = all["actions"].as_array().unwrap();
    println!("{} orders in {} ms", list.len(), began.elapsed().as_millis());
    for x in list.iter().filter(|x| !x["blocked"].is_null()) { println!("{} blocked: {}", x["id"], x["blocked"]); }
    assert_eq!(list.len(), table.len());
    assert!(list.iter().all(|x| x["order"]["action"] == x["id"] && x["needs"].is_array() && !x["title"].as_str().unwrap().starts_with("action.") && !x["text"].as_str().unwrap().starts_with("action.")), "{all}");
    assert!(!ask(&s, "guide.actions", json!({"page": "cabinet/government"}))["actions"].as_array().unwrap().is_empty());
    let there = ask(&s, "guide.actions", json!({"page": "country/diplomacy", "item": "country:0"}));
    for x in there["actions"].as_array().unwrap().iter().filter(|x| x["order"]["params"].as_object().is_some_and(|p| !p.is_empty())) { println!("{} at {}: {}", x["id"], x["order"]["params"], x["blocked"]); assert!(x["needs"].as_array().unwrap().iter().all(|k| x["order"]["params"].get(k.as_str().unwrap()).is_none()), "{x}"); }
    let placed: Vec<(String, Value)> = s.with(|g| Ok(actions::given(g).map(|a| (a.id.clone(), Value::Object(a.params.iter().filter(|p| matches!(p.kind, ParamKind::Country | ParamKind::Region)).map(|p| (p.id.clone(), json!(0))).collect()))).collect())).unwrap();
    for (id, params) in placed.iter().filter(|x| x.1.as_object().is_some_and(|p| !p.is_empty())) {
        if let Err(e) = handle(&s, 0, "action.preview", &json!({"action": id, "params": params})) {
            assert!(!params.as_object().unwrap().keys().any(|k| e.contains(&format!("“{k}” must be text"))), "{id} does not take a place by its number: {e}");
        }
    }
    for lang in ["pl", "en"] {
        let a = ask(&s, "guide.alerts", json!({"lang": lang}));
        let list = a["alerts"].as_array().unwrap();
        for x in list { println!("{:.2} {} | {} -> {}", x["weight"].as_f64().unwrap(), x["title"].as_str().unwrap(), x["text"].as_str().unwrap(), x["open"]); }
        assert!(!list.is_empty() && list.iter().all(|x| !x["title"].as_str().unwrap().contains(['{', '#']) && !x["text"].as_str().unwrap().contains(['{', '#'])));
        assert_eq!(list.iter().filter(|x| x["kind"] == "war_near").count(), 1, "one war next door is one alert: {a}");
    }
    let d = data();
    assert!(alerts::KINDS.iter().all(|k| d.has_text(&format!("guide.alert.{k}")) && d.has_text(&format!("guide.alert.{k}.about"))));
}

#[test]
fn the_briefing_names_what_is_worst_in_any_state_and_what_answers_it() {
    let d = data();
    let r = briefing::Rules::of(&d);
    let mut bad: Vec<String> = r.problems.iter().flat_map(|x| ["", ".figure", ".about", ".left"].map(|k| format!("guide.problem.{}{k}", x.id))).filter(|k| !d.has_text(k)).collect();
    bad.extend(r.problems.iter().filter(|x| x.facts.iter().chain([&x.topic]).any(|k| d.concepts.find(k).is_none()) || !x.figure.is_empty() && !briefing::BUILT.contains(&x.figure.as_str()) || !r.families.contains_key(&x.family)).map(|x| x.id.clone()));
    bad.extend(r.families.values().flatten().filter(|k| !ni_cabinet::steer::PRIORITIES.contains(&k.as_str())).cloned());
    assert!(bad.is_empty(), "{bad:?}");
    let s = game("briefing");
    let began = Instant::now();
    let b = ask(&s, "guide.briefing", json!({"lang": "pl"}));
    println!("{} ms, {} bytes", began.elapsed().as_millis(), b.to_string().len());
    let list = b["problems"].as_array().unwrap();
    for (n, x) in list.iter().enumerate() {
        assert!(x["far"].as_f64().unwrap() > 0.0 && !x["title"].as_str().unwrap().contains('{') && (!x["laws"].as_array().unwrap().is_empty() || !x["do"].as_array().unwrap().is_empty()), "{x}");
        assert!(list[..n].iter().all(|y| y["family"] != x["family"] && y["far"].as_f64() >= x["far"].as_f64()), "{}", x["id"]);
    }
    assert!(b["first"] == true && b["ready"] == false && !list.is_empty());
    ask(&s, "action.execute", json!({"action": "cabinet.priorities", "params": {"first": "growth"}}));
    assert_eq!(ask(&s, "guide.briefing", json!({}))["ready"], false);
    let law = list.iter().flat_map(|x| x["laws"].as_array().unwrap()).next().unwrap();
    ask(&s, "action.execute", json!({"action": "politics.bill", "params": {"title": law["title"], "ops": law["ops"]}}));
    assert_eq!(ask(&s, "guide.briefing", json!({}))["ready"], true);
    turn(&s);
    assert_eq!(ask(&s, "guide.briefing", json!({}))["first"], false);
}

#[test]
fn goals_come_from_the_programme_and_have_a_measure_a_date_and_a_price() {
    let d = data();
    let s = game("goals");
    let g = ask(&s, "guide.goals", json!({"lang": "en"}));
    let list = g["goals"].as_array().unwrap().clone();
    assert!(!list.is_empty() && list.iter().all(|x| x["kept"].is_null() && x["left"].as_i64().unwrap() > 0 && x["points"][0]["target"].is_string() && x["law"]["vote"].is_object()), "{list:?}");
    let figures = g["figures"].as_array().unwrap();
    assert!(ni_politics::goals::FIGURES.iter().all(|k| d.concepts.find(k).is_some_and(|x| x.1.good != 0)) && figures.len() > 8 && figures.iter().all(|f| f["spread"].as_f64().unwrap() > 0.0), "{figures:?}");
    let jobs = figures.iter().find(|f| f["topic"] == "unemployment").unwrap()["now"].as_f64().unwrap();
    assert!(handle(&s, 0, "action.execute", &json!({"action": "politics.goal", "params": {"figure": "unemployment", "value": jobs + 0.01}})).unwrap_err().contains("more than there is today"));
    ask(&s, "action.execute", json!({"action": "politics.goal", "params": {"figure": "unemployment", "value": jobs - 0.01, "months": 12}}));
    assert!(handle(&s, 0, "action.execute", &json!({"action": "politics.goal", "params": {"figure": "unemployment", "value": jobs - 0.02}})).unwrap_err().contains("already a goal"));
    let partner = g["programme"].as_array().unwrap().iter().find(|p| p["lead"] == false && !p["points"].as_array().unwrap().is_empty()).unwrap().clone();
    ask(&s, "action.execute", json!({"action": "politics.adopt", "params": {"party": partner["party"], "ops": partner["points"][0]["ops"]}}));
    let now = ask(&s, "guide.goals", json!({"lang": "en"}));
    let of = |now: &Value, f: &dyn Fn(&Value) -> bool| now["goals"].as_array().unwrap().iter().find(|x| f(x)).unwrap().clone();
    let own = of(&now, &|x| x["figure"]["topic"] == "unemployment");
    assert!(own["left"] == 12 && own["done"] == 0.0 && own["state"] == "on" && own["stake"]["missed"].as_f64().unwrap() < 0.0, "{own}");
    let theirs = of(&now, &|x| x["to"]["party"] == partner["party"]);
    assert!(theirs["pull"]["missed"].as_f64().unwrap() > theirs["pull"]["now"].as_f64().unwrap(), "{theirs}");
    let trust = |s: &Shared| s.with(|g| Ok(g.engine.world.country(g.meta.players[0].country.unwrap()).politics.legitimacy)).unwrap();
    let before = trust(&s);
    ask(&s, "action.execute", json!({"action": "politics.drop_goal", "params": {"goal": own["id"]}}));
    assert!(trust(&s) < before);
    ask(&s, "action.execute", json!({"action": "politics.drop_goal", "params": {"goal": theirs["id"]}}));
    let end = ask(&s, "guide.goals", json!({"brief": true}));
    assert_eq!(end["goals"].as_array().unwrap().iter().filter(|x| x["state"] == "broken").count(), 2);
}
