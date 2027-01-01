mod common;
use common::*;
use ni_core::prelude::*;
use ni_people::*;
use ni_tech::TechSystem;

fn lab(seed: u64) -> Engine {
    let mut list = systems();
    list.push(Box::new(TechSystem));
    Engine::new(data(), list, Box::new(Idle), seed, "en")
}
fn order(field: &str) -> Value { json!({"country": "DEU", "field": field}) }
fn placed(seed: u64, counter: f64) -> Engine {
    let mut e = lab(seed);
    let (thief, victim) = (id("POL"), id("DEU"));
    rich(&mut e, thief);
    let budget = e.data.policy("spend_intelligence").i();
    e.world.country_mut(thief).policies[budget] = 0.01;
    let hold = |e: &mut Engine| {
        e.world.country_mut(thief).services.foreign = 1.0;
        for c in &mut e.world.countries { if c.id != thief { c.services.foreign = 0.0; c.services.counter = 0.0; } }
        e.world.country_mut(victim).services.counter = counter;
    };
    for field in ["machinery", "materials", "electronics", "energy", "biotech", "computing", "transport", "sensors"] { if e.execute(cmd(thief, "people.steal_tech", order(field))).is_err() { continue; } }
    for _ in 0..4 { hold(&mut e); e.step_month(&[]); }
    e
}

#[test]
fn a_state_orders_the_theft_of_technology() {
    let e = placed(3, 0.0);
    let (thief, victim) = (id("POL"), id("DEU"));
    let list = &e.world.country(thief).tech.spying;
    println!("networks in place: {}, gained {:?}", list.len(), list.iter().map(|x| format!("{} {:.2}", x.field, x.gained)).collect::<Vec<_>>());
    assert!(!list.is_empty() && list.iter().all(|x| x.from == victim && x.op.is_some()));
    let mut next = e.world.clone();
    let ctx = Ctx { data: &data(), seed: 3, tick: next.date.0 as u64 * 4, systems: &[] };
    ni_tech::drive::advance(&mut next, &ctx);
    assert!(next.country(thief).tech.spying.iter().map(|x| x.gained).sum::<f64>() > list.iter().map(|x| x.gained).sum::<f64>());
}

#[test]
fn a_network_found_out_stops_and_costs_relations() {
    let mut e = placed(3, 0.0);
    let (thief, victim) = (id("POL"), id("DEU"));
    let d = data();
    let net = e.world.country(thief).tech.spying.iter().find(|x| x.op.is_some_and(|o| !e.world.ops[o.0 as usize].detected_by.contains(&victim))).unwrap().clone();
    let op = net.op.unwrap().0 as usize;
    let before = e.world.diplomacy.score(thief, victim);
    let ctx = Ctx { data: &d, seed: 3, tick: e.world.date.0 as u64 * 4, systems: &[] };
    ops::uncover(&mut e.world, &ctx, op, victim);
    let lost = before - e.world.diplomacy.score(thief, victim);
    let rule = &ni_tech::stat(&d).r.theft;
    assert!((lost - rule.anger * ops::kind("steal_tech", rules::rules(&d)).unwrap().wrong).abs() < 1e-9, "{lost}");
    assert!(e.world.country(victim).services.findings.iter().any(|f| f.key == "finding.people.foreign_op"));
    ops::uncover(&mut e.world, &ctx, op, victim);
    assert!((before - e.world.diplomacy.score(thief, victim) - lost).abs() < 1e-9, "one theft is resented once");
    ni_tech::drive::advance(&mut e.world, &ctx);
    assert!(!e.world.country(thief).tech.spying.iter().any(|x| x.op == net.op));
}

#[test]
fn a_state_without_a_lead_has_nothing_to_steal() {
    let mut e = lab(1);
    rich(&mut e, id("DEU"));
    let field = TECH_FIELDS.into_iter().find(|f| ni_tech::theft::lead(&e.world, id("DEU"), id("POL"), f) < 0.0).unwrap();
    assert!(e.execute(cmd(id("DEU"), "people.steal_tech", json!({"country": "POL", "field": field}))).is_err());
    assert!(e.execute(cmd(id("DEU"), "people.steal_tech", json!({"country": "DEU", "field": field}))).is_err());
    assert!(e.execute(cmd(id("DEU"), "people.steal_tech", json!({"country": "USA", "field": "poetry"}))).is_err());
}

#[test]
fn good_counter_intelligence_finds_more_networks() {
    let found = |counter: f64| (1..=6).map(|seed| {
        let mut e = placed(seed, 0.0);
        let (thief, victim) = (id("POL"), id("DEU"));
        for _ in 0..30 {
            e.world.country_mut(victim).services.counter = counter;
            e.world.country_mut(thief).services.foreign = 0.5;
            e.step_month(&[]);
        }
        e.world.ops.iter().filter(|o| o.kind == "steal_tech" && o.status == OpStatus::Succeeded && o.detected_by.contains(&victim)).count()
    }).sum::<usize>();
    let (weak, strong) = (found(0.0), found(1.0));
    println!("networks found in thirty months on six seeds: {weak} by a blind service, {strong} by a good one");
    assert!(strong > weak);
}

#[test]
fn a_state_steals_from_those_who_will_not_sell() {
    let d = data();
    let mut w = lab(1).world;
    let mut seen = 0;
    for c in w.country_ids().collect::<Vec<_>>() {
        let Some(x) = ni_tech::theft_wish(&w, &d, c, |_| (1.0, 0.0)) else { continue };
        let f = TECH_FIELDS.iter().position(|k| *k == x.field).unwrap();
        assert!(ni_tech::theft::lead(&w, c, x.from, x.field) > 0.0);
        let there = w.country(x.from).tech.year(x.field);
        for o in w.country_ids().filter(|o| *o != c && ni_tech::agrees_license(&w, ni_tech::stat(&d), *o, c, f)) {
            assert!(o != x.from && w.country(o).tech.year(x.field) < there, "{} steals {} from {}, though {} would sell as good", w.country(c).iso3, x.field, w.country(x.from).iso3, w.country(o).iso3);
        }
        seen += 1;
    }
    println!("{seen} states have something to steal");
    let (me, first) = (id("POL"), ni_tech::theft_wish(&w, &d, id("POL"), |_| (1.0, 0.0)).unwrap());
    for o in w.country_ids().filter(|o| *o != me).collect::<Vec<_>>() { let s = w.diplomacy.score(o, me); w.diplomacy.add_score(o, me, 100.0 - s); w.country_mut(o).tech.controls.clear(); }
    assert!(ni_tech::theft_wish(&w, &d, me, |_| (1.0, 0.0)).is_none_or(|x| x.from != first.from || x.field != first.field), "what can be bought is not stolen");
}

#[test]
fn a_weak_service_may_try_and_does_worse() {
    let d = data();
    let mut e = lab(1);
    let c = id("IRN");
    let chance = |e: &mut Engine, level: f64| {
        e.world.country_mut(c).services.foreign = level;
        let o = e.candidates(c).into_iter().find(|o| o.action == "people.steal_tech").expect("a weak service may still try");
        assert!(ni_tech::theft_wish(&e.world, &d, c, |_| (1.0, 0.0)).is_some());
        e.preview(&Command::new(c, Source::Algorithm, &o.action, o.params)).unwrap().success.unwrap()
    };
    let (weak, strong) = (chance(&mut e, 0.1), chance(&mut e, 0.8));
    println!("chance of a theft with a weak service {weak:.2}, with a strong one {strong:.2}");
    assert!(weak < strong);
}

#[test]
fn a_rival_is_robbed_before_a_partner() {
    let d = data();
    let mut e = lab(1);
    let me = id("IRN");
    let wish = |e: &Engine| e.candidates(me).into_iter().find(|o| o.action == "people.steal_tech").map(|o| (o.args["country"].clone(), o.value.values().sum::<f64>()));
    let n = e.world.diplomacy.n;
    e.world.diplomacy.designs = vec![[0.0; 3]; n * n];
    let (first, plain) = wish(&e).expect("something to steal");
    let victim = e.world.country_ids().find(|x| json!(EntityRef::Country(*x)) == first).unwrap();
    e.world.diplomacy.designs[me.i() * n + victim.i()] = [1.0, 0.0, 0.0];
    let (still, more) = wish(&e).unwrap();
    assert!(still == first && more > plain);
    e.world.diplomacy.designs[me.i() * n + victim.i()] = [0.0, 3.0, 0.0];
    assert!(wish(&e).is_none_or(|x| x.0 != first), "a partner whose trust is worth more than the knowledge is left alone");
    assert!(ni_tech::theft_wish(&e.world, &d, me, |_| (1.0, 0.0)).is_some());
}
