use ni_core::prelude::*;
use ni_llm::{Answers, Ask, Config, Hub, Kind, LlmError, Provider, Reply, Task};
use ni_server::{game::{Shared, control}, minds::{self, Tape}};
use std::{collections::BTreeSet, path::Path, sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone()
}
fn find(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn world(player: Option<&str>, llm: &[&str]) -> Engine {
    let mut e = ni_server::new_engine(data(), 7, "en");
    if let Some(k) = player {
        e.execute(control(&data(), find(k), &Controller::Player { player: 0 })).unwrap();
        e.execute(Command::new(find(k), Source::System, "cabinet.all", json!({"rein": "run"}))).unwrap();
    }
    for k in llm { e.execute(control(&data(), find(k), &Controller::Llm { profile: "chosen".into() })).unwrap(); }
    e
}
fn on(reach: Reach, kinds: &[MindKind]) -> MindSettings { MindSettings { on: true, kinds: kinds.iter().copied().collect(), reach, every: MindKind::ALL.iter().map(|k| (*k, 1)).collect() } }

struct Fake { say: Box<dyn Fn(&Ask) -> Result<Value, LlmError> + Send + Sync>, asked: Mutex<Vec<Ask>> }
impl Fake { fn new(say: impl Fn(&Ask) -> Result<Value, LlmError> + Send + Sync + 'static) -> Self { Fake { say: Box::new(say), asked: Mutex::new(vec![]) } } }
impl Answers for Fake {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> { self.asked.lock().unwrap().push(a.clone()); (self.say)(a).map(|json| Reply { text: String::new(), json, provider: "scripted".into() }) }
}
fn pick(i: usize) -> Value { json!({"strategy": "a line", "choices": [{"option": i, "reason": "because it was scripted"}]}) }
fn months(e: &mut Engine, a: &dyn Answers, n: usize) { for _ in 0..n { let idle = minds::month(e, a, &[]); e.step_month(&idle); } }

#[test]
fn switched_off_the_world_is_the_same() {
    let (mut plain, mut asked) = (world(Some("POL"), &[]), world(Some("POL"), &[]));
    minds::adopt(&mut asked, &MindSettings { on: false, ..on(Reach::All, &MindKind::ALL) }).unwrap();
    let f = Fake::new(|_| Ok(pick(0)));
    for _ in 0..4 { plain.step_month(&[]); }
    months(&mut asked, &f, 4);
    assert!(f.asked.lock().unwrap().is_empty() && asked.world.minds.is_empty());
    asked.world.settings.minds = MindSettings::default();
    assert_eq!(plain.fingerprint(), asked.fingerprint());
    assert!(!asked.world.settings.edited);
}

#[test]
fn each_actor_takes_the_scripted_choice_and_a_record_can_be_played_again() {
    let mut e = world(Some("POL"), &["DEU"]);
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Cabinet, MindKind::Bank])).unwrap();
    let f = Fake::new(|a| Ok(pick(if a.task == Task::Bank { a.moves.len() - 1 } else { 0 })));
    let start = e.world.country(find("POL")).econ.m.policy_rate;
    months(&mut e, &f, 1);
    let bank = e.world.minds.record.iter().find(|d| d.kind == MindKind::Bank).unwrap().clone();
    assert_eq!((bank.by, bank.country, bank.provider.as_str()), (Decider::Model, find("POL"), "scripted"));
    assert!(bank.differs() && bank.rules[0].action == "minds.staff" && bank.chosen[0].reason == "because it was scripted");
    let named = bank.chosen[0].params["rate"].as_f64().unwrap();
    assert!(named > start && (e.world.country(find("POL")).econ.m.policy_rate - named).abs() < 1e-9);
    assert_eq!(bank.actor, EntityRef::Person(ni_economy::money::governor(&e.world, find("POL")).unwrap()));
    months(&mut e, &f, 4);
    let w = &e.world;
    let state = w.minds.record.iter().find(|d| d.kind == MindKind::State).unwrap();
    assert_eq!((state.by, state.country, state.chosen.len()), (Decider::Model, find("DEU"), 1));
    assert!(w.country(find("DEU")).ai.log.iter().any(|l| l.1.contains("because it was scripted")));
    let done = w.minds.record.iter().filter(|d| d.kind == MindKind::Cabinet && d.by == Decider::Model && !d.chosen.is_empty() && d.chosen[0].refused.is_none()).collect::<Vec<_>>();
    assert!(!done.is_empty() && done.iter().all(|d| d.country == find("POL") && matches!(d.actor, EntityRef::Person(_)) && !d.field.is_empty()));
    let b = &w.country(find("POL")).politics.cabinet;
    assert!(b.deeds.iter().any(|d| d.by == "model") || b.matters.iter().any(|m| m.params["_reason"] == "because it was scripted"));

    let tape: Tape = serde_json::from_str(&serde_json::to_string(&Tape::of(&e)).unwrap()).unwrap();
    assert_eq!((tape.player.as_str(), tape.states.len(), tape.lines.len()), ("POL", 1, w.minds.record.len()));
    let mut again = world(Some("POL"), &["DEU"]);
    minds::adopt(&mut again, &tape.settings).unwrap();
    months(&mut again, &tape.script().unwrap(), 5);
    assert_eq!(again.fingerprint(), e.fingerprint());

    let log = Engine::replay(data(), ni_server::systems(), ni_server::brain(), 7, "en", &e.log, e.world.date).unwrap();
    assert_eq!(log.fingerprint(), e.fingerprint());
}

#[test]
fn a_bad_or_missing_answer_leaves_it_to_the_rules() {
    let run = |f: Fake| { let mut e = world(Some("POL"), &["DEU"]); minds::adopt(&mut e, &on(Reach::None, &MindKind::ALL)).unwrap(); months(&mut e, &f, 2); e };
    let invalid = run(Fake::new(|_| Ok(pick(999))));
    let silent = run(Fake::new(|_| Err(LlmError::Timeout)));
    for (e, by) in [(&invalid, Decider::Invalid), (&silent, Decider::Silent)] {
        let kinds: BTreeSet<MindKind> = e.world.minds.record.iter().map(|d| d.kind).collect();
        assert_eq!(kinds.len(), 3);
        assert!(e.world.minds.record.iter().all(|d| d.by == by && !d.note.is_empty() && !d.differs() && d.provider.is_empty()));
    }
    let mut plain = world(Some("POL"), &["DEU"]);
    for _ in 0..2 { plain.step_month(&[find("DEU")]); }
    let mut e = silent;
    e.world.settings.minds = MindSettings::default();
    e.world.minds = Minds::default();
    assert_eq!(e.fingerprint(), plain.fingerprint());
}

#[test]
fn reach_says_who_is_asked() {
    let e = world(Some("POL"), &["BRA"]);
    let states = |r: Reach| minds::seats(&e, &on(r, &[MindKind::State]), &[]).into_iter().map(|s| s.country).collect::<BTreeSet<_>>();
    let near = ni_nations::power::neighbors(&e.world)[find("POL").i()].clone();
    assert_eq!(states(Reach::None), BTreeSet::from([find("BRA")]));
    let mut want = near.clone();
    want.insert(find("BRA"));
    assert_eq!(states(Reach::Neighbours), want);
    let powers = states(Reach::Powers);
    assert!(powers.iter().all(|c| e.world.country(*c).full()) && powers.contains(&find("USA")) && !powers.contains(&find("POL")));
    assert!(near.iter().any(|c| !powers.contains(c)) || near.iter().all(|c| e.world.country(*c).full()));
    assert_eq!(states(Reach::All).len(), e.world.countries.iter().filter(|c| c.alive() && !c.played()).count());
    let off = MindSettings { on: false, ..on(Reach::All, &MindKind::ALL) };
    assert_eq!(minds::seats(&e, &off, &[]).iter().map(|s| (s.country, s.profile.as_deref())).collect::<Vec<_>>(), [(find("BRA"), Some("chosen"))]);
    let banks: Vec<CountryId> = minds::seats(&e, &on(Reach::Neighbours, &[MindKind::Bank]), &[]).into_iter().map(|s| s.country).collect();
    assert!(banks.contains(&find("POL")) && banks.iter().filter(|c| e.world.country(**c).currency.code == "EUR").count() == 1);
}

#[test]
fn a_save_without_the_settings_loads() {
    let mut e = world(Some("POL"), &[]);
    let raw = e.raw().unwrap();
    assert!(!raw.windows(5).any(|x| x == b"minds"));
    let back = Engine::load(data(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    assert!(back.world.settings.minds.is_default() && back.world.minds.is_empty());
    minds::adopt(&mut e, &on(Reach::Powers, &MindKind::ALL)).unwrap();
    let back = Engine::load(data(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    assert_eq!(back.world.settings.minds, e.world.settings.minds);
}

#[test]
fn a_briefing_holds_no_secret_of_others() {
    let mut e = world(Some("POL"), &[]);
    let pol = find("POL");
    e.world.emit(Event::new("secret_of_a_rival", 95.0).country(pol).secret(vec![find("DEU")]));
    e.world.emit(Event::new("secret_of_our_services", 95.0).country(pol).secret(vec![pol]));
    minds::adopt(&mut e, &on(Reach::None, &MindKind::ALL)).unwrap();
    let asked: Vec<(String, String)> = minds::seats(&e, &e.world.settings.minds, &[]).iter().filter_map(|s| minds::question(&e, s)).map(|q| (q.ask.field.clone(), q.ask.request.turns[0].text.clone())).collect();
    assert!(asked.iter().any(|x| x.0.is_empty()) && asked.len() > 6);
    assert!(asked.iter().all(|x| !x.1.contains("secret_of_a_rival")));
    for (field, text) in &asked { assert_eq!(text.contains("secret_of_our_services"), field == "services", "{field}"); }
}

#[test]
fn a_leaders_order_given_meanwhile_stands() {
    let mut e = world(Some("POL"), &[]);
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Cabinet])).unwrap();
    let seat = minds::seats(&e, &e.world.settings.minds, &[]).into_iter().find(|s| minds::question(&e, s).is_some()).unwrap();
    let q = minds::question(&e, &seat).unwrap();
    e.execute(Command::new(find("POL"), Source::Player, "cabinet.field", json!({"field": seat.field, "rein": "mine"}))).unwrap();
    assert_eq!(minds::settle(&mut e, &q, &Ok(Reply { text: String::new(), json: pick(0), provider: "scripted".into() })), Decider::Model);
    let d = e.world.minds.record.last().unwrap();
    assert_eq!(d.chosen[0].refused.as_deref(), Some("this move is no longer possible"));
    assert!(e.world.country(find("POL")).politics.cabinet.deeds.is_empty());
}

fn server(name: &str) -> (Arc<Shared>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("ni-minds-{name}-{}", std::process::id()));
    (Shared::new(data(), dir.join("saves"), dir.join("config")), dir)
}
fn turn(s: &Arc<Shared>) {
    s.end_turn(0).unwrap();
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(120), "the turn did not finish"); std::thread::sleep(Duration::from_millis(20)); }
}

#[test]
fn a_spent_budget_stops_the_questions_and_is_told_once() {
    let (s, dir) = server("budget");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: "http://127.0.0.1:9/v1".into(), model: "m".into(), price_in: 1.0, price_out: 1.0, needs_key: false };
    s.hub.set_config(Config { providers: vec![p], monthly_limit_usd: 0.0, ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "budget", "turn_months": 1})).unwrap();
    let set = |v: Value| ni_server::views::handle(&s, 0, "minds.set", &json!({"settings": v}));
    assert!(set(json!({"on": true, "kinds": ["bank"], "every": {"bank": 7}})).is_err());
    set(json!({"on": true, "kinds": ["cabinet", "bank"], "reach": "none", "every": {"bank": 1, "cabinet": 1}})).unwrap();
    let cost = ni_server::views::handle(&s, 0, "minds.estimate", &json!({})).unwrap();
    assert!(cost["calls"].as_f64().unwrap() > 5.0 && cost["usd"].as_f64().unwrap() > 0.0 && cost["price_known"] == true);
    let (to, from) = std::sync::mpsc::channel();
    s.clients.lock().unwrap().insert(1, to);
    turn(&s);
    turn(&s);
    let pushed: Vec<Value> = from.try_iter().filter_map(|b| serde_json::from_slice::<Value>(&b[4..]).ok()).filter(|v| v["push"] == "minds").collect();
    assert_eq!(pushed.len(), 2);
    assert_eq!(pushed.iter().filter(|v| v["data"]["budget"] == true).count(), 1);
    let r = ni_server::views::handle(&s, 0, "minds.record", &json!({})).unwrap();
    assert_eq!(r["counts"].as_object().unwrap().keys().collect::<Vec<_>>(), ["budget"]);
    assert!(r["list"][0]["note"].as_str().unwrap().contains("limit"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_player_sees_only_that_a_model_decided_for_others() {
    let (s, dir) = server("seen");
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "seen", "llm": {"DEU": ""}})).unwrap();
    s.with_idle(|g| { minds::adopt(&mut g.engine, &on(Reach::None, &[MindKind::Bank]))?; months(&mut g.engine, &Fake::new(|_| Ok(pick(0))), 1); Ok(()) }).unwrap();
    let ask = |k: &str| ni_server::views::handle(&s, 0, "minds.record", &json!({"country": k})).unwrap()["list"][0].clone();
    let (own, other) = (ask("POL"), ask("DEU"));
    assert!(own["open"] == true && own["chosen"][0]["reason"] == "because it was scripted" && own["provider"] == "scripted");
    assert!(other["by"] == "model" && other["open"] == false && other["chosen"].is_null() && other["line"].is_null() && other["differs"].is_null());
    assert!(ni_server::views::handle(&s, 0, "minds.answers", &json!({})).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unconfigured_hub_is_off() {
    let dir = std::env::temp_dir().join(format!("ni-minds-hub-{}", std::process::id()));
    let mut e = world(None, &["DEU"]);
    e.world.settings.minds.every.insert(MindKind::State, 1);
    assert_eq!(minds::month(&mut e, &Hub::open(dir.clone()), &[]), [find("DEU")]);
    assert_eq!(e.world.minds.record[0].by, Decider::Off);
    std::fs::remove_dir_all(&dir).ok();
}
