use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};
use EntityRef as E;

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn play(iso: &str, seed: u64) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = data().find_country(iso).expect("country");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.step_month(&[]);
    e.world.country_mut(c).politics.next_election = Some(e.world.date.plus(48));
    (e, c)
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn disgrace(e: &mut Engine, p: PersonId) { e.world.person_mut(p).secrets.push(Secret { key: "bribe_taken".into(), args: Default::default(), severity: 0.8, known_by: vec![], public: true, fake: false }); }
fn minister(e: &Engine, c: CountryId) -> PersonId { [Office::Economy, Office::Finance, Office::Interior].iter().find_map(|o| e.world.country(c).politics.holder(*o)).expect("minister") }
fn inquiry(e: &Engine, c: CountryId, id: u32) -> &Commission { e.world.country(c).politics.powers.commissions.iter().find(|q| q.id == id).expect("inquiry") }
fn number(o: &Outcome) -> u32 { o.data["inquiry"].as_u64().expect("number of the inquiry") as u32 }

#[test]
fn committees_mirror_the_chamber_and_read_bills_first() {
    let (mut e, c) = play("POL", 3);
    let p = &e.world.country(c).politics;
    assert_eq!(p.powers.panels.len(), 6);
    let all: u32 = p.parties.iter().map(|q| q.seats).sum();
    for x in &p.powers.panels {
        assert_eq!(x.seats.iter().map(|s| s.1).sum::<u32>(), 9);
        for (i, n) in &x.seats { let fair = 9.0 * p.parties[*i as usize].seats as f64 / all as f64; assert!((*n as f64 - fair).abs() < 1.0, "{} seats where {fair:.1} are due", n); }
        for m in &x.members { let q = e.world.person(*m); assert!(q.roles.contains(&Role::Mp) && q.active() && x.seats.iter().any(|s| Some(s.0) == q.party)); }
        assert!(x.members.contains(&x.chair.expect("chair")));
    }
    let vat = data().policy("vat");
    let now = e.world.country(c).enacted(&data(), vat);
    let table = |e: &mut Engine, urgent: bool| { act(e, c, "politics.bill", json!({"title": "VAT", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.4}], "urgent": urgent})).expect("bill").data["bill"].as_u64().unwrap() as u32 };
    let (slow, fast) = (table(&mut e, false), table(&mut e, true));
    e.step_month(&[]);
    e.step_month(&[]);
    let find = |id: u32| e.world.country(c).politics.bills.iter().find(|b| b.id == id).expect("bill");
    assert!(find(fast).path.reading.is_none(), "an urgent bill skips the committee");
    let r = find(slow).path.reading.as_ref().expect("the committee read the bill");
    assert_eq!((r.field.as_str(), r.all), ("budget", 9));
    if r.advice == Advice::Amended { let LawOp::SetPolicy { value, .. } = &find(slow).ops[0] else { panic!() }; assert!(*value > now && *value < 0.4 && !r.was.is_empty(), "{value}"); }
    else { assert!(r.advice == Advice::Against || r.yes * 2 > r.all, "{:?} with {} of {}", r.advice, r.yes, r.all); }
}

#[test]
fn an_inquiry_hears_witnesses_for_months_and_ends_with_a_report() {
    let (mut e, c) = play("DEU", 5);
    let x = minister(&e, c);
    disgrace(&mut e, x);
    let id = number(&act(&mut e, c, "politics.inquiry_open", json!({"person": E::Person(x)})).expect("a quarter of the Bundestag is enough"));
    let q = inquiry(&e, c, id).clone();
    assert!(q.minority && q.forum == Forum::Parliament && q.members.len() >= 7 && q.chair.is_some_and(|p| q.members.contains(&p)) && !q.members.contains(&x));
    assert!(e.world.events.iter().any(|v| v.key == "politics.inquiry_opened" && v.visible_to(CountryId(0))));
    act(&mut e, c, "politics.inquiry_conduct", json!({"inquiry": id, "way": "cooperate"})).expect("conduct");
    for _ in 0..34 { if !inquiry(&e, c, id).open() { break; } e.step_month(&[]); }
    let q = inquiry(&e, c, id);
    assert_eq!(q.phase, Sitting::Reported, "{:?}", q.ended);
    assert!(q.ended.unwrap().months_since(q.opened) >= 9 && q.hearings.len() >= 3);
    assert!(q.finding.is_some_and(|f| f > Ruling::Clears) && q.proof > 0.45, "a proven affair: {:?} at {:.2}", q.finding, q.proof);
}

#[test]
fn the_leader_is_called_and_silence_is_absence() {
    let (mut e, c) = play("DEU", 5);
    let x = minister(&e, c);
    disgrace(&mut e, x);
    for f in ["justice"] { act(&mut e, c, "cabinet.field", json!({"field": f, "rein": "mine"})).expect("field"); }
    let id = number(&act(&mut e, c, "politics.inquiry_open", json!({"person": E::Person(x)})).expect("inquiry"));
    let boss = e.world.country(c).politics.government.leader;
    let place = e.world.country(c).politics.powers.commissions.iter().position(|q| q.id == id).unwrap();
    e.world.country_mut(c).politics.powers.commissions[place].queue = vec![boss, boss];
    assert!(act(&mut e, c, "politics.inquiry_testify", json!({"inquiry": id, "reply": "truth"})).is_err(), "not called yet");
    e.step_month(&[]);
    assert!(inquiry(&e, c, id).hearings.iter().any(|h| h.person == boss && h.reply == Reply::Called));
    act(&mut e, c, "politics.inquiry_testify", json!({"inquiry": id, "reply": "truth"})).expect("testimony");
    assert!(inquiry(&e, c, id).hearings.iter().any(|h| h.person == boss && h.reply == Reply::Told));
    e.step_month(&[]);
    e.step_month(&[]);
    assert!(inquiry(&e, c, id).hearings.iter().any(|h| h.person == boss && h.reply == Reply::Absent), "{:?}", inquiry(&e, c, id).hearings);
}

#[test]
fn the_report_can_cost_a_minister_the_office_and_defying_it_has_a_price() {
    for accept in [true, false] {
        let (mut e, c) = play("DEU", 5);
        let x = minister(&e, c);
        disgrace(&mut e, x);
        let id = number(&act(&mut e, c, "politics.inquiry_open", json!({"person": E::Person(x)})).expect("inquiry"));
        let now = e.world.date;
        { let q = e.world.country_mut(c).politics.powers.commissions.iter_mut().find(|q| q.id == id).unwrap(); q.proof = 0.95; q.truth = 0.95; q.queue.clear(); q.due = now; }
        for _ in 0..8 { if !inquiry(&e, c, id).open() { break; } e.step_month(&[]); }
        assert!(inquiry(&e, c, id).finding >= Some(Ruling::Dismiss) && inquiry(&e, c, id).demand.is_some(), "{:?}", inquiry(&e, c, id).finding);
        let before = e.world.country(c).politics.legitimacy;
        act(&mut e, c, "politics.inquiry_answer", json!({"inquiry": id, "accept": accept})).expect("answer");
        assert_eq!(e.world.person(x).office.is_none(), accept);
        assert_eq!(e.world.country(c).politics.legitimacy < before, !accept);
        assert!(act(&mut e, c, "politics.inquiry_answer", json!({"inquiry": id, "accept": true})).is_err(), "one answer only");
    }
}

#[test]
fn without_a_free_chamber_the_party_looks_into_it_quietly() {
    let (mut e, c) = play("CHN", 7);
    assert!(e.world.country(c).politics.powers.panels.is_empty());
    let x = minister(&e, c);
    let id = number(&act(&mut e, c, "politics.inquiry_open", json!({"person": E::Person(x)})).expect("inquiry"));
    assert_eq!(inquiry(&e, c, id).forum, Forum::Party);
    for _ in 0..9 { e.step_month(&[]); }
    assert!(!inquiry(&e, c, id).open());
    let other = data().find_country("POL").unwrap();
    assert!(!e.world.events.iter().any(|v| v.key.starts_with("politics.inquiry_") && v.key != "politics.inquiry_dismissed" && v.countries.first() == Some(&c) && v.visible_to(other)));
    let seen = |who: CountryId| e.query(Viewer { country: Some(who), omniscient: false }, "politics.committees", &json!({"country": E::Country(c)})).unwrap()["inquiries"].as_array().unwrap().len();
    assert_eq!((seen(c), seen(other)), (1, 0));
}

#[test]
fn the_opposition_calls_an_inquiry_into_an_affair_of_a_public_body() {
    let (mut e, c) = play("DEU", 5);
    let x = minister(&e, c);
    disgrace(&mut e, x);
    let desk = TENDERS as u8;
    for _ in 0..24 {
        let now = e.world.date;
        e.world.country_mut(c).bureaus.affairs.push(Affair { date: now, desk, who: x, amount: 5.0, by: "press".into(), end: "open".into(), probe: None });
        e.world.emit(Event::new("state.affair", 60.0).country(c).entity(E::Person(x)));
        e.step_month(&[]);
        if e.world.country(c).politics.powers.commissions.iter().any(|q| q.desk == Some(desk)) { break; }
        let v = e.query(Viewer { country: Some(c), omniscient: false }, "politics.committees", &json!({})).unwrap();
        let g = v["grounds"].as_array().unwrap().iter().find(|g| g["person"]["id"] == json!(E::Person(x)) || g["person"]["name"] == e.world.person(x).name()).expect("the affair is not among the grounds").clone();
        let told = e.preview(&Command::new(c, Source::Player, "politics.inquiry_open", json!({"person": E::Person(x)})));
        assert!(g["affair"]["amount"] == 5.0 && (g["busy"] == true || told.is_ok_and(|p| p.effects["votes"] == g["votes"].as_f64().unwrap())), "{g}");
    }
    let p = &e.world.country(c).politics;
    let q = p.powers.commissions.iter().find(|q| q.desk == Some(desk)).expect("nobody looked into the affair in two years");
    let by = q.by.expect("a party behind it");
    println!("called by party {by} with {} votes against {}", q.votes.0, q.votes.1);
    assert!(q.subject == x && q.kind == "corruption" && !p.governing(by), "{q:?}");
}
