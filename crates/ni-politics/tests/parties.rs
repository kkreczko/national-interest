use ni_core::prelude::*;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn play(e: &mut Engine, c: CountryId) { let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; w.services.points = 50.0; }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.world.country_mut(c).politics.capital = 100.0; e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")) }
fn ask(e: &Engine, c: CountryId, method: &str) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, &format!("politics.{method}"), &json!({})).unwrap_or_else(|x| panic!("{method}: {x}")) }
fn card(v: &Value, i: usize) -> Value { v.as_array().unwrap().iter().find(|x| x["id"] == i as u64).cloned().unwrap_or_else(|| panic!("no party {i}")) }
fn events(e: &Engine, c: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == format!("politics.{key}") && x.countries.contains(&c)).count() }
fn person(e: &mut Engine, c: CountryId, name: &str, party: Option<u8>, roles: Vec<Role>, views: Views, ambition: f64, influence: f64) -> PersonId {
    let w = &mut e.world;
    let id = PersonId(w.people.len() as u32);
    w.people.push(Person { id, country: c, first: name.into(), last: "Tester".into(), female: false, born: 1980, face: 0, roles, office: None, party, employer: None, region: None, status: LifeStatus::Active, views,
        traits: Traits { ambition, courage: 0.7, greed: 0.5, integrity: 0.4, loyalty: 0.3, cunning: 0.5, empathy: 0.5, aggression: 0.3, competence: 0.5 },
        opinion: Default::default(), memories: vec![], secrets: vec![], family: vec![], influence, wealth: 0.0, stress: 0.0, fear: 0.0, health: 1.0, goal: String::new(), last_act: None, vitals: Default::default(), fortune: Default::default(), backbench: false, served: false, skills: None });
    id
}
fn crew(e: &mut Engine, c: CountryId) {
    let parties = e.world.country(c).politics.parties.clone();
    for (i, q) in parties.iter().enumerate() {
        person(e, c, &format!("Chief{i}"), Some(i as u8), vec![Role::Politician], q.views, 0.5, 0.7);
        for k in 0..3 { let v = std::array::from_fn(|a| q.views[a] + if a == k { 0.03 } else { 0.0 }); person(e, c, &format!("Deputy{i}{k}"), Some(i as u8), vec![Role::Mp], v, 0.5, 0.3); }
    }
    person(e, c, "Spy", None, vec![Role::Spy], [0.0; 4], 0.3, 0.4);
    e.world.country_mut(c).politics.offices.clear();
}
fn sound(e: &Engine) {
    for c in &e.world.countries {
        let p = &c.politics;
        let s: f64 = p.parties.iter().map(|q| q.polls).sum();
        assert!((s - 1.0).abs() < 1e-6, "{}: support {s}", c.iso3);
        assert!(p.parties.iter().map(|q| q.seats).sum::<u32>() <= p.seats_total, "{}: too many seats", c.iso3);
        for g in c.regions.iter().flat_map(|r| &r.groups) { assert_eq!(g.party_support.len(), p.parties.len()); assert!(g.party_support.iter().all(|x| (0.0..=1.0).contains(x)) && g.party_support.iter().sum::<f64>() < 1.0); }
        for (i, q) in p.parties.iter().enumerate() { if q.dissolved.is_some() { assert!(q.banned && q.seats == 0 && !p.governing(i as u8) && q.polls == 0.0, "{} {}", c.iso3, q.short); } }
        assert!(p.parties.iter().filter(|q| q.live()).count() <= 15);
        assert!(p.government.coalition.iter().all(|i| p.parties[*i as usize].live()), "{}", c.iso3);
    }
}
fn neglect(e: &mut Engine, c: CountryId, k: GroupKind, views: Views) {
    for r in &mut e.world.country_mut(c).regions { let total: f64 = r.groups.iter().map(|g| g.size).sum(); for (i, g) in r.groups.iter_mut().enumerate() { if i == k.i() { g.size = total * 0.45; g.views = views; g.approval = 0.2; g.radicalism = 0.35; } } }
}

#[test]
fn ignored_voters_get_a_party_with_a_real_founder() {
    let mut e = engine(31);
    let c = id("POL");
    crew(&mut e, c);
    let views = [-0.7, 0.75, -0.6, 0.6];
    let who = person(&mut e, c, "Tribune", None, vec![Role::UnionLeader], views, 0.9, 0.5);
    let before = e.world.country(c).politics.parties.len();
    neglect(&mut e, c, GroupKind::Workers, views);
    let first = ask(&e, c, "pressure");
    assert!(first["level"].as_f64() > first["barrier"].as_f64(), "{first}");
    assert_eq!(first["groups"][0]["group"], "workers");
    let mut wait = 0;
    while e.world.country(c).politics.parties.len() == before && wait < 48 { e.step_month(&[]); neglect(&mut e, c, GroupKind::Workers, views); wait += 1; }
    assert!((4..48).contains(&wait), "party after {wait} months");
    let q = e.world.country(c).politics.parties[before].clone();
    assert_eq!(q.origin.founder, Some(who));
    assert_eq!((q.origin.kind.as_str(), q.leader, e.world.person(who).party), ("union", Some(who), Some(before as u8)));
    assert!(q.origin.cause.is_some() && !q.name_pl.is_empty() && q.name_pl != q.name_en && q.short.len() >= 2);
    assert!(e.world.country(c).politics.parties[..before].iter().all(|x| x.short != q.short && x.color != q.color));
    for _ in 0..30 { e.step_month(&[]); neglect(&mut e, c, GroupKind::Workers, views); }
    let q = &e.world.country(c).politics.parties[before];
    assert!(q.live() && q.polls > 0.05, "support {}", q.polls);
    let card = card(&ask(&e, c, "parties"), before);
    assert_eq!(card["origin"]["kind"], "union");
    assert!(card["trend"].as_array().unwrap().len() >= 10 && !card["drivers"].as_array().unwrap().is_empty());
    sound(&e);
}

#[test]
fn content_countries_rarely_get_new_parties() {
    let mut e = engine(32);
    for c in ["DNK", "SWE", "PRT", "CAN"] {
        let c = id(c);
        for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.approval = 0.6; g.radicalism = 0.02; }
        person(&mut e, c, "Ambitious", None, vec![Role::Activist], [0.0; 4], 0.9, 0.6);
    }
    months(&mut e, 120);
    let n: usize = ["DNK", "SWE", "PRT", "CAN"].iter().map(|c| e.world.country(id(c)).politics.parties.iter().filter(|q| q.founded.is_some()).count()).sum();
    assert!(n <= 2, "{n} new parties in contented countries");
    sound(&e);
}

#[test]
fn a_split_costs_the_majority() {
    let mut e = engine(33);
    let c = id("POL");
    crew(&mut e, c);
    months(&mut e, 1);
    let p = &mut e.world.country_mut(c).politics;
    let l = p.government.coalition[0];
    let v = p.parties[l as usize].views;
    p.parties[l as usize].rift = 1.2;
    p.parties[l as usize].cohesion = 0.5;
    let seats: u32 = p.parties.iter().map(|q| q.seats).sum();
    let majority = p.seats_total / 2 + 1;
    let had = p.coalition_seats();
    let before = p.parties.len();
    let own = p.parties[l as usize].seats;
    assert!(had >= majority);
    let head = person(&mut e, c, "Rebel", Some(l), vec![Role::Mp], [v[0] - 0.4, v[1] + 0.3, v[2], v[3]], 0.95, 0.7);
    for k in 0..4 { person(&mut e, c, &format!("Follower{k}"), Some(l), vec![Role::Mp], [v[0] - 0.4, v[1] + 0.25, v[2], v[3]], 0.6, 0.4); }
    months(&mut e, 1);
    let p = &e.world.country(c).politics;
    assert_eq!(p.parties.len(), before + 1);
    let new = &p.parties[before];
    assert_eq!((new.leader, new.origin.kind.as_str(), new.origin.from.clone()), (Some(head), "split", vec![l]));
    assert!(new.seats > 0 && p.parties[l as usize].seats + new.seats <= own + 1);
    assert_eq!(p.parties.iter().map(|q| q.seats).sum::<u32>(), seats, "seats do not disappear");
    assert!(p.coalition_seats() < majority && !p.governing(before as u8), "{} z {had}", p.coalition_seats());
    assert_eq!(events(&e, c, "party_split_majority"), 1);
    assert!(e.world.people.iter().filter(|x| x.party == Some(before as u8)).count() >= 4);
    sound(&e);
}

#[test]
fn a_merger_adds_up_imperfectly() {
    let mut e = engine(34);
    let c = id("POL");
    crew(&mut e, c);
    months(&mut e, 1);
    play(&mut e, c);
    let p = &mut e.world.country_mut(c).politics;
    let l = p.government.coalition[0] as usize;
    let b = p.government.coalition[1] as usize;
    let v = p.parties[l].views;
    p.parties[b].views = v.map(|x| x + 0.02);
    p.parties[b].fading = 20;
    p.parties[b].strain = 1.0;
    let (a, z) = (p.parties[l].polls, p.parties[b].polls);
    let seats = p.parties[l].seats + p.parties[b].seats;
    let o = act(&mut e, c, "politics.merge", json!({"party": EntityRef::Party(c, b as u8), "form": "merger"}));
    assert_eq!(o.key, "result.politics.party_merged");
    let p = &e.world.country(c).politics;
    let sum = p.parties[l].polls;
    assert!(sum > a && sum < a + z, "{sum} against {a} and {z}");
    assert_eq!((p.parties[l].seats, p.parties[b].seats, p.parties[b].heir), (seats, 0, Some(l as u8)));
    assert!(p.parties[b].dissolved.is_some() && !p.governing(b as u8));
    assert!(!e.world.people.iter().any(|x| x.country == c && x.party == Some(b as u8)));
    months(&mut e, 6);
    sound(&e);
}

#[test]
fn refusal_and_ban_have_a_price() {
    let mut e = engine(35);
    let c = id("RUS");
    crew(&mut e, c);
    months(&mut e, 1);
    play(&mut e, c);
    let p = &e.world.country(c).politics;
    let i = (0..p.parties.len()).filter(|i| !p.governing(*i as u8)).max_by(|a, b| p.parties[*a].polls.total_cmp(&p.parties[*b].polls)).unwrap();
    let (legit, revolt, friend) = (p.legitimacy, p.revolt, e.world.diplomacy.score(c, id("FRA")));
    act(&mut e, c, "politics.register", json!({"party": EntityRef::Party(c, i as u8), "decision": "ban"}));
    let p = &e.world.country(c).politics;
    assert!(p.parties[i].banned && p.parties[i].seats == 0 && p.parties[i].cells > 0.0);
    assert!(p.legitimacy < legit && p.revolt > revolt && e.world.diplomacy.score(c, id("FRA")) < friend);
    assert_eq!(events(&e, c, "party_banned"), 1);
    assert_eq!(ask(&e, c, "pressure")["underground"].as_array().unwrap().len(), 1);
    months(&mut e, 3);
    assert_eq!(e.world.country(c).politics.parties[i].polls, 0.0);
    act(&mut e, c, "politics.legalize", json!({"party": EntityRef::Party(c, i as u8)}));
    months(&mut e, 8);
    assert!(e.world.country(c).politics.parties[i].polls > 0.0);
    sound(&e);
    let c = id("POL");
    play(&mut e, c);
    assert!(e.preview(&Command::new(c, Source::Player, "politics.register", json!({"party": EntityRef::Party(c, 1), "decision": "ban"}))).is_err(), "in a democracy a ban requires a law");
}

fn hidden(seed: u64, out: bool) -> (f64, f64) {
    let mut e = engine(seed);
    let c = id("POL");
    crew(&mut e, c);
    let who = person(&mut e, c, "Figurant", None, vec![Role::Activist], [0.1, 0.0, 0.0, 0.0], 0.9, 0.5);
    months(&mut e, 1);
    play(&mut e, c);
    let p = &e.world.country(c).politics;
    let rival = (0..p.parties.len()).filter(|i| !p.governing(*i as u8)).max_by(|a, b| p.parties[*a].polls.total_cmp(&p.parties[*b].polls)).unwrap();
    let views = p.parties[rival].views;
    e.world.person_mut(who).opinion.insert(EntityRef::Country(c), 0.5);
    let o = act(&mut e, c, "politics.found_party", json!({"person": EntityRef::Person(who), "kind": "protest", "name": "Test Upsurge", "against": EntityRef::Party(c, rival as u8), "secret": true, "budget": 0.0002}));
    assert_eq!(o.key, "result.politics.front_founded");
    let op = o.data["op"].as_u64().unwrap() as usize;
    assert!(e.world.ops[op].insiders.len() == 2 && e.world.ops[op].kind == "front_party" && e.world.causes[o.cause.unwrap().i()].secret);
    let i = e.world.country(c).politics.parties.len() - 1;
    assert_eq!(e.world.country(c).politics.parties[i].name_pl, "Test Upsurge");
    assert!(view_distance(&e.world.country(c).politics.parties[i].views, &views) < 0.25);
    months(&mut e, 14);
    let polls = e.world.country(c).politics.parties[i].polls;
    assert!(polls > 0.005, "{polls}");
    let foreign = e.query(Viewer { country: Some(id("DEU")), omniscient: false }, "politics.parties", &json!({"country": "POL"})).unwrap();
    assert!(card(&foreign, i)["origin"]["op"].is_null() && !card(&ask(&e, c, "parties"), i)["origin"]["op"].is_null());
    let legit = e.world.country(c).politics.legitimacy;
    let date = e.world.date;
    if out { e.world.ops[op].published = Some(date); }
    months(&mut e, 1);
    let p = &e.world.country(c).politics;
    assert!(!out || p.parties[i].taint > 0.5 && p.legitimacy < legit);
    assert_eq!(events(&e, c, "front_exposed"), usize::from(out));
    months(&mut e, 12);
    (polls, e.world.country(c).politics.parties[i].polls)
}

#[test]
fn a_secret_party_can_be_exposed() {
    let ((before, out), (_, kept)) = (hidden(36, true), hidden(36, false));
    assert!(out < before * 0.9 && out < kept * 0.8, "{before} {out} {kept}");
}

#[test]
fn the_player_can_campaign_poach_and_divide() {
    let mut e = engine(37);
    let c = id("POL");
    crew(&mut e, c);
    months(&mut e, 1);
    play(&mut e, c);
    let mut twin = engine(37);
    crew(&mut twin, c);
    months(&mut twin, 1);
    let l = e.world.country(c).politics.government.coalition[0] as usize;
    act(&mut e, c, "politics.campaign", json!({"topic": "health", "group": "retirees", "budget": 0.0004}));
    months(&mut e, 4);
    months(&mut twin, 4);
    let share = |e: &Engine| e.world.country(c).regions.iter().map(|r| r.groups[GroupKind::Retirees.i()].party_support[l] * r.groups[GroupKind::Retirees.i()].size).sum::<f64>();
    assert!(share(&e) > share(&twin) * 1.02, "{} {}", share(&e), share(&twin));
    let p = &e.world.country(c).politics;
    let rival = (0..p.parties.len()).filter(|i| !p.governing(*i as u8) && p.parties[*i].live()).max_by_key(|i| p.parties[*i].seats).unwrap();
    let views = p.parties[l].views;
    let x = person(&mut e, c, "Wavering", Some(rival as u8), vec![Role::Mp], views, 0.8, 0.4);
    e.world.person_mut(x).opinion.insert(EntityRef::Country(c), 0.4);
    let (a, b) = { let p = &e.world.country(c).politics; (p.parties[l].seats, p.parties[rival].seats) };
    let o = act(&mut e, c, "politics.poach", json!({"person": EntityRef::Person(x), "offer": "office"}));
    assert_eq!(o.key, "result.politics.poached");
    let p = &e.world.country(c).politics;
    assert_eq!((p.parties[l].seats, p.parties[rival].seats, e.world.person(x).party), (a + 1, b - 1, Some(l as u8)));
    let v = p.parties[rival].views;
    person(&mut e, c, "Troublemaker", Some(rival as u8), vec![Role::Mp], [v[0] + 0.4, v[1] - 0.2, v[2], v[3]], 0.95, 0.7);
    e.world.country_mut(c).politics.parties[rival].rift = 0.7;
    let o = act(&mut e, c, "politics.provoke_split", json!({"party": EntityRef::Party(c, rival as u8), "budget": 0.0005}));
    assert_eq!(o.key, "result.politics.split_done");
    let p = &e.world.country(c).politics;
    assert!(p.parties.last().unwrap().origin.from == vec![rival as u8] && p.parties.last().unwrap().seats > 0);
    act(&mut e, c, "politics.programme", json!({"axis": "econ", "direction": 1.0}));
    act(&mut e, c, "politics.rename_party", json!({"name": "New Test Label"}));
    assert_eq!(e.world.country(c).politics.parties[l].former.len(), 1);
    months(&mut e, 2);
    sound(&e);
}

#[test]
fn the_threshold_is_a_law_and_lists_pool_votes() {
    let mut e = engine(38);
    let c = id("NLD");
    crew(&mut e, c);
    e.world.country_mut(c).policies[data().policy("election_threshold").i()] = 0.12;
    months(&mut e, 1);
    assert_eq!(e.world.country(c).politics.chamber.threshold, 0.12);
    let date = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    p.next_election = Some(date.plus(1));
    let small: Vec<usize> = (0..p.parties.len()).filter(|i| p.parties[*i].live() && p.parties[*i].polls < 0.115 && p.parties[*i].polls > 0.06).take(2).collect();
    assert_eq!(small.len(), 2);
    let alone = (0..p.parties.len()).find(|i| p.parties[*i].polls < 0.1 && !small.contains(i)).unwrap();
    for i in 0..p.parties.len() { p.parties[i].list = None; }
    for i in &small { p.parties[*i].list = Some(small[0] as u8); p.parties[*i].fading = 0; }
    p.parties[alone].list = None;
    months(&mut e, 2);
    let p = &e.world.country(c).politics;
    let last = p.elections.last().unwrap();
    assert!(small.iter().all(|i| last.seats[*i] > 0), "{:?} {:?}", last.seats, last.votes);
    assert_eq!(last.seats[alone], 0);
    assert_eq!(last.seats.iter().sum::<u32>(), p.seats_total);
}

#[test]
fn twenty_years_stay_sound_and_repeatable() {
    let c = id("POL");
    let run = |n: i32| { let mut e = engine(39); e.paranoid = false; for iso in ["POL", "ITA", "ARG", "TUN"] { crew(&mut e, id(iso)); neglect(&mut e, id(iso), GroupKind::Workers, [-0.6, 0.6, -0.4, 0.5]); let v = [-0.5, 0.5, -0.3, 0.4]; person(&mut e, id(iso), "Tribune", None, vec![Role::Activist], v, 0.9, 0.5); } for k in 0..n { e.step_month(&[]); if k % 24 == 0 { sound(&e); } } e };
    let a = run(240);
    sound(&a);
    assert!(a.world.country(c).politics.parties.iter().any(|q| q.founded.is_some()));
    let (x, y) = (run(60), run(60));
    assert_eq!(x.fingerprint(), y.fingerprint());
    for e in a.world.events.iter().filter(|x| x.key.starts_with("politics.part")) { let t = a.world.render(&data(), "pl", &format!("event.{}.body", e.key), &e.args); assert!(!t.contains(['{', '#']), "{t}"); }
}

#[test]
fn party_names_never_run_out() {
    let c = id("POL");
    let mut e = engine(3);
    let d = data();
    let mut rng = Rng::derive(3, 0, "test.brand", 0);
    for n in 0..600 {
        let kind = ["civic", "protest", "issue", "regional", "spoiler"][n % 5];
        let wing = ["left", "centre", "right"][n % 3];
        let b = ni_politics::brand::create(&d, e.world.country(c), kind, None, None, wing, &mut rng);
        assert!(!b.pl.is_empty() && !b.en.is_empty() && !b.short.is_empty());
        let p = &mut e.world.country_mut(c).politics;
        assert!(!p.parties.iter().any(|q| q.name_pl == b.pl), "repeated name {}", b.pl);
        let mut q = p.parties[0].clone();
        q.name_pl = b.pl;
        q.name_en = b.en;
        p.parties.push(q);
    }
}
