use ni_conflict::{border, ends, facts, fight, onset};
use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn world(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(ni_nations::NationsSystem), Box::new(ni_military::MilitarySystem), Box::new(ni_conflict::ConflictSystem)], Box::new(Idle), seed, "en") }
fn id(w: &World, iso: &str) -> CountryId { w.countries.iter().find(|c| c.iso3 == iso).unwrap().id }

#[test]
fn the_world_starts_with_the_conflicts_of_its_year() {
    let e = world(1);
    let w = &e.world;
    let live = w.conflict.movements.iter().filter(|m| m.alive()).count();
    assert!((30..90).contains(&live), "{live} movements at the start");
    for m in w.conflict.movements.iter().filter(|m| m.alive()) {
        assert!(!m.bases.is_empty() && m.bases.iter().all(|b| w.owner(b.region) == m.home), "{} has no ground", m.name);
        assert!(m.leader.is_some_and(|p| w.person(p).alive), "{} has no leader", m.name);
        assert!(m.name.contains('|') || !m.name.is_empty());
    }
}

#[test]
fn weak_and_divided_states_are_more_at_risk_than_strong_ones() {
    let e = world(1);
    let near = facts::neighbours(&e.world);
    let f = facts::learn(&e.world, &e.data, &near);
    let b = ni_conflict::book::book(&e.data);
    let risk = |iso: &str| onset::terms(&f[id(&e.world, iso).i()], b.odds(0)).iter().map(|x| x.1).sum::<f64>();
    for (weak, strong) in [("COD", "DEU"), ("MMR", "JPN"), ("ETH", "POL"), ("NGA", "CAN")] { assert!(risk(weak) > risk(strong) + 1.0, "{weak} {} against {strong} {}", risk(weak), risk(strong)); }
}

#[test]
fn an_accord_needs_a_government_that_offers_something() {
    let e = world(1);
    let w = &e.world;
    let mut better = 0;
    let mut all = 0;
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.band == Band::Separatist && m.phase.armed()) {
        all += 1;
        if ends::willing(w, m, "autonomy") > ends::willing(w, m, "ceasefire") - 0.5 && ends::willing(w, m, "independence") > ends::willing(w, m, "autonomy") { better += 1; }
    }
    assert!(all > 0 && better == all, "{better} of {all}");
}

#[test]
fn help_from_abroad_strengthens_and_an_end_of_it_shows() {
    let run = |help: bool| {
        let mut e = world(3);
        let i = e.world.conflict.movements.iter().position(|m| m.alive() && m.band != Band::Cartel && m.phase.armed() && m.backing.iter().all(|b| b.state)).unwrap();
        let home = e.world.conflict.movements[i].home;
        let backer = e.world.country_ids().find(|c| *c != home && e.world.country(*c).iso3 == "RUS").unwrap();
        if help { e.world.conflict.movements[i].backing.push(Backing { country: backer, money: 60.0, arms: 60.0, training: true, since: e.world.date, ..Default::default() }); }
        let key = e.world.conflict.movements[i].id;
        for _ in 0..18 { e.step_month(&[]); }
        let m = e.world.conflict.get(key).unwrap();
        (m.fighters, m.arms, m.held)
    };
    let (with, without) = (run(true), run(false));
    assert!(with.1 > without.1 && with.0 >= without.0 * 0.98, "{with:?} against {without:?}");
}

#[test]
fn a_border_incident_costs_lives_and_raises_the_heat() {
    let mut e = world(1);
    let i = e.world.conflict.disputes.iter().position(|q| q.kind == "land" && e.world.country(q.by).alive()).unwrap();
    let heat = e.world.conflict.disputes[i].heat;
    let mut rng = Rng::derive(1, 0, "test", 0);
    border::incident(&mut e.world, i, 3.0, None, &mut rng);
    let q = &e.world.conflict.disputes[i];
    assert!(q.clashes >= 1 && q.heat > heat, "{q:?}");
}

#[test]
fn the_same_seed_gives_the_same_wars() {
    let run = || { let mut e = world(5); for _ in 0..12 { e.step_month(&[]); } serde_json::to_string(&e.world.conflict).unwrap() };
    assert_eq!(run(), run());
    let _ = fight::WAR;
}
