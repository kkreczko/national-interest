use ni_core::prelude::*;
use ni_people::PeopleSystem;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};
use EntityRef as E;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone() }
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem), Box::new(PeopleSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn events(e: &Engine, c: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key && x.countries.contains(&c)).count() }
fn chief(e: &Engine, c: CountryId) -> PersonId { ni_people::vitals::chief(&e.world, c).expect("leader") }
fn kill(e: &mut Engine, c: CountryId) -> PersonId { let x = chief(e, c); ni_people::vitals::pass_away(&mut e.world, x, Some("stroke"), ni_people::rules::rules(&e.data)); x }
fn play(e: &mut Engine, c: CountryId) { let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) { e.world.country_mut(c).politics.capital = 100.0; e.world.country_mut(c).services.points = 100.0; e.execute(Command::new(c, Source::Player, action, params.clone())).unwrap_or_else(|x| panic!("{action} {params}: {x}")); }

#[test]
fn each_system_hands_over_power_its_own_way() {
    let mut e = engine(3);
    months(&mut e, 1);
    let (usa, pol, sau) = (id("USA"), id("POL"), id("SAU"));
    let heir = e.world.country(sau).politics.ruler.as_ref().unwrap().heir.as_ref().unwrap().person.unwrap();
    let next = e.world.country(usa).politics.presidency.as_ref().unwrap().next;
    let old: Vec<PersonId> = [usa, pol, sau].iter().map(|c| kill(&mut e, *c)).collect();
    e.step_month(&[]);
    let q = &e.world.country(usa).politics;
    assert_ne!(q.government.leader, old[0]);
    assert_eq!(q.presidency.as_ref().unwrap().person, Some(q.government.leader));
    assert_eq!(q.presidency.as_ref().unwrap().next, next, "the vice president serves out the term");
    let q = &e.world.country(pol).politics;
    let t = q.succession.contest.clone().expect("a leadership contest in the party");
    assert!(t.kind == "party" && t.rivals.len() >= 2);
    assert_ne!(q.government.leader, old[1], "the deputy prime minister runs the country");
    assert_eq!(chief(&e, sau), heir, "the heir takes the throne");
    months(&mut e, 3);
    let q = &e.world.country(pol).politics;
    assert!(q.succession.contest.is_none());
    assert!(t.rivals.iter().any(|r| r.person == q.government.leader), "one of the contenders wins");
    assert!(events(&e, pol, "politics.party_race_over") == 1 && events(&e, sau, "politics.ruler_died") == 1);
}

#[test]
fn a_vacuum_in_a_dictatorship_invites_a_coup() {
    let run = |prepared: bool, seed: u64| {
        let mut e = engine(seed);
        months(&mut e, 1);
        let c = id("BLR");
        play(&mut e, c);
        if prepared {
            let l = e.world.country(c).politics.government.coalition.first().copied();
            let boss = chief(&e, c);
            let x = e.world.people.iter().filter(|p| p.country == c && p.active() && p.id != boss && p.party == l && p.age(e.world.date) > 30 && p.age(e.world.date) < 70).max_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id;
            act(&mut e, c, "politics.anoint", json!({"person": E::Person(x)}));
            act(&mut e, c, "politics.testament", json!({"person": E::Person(x)}));
            for _ in 0..8 { act(&mut e, c, "politics.build_base", json!({"budget": 0.001})); }
        }
        kill(&mut e, c);
        e.step_month(&[]);
        let p = &e.world.country(c).politics;
        let (plot, contest, legit) = (p.plot.as_ref().map_or(0.0, |x| x.strength), p.succession.contest.is_some(), p.legitimacy);
        let heir = p.succession.blessed;
        months(&mut e, 5);
        assert!(e.world.country(c).politics.succession.contest.is_none());
        let _ = heir;
        (plot, contest, legit)
    };
    let (wild, calm) = (run(false, 4), run(true, 4));
    println!("without an heir {wild:?}, with an heir {calm:?}");
    assert!(wild.1 && !calm.1, "only an unsettled succession breeds a clan struggle");
    assert!(wild.0 > calm.0 + 0.2, "coup risk");
    assert!(calm.2 > wild.2);
}

#[test]
fn a_child_on_the_throne_gets_a_regency() {
    let mut e = engine(5);
    months(&mut e, 1);
    let c = id("SAU");
    let heir = e.world.country(c).politics.ruler.as_ref().unwrap().heir.as_ref().unwrap().person.unwrap();
    let born = e.world.date.year() - 14;
    e.world.person_mut(heir).born = born;
    e.world.country_mut(c).politics.ruler.as_mut().unwrap().heir.as_mut().unwrap().born = born;
    kill(&mut e, c);
    e.step_month(&[]);
    let r = e.world.country(c).politics.succession.regency.clone().expect("regency");
    assert!(!r.council.is_empty() && r.until.year() == born + 18);
    e.world.country_mut(c).politics.succession.regency.as_mut().unwrap().until = e.world.date;
    e.step_month(&[]);
    assert!(e.world.country(c).politics.succession.regency.is_none());
}

#[test]
fn a_sick_leader_is_replaced_for_a_while_and_then_for_good() {
    let mut e = engine(6);
    months(&mut e, 1);
    let c = id("FRA");
    play(&mut e, c);
    let boss = chief(&e, c);
    let now = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    p.next_election = Some(now.plus(40));
    if let Some(x) = &mut p.presidency { x.next = now.plus(40); }
    let v = &mut e.world.person_mut(boss).vitals;
    (v.since, v.away, v.open) = (Some(now), Some(now.plus(20)), true);
    let gain = e.world.country(c).politics.capital_gain;
    e.step_month(&[]);
    let a = e.world.country(c).politics.succession.acting.clone().expect("deputy");
    assert!(a.who.is_some() && a.who != Some(boss));
    assert!(e.world.country(c).politics.capital_gain < gain, "a state without a head works worse");
    let v = e.query(Viewer { country: Some(c), omniscient: false }, "politics.succession", &json!({})).unwrap();
    assert!(v["acting"]["who"]["name"].is_string() && v["health"]["away"].is_number());
    months(&mut e, 7);
    assert_ne!(chief(&e, c), boss);
    assert_eq!(events(&e, c, "politics.unfit"), 1);
}

#[test]
fn a_backed_contender_gains_and_saves_survive() {
    let mut e = engine(7);
    months(&mut e, 1);
    let c = id("DEU");
    play(&mut e, c);
    kill(&mut e, c);
    e.step_month(&[]);
    let t = e.world.country(c).politics.succession.contest.clone().expect("fight");
    let last = t.rivals.last().unwrap().clone();
    act(&mut e, c, "politics.back_rival", json!({"person": E::Person(last.person), "budget": 0.001}));
    let after = e.world.country(c).politics.succession.contest.as_ref().unwrap().rivals.iter().find(|r| r.person == last.person).unwrap().force;
    assert!(after > last.force + 0.05);
    let raw = e.save().unwrap();
    let mut b = Engine::load(data(), vec![Box::new(PoliticsSystem), Box::new(PeopleSystem)], Box::new(Idle), &raw).unwrap();
    assert_eq!(e.fingerprint(), b.fingerprint());
    months(&mut e, 4);
    months(&mut b, 4);
    assert_eq!(e.fingerprint(), b.fingerprint());
}

#[test]
fn british_successors_have_british_names() {
    let given = data().extra("people/names/english.json").expect("names");
    let last: Vec<&str> = given["last"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let setup = data().extra("politics/GBR.json").expect("parties");
    let written: Vec<&str> = setup["parties"].as_array().unwrap().iter().filter_map(|p| p["leader"].as_str()).collect();
    let mut e = engine(8);
    months(&mut e, 1);
    let c = id("GBR");
    for round in 0..5 {
        let old = kill(&mut e, c);
        for _ in 0..4 {
            e.step_month(&[]);
            let p = &e.world.country(c).politics;
            let s = &p.succession;
            let mut who: Vec<PersonId> = p.parties.iter().filter_map(|q| q.leader).chain([p.government.leader]).collect();
            who.extend(e.world.people.iter().filter(|x| x.country == c && x.office.is_some()).map(|x| x.id));
            who.extend(s.contest.iter().flat_map(|t| t.rivals.iter().map(|r| r.person)));
            who.extend(p.ruler.iter().flat_map(|r| r.person.into_iter().chain(r.heir.iter().filter_map(|h| h.person))));
            assert!(who.len() > 5, "round {round}: {}", who.len());
            for x in who {
                let x = e.world.person(x);
                assert_eq!(x.country, c, "{} is a foreigner in office", x.name());
                assert!(last.iter().any(|l| *l == x.last) || written.contains(&x.name().as_str()), "round {round}: {} does not sound British", x.name());
            }
        }
        assert_ne!(chief(&e, c), old);
    }
}

#[test]
fn a_minister_forced_to_resign_does_not_come_back_with_the_next_reshuffle() {
    let mut e = engine(3);
    months(&mut e, 1);
    for iso in ["POL", "USA", "RUS"] {
        let c = id(iso);
        let x = e.world.country(c).politics.holder(Office::Finance).expect("a minister of finance");
        ni_people::ops::resign(&mut e.world, x, None, true, ni_people::rules::rules(&e.data));
        assert_eq!(e.world.country(c).politics.holder(Office::Finance), None, "{iso}: the post is not vacant");
        months(&mut e, 1);
        let next = e.world.country(c).politics.holder(Office::Finance);
        assert!(next.is_some() && next != Some(x), "{iso}: {next:?} after {x:?}");
        ni_politics::step_down(&mut e.world, c, Office::Health);
        let after = &e.world.country(c).politics;
        println!("{iso}: {x:?} resigned, now {:?}", e.world.person(x).office);
        assert!(after.holder(Office::Finance) == next && e.world.person(x).office != Some(Office::Finance), "{iso}: the one who resigned is back");
    }
}

#[test]
fn a_minister_who_left_gets_no_other_post_from_the_same_cabinet() {
    let mut e = engine(3);
    months(&mut e, 1);
    for iso in ["POL", "USA", "RUS"] {
        let c = id(iso);
        let x = e.world.country(c).politics.holder(Office::Finance).expect("a minister of finance");
        ni_people::ops::resign(&mut e.world, x, None, false, ni_people::rules::rules(&e.data));
        let sacked = ni_politics::step_down(&mut e.world, c, Office::Defense).expect("a minister of defence");
        for o in [Office::Health, Office::Interior, Office::Foreign, Office::Education, Office::Economy, Office::Justice] {
            ni_politics::step_down(&mut e.world, c, o);
            for y in [x, sacked] { assert!(e.world.country(c).politics.offices.iter().all(|z| z.1 != y), "{iso}: {y:?} is back after a change at {o:?}: {:?}", e.world.person(y).office); }
        }
        assert!(e.world.country(c).politics.left.contains(&x));
        let old = kill(&mut e, c);
        months(&mut e, 4);
        let p = &e.world.country(c).politics;
        assert!(p.leader() != old && !p.left.contains(&x), "{iso}: a new cabinet holds the old one's quarrel");
    }
}

#[test]
fn heads_of_government_and_of_state_who_resign_are_replaced() {
    let mut e = engine(3);
    months(&mut e, 1);
    for (iso, o) in [("POL", Office::HeadOfGovernment), ("POL", Office::HeadOfState), ("USA", Office::HeadOfState), ("RUS", Office::HeadOfState), ("GBR", Office::HeadOfState), ("DEU", Office::OppositionLeader)] {
        let c = id(iso);
        let x = e.world.country(c).politics.holder(o).expect("a head");
        ni_people::ops::resign(&mut e.world, x, None, true, ni_people::rules::rules(&e.data));
        months(&mut e, 1);
        let p = &e.world.country(c).politics;
        assert!(p.offices.iter().all(|y| y.1 != x), "{iso} {o:?}: still in office a month later: {:?}", e.world.person(x).office);
        assert!(p.holder(o).is_some(), "{iso} {o:?}: nobody took over");
        months(&mut e, 4);
        let p = &e.world.country(c).politics;
        println!("{iso} {o:?}: {x:?} gave way to {:?}", p.holder(o));
        assert!(p.offices.iter().all(|y| y.1 != x) && p.leader() != x && p.quit.is_empty(), "{iso} {o:?}: back after five months");
        assert!(p.holder(o).is_some_and(|y| e.world.person(y).active()), "{iso} {o:?}: vacant");
        assert_eq!(events(&e, c, "politics.ruler_died") + events(&e, c, "politics.monarch_died") + events(&e, c, "politics.leader_died"), 0, "{iso} {o:?}: told as a death");
    }
    assert_eq!(events(&e, id("GBR"), "politics.monarch_abdicated"), 1);
}
