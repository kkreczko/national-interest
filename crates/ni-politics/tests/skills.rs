use ni_core::prelude::*;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine() -> Engine { Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), 5, "en") }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn person(e: &mut Engine, c: CountryId, role: Role, f: impl FnOnce(&mut Person)) -> PersonId {
    let id = PersonId(e.world.people.len() as u32);
    let mut p = Person { id, country: c, first: "Anna".into(), last: format!("Test{}", id.0), female: true, born: 1978, face: id.0 * 7, roles: vec![role], office: None, party: None, employer: None, region: None, status: LifeStatus::Active, views: [0.0; 4],
        traits: Traits { ambition: 0.5, courage: 0.5, greed: 0.5, integrity: 0.5, loyalty: 0.5, cunning: 0.5, empathy: 0.5, aggression: 0.3, competence: 0.6 }, opinion: Default::default(), memories: vec![], secrets: vec![], family: vec![], influence: 0.4, wealth: 1.0, stress: 0.0, fear: 0.0, health: 1.0, goal: String::new(), last_act: None, vitals: Default::default(), fortune: Default::default(), backbench: false, served: false, skills: None };
    f(&mut p);
    e.world.people.push(p);
    id
}
fn serve(e: &mut Engine, p: PersonId, o: Option<Office>, months: i32) {
    for _ in 0..months { let now = e.world.date; e.world.date = now.plus(1); let x = e.world.person_mut(p); x.office = o; x.learn(now); }
}

#[test]
fn a_post_teaches_its_own_field_and_leaving_it_lets_the_skill_fade() {
    let mut e = engine();
    let c = id("POL");
    let p = person(&mut e, c, Role::Politician, |x| x.settle_skills(Date::new(2025, 1)));
    let school = e.world.person(p).skill(Skill::Economy);
    let before = e.world.person(p).ability(Office::Finance);
    serve(&mut e, p, Some(Office::Finance), 60);
    let (peak, money, war) = { let x = e.world.person(p); (x.ability(Office::Finance), x.skill(Skill::Economy), x.skill(Skill::Command)) };
    assert!(peak > before + 0.1 && (money - school) / (1.0 - school) > 0.12, "{before} {peak} {school} {money}");
    assert!(war < money, "five years at the treasury do not make a general: {war} {money}");
    serve(&mut e, p, None, 72);
    let x = e.world.person(p);
    assert!(x.ability(Office::Finance) < peak - 0.05, "{} {peak}", x.ability(Office::Finance));
    assert!(x.months_in_post(Office::Finance) > 5.0, "the past still counts for something");
}

#[test]
fn a_doctor_knows_health_and_not_the_treasury() {
    let mut e = engine();
    let c = id("DEU");
    let mean = |e: &Engine, l: &[PersonId], o: Office| l.iter().map(|p| e.world.person(*p).fitness(o)).sum::<f64>() / l.len() as f64;
    let mut list = |r: Role| (0..60).map(|_| person(&mut e, c, r, |x| x.settle_skills(Date::new(2025, 1)))).collect::<Vec<_>>();
    let (banks, labs, army) = (list(Role::Banker), list(Role::Scientist), list(Role::Officer));
    let doctors: Vec<PersonId> = labs.iter().copied().filter(|p| e.world.person(*p).skills.as_ref().is_some_and(|k| k.subject() == "health")).collect();
    assert!(doctors.len() > 4, "{}", doctors.len());
    assert!(mean(&e, &banks, Office::Finance) > mean(&e, &labs, Office::Finance) + 0.05);
    assert!(mean(&e, &doctors, Office::Health) > mean(&e, &banks, Office::Health) + 0.05);
    assert!(mean(&e, &army, Office::ArmyChief) > mean(&e, &banks, Office::ArmyChief) + 0.2);
}

#[test]
fn strangers_are_judged_with_an_error_that_shrinks_in_office() {
    let mut e = engine();
    let c = id("FRA");
    let v = Viewer { country: Some(c), omniscient: false };
    let list: Vec<PersonId> = (0..80).map(|_| person(&mut e, c, Role::Politician, |x| x.settle_skills(Date::new(2025, 1)))).collect();
    let miss = |e: &Engine| list.iter().map(|p| (e.world.shown_ability(v, *p, Office::Interior) - e.world.person(*p).ability(Office::Interior)).abs()).sum::<f64>() / list.len() as f64;
    let first = miss(&e);
    for p in &list { serve(&mut e, *p, Some(Office::Interior), 36); }
    let later = miss(&e);
    assert!(first > 0.05 && later < first * 0.35, "{first} {later}");
    let god = Viewer { country: Some(c), omniscient: true };
    assert_eq!(e.world.shown_ability(god, list[0], Office::Interior), e.world.person(list[0]).ability(Office::Interior));
}

#[test]
fn free_states_choose_skill_and_strongmen_choose_loyalty() {
    let mut e = engine();
    let c = id("POL");
    let boss = e.world.country(c).politics.government.leader;
    let chosen = |e: &mut Engine, regime: Regime| {
        let able = person(e, c, Role::Officer, |x| { x.set_skills(0.85); x.traits.loyalty = 0.4; x.traits.ambition = 0.8; });
        let loyal = person(e, c, Role::Officer, |x| { x.set_skills(0.35); x.traits.loyalty = 0.98; x.traits.ambition = 0.1; });
        if boss.i() < e.world.people.len() { for (p, v) in [(able, 0.0), (loyal, 0.9)] { e.world.person_mut(p).opinion.insert(EntityRef::Person(boss), v); } }
        for (p, v) in [(able, 0.1), (loyal, 0.8)] { e.world.person_mut(p).opinion.insert(EntityRef::Country(c), v); }
        e.world.country_mut(c).politics.regime = regime;
        let last = person(e, c, Role::Officer, |x| x.office = Some(Office::ArmyChief));
        e.world.country_mut(c).politics.offices.retain(|x| x.0 != Office::ArmyChief);
        e.world.country_mut(c).politics.offices.push((Office::ArmyChief, last));
        ni_politics::step_down(&mut e.world, c, Office::ArmyChief);
        let got = e.world.country(c).politics.holder(Office::ArmyChief);
        for p in [able, loyal, last] { e.world.person_mut(p).status = LifeStatus::Retired; e.world.person_mut(p).office = None; }
        assert!(got == Some(able) || got == Some(loyal), "{got:?}");
        got == Some(able)
    };
    let mut able = |regime: Regime| (0..40).filter(|_| chosen(&mut e, regime)).count();
    let (free, strong) = (able(Regime::Parliamentary), able(Regime::Autocracy));
    assert!(free > 24 && strong < 16, "the able one won {free} of 40 in a democracy and {strong} of 40 under a strongman");
}

#[test]
fn people_from_an_old_save_get_skills_that_stay() {
    let mut e = engine();
    let c = id("ITA");
    let p = person(&mut e, c, Role::Judge, |_| {});
    let mut raw = serde_json::to_value(e.world.person(p)).unwrap();
    raw.as_object_mut().unwrap().remove("skills");
    let mut old: Person = serde_json::from_value(raw).unwrap();
    assert!(old.skills.is_none());
    old.settle_skills(Date::new(2025, 1));
    let first = old.skills.clone();
    old.settle_skills(Date::new(2027, 1));
    assert_eq!(old.skills, first);
    assert!(old.skill(Skill::Law) > old.skill(Skill::Command));
}
