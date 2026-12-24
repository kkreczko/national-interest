mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::vitals;

fn cast(e: &mut Engine, age: i32, health: f64, stress: f64) {
    let year = e.world.date.year();
    for c in e.world.country_ids().collect::<Vec<_>>() {
        for x in vitals::notables(&e.world).into_iter().filter(|x| e.world.person(*x).country == c).collect::<Vec<_>>() {
            let p = e.world.person_mut(x);
            (p.born, p.health, p.stress, p.vitals) = (year - age, health, stress, Vitals { seeded: true, ..Default::default() });
        }
    }
}
fn sick(e: &Engine, set: &[PersonId]) -> (usize, usize, f64) {
    let v: Vec<&Person> = set.iter().map(|x| e.world.person(*x)).collect();
    (v.iter().filter(|p| p.vitals.away.is_some()).count(), v.iter().filter(|p| p.status == LifeStatus::Dead).count(), v.iter().map(|p| p.vitals.ills.len()).sum::<usize>() as f64 / v.len() as f64)
}

#[test]
fn old_and_ill_leaders_drop_out_more_often() {
    let run = |age: i32, health: f64, stress: f64| {
        let mut e = engine(11);
        cast(&mut e, age, health, stress);
        let set = vitals::notables(&e.world);
        let mut away = 0;
        for _ in 0..36 { e.step_month(&[]); away += sick(&e, &set).0; }
        let (_, dead, ills) = sick(&e, &set);
        (away as f64 / set.len() as f64 / 36.0, dead as f64 / set.len() as f64, ills)
    };
    let (young, old) = (run(45, 0.95, 0.1), run(82, 0.45, 0.6));
    println!("age 45: absent {:.4}, deaths {:.3}, illnesses {:.2}; age 82: {:.4}, {:.3}, {:.2}", young.0, young.1, young.2, old.0, old.1, old.2);
    assert!(old.0 > young.0 * 4.0 && old.1 > young.1 + 0.1 && old.2 > young.2 + 0.2);
    assert!(young.1 < 0.03, "healthy people in their forties do not die in droves: {}", young.1);
    assert!(old.1 < 0.45, "old age is not a death sentence: {}", old.1);
}

#[test]
fn a_hidden_illness_leaks_and_costs_more_than_candour() {
    let mut e = engine(12);
    let c = id("USA");
    rich(&mut e, c);
    let x = vitals::chief(&e.world, c).unwrap();
    let ctx_ill = |e: &mut Engine, hush: bool| { let now = e.world.date; let p = e.world.person_mut(x); p.vitals = Vitals { ills: vec![Ill { kind: "parkinson".into(), since: now, grade: 0.6 }], seeded: true, hush, ..Default::default() }; };
    ctx_ill(&mut e, false);
    e.execute(cmd(c, "people.health_statement", json!({"open": false}))).unwrap();
    assert!(e.world.person(x).vitals.hush && e.world.person(x).secrets.iter().any(|s| s.key == "illness" && !s.public && !s.known_by.is_empty()));
    let mut out = 0;
    for m in 0..48 { if e.world.person(x).status == LifeStatus::Dead { break; } e.world.person_mut(x).vitals.away = None; e.step_month(&[]); if !e.world.person(x).vitals.hush { out = m + 1; break; } }
    assert!(out > 0 && out < 40, "a free press uncovers the illness: {out}");
    assert!(e.world.events.iter().any(|v| v.key == "people.scandal" && v.entities.contains(&E::Person(x))) || e.world.events.iter().any(|v| v.key == "people.health_rumours"));
    let mut b = engine(12);
    rich(&mut b, c);
    let now = b.world.date;
    b.world.person_mut(x).vitals = Vitals { ills: vec![Ill { kind: "parkinson".into(), since: now, grade: 0.6 }], seeded: true, ..Default::default() };
    b.execute(cmd(c, "people.health_statement", json!({"open": true}))).unwrap();
    assert!(b.world.person(x).vitals.open && !b.world.person(x).vitals.hush);
    assert!(b.execute(cmd(c, "people.health_statement", json!({"open": false}))).is_err());
}

#[test]
fn dementia_dulls_the_mind_and_leave_helps() {
    let mut e = engine(13);
    let c = id("FRA");
    rich(&mut e, c);
    let x = vitals::chief(&e.world, c).unwrap();
    let now = e.world.date;
    let p = e.world.person_mut(x);
    p.born = now.year() - 60;
    p.health = 1.0;
    p.traits.competence = 0.8;
    p.stress = 0.8;
    p.vitals = Vitals { ills: vec![Ill { kind: "dementia".into(), since: now, grade: 0.5 }], seeded: true, ..Default::default() };
    e.execute(cmd(c, "people.leader_leave", json!({"months": 2}))).unwrap();
    assert!(!e.world.person(x).fit(e.world.date));
    for _ in 0..3 { e.step_month(&[]); }
    let p = e.world.person(x);
    assert!(p.status == LifeStatus::Dead || p.traits.competence < 0.8 && p.stress < 0.7, "{} {}", p.traits.competence, p.stress);
}

#[test]
fn strong_conspirators_without_the_army_reach_for_a_gun() {
    let mut hits = 0;
    for guarded in [false, true] {
        let mut e = engine(14);
        let c = id("RUS");
        let x = vitals::chief(&e.world, c).unwrap();
        let mut men: Vec<PersonId> = e.world.people.iter().filter(|p| p.country == c && p.active() && p.id != x).map(|p| p.id).take(4).collect();
        men.sort();
        for m in &men { let p = e.world.person_mut(*m); (p.traits.courage, p.traits.cunning, p.traits.empathy, p.fear) = (0.95, 0.95, 0.05, 0.0); p.opinion.insert(E::Country(c), -0.9); p.memories.push(Memory::new(Date(0), E::Country(c), -1.0, "memory.editor")); }
        let now = e.world.date;
        let co = e.world.country_mut(c);
        co.services.counter = if guarded { 1.0 } else { 0.05 };
        co.politics.pillars = [0.8, if guarded { 0.95 } else { 0.1 }, 0.5, 0.5];
        co.politics.plot = Some(Plot { since: now, strength: if guarded { 0.3 } else { 0.95 }, exposure: 0.0, pillar: 1, members: men, foreign: None });
        e.step_month(&[]);
        let n = e.world.events.iter().filter(|v| ["people.leader_murdered", "people.leader_shot", "people.leader_attempt"].contains(&v.key.as_str()) && v.countries.contains(&c)).count();
        if guarded { assert_eq!(n, 0); } else { hits += n; }
    }
    assert_eq!(hits, 1, "an attempt comes from a plot, hatred and weak protection");
}
