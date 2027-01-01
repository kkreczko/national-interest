use ni_core::prelude::*;
use ni_llm::{Config, Kind, Provider, Reply};
use ni_server::{game::{Shared, control}, minds};
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::{Child, Command as Run}, sync::{Arc, OnceLock}, time::{Duration, Instant}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone()
}
fn find(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn part(text: &str, tag: &str) -> Value { serde_json::from_str(text.split(&format!("<{tag}>\n")).nth(1).unwrap().split(&format!("\n</{tag}>")).next().unwrap()).unwrap() }

struct Stand { child: Child, port: u16, kept: PathBuf }
impl Drop for Stand { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
impl Stand {
    fn start(dir: &Path) -> Stand {
        std::fs::create_dir_all(dir).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let kept = dir.join("kept.jsonl");
        let child = Run::new("python3").arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/scripted_model.py")).arg(port.to_string()).arg("--spread").arg("--keep").arg(&kept).spawn().unwrap();
        let t = Instant::now();
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() { assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(50)); }
        Stand { child, port, kept }
    }
    fn asked(&self) -> Vec<(String, Value, Value)> {
        std::fs::read_to_string(&self.kept).unwrap().lines().map(|l| { let v: Value = serde_json::from_str(l).unwrap(); let text = v["asked"]["messages"][1]["content"].as_str().unwrap().to_string(); let (r, m) = (part(&text, "report"), part(&text, "moves")); (text.split("\n\n<report>").next().unwrap().to_string(), r, m) }).collect()
    }
}

fn losing(e: &mut Engine, host: &str) {
    let (d, systems) = (data(), ni_server::systems());
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    let ctx = Ctx { data: &d, seed: e.world.seed, tick: e.tick(), systems: &systems };
    ni_conflict::god::civil_war(&mut e.world, &ctx, find(host), 0.3, None, cause).unwrap();
}

fn forgotten(e: &mut Engine, who: &str) {
    let c = find(who);
    e.world.country_mut(c).ai.recent.clear();
    e.world.diplomacy.threats.retain(|t| t.from != c);
}

#[test]
fn a_year_of_questions_tells_each_actor_what_it_would_know() {
    let dir = std::env::temp_dir().join(format!("ni-minds-told-{}", std::process::id()));
    let stand = Stand::start(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: format!("http://127.0.0.1:{}/v1", stand.port), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(8) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "told", "turn_months": 1})).unwrap();
    ni_server::views::handle(&s, 0, "minds.set", &json!({"settings": {"on": true, "kinds": ["state", "bank", "firm", "person"], "reach": "named", "states": ["RUS", "USA", "CHN"], "wait": "all"}})).unwrap();
    for n in 0..8 {
        if n == 2 { s.with_idle(|g| { losing(&mut g.engine, "PHL"); Ok(()) }).unwrap(); }
        s.with_idle(|g| { forgotten(&mut g.engine, "CHN"); Ok(()) }).unwrap();
        s.end_turn(0).unwrap();
        let t = Instant::now();
        while s.busy() { assert!(t.elapsed() < Duration::from_secs(120), "the turn did not finish"); std::thread::sleep(Duration::from_millis(20)); }
    }
    let asked = stand.asked();
    for x in &asked { assert!(!x.0.contains("carried out in"), "asked before its month: {}", x.0); }
    let of = |k: &str| asked.iter().filter(|x| x.0.starts_with(k)).collect::<Vec<_>>();

    let mut banks: BTreeMap<String, Vec<&(String, Value, Value)>> = BTreeMap::new();
    for x in of("Your bank") { banks.entry(x.1["currency"].as_str().unwrap().into()).or_default().push(x); }
    assert_eq!(banks.len(), 4);
    for (coin, list) in &banks {
        assert!(list.len() >= 3, "{coin}");
        let staff = list[0].2[0]["rate_percent"].as_f64().unwrap() / 100.0;
        assert!((staff - list[0].1["policy_rate_now"].as_f64().unwrap()).abs() < 0.01, "{coin}: the staff proposes {staff}");
        let mut before = String::new();
        for x in list {
            let (told, on) = (x.1["date"].as_str().unwrap(), x.0.split("carried out in ").nth(1).map(|t| t.trim_end_matches('.')));
            assert!(told > before.as_str(), "{coin}: asked in {told} while the decision of {before} waited");
            if !before.is_empty() { assert_eq!(x.1["the_last_decision"]["date"], json!(before)); assert_eq!(x.1["the_last_decision"]["has_taken_effect"], json!(true), "{coin} {told}"); }
            before = on.unwrap_or(told).to_string();
        }
    }

    let fronts = of("You are Stanislav").into_iter().filter(|x| x.1["war"].is_object()).collect::<Vec<_>>();
    assert!(!fronts.is_empty() && fronts[0].1["battles_that_ended_last_month"].is_null());
    let known = |v: &Value| v["from"].as_f64().unwrap() < v["to"].as_f64().unwrap();
    for x in &fronts { assert!(known(&x.1["war"]["exhaustion_of_the_enemy_as_our_services_judge"]) && x.1["war"]["exhaustion_of_the_enemy"].is_null()); }
    let total = |x: &Value| x["war"]["our_losses_in_the_whole_war"].as_f64().unwrap();
    assert!(fronts.len() >= 3 && fronts[0].1["war"]["our_losses_last_month"].is_null());
    assert!(fronts.iter().any(|x| x.1["battles_that_ended_last_month"].as_array().is_some_and(|l| l.iter().any(|b| b["our_losses"].as_f64().unwrap() > 0.0))));
    for x in fronts.windows(2) {
        let (month, grown) = (x[1].1["war"]["our_losses_last_month"].as_f64().unwrap(), total(&x[1].1) - total(&x[0].1));
        assert!(month > 0.0 && (month - grown).abs() <= 100.0, "{}: {month} told, {grown} fell", x[1].1["date"]);
    }

    let states = of("You lead the state");
    let warring = |x: &Value, k: &str| x[k].as_array().unwrap().iter().any(|w| w["defenders"].as_array().unwrap().contains(&json!("Ukraine")));
    let first = |k: &str| states.iter().find(|x| x.0.contains(k)).unwrap();
    assert!(warring(&first("United States").1, "wars_of_other_states") && !warring(&first("United States").1, "wars"));
    assert!(warring(&first("Russia").1, "wars") && known(&first("Russia").1["wars"][0]["their_exhaustion_as_our_services_judge"]));
    let moves: Vec<(&Value, &Value)> = states.iter().flat_map(|x| x.2.as_array().unwrap().iter().map(move |m| (&x.1, m))).collect();
    let act = |k: &str| moves.iter().filter(|m| m.1["act"] == k).collect::<Vec<_>>();
    assert!(act("Arms order").is_empty());
    let troops = act("Troops to help a government");
    assert!(!troops.is_empty() && troops.iter().all(|m| m.1["the_conflict"]["they_fight"].is_string() && m.1["the_conflict"]["rebels"].is_string()));
    for m in &troops { assert!(m.0["countries"].as_array().unwrap().iter().any(|c| c["name"] == m.1["the_conflict"]["they_fight"])); }
    let agents = act("Recruit an agent");
    assert!(!agents.is_empty() && agents.iter().all(|m| m.1["who_that_is"]["post"].is_string()));
    let demands = act("Issue an ultimatum");
    assert!(!demands.is_empty() && demands.iter().all(|m| m.1["the_ultimatum"]["threatened_with"].is_string() && m.1["the_ultimatum"]["months_to_answer"].as_i64().unwrap() > 0));
    assert!(states.iter().any(|x| x.1["what_you_decided_before"].as_array().unwrap().iter().any(|d| !d["what_came_of_it"].as_array().unwrap().is_empty())));
    assert!(states.iter().all(|x| { let v = x.1["recent_events"].as_array().unwrap(); v.iter().enumerate().all(|(i, e)| !v[..i].contains(e)) }));

    for x in of("You are the board") {
        assert!(x.1["shares"]["months_since_last_issue_or_purchase"].as_i64().is_none_or(|n| n < 1200));
        assert_ne!(x.1["books_in_millions_of_the_currency"]["profit_12_months_before"], json!(0.0));
    }

    s.with(|g| {
        let w = &g.engine.world;
        for k in ["RUS", "USA", "CHN"] {
            let orders: Vec<Date> = g.engine.log.iter().filter(|x| x.1.actor == find(k) && x.1.action == "economy.arms_order").map(|x| x.0).collect();
            let all = w.country(find(k)).ai.log.iter().filter(|l| l.1.starts_with("Arms order")).count();
            assert!(orders.is_empty() && all > 0, "{k}: {all} orders of arms in eight months");
        }
        Ok(())
    }).unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_leader_learns_how_an_operation_ended() {
    let mut e = ni_server::new_engine(data(), 7, "en");
    e.execute(control(&data(), find("USA"), &Controller::Llm { profile: String::new() })).unwrap();
    let seat = minds::seats(&e, &e.world.settings.minds, &[]).into_iter().find(|s| s.kind == MindKind::State).unwrap();
    let q = minds::question(&e, &seat).unwrap();
    let i = q.options.iter().position(|o| o.action == "people.source").unwrap();
    minds::settle(&mut e, &q, &Ok(Reply { text: String::new(), json: json!({"strategy": "", "choices": [{"option": i, "reason": "an eye there"}]}), provider: "scripted".into() }));
    let told = |e: &Engine| part(&minds::question(e, &seat).unwrap().ask.request.turns[0].text, "report")["what_you_decided_before"][0]["what_came_of_it"].clone();
    assert_eq!(told(&e)[0], "a source in an institution: still under way");
    for _ in 0..8 { e.step_month(&[]); }
    let end = told(&e)[0].as_str().unwrap().to_string();
    assert!(end.contains("wanted to work for us") || end.contains("agreed to talk"), "{end}");
}

#[test]
fn a_change_of_law_says_which_way_it_goes() {
    let (d, e) = (data(), ni_server::new_engine(data(), 7, "en"));
    let c = find("CZE");
    let now = e.world.country(c).policy(d.policy("immigration"));
    let say = |lang: &str, v: f64| ni_politics::laws::describe_ops_for(&e.world, &d, Some(c), lang, &[LawOp::SetPolicy { policy: "immigration".into(), value: v }]).remove(0);
    assert!(say("en", now - 0.1).contains("lowered from") && say("en", now + 0.1).contains("raised from"));
    assert!(say("pl", now - 0.1).contains("spadek") && say("pl", now + 0.1).contains("wzrost"));
}

#[test]
fn a_state_whose_model_does_nothing_still_orders_arms_as_the_rules_do() {
    let led = ["USA", "CHN", "DEU", "POL"];
    let run = |model: bool| {
        let mut e = ni_server::new_engine(data(), 7, "en");
        if model { for k in led { e.execute(control(&data(), find(k), &Controller::Llm { profile: String::new() })).unwrap(); } }
        for _ in 0..6 {
            for seat in minds::due(&e, &[]).into_iter().filter(|s| s.kind == MindKind::State).collect::<Vec<_>>() {
                let q = minds::question(&e, &seat).unwrap();
                minds::settle(&mut e, &q, &Ok(Reply { text: String::new(), json: json!({"strategy": "", "choices": []}), provider: "scripted".into() }));
            }
            e.step_month(&[]);
        }
        led.map(|k| { let l = &e.world.country(find(k)).ai.log; (l.iter().filter(|x| x.1.starts_with("Arms order")).count(), l.iter().filter(|x| !x.1.starts_with("Arms order")).count()) })
    };
    let (rules, model) = (run(false), run(true));
    println!("orders of arms and other moves in six months: rules {rules:?}, model {model:?}");
    for (i, k) in led.iter().enumerate() { assert!(rules[i].0 >= 3 && model[i].0.abs_diff(rules[i].0) <= 1 && model[i].1 < rules[i].1, "{k}: {:?} against {:?}", model[i], rules[i]); }
}

#[test]
fn a_turn_of_three_months_asks_ahead_only_within_the_turn() {
    let dir = std::env::temp_dir().join(format!("ni-minds-turn-{}", std::process::id()));
    let stand = Stand::start(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: format!("http://127.0.0.1:{}/v1", stand.port), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(8) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "turn", "turn_months": 3})).unwrap();
    ni_server::views::handle(&s, 0, "minds.set", &json!({"settings": {"on": true, "kinds": ["state", "bank"], "reach": "named", "states": ["RUS", "USA", "CHN"], "wait": "all"}})).unwrap();
    s.end_turn(0).unwrap();
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(120), "the turn did not finish"); std::thread::sleep(Duration::from_millis(20)); }
    let first: Vec<(String, String)> = stand.asked().iter().filter(|x| x.1["date"].as_str().unwrap() < "2027-04").map(|x| (x.1["date"].as_str().unwrap().to_string(), x.0.split("carried out in ").nth(1).map_or(x.1["date"].as_str().unwrap().to_string(), |t| t.trim_end_matches('.').to_string()))).collect();
    println!("{first:?}");
    assert!(first.iter().any(|x| x.0 < x.1) && first.iter().all(|x| x.1.as_str() < "2027-04"));
    std::fs::remove_dir_all(&dir).ok();
}
