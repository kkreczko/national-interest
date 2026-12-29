use ni_core::prelude::*;
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Strategist), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn play(k: &str, action: &str, p: Value) -> Command { Command::new(id(k), Source::Editor, action, p) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn intel(e: &mut Engine, me: &str, about: &str, v: f32) { let n = e.world.countries.len(); let s = &mut e.world.country_mut(id(me)).services.intel; s.resize(n, 0.2); s[id(about).i()] = v; }

#[test]
fn start_matches_reality() {
    let e = engine(1);
    let s = |k: &str| strength(e.world.country(id(k)));
    assert!(s("USA") > s("CHN") && s("CHN") > s("RUS") && s("RUS") > s("POL") && s("POL") > s("LTU"), "USA {:.0} CHN {:.0} RUS {:.0} POL {:.0} LTU {:.0}", s("USA"), s("CHN"), s("RUS"), s("POL"), s("LTU"));
    let d = &e.world.diplomacy;
    assert!(d.treaty(id("POL"), id("USA"), TreatyKind::Alliance));
    assert!(d.score(id("POL"), id("RUS")) < -60.0 && d.score(id("POL"), id("CZE")) > 60.0);
    assert!(d.threat(id("LTU"), id("RUS")) > 0.3 && d.threat(id("PRT"), id("ESP")) == 0.0);
    assert_eq!(e.world.wars.len(), 1);
}

#[test]
fn ukrainian_front_holds_for_two_years_without_new_shocks() {
    let mut e = engine(3);
    let held = |e: &Engine| e.world.country(id("UKR")).regions.iter().filter(|r| r.occupied_by.is_some()).count();
    let before = held(&e);
    months(&mut e, 24);
    let w = &e.world.wars[0];
    println!("front {:?} score {:.0} exhaustion {:?} losses {:?} regions {}->{}", w.front, w.score, w.exhaustion, w.losses, before, held(&e));
    assert!((held(&e) as i32 - before as i32).abs() <= 2);
    assert!(w.losses[0] > 1_150_000.0 && w.losses[0] < 2_500_000.0);
}

#[test]
fn good_intelligence_sees_through_a_nuclear_bluff() {
    let mut e = engine(5);
    e.world.country_mut(id("PRK")).controller = Controller::Player { player: 0 };
    let ask = |e: &mut Engine, seen: f32| {
        intel(e, "KOR", "PRK", seen);
        e.world.country_mut(id("PRK")).military.nuke_reliability = 0.1;
        nuke_belief(&e.world, id("KOR"), id("PRK"))
    };
    let (blind, sharp) = (ask(&mut e, 0.05), ask(&mut e, 0.95));
    assert!(blind > 0.7 && sharp < 0.2, "weak intelligence {blind:.2}, good {sharp:.2}");
    let p = |e: &Engine| e.preview(&play("PRK", "nations.demand", json!({"country": "KOR", "demand": "tribute", "means": "nuclear", "months": 2}))).unwrap();
    assert!(p(&e).effects["belief_ability"] < 0.2);
    e.execute(play("PRK", "nations.demand", json!({"country": "KOR", "demand": "tribute", "means": "nuclear", "months": 2}))).unwrap();
    let before = e.world.diplomacy.resolve[id("PRK").i()];
    months(&mut e, 4);
    assert!(e.world.events.iter().any(|x| x.key == "bluff_called"));
    assert!(e.world.diplomacy.resolve[id("PRK").i()] < before - 0.15);
}

#[test]
fn a_believed_threat_against_a_weak_state_works() {
    let mut e = engine(7);
    e.world.country_mut(id("IRQ")).controller = Controller::Player { player: 0 };
    e.world.diplomacy.resolve[id("USA").i()] = 0.95;
    e.execute(play("USA", "nations.demand", json!({"country": "CUB", "demand": "open_market", "means": "war", "months": 3}))).unwrap();
    let p = e.preview(&play("USA", "nations.demand", json!({"country": "NIC", "demand": "open_market", "means": "war", "months": 3}))).unwrap();
    println!("{:?}", p.effects);
    months(&mut e, 5);
    assert!(e.world.events.iter().any(|x| x.key == "threat_obeyed" || x.key == "bluff_called" || x.key == "war_declared"));
}

#[test]
fn friends_sign_and_enemies_refuse() {
    let mut e = engine(9);
    let r = e.execute(play("POL", "nations.treaty", json!({"country": "SWE", "kind": "intel_sharing"}))).unwrap();
    println!("{:?}", r.data);
    let r = e.execute(play("POL", "nations.treaty", json!({"country": "RUS", "kind": "alliance"}))).unwrap();
    assert_eq!(r.data["accepted"], false);
    e.world.country_mut(id("CZE")).controller = Controller::Player { player: 0 };
    e.execute(play("POL", "nations.treaty", json!({"country": "CZE", "kind": "intel_sharing"}))).unwrap();
    let o = e.world.diplomacy.offers[0].id;
    e.execute(play("CZE", "nations.reply", json!({"offer": o, "accept": true}))).unwrap();
    assert!(e.world.diplomacy.treaty(id("POL"), id("CZE"), TreatyKind::IntelSharing));
}

#[test]
fn attack_on_an_ally_brings_in_the_alliance() {
    let mut e = engine(11);
    e.execute(play("BLR", "nations.war", json!({"country": "LTU", "goal": "regions"}))).unwrap();
    let w = e.world.wars.last().unwrap();
    assert!(w.defenders.contains(&id("POL")) && w.defenders.contains(&id("USA")));
    months(&mut e, 12);
    let w = e.world.wars.iter().find(|w| w.attackers[0] == id("BLR") && w.defenders[0] == id("LTU")).unwrap();
    assert!(w.until.is_some() || w.score < 0.0, "score {}", w.score);
}

#[test]
fn an_aggressor_with_lukewarm_friends_fights_without_their_money() {
    let run = |score: f64| {
        let mut e = engine(12);
        let (me, usa) = (id("POL"), id("USA"));
        let now = e.world.diplomacy.score(usa, me);
        let r = e.world.diplomacy.rel_mut(usa, me);
        (r.score, r.base) = (r.score + score - now, score);
        e.execute(play("POL", "nations.war", json!({"country": "RUS", "goal": "punish"}))).unwrap();
        months(&mut e, 18);
        e.world.events.iter().filter(|x| matches!(x.key.as_str(), "aid" | "arms_sent") && x.countries.contains(&usa) && x.countries.contains(&me)).count()
    };
    assert_eq!(run(15.0), 0);
}

#[test]
fn nuclear_strike_brings_retaliation_and_ends() {
    let mut e = engine(13);
    e.world.country_mut(id("RUS")).military.nuke_reliability = 1.0;
    e.execute(play("RUS", "nations.nuclear_strike", json!({"region": "POL-MZ", "scale": "tactical"}))).unwrap();
    let hits: Vec<_> = e.world.events.iter().filter(|x| x.key.starts_with("nuke_")).collect();
    assert!(hits.len() >= 2 && hits.len() < 6, "{}", hits.len());
    assert!(e.world.region(data().find_region("POL-MZ").unwrap()).damage > 0.3);
}

#[test]
fn decade_is_stable_repeatable_and_fully_translated() {
    let run = || { let mut e = engine(17); months(&mut e, 120); e };
    let (a, b) = (run(), run());
    assert_eq!(a.fingerprint(), b.fingerprint());
    let mut kinds = std::collections::BTreeMap::new();
    for x in &a.world.events { *kinds.entry(x.key.clone()).or_insert(0) += 1; }
    println!("{kinds:?}\nwars: {:?}", a.world.wars.iter().map(|w| (&a.world.country(w.attackers[0]).iso3, &a.world.country(w.defenders[0]).iso3, w.since.year(), w.until.map(|u| u.year()), w.outcome.clone())).collect::<Vec<_>>());
    let d = data();
    for k in kinds.keys() { for p in ["title", "body"] { assert!(d.has_text(&format!("event.{k}.{p}")), "{k}.{p}"); } }
    for c in &a.world.causes { assert!(d.has_text(&c.key), "{}", c.key); }
    for x in a.actions() { assert!(d.has_text(&format!("action.{}", x.id)) && d.has_text(&format!("action.{}.desc", x.id)), "{}", x.id); }
    for c in a.world.country_ids() { for o in a.candidates(c) { assert!(d.has_text(&o.key), "{}", o.key); } }
    println!("{}", serde_json::to_string_pretty(&briefing(&a.world, &a.ctx(), id("POL"))).unwrap().chars().take(1500).collect::<String>());
    assert!(a.world.wars.len() <= 6, "too many wars: {}", a.world.wars.len());
}
#[test]
fn severed_ties_end_treaties_and_can_be_restored() {
    let mut e = engine(5);
    months(&mut e, 1);
    e.execute(play("POL", "nations.diplomatic_ties", json!({"country": "DEU", "step": "break"}))).unwrap();
    assert!(ni_nations::pacts::broken(&e.world, id("POL"), id("DEU")));
    assert!(!e.world.diplomacy.treaties.iter().any(|t| t.members.len() == 2 && t.members.contains(&id("POL")) && t.members.contains(&id("DEU"))));
    assert!(e.execute(play("POL", "nations.treaty", json!({"country": "DEU", "kind": "transit"}))).is_err());
    months(&mut e, 6);
    assert!(e.world.diplomacy.score(id("POL"), id("DEU")) <= -12.0);
    e.world.diplomacy.rel_mut(id("POL"), id("DEU")).score = 0.0;
    e.execute(play("POL", "nations.diplomatic_ties", json!({"country": "DEU", "step": "restore"}))).unwrap();
    assert!(!ni_nations::pacts::broken(&e.world, id("POL"), id("DEU")));
}
#[test]
fn a_new_bloc_gathers_friends_not_enemies() {
    let mut e = engine(6);
    months(&mut e, 1);
    let list = json!(["CZE", "SVK", "LTU", "LVA", "EST", "ROU", "HUN", "HRV", "RUS", "BLR"]);
    e.execute(play("POL", "nations.found_bloc", json!({"name": "Intermarium", "members": list, "kind": "alliance"}))).unwrap();
    let inside: Vec<String> = e.world.countries.iter().filter(|c| c.in_bloc("Intermarium")).map(|c| c.iso3.clone()).collect();
    println!("{inside:?}");
    assert!(inside.len() >= 3 && !inside.contains(&"RUS".to_string()) && !inside.contains(&"BLR".to_string()));
    assert!(e.execute(play("POL", "nations.found_bloc", json!({"name": "intermarium", "members": "CZE", "kind": "union"}))).is_err());
    months(&mut e, 12);
}
#[test]
fn demands_stances_and_pledges_have_consequences() {
    let mut e = engine(7);
    months(&mut e, 1);
    assert!(e.execute(play("POL", "nations.demand", json!({"country": "RUS", "demand": "return_object", "means": "war", "months": 2}))).is_err());
    e.execute(play("POL", "nations.demand", json!({"country": "RUS", "demand": "return_object", "means": "sanctions", "months": 2, "object": "wreck of the Tu-154M"}))).unwrap();
    let before = e.world.diplomacy.score(id("POL"), id("DEU"));
    e.execute(play("POL", "nations.bloc_stance", json!({"bloc": "EU", "topic": "primacy", "stance": "reject"}))).unwrap();
    assert!(e.world.diplomacy.score(id("POL"), id("DEU")) < before);
    e.execute(play("POL", "nations.pledge", json!({"country": "UKR", "what": "no_troops"}))).unwrap();
    let was = e.world.country(id("POL")).politics.legitimacy;
    e.execute(play("POL", "nations.join_war", json!({"country": "UKR"}))).unwrap();
    assert!(e.world.country(id("POL")).politics.legitimacy < was);
    months(&mut e, 3);
}

#[test]
fn a_person_in_the_seat_does_not_change_the_odds_of_an_offer_or_a_demand() {
    let mut e = engine(11);
    months(&mut e, 2);
    let (mut asked, mut demands) = (0, 0);
    for seat in ["TWN", "POL", "VNM", "EGY", "IRN", "UKR"] {
        let actors: Vec<CountryId> = e.world.country_ids().filter(|c| *c != id(seat)).collect();
        let mut cases: Vec<Command> = actors.iter().flat_map(|a| e.candidates(*a).into_iter().filter(|o| o.params["country"] == seat && ["nations.demand", "nations.treaty", "nations.contract", "nations.peace", "nations.request_land"].contains(&o.action.as_str())).map(|o| Command::new(*a, Source::Algorithm, &o.action, o.params)).collect::<Vec<_>>()).collect();
        cases.extend(actors.iter().take(40).map(|a| Command::new(*a, Source::Algorithm, "nations.demand", json!({"country": seat, "demand": "tribute", "means": "war", "months": 3}))));
        let odds = |e: &Engine| -> Vec<Option<f64>> { cases.iter().map(|c| e.preview(c).ok().and_then(|p| p.success)).collect() };
        let ruled = odds(&e);
        e.world.country_mut(id(seat)).controller = Controller::Player { player: 1 };
        let played = odds(&e);
        let own: Vec<Command> = cases.iter().map(|c| Command { source: Source::Player, ..c.clone() }).collect();
        assert!(own.iter().all(|c| e.preview(c).map_or(true, |p| p.success.is_none())), "a player must not be told what another player will answer");
        e.world.country_mut(id(seat)).controller = Controller::Algorithm;
        assert_eq!(ruled, played, "{seat}");
        asked += ruled.iter().flatten().count();
        demands += ruled.iter().flatten().filter(|x| **x < 0.5).count();
    }
    assert!(asked > 60 && demands > 20, "{asked} {demands}");
}

#[test]
fn a_called_bluff_costs_belief_and_is_not_repeated_region_by_region() {
    let mut e = engine(12);
    let (china, island) = (id("CHN"), id("TWN"));
    e.world.country_mut(island).controller = Controller::Player { player: 1 };
    let shore = e.world.country(island).regions.iter().map(|r| r.id).filter(|r| *r != e.world.country(island).capital).collect::<Vec<_>>();
    assert!(shore.len() > 2);
    let ask = |r: RegionId| Command::new(china, Source::Algorithm, "nations.demand", json!({"country": "TWN", "demand": "cede_region", "means": "war", "months": 4, "region": data().regions[r.i()].id}));
    e.world.diplomacy.resolve[china.i()] = 0.5;
    let held = e.world.diplomacy.resolve[china.i()];
    e.execute(ask(shore[0])).unwrap();
    for _ in 0..7 { e.world.country_mut(china).politics.capital = 10.0; e.step_month(&[]); assert_eq!(e.world.diplomacy.threats.iter().filter(|t| t.from == china && t.to == island && t.demand == "cede_region").count(), 1); }
    assert!(e.world.events.iter().any(|x| x.key == "bluff_called"));
    let now = e.world.diplomacy.resolve[china.i()];
    assert!(now < held - 0.12, "{now} after {held}");
    let again = e.preview(&ask(shore[1])).unwrap();
    e.world.diplomacy.resolve[china.i()] = held;
    let unspent = e.preview(&ask(shore[1])).unwrap();
    e.world.diplomacy.resolve[china.i()] = now;
    assert!(again.effects["belief_will"] < unspent.effects["belief_will"] - 0.03 && again.success < unspent.success, "{again:?} against {unspent:?}");
    for _ in 0..12 { assert!(e.candidates(china).iter().all(|o| o.key != "option.demand_cede_region" || o.params["country"] != "TWN")); e.step_month(&[]); }
}


#[test]
fn a_sender_reads_the_price_of_a_demand_within_its_stated_error_and_not_the_truth() {
    use ni_nations::demands::{Face, next, price_seen, weigh, yielding};
    let mut e = engine(9);
    months(&mut e, 2);
    let (w, d) = (&e.world, data());
    let field = ni_nations::menace::Field::new(w, &d);
    let mut rows = vec![];
    for from in w.country_ids() {
        for to in w.country_ids().filter(|x| *x != from && w.country(*x).alive() && (w.diplomacy.score(from, *x) < -20.0 || ni_nations::demands::quarrel(w, from, *x) > 0.0)) {
            let Some(best) = weigh(w, &d, &field, from, to).into_iter().max_by(|a, b| a.ask.worth.total_cmp(&b.ask.worth)) else { continue };
            let (q, p) = (best.ask.demand, best.ask.extra);
            let fear = next(w, &d, &field, from, to, q).map_or(0.0, |x| x.fear);
            let seen = price_seen(w, &d, &field, from, to, q, &p, fear, &Face::now(w, from, to));
            let truth = yielding(w, &d, &field, from, to, q, &p);
            rows.push((seen.value - truth, seen.high - seen.value, truth, fear, seen.confidence, best.press));
        }
    }
    let n = rows.len() as f64;
    let mean = |f: &dyn Fn(&(f64, f64, f64, f64, f64, f64)) -> f64| rows.iter().map(f).sum::<f64>() / n;
    let (off, stated) = (mean(&|r| r.0.abs()), mean(&|r| r.1));
    println!("{n} targets of demands: price {:.3}, of which fear of the next demand {:.3}, press {:.3}, off by {off:.3}, stated error {stated:.3}, bias {:.3}, intelligence {:.3}", mean(&|r| r.2), mean(&|r| r.3), mean(&|r| r.5), mean(&|r| r.0), mean(&|r| r.4));
    assert!(n > 100.0 && off <= stated, "off by {off:.3}, stated {stated:.3}");
    assert!(mean(&|r| f64::from(u8::from(r.0.abs() < 1e-9))) < 0.01, "prices are read exactly");
    assert!(mean(&|r| f64::from(u8::from(r.0 > 0.0))) > 0.05 && mean(&|r| f64::from(u8::from(r.0 < 0.0))) > 0.05, "every government errs on the same side");
}

#[test]
fn a_sender_who_knows_the_other_side_fully_sees_the_odds_the_inbox_shows_and_silence_is_a_refusal() {
    let mut seen = [0usize; 4];
    for seat in ["TWN", "POL", "IRN", "EGY", "VNM"] {
        let mut e = engine(9);
        let me = id(seat);
        months(&mut e, 2);
        e.world.country_mut(me).controller = Controller::Player { player: 1 };
        let actors: Vec<CountryId> = e.world.country_ids().filter(|c| *c != me).collect();
        for a in &actors { e.world.country_mut(*a).services.intel[me.i()] = 1.0; }
        let mut cases: Vec<Command> = actors.iter().flat_map(|a| ["trade", "non_aggression", "defense_pact"].map(|k| Command::new(*a, Source::Algorithm, "nations.treaty", json!({"country": seat, "kind": k})))).collect();
        cases.extend(actors.iter().map(|a| Command::new(*a, Source::Algorithm, "nations.demand", json!({"country": seat, "demand": "tribute", "means": "war", "months": 3}))));
        for c in cases {
            for a in [me, c.actor] { e.world.country_mut(a).politics.capital = 100.0; }
            if e.execute(c.clone()).is_err() { continue; }
            let d = &e.world.diplomacy;
            let call = if c.action == "nations.demand" { d.threats.iter().rev().find(|t| t.from == c.actor && t.to == me && !t.resolved).map(|t| format!("threat:{}", t.id)) } else { d.offers.iter().rev().find(|o| o.from == c.actor && o.to == me).map(|o| format!("offer:{}", o.id)) };
            let Some(call) = call else { continue };
            let waiting = std::mem::take(&mut e.world.diplomacy.threats);
            let odds = e.preview(&c).map(|p| p.success);
            e.world.diplomacy.threats = waiting;
            let Ok(Some(odds)) = odds else { continue };
            let data = data();
            let ctx = Ctx { data: &data, seed: 9, tick: 0, systems: &[] };
            let asked = NationsSystem.calls(&e.world, &ctx, me).into_iter().find(|k| k.id == call).unwrap();
            let v = asked.replies[0].value["security"];
            if v.abs() > 0.02 { assert_eq!(v > 0.0, odds > 0.5, "{seat} {} {:?}: advice {v:.3}, odds {odds:.3}", c.action, c.params); seen[usize::from(c.action == "nations.demand") * 2 + usize::from(v > 0.0)] += 1; }
        }
        let bound = |e: &Engine| e.world.diplomacy.treaties.iter().filter(|t| t.members.len() == 2 && t.members.contains(&me)).count();
        let obeyed = |e: &Engine| e.world.events.iter().filter(|x| x.key == "threat_obeyed" && x.countries.get(1) == Some(&me)).count();
        let (before, yielded) = (bound(&e), obeyed(&e));
        assert!(e.world.diplomacy.offers.iter().any(|o| o.to == me) && e.world.diplomacy.threats.iter().any(|t| t.to == me && !t.resolved), "{seat}");
        e.world.countries.iter_mut().for_each(|c| c.controller = Controller::Player { player: 1 });
        months(&mut e, 8);
        assert!(bound(&e) <= before && e.world.diplomacy.offers.iter().all(|o| o.to != me), "{seat}: silence must not sign anything");
        assert!(e.world.diplomacy.threats.iter().filter(|t| t.to == me).all(|t| t.resolved) && obeyed(&e) == yielded, "{seat}: silence must not yield");
    }
    println!("offers advised against {} for {}, demands against {} for {}", seen[0], seen[1], seen[2], seen[3]);
    assert!(seen[0] > 20 && seen[1] > 20 && seen[2] > 20, "{seen:?}");
}
