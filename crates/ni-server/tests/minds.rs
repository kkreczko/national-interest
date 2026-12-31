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
fn on(reach: Reach, kinds: &[MindKind]) -> MindSettings { MindSettings { on: true, kinds: kinds.iter().copied().collect(), reach, every: MindKind::ALL.iter().map(|k| (*k, 1)).collect(), ..Default::default() } }

struct Fake { say: Box<dyn Fn(&Ask) -> Result<Value, LlmError> + Send + Sync>, asked: Mutex<Vec<Ask>> }
impl Fake { fn new(say: impl Fn(&Ask) -> Result<Value, LlmError> + Send + Sync + 'static) -> Self { Fake { say: Box::new(say), asked: Mutex::new(vec![]) } } }
impl Answers for Fake {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> { self.asked.lock().unwrap().push(a.clone()); (self.say)(a).map(|json| Reply { text: String::new(), json, provider: "scripted".into() }) }
}
fn pick(i: usize) -> Value { json!({"strategy": "a line", "choices": [{"option": i, "reason": "because it was scripted"}]}) }
fn months(e: &mut Engine, a: &dyn Answers, n: usize) { for _ in 0..n { minds::month(e, a, &[]); e.step_month(&[]); } }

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
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Cabinet, MindKind::Bank, MindKind::Firm])).unwrap();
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
    let run = |f: Fake| { let mut e = world(Some("POL"), &["DEU"]); minds::adopt(&mut e, &on(Reach::None, &MindKind::ALL)).unwrap(); months(&mut e, &f, 2); (e, f.asked.into_inner().unwrap()) };
    let (invalid, wrong) = run(Fake::new(|_| Ok(pick(999))));
    let (silent, unheard) = run(Fake::new(|_| Err(LlmError::Timeout)));
    for (e, asked, by) in [(&invalid, &wrong, Decider::Invalid), (&silent, &unheard, Decider::Silent)] {
        let record = &e.world.minds.record;
        let put: BTreeSet<_> = asked.iter().map(|a| (a.date, a.country.as_str(), format!("{:?}", a.task), a.field.as_str())).collect();
        let left: BTreeSet<_> = record.iter().map(|d| (d.date.0, e.world.country(d.country).iso3.as_str(), format!("{:?}", minds::task(d.kind)), d.field.as_str())).collect();
        assert_eq!(put, left);
        for (kind, iso, why) in [(MindKind::State, "DEU", "a model runs the state"), (MindKind::Cabinet, "POL", "the ministers run their fields"), (MindKind::Bank, "POL", "the bank sets the rate of its own currency"), (MindKind::Firm, "POL", "the state has a company large enough to be asked")] {
            let dates: BTreeSet<Date> = record.iter().filter(|d| d.kind == kind && d.country == find(iso)).map(|d| d.date).collect();
            assert_eq!(dates.len(), 2, "{} of {iso} was not asked in both months, though {why}", kind.id());
        }
        assert!(record.iter().all(|d| d.by == by && !d.note.is_empty() && !d.differs() && d.provider.is_empty()));
    }
    let mut plain = world(Some("POL"), &["DEU"]);
    for _ in 0..2 { plain.step_month(&[]); }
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
    assert!(asked.iter().any(|x| x.0 == "bank") && asked.len() > 6);
    assert!(asked.iter().all(|x| !x.1.contains("secret_of_a_rival")));
    for (field, text) in &asked { assert_eq!(text.contains("secret_of_our_services"), field == "services", "{field}"); }
}

#[test]
fn every_move_shown_can_be_made_and_says_what_it_serves() {
    let mut e = world(Some("POL"), &[]);
    e.world.country_mut(find("POL")).politics.capital = 6.0;
    e.world.country_mut(find("DEU")).politics.capital = 6.0;
    minds::adopt(&mut e, &MindSettings { kinds: [MindKind::State, MindKind::Cabinet].into(), ..named(&["DEU", "CZE"]) }).unwrap();
    let (mut moves, mut serving) = (0, 0);
    for q in minds::seats(&e, &e.world.settings.minds, &[]).iter().filter_map(|s| minds::question(&e, s)) {
        let c = e.world.country(q.seat.country);
        for o in &q.options { let p = e.preview(&Command::new(c.id, Source::Llm, &o.action, o.params.clone())).unwrap(); assert!(p.cost.capital <= c.politics.capital && p.cost.covert <= c.services.points, "{}", o.action); }
        let text = &q.ask.request.turns[0].text;
        let part = |tag: &str| serde_json::from_str::<Value>(text.split(&format!("<{tag}>\n")).nth(1).unwrap().split(&format!("\n</{tag}>")).next().unwrap()).unwrap();
        let list = part("moves");
        moves += list.as_array().unwrap().len();
        serving += list.as_array().unwrap().iter().filter(|m| m["serves"].is_object()).count();
        assert!(!part("report")["government"]["in_power"].as_array().unwrap().is_empty() && !text.contains(":null"));
    }
    assert!(moves > 40 && serving * 10 > moves * 9, "{serving} of {moves}");
}

#[test]
fn a_move_set_aside_is_not_carried_out() {
    let mut e = world(Some("POL"), &["DEU", "CZE"]);
    let q = minds::seats(&e, &e.world.settings.minds, &[]).iter().find_map(|s| minds::question(&e, s)).unwrap();
    assert!(q.ask.request.schema.as_ref().unwrap()["required"].as_array().unwrap().contains(&json!("aside")));
    let long = format!("A first sentence that is long enough to stand alone{}. The second goes on {}", " and on".repeat(20), "without end ".repeat(40));
    let answer = json!({"aside": [{"option": 0, "reason": "too dear"}], "strategy": long, "choices": [{"option": 1, "reason": "word ".repeat(100)}]});
    minds::settle(&mut e, &q, &Ok(Reply { text: String::new(), json: answer, provider: "scripted".into() }));
    let d = e.world.minds.record.last().unwrap();
    assert_eq!(d.chosen.len(), 1);
    assert!(d.line.ends_with("and on.") && d.chosen[0].reason.ends_with("word…"));
}

#[test]
fn an_actor_is_told_what_it_decided_before() {
    let mut e = world(Some("POL"), &["DEU"]);
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Bank, MindKind::Firm])).unwrap();
    months(&mut e, &Fake::new(|_| Ok(pick(1))), 2);
    let asked: Vec<minds::Question> = minds::seats(&e, &e.world.settings.minds, &[]).iter().filter_map(|s| minds::question(&e, s)).collect();
    assert_eq!(asked.iter().map(|q| q.seat.kind).collect::<BTreeSet<_>>().len(), 3);
    assert!(asked.iter().all(|q| q.ask.request.turns[0].text.contains("\"line\":\"a line\"")));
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
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: "http://127.0.0.1:9/v1".into(), model: "m".into(), price_in: 1.0, price_out: 1.0, needs_key: false, price_cached: None, at_once: None };
    s.hub.set_config(Config { providers: vec![p], monthly_limit_usd: 0.0, ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "budget", "turn_months": 1})).unwrap();
    let set = |v: Value| ni_server::views::handle(&s, 0, "minds.set", &json!({"settings": v}));
    assert!(set(json!({"on": true, "kinds": ["bank"], "every": {"bank": 7}})).is_err());
    set(json!({"on": true, "kinds": ["cabinet", "bank"], "reach": "none", "every": {"bank": 1, "cabinet": 1}})).unwrap();
    let cost = ni_server::views::handle(&s, 0, "minds.estimate", &json!({})).unwrap();
    assert!(cost["calls"].as_f64().unwrap() > 1.0 && cost["usd"].as_f64().unwrap() > 0.0 && cost["price_known"] == true);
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
    minds::month(&mut e, &Hub::open(dir.clone()), &[]);
    assert_eq!(e.world.minds.record[0].by, Decider::Off);
    std::fs::remove_dir_all(&dir).ok();
}

fn nothing() -> Value { json!({"strategy": "", "choices": []}) }
fn named(states: &[&str]) -> MindSettings { MindSettings { states: states.iter().map(|k| k.to_string()).collect(), ..on(Reach::Named, &[MindKind::State]) } }

#[test]
fn the_player_names_the_states() {
    let mut e = world(Some("POL"), &[]);
    let who = |e: &Engine, s: &MindSettings| minds::seats(e, s, &[]).into_iter().map(|s| s.country).collect::<BTreeSet<_>>();
    assert_eq!(who(&e, &named(&["DEU", "LTU", "POL"])), BTreeSet::from([find("DEU"), find("LTU")]));
    assert!(who(&e, &MindSettings { reach: Reach::None, ..named(&["DEU"]) }).is_empty());
    minds::adopt(&mut e, &named(&["DEU", "LTU"])).unwrap();
    let back = Engine::load(data(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    assert_eq!(back.world.settings.minds, e.world.settings.minds);
    let old: MindSettings = serde_json::from_value(json!({"on": true, "kinds": ["state"], "reach": "powers", "every": {"state": 6}})).unwrap();
    assert!(old.states.is_empty() && old.reach == Reach::Powers);
    assert!(serde_json::to_value(&old).unwrap().get("states").is_none());
}

#[test]
fn by_hand_or_by_reach_a_state_goes_the_same_way() {
    let run = |hand: bool, choose: bool| {
        let mut e = world(None, &[]);
        e.execute(control(&data(), find("DEU"), &if hand { Controller::Llm { profile: String::new() } } else { Controller::Algorithm })).unwrap();
        minds::adopt(&mut e, &MindSettings { every: [(MindKind::State, 3)].into(), ..named(if hand { &[] } else { &["DEU"] }) }).unwrap();
        months(&mut e, &Fake::new(move |_| Ok(if choose { pick(0) } else { nothing() })), 8);
        e
    };
    let (a, b) = (run(true, true), run(false, true));
    assert_eq!(a.world.minds.record, b.world.minds.record);
    let bare = |mut e: Engine| { e.world.settings.minds = MindSettings::default(); e.world.country_mut(find("DEU")).controller = Controller::Algorithm; e.fingerprint() };
    assert_eq!(bare(a), bare(b));
}

#[test]
fn between_two_answers_the_budget_is_still_kept() {
    let (hand, reach) = (["GBR", "JPN"], ["CZE", "KOR"]);
    let all: Vec<CountryId> = hand.iter().chain(&reach).map(|k| find(k)).collect();
    let run = |gap: bool, model: bool| {
        let mut e = world(None, if model { &hand } else { &[] });
        for c in &all {
            assert!(e.world.country(*c).full() && ni_economy::fiscal::law(e.world.country(*c)).is_none());
            if gap { e.world.country_mut(*c).policies[data().policy("vat").i()] = 0.0; }
        }
        if model { minds::adopt(&mut e, &MindSettings { every: [(MindKind::State, 12)].into(), ..named(&reach) }).unwrap(); }
        months(&mut e, &Fake::new(|_| Ok(nothing())), 12);
        e
    };
    let (rules, held, even) = (run(true, false), run(true, true), run(false, true));
    let cut = |e: &Engine, c: CountryId| e.world.country(c).econ.x.fiscal.cut;
    for c in &all {
        let (name, by_rules, kept, usual) = (&held.world.country(*c).iso3, cut(&rules, *c), cut(&held, *c), cut(&even, *c));
        println!("{name}: without its sales tax {kept} under a model and {by_rules} under the rules, with it {usual}");
        assert!(held.world.minds.record.iter().any(|d| d.country == *c && d.by == Decider::Model && d.chosen.is_empty()));
        assert!(held.world.country(*c).steered("finance") && by_rules > 0.0 && kept > 0.5 * by_rules && kept > usual, "{name}: {kept} against {by_rules}, {usual} with the tax");
    }
}

#[test]
fn a_war_wakes_the_rules_between_two_answers() {
    let mut e = world(None, &["DEU"]);
    let deu = find("DEU");
    e.world.minds.held.insert(deu, e.world.date.plus(12));
    let ask = |e: &Engine| e.would(deu, e.candidates(deu)).len();
    assert_eq!(ask(&e), 0);
    e.execute(Command::new(find("RUS"), Source::Editor, "nations.war", json!({"country": "DEU", "goal": "regime"}))).unwrap();
    assert!(ask(&e) > 0);
}

#[test]
fn the_governor_is_asked_once() {
    let mut e = world(Some("POL"), &[]);
    let pol = find("POL");
    let fields = |e: &Engine, k: &[MindKind]| minds::seats(e, &on(Reach::None, k), &[]).into_iter().filter(|s| s.field == "bank" || s.kind == MindKind::Bank).map(|s| (s.kind, s.field)).collect::<Vec<_>>();
    assert_eq!(fields(&e, &[MindKind::Cabinet, MindKind::Bank]), [(MindKind::Bank, "bank".to_string())]);
    assert_eq!(fields(&e, &[MindKind::Cabinet]), [(MindKind::Cabinet, "bank".to_string())]);
    assert_eq!(fields(&e, &[MindKind::Bank]), [(MindKind::Bank, String::new())]);
    e.world.country_mut(pol).econ.x.cur.gap = 0.3;
    e.world.country_mut(pol).econ.x.cur.threat = 0.6;
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Cabinet, MindKind::Bank])).unwrap();
    let seat = minds::seats(&e, &e.world.settings.minds, &[]).into_iter().find(|s| s.kind == MindKind::Bank).unwrap();
    let q = minds::question(&e, &seat).unwrap();
    let rate = |o: &Candidate| o.action.starts_with("minds.");
    let tools: Vec<usize> = (0..q.options.len()).filter(|i| !rate(&q.options[*i])).collect();
    assert!(!tools.is_empty() && q.options.iter().all(|o| o.action != "economy.set_rate"));
    let say = |list: Vec<usize>| Ok(Reply { text: String::new(), json: json!({"strategy": "", "choices": list.iter().map(|i| json!({"option": i, "reason": ""})).collect::<Vec<_>>()}), provider: "scripted".into() });
    assert_eq!(minds::settle(&mut e, &q, &say(vec![tools[0]])), Decider::Invalid);
    assert_eq!(minds::settle(&mut e, &q, &say(vec![1, 2, tools[0]])), Decider::Model);
    let d = e.world.minds.record.last().unwrap();
    assert_eq!(d.chosen.iter().map(|c| c.action.as_str()).collect::<Vec<_>>(), ["minds.rate", q.options[tools[0]].action.as_str()]);
    assert!(e.world.minds.took(pol, "bank"));
}

#[test]
fn the_record_shows_the_rate_the_rules_would_set_this_month() {
    let mut plain = world(None, &[]);
    let mut e = world(None, &[]);
    minds::adopt(&mut e, &on(Reach::Named, &[MindKind::Bank])).unwrap();
    minds::adopt(&mut e, &MindSettings { kinds: [MindKind::Bank].into(), ..named(&["POL", "USA", "GBR"]) }).unwrap();
    let forecast = plain.world.country(find("USA")).econ.x.cur.next;
    months(&mut e, &Fake::new(|a| Ok(pick(a.moves.len() - 1))), 1);
    plain.step_month(&[]);
    let mut off = 0.0f64;
    for k in ["POL", "USA", "GBR"] {
        let d = e.world.minds.record.iter().find(|d| d.country == find(k)).unwrap();
        let (said, real) = (d.rules[0].params["rate"].as_f64().unwrap(), plain.world.country(find(k)).econ.m.policy_rate);
        assert!((said - real).abs() < 6e-5, "{k}: {said} against {real}");
        assert!(d.differs());
        off = off.max((real - forecast).abs());
    }
    assert!(off > 0.0);
}

#[test]
fn an_event_shows_that_a_model_caused_it() {
    let (s, dir) = server("marks");
    s.new_game(&json!({"mode": "observer", "seed": 9, "name": "marks", "llm": {"DEU": "", "FRA": "", "USA": "", "SAU": ""}})).unwrap();
    s.with_idle(|g| { let e = &mut g.engine; e.world.settings.minds.every.insert(MindKind::State, 1); months(e, &Fake::new(|a| Ok(pick(a.moves.iter().position(|m| a.country == "SAU" && m.0 == "politics.decree").unwrap_or(a.date as usize % a.moves.len())))), 6); Ok(()) }).unwrap();
    let list = ni_server::views::handle(&s, 0, "world.events", &json!({"country": "SAU"})).unwrap();
    let marked: Vec<&Value> = list.as_array().unwrap().iter().filter(|e| e["by_model"] == true).collect();
    assert!(!marked.is_empty() && marked.len() < list.as_array().unwrap().len());
    s.with(|g| {
        let w = &g.engine.world;
        for e in &marked {
            let id = e["decision"].as_u64().unwrap() as usize;
            let d = &w.minds.record[id];
            assert!(d.by == Decider::Model && !d.chosen.is_empty() && d.chosen.iter().any(|c| c.refused.is_none()) && d.date.0 <= e["date"].as_i64().unwrap() as i32);
            assert!(e["countries"].as_array().unwrap().iter().any(|c| c.as_u64() == Some(d.country.0 as u64)) || e["entities"].as_array().is_some_and(|x| !x.is_empty()), "{e}");
        }
        assert!(w.minds.marks.windows(2).all(|m| m[0].causes.1 <= m[1].causes.0 && m[0].events.1 <= m[1].events.0));
        Ok(())
    }).unwrap();
    let one = ni_server::views::handle(&s, 0, "minds.record", &json!({"decision": marked[0]["decision"]})).unwrap();
    assert_eq!((one["list"].as_array().unwrap().len(), &one["list"][0]["id"]), (1, &marked[0]["decision"]));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_article_and_a_card_show_that_a_model_caused_it() {
    let (s, dir) = server("shown");
    let led = ["DEU", "FRA", "USA", "SAU"];
    s.new_game(&json!({"mode": "observer", "seed": 9, "name": "shown", "llm": {"DEU": "", "FRA": "", "USA": "", "SAU": ""}})).unwrap();
    let ask = |m: &str, p: Value| ni_server::views::handle(&s, 0, m, &p).unwrap();
    let topics: Vec<String> = data().concepts.iter().filter(|(k, c)| !c.changes.is_empty() && !k.ends_with('*')).map(|(k, _)| k.clone()).collect();
    let (mut articles, mut changes, mut decreed) = ((0, 0), (0, 0), 0);
    s.with_idle(|g| { g.engine.world.settings.minds.every.insert(MindKind::State, 1); Ok(()) }).unwrap();
    for _ in 0..6 {
        s.with_idle(|g| { months(&mut g.engine, &Fake::new(|a| Ok(pick(a.moves.iter().position(|m| a.country == "SAU" && m.0 == "politics.decree").unwrap_or(a.date as usize % a.moves.len())))), 1); Ok(()) }).unwrap();
        for k in led {
            for a in ask("press.issue", json!({"country": k}))["articles"].as_array().unwrap() {
                articles.1 += 1;
                let Some(id) = a["event"].as_u64() else { assert_eq!(a["by_model"], false); continue };
                let (behind, decree) = s.with(|g| { let w = &g.engine.world; let e = &w.events[id as usize]; Ok((w.minds.behind_event(e).is_some(), e.key.starts_with("politics.decree") && e.countries.contains(&find("SAU")))) }).unwrap();
                assert_eq!(a["by_model"], behind);
                assert!(behind || !decree, "a decree of a state led by a model is told as its own work: {a}");
                decreed += usize::from(decree);
                articles.0 += usize::from(behind);
            }
        }
    }
    for k in led {
        for t in &topics {
            for x in ask("explain.card", json!({"topic": t, "subject": EntityRef::Country(find(k)), "months": 12}))["changes"].as_array().unwrap() {
                changes.1 += 1;
                changes.0 += usize::from(x["by_model"] == true);
                assert!(x["by_model"] != true || !x["cause"].is_null());
            }
        }
    }
    let own: Vec<String> = s.with(|g| { let w = &g.engine.world; Ok(w.country(find("SAU")).politics.laws.iter().filter(|l| l.decree && w.minds.behind_cause(l.cause).is_some()).map(|l| { let c = &w.causes[l.cause.i()]; w.render(&g.engine.data, &g.meta.lang, &c.key, &c.args) }).collect()) }).unwrap();
    let card = ask("explain.card", json!({"topic": "legitimacy", "subject": EntityRef::Country(find("SAU")), "months": 12}))["changes"].clone();
    let shown: Vec<&str> = card.as_array().unwrap().iter().filter(|x| x["by_model"] == true).filter_map(|x| x["cause"].as_str()).filter(|x| own.iter().any(|o| o == x)).collect();
    println!("articles {articles:?}, of them on decrees {decreed}, changes on cards {changes:?}, decrees {own:?}, on the card of legitimacy {shown:?}");
    assert!(!own.is_empty() && decreed > 0 && !shown.is_empty());
    assert!(articles.0 < articles.1 && changes.0 < changes.1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn settings_changed_on_the_way_are_played_again() {
    let mut e = world(Some("POL"), &["DEU"]);
    let f = Fake::new(|a| Ok(pick(if a.task == Task::Bank { a.date as usize % 2 } else { a.date as usize % a.moves.len() })));
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Bank])).unwrap();
    months(&mut e, &f, 2);
    minds::adopt(&mut e, &MindSettings { kinds: [MindKind::State, MindKind::Bank].into(), ..named(&["FRA", "CZE"]) }).unwrap();
    months(&mut e, &f, 1);
    e.execute(control(&data(), find("DEU"), &Controller::Algorithm)).unwrap();
    e.execute(control(&data(), find("ITA"), &Controller::Llm { profile: String::new() })).unwrap();
    months(&mut e, &f, 2);
    let tape: Tape = serde_json::from_str(&serde_json::to_string(&Tape::of(&e)).unwrap()).unwrap();
    assert_eq!((tape.states.clone(), tape.settings.reach, tape.changes.len()), (vec!["DEU".to_string()], Reach::None, 3));
    let asked: BTreeSet<&str> = tape.lines.iter().map(|l| l.country.as_str()).collect();
    assert_eq!(asked, BTreeSet::from(["POL", "DEU", "FRA", "CZE", "ITA"]));

    let (s, dir) = server("tape");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    s.new_game(&json!({"mode": "observer", "seed": 7, "lang": "en", "name": "tape", "turn_months": 5, "answers": {"start": 2027, "seed": 7, "settings": {"reach": "powers"}}})).unwrap();
    let mut again = world(Some("POL"), &["DEU"]);
    minds::adopt(&mut again, &tape.settings).unwrap();
    let script = tape.script().unwrap();
    for _ in 0..5 { tape.turn(&mut again).unwrap(); months(&mut again, &script, 1); }
    let bare = |e: &mut Engine| { for c in &mut e.world.countries { if let Controller::Llm { profile } = &mut c.controller { profile.clear(); } } e.fingerprint() };
    assert_eq!(again.world.minds.record, e.world.minds.record);
    assert_eq!(bare(&mut again), bare(&mut e));

    s.with_idle(|g| { g.engine = world(Some("POL"), &["DEU"]); minds::adopt(&mut g.engine, &tape.settings) }).unwrap();
    s.plans.answered_by(Some((Arc::new(tape.script().unwrap()), Arc::new(tape.clone()))));
    turn(&s);
    s.with(|g| { assert_eq!((g.engine.world.date, &g.engine.world.minds.record), (e.world.date, &e.world.minds.record)); Ok(()) }).unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

fn seat(f: FirmId) -> minds::Seat { minds::Seat { country: f.country(), kind: MindKind::Firm, field: EntityRef::Firm(f).to_string(), profile: None } }
fn boards(e: &mut Engine) { minds::adopt(e, &MindSettings { every: [(MindKind::Firm, 6)].into(), ..on(Reach::None, &[MindKind::Firm]) }).unwrap(); }
fn order(e: &mut Engine, f: FirmId, action: Option<(&str, Value)>) -> u32 {
    let q = minds::question(e, &seat(f)).unwrap();
    let choices: Vec<Value> = action.iter().map(|a| { let i = q.options.iter().position(|o| o.action == a.0 && (a.1.is_null() || o.params == a.1)).unwrap(); json!({"option": i, "reason": "because it was scripted"}) }).collect();
    assert_eq!(minds::settle(e, &q, &Ok(Reply { text: String::new(), json: json!({"strategy": "", "choices": choices}), provider: "scripted".into() })), Decider::Model);
    e.world.minds.record.last().unwrap().id
}
fn firms(e: &Engine) -> Vec<FirmId> { e.world.countries.iter().filter(|c| c.alive()).flat_map(|c| c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.id)).collect() }
fn with(e: &Engine, action: &str) -> Vec<(FirmId, Candidate, bool)> {
    firms(e).into_iter().filter_map(|f| minds::question(e, &seat(f)).map(|q| (f, q))).filter_map(|(f, q)| {
        let o = q.options.iter().find(|o| o.action == action)?.clone();
        let moves = q.ask.request.turns[0].text.split("<moves>\n").nth(1).unwrap().split("\n</moves>").next().unwrap().to_string();
        let i = q.options.iter().position(|x| x.action == action).unwrap();
        Some((f, o, serde_json::from_str::<Value>(&moves).unwrap()[i]["usual"] == true))
    }).collect()
}
fn grown() -> Engine {
    static W: OnceLock<Vec<u8>> = OnceLock::new();
    let raw = W.get_or_init(|| { let mut e = world(None, &[]); for _ in 0..24 { e.step_month(&[]); } e.save().unwrap() });
    Engine::load(data(), ni_server::systems(), ni_server::brain(), raw).unwrap()
}
fn caused(e: &Engine, by: u32) -> Vec<String> { e.world.events.iter().filter(|x| e.world.minds.behind_event(x) == Some(by)).map(|x| x.key.clone()).collect() }

#[test]
fn only_the_largest_companies_within_the_reach_are_asked() {
    let e = world(Some("POL"), &[]);
    let rules = &MindRules::of(&e.data).firm;
    let who = |r: Reach| minds::seats(&e, &on(r, &[MindKind::Firm]), &[]).into_iter().map(|s| (s.country, s.field)).collect::<Vec<_>>();
    let own = who(Reach::None);
    assert!(own.len() == rules.most && own.iter().all(|x| x.0 == find("POL")));
    let all = who(Reach::All);
    let states: BTreeSet<CountryId> = all.iter().map(|x| x.0).collect();
    println!("{} companies of {} states, {} within the powers, {} next door", all.len(), states.len(), who(Reach::Powers).len(), who(Reach::Neighbours).len());
    assert!(states.len() > 40 && states.iter().all(|c| all.iter().filter(|x| x.0 == *c).count() <= rules.most));
    assert!(states.len() < e.world.countries.iter().filter(|c| c.alive()).count());
    for (c, f) in &all {
        let Ok(EntityRef::Firm(f)) = f.parse() else { panic!("{f}") };
        let f = e.world.firm(f);
        let larger = e.world.country(*c).firms.iter().filter(|x| !x.bankrupt && x.revenue_y > f.revenue_y && e.data.industries[x.industry.i()].sector != "public").count();
        assert!(larger < rules.most && !f.bankrupt);
    }
    let month: Vec<usize> = (0..6).map(|k| { let mut e = world(Some("POL"), &[]); e.world.date = e.world.date.plus(k); e.world.settings.minds = MindSettings { every: Default::default(), ..on(Reach::All, &[MindKind::Firm]) }; minds::due(&e, &[]).len() }).collect();
    assert_eq!(month.iter().sum::<usize>(), all.len());
    assert!(month.iter().all(|n| *n * 3 < all.len()), "{month:?}");
}

#[test]
fn a_board_changes_the_pace_of_investment() {
    let pol = find("POL");
    let size = |e: &Engine, f: FirmId| e.world.country(pol).econ.plants.iter().filter(|p| p.owner == Some(f)).map(|p| p.capacity + p.building + p.fitting).sum::<f64>();
    let mut plain = world(Some("POL"), &[]);
    let list: Vec<FirmId> = with(&plain, "firm.invest").into_iter().map(|x| x.0).filter(|f| f.country() == pol).collect();
    let paces = |e: &Engine, f: FirmId| minds::question(e, &seat(f)).unwrap().options.iter().filter(|o| o.action == "firm.invest").map(|o| o.params["pace"].as_f64().unwrap()).collect::<Vec<_>>();
    let f = *list.iter().find(|f| paces(&plain, **f).contains(&2.0)).unwrap();
    for _ in 0..6 { plain.step_month(&[]); }
    let run = |pace: f64| { let mut e = world(Some("POL"), &[]); boards(&mut e); order(&mut e, f, Some(("firm.invest", json!({"pace": pace})))); for _ in 0..6 { e.step_month(&[]); } size(&e, f) };
    let (less, usual, more) = (run(0.5), size(&plain, f), run(2.0));
    println!("{less} {usual} {more}");
    assert!(less < usual && usual < more);
}

#[test]
fn a_board_takes_the_company_to_the_exchange_or_keeps_it_away() {
    let listed = |e: &Engine, f: FirmId| e.world.country(f.country()).market.at(f.idx()).is_some();
    assert!(with(&world(None, &[]), "firm.list").is_empty());
    let mut e = grown();
    boards(&mut e);
    let list = with(&e, "firm.list");
    let mut plain = grown();
    plain.step_month(&[]);
    let kept: Vec<FirmId> = list.iter().filter(|x| x.2 && listed(&plain, x.0)).map(|x| x.0).take(3).collect();
    let mut states: BTreeSet<CountryId> = kept.iter().map(|f| f.country()).collect();
    let sent: Vec<FirmId> = list.iter().filter(|x| !x.2 && e.world.firm(x.0).ownership == Ownership::Private && !listed(&plain, x.0) && states.insert(x.0.country())).map(|x| x.0).take(3).collect();
    println!("{} may list, {} would by the rules, {} did", list.len(), list.iter().filter(|x| x.2).count(), list.iter().filter(|x| listed(&plain, x.0)).count());
    assert!(kept.len() == 3 && sent.len() == 3);
    let went: Vec<u32> = sent.iter().map(|f| order(&mut e, *f, Some(("firm.list", Value::Null)))).collect();
    let stayed: Vec<u32> = kept.iter().map(|f| order(&mut e, *f, None)).collect();
    e.step_month(&[]);
    for (f, i) in sent.iter().zip(went) {
        let d = &e.world.minds.record[i as usize];
        assert!(listed(&e, *f) && d.differs() && d.chosen[0].refused.is_none());
        assert_eq!((e.world.firm(*f).ownership, caused(&e, i)), (Ownership::Listed, vec!["market.ipo".to_string()]));
    }
    for (f, i) in kept.iter().zip(stayed) {
        let d = &e.world.minds.record[i as usize];
        assert!(!listed(&e, *f) && d.differs() && d.chosen.is_empty() && d.rules[0].action == "firm.list" && caused(&e, i).is_empty());
    }
}

#[test]
fn a_board_issues_shares_and_buys_a_rival() {
    let mut e = grown();
    boards(&mut e);
    let issue = with(&e, "firm.issue");
    let f = issue.iter().find(|x| !x.2 && e.world.firm(x.0).debt > 0.0).unwrap().0;
    let before = (e.world.firm(f).shares, e.world.firm(f).debt);
    let a = order(&mut e, f, Some(("firm.issue", json!({"share": 0.15}))));
    for c in &mut e.world.countries {
        let firms = &c.firms;
        let mut open: Vec<_> = c.market.list.iter_mut().filter(|l| ni_economy::shares::blocks(&firms[l.firm as usize]) < 0.5).collect();
        open.sort_by(|a, b| a.fair.total_cmp(&b.fair));
        let middle = open.len() / 2;
        if let Some(l) = open.get_mut(middle) { l.last = 0.5 * l.fair; l.belief = -0.7; }
    }
    let buy = with(&e, "firm.bid");
    let (mut firms, mut states) = (BTreeSet::from([f]), BTreeSet::new());
    let mut sent = vec![];
    for (by, o, _) in &buy {
        let Ok(EntityRef::Firm(prey)) = o.params["firm"].as_str().unwrap().parse() else { panic!() };
        if sent.len() == 12 || firms.contains(by) || firms.contains(&prey) || !states.insert(prey.country()) { continue; }
        firms.extend([*by, prey]);
        sent.push((*by, prey, order(&mut e, *by, Some(("firm.bid", o.params.clone())))));
    }
    e.step_month(&[]);
    assert!(e.world.firm(f).shares > 1.1 * before.0 && e.world.firm(f).debt < before.1);
    assert_eq!(caused(&e, a), ["market.issue"]);
    let mut done = 0;
    for (by, prey, i) in &sent {
        let d = &e.world.minds.record[*i as usize];
        let told = caused(&e, *i);
        if d.chosen[0].refused.is_none() {
            done += 1;
            assert_eq!(e.world.firm(*prey).owners, [(EntityRef::Firm(*by), 1.0)]);
            assert!(told[0].ends_with("takeover"));
        } else { assert_eq!((d.chosen[0].refused.as_deref(), told.len()), (Some("the occasion passed"), 0)); }
    }
    println!("{} may issue, {} may buy, {} would by the rules, {} sent to buy, {done} bought", issue.len(), buy.len(), buy.iter().filter(|x| x.2).count(), sent.len());
    assert!(done > 0);
}

#[test]
fn the_head_of_a_company_presses_the_government_as_the_board_says() {
    let mut e = world(None, &[]);
    boards(&mut e);
    for _ in 0..3 { e.step_month(&[]); }
    let list = with(&e, "firm.act");
    println!("{} heads could act, {} would: {:?}", list.len(), list.iter().filter(|x| x.2).count(), list.iter().map(|x| x.1.params["act"].as_str().unwrap()).collect::<Vec<_>>());
    let (f, o, _) = list.iter().find(|x| x.1.params["act"] == "lobby").or(list.first()).unwrap().clone();
    let who = e.world.firm(f).ceo.unwrap();
    let quiet = list.iter().find(|x| x.2 && x.0 != f && e.world.firm(x.0).ceo != Some(who)).unwrap().0;
    let still = e.world.firm(quiet).ceo.unwrap();
    let now = e.world.date;
    let a = order(&mut e, f, Some(("firm.act", o.params.clone())));
    order(&mut e, quiet, None);
    e.step_month(&[]);
    let did = |p: PersonId| e.world.person(p).last_act.clone().filter(|x| x.0 == now).map(|x| x.1);
    assert_eq!(did(who).as_deref(), o.params["act"].as_str());
    assert!(!["lobby", "finance", "capital"].contains(&did(still).as_deref().unwrap_or("")));
    assert!(e.world.minds.record[a as usize].chosen[0].refused.is_none());
}

#[test]
fn a_choice_that_did_not_come_about_is_said_so() {
    let mut e = grown();
    boards(&mut e);
    let mut states = BTreeSet::new();
    let sent: Vec<FirmId> = with(&e, "firm.list").iter().map(|x| x.0).filter(|f| states.insert(f.country())).take(8).collect();
    let told: Vec<u32> = sent.iter().map(|f| order(&mut e, *f, Some(("firm.list", Value::Null)))).collect();
    for f in &sent { e.world.country_mut(f.country()).market.closed = 3; }
    e.step_month(&[]);
    let shut: Vec<usize> = (0..sent.len()).filter(|i| e.world.country(sent[*i].country()).market.closed > 0).collect();
    assert!(!shut.is_empty());
    for i in shut {
        assert_eq!(e.world.minds.record[told[i] as usize].chosen[0].refused.as_deref(), Some("the occasion passed"));
        assert!(e.world.minds.boards[&sent[i]].asks.is_empty());
    }
}

#[test]
fn a_company_keeps_its_reasons_from_the_government() {
    let (s, dir) = server("company");
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 9, "name": "company"})).unwrap();
    let (state, private) = s.with_idle(|g| {
        let e = &mut g.engine;
        boards(e);
        let pick = |state: bool| e.world.country(find("POL")).firms.iter().find(|f| !f.bankrupt && (f.ownership == Ownership::State) == state && minds::question(e, &seat(f.id)).is_some()).unwrap().id;
        let (a, b) = (pick(true), pick(false));
        order(e, a, None);
        order(e, b, None);
        Ok((EntityRef::Firm(a), EntityRef::Firm(b)))
    }).unwrap();
    let r = ni_server::views::handle(&s, 0, "minds.record", &json!({"kind": "firm"})).unwrap();
    let open: Vec<(String, bool)> = r["list"].as_array().unwrap().iter().map(|d| (d["field"].as_str().unwrap().to_string(), d["open"] == true && d["chosen"].is_array())).collect();
    assert_eq!(open, [(private.to_string(), false), (state.to_string(), true)]);
    std::fs::remove_dir_all(&dir).ok();
}

fn plays_on(mut e: Engine, records: usize) {
    let (settings, next) = (e.world.settings.minds.clone(), e.world.minds.next);
    assert!(settings.on && settings.reach == Reach::Neighbours && settings.states.is_empty() && settings.kinds.len() == 3);
    assert_eq!((e.world.minds.record.len(), next as usize), (records, records));
    assert!(e.world.minds.boards.is_empty() && !e.world.minds.held.is_empty() && !e.world.minds.rates.is_empty());
    let before = e.world.minds.record.clone();
    minds::adopt(&mut e, &MindSettings { kinds: MindKind::ALL.into(), reach: Reach::Powers, every: MindKind::ALL.iter().map(|k| (*k, 1)).collect(), ..settings }).unwrap();
    months(&mut e, &Fake::new(|_| Ok(pick(0))), 4);
    let after = &e.world.minds.record;
    assert_eq!(after[..records], before[..]);
    for k in MindKind::ALL { assert!(after[records..].iter().any(|d| d.kind == k && d.by == Decider::Model), "{k:?} was never asked"); }
    let back = Engine::load(data(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    assert_eq!(back.fingerprint(), e.fingerprint());
}

#[test]
fn what_an_older_version_wrote_about_models_loads_inside_a_whole_save() {
    let mut e = world(Some("POL"), &["DEU"]);
    minds::adopt(&mut e, &on(Reach::Neighbours, &[MindKind::State, MindKind::Cabinet, MindKind::Bank])).unwrap();
    months(&mut e, &Fake::new(|_| Ok(pick(0))), 4);
    let raw = e.raw().unwrap();
    let (settings, record) = (rmp_serde::to_vec_named(&e.world.settings.minds).unwrap(), rmp_serde::to_vec_named(&e.world.minds).unwrap());
    let place = |part: &[u8]| { let key = [b"\xa5minds", part].concat(); let at = raw.windows(key.len()).position(|x| x == key).unwrap() + 6; at..at + part.len() };
    let (one, two) = (place(&settings), place(&record));
    assert!(one.end < two.start);
    for old in [&include_bytes!("minds_first.bin")[..], &include_bytes!("minds_second.bin")[..]] {
        let n = 4 + u32::from_be_bytes(old[..4].try_into().unwrap()) as usize;
        let whole = [&raw[..one.start], &old[4..n], &raw[one.end..two.start], &old[n..], &raw[two.end..]].concat();
        plays_on(Engine::load(data(), ni_server::systems(), ni_server::brain(), &Engine::pack(&whole).unwrap()).unwrap(), 77);
    }
}

#[test]
#[ignore = "needs a whole save of an older version, named in NI_OLD_SAVE"]
fn a_whole_save_of_an_older_version_loads() {
    let bytes = std::fs::read(std::env::var("NI_OLD_SAVE").unwrap()).unwrap();
    let e = Engine::load(data(), ni_server::systems(), ni_server::brain(), &bytes).unwrap();
    println!("{:?}, {} records, {} marks", e.world.date, e.world.minds.record.len(), e.world.minds.marks.len());
    let records = e.world.minds.record.len();
    plays_on(e, records);
}

fn told(w: &World, d: &Decision) -> (u32, u8) { let (b, p) = d.field.split_once('.').unwrap(); let _ = w; (b.parse().unwrap(), p.parse().unwrap()) }
fn vote_of(w: &World, d: &Decision) -> Option<f64> {
    let (b, p) = told(w, d);
    let c = w.country(d.country);
    let r = c.politics.bills.iter().find(|x| x.id == b)?.result.as_ref()?;
    Some(*r.by_party.get(p as usize)? as f64 / c.politics.parties[p as usize].seats.max(1) as f64)
}
fn clubs(line: usize, n: usize) -> Engine {
    let mut e = world(Some("POL"), &[]);
    minds::adopt(&mut e, &on(Reach::Powers, &[MindKind::Club])).unwrap();
    months(&mut e, &Fake::new(move |a| { assert_eq!(a.moves.len(), 3); Ok(pick(line)) }), n);
    e
}

#[test]
fn the_line_of_a_club_counts_in_the_vote() {
    let mut mean = vec![];
    for line in 0..3 {
        let e = clubs(line, 6);
        let w = &e.world;
        let all: Vec<&Decision> = w.minds.record.iter().filter(|d| d.kind == MindKind::Club).collect();
        assert!(all.iter().all(|d| d.by == Decider::Model && d.chosen[0].action == "club.line" && matches!(d.actor, EntityRef::Party(c, _) if c == d.country)));
        let shares: Vec<f64> = all.iter().filter(|d| d.chosen[0].refused.is_none()).filter_map(|d| vote_of(w, d)).collect();
        let lost = all.iter().filter_map(|d| d.chosen[0].refused.as_deref()).collect::<BTreeSet<_>>();
        assert!(lost.iter().all(|x| [PASSED, AMENDED].contains(x)), "{lost:?}");
        println!("line {line}: {} questions in 6 months, {} counted, mean share for {:.2}, turned {}, marks {}, refused {lost:?}", all.len(), shares.len(), shares.iter().sum::<f64>() / shares.len().max(1) as f64, all.iter().filter(|d| d.differs()).count(), w.minds.marks.len());
        assert!(shares.len() > 5);
        mean.push(shares.iter().sum::<f64>() / shares.len() as f64);
        for d in &all { let (b, p) = told(w, d); let c = w.country(d.country); let q = &c.politics; assert!(!(c.played() && ni_politics::lead(q) == Some(p)) && q.bills.iter().find(|x| x.id == b).is_none_or(|x| x.proposer != EntityRef::Party(c.id, p))); }
        if line == 2 {
            for d in all.iter().filter(|d| d.chosen[0].refused.is_none()) {
                let (b, p) = told(w, d);
                let Some(r) = w.country(d.country).politics.bills.iter().find(|x| x.id == b).and_then(|x| x.result.as_ref()) else { continue };
                assert!(r.rebels.iter().all(|x| w.person(x.0).party != Some(p)));
            }
        }
        assert!(w.minds.clubs.iter().all(|x| w.country(x.country).politics.bills.iter().any(|b| b.id == x.bill && b.stage == BillStage::Debate)));
        let mut again = world(Some("POL"), &[]);
        let tape = Tape::of(&e);
        minds::adopt(&mut again, &tape.settings).unwrap();
        months(&mut again, &tape.script().unwrap(), 6);
        assert_eq!(again.fingerprint(), e.fingerprint());
        assert_eq!(Engine::replay(data(), ni_server::systems(), ni_server::brain(), 7, "en", &e.log, e.world.date).unwrap().fingerprint(), e.fingerprint());
    }
    assert!(mean[0] > 0.7 && mean[1] < 0.3 && mean[2] > mean[1] && mean[2] < mean[0], "{mean:?}");
}

#[test]
fn the_party_a_player_leads_in_opposition_is_not_asked_for_its_line() {
    let mut e = world(Some("POL"), &[]);
    let c = find("POL");
    minds::adopt(&mut e, &on(Reach::None, &[MindKind::Club])).unwrap();
    let asked = |e: &Engine| ni_politics::clubs::choosing(&e.world, &e.ctx(), c, e.world.date);
    let mut n = 0;
    while !asked(&e).iter().any(|x| !e.world.country(c).politics.governing(x.1)) { e.step_month(&[]); n += 1; assert!(n < 36, "no club of the opposition was asked"); }
    let all = asked(&e);
    let (bill, mine) = *all.iter().find(|x| !e.world.country(c).politics.governing(x.1)).unwrap();
    println!("month {n}: asked {all:?}, the player leads {mine}");
    assert!(ni_politics::clubs::case(&e.world, &e.ctx(), c, bill, mine).is_some());
    e.world.country_mut(c).politics.tenure.bench = Some(mine);
    assert!(e.world.country(c).human() && !e.world.country(c).played());
    let left = asked(&e);
    assert!(left.iter().all(|x| x.1 != mine) && all.iter().filter(|x| x.1 != mine).all(|x| left.contains(x)));
    assert!(ni_politics::clubs::case(&e.world, &e.ctx(), c, bill, mine).is_none());
    assert!(minds::due(&e, &[]).iter().filter(|s| s.kind == MindKind::Club).all(|s| s.field != format!("{bill}.{mine}")));
    e.world.country_mut(c).controller = Controller::Algorithm;
    assert!(asked(&e).iter().any(|x| x.1 == mine));
}

#[test]
fn a_lost_vote_is_led_back_to_the_club_that_turned() {
    let (with, against) = (clubs(0, 6), clubs(1, 6));
    let passed = |e: &Engine| e.world.minds.record.iter().filter(|d| d.kind == MindKind::Club).filter_map(|d| { let b = told(&e.world, d).0; e.world.country(d.country).politics.bills.iter().find(|x| x.id == b).filter(|x| x.result.is_some()).map(|x| (d.country, b, x.stage == BillStage::Passed)) }).collect::<BTreeSet<_>>();
    let share = |s: &BTreeSet<(CountryId, u32, bool)>| s.iter().filter(|x| x.2).count() as f64 / s.len().max(1) as f64;
    let (a, b) = (passed(&with), passed(&against));
    println!("passed with every asked club for: {:.2} of {}, against: {:.2} of {}", share(&a), a.len(), share(&b), b.len());
    assert!(share(&a) > share(&b));
    let w = &against.world;
    let led: Vec<&Event> = w.events.iter().filter(|e| e.key.starts_with("politics.law_rejected")).filter(|e| w.minds.behind_event(e).is_some()).collect();
    assert!(!led.is_empty());
    for e in led { let d = &w.minds.record[w.minds.record.binary_search_by_key(&w.minds.behind_event(e).unwrap(), |d| d.id).unwrap()]; assert!(d.kind == MindKind::Club && d.differs() && e.countries.contains(&d.country)); }
}

fn slow(hold: Arc<std::sync::atomic::AtomicBool>) -> String {
    use std::{io::{BufRead, BufReader, Read, Write}, sync::atomic::Ordering};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || for c in l.incoming() {
        let (mut c, hold) = (c.unwrap(), hold.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut len = 0;
            loop { let mut line = String::new(); if r.read_line(&mut line).unwrap_or(0) == 0 { return; } if let Some(v) = line.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); } if line.trim().is_empty() { break; } }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            let v: Value = serde_json::from_slice(&b).unwrap();
            let text = v["messages"].as_array().unwrap().iter().map(|m| m["content"].as_str().unwrap()).collect::<String>();
            let moves: Vec<Value> = serde_json::from_str(text.split("<moves>\n").nth(1).unwrap().split("\n</moves>").next().unwrap()).unwrap();
            while hold.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(10)); }
            let i = moves.iter().rposition(|m| m.get("rate_percent").is_some()).unwrap_or(0);
            let said = json!({"aside": [], "strategy": "a line", "choices": [{"option": i, "reason": "because it was scripted"}]});
            let out = json!({"choices": [{"finish_reason": "stop", "message": {"content": said.to_string()}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}).to_string();
            let _ = write!(c, "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
        });
    });
    url
}

#[test]
fn a_late_answer_is_carried_out_a_month_later_and_can_be_played_again() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let hold = Arc::new(AtomicBool::new(true));
    let (s, dir) = server("late");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: slow(hold.clone()), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(64) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "late", "turn_months": 1})).unwrap();
    let settings = MindSettings { every: [(MindKind::Bank, 6)].into(), ..on(Reach::All, &[MindKind::Bank]) };
    s.with_idle(|g| { g.engine = world(Some("POL"), &[]); minds::adopt(&mut g.engine, &settings) }).unwrap();
    s.plans.clear();
    s.plans.expect_pause(Some(600.0));
    let look = |f: &dyn Fn(&Engine)| s.with(|g| { f(&g.engine); Ok(()) }).unwrap();
    let answered = || { let t = Instant::now(); while s.waiting() > 0 { assert!(t.elapsed() < Duration::from_secs(60)); std::thread::sleep(Duration::from_millis(20)); } };
    let first = s.with(|g| Ok((g.engine.world.date, minds::due(&g.engine, &[]).into_iter().map(|x| x.country).collect::<BTreeSet<_>>()))).unwrap();
    assert!(first.1.len() > 3);
    s.with(|g| { s.plan_ahead(g); Ok(()) }).unwrap();
    while s.queued() > 0 { std::thread::sleep(Duration::from_millis(20)); }
    turn(&s);
    look(&|e| assert!(e.world.minds.record.is_empty()));
    assert!(s.waiting() > 0);
    hold.store(false, Ordering::SeqCst);
    answered();
    turn(&s);
    look(&|e| {
        let now: BTreeSet<CountryId> = e.world.minds.record.iter().filter(|d| d.by == Decider::Model && d.date == first.0.plus(1)).map(|d| d.country).collect();
        assert!(first.1.is_subset(&now) && now.len() > first.1.len() && now.len() == e.world.minds.record.len(), "{} of {} first, {} now, {:?}", first.1.intersection(&now).count(), first.1.len(), now.len(), e.world.minds.record.iter().map(|d| (d.country, d.by, d.date)).collect::<Vec<_>>());
        for d in &e.world.minds.record { let named = d.chosen[0].params["rate"].as_f64().unwrap(); assert!(d.chosen[0].refused.is_some() || (e.world.minds.rate(d.country, e.world.date).unwrap() - named).abs() < 1e-9); }
    });
    answered();
    hold.store(true, Ordering::SeqCst);
    for _ in 0..8 { turn(&s); }
    let e = s.with(|g| Ok((g.engine.world.minds.record.clone(), Tape::of(&g.engine), g.engine.fingerprint(), g.engine.world.date))).unwrap();
    let silent: Vec<&Decision> = e.0.iter().filter(|d| d.by == Decider::Silent).collect();
    println!("{} first month, {} decisions, {} given up", first.1.len(), e.0.len(), silent.len());
    assert!(!silent.is_empty() && e.0.iter().all(|d| matches!(d.by, Decider::Silent | Decider::Model)));
    let mut again = world(Some("POL"), &[]);
    minds::adopt(&mut again, &settings).unwrap();
    again.execute(Command::new(find("POL"), Source::System, "cabinet.pace", json!({"months": 1}))).unwrap();
    let n = e.3.months_since(again.world.date) as usize;
    months(&mut again, &e.1.script().unwrap(), n);
    assert_eq!(again.world.minds.record, e.0);
    assert_eq!(again.fingerprint(), e.2);
    hold.store(false, Ordering::SeqCst);
    std::fs::remove_dir_all(&dir).ok();
}

fn settled(all: &Value) {
    let list = all.as_array().unwrap();
    for (i, t) in list.iter().enumerate() {
        let n = |k: &str| t[k].as_u64().unwrap();
        assert_eq!(n("before") + n("sent"), n("model") + n("late") + n("failed") + n("unused") + n("open"), "{t}");
        assert_eq!(n("ready"), n("model") + n("other") + n("missed") + n("room"), "{t}");
        if let Some(old) = list.get(i + 1) { assert_eq!(t["before"], old["open"], "{t} {old}"); }
    }
}

#[test]
fn a_month_waits_for_answers_as_the_player_says() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let hold = Arc::new(AtomicBool::new(false));
    let (s, dir) = server("wait");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: slow(hold.clone()), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(64) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "wait", "turn_months": 1})).unwrap();
    let ask = |m: &str, v: Value| ni_server::views::handle(&s, 0, m, &v);
    let mut settings = json!({"on": true, "kinds": ["bank"], "reach": "all", "every": {"bank": 1}});
    let set = |v: &Value| ask("minds.set", json!({"settings": v}));
    assert!(serde_json::to_value(MindSettings::default()).unwrap().get("wait").is_none());
    settings["wait"] = json!("some");
    settings["wait_seconds"] = json!(7);
    assert!(set(&settings).unwrap_err().contains("not offered"));
    settings["wait_seconds"] = Value::Null;
    settings["wait"] = json!("all");
    set(&settings).unwrap();
    turn(&s);
    let last = || ask("minds.record", json!({})).unwrap()["answers"][0].clone();
    let n = |v: &Value, k: &str| v[k].as_u64().unwrap();
    let whole = last();
    println!("waiting for all: {whole}");
    assert!(n(&whole, "ready") > 3 && n(&whole, "missed") == 0 && n(&whole, "model") + n(&whole, "other") == n(&whole, "ready"));
    assert!(n(&whole, "sent") >= n(&whole, "ready") && n(&whole, "unused") == 0);
    let t = Instant::now();
    while s.waiting() > 0 { assert!(t.elapsed() < Duration::from_secs(60)); std::thread::sleep(Duration::from_millis(20)); }
    hold.store(true, Ordering::SeqCst);
    turn(&s);
    let (to, from) = std::sync::mpsc::channel();
    s.clients.lock().unwrap().insert(1, to);
    s.end_turn(0).unwrap();
    std::thread::sleep(Duration::from_secs(4));
    assert!(s.busy());
    assert!(ask("minds.hurry", json!({})).is_ok());
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(60)); std::thread::sleep(Duration::from_millis(20)); }
    let told: Vec<u64> = from.try_iter().filter_map(|b| serde_json::from_slice::<Value>(&b[4..]).ok()).filter(|v| v["push"] == "minds_wait").map(|v| v["data"]["open"].as_u64().unwrap()).collect();
    assert!(told[0] > 0 && told.last() == Some(&0), "{told:?}");
    let cut = last();
    println!("cut short: {cut}");
    assert!(n(&cut, "missed") > 0 && n(&cut, "missed") + n(&cut, "model") + n(&cut, "other") + n(&cut, "room") == n(&cut, "ready"));
    assert!(n(&cut, "sent") <= 64 && n(&cut, "sent") < n(&cut, "ready") + n(&whole, "ready"));
    hold.store(false, Ordering::SeqCst);
    turn(&s);
    let after = last();
    println!("a month later: {after}");
    assert!(n(&after, "missed") == 0 && n(&after, "late") + n(&after, "unused") > 0);
    settled(&ask("minds.record", json!({})).unwrap()["answers"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_provider_without_credit_is_left_alone_for_a_while() {
    use std::{io::{Read, Write}, sync::atomic::{AtomicU32, Ordering}};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let asked = Arc::new(AtomicU32::new(0));
    std::thread::spawn({ let asked = asked.clone(); move || for c in l.incoming() {
        let mut c = c.unwrap();
        asked.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            let _ = write!(c, "HTTP/1.1 402 X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
            let _ = c.shutdown(std::net::Shutdown::Write);
            let _ = c.read_to_end(&mut vec![]);
        });
    } });
    let (s, dir) = server("credit");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: url, model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(2) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "credit", "turn_months": 1})).unwrap();
    let ask = |m: &str, v: Value| ni_server::views::handle(&s, 0, m, &v).unwrap();
    ask("minds.set", json!({"settings": {"on": true, "kinds": ["bank"], "reach": "all", "every": {"bank": 1}, "wait": "all"}}));
    turn(&s);
    let t = ask("minds.record", json!({}))["answers"][0].clone();
    let n = |k: &str| t[k].as_u64().unwrap();
    println!("{t}, {} requests", asked.load(Ordering::SeqCst));
    assert!(n("ready") > 100 && n("other") == n("ready") && n("sent") == 0 && n("open") == 0);
    assert!((1..=8).contains(&asked.load(Ordering::SeqCst)));
    settled(&ask("minds.record", json!({}))["answers"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn plans_made_at_the_same_time_ask_nothing_twice() {
    let (s, dir) = server("twice");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: slow(Default::default()), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(8) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "twice", "turn_months": 1})).unwrap();
    let ask = |m: &str, v: Value| ni_server::views::handle(&s, 0, m, &v).unwrap();
    s.with_idle(|g| { g.engine.world.settings.minds = serde_json::from_value(json!({"on": true, "kinds": ["bank"], "reach": "all", "every": {"bank": 1}, "wait": "all"})).unwrap(); Ok(()) }).unwrap();
    std::thread::scope(|x| for _ in 0..8 { x.spawn(|| s.with(|g| { s.plan_ahead(g); Ok(()) }).unwrap()); });
    turn(&s);
    let t = ask("minds.record", json!({}))["answers"][0].clone();
    println!("{t}");
    assert!(t["model"].as_u64().unwrap() > 100 && t["unused"] == json!(0));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn only_as_many_questions_are_taken_as_can_be_answered() {
    use ni_server::minds::room::{Lane, Place, Time, Wish, admit};
    let lanes = |mean: f64| std::collections::BTreeMap::from([("a".to_string(), Lane { hands: 2, flying: vec![], mean, slow: mean })]);
    let time = |quiet: f64, wait: f64| Time { quiet: vec![quiet; 3], wait };
    let wishes = |v: &[usize]| v.iter().map(|m| Wish { lane: Some("a".into()), month: *m, late: Some(3) }).collect::<Vec<_>>();
    let count = |v: &[Place], p: Place| v.iter().filter(|x| **x == p).count();
    let now = wishes(&[0; 20]);
    let short = admit(&lanes(10.0), Some(&time(30.0, 0.0)), &now);
    assert_eq!((count(&short, Place::InTime), &short[..6]), (6, &[Place::InTime; 6][..]));
    let mut last = 0;
    for wait in [0.0, 10.0, 30.0, 60.0, 120.0] { let n = count(&admit(&lanes(10.0), Some(&time(30.0, wait)), &now), Place::InTime); assert!(n >= last); last = n; }
    assert_eq!(last, 20);
    assert_eq!(count(&admit(&lanes(10.0), None, &now), Place::InTime), 20);
    let mixed: Vec<usize> = [vec![1; 9], vec![0; 9]].concat();
    let both = admit(&lanes(10.0), Some(&time(30.0, 0.0)), &wishes(&mixed));
    assert_eq!((count(&both[..9], Place::InTime), count(&both[9..], Place::InTime)), (9, 3));
    let busy = |ages: Vec<f64>| std::collections::BTreeMap::from([("a".to_string(), Lane { hands: 2, flying: ages, mean: 20.0, slow: 20.0 })]);
    assert_eq!([vec![], vec![19.0, 19.0], vec![5.0, 5.0]].map(|v| count(&admit(&busy(v), Some(&time(30.0, 0.0)), &now), Place::InTime)), [2, 0, 2]);
    let slow = admit(&lanes(100.0), Some(&time(30.0, 0.0)), &now);
    assert_eq!((count(&slow, Place::InTime), count(&slow, Place::Late)), (0, 2));
    assert_eq!(count(&admit(&lanes(1000.0), Some(&time(30.0, 0.0)), &now), Place::None), 20);
}

#[test]
fn questions_without_time_for_an_answer_are_not_sent() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let hold = Arc::new(AtomicBool::new(true));
    let (s, dir) = server("room");
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let p = Provider { id: "x".into(), label: "x".into(), kind: Kind::OpenAi, base_url: slow(hold.clone()), model: "m".into(), price_in: 0.0, price_out: 0.0, needs_key: false, price_cached: None, at_once: Some(2) };
    s.hub.set_config(Config { providers: vec![p], ..Default::default() }).unwrap();
    s.new_game(&json!({"mode": "play", "country": "POL", "seed": 7, "lang": "en", "name": "room", "turn_months": 1})).unwrap();
    s.plans.expect_pause(Some(30.0));
    let ask = |m: &str, v: Value| ni_server::views::handle(&s, 0, m, &v).unwrap();
    let settings = json!({"on": true, "kinds": ["bank"], "reach": "all", "every": {"bank": 1}});
    ask("minds.set", json!({"settings": settings}));
    let room = ask("minds.estimate", json!({"settings": settings}))["room"].as_f64().unwrap();
    let ready = s.waiting();
    println!("room for {room:.1} questions a month, {ready} taken for three months");
    assert!(room >= 6.0 && ready > 2 && ready <= 3 * room.ceil() as usize);
    turn(&s);
    let t = ask("minds.record", json!({}))["answers"][0].clone();
    let n = |k: &str| t[k].as_u64().unwrap();
    println!("{t}");
    assert_eq!((n("sent"), n("model"), n("unused")), (2, 0, 0));
    assert!(n("room") > 100 && n("missed") <= 2 && n("ready") == n("room") + n("missed"));
    assert_eq!((n("before"), n("open"), n("failed")), (0, 2, 0));
    assert!(ask("minds.record", json!({"by": "rules"}))["list"].as_array().unwrap().is_empty());
    hold.store(false, Ordering::SeqCst);
    let t = Instant::now();
    while s.waiting() > 0 { assert!(t.elapsed() < Duration::from_secs(60)); std::thread::sleep(Duration::from_millis(20)); }
    turn(&s);
    let t = ask("minds.record", json!({}))["answers"][0].clone();
    println!("{t}");
    assert!(t["model"].as_u64().unwrap() > 0 && t["missed"] == 0);
    let who: BTreeSet<CountryId> = s.with(|g| Ok(g.engine.world.minds.record.iter().map(|d| d.country).collect())).unwrap();
    assert!(who.contains(&find("POL")) && who.contains(&find("USA")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_law_is_described_with_the_figures_of_its_own_country() {
    let mut e = world(Some("POL"), &[]);
    let d = data();
    let said = |e: &Engine, c: CountryId, ops: &[LawOp]| ni_politics::laws::describe_ops_for(&e.world, &e.data, Some(c), "en", ops);
    let (us, pl) = (find("USA"), find("POL"));
    let (i, p) = d.policies.iter().enumerate().find(|(i, p)| p.unit != "bool" && (e.world.country(us).policies[*i] - e.world.country(pl).policies[*i]).abs() > 0.1 * (p.max - p.min)).unwrap();
    let to = 0.5 * (e.world.country(us).policies[i] + e.world.country(pl).policies[i]);
    let ops = vec![LawOp::SetPolicy { policy: p.id.clone(), value: to }];
    let move_ = Candidate { action: "politics.bill".into(), params: json!({"ops": ops}), value: Default::default(), key: "action.politics.bill".into(), args: Args::new() };
    let shown = minds::shown(&e, us, &[move_]);
    assert_eq!(shown[0]["changes"], json!(said(&e, us, &ops)));
    assert_ne!(shown[0]["changes"], json!(said(&e, pl, &ops)));
    minds::adopt(&mut e, &on(Reach::Powers, &[MindKind::Club, MindKind::Person])).unwrap();
    let mut seen = 0;
    for _ in 0..4 {
        for s in minds::due(&e, &[]).into_iter().filter(|s| s.kind == MindKind::Club || s.field.starts_with("bill.")) {
            let Some(q) = minds::question(&e, &s) else { continue };
            let text = &q.ask.request.turns[0].text;
            let v: Value = serde_json::from_str(text.split("<report>\n").nth(1).unwrap().split("\n</report>").next().unwrap()).unwrap();
            let id: u32 = s.field.trim_start_matches("bill.").split('.').next().unwrap().parse().unwrap();
            let b = e.world.country(s.country).politics.bills.iter().find(|b| b.id == id).unwrap();
            let ops = q.options[0].params.get("ops").map_or_else(|| ni_core::laws::validate(&e.world, &e.data, s.country, &b.ops).unwrap(), |x| serde_json::from_value(x.clone()).unwrap());
            assert_eq!(v["bill"]["changes"], json!(said(&e, s.country, &ops)), "{}", s.field);
            seen += usize::from(s.country != pl);
        }
        e.step_month(&[]);
    }
    println!("{seen} questions about bills of other states");
    assert!(seen > 0);
}

#[test]
fn the_pace_can_follow_importance() {
    let mut e = world(Some("POL"), &[]);
    let kinds = [MindKind::State, MindKind::Bank, MindKind::Firm, MindKind::Cabinet];
    let base = MindSettings { every: Default::default(), ..on(Reach::All, &kinds) };
    let start = e.world.date;
    let mut asked = |pace: Pace| {
        e.world.settings.minds = MindSettings { pace, ..base.clone() };
        let mut n = std::collections::BTreeMap::<(MindKind, CountryId), usize>::new();
        for k in 0..36 { e.world.date = start.plus(k); for s in minds::due(&e, &[]) { *n.entry((s.kind, s.country)).or_default() += 1; } }
        e.world.date = start;
        n
    };
    let (even, weighted, near) = (asked(Pace::Even), asked(Pace::Weighted), asked(Pace::Near));
    let sum = |n: &std::collections::BTreeMap<(MindKind, CountryId), usize>, k: MindKind| n.iter().filter(|x| x.0.0 == k).map(|x| x.1).sum::<usize>() as f64 / 36.0;
    for k in kinds { println!("{k:?} a month: even {:.1}, weighted {:.1}, near {:.1}", sum(&even, k), sum(&weighted, k), sum(&near, k)); }
    let at = |n: &std::collections::BTreeMap<(MindKind, CountryId), usize>, k: &str| n.get(&(MindKind::State, find(k))).copied().unwrap_or(0);
    assert_eq!((at(&even, "USA"), at(&weighted, "USA"), at(&near, "USA")), (12, 36, 36));
    assert_eq!((at(&weighted, "LTU"), at(&weighted, "FJI"), at(&near, "FJI")), (36, 4, 0));
    assert_eq!(sum(&even, MindKind::Cabinet), sum(&weighted, MindKind::Cabinet));
    assert!(sum(&weighted, MindKind::State) < sum(&even, MindKind::State));
    let f = Fake::new(|_| Ok(pick(0)));
    e.world.settings.minds = MindSettings { pace: Pace::Weighted, ..base };
    minds::month(&mut e, &f, &[]);
    let (now, us, fj) = (e.world.date, find("USA"), find("FJI"));
    assert!(e.world.minds.record.iter().filter(|d| d.kind == MindKind::State && d.country == us).all(|d| d.hold == Some(1)) && !e.world.minds.holds(us, now.plus(1)));
    assert!(e.world.minds.record.iter().filter(|d| d.kind == MindKind::State && d.country == fj).all(|d| d.hold == Some(9)));
    let sizes: BTreeSet<(String, bool)> = f.asked.lock().unwrap().iter().map(|a| (a.country.clone(), a.small)).collect();
    assert!(sizes.contains(&("USA".into(), false)) && sizes.iter().any(|x| x.1) && !sizes.contains(&("USA".into(), true)));
    let systems: BTreeSet<String> = f.asked.lock().unwrap().iter().map(|a| a.request.system.clone()).collect();
    println!("{} questions, {} fixed parts", f.asked.lock().unwrap().len(), systems.len());
    assert!(systems.len() <= 5);
}

fn by_post(e: &mut Engine, n: usize, bill: &'static str, war: &'static [&'static str], act: Option<usize>) -> Fake {
    minds::adopt(e, &on(Reach::Powers, &[MindKind::Person])).unwrap();
    let f = Fake::new(move |a| {
        let at = |k: &dyn Fn(&(String, Value)) -> bool| a.moves.iter().position(k);
        Ok(match a.field.split_once('.').unwrap().0 {
            "bill" => pick(at(&|m| m.1["sign"] == (bill == "sign")).unwrap()),
            "war" => {
                let mut seen = BTreeSet::new();
                let list: Vec<Value> = a.moves.iter().enumerate().filter(|(_, m)| m.0 == ORDER && war.contains(&m.1["posture"].as_str().unwrap()) && seen.insert(m.1["sector"].as_u64())).take(3).map(|(i, _)| json!({"option": i, "reason": "because it was scripted"})).collect();
                if list.is_empty() { pick(0) } else { json!({"strategy": "a line", "choices": list}) }
            }
            _ => pick(act.unwrap_or(0).min(a.moves.len() - 1)),
        })
    });
    months(e, &f, n);
    f
}
fn of_post<'a>(w: &'a World, post: &'a str) -> impl Iterator<Item = &'a Decision> { w.minds.record.iter().filter(move |d| d.kind == MindKind::Person && d.field.starts_with(post)) }

fn rival_president(e: &mut Engine) {
    let p = &mut e.world.country_mut(find("POL")).politics;
    let own = p.presidency.as_ref().unwrap().party.unwrap();
    p.government.coalition = (0..p.parties.len() as u8).filter(|i| *i != own && p.parties[*i as usize].seats > 0).collect();
    for i in p.government.coalition.clone() { p.parties[i as usize].relation = 1.0; p.parties[i as usize].cohesion = 1.0; }
    p.presidency.as_mut().unwrap().veto_override = 1.1;
    p.powers.feud = 1.0;
    p.powers.house = None;
    p.capital = 100.0;
}

#[test]
fn a_head_of_state_signs_or_refuses_as_decided() {
    for line in ["sign", "refuse"] {
        let mut e = world(Some("POL"), &[]);
        rival_president(&mut e);
        let ops = vec![LawOp::SetPolicy { policy: "abortion_access".into(), value: 1.0 }, LawOp::SetPolicy { policy: "religion_state".into(), value: 0.0 }];
        e.execute(Command::new(find("POL"), Source::Player, "politics.bill", json!({"title": "Trial", "ops": ops}))).unwrap();
        by_post(&mut e, 8, line, &[], None);
        let w = &e.world;
        let all: Vec<&Decision> = of_post(w, "bill.").collect();
        assert!(!all.is_empty() && all.iter().all(|d| d.by == Decider::Model && matches!(d.actor, EntityRef::Person(_)) && d.chosen.len() == 1));
        let bill = |d: &Decision| w.country(d.country).politics.bills.iter().find(|b| format!("bill.{}", b.id) == d.field).cloned();
        let reached: Vec<(&&Decision, Bill)> = all.iter().filter(|d| d.chosen[0].refused.is_none()).filter_map(|d| bill(d).filter(|b| b.path.signed.is_some()).map(|b| (d, b))).collect();
        let mut why = std::collections::BTreeMap::<String, usize>::new();
        for d in &all { *why.entry(d.chosen[0].refused.clone().unwrap_or_default()).or_default() += 1; }
        println!("{line}: {} asked, {} reached the president, {} differ, {why:?}", all.len(), reached.len(), all.iter().filter(|d| d.differs()).count());
        assert!(!reached.is_empty());
        for (d, b) in &reached { assert_eq!(b.path.signed, Some(line == "sign"), "{} {}", w.country(d.country).iso3, b.title); }
        assert!(w.minds.pens.iter().all(|p| w.country(p.country).politics.bills.iter().any(|b| b.id == p.bill && b.stage == BillStage::Debate)));
        if line == "sign" { assert!(all.iter().filter(|d| d.differs() && d.chosen[0].refused.is_none()).any(|d| !caused(&e, d.id).is_empty())); }
    }
}

fn stated_number(text: &str, key: &str) -> Option<f64> {
    let at = text.split_once(&format!("\"{key}\":"))?.1.trim_start();
    at[..at.find(|c: char| !matches!(c, '-' | '.' | '0'..='9'))?].parse().ok()
}

fn bill_scored(e: &mut Engine, aim: f64) {
    let c = find("POL");
    rival_president(e);
    let ops = |x: f64| vec![LawOp::SetPolicy { policy: "abortion_access".into(), value: x }];
    e.execute(Command::new(c, Source::Player, "politics.bill", json!({"title": "Trial", "ops": ops(1.0), "urgent": true}))).unwrap();
    let id = e.world.country(c).politics.bills.last().unwrap().id;
    let score = |e: &mut Engine, x: f64| { e.world.country_mut(c).politics.bills.last_mut().unwrap().ops = ops(x); ni_politics::pens::case(&e.world, &e.ctx(), c, id).unwrap().1.score };
    let now = e.world.country(c).enacted(&e.data, e.data.find_policy("abortion_access").unwrap());
    let (mut mild, mut full) = (now, 1.0);
    for _ in 0..40 { let mid = (mild + full) / 2.0; if score(e, mid) > aim { mild = mid } else { full = mid } }
    let got = score(e, full);
    assert!((got - aim).abs() < 1e-6, "{got} {aim}");
    assert!(ni_politics::pens::choosing(&e.world, &e.ctx(), c, e.world.date).contains(&id));
}

#[test]
fn a_head_of_state_is_told_the_score_and_the_line_the_rules_use() {
    let mut e = world(Some("POL"), &[]);
    let limit = ni_politics::signs_from(&e.data);
    bill_scored(&mut e, 1.5 * limit);
    let f = by_post(&mut e, 8, "sign", &[], None);
    let (mut seen, mut between) = (0, 0);
    for a in f.asked.lock().unwrap().iter().filter(|a| a.field.starts_with("bill.")) {
        let text = &a.request.turns[0].text;
        let (score, from) = (stated_number(text, "score_of_the_rules").unwrap(), stated_number(text, "sign_from").unwrap());
        let signs = text.rsplit("\"usual\":").nth(1).unwrap().trim_start().starts_with("true") == (a.moves[0].1["sign"] == true);
        assert_eq!(from, limit);
        if (score - from).abs() < 0.011 { continue; }
        assert_eq!(signs, score >= from, "{score} {from}: {text}");
        seen += 1;
        between += usize::from((score >= from) != (score - from >= from));
    }
    println!("{seen} questions, {between} where a score counted from the line would have told the wrong thing");
    assert!(seen > 0 && between > 0);
}

#[test]
fn a_general_departs_from_the_plan_of_the_staff() {
    let mut e = world(Some("POL"), &[]);
    minds::adopt(&mut e, &on(Reach::Powers, &[MindKind::Person])).unwrap();
    let mut orders = 0;
    for _ in 0..4 {
        by_post(&mut e, 0, "sign", &[], None);
        let f = Fake::new(|a| if a.field.starts_with("war.") { let i = a.moves.iter().position(|m| m.1["posture"] == "withdraw" || m.1["posture"] == "hold").unwrap_or(0); Ok(pick(i)) } else { Ok(pick(usize::from(a.field.starts_with("offer.")))) });
        minds::month(&mut e, &f, &[]);
        let given = e.world.minds.orders.clone();
        assert!(given.iter().all(|o| e.world.warfare.sector(o.sector).is_some()));
        e.step_month(&[]);
        assert!(e.world.minds.orders.is_empty());
        for o in given {
            let d = e.world.minds.record.iter().find(|d| d.id == o.decision).unwrap();
            assert!(matches!(d.actor, EntityRef::Person(p) if e.world.person(p).roles.contains(&Role::Officer) || e.world.country(d.country).politics.holder(Office::ArmyChief) == Some(p)) && d.differs());
            if d.chosen[0].refused.is_some() { continue; }
            orders += 1;
            if let Some(q) = e.world.warfare.sector(o.sector) { assert_eq!(q.posture[o.side as usize], o.posture); }
        }
    }
    println!("{orders} orders of generals carried out, {} decisions", of_post(&e.world, "war.").count());
    assert!(orders > 0);
}

#[test]
fn persons_in_office_act_or_keep_quiet_as_decided() {
    let mut quiet = world(Some("POL"), &[]);
    by_post(&mut quiet, 8, "sign", &[], Some(0));
    let w = &quiet.world;
    let still: Vec<&Decision> = of_post(w, "act.").collect();
    println!("{} questions in 8 months, {} states in full", w.minds.record.len(), w.countries.iter().filter(|c| c.alive() && c.full()).count());
    println!("{} asked about a step of their own, the rules would have acted in {}", still.len(), still.iter().filter(|d| d.differs()).count());
    assert!(!still.is_empty());
    for d in &still { let EntityRef::Person(p) = d.actor else { panic!() }; assert!(w.person(p).last_act.as_ref().is_none_or(|a| a.0 < d.date || a.0 >= d.date.plus(3))); }
    let mut loud = world(Some("POL"), &[]);
    by_post(&mut loud, 8, "sign", &[], Some(1));
    let w = &loud.world;
    let done: Vec<&Decision> = of_post(w, "act.").filter(|d| d.chosen[0].refused.is_none() && w.date.months_since(d.date) >= 3).collect();
    assert!(!done.is_empty());
    println!("{} steps taken: {:?}", done.len(), done.iter().map(|d| d.chosen[0].params["act"].as_str().unwrap_or_default()).collect::<Vec<_>>());
    for d in done { let EntityRef::Person(p) = d.actor else { panic!() }; assert!(w.person(p).last_act.as_ref().is_some_and(|a| a.0 >= d.date), "{:?}", d.chosen[0]); }
}

#[test]
fn decisions_of_persons_are_played_again_and_steps_of_ones_own_stay_hidden() {
    let mut e = world(Some("POL"), &[]);
    let kinds = [MindKind::State, MindKind::Club, MindKind::Person];
    minds::adopt(&mut e, &on(Reach::Powers, &kinds)).unwrap();
    let f = Fake::new(|a| Ok(pick(1.min(a.moves.len() - 1))));
    months(&mut e, &f, 5);
    assert!(["bill.", "war.", "act."].iter().all(|p| of_post(&e.world, p).next().is_some()));
    let tape = Tape::of(&e);
    let mut again = world(Some("POL"), &[]);
    tape.apply(&mut again).unwrap();
    let script = tape.script().unwrap();
    for _ in 0..5 { tape.turn(&mut again).unwrap(); minds::month(&mut again, &script, &[]); again.step_month(&[]); }
    assert_eq!(e.world.minds.record, again.world.minds.record);
    assert_eq!(e.fingerprint(), again.fingerprint());
    let (all, mine) = (Viewer { country: None, omniscient: true }, Viewer { country: Some(find("POL")), omniscient: false });
    for d in of_post(&e.world, "act.") { assert_eq!(minds::view::open_to(&e.world, all, d.id), Some(d.id)); assert_eq!(minds::view::open_to(&e.world, mine, d.id), None); }
}
