use ni_core::prelude::*;
use ni_llm::{Answers, Ask, LlmError, Reply, Task};
use ni_nations::{brain::appeal, diplomacy::{by_model, grantable, offer, would_comply}, menace::Field, orgs::{council, vote}, war::declare, willing};
use ni_server::{game::control, minds::{self, Tape}};
use std::{path::Path, sync::{Arc, Mutex, OnceLock}};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone()
}
fn find(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn world(on: bool) -> Engine { world_of("POL", on) }
fn world_of(me: &str, on: bool) -> Engine {
    let mut e = ni_server::new_engine(data(), 7, "en");
    e.execute(control(&data(), find(me), &Controller::Player { player: 0 })).unwrap();
    e.execute(Command::new(find(me), Source::System, "cabinet.all", json!({"rein": "run"}))).unwrap();
    if on { minds::adopt(&mut e, &MindSettings { on: true, kinds: [MindKind::Person].into(), reach: Reach::Powers, ..Default::default() }).unwrap(); }
    e
}
struct Fake { say: Option<bool>, asked: Mutex<Vec<Ask>> }
impl Fake { fn new(say: Option<bool>) -> Self { Fake { say, asked: Mutex::new(vec![]) } } }
impl Answers for Fake {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> {
        if !a.field.starts_with("offer.") { return Err(LlmError::Timeout); }
        self.asked.lock().unwrap().push(a.clone());
        let i = a.moves.iter().position(|m| Some(m.1["accept"] == true) == self.say).ok_or(LlmError::Timeout)?;
        Ok(Reply { text: String::new(), json: json!({"strategy": "a line", "choices": [{"option": i, "reason": "our voters would not have it"}]}), provider: "scripted".into() })
    }
}
fn propose(e: &mut Engine, to: &str, kind: &str) -> Result<Outcome, String> { e.execute(Command::new(find("POL"), Source::Player, "nations.treaty", json!({"country": to, "kind": kind}))) }
fn signed(e: &Engine, to: &str) -> bool { e.world.diplomacy.treaty(find("POL"), find(to), TreatyKind::IntelSharing) }
fn wish(e: &Engine, to: CountryId) -> f64 { willing(&e.world, to, find("POL"), TreatyKind::IntelSharing).iter().map(|x| x.1).sum() }
fn round(e: &mut Engine, f: &dyn Answers) { minds::month(e, f, &[]); e.step_month(&[]); }
fn between(e: &Engine, yes: bool) -> String {
    let w = &e.world;
    let v: Vec<(f64, String)> = w.countries.iter().filter(|c| c.alive() && c.full() && !c.played() && !w.diplomacy.treaty(find("POL"), c.id, TreatyKind::IntelSharing)).map(|c| (wish(e, c.id), c.iso3.clone())).filter(|x| (x.0 > 0.0) == yes).collect();
    v.into_iter().max_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap().1
}

#[test]
fn a_leader_answers_a_proposal_against_the_rules() {
    let mut e = world(true);
    let (warm, cold) = (between(&e, true), between(&e, false));
    println!("{warm} would sign by the rules, {cold} would not");
    for to in [&warm, &cold] {
        assert_eq!(propose(&mut e, to, "intel_sharing").unwrap().key, "result.offer_sent");
        assert!(propose(&mut e, to, "intel_sharing").unwrap_err().contains("still waits"));
        assert!(!signed(&e, to));
    }
    let mut other = world(true);
    for to in [&warm, &cold] { propose(&mut other, to, "intel_sharing").unwrap(); }
    for (e, yes) in [(&mut e, false), (&mut other, true)] {
        let f = Fake::new(Some(yes));
        round(e, &f);
        let own: Vec<Decision> = e.world.minds.record.iter().filter(|d| d.field.starts_with("offer.") && [find(&warm), find(&cold)].contains(&d.country)).cloned().collect();
        assert_eq!(own.len(), 2);
        assert!(own.iter().all(|d| d.by == Decider::Model && matches!(d.actor, EntityRef::Person(_)) && d.chosen.len() == 1 && d.chosen[0].refused.is_none()), "{own:?}");
        assert_eq!(own.iter().filter(|d| d.differs()).count(), 1);
        assert_eq!((signed(e, &warm), signed(e, &cold)), (yes, yes));
        assert!(e.world.diplomacy.offers.iter().all(|o| o.from != find("POL")));
        let told: Vec<&Event> = e.world.events.iter().filter(|x| x.key == "offer_refused" && x.countries.contains(&find("POL"))).collect();
        assert_eq!(told.len(), if yes { 0 } else { 2 });
        for x in told {
            assert_eq!(x.args["why"], "our voters would not have it");
            assert!(x.visible_to(find("POL")) && !x.visible_to(find("CHN")) && e.world.minds.behind_event(x).is_some());
            for lang in ["en", "pl"] { let t = e.world.render(&e.data, lang, "event.offer_refused.body", &x.args); assert!(t.contains("our voters") && !t.contains(['{', '#']), "{t}"); }
        }
        let asked = f.asked.lock().unwrap();
        let text = &asked.iter().find(|a| a.country == warm).unwrap().request.turns[0].text;
        for k in ["proposal", "your_relations_with_them", "what_moves_the_score", "score_of_the_rules"] { assert!(text.contains(k), "{k}"); }
        assert!(!text.contains("{from}") && !text.contains("{what}"));
    }
}

#[test]
fn without_an_answer_the_rules_decide_a_month_later() {
    let mut e = world(true);
    let list: Vec<String> = e.world.countries.iter().filter(|c| c.alive() && c.full() && !c.played() && !signed(&e, &c.iso3)).map(|c| c.iso3.clone()).collect();
    e.world.country_mut(find("POL")).politics.capital = 1e4;
    for to in &list { propose(&mut e, to, "intel_sharing").unwrap(); }
    let mine = |e: &Engine| e.world.diplomacy.offers.iter().filter(|o| o.from == find("POL")).count();
    let f = Fake::new(None);
    round(&mut e, &f);
    assert_eq!(mine(&e), list.len());
    let before: Vec<(String, f64)> = e.world.diplomacy.offers.iter().filter(|o| o.from == find("POL")).map(|o| (e.world.country(o.to).iso3.clone(), appeal(&e.world, &e.ctx(), o.to, o))).collect();
    round(&mut e, &f);
    assert_eq!(mine(&e), 0);
    let clear: Vec<&(String, f64)> = before.iter().filter(|x| x.1.abs() > 0.15).collect();
    println!("{} of {} clear, {} signed", clear.len(), before.len(), before.iter().filter(|x| signed(&e, &x.0)).count());
    assert!(clear.iter().any(|x| x.1 > 0.0) && clear.iter().any(|x| x.1 < 0.0));
    for (to, v) in clear { assert_eq!(signed(&e, to), *v > 0.0, "{to} {v}"); }
}

#[test]
fn with_models_off_the_answer_comes_at_once() {
    let mut e = world(false);
    for yes in [true, false] {
        let to = between(&e, yes);
        assert_eq!(propose(&mut e, &to, "intel_sharing").unwrap().data["accepted"], yes);
        assert_eq!(signed(&e, &to), yes);
    }
    assert!(e.world.diplomacy.offers.is_empty() && e.world.events.iter().all(|x| x.key != "offer_refused"));
}

#[test]
fn answers_to_proposals_are_played_again() {
    let go = |a: &dyn Answers| {
        let mut e = world(true);
        for k in [true, false] { let to = between(&e, k); propose(&mut e, &to, "intel_sharing").unwrap(); }
        for _ in 0..3 { minds::month(&mut e, a, &[]); e.step_month(&[]); }
        e
    };
    let e = go(&Fake::new(Some(true)));
    let n = e.world.minds.record.iter().filter(|d| d.field.starts_with("offer.") && d.by == Decider::Model).count();
    println!("{n} answers in three months");
    assert!(n >= 2);
    let again = go(&Tape::of(&e).script().unwrap());
    assert_eq!(again.world.minds.record, e.world.minds.record);
    assert_eq!(again.fingerprint(), e.fingerprint());
    let log = Engine::replay(data(), ni_server::systems(), ni_server::brain(), 7, "en", &e.log, e.world.date).unwrap();
    assert_eq!(log.fingerprint(), e.fingerprint());
}

struct Peace;
impl Answers for Peace {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> {
        let i = match a.field.split_once('.').map(|x| x.0) { Some("offer") => a.moves.iter().position(|m| m.1["accept"] == true), Some("war") => a.moves.iter().position(|m| m.0 == ORDER), _ => None }.ok_or(LlmError::Timeout)?;
        Ok(Reply { text: String::new(), json: json!({"strategy": "a line", "choices": [{"option": i, "reason": "it was time"}]}), provider: "scripted".into() })
    }
}

#[test]
fn an_order_given_before_a_peace_is_told_as_not_carried_out() {
    let mut e = world(true);
    let mut lost = 0;
    for _ in 0..4 {
        let pairs: Vec<(u32, CountryId, CountryId)> = e.world.wars.iter().enumerate().filter(|(i, x)| x.until.is_none() && e.world.warfare.sectors.iter().any(|s| s.war == *i as u32)).map(|(i, x)| { let (a, b) = (x.attackers[0], x.defenders[0]); (i as u32, a.min(b), a.max(b)) }).filter(|x| by_model(&e.world, x.1) && by_model(&e.world, x.2)).collect();
        for (war, from, to) in &pairs { offer(&mut e.world, *from, *to, OfferKind::Peace { war: *war, terms: "status_quo".into(), reparations: 0.0 }); }
        minds::month(&mut e, &Peace, &[]);
        for (war, ..) in &pairs { assert!(e.world.wars[*war as usize].until.is_some()); }
        let gone: Vec<Directive> = e.world.minds.orders.iter().filter(|o| e.world.warfare.sector(o.sector).is_none()).cloned().collect();
        e.step_month(&[]);
        assert!(e.world.minds.orders.is_empty());
        for o in &gone {
            let d = e.world.minds.record.iter().find(|d| d.id == o.decision).unwrap();
            assert!(d.chosen.iter().any(|c| c.params["sector"].as_u64() == Some(u64::from(o.sector)) && c.refused.as_deref() == Some(FOUGHT)), "{d:?}");
        }
        lost += gone.len();
    }
    println!("{lost} orders overtaken by a peace");
    assert!(lost > 0);
}

struct Post<'a> { start: &'a str, yes: Option<bool>, asked: Mutex<Vec<String>> }
impl Answers for Post<'_> {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> {
        if !a.field.starts_with(self.start) { return Err(LlmError::Timeout); }
        self.asked.lock().unwrap().push(a.field.clone());
        if a.field.starts_with("threat.") { for k in ["ultimatum", "chance_they_act_0_to_1", "price_of_giving_way", "your_relations_with_them", "score_of_the_rules"] { assert!(a.request.turns[0].text.contains(k), "{k}"); } }
        let i = a.moves.iter().position(|m| Some(m.1["accept"] == true) == self.yes).ok_or(LlmError::Timeout)?;
        Ok(Reply { text: String::new(), json: json!({"strategy": "a line", "choices": [{"option": i, "reason": "we owe it to our people"}]}), provider: "scripted".into() })
    }
}
const SENDER: &str = "RUS";
fn press(e: &mut Engine) -> [(CountryId, u32); 2] {
    let me = find(SENDER);
    let (w, d) = (&e.world, &e.data);
    let field = Field::new(w, d);
    let v: Vec<(f64, CountryId)> = w.countries.iter().filter(|c| by_model(w, c.id)).map(|c| (would_comply(w, d, &field, &Threat { id: 0, from: me, to: c.id, demand: "open_market".into(), action: "sanctions".into(), params: json!({}), made: w.date, deadline: w.date.plus(4), nuclear: false, believed: 0.0, resolved: false, why: vec![], defied: false }), c.id)).collect();
    let soft = v.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let hard = v.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    println!("softest {} {:.3}, hardest {} {:.3}", w.country(soft.1).iso3, soft.0, w.country(hard.1).iso3, hard.0);
    assert!(soft.0 > 0.0 && hard.0 < 0.0);
    let list = [soft.1, hard.1];
    e.world.country_mut(me).politics.capital = 1e4;
    list.map(|to| {
        let iso = e.world.country(to).iso3.clone();
        e.execute(Command::new(me, Source::Player, "nations.demand", json!({"country": iso, "demand": "open_market", "means": "sanctions", "months": 4}))).unwrap();
        (to, e.world.diplomacy.threats.last().unwrap().id)
    })
}
fn told(e: &Engine, key: &str, c: CountryId) -> bool { e.world.events.iter().any(|x| x.key == key && x.countries.contains(&c) && x.countries.contains(&find(SENDER))) }

#[test]
fn a_leader_answers_an_ultimatum_and_a_refusal_stands() {
    let mut firm = world_of(SENDER, true);
    let [(soft, id), _] = press(&mut firm);
    let f = Post { start: "threat.", yes: Some(false), asked: Default::default() };
    round(&mut firm, &f);
    round(&mut firm, &f);
    let t = firm.world.diplomacy.threats.iter().find(|t| t.id == id).unwrap();
    assert!(t.defied && !t.resolved && told(&firm, "defiance_said", soft) && !told(&firm, "threat_obeyed", soft));
    assert_eq!(f.asked.lock().unwrap().iter().filter(|x| **x == format!("threat.{id}")).count(), 1);
    let d = firm.world.minds.record.iter().find(|d| d.field == format!("threat.{id}")).unwrap();
    assert!(d.by == Decider::Model && d.differs() && d.chosen[0].refused.is_none() && matches!(d.actor, EntityRef::Person(_)));
    let x = firm.world.events.iter().find(|x| x.key == "defiance_said" && x.countries.contains(&soft)).unwrap();
    for lang in ["en", "pl"] { let t = firm.world.render(&firm.data, lang, "event.defiance_said.body", &x.args); assert!(t.contains("we owe it") && !t.contains(['{', '#']), "{t}"); }

    let mut meek = world_of(SENDER, true);
    let [_, (hard, id)] = press(&mut meek);
    round(&mut meek, &Post { start: "threat.", yes: Some(true), asked: Default::default() });
    assert!(told(&meek, "threat_obeyed", hard) && meek.world.diplomacy.threats.iter().find(|t| t.id == id).is_none_or(|t| t.resolved));
}

#[test]
fn an_ultimatum_without_an_answer_is_judged_by_the_rules_a_month_later() {
    let mut e = world_of(SENDER, true);
    let [(soft, a), (hard, b)] = press(&mut e);
    let f = Post { start: "threat.", yes: None, asked: Default::default() };
    round(&mut e, &f);
    assert!(!told(&e, "threat_obeyed", soft));
    round(&mut e, &f);
    assert!(told(&e, "threat_obeyed", soft) && !told(&e, "threat_obeyed", hard));
    assert!([a, b].iter().all(|id| e.world.diplomacy.threats.iter().all(|t| t.id != *id || !t.defied)));
    let mut off = world_of(SENDER, false);
    let me = find(SENDER);
    off.world.country_mut(me).politics.capital = 1e4;
    let iso = off.world.country(soft).iso3.clone();
    off.execute(Command::new(me, Source::Player, "nations.demand", json!({"country": iso, "demand": "open_market", "means": "sanctions", "months": 4}))).unwrap();
    off.step_month(&[]);
    assert!(told(&off, "threat_obeyed", soft));
}

#[test]
fn allies_called_to_a_war_choose_whether_to_come() {
    for yes in [Some(true), Some(false), None] {
        let mut e = world(true);
        let (a, d) = (find("RUS"), find("LTU"));
        let friends: Vec<CountryId> = e.world.country_ids().filter(|x| *x != a && *x != d && ni_nations::power::allied(&e.world, *x, d) && !ni_nations::power::allied(&e.world, *x, a) && by_model(&e.world, *x)).collect();
        assert!(friends.len() > 3);
        let cause = e.world.cause(Some(a), "cause.threat", args! {"from" => EntityRef::Country(a), "to" => EntityRef::Country(d), "demand" => "#demand.tribute"}, false);
        let data = data();
        declare(&mut e.world, &Ctx { data: &data, seed: 7, tick: 0, systems: &[] }, a, d, "punish", vec![], cause);
        let k = e.world.wars.len() - 1;
        let calls = e.world.diplomacy.offers.iter().filter(|o| matches!(o.what, OfferKind::CallToArms { .. })).count();
        assert!(calls >= friends.len() && friends.iter().all(|x| !e.world.wars[k].defenders.contains(x)));
        round(&mut e, &Post { start: "offer.", yes, asked: Default::default() });
        let joined = |e: &Engine| friends.iter().filter(|x| e.world.wars[k].defenders.contains(x)).count();
        println!("{yes:?}: {} of {} came", joined(&e), friends.len());
        match yes { Some(true) => assert_eq!(joined(&e), friends.len()), _ => assert_eq!(joined(&e), 0) }
        if yes.is_none() { e.step_month(&[]); assert!(e.world.diplomacy.offers.iter().all(|o| !friends.contains(&o.to) || !matches!(o.what, OfferKind::CallToArms { war } if war as usize == k))); println!("by the rules: {} came", joined(&e)); }
    }
}

#[test]
fn a_leader_is_asked_only_about_a_demand_that_can_still_be_met() {
    let mut e = world(true);
    let me = find("POL");
    let to = e.world.countries.iter().find(|c| by_model(&e.world, c.id) && ni_nations::power::embargoed(&e.world, c.id, me) == 0).unwrap().id;
    let (made, deadline) = (e.world.date, e.world.date.plus(4));
    let ask = |id: u32, demand: &str| Threat { id, from: me, to, demand: demand.into(), action: "sanctions".into(), params: json!({}), made, deadline, nuclear: false, believed: 0.0, resolved: false, why: vec![], defied: false };
    e.world.diplomacy.threats.extend([ask(900_001, "lift_sanctions"), ask(900_002, "open_market")]);
    assert_eq!(e.world.diplomacy.threats.iter().rev().take(2).map(|t| grantable(&e.world, t)).collect::<Vec<_>>(), [true, false]);
    let f = Post { start: "threat.", yes: Some(false), asked: Default::default() };
    minds::month(&mut e, &f, &[]);
    let list = f.asked.lock().unwrap();
    assert!(list.contains(&"threat.900002".to_string()) && !list.contains(&"threat.900001".to_string()));
    let d = e.world.minds.record.iter().find(|d| d.field == "threat.900002").unwrap();
    assert!(d.rules.len() == 1 && d.rules[0].action == ANSWER && d.chosen.len() == 1);
}

struct Ballots { vote: &'static str, asked: Mutex<Vec<CountryId>> }
impl Answers for Ballots {
    fn open(&self, _: Task) -> Result<(), LlmError> { Ok(()) }
    fn answer(&self, a: &Ask) -> Result<Reply, LlmError> {
        if !a.field.starts_with("vote.") { return Err(LlmError::Timeout); }
        self.asked.lock().unwrap().push(find(&a.country));
        for k in ["draft_resolution", "your_vote_against_is_a_veto", "score_of_the_rules", "what_moves_the_score"] { assert!(a.request.turns[0].text.contains(k), "{k}"); }
        let i = a.moves.iter().position(|m| m.1["vote"] == self.vote).unwrap();
        Ok(Reply { text: String::new(), json: json!({"strategy": "a line", "choices": [{"option": i, "reason": "for the record"}]}), provider: "scripted".into() })
    }
}

#[test]
fn members_of_the_council_vote_as_their_leaders_decided() {
    for (answer, value) in [("yes", 1), ("no", -1), ("abstain", 0)] {
        let mut e = world(true);
        e.world.country_mut(find("POL")).politics.capital = 1e4;
        let id = e.execute(Command::new(find("POL"), Source::Player, "nations.resolution", json!({"country": "PRK", "kind": "condemn"}))).unwrap().data["draft"].as_u64().unwrap() as u32;
        let draft = |e: &Engine| e.world.orgs.drafts.iter().find(|d| d.id == id).cloned().unwrap();
        while draft(&e).vote_on > e.world.date { assert!(e.world.country_ids().all(|c| !council::awaited(&e.world, c).contains(&id))); e.step_month(&[]); }
        let seats = council::voters(&e.world, &draft(&e));
        let led: Vec<CountryId> = seats.iter().copied().filter(|c| by_model(&e.world, *c)).collect();
        let rules: Vec<(CountryId, i8)> = led.iter().map(|c| (*c, vote::ballot(&e.world, &e.ctx(), *c, &draft(&e), false).vote)).collect();
        let f = Ballots { vote: answer, asked: Default::default() };
        round(&mut e, &f);
        let d = draft(&e);
        println!("{answer}: {} of {} seats led, yes {} no {}, rules {:?}", led.len(), seats.len(), d.yes, d.no, rules.iter().map(|x| x.1).collect::<Vec<_>>());
        assert!(led.len() > 4 && d.closed.is_some());
        let mut asked = f.asked.lock().unwrap().clone();
        asked.sort();
        let mut own = led.clone();
        own.sort();
        assert_eq!(asked, own);
        for (c, usual) in &rules {
            let b = d.ballots.iter().find(|b| b.country == *c).unwrap();
            assert_eq!((b.vote, b.veto), (value, value < 0 && e.world.orgs.permanent.contains(c)));
            let x = e.world.minds.record.iter().find(|x| x.country == *c && x.field == format!("vote.{id}")).unwrap();
            assert!(x.by == Decider::Model && x.chosen[0].refused.is_none());
            assert_eq!(x.differs(), *usual != value);
        }
    }
}
