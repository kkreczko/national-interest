use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn engine(seed: u64, k: &str, rein: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
    (e, c)
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) { e.world.country_mut(c).politics.capital = 100.0; e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")); }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn cabinet(e: &Engine, c: CountryId) -> &Cabinet { &e.world.country(c).politics.cabinet }

fn join(e: &mut Engine, k: &str, player: u8, rein: &str) -> CountryId {
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
    c
}

struct Two { e: Engine, asked: usize, late: usize }
fn two_years() -> &'static Two {
    static W: OnceLock<Two> = OnceLock::new();
    W.get_or_init(|| {
        let (mut e, _) = engine(4, "POL", "run");
        join(&mut e, "DEU", 1, "mine");
        let france = join(&mut e, "FRA", 2, "ask");
        let italy = join(&mut e, "ITA", 3, "run");
        act(&mut e, italy, "cabinet.instruct", json!({"order": "no_new_taxes"}));
        act(&mut e, italy, "cabinet.instruct", json!({"order": "defence_floor", "value": 0.02}));
        act(&mut e, italy, "cabinet.instruct", json!({"order": "ask_unions"}));
        act(&mut e, italy, "cabinet.priorities", json!({"first": "army", "second": "alliances"}));
        let (mut asked, mut late) = (0, 0);
        for _ in 0..24 {
            months(&mut e, 1);
            let last = e.world.date.plus(-1);
            asked += cabinet(&e, france).open().filter(|m| m.made == last).count();
            late += cabinet(&e, france).open().filter(|m| m.due < last).count();
        }
        Two { e, asked, late }
    })
}

#[test]
fn nothing_happens_in_a_field_kept_by_the_player() {
    let (e, c) = (&two_years().e, id("DEU"));
    let b = cabinet(e, c);
    assert!(b.deeds.is_empty() && b.matters.is_empty());
    assert!(!e.world.country(c).politics.bills.iter().any(|b| b.government >= 1.0));
}

#[test]
fn ministers_run_what_they_are_given_and_say_why() {
    let (e, c) = (&two_years().e, id("POL"));
    let b = cabinet(e, c);
    let fields: std::collections::BTreeSet<&str> = b.deeds.iter().map(|d| d.field.as_str()).collect();
    assert!(b.deeds.len() > 12 && fields.len() >= 3, "{} deeds in {fields:?}", b.deeds.len());
    for c in [c, id("FRA")] {
        let v = Viewer { country: Some(c), omniscient: false };
        for lang in ["pl", "en"] {
            for method in ["cabinet.overview", "cabinet.matters", "cabinet.report"] {
                let text = e.query(v, method, &json!({"lang": lang})).expect(method).to_string();
                for bad in ["cabinet.field", "action.cabinet", "goalname.", "cabinet.why", "cabinet.lever", "cabinet.effect"] { assert!(!text.contains(&format!("\"{bad}")) , "{method} {lang}: {bad} in {text}"); }
            }
        }
    }
    assert!(e.query(Viewer { country: Some(id("DEU")), omniscient: false }, "cabinet.overview", &json!({"country": "POL"})).is_err());
}

#[test]
fn a_weak_minister_overlooks_what_lies_outside_his_field() {
    let d = data();
    let rule = ni_cabinet::rules::rules(&d);
    let full: BTreeMap<String, f64> = [("growth", 0.4), ("security", -0.6), ("survival", 0.2)].map(|(k, v)| (k.to_string(), v)).into();
    let seen = |skill: f64| { let mut v = full.clone(); let missed = ni_cabinet::steer::overlook(rule, "economy", skill, &mut v); (v, missed) };
    assert!(seen(1.0).0 == full && seen(1.0).1.is_empty());
    let (v, missed) = seen(0.25);
    assert!(v["growth"] == 0.4 && v["survival"] == 0.2 && (v["security"] + 0.15).abs() < 1e-12 && (missed["security"] + 0.45).abs() < 1e-12 && missed.len() == 1);
    assert_eq!(seen(0.0).0["security"], 0.0);
    for f in FIELDS { assert!(rule.steer.own.contains_key(f.0), "{}", f.0); }
    for x in rule.steer.own.values().flatten() { assert!(d.has_text(&format!("goalname.{x}")), "{x}"); }
}

#[test]
fn ministers_judge_the_same_move_the_same_way_whatever_the_seed() {
    let (e, c) = engine(4, "POL", "run");
    let worths = |seed: u64| {
        let ctx = Ctx { seed, ..e.ctx() };
        let desk = ni_cabinet::steer::desk(&e.world, &ctx, c, e.candidates(c));
        FIELDS.iter().flat_map(|f| desk.open(f.0).map(|o| o.value.clone()).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    let (a, b) = (worths(1), worths(2));
    assert!(a.len() > 3 && a == b);
}

#[test]
fn large_matters_wait_for_the_leader_and_then_take_their_default() {
    let w = two_years();
    assert!(w.asked >= 3 && w.late == 0, "{} asked, {} late", w.asked, w.late);
    let b = cabinet(&w.e, id("FRA"));
    assert!(b.matters.iter().any(|m| matches!(m.state, ReferralState::Defaulted | ReferralState::Lapsed)));
    assert!(b.matters.iter().filter(|m| m.state == ReferralState::Lapsed).all(|m| !m.go) && b.matters.iter().filter(|m| m.state == ReferralState::Defaulted).all(|m| m.go));
}

#[test]
fn a_law_put_before_the_leader_shows_what_it_does_to_the_budget() {
    let (mut e, c) = engine(18, "POL", "ask");
    let health = e.world.country(c).enacted(&data(), data().policy("spend_health"));
    let params = json!({"title": "health", "ops": [{"op": "set_policy", "policy": "spend_health", "value": health + 0.01}]});
    e.execute(Command::new(c, Source::Algorithm, "cabinet.raise", json!({"action": "politics.bill", "params": params, "due": e.world.date.0 + 3, "why": ["grave"], "grave": true, "go": false, "story": {"field": "health", "value": {"health": 0.4}, "key": "", "args": {}, "levers": ["policy:spend_health"]}}))).expect("raise");
    let m = e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.matters", &json!({"lang": "en"})).expect("matters")["open"][0].clone();
    let yearly = m["effects"].as_array().expect("effects").iter().find(|x| x["key"] == "budget").expect("budget").clone();
    let gdp = e.world.country(c).econ.m.gdp;
    assert!((yearly["value"].as_f64().unwrap() + 0.01 * gdp).abs() < 0.002 * gdp, "{yearly} against a product of {gdp}");
    assert_eq!(yearly["unit"], "money");
}

struct Script { yes: usize, no: usize, wrong: Vec<String>, kinds: std::collections::BTreeSet<String>, held: bool }
fn a_leader_at_work() -> &'static Script {
    static W: OnceLock<Script> = OnceLock::new();
    W.get_or_init(|| {
        let (mut e, c) = engine(6, "FRA", "ask");
        let pol = join(&mut e, "POL", 1, "run");
        let who = e.world.country(pol).politics.holder(Office::Finance).expect("minister");
        { let t = &mut e.world.person_mut(who).traits; t.loyalty = 0.1; t.courage = 0.9; t.integrity = 0.9; t.ambition = 0.8; }
        e.world.person_mut(who).views = [1.0, 0.0, 0.0, 0.0];
        let mut out = Script { yes: 0, no: 0, wrong: vec![], kinds: Default::default(), held: true };
        let mut serves = true;
        for n in 0..18 {
            if serves { act(&mut e, pol, "politics.bill", json!({"title": "tax", "ops": [{"op": "set_policy", "policy": "corporate_tax", "value": 0.4 + 0.01 * n as f64}]})); }
            months(&mut e, 1);
            if serves {
                out.kinds.extend(cabinet(&e, pol).protests.iter().filter(|p| p.who == who).map(|p| p.kind.clone()));
                serves = e.world.country(pol).politics.holder(Office::Finance) == Some(who);
                out.held &= !serves || cabinet(&e, pol).pinned("policy:corporate_tax");
            }
            let open: Vec<Referral> = cabinet(&e, c).open().filter(|m| m.kind == "option").cloned().collect();
            for m in open {
                let accept = out.yes <= out.no;
                e.world.country_mut(c).politics.capital = 100.0;
                if e.execute(Command::new(c, Source::Player, "cabinet.answer", json!({"matter": m.id, "accept": accept}))).is_err() { continue; }
                let now = cabinet(&e, c).matters.iter().find(|x| x.id == m.id).map(|x| x.state);
                if now != Some(if accept { ReferralState::Approved } else { ReferralState::Declined }) { out.wrong.push(format!("{} became {now:?}", m.action)); }
                if accept && cabinet(&e, c).deeds.last().map(|d| (d.action.clone(), d.by.clone())) != Some((m.action.clone(), "leader".to_string())) { out.wrong.push(format!("{} was not carried out", m.action)); }
                if accept { out.yes += 1; } else { out.no += 1; }
            }
        }
        out
    })
}

#[test]
fn consent_carries_a_matter_out_and_refusal_closes_it() {
    let s = a_leader_at_work();
    assert!(s.wrong.is_empty(), "{:?}", s.wrong);
    assert!(s.yes >= 2 && s.no >= 1, "{} {}", s.yes, s.no);
}

#[test]
fn a_minister_overruled_again_and_again_speaks_up_and_goes_but_decides_nothing() {
    let s = a_leader_at_work();
    assert!(s.held, "the pin gave way while the minister served");
    assert!(s.kinds.contains("warn") && (s.kinds.contains("relief") || s.kinds.contains("resign")), "{:?}", s.kinds);
}

#[test]
fn instructions_bind_and_priorities_shift_choices() {
    let (e, c) = (&two_years().e, id("ITA"));
    for d in &cabinet(e, c).deeds {
        for op in ni_cabinet::fields::ops_in(&d.params) {
            if let LawOp::SetPolicy { policy, .. } = op {
                let domain = &data().policies[data().policy(&policy).i()].domain;
                assert!(domain != "labor" || d.by != "holder", "{policy} without asking");
            }
        }
    }
    let tax = |b: &Bill| b.government >= 1.0 && b.ops.iter().any(|o| matches!(o, LawOp::Levy { rate, amount, .. } if *rate > 0.0 || *amount > 0.0));
    assert!(!e.world.country(c).politics.bills.iter().any(tax));
}

fn settings(e: &Engine, c: CountryId, keys: &[&str]) -> BTreeMap<String, f64> { let co = e.world.country(c); keys.iter().map(|k| (k.to_string(), co.enacted(&data(), data().policy(k)))).collect() }


#[test]
fn no_holder_ever_changes_a_pinned_lever() {
    let keys = ["income_tax_high", "corporate_tax", "vat", "spend_health", "spend_education", "spend_military", "minimum_wage", "border_control", "pension_level", "press_freedom"];
    let (mut e, first) = engine(7, "POL", "run");
    let ours: Vec<CountryId> = std::iter::once(first).chain(["ESP", "ITA", "DEU", "FRA", "SWE", "CZE", "PRT", "ROU", "GRC"].into_iter().zip(1..).map(|(k, n)| join(&mut e, k, n, "run"))).collect();
    for c in ours.iter().copied() {
        for p in keys {
            let i = data().policy(p);
            let d = &data().policies[i.i()];
            let now = e.world.country(c).enacted(&data(), i);
            let value = (now + 0.04 * (d.max - d.min)).clamp(d.min, d.max);
            act(&mut e, c, "politics.bill", json!({"title": p, "ops": [{"op": "set_policy", "policy": p, "value": value}]}));
        }
        act(&mut e, c, "economy.reserve_mix", json!({"asset": "gold", "share": 0.5}));
        act(&mut e, c, "tech.strategy", json!({"strategy": "health"}));
        act(&mut e, c, "nations.sanction", json!({"country": "BLR", "scope": "technology"}));
    }
    months(&mut e, 4);
    for c in ours.iter().copied() { assert!(cabinet(&e, c).pins.len() >= 10, "{:?}", cabinet(&e, c).pins); }
    let mut before: Vec<_> = ours.iter().map(|c| settings(&e, *c, &keys)).collect();
    let mut checked = vec![0; ours.len()];
    for _ in 0..60 {
        let was: Vec<_> = ours.iter().map(|c| (e.world.country(*c).politics.laws.len(), cabinet(&e, *c).deeds.last().map_or(0, |d| d.id))).collect();
        months(&mut e, 1);
        for (n, c) in ours.iter().copied().enumerate() {
            let co = e.world.country(c);
            for d in cabinet(&e, c).deeds.iter().filter(|d| d.id > was[n].1) {
                checked[n] += 1;
                let touched = ni_cabinet::levers::of(&e.world, &data(), c, &d.action, &d.params);
                for p in &cabinet(&e, c).pins { assert!(!ni_cabinet::levers::touches(&touched, &p.lever), "{:?} {:?}: {} touched {}", c, d.date, d.action, p.lever); }
            }
            let after = settings(&e, c, &keys);
            for (p, v) in &after {
                let moved = (v - before[n][p]).abs() > 1e-9 && cabinet(&e, c).pinned(&format!("policy:{p}"));
                assert!(!moved || co.politics.laws.len() != was[n].0, "{:?} {:?}: {p} changed without a law", c, e.world.date);
            }
            before[n] = after;
            let x = &co.econ.x.fiscal;
            assert!(x.cut <= 0.0045 && x.relief.abs() < 0.0045, "{c:?}: restraint {} relief {}", x.cut, x.relief);
        }
    }
    println!("deeds judged by state: {checked:?}");
    assert!(checked.iter().all(|n| *n > 15), "{checked:?}");
}

#[test]
fn a_refused_proposal_stays_refused_when_it_comes_back() {
    let (mut e, c) = engine(15, "POL", "run");
    let foreign = |e: &mut Engine, rein: &str| act(e, c, "cabinet.field", json!({"field": "foreign", "rein": rein}));
    foreign(&mut e, "mine");
    let from = id("KOR");
    let send = |e: &mut Engine, id: u32| {
        let until = e.world.date.plus(6);
        e.world.diplomacy.offers.push(Offer { id, from, to: c, what: OfferKind::Treaty { treaty: TreatyKind::NonAggression, secret: false, scope: None }, until });
    };
    send(&mut e, 90_001);
    months(&mut e, 1);
    act(&mut e, c, "nations.reply", json!({"offer": 90_001, "accept": false}));
    assert!(cabinet(&e, c).pinned("treaty:KOR:non_aggression"), "{:?}", cabinet(&e, c).pins);
    foreign(&mut e, "run");
    send(&mut e, 90_002);
    months(&mut e, 4);
    assert!(!e.world.diplomacy.treaty(from, c, TreatyKind::NonAggression));
    let sender = id("MNG");
    e.execute(Command::new(sender, Source::Algorithm, "nations.treaty", json!({"country": "POL", "kind": "non_aggression"}))).expect("proposal");
    let offer = e.world.diplomacy.offers.iter().find(|o| o.from == sender && o.to == c).expect("offer").id;
    act(&mut e, c, "nations.reply", json!({"offer": offer, "accept": false}));
    assert!(cabinet(&e, c).pinned("treaty:MNG:non_aggression"), "{:?}", cabinet(&e, c).pins);
    assert!(!cabinet(&e, c).deeds.iter().any(|d| d.action == "nations.reply" && d.params["offer"].as_f64() == Some(90_002.0)));
}

#[test]
fn a_pin_set_against_the_best_option_is_respected_until_released() {
    let (mut e, c) = engine(9, "POL", "run");
    let brain = ni_cabinet::Ministers(Box::new(Idle));
    let option = || Candidate { action: "tech.strategy".into(), params: json!({"strategy": "digital"}), value: [("growth".to_string(), 5.0)].into(), key: "option.comply".into(), args: args! {} };
    let ctx = |e: &Engine| brain.choose(&e.world, &Ctx { data: &e.data, seed: 9, tick: 1, systems: &ni_server::every_system() }, c, vec![option()]);
    assert!(ctx(&e).iter().any(|x| x.action == "tech.strategy"));
    act(&mut e, c, "tech.strategy", json!({"strategy": "health"}));
    let plan = ctx(&e);
    assert!(!plan.iter().any(|x| x.action == "tech.strategy") && plan.iter().any(|x| x.action == "cabinet.object"));
    act(&mut e, c, "cabinet.release", json!({"lever": "strategy"}));
    assert!(ctx(&e).iter().any(|x| x.action == "tech.strategy"));
}

#[test]
fn a_change_from_above_moves_the_pin_like_the_hand_of_the_player() {
    let (mut e, c) = engine(14, "POL", "run");
    let p = data().policy("vat");
    e.execute(Command::new(c, Source::Editor, "editor.set", json!({"path": format!("countries/{}/policies/{}", c.0, p.i()), "value": 0.3}))).expect("set");
    e.execute(Command::new(c, Source::Editor, "god.border", json!({"target": "RUS", "by": "POL", "lane": "people"}))).expect("border");
    assert!(cabinet(&e, c).pinned("policy:vat") && cabinet(&e, c).pinned("border:RUS:people"), "{:?}", cabinet(&e, c).pins);
    for (power, with, lever) in [
        ("policy", json!({"target": "POL", "policy": "spend_health", "value": 0.07}), "policy:spend_health"),
        ("sanctions", json!({"target": "SRB", "by": "POL", "scope": "energy"}), "sanction:SRB"),
        ("bloc_leave", json!({"target": "POL", "bloc": "NATO"}), "bloc:NATO"),
        ("walls", json!({"target": "POL", "lane": "people"}), "border:*:people"),
    ] {
        e.execute(Command::new(c, Source::Editor, &format!("god.{power}"), with)).unwrap_or_else(|x| panic!("{power}: {x}"));
        assert!(cabinet(&e, c).pinned(lever), "{power}: {:?}", cabinet(&e, c).pins);
    }
}

#[test]
fn a_scenario_can_settle_who_runs_what_before_the_player_takes_over() {
    let mut e = ni_server::new_engine(data(), 17, "en");
    let c = data().find_country("POL").expect("country");
    let step = |act: &str, with: Value| serde_json::from_value::<ni_server::scenario::Step>(json!({"do": act, "with": with})).expect("step");
    ni_server::scenario::step::perform(&mut e, &step("cabinet.field", json!({"field": "finance", "rein": "mine"})), Some(c)).expect("field");
    ni_server::scenario::step::perform(&mut e, &step("cabinet.priorities", json!({"first": "jobs"})), Some(c)).expect("priorities");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(ni_server::game::usual(c)).expect("usual");
    let b = cabinet(&e, c);
    assert_eq!((b.rein("finance"), b.rein("health"), b.rein("foreign"), b.priorities.clone()), (Rein::Mine, Rein::Run, Rein::Ask, vec!["jobs".to_string()]));
    for a in ["pact", "pace", "raise", "object", "answer"] { assert!(ni_server::scenario::step::perform(&mut e, &step(&format!("cabinet.{a}"), json!({})), Some(c)).is_err(), "{a}"); }
    assert!(ni_server::scenario::step::catalogue(&e).iter().all(|a| !["cabinet.pact", "cabinet.pace", "cabinet.raise", "cabinet.object", "cabinet.study"].contains(&a.id.as_str())));
}

#[test]
fn rebels_and_foreign_movements_have_holders_and_go_to_the_leader() {
    let (e, c) = engine(16, "POL", "ask");
    let of = |a: &str, p: Value| ni_cabinet::fields::of(&data(), a, &p);
    assert_eq!(of("conflict.strategy", json!({"approach": "force"})), Some("interior"));
    assert_eq!(of("conflict.back", json!({"movement": 1})), Some("services"));
    assert_eq!(of("conflict.troops", json!({"movement": 1, "men": 500})), Some("defence"));
    let judged = |a: &str, p: Value| ni_cabinet::stakes::judge(&e.world, &data(), c, None, a, &p, &Preview::default());
    for (a, p) in [("conflict.strategy", json!({"approach": "force"})), ("conflict.back", json!({"movement": 1})), ("conflict.militia", json!({"level": 0.4}))] { let s = judged(a, p); assert!(s.grave && !s.sole, "{a}"); }
    assert!(judged("conflict.offer", json!({"movement": 1, "terms": "autonomy"})).sole);
    assert!(judged("conflict.offer", json!({"movement": 1, "terms": "independence"})).never);
    let system = ni_server::every_system().into_iter().find(|s| s.id() == "conflict").expect("conflict");
    for a in system.actions(&data()) { assert!(of(&a.id, json!({})).is_some() && !ni_cabinet::levers::of(&e.world, &data(), c, &a.id, &json!({"movement": 1, "country": "DEU"})).is_empty(), "{}", a.id); }
}

#[test]
fn an_old_delegation_becomes_a_setting() {
    let (mut e, c) = engine(12, "POL", "mine");
    let p = &mut e.world.country_mut(c).politics;
    p.cabinet = Cabinet::default();
    p.delegated = vec!["health".into(), "tax".into()];
    months(&mut e, 1);
    let b = cabinet(&e, c);
    assert_eq!((b.rein("health"), b.rein("finance"), b.rein("foreign")), (Rein::Run, Rein::Run, Rein::Mine));
}

#[test]
fn a_replay_of_the_log_gives_the_same_world() {
    let c = id("POL");
    let mut a = ni_server::new_engine(data(), 13, "en");
    let mut b = ni_server::new_engine(data(), 13, "en");
    for x in [&mut a, &mut b] {
        x.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
        x.execute(ni_server::game::usual(c)).expect("usual");
        months(x, 4);
        let first = cabinet(x, c).open().next().map(|m| m.id);
        if let Some(m) = first { let _ = x.execute(Command::new(c, Source::Player, "cabinet.answer", json!({"matter": m, "accept": true}))); }
        months(x, 1);
    }
    assert_eq!(a.fingerprint(), b.fingerprint());
    let again = Engine::replay(data(), ni_server::systems(), ni_server::brain(), 13, "en", &a.log, a.world.date).expect("replay");
    assert_eq!(again.fingerprint(), a.fingerprint());
}
