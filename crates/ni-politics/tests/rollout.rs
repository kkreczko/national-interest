use ni_core::prelude::*;
use ni_people::PeopleSystem;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};
use EntityRef as E;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone() }
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem), Box::new(PeopleSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn play(e: &mut Engine, iso: &str) -> CountryId { let c = id(iso); let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; c }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.world.country_mut(c).politics.capital = 100.0; e.execute(Command::new(c, Source::Player, action, params.clone())).unwrap_or_else(|x| panic!("{action} {params}: {x}")) }
fn set(policy: &str, value: f64) -> LawOp { LawOp::SetPolicy { policy: policy.into(), value } }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn decree(e: &mut Engine, c: CountryId, title: &str, ops: Vec<LawOp>) -> CauseId {
    e.world.country_mut(c).politics.emergency = Some(e.world.date.plus(1));
    let k = e.world.country(c).politics.regime;
    e.world.country_mut(c).politics.regime = Regime::Autocracy;
    let out = act(e, c, "politics.decree", json!({"title": title, "ops": ops}));
    let p = &mut e.world.country_mut(c).politics;
    (p.regime, p.emergency) = (k, None);
    out.data["law"].as_u64().map(|x| CauseId(x as u32)).or(out.cause).unwrap()
}
fn done(e: &Engine, c: CountryId, law: CauseId) -> f64 { e.world.country(c).politics.delivery.share(law) }
fn pol(e: &Engine, c: CountryId, k: &str) -> f64 { e.world.country(c).policy(data().policy(k)) }
fn roll(e: &mut Engine, c: CountryId, law: CauseId) -> &mut Rollout { e.world.country_mut(c).politics.delivery.list.iter_mut().find(|r| r.law == law).expect("rollout in progress") }
fn reform(e: &Engine, c: CountryId) -> Vec<LawOp> { vec![set("public_health", if pol(e, c, "public_health") > 0.5 { 0.1 } else { 0.9 }), set("engineering_focus", if pol(e, c, "engineering_focus") > 0.5 { 0.05 } else { 0.95 })] }
fn minister(e: &mut Engine, c: CountryId, office: Office, skill: f64, love: f64) -> PersonId {
    let x = e.world.country(c).politics.holder(office).expect("minister");
    let date = e.world.date;
    let p = e.world.person_mut(x);
    (p.traits.loyalty, p.traits.integrity, p.fear) = (0.5 + love * 0.4, 0.5, 0.0);
    p.set_skills(skill);
    p.memories.clear();
    p.opinion.insert(E::Country(c), love);
    p.memories.push(Memory::new(date, E::Country(c), love * 2.0, "memory.made_envoy"));
    x
}

#[test]
fn a_capable_state_delivers_sooner() {
    let mut e = engine(3);
    months(&mut e, 1);
    let (a, b) = (play(&mut e, "DNK"), play(&mut e, "AFG"));
    let (x, y) = (reform(&e, a), reform(&e, b));
    let (la, lb) = (decree(&mut e, a, "Health and engineers", x), decree(&mut e, b, "Health and engineers", y));
    assert!(done(&e, a, la) < 0.6, "a hard reform does not work overnight: {}", done(&e, a, la));
    months(&mut e, 5);
    let (good, weak) = (done(&e, a, la), done(&e, b, lb));
    println!("after half a year: Denmark {good:.2}, Afghanistan {weak:.2}; capacity {:.2} and {:.2}", e.world.country(a).politics.delivery.capacity, e.world.country(b).politics.delivery.capacity);
    assert!(good > weak + 0.25, "{good} {weak}");
    months(&mut e, 30);
    assert!(done(&e, a, la) > 0.93, "a capable state finishes: {}", done(&e, a, la));
    assert!(done(&e, b, lb) < 0.85, "a weak state implements with gaps: {}", done(&e, b, lb));
}

#[test]
fn simple_changes_in_a_strong_state_work_at_once() {
    let mut e = engine(4);
    months(&mut e, 1);
    let c = play(&mut e, "DNK");
    let (old, want) = (pol(&e, c, "vat"), pol(&e, c, "vat") + 0.02);
    decree(&mut e, c, "VAT", vec![set("vat", want)]);
    let now = pol(&e, c, "vat");
    assert!((now - old) / (want - old) > 0.9, "{old} -> {now}, target {want}");
    months(&mut e, 1);
    assert!((pol(&e, c, "vat") - want).abs() < 1e-9);
    assert_eq!(e.world.country(c).enacted(&data(), data().policy("vat")), want);
}

#[test]
fn a_hostile_minister_drags_and_a_new_one_helps() {
    let run = |love: f64, skill: f64, swap: bool| {
        let mut e = engine(5);
        months(&mut e, 1);
        let c = play(&mut e, "POL");
        let ops = reform(&e, c);
        let law = decree(&mut e, c, "Hard reform", ops);
        let office = roll(&mut e, c, law).office.unwrap();
        let x = minister(&mut e, c, office, skill, love);
        let mut against = 0;
        for k in 0..5 {
            if swap && k == 2 { minister(&mut e, c, office, 0.85, 0.6); }
            e.step_month(&[]);
            against += usize::from(roll(&mut e, c, law).drags.iter().any(|d| d.key == "why.rollout.minister_against" && d.who == Some(E::Person(x))));
        }
        let left = e.world.events.iter().any(|v| (v.key.starts_with("people.resigned") || v.key == "politics.minister_left") && v.entities.contains(&E::Person(x)));
        (roll(&mut e, c, law).work, against, left, e.world.country(c).politics.holder(office) == Some(x))
    };
    let (loyal, ..) = run(0.6, 0.8, false);
    let (bad, against, left, holds) = run(-0.8, 0.8, false);
    let (saved, ..) = run(-0.8, 0.8, true);
    println!("loyal {loyal:.2}, hostile {bad:.2}, after replacement {saved:.2}; against the law for {against} months, resigned {left}, holds the post {holds}");
    assert!(bad < loyal * 0.8, "{bad} {loyal}");
    assert!(against > 0 && holds != left, "{against} {left} {holds}");
    assert!(saved > bad * 1.1);
}

#[test]
fn theft_eats_a_programme_and_an_audit_finds_it() {
    let mut e = engine(6);
    months(&mut e, 1);
    let c = play(&mut e, "AFG");
    let kind = serde_json::from_value::<LawOp>(json!({"op": "program", "name": "Roads", "kind": "roads", "target": null, "budget": 0.01, "months": 60})).or_else(|_| ni_politics::parse_op(&json!({"op": "program", "name": "Roads", "kind": "roads", "budget": 0.01, "months": 60}))).expect("program");
    let law = decree(&mut e, c, "Road programme", vec![kind]);
    months(&mut e, 14);
    let r = roll(&mut e, c, law).clone();
    let spent = e.world.country(c).measures.iter().find_map(|m| match &m.op { LawOp::Program { budget, .. } if m.cause == law => Some(*budget), _ => None }).unwrap();
    assert!(r.theft > 0.05 && r.stolen > 0.0, "theft {} {}", r.theft, r.stolen);
    assert!(spent < 0.01 * r.done * 0.97, "less reaches the programme than was spent: {spent} at delivery {}", r.done);
    let head = PersonId(e.world.people.len() as u32);
    let mut p = e.world.people.iter().find(|p| p.country == c && p.active()).unwrap().clone();
    (p.id, p.employer, p.influence, p.office, p.traits.integrity) = (head, Some(E::Agency(c, 4)), 1.0, None, 0.95);
    p.set_skills(0.9);
    e.world.people.push(p);
    let out = act(&mut e, c, "politics.inspect", json!({"law": law}));
    println!("audit: {}", out.data);
    assert!(out.data["stolen"].as_f64().unwrap() > 0.0 && out.data["share"].as_f64().unwrap() > 0.03);
    assert!(e.world.events.iter().any(|x| x.key == "politics.audit_theft"));
    let after = roll(&mut e, c, law).clone();
    assert!(after.audited.is_some());
    e.step_month(&[]);
    assert!(roll(&mut e, c, law).theft < r.theft * 0.6, "less is stolen after an audit");
}

#[test]
fn frightened_officials_report_success() {
    let mut e = engine(7);
    months(&mut e, 1);
    let c = play(&mut e, "BLR");
    let ops = reform(&e, c);
    let law = decree(&mut e, c, "Great plan", ops);
    let office = roll(&mut e, c, law).office.unwrap();
    let m = minister(&mut e, c, office, 0.3, -0.6);
    e.world.person_mut(m).fear = 0.8;
    months(&mut e, 3);
    let r = roll(&mut e, c, law).clone();
    println!("real {:.2}, reported {:.2}", r.done, r.told);
    assert!(r.told > r.done + 0.06, "{} {}", r.told, r.done);
    let ask = |e: &Engine, all: bool| e.query(Viewer { country: Some(c), omniscient: all }, "politics.rollouts", &json!({})).unwrap();
    let one = |v: &Value| v["list"].as_array().unwrap().iter().find(|x| x["law"] == json!(law)).unwrap()["done"].as_f64().unwrap();
    assert!((one(&ask(&e, false)) - r.told).abs() < 1e-9 && (one(&ask(&e, true)) - r.done).abs() < 1e-9);
    act(&mut e, c, "politics.inspect", json!({"law": law}));
    assert!((one(&ask(&e, false)) - r.done).abs() < 1e-9, "an audit shows the truth");
}

#[test]
fn tools_speed_things_up() {
    let mut e = engine(8);
    months(&mut e, 1);
    let c = play(&mut e, "ROU");
    let ops = reform(&e, c);
    let law = decree(&mut e, c, "Reform", ops);
    for (a, p) in [("expedite", json!({"law": law, "on": true})), ("rollout_money", json!({"law": law, "budget": 0.0005}))] {
        let v = e.preview(&Command::new(c, Source::Player, &format!("politics.{a}"), p.clone())).unwrap();
        assert!(v.effects["rollout_months_after"] <= v.effects["rollout_months_before"], "{a}: {:?}", v.effects);
        act(&mut e, c, &format!("politics.{a}"), p);
    }
    act(&mut e, c, "politics.digitize", json!({"budget": 0.004}));
    let before = e.world.country(c).politics.delivery.capacity;
    act(&mut e, c, "politics.replace_staff", json!({"office": "interior"}));
    assert!(e.world.country(c).politics.delivery.wound > 0.0);
    months(&mut e, 30);
    assert!(e.world.country(c).politics.delivery.capacity > before, "digitisation raises capacity despite the wounds of a purge");
}

#[test]
fn repeal_returns_to_what_was_enacted() {
    let mut e = engine(9);
    months(&mut e, 1);
    let c = play(&mut e, "POL");
    let old = pol(&e, c, "public_health");
    let law = decree(&mut e, c, "Health", vec![set("public_health", (old + 0.4).min(1.0))]);
    let first = e.world.country(c).politics.laws.iter().find(|l| l.cause == law).unwrap().previous.clone();
    assert_eq!(first, vec![set("public_health", old)]);
    decree(&mut e, c, "Health again", first);
    months(&mut e, 40);
    assert!((pol(&e, c, "public_health") - old).abs() < 1e-6);
}
