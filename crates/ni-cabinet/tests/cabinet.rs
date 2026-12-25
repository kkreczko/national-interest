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

#[test]
fn nothing_happens_in_a_field_kept_by_the_player() {
    let (mut e, c) = engine(3, "POL", "mine");
    months(&mut e, 24);
    let b = cabinet(&e, c);
    assert!(b.deeds.is_empty() && b.matters.is_empty());
    assert!(!e.world.country(c).politics.bills.iter().any(|b| b.government >= 1.0));
}

#[test]
fn ministers_run_what_they_are_given_and_say_why() {
    let (mut e, c) = engine(4, "POL", "run");
    months(&mut e, 36);
    let b = cabinet(&e, c);
    let fields: std::collections::BTreeSet<&str> = b.deeds.iter().map(|d| d.field.as_str()).collect();
    assert!(b.deeds.len() > 12 && fields.len() >= 3, "{} deeds in {fields:?}", b.deeds.len());
    let v = Viewer { country: Some(c), omniscient: false };
    for lang in ["pl", "en"] {
        for method in ["cabinet.overview", "cabinet.matters", "cabinet.report"] {
            let text = e.query(v, method, &json!({"lang": lang})).expect(method).to_string();
            for bad in ["cabinet.field", "action.cabinet", "goalname.", "cabinet.why", "cabinet.lever"] { assert!(!text.contains(&format!("\"{bad}")) , "{method} {lang}: {bad} in {text}"); }
        }
    }
    assert!(e.query(Viewer { country: Some(id("DEU")), omniscient: false }, "cabinet.overview", &json!({"country": "POL"})).is_err());
}

#[test]
fn large_matters_wait_for_the_leader_and_then_take_their_default() {
    let (mut e, c) = engine(5, "FRA", "ask");
    let mut seen = 0;
    for _ in 0..36 {
        months(&mut e, 1);
        let open: Vec<Referral> = cabinet(&e, c).open().cloned().collect();
        assert!(open.iter().all(|m| m.due >= e.world.date.plus(-1)));
        seen += open.iter().filter(|m| m.made == e.world.date.plus(-1)).count();
    }
    assert!(seen >= 3, "{seen}");
    let b = cabinet(&e, c);
    assert!(b.matters.iter().any(|m| matches!(m.state, ReferralState::Defaulted | ReferralState::Lapsed)));
    assert!(b.matters.iter().filter(|m| m.state == ReferralState::Lapsed).all(|m| !m.go) && b.matters.iter().filter(|m| m.state == ReferralState::Defaulted).all(|m| m.go));
}

#[test]
fn consent_carries_a_matter_out_and_refusal_closes_it() {
    let (mut e, c) = engine(6, "FRA", "ask");
    let (mut yes, mut no) = (0, 0);
    for _ in 0..48 {
        months(&mut e, 1);
        let open: Vec<Referral> = cabinet(&e, c).open().filter(|m| m.kind == "option").cloned().collect();
        for m in open {
            let accept = yes <= no;
            e.world.country_mut(c).politics.capital = 100.0;
            if e.execute(Command::new(c, Source::Player, "cabinet.answer", json!({"matter": m.id, "accept": accept}))).is_err() { continue; }
            let now = cabinet(&e, c).matters.iter().find(|x| x.id == m.id).map(|x| x.state);
            assert_eq!(now, Some(if accept { ReferralState::Approved } else { ReferralState::Declined }));
            if accept { yes += 1; assert_eq!(cabinet(&e, c).deeds.last().map(|d| (d.action.clone(), d.by.clone())), Some((m.action.clone(), "leader".to_string()))); } else { no += 1; }
        }
    }
    assert!(yes >= 2 && no >= 1, "{yes} {no}");
}

fn settings(e: &Engine, c: CountryId, keys: &[&str]) -> BTreeMap<String, f64> { let co = e.world.country(c); keys.iter().map(|k| (k.to_string(), co.enacted(&data(), data().policy(k)))).collect() }

#[test]
fn no_holder_ever_changes_a_pinned_lever() {
    let keys = ["income_tax_high", "corporate_tax", "vat", "spend_health", "spend_education", "spend_military", "minimum_wage", "border_control", "pension_level", "press_freedom"];
    for (seed, k) in [(7, "POL"), (8, "ESP")] {
        let (mut e, c) = engine(seed, k, "run");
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
        months(&mut e, 4);
        let pins: Vec<Pin> = cabinet(&e, c).pins.clone();
        assert!(pins.len() >= 5, "{pins:?}");
        let mut before = settings(&e, c, &keys);
        let mut checked = 0;
        for _ in 0..120 {
            let (laws, last) = (e.world.country(c).politics.laws.len(), cabinet(&e, c).deeds.last().map_or(0, |d| d.id));
            months(&mut e, 1);
            let co = e.world.country(c);
            for d in cabinet(&e, c).deeds.iter().filter(|d| d.id > last) {
                checked += 1;
                let touched = ni_cabinet::levers::of(&e.world, &data(), c, &d.action, &d.params);
                for p in &cabinet(&e, c).pins { assert!(!ni_cabinet::levers::touches(&touched, &p.lever), "{k} {:?}: {} touched {}", d.date, d.action, p.lever); }
            }
            let after = settings(&e, c, &keys);
            for (p, v) in &after {
                if (v - before[p]).abs() < 1e-9 || !cabinet(&e, c).pinned(&format!("policy:{p}")) { continue; }
                let ours = co.politics.laws[laws.min(co.politics.laws.len())..].iter().filter(|l| l.ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == p))).all(|l| co.politics.bills.iter().any(|b| b.cause == Some(l.cause) && b.government >= 1.0));
                assert!(!ours || co.politics.laws.len() == laws, "{k} {:?}: the government changed {p}", e.world.date);
            }
            before = after;
            let x = &co.econ.x.fiscal;
            assert!(x.cut <= 0.0045 && x.relief.abs() < 0.0045, "{k}: restraint {} relief {}", x.cut, x.relief);
        }
        assert!(checked > 30, "{checked}");
    }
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
fn instructions_bind_and_priorities_shift_choices() {
    let (mut e, c) = engine(10, "ITA", "run");
    act(&mut e, c, "cabinet.instruct", json!({"order": "no_new_taxes"}));
    act(&mut e, c, "cabinet.instruct", json!({"order": "defence_floor", "value": 0.02}));
    act(&mut e, c, "cabinet.instruct", json!({"order": "ask_unions"}));
    act(&mut e, c, "cabinet.priorities", json!({"first": "army", "second": "alliances"}));
    months(&mut e, 48);
    for d in &cabinet(&e, c).deeds {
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

#[test]
fn a_minister_overruled_again_and_again_speaks_up_and_goes_but_decides_nothing() {
    let (mut e, c) = engine(11, "POL", "run");
    let who = e.world.country(c).politics.holder(Office::Finance).expect("minister");
    { let t = &mut e.world.person_mut(who).traits; t.loyalty = 0.1; t.courage = 0.9; t.integrity = 0.9; t.ambition = 0.8; }
    e.world.person_mut(who).views = [1.0, 0.0, 0.0, 0.0];
    let mut kinds = std::collections::BTreeSet::new();
    for n in 0..14 {
        let value = 0.4 + 0.01 * n as f64;
        act(&mut e, c, "politics.bill", json!({"title": "tax", "ops": [{"op": "set_policy", "policy": "corporate_tax", "value": value}]}));
        months(&mut e, 1);
        kinds.extend(cabinet(&e, c).protests.iter().filter(|p| p.who == who).map(|p| p.kind.clone()));
        if e.world.country(c).politics.holder(Office::Finance) != Some(who) { break; }
        assert!(cabinet(&e, c).pinned("policy:corporate_tax"));
    }
    assert!(kinds.contains("warn") && (kinds.contains("relief") || kinds.contains("resign")), "{kinds:?}");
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
        months(x, 8);
        let first = cabinet(x, c).open().next().map(|m| m.id);
        if let Some(m) = first { let _ = x.execute(Command::new(c, Source::Player, "cabinet.answer", json!({"matter": m, "accept": true}))); }
        months(x, 4);
    }
    assert_eq!(a.fingerprint(), b.fingerprint());
    let again = Engine::replay(data(), ni_server::systems(), ni_server::brain(), 13, "en", &a.log, a.world.date).expect("replay");
    assert_eq!(again.fingerprint(), a.fingerprint());
}
