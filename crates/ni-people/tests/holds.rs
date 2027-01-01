mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

fn led(e: &mut Engine, c: CountryId) { e.world.country_mut(c).controller = Controller::Player { player: 0 }; }
fn stand(e: &mut Engine, a: CountryId, c: CountryId, kind: &str, params: Value, depth: f64) -> usize {
    rich(e, a);
    let mut p = params;
    p["country"] = json!(E::Country(c));
    let i = e.execute(cmd(a, &format!("people.{kind}"), p)).unwrap().data["op"].as_u64().unwrap() as usize;
    hold::begin(&mut e.world, &e.data, i);
    e.world.ops[i].case.hold.as_mut().unwrap().depth = depth;
    i
}
fn caught(e: &mut Engine, i: usize, by: CountryId) { let d = data(); let ctx = Ctx { data: &d, seed: 3, tick: e.world.date.0 as u64 * 4, systems: &[] }; ops::uncover(&mut e.world, &ctx, i, by); }
fn order(i: usize) -> Value { json!({"op": i}) }

#[test]
fn a_stranger_in_a_network_is_found_after_as_long_as_on_record() {
    let e = engine(1);
    let (w, d) = (&e.world, &e.data);
    let r = hold::rules(d);
    let lives: Vec<(f64, f64)> = r.pairs.iter().filter_map(|(a, c, n)| Some((d.find_country(a)?, d.find_country(c)?, *n))).filter(|(a, c, _)| w.country(*a).full() && w.country(*c).full()).map(|(a, c, n)| (n, 1.0 / hold::found(w, d, a, c, "implant", 1.0))).collect();
    let months = lives.iter().map(|x| x.0 * x.1).sum::<f64>() / lives.iter().map(|x| x.0).sum::<f64>();
    println!("{} pairs, mean life {months:.2} months, of record {:.2}, so find should be {:.4}", lives.len(), 155.34 / hold::DAYS, r.find * months * hold::DAYS / 155.34);
    assert!((months * hold::DAYS / 155.34 - 1.0).abs() < 0.02, "{months}");
}

#[test]
fn an_access_in_place_ties_no_team_reads_and_makes_an_attack_surer() {
    let mut e = engine(1);
    let (a, c) = (id("POL"), id("RUS"));
    let all = crew::free(&e.world, &e.data, a);
    let attack = json!({"country": E::Country(c), "sector": "government"});
    rich(&mut e, a);
    let bare = e.preview(&cmd(a, "people.cyberattack", attack.clone())).unwrap().success.unwrap();
    let i = stand(&mut e, a, c, "implant", json!({"sector": "government"}), 0.9);
    assert_eq!(crew::free(&e.world, &e.data, a), all);
    assert_eq!(e.execute(cmd(a, "people.implant", json!({"country": E::Country(c), "sector": "government"}))).unwrap_err(), "our people are already at work on this");
    let ready = e.preview(&cmd(a, "people.cyberattack", attack.clone())).unwrap().success.unwrap();
    assert!(ready > bare, "{ready} {bare}");
    let before = e.world.country(a).services.intel[c.i()];
    let d = data();
    let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
    hold::month(&mut e.world, &ctx, i);
    assert!(e.world.country(a).services.intel[c.i()] > before);
    e.world.ops[i].status = OpStatus::Running;
    let n = e.execute(cmd(a, "people.cyberattack", attack)).unwrap().data["op"].as_u64().unwrap() as usize;
    e.world.country_mut(a).services.cyber = ni_people::rules::rules(&data()).intel.trail[1];
    assert_eq!(hold::found(&e.world, &e.data, a, c, "implant", 1.0), 0.0);
    ops::month(&mut e.world, &ctx);
    assert!(!hold::live(&e.world.ops[n]), "with nearly all doors open the attack is ready in a month");
    assert!(!hold::live(&e.world.ops[i]), "the access is spent");
}

#[test]
fn an_attack_through_a_turned_access_fails_and_feeds_the_one_who_turned_it() {
    let mut e = engine(2);
    let (a, c) = (id("POL"), id("RUS"));
    let i = stand(&mut e, a, c, "implant", json!({"sector": "military"}), 0.9);
    led(&mut e, c);
    caught(&mut e, i, c);
    assert!(e.world.ops[i].case.asks && hold::live(&e.world.ops[i]) && e.world.ops[i].published.is_none(), "a government led by a player is asked");
    e.execute(cmd(c, "people.play_back", order(i))).unwrap();
    let d = data();
    let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
    let (ours, theirs) = (e.world.country(c).services.intel[a.i()], e.world.country(a).services.intel[c.i()]);
    hold::month(&mut e.world, &ctx, i);
    assert!(e.world.country(c).services.intel[a.i()] > ours);
    assert_eq!(e.world.country(a).services.intel[c.i()], theirs);
    e.world.ops[i].status = OpStatus::Running;
    let n = e.execute(cmd(a, "people.cyberattack", json!({"country": E::Country(c), "sector": "military"}))).unwrap().data["op"].as_u64().unwrap() as usize;
    e.world.ops[n].case.asks = false;
    ops::month(&mut e.world, &ctx);
    assert_eq!(e.world.ops[n].status, OpStatus::Failed);
    let told = e.query(me(a), "people.defence", &json!({})).unwrap();
    assert!(!told["holds"].to_string().contains("turned"), "the author is not told that it was turned");
}

#[test]
fn a_stranger_found_in_a_network_has_no_name_until_it_is_traced() {
    let mut e = engine(3);
    let (a, c) = (id("POL"), id("RUS"));
    let i = stand(&mut e, a, c, "implant", json!({"sector": "power"}), 0.5);
    e.world.ops[i].status = OpStatus::Failed;
    e.world.ops[i].case.noticed = Some(e.world.date);
    let d = data();
    let ctx = Ctx { data: &d, seed: 3, tick: 0, systems: &[] };
    hold::trace_later(&mut e.world, &ctx, i, 0.75);
    let seen = |e: &Engine| e.query(me(c), "people.defence", &json!({})).unwrap()["cases"][0].clone();
    assert!(seen(&e)["actor"].is_null() && seen(&e)["can"].as_array().unwrap().is_empty());
    e.world.date = e.world.date.plus(10);
    hold::named(&mut e.world, &ctx);
    assert!(seen(&e)["actor"].is_null());
    e.world.date = e.world.date.plus(1);
    hold::named(&mut e.world, &ctx);
    assert_eq!(seen(&e)["actor"], json!(a));
}

#[test]
fn help_to_a_crowd_lasts_until_it_is_closed_and_a_strike_fund_makes_strikes_likelier() {
    let mut e = engine(4);
    let (a, c) = (id("USA"), id("FRA"));
    let i = stand(&mut e, a, c, "rouse", json!({"what": "union"}), 1.0);
    let leader = e.world.people.iter().find(|p| p.country == c && p.active() && p.roles.contains(&Role::UnionLeader)).unwrap().id;
    let strikes = |e: &mut Engine| (0..=40).filter(|k| { let date = e.world.date; let x = e.world.person_mut(leader); x.last_act = None; x.fear = 0.0; x.memories = vec![Memory::new(date, E::Country(c), -f64::from(*k) / 40.0, "memory.editor")]; react::urges(&e.world, &e.data, leader).0.iter().any(|u| u.0 == "strike") }).count();
    hold::settle(&mut e.world, &data());
    let fund = e.world.country(c).services.pressure.fund;
    assert!(fund > 0.0 && fund < 1.0 && e.world.country(c).services.pressure.roused == 0.0, "{fund}");
    let helped = strikes(&mut e);
    led(&mut e, c);
    caught(&mut e, i, c);
    e.execute(cmd(c, "people.close", order(i))).unwrap();
    hold::settle(&mut e.world, &data());
    assert_eq!(e.world.country(c).services.pressure.fund, 0.0);
    let alone = strikes(&mut e);
    println!("of 41 moods a strike is open in {helped} with the fund and in {alone} without");
    assert!(helped > alone);
}

#[test]
fn a_government_without_a_player_turns_closes_or_publishes_by_its_means() {
    let mut e = engine(5);
    let (a, c) = (id("USA"), id("RUS"));
    let i = stand(&mut e, a, c, "rouse", json!({"what": "protest"}), 0.5);
    e.world.country_mut(c).services.counter = 1.0;
    e.world.country_mut(a).services.foreign = 0.5;
    caught(&mut e, i, c);
    assert_eq!(e.world.ops[i].case.hold.as_ref().unwrap().turned, Some(c));
    assert!(e.world.ops[i].published.is_none());
    let j = stand(&mut e, a, c, "rouse", json!({"what": "union"}), 0.5);
    e.world.country_mut(c).services.counter = 0.2;
    caught(&mut e, j, c);
    assert!(e.world.ops[j].published.is_some() && !hold::live(&e.world.ops[j]), "an enemy is named in public");
    let (b, f) = (id("POL"), id("USA"));
    e.world.diplomacy.add_score(b, f, 200.0);
    let k = stand(&mut e, b, f, "rouse", json!({"what": "protest"}), 0.5);
    e.world.country_mut(f).services.counter = 0.1;
    caught(&mut e, k, f);
    assert!(e.world.ops[k].published.is_none() && !hold::live(&e.world.ops[k]), "a friend is stopped without noise");
}

#[test]
fn a_protection_covers_only_what_is_ours_and_runs_out() {
    let mut e = engine(6);
    let (a, c) = (id("POL"), id("RUS"));
    rich(&mut e, a);
    rich(&mut e, c);
    let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.office == Some(Office::Interior)).unwrap().id;
    let kill = cmd(a, "people.kidnap", json!({"person": E::Person(p)}));
    let bare = e.preview(&kill).unwrap().success.unwrap();
    assert_eq!(e.execute(cmd(a, "people.protect", json!({"what": E::Person(p)}))).unwrap_err(), "our services protect only what is ours");
    e.execute(cmd(c, "people.protect", json!({"what": E::Person(p)}))).unwrap();
    assert!(e.preview(&kill).unwrap().success.unwrap() < bare);
    e.execute(cmd(c, "people.unprotect", json!({"what": E::Person(p)}))).unwrap();
    assert_eq!(e.preview(&kill).unwrap().success.unwrap(), bare);
    e.execute(cmd(c, "people.protect", json!({"what": E::Person(p)}))).unwrap();
    e.world.date = e.world.date.plus(hold::rules(&data()).cover_months + 1);
    hold::settle(&mut e.world, &data());
    assert_eq!(e.preview(&kill).unwrap().success.unwrap(), bare);
}

#[test]
fn expelled_people_take_their_contacts_with_them() {
    let mut e = engine(7);
    let (a, c) = (id("USA"), id("RUS"));
    let i = stand(&mut e, a, c, "rouse", json!({"what": "protest"}), 0.8);
    let before = e.world.country(a).services.intel[c.i()];
    hold::sent_home(&mut e.world, &data(), c, a, false);
    let left = 1.0 - hold::rules(&data()).home;
    assert!((f64::from(e.world.country(a).services.intel[c.i()]) - f64::from(before) * left).abs() < 1e-6);
    assert!((e.world.ops[i].case.hold.as_ref().unwrap().depth - 0.8 * left).abs() < 1e-9);
}

#[test]
fn an_attack_on_banks_stops_work_for_days_as_on_record() {
    let mut e = engine(8);
    let (c, d) = (id("FRA"), data());
    let bank = d.industry("finance_ind").i();
    hold::outage(&mut e.world, &d, c, "banks", 7.0);
    assert!((e.world.country(c).econ.x.halt[bank] - 3.5).abs() < 1e-9);
    hold::outage(&mut e.world, &d, c, "government", 7.0);
    assert!((e.world.country(c).econ.x.halt[d.industry("public_ind").i()] - 7.0 * hold::rules(&d).wired["public_ind"]).abs() < 1e-9);
    let t = &hold::rules(&d).outage;
    assert_eq!((hold::at(t, 0.1), hold::at(t, 0.582), hold::at(t, 1.0)), (0.0, 1.0, 91.0));
    assert!(hold::at(t, 0.5) > 0.0 && hold::at(t, 0.5) < 1.0);
}

fn approach(e: &mut Engine, a: CountryId, p: PersonId) -> usize { rich(e, a); e.execute(cmd(a, "people.recruit", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize }
fn run(e: &mut Engine, i: usize) { let d = data(); for _ in 0..12 { if !hold::live(&e.world.ops[i]) { break; } let ctx = Ctx { data: &d, seed: 3, tick: e.world.date.0 as u64 * 4, systems: &[] }; ops::month(&mut e.world, &ctx); e.world.date = e.world.date.plus(1); } }
fn loyal(e: &mut Engine, c: CountryId) -> PersonId {
    let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.office == Some(Office::Interior)).unwrap().id;
    let x = e.world.person_mut(p);
    (x.traits.loyalty, x.traits.integrity, x.traits.greed, x.traits.ambition) = (1.0, 1.0, 0.0, 0.0);
    p
}

#[test]
fn whoever_reported_one_offer_says_yes_to_the_next_on_our_order_and_all_of_it_is_one_file() {
    let mut e = engine(9);
    let (a, b, c) = (id("RUS"), id("IRN"), id("POL"));
    for x in [a, b, c] { led(&mut e, x); }
    for x in e.world.countries.iter_mut() { x.services.cyber = 0.0; x.services.intel.fill(0.0); }
    let p = loyal(&mut e, c);
    let i = approach(&mut e, a, p);
    run(&mut e, i);
    assert!(e.world.ops[i].status == OpStatus::Failed && e.world.ops[i].case.noticed.is_some());
    let j = approach(&mut e, b, p);
    run(&mut e, j);
    assert!(e.world.ops[j].status == OpStatus::Succeeded && e.world.ops[j].case.asks, "the desk asks what to do with him");
    assert!(!e.world.ties.of(E::Person(p)).any(|t| t.kind == TieKind::Agent), "he works for nobody");
    let theirs = e.query(me(b), "people.services", &json!({})).unwrap();
    assert_eq!(theirs["agents"].as_array().unwrap().iter().filter(|x| x.to_string().contains(&format!("person:{}", p.0))).count(), 1, "the other side counts him as its own");
    assert!(e.query(me(b), "people.defence", &json!({})).unwrap()["holds"].as_array().unwrap().is_empty());
    assert_eq!(e.preview(&cmd(b, "people.recruit", json!({"person": E::Person(p)}))).unwrap_err(), "this person already works for us");
    e.execute(cmd(c, "people.play_back", order(j))).unwrap();
    let d = data();
    let known = e.world.country(c).services.intel[b.i()];
    ops::month(&mut e.world, &Ctx { data: &d, seed: 3, tick: 0, systems: &[] });
    assert!(e.world.country(c).services.intel[b.i()] > known);
    let desk = e.query(me(c), "people.defence", &json!({})).unwrap();
    let files: Vec<&Value> = desk["cases"].as_array().unwrap().iter().filter(|x| x["target"] == json!(E::Person(p))).collect();
    assert_eq!((files.len(), files[0]["more"].as_array().unwrap().len(), files[0]["stands"].as_str()), (1, 1, Some("double")));
}

#[test]
fn an_agent_tells_his_master_of_an_offer_from_another_service() {
    let mut e = engine(9);
    let (a, b, c) = (id("RUS"), id("IRN"), id("POL"));
    for x in e.world.countries.iter_mut() { x.services.cyber = 0.0; x.services.intel.fill(0.0); }
    let p = loyal(&mut e, c);
    ni_people::make::tie_between(&mut e.world, E::Person(p), E::Country(a), TieKind::Agent, 0.8, true, vec![a]);
    let i = approach(&mut e, b, p);
    run(&mut e, i);
    assert!(e.world.ops[i].detected_by.contains(&a));
}

#[test]
fn an_attack_overheard_before_it_starts_is_known_to_the_victim_and_not_to_the_world() {
    let mut e = engine(10);
    let (a, c) = (id("RUS"), id("POL"));
    let mut heard = 0;
    for s in ["power", "banks", "government", "media", "military"] {
        for x in e.world.countries.iter_mut() { x.services.foreign = 0.0; }
        let z = &mut e.world.country_mut(c).services;
        (z.foreign, z.cyber) = (1.0, 1.0);
        z.intel[a.i()] = 1.0;
        rich(&mut e, a);
        let i = e.execute(cmd(a, "people.cyberattack", json!({"country": E::Country(c), "sector": s}))).unwrap().data["op"].as_u64().unwrap() as usize;
        e.world.country_mut(a).services.counter = 0.0;
        run(&mut e, i);
        if e.world.ops[i].status == OpStatus::Aborted { heard += 1; assert!(e.world.ops[i].detected_by.contains(&c) && e.world.ops[i].published.is_none()); }
    }
    assert!(heard > 0);
}
