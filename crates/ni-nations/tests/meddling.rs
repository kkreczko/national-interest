use ni_core::prelude::*;
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine() -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 5, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
    let n = e.world.countries.len();
    e.world.info.lands.resize_with(n, InfoLand::default);
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }

#[test]
fn an_exposed_campaign_damages_relations_and_calls_for_an_answer() {
    let (mut calm, mut hit) = (engine(), engine());
    let (me, by) = (id("FRA"), id("TUR"));
    let cause = hit.world.cause(None, "cause.people.info_exposed", args! {}, false);
    let date = hit.world.date;
    hit.world.info.unmasked.push(Unmasked { by, against: me, date, weight: 0.8, hands: 0.8, story: 1, cause });
    let before = hit.world.diplomacy.score(me, by);
    calm.step_month(&[]);
    hit.step_month(&[]);
    let (a, b) = (calm.world.diplomacy.score(me, by), hit.world.diplomacy.score(me, by));
    println!("{before:.1}: without {a:.1}, with {b:.1}");
    assert!(b < a - 12.0, "{a} {b}");
    let keys = |e: &Engine| e.candidates(me).into_iter().map(|c| c.key).collect::<Vec<_>>();
    assert!(keys(&hit).contains(&"option.expel_meddler".to_string()));
    assert!(!keys(&calm).contains(&"option.expel_meddler".to_string()));
    for k in ["option.expel_meddler", "option.sanction_meddler", "why.war_support"] { assert!(data().has_text(k), "{k}"); }
}

#[test]
fn a_story_about_a_country_cools_relations_slowly() {
    let (mut calm, mut loud) = (engine(), engine());
    let (me, them) = (id("DEU"), id("ITA"));
    for _ in 0..18 {
        loud.world.info.lands[me.i()].sway.toward.insert(them, -0.25);
        calm.step_month(&[]);
        loud.step_month(&[]);
    }
    let gap = calm.world.diplomacy.score(me, them) - loud.world.diplomacy.score(me, them);
    assert!(gap > 0.8 && gap < 10.0, "{gap}");
}

#[test]
fn a_tired_nation_wants_peace_sooner() {
    let mut e = engine();
    let me = id("UKR");
    e.world.country_mut(me).policies[data().policy("election_fairness").i()] = 1.0;
    let sum = |e: &Engine| peace_value(&e.world, &data(), 0, me, "status_quo", 0.0).iter().map(|x| x.1).sum::<f64>();
    let before = sum(&e);
    e.world.info.lands[me.i()].sway.whole[Feel::WarSupport as usize] = -0.2;
    assert!(sum(&e) > before + 0.1);
}

#[test]
fn a_people_defends_its_land_longer_than_it_sends_its_men_abroad() {
    let mut e = engine();
    let d = data();
    let sides = [e.world.wars[0].attackers[0], e.world.wars[0].defenders[0]];
    let mut wills = |share: f64, score: f64| {
        let people = sides.map(|c| e.world.country(c).population() * 1000.0);
        for c in sides { e.world.country_mut(c).forces.toll.clear(); }
        let x = &mut e.world.wars[0];
        (x.losses, x.civilian, x.score) = (people.map(|n| n * share), 0.0, score);
        let will = sides.map(|c| will(&e.world, home_rules(&d), 0, c));
        let peace = sides.map(|c| peace_value(&e.world, &d, 0, c, "status_quo", 0.0).iter().find(|p| p.0 == "why.war_support").unwrap().1);
        (will, peace)
    };
    let (fresh, bled, ahead) = (wills(0.0001, 0.0), wills(0.01, 0.0), wills(0.01, 50.0));
    println!("few lost {fresh:.2?}, many lost {bled:.2?}, the attacker ahead {ahead:.2?}");
    assert!([&fresh, &bled].iter().all(|x| x.0[1] > x.0[0] + 0.3));
    assert!((0..2).all(|s| bled.0[s] < fresh.0[s] - 0.2) && bled.1[1] > fresh.1[1] && bled.1[0] == 0.0 && fresh.1[0] == 0.0);
    assert!(ahead.0[0] > bled.0[0] && ahead.0[1] < bled.0[1]);
}

#[test]
fn a_peace_is_worth_the_aims_it_meets_and_a_ruler_answers_for_those_it_leaves() {
    let mut e = engine();
    let d = data();
    let (a, foe) = (e.world.wars[0].attackers[0], e.world.wars[0].defenders[0]);
    e.world.country_mut(a).politics.pillar_power = [0.7, 0.9, 0.5, 0.5];
    e.world.country_mut(a).politics.regime = Regime::Autocracy;
    let part = |e: &Engine, terms: &str, key: &str| peace_value(&e.world, &d, 0, a, terms, 0.0).iter().filter(|p| p.0 == key).map(|p| p.1).sum::<f64>();
    let short = ni_nations::war::met(&e.world, 0, "status_quo").unwrap();
    assert!(short > 0.5 && short < 1.0, "{short}");
    let was = ["why.terms", "why.ruler_stake"].map(|k| part(&e, "status_quo", k));
    assert!(was[0] < 0.0 && was[1] < 0.0 && part(&e, "white", "why.terms") < was[0] && part(&e, "white", "why.ruler_stake") < was[1]);
    e.world.country_mut(a).politics.regime = Regime::Presidential;
    e.world.country_mut(a).policies[d.policy("election_fairness").i()] = 1.0;
    assert!(part(&e, "status_quo", "why.ruler_stake") == 0.0 && part(&e, "status_quo", "why.war_support") > 0.0);
    e.world.country_mut(a).politics.regime = Regime::Autocracy;
    e.world.wars[0].targets = e.world.country(foe).regions.iter().filter(|r| r.occupied_by == Some(a)).map(|r| r.id).collect();
    println!("{:.0}% of the aims met: {was:.3?}; all of them: {:.3} {:.3}", 100.0 * short, part(&e, "status_quo", "why.terms"), part(&e, "status_quo", "why.ruler_stake"));
    assert!(part(&e, "status_quo", "why.terms").abs() < 1e-9 && part(&e, "status_quo", "why.ruler_stake").abs() < 1e-9);
    assert!(part(&e, "white", "why.terms") < -0.5);
}

#[test]
fn a_war_without_a_result_wears_out_both_sides() {
    let mut e = engine();
    let x = &e.world.wars[0];
    let sides = [x.attackers[0], x.defenders[0]];
    let sum = |e: &Engine, c| peace_value(&e.world, &data(), 0, c, "status_quo", 0.0).iter().map(|x| x.1).sum::<f64>();
    e.world.wars[0].score = 0.0;
    let before = sides.map(|c| sum(&e, c));
    let since = e.world.wars[0].since;
    e.world.wars[0].since = Date(since.0 - 60);
    let after = sides.map(|c| sum(&e, c));
    assert!((0..2).all(|i| after[i] > before[i] + 0.4), "{before:?} {after:?}");
}

#[test]
fn a_peace_that_returns_the_capital_does_not_count_it_as_lost() {
    let mut e = engine();
    let x = &e.world.wars[0];
    let (a, d) = (x.attackers[0], x.defenders[0]);
    let sum = |e: &Engine, t: &str| peace_value(&e.world, &data(), 0, d, t, 0.0).iter().map(|x| x.1).sum::<f64>();
    let before = sum(&e, "status_quo");
    let c = e.world.country_mut(d);
    let seat = c.capital;
    c.regions.iter_mut().find(|r| r.id == seat).unwrap().occupied_by = Some(a);
    assert!((sum(&e, "status_quo") - before).abs() < 1e-9);
}

fn unmask(e: &mut Engine, by: CountryId, against: CountryId, weight: f64) {
    let cause = e.world.cause(None, "cause.people.info_exposed", args! {}, false);
    let date = e.world.date;
    e.world.info.unmasked.push(Unmasked { by, against, date, weight, hands: weight, story: 0, cause });
}
fn answers(e: &Engine, me: CountryId, by: CountryId) -> [bool; 2] {
    let who = json!(EntityRef::Country(by));
    ["option.expel_meddler", "option.sanction_meddler"].map(|k| e.candidates(me).iter().any(|c| c.key == k && c.args.get("country") == Some(&who)))
}

#[test]
fn small_wrongs_add_up_and_only_grave_ones_move_an_ally() {
    let (me, ally, by) = (id("FRA"), id("DEU"), id("BRA"));
    let run = |weights: &[f64]| { let mut e = engine(); for x in weights { unmask(&mut e, by, me, *x); } e.world.diplomacy.add_score(me, by, -30.0); (answers(&e, me, by), answers(&e, ally, by), designs::grievance(&e.world, &data(), me, by)) };
    let (none, one, two, grave) = (run(&[]), run(&[0.45]), run(&[0.45, 0.45]), run(&[1.0]));
    println!("grievance: none {:.2}, one {:.2}, two {:.2}, grave {:.2}", none.2, one.2, two.2, grave.2);
    assert_eq!([none.0, one.0, two.0, grave.0], [[false, false], [true, false], [true, true], [true, true]]);
    assert_eq!([two.1, grave.1], [[false, false], [true, false]]);
}

#[test]
fn an_ally_of_the_victim_cools_towards_the_one_who_struck() {
    let (ally, by) = (id("DEU"), id("TUR"));
    let far = id("BRA");
    let mut e = engine();
    unmask(&mut e, by, id("FRA"), 1.0);
    let mut calm = engine();
    let gap = |a: &Engine, b: &Engine, c: CountryId| a.world.diplomacy.score(c, by) - b.world.diplomacy.score(c, by);
    calm.step_month(&[]);
    e.step_month(&[]);
    println!("ally {:.1}, stranger {:.1}", gap(&calm, &e, ally), gap(&calm, &e, far));
    assert!(gap(&calm, &e, ally) > 5.0 && gap(&calm, &e, far).abs() < 1.0);
}

#[test]
fn a_state_strikes_where_it_gains_and_has_the_means() {
    let e = engine();
    let w = &e.world;
    let d = data();
    let worth = |a: &str, x: &str| w.diplomacy.design(id(a), id(x))[0] * ni_people::ops::means(w, &d, id(a));
    let best = |a: &str| w.country_ids().filter(|x| *x != id(a) && w.country(*x).full()).max_by(|x, y| worth(a, &w.country(*x).iso3).total_cmp(&worth(a, &w.country(*y).iso3))).map(|x| w.country(x).iso3.clone()).unwrap();
    for a in ["RUS", "CHN", "USA", "IRN", "ISR", "PAK", "NOR", "FIN", "POL", "TUR"] { let x = best(a); println!("{a}: {x} {:.2}", worth(a, &x)); }
    assert!(worth("RUS", "UKR") > 3.0 * worth("NOR", "RUS"));
    assert!(worth("USA", "RUS") > 3.0 * worth("FIN", "RUS"));
    assert!(worth("RUS", "UKR") > worth("RUS", "BRA") && worth("PAK", "IND") > worth("PAK", "BRA"));
}

#[test]
fn an_author_counts_the_answers_its_victim_is_known_to_give() {
    let mut e = engine();
    let (me, victim) = (id("TUR"), id("DEU"));
    let other = id("GRC");
    let date = e.world.date;
    for _ in 0..4 {
        let cause = e.world.cause(None, "cause.people.info_exposed", args! {}, false);
        e.world.info.unmasked.push(Unmasked { by: other, against: victim, date, weight: 0.4, hands: 0.0, story: 1, cause });
    }
    let d = data();
    let dread = |e: &mut Engine| { answers::foresee(&mut e.world, &d); e.world.diplomacy.dread(me, victim) };
    designs::settle(&mut e.world, &d);
    let quiet = dread(&mut e);
    answers::retort(&mut e.world, &d, victim, other, RetortKind::Listed);
    answers::retort(&mut e.world, &d, victim, other, RetortKind::Silent);
    assert_eq!(answers::record(&e.world, &d, victim), (4, [4, 0, 4, 0]));
    let known = dread(&mut e);
    assert!(known > quiet && quiet >= 0.0, "{quiet} {known}");
    e.world.diplomacy.silences.push((victim, me, date));
    assert!(dread(&mut e) < known);
}

#[test]
fn an_answer_without_an_exposed_operation_is_no_record() {
    let mut e = engine();
    answers::retort(&mut e.world, &data(), id("DEU"), id("GRC"), RetortKind::Listed);
    assert!(e.world.diplomacy.retorts.is_empty());
}
