use ni_core::prelude::*;
use ni_state::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(StateSystem)], Box::new(Idle), seed, "en") }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn c<'a>(e: &'a Engine, k: &str) -> &'a Country { e.world.country(id(k)) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn rule(e: &mut Engine, k: &str, p: &str, v: f64) { let p = data().policy(p).i(); e.world.country_mut(id(k)).policies[p] = v; }
fn order(e: &mut Engine, k: &str, action: &str, params: Value) -> Result<Outcome, String> { e.world.country_mut(id(k)).politics.capital = 100.0; e.execute(Command::new(id(k), Source::Player, action, params)) }

#[test]
fn a_state_left_alone_keeps_its_habits() {
    let mut e = engine(1);
    let start: Vec<f64> = e.world.countries.iter().map(|x| x.bureaus.clean).collect();
    for (x, s) in e.world.countries.iter().zip(&start) { let i = data().countries[x.id.i()].ind("corruption").clamp(0.02, 0.98); assert!((s - i).abs() < 0.02, "{} {s:.3} against {i:.3}", x.iso3); }
    months(&mut e, 60);
    let moved: Vec<f64> = e.world.countries.iter().zip(&start).map(|(x, s)| (x.bureaus.clean - s).abs()).collect();
    let mean = moved.iter().sum::<f64>() / moved.len() as f64;
    println!("mean change in five years with nothing done {mean:.4}, largest {:.4}", moved.iter().copied().fold(0.0, f64::max));
    assert!(mean < 0.012, "{mean}");
}

#[test]
fn corruption_answers_to_what_the_state_does() {
    let play = |set: &[(&str, f64)]| { let mut e = engine(1); months(&mut e, 4); for (k, v) in set { rule(&mut e, "BRA", k, *v); } months(&mut e, 72); let b = c(&e, "BRA").bureaus.clone(); (b.clean, b.honest(TENDERS), b.graft, b.fair) };
    let usual = play(&[]);
    let shut = play(&[("press_freedom", 0.1), ("judicial_independence", 0.1)]);
    let open = play(&[("open_tenders", 0.95)]);
    let chase = play(&[("anticorruption", 0.95)]);
    let poor = play(&[("public_wages", 0.6)]);
    for (k, x) in [("usual", usual), ("silent press and captured courts", shut), ("open tenders", open), ("prosecution", chase), ("pay down by two fifths", poor)] { println!("{k:34} clean {:.3} contracts {:.3} lost {:.4} rule of law {:.3}", x.0, x.1, x.2, x.3); }
    assert!(shut.0 < usual.0 - 0.05 && shut.3 < usual.3 - 0.05);
    assert!(open.1 > usual.1 + 0.05 && open.2 < usual.2);
    assert!(chase.0 > usual.0 + 0.02);
    assert!(poor.0 < usual.0 - 0.005 && poor.0 > usual.0 - 0.06);
}

#[test]
fn an_affair_has_a_person_a_sum_and_an_end() {
    let mut e = engine(2);
    months(&mut e, 60);
    let all: Vec<(&Country, &Affair)> = e.world.countries.iter().flat_map(|c| c.bureaus.affairs.iter().map(move |a| (c, a))).collect();
    println!("{} affairs in five years in {} states", all.len(), e.world.countries.len());
    assert!(all.len() > 60);
    for (c, a) in &all {
        let p = e.world.person(a.who);
        assert_eq!(p.country, c.id);
        assert!(a.amount > 0.0 && p.secrets.iter().any(|s| s.key == "bribe_taken" && s.public));
        assert!(affairs::WAYS.contains(&a.by.as_str()));
    }
    let told = e.world.events.iter().filter(|x| x.key == "state.affair").count();
    assert!(told > 0);
    let free: f64 = e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) > 0.7).map(|c| c.bureaus.affairs.len() as f64 / (1.0 - c.bureaus.clean)).sum::<f64>() / e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) > 0.7).count() as f64;
    let shut: f64 = e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) < 0.3).map(|c| c.bureaus.affairs.len() as f64 / (1.0 - c.bureaus.clean)).sum::<f64>() / e.world.countries.iter().filter(|c| c.policy(data().policy("press_freedom")) < 0.3).count() as f64;
    println!("affairs for the same corruption: free press {free:.2}, silent press {shut:.2}");
    assert!(free > 2.0 * shut);
}

#[test]
fn an_affair_is_found_by_those_who_can_know() {
    let mut e = engine(1);
    months(&mut e, 60);
    let d = data();
    let r = bureau_rules(&d);
    let all: Vec<Affair> = e.world.countries.iter().flat_map(|c| c.bureaus.affairs.clone()).collect();
    for way in affairs::WAYS { println!("{way} {}", all.iter().filter(|a| a.by == way).count()); }
    let paid = |a: &Affair| matches!(a.by.as_str(), "firm" | "abroad");
    assert!(all.iter().any(paid) && all.iter().all(|a| !paid(a) || r.payer[a.desk as usize] > 0.0));
    let press = d.policy("press_freedom").i();
    let eyes = |e: &Engine| affairs::eyes(&e.world, &d, id("POL"), TENDERS);
    let before = eyes(&e);
    e.world.country_mut(id("POL")).policies[press] = 0.0;
    let after = eyes(&e);
    assert!(after[0] == 0.0 && after[2] == 0.0 && after[1] == before[1] && after[3] == before[3] && after[4] == before[4]);
}

#[test]
fn the_gravity_of_an_affair_follows_from_the_sum_and_the_office() {
    let e = engine(1);
    let d = data();
    let of = |k: &str, usd: f64, high: bool| affairs::severity(&d, c(&e, k), usd, high);
    let sums = [0.0, 0.01, 0.1, 1.0, 10.0, 100.0, 1000.0];
    for k in ["USA", "POL", "NGA"] {
        println!("{k} {:?}", sums.map(|x| (of(k, x, false) * 43.0).round()));
        assert!(sums.windows(2).all(|x| of(k, x[0], false) <= of(k, x[1], false)));
        assert!(sums.iter().all(|x| of(k, *x, true) >= of(k, *x, false) && of(k, *x, true) >= 18.0 / 43.0));
    }
    assert!((of("USA", 0.0, false) * 43.0 - 16.0).abs() < 1e-9 && (of("USA", 1.0, false) * 43.0 - 30.0).abs() < 1e-9);
    assert!(of("NGA", 0.1, false) > of("USA", 0.1, false));
    let r = bureau_rules(&d);
    assert!(affairs::part(r, 100.0, 0.9) > affairs::part(r, 100.0, 0.2) && affairs::part(r, 100.0, 0.2) > affairs::part(r, 1000.0, 0.2));
}

#[test]
fn a_large_affair_weighs_more_than_a_small_one() {
    let e = engine(1);
    let d = data();
    let r = bureau_rules(&d);
    let of = |k: &str, usd: f64, high: bool| affairs::weight(r, affairs::severity(&d, c(&e, k), usd, high));
    println!("USA: 18 thousand {:.2}, 1 million {:.2}, 400 million {:.2}", of("USA", 0.018, false), of("USA", 1.0, false), of("USA", 400.0, false));
    assert!(of("USA", 400.0, false) > 10.0 * of("USA", 0.018, false));
    assert!((of("USA", 1.0, false) - 1.0).abs() < 1e-9);
    assert!(of("NGA", 0.1, false) > of("USA", 0.1, false) && of("POL", 0.1, true) > of("POL", 0.1, false));
    let shaken = |taken: f64| {
        let mut e = engine(1);
        months(&mut e, 1);
        let me = id("USA");
        e.world.country_mut(me).bureaus.desks[POLICE].taken = taken;
        let before = e.world.country(me).services.pressure.scandal;
        let mut w = e.world.clone();
        let who = affairs::break_out(&mut w, &e.ctx(), me, POLICE, "press", 12.0);
        let severity = w.person(who).secrets.iter().rev().find(|s| s.key == "bribe_taken").unwrap().severity;
        let news = w.events.iter().rev().find(|x| x.key == "state.affair").unwrap().importance;
        (w.country(me).services.pressure.scandal - before, news, affairs::weight(r, severity))
    };
    let (petty, great) = (shaken(1e-9), shaken(1e-2));
    println!("scandal and news of a petty affair {petty:.3?}, of a great one {great:.3?}");
    assert!(great.2 > 3.0 * petty.2 && great.1 > petty.1);
    assert!((great.0 / petty.0 - great.2 / petty.2).abs() < 1e-6);
}

#[test]
fn an_affair_without_a_proceeding_waits_for_a_prosecution() {
    let mut e = engine(2);
    let weak = |e: &mut Engine, v: f64| for k in ["anticorruption", "judicial_independence", "press_freedom"] { rule(e, "NGA", k, v); };
    weak(&mut e, 0.0);
    e.world.country_mut(id("NGA")).bureaus.able = 0.0;
    months(&mut e, 4);
    let who = { let c = id("NGA"); let d = data(); let mut w = e.world.clone(); let who = { let ctx = Ctx { data: &d, seed: 2, tick: 0, systems: &[] }; affairs::break_out(&mut w, &ctx, c, POLICE, "press", 12.0) }; e.world = w; who };
    let mine = |e: &Engine| c(e, "NGA").bureaus.affairs.iter().find(|a| a.who == who).cloned().unwrap();
    assert!(mine(&e).probe.is_none(), "the prosecution is too weak to open a case");
    months(&mut e, 12);
    assert!(mine(&e).probe.is_none() && mine(&e).end == "open");
    weak(&mut e, 1.0);
    months(&mut e, 2);
    assert!(mine(&e).probe.is_some());
}

#[test]
fn an_inquiry_cleans_one_body_and_can_be_ordered_once() {
    let mut e = engine(3);
    months(&mut e, 4);
    let before = c(&e, "ROU").bureaus.honest(CUSTOMS);
    order(&mut e, "ROU", "state.inquiry", json!({"body": "customs"})).unwrap();
    assert!(order(&mut e, "ROU", "state.inquiry", json!({"body": "customs"})).unwrap_err().contains("under way"));
    assert!(order(&mut e, "ROU", "state.inquiry", json!({"body": "circus"})).is_err());
    months(&mut e, 12);
    assert!(c(&e, "ROU").bureaus.honest(CUSTOMS) > before + 0.01);
}

#[test]
fn a_save_without_the_bodies_loads() {
    let mut e = engine(4);
    months(&mut e, 2);
    for x in &mut e.world.countries { x.bureaus = Bureaus::default(); }
    let bytes = e.save().unwrap();
    let mut e = Engine::load(data(), vec![Box::new(StateSystem)], Box::new(Idle), &bytes).unwrap();
    assert!(e.world.countries.iter().all(|x| x.bureaus.ready && x.clean() > 0.0));
    months(&mut e, 5);
    assert!(!c(&e, "POL").bureaus.start.is_empty());
}

#[test]
fn every_rule_of_the_bodies_has_one_mark() {
    let v = data().extra("state/rules.json").unwrap();
    let mut marked: Vec<String> = vec![];
    for (mark, list) in v["sources"].as_object().unwrap() {
        assert!(["read", "second_hand", "fitted", "physical", "estimate"].contains(&mark.as_str()), "{mark}");
        if mark != "estimate" { assert!(list.as_object().unwrap().values().all(|x| x.as_str().is_some_and(|x| !x.is_empty())), "{mark} without a source"); }
        marked.extend(list.as_object().unwrap().keys().flat_map(|k| k.split(',').map(|k| k.trim().to_string())));
    }
    let mut keys: Vec<String> = v.as_object().unwrap().keys().filter(|k| *k != "sources").cloned().collect();
    marked.sort();
    keys.sort();
    assert_eq!(marked, keys);
}

#[test]
fn offices_left_alone_keep_their_staff() {
    let mut e = engine(1);
    months(&mut e, 5);
    let start: Vec<f64> = e.world.countries.iter().map(|x| x.bureaus.desks[..6].iter().map(|d| d.staff).sum()).collect();
    months(&mut e, 60);
    for (x, s) in e.world.countries.iter().zip(&start) {
        let now: f64 = x.bureaus.desks[..6].iter().map(|d| d.staff).sum();
        assert!((now / s - 1.0).abs() < 0.05, "{} {s:.0} to {now:.0}", x.iso3);
        assert!((x.bureaus.able - x.bureaus.able0).abs() < 0.03, "{} {:.3} to {:.3}", x.iso3, x.bureaus.able0, x.bureaus.able);
        assert!(x.bureaus.strike == 0.0);
    }
}

#[test]
fn staff_answer_to_pay_to_patronage_and_to_a_purge() {
    let play = |set: &[(&str, f64)], cut: Option<(&str, f64)>, years: u32| {
        let mut e = engine(1);
        months(&mut e, 5);
        for (k, v) in set { rule(&mut e, "POL", k, *v); }
        if let Some((ground, share)) = cut { order(&mut e, "POL", "state.purge", json!({"body": "all", "share": share, "ground": ground})).unwrap(); }
        months(&mut e, 12 * years);
        let b = c(&e, "POL").bureaus.clone();
        (b.able, b.clean, b.desks[..6].iter().map(|d| d.staff).sum::<f64>(), b.strain + b.strikes as f64)
    };
    let usual = play(&[], None, 2);
    let poor = play(&[("public_wages", c(&engine(1), "POL").policy(data().policy("public_wages")) * 2.0 / 3.0)], None, 2);
    let patrons = play(&[("merit_service", 0.05)], None, 12);
    let calm = play(&[], None, 12);
    let clean = play(&[], Some(("integrity", 0.3)), 1);
    let loyal = play(&[], Some(("loyalty", 0.3)), 1);
    let later = play(&[], Some(("integrity", 0.3)), 12);
    for (k, x) in [("usual", usual), ("pay down by a third, two years", poor), ("posts for the party, twelve years", patrons), ("a purge for bribes, one year", clean), ("a purge for disloyalty, one year", loyal), ("a purge for bribes, twelve years", later)] { println!("{k:36} able {:.3} clean {:.3} staff {:.0} discontent {:.2}", x.0, x.1, x.2, x.3); }
    assert!(poor.0 < usual.0 - 0.02 && poor.2 < usual.2 && poor.3 > usual.3);
    assert!(patrons.0 < calm.0 - 0.01 && patrons.1 < calm.1 - 0.02);
    assert!(clean.0 < usual.0 - 0.04 && clean.1 > usual.1 && loyal.1 < usual.1 && loyal.0 < usual.0 - 0.04);
    assert!((later.0 - calm.0).abs() < 0.03 && later.1 > calm.1);
}

#[test]
fn a_freeze_lets_wages_run_away_and_can_be_ended() {
    let mut e = engine(1);
    e.world.country_mut(id("POL")).econ.m.wage = 1.0;
    months(&mut e, 5);
    assert!(order(&mut e, "POL", "state.freeze_pay", json!({"months": 0})).unwrap_err().contains("not frozen"));
    order(&mut e, "POL", "state.freeze_pay", json!({"months": 24})).unwrap();
    let before = c(&e, "POL").policy(data().policy("public_wages"));
    for _ in 0..12 { e.world.country_mut(id("POL")).econ.m.wage *= 1.01; months(&mut e, 1); }
    let after = c(&e, "POL").policy(data().policy("public_wages"));
    assert!((after / before - 1.01f64.powi(-12)).abs() < 0.01, "{before} to {after}");
    order(&mut e, "POL", "state.freeze_pay", json!({"months": 0})).unwrap();
    for _ in 0..6 { e.world.country_mut(id("POL")).econ.m.wage *= 1.01; months(&mut e, 1); }
    assert_eq!(after, c(&e, "POL").policy(data().policy("public_wages")));
}

#[test]
fn work_of_the_tax_office_reaches_the_taxes() {
    let mut e = engine(1);
    e.world.country_mut(id("ITA")).econ.x.tax_effort = 0.5;
    months(&mut e, 5);
    let before = c(&e, "ITA").econ.x.tax_effort;
    order(&mut e, "ITA", "state.purge", json!({"body": "tax", "share": 0.5, "ground": "loyalty"})).unwrap();
    assert!(order(&mut e, "ITA", "state.purge", json!({"body": "tenders", "share": 0.5, "ground": "loyalty"})).is_err());
    months(&mut e, 2);
    let low = c(&e, "ITA").econ.x.tax_effort;
    months(&mut e, 120);
    let back = c(&e, "ITA").econ.x.tax_effort;
    println!("share of due taxes collected, Italy: {before:.3}, after half the tax office is dismissed {low:.3}, ten years on {back:.3}");
    assert!(low < before * 0.97 && back > low);
}

#[test]
fn the_view_shows_staff_to_the_state_itself() {
    let mut e = engine(1);
    months(&mut e, 5);
    let v = e.query(Viewer { country: Some(id("POL")), omniscient: false }, "state.bodies", &json!({})).unwrap();
    assert!(v["officials"].as_f64().unwrap() > 100_000.0, "{v}");
    assert_eq!(v["desks"].as_array().unwrap().len(), 7);
}

#[test]
fn cases_that_wait_longer_wear_down_the_rule_of_law() {
    let play = |more: f64| {
        let mut e = engine(1);
        months(&mut e, 4);
        let x = &mut e.world.country_mut(id("ITA")).society.prisons;
        x.ready = true;
        x.start.insert("backlog".into(), 5.0);
        (x.queue, x.judged) = (5.0 * more, 1.0);
        months(&mut e, 2);
        c(&e, "ITA").bureaus.fair
    };
    let (usual, slow) = (play(1.0), play(2.5));
    println!("rule of law in Italy {usual:.3}, with cases waiting two and a half times as long {slow:.3}");
    assert!(slow < usual - 0.01 && slow > usual - 0.05);
}

#[test]
fn a_purged_bench_loses_skill_that_is_not_counted_as_money() {
    let mut e = engine(1);
    months(&mut e, 5);
    assert!(c(&e, "ITA").bureaus.bench.abs() < 0.01);
    order(&mut e, "ITA", "state.purge", json!({"body": "courts", "share": 0.4, "ground": "loyalty"})).unwrap();
    months(&mut e, 6);
    assert!(c(&e, "ITA").bureaus.bench < -0.05);
}

#[test]
fn the_bodies_are_known_before_the_first_month() {
    let mut e = engine(1);
    let ask = |e: &Engine, k: CountryId| e.query(Viewer { country: Some(k), omniscient: false }, "state.bodies", &json!({"country": k.0})).unwrap();
    let ids: Vec<CountryId> = e.world.country_ids().into_iter().filter(|k| e.world.country(*k).alive()).collect();
    let before: Vec<Value> = ids.iter().map(|k| ask(&e, *k)).collect();
    assert!(e.world.countries.iter().all(|x| !x.bureaus.staffed));
    months(&mut e, 1);
    let near = |a: &Value, b: &Value, part: f64, least: f64, what: &str| { let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap()); assert!((a - b).abs() <= part * b.abs() + least, "{what}: {a} before the first month and {b} after it"); };
    for (k, old) in ids.iter().zip(&before) {
        let new = ask(&e, *k);
        let iso = &e.world.country(*k).iso3;
        for f in ["officials", "pay", "pay_expected"] { assert!(old[f].as_f64().unwrap() > 0.0, "{iso} {f}"); near(&old[f], &new[f], 0.03, 1.0 * f64::from(f == "officials"), &format!("{iso} {f}")); }
        near(&old["graft"], &new["graft"], 0.03, 2e-5, &format!("{iso} graft"));
        for i in 0..2 { near(&old["tax_gap"][i], &new["tax_gap"][i], 0.03, 0.002, &format!("{iso} tax_gap")); }
        for (a, b) in old["desks"].as_array().unwrap().iter().zip(new["desks"].as_array().unwrap()).take(6) {
            let at = |f: &str| format!("{iso} {} {f}", a["id"]);
            for f in ["staff", "left", "hired"] { near(&a[f], &b[f], 0.05, 2.0, &at(f)); }
            for f in ["work", "able", "empty"] { near(&a[f], &b[f], 0.02, 0.01, &at(f)); }
            near(&a["taken"], &b["taken"], 0.03, 2e-5, &at("taken"));
        }
    }
    let poland = &before[ids.iter().position(|k| *k == id("POL")).unwrap()];
    println!("Poland before the first month: {} officials, pay {}, taken {}, tax gap {}, police {}", poland["officials"], poland["pay"], poland["graft"], poland["tax_gap"], poland["desks"][0]);
    months(&mut e, 11);
    println!("fingerprint after a year {:016x}", e.fingerprint());
}

#[test]
fn a_committee_of_inquiry_makes_the_prosecutors_look_as_an_audit_does() {
    let settle = bureau_rules(&data()).settle;
    let step = |committee: bool, audit: bool| {
        let mut e = engine(1);
        months(&mut e, settle + 2);
        let now = e.world.date;
        let co = e.world.country_mut(id("POL"));
        if committee { co.politics.powers.commissions.push(serde_json::from_value(json!({"id": 1, "kind": "corruption", "forum": "parliament", "phase": "hearings", "subject": PersonId(0), "cause": null, "event": null, "by": 1, "minority": true, "votes": [120, 100], "chair": null, "members": [], "seats": [], "opened": now, "due": now.plus(9), "ended": null, "gravity": 0.5, "truth": 0.5, "proof": 0.35, "smear": 0.0, "desk": TENDERS})).unwrap()); }
        if audit { co.bureaus.desks[TENDERS].inquiry = Some(now.plus(9)); }
        let before = co.bureaus.desks[TENDERS].trails.clone();
        months(&mut e, 1);
        let after = &c(&e, "POL").bureaus.desks[TENDERS].trails;
        [0, 1].map(|i| after[i].seen - before[i].seen)
    };
    let (alone, sitting, audited) = (step(false, false), step(true, false), step(false, true));
    println!("press and prosecutors a month: alone {alone:.5?}, a committee sits {sitting:.5?}, an audit {audited:.5?}");
    let share = |x: [f64; 2]| x[1] / x[0];
    assert!(sitting[1] > alone[1] && (share(sitting) - share(audited)).abs() < 1e-9 && sitting[0] == alone[0]);
}
