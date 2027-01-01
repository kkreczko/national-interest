use ni_core::prelude::*;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn mood(e: &mut Engine, c: CountryId, approval: f64, radicalism: f64) {
    for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.approval = approval; g.radicalism = radicalism; }
}
fn years(e: &mut Engine, n: i32) { for _ in 0..n * 12 { e.step_month(&[]); } }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")) }
fn ask(e: &Engine, c: CountryId, method: &str, params: Value) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, &format!("politics.{method}"), &params).unwrap_or_else(|x| panic!("{method}: {x}")) }
fn events(e: &Engine, c: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == format!("politics.{key}") && x.countries.contains(&c)).count() }
fn set(policy: &str, value: f64) -> LawOp { LawOp::SetPolicy { policy: policy.into(), value } }
fn play(e: &mut Engine, c: CountryId) { let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; }

#[test]
fn a_government_does_not_promise_what_is_already_the_law() {
    let e = engine(1);
    let (mut empty, mut all) = (vec![], 0);
    for c in &e.world.countries {
        for x in &c.politics.pledges {
            let PledgeKind::Law { ops } = &x.what else { continue };
            all += 1;
            if ops.iter().all(|o| ni_politics::in_force(c, &data(), o)) { empty.push(format!("{} {ops:?}", c.iso3)); }
        }
    }
    assert!(all > 0 && empty.is_empty(), "{} of {all} promises change nothing:\n{}", empty.len(), empty.join("\n"));
}

#[test]
fn bills_pass_and_fail_with_reasons() {
    let mut e = engine(1);
    let c = id("POL");
    play(&mut e, c);
    let start = e.world.country(c).policy(data().policy("spend_health"));
    let good = act(&mut e, c, "politics.bill", json!({"title": "Good", "ops": [set("spend_health", start + 0.003)]}));
    let bad = act(&mut e, c, "politics.bill", json!({"title": "Bad", "ops": [set("abortion_access", 0.0), set("press_freedom", 0.0), set("religion_state", 1.0)]}));
    let f = ask(&e, c, "bill", json!({"bill": bad.data["bill"]}));
    assert!(!f["forecast"]["passes"].as_bool().unwrap());
    assert!(f["forecast"]["parties"].as_array().unwrap().iter().all(|p| !p["reasons"].as_array().unwrap().is_empty()), "every party has reasons");
    e.step_month(&[]);
    e.step_month(&[]);
    let stage = |o: &Outcome| { let n = o.data["bill"].as_u64().unwrap() as u32; e.world.country(c).politics.bills.iter().find(|b| b.id == n).unwrap().clone() };
    let (g, b) = (stage(&good), stage(&bad));
    let r = g.result.clone().unwrap();
    assert_eq!((g.stage, b.stage), (BillStage::Passed, BillStage::Rejected), "{r:?} {:?}", b.result);
    assert_eq!(r.by_party.iter().sum::<u32>(), r.yes);
    assert!(r.yes >= r.needed && b.result.unwrap().yes < r.needed);
    assert!((e.world.country(c).policy(data().policy("spend_health")) - start - 0.003).abs() < 1e-9);
}

#[test]
fn list_and_details_agree() {
    let mut e = engine(1);
    let c = id("POL");
    play(&mut e, c);
    let vat = e.world.country(c).policy(data().policy("vat"));
    for (k, v) in [("vat", vat - 0.11), ("vat", vat + 0.04), ("pension_level", 0.2), ("same_sex_rights", 1.0)] {
        e.world.country_mut(c).politics.capital = 100.0;
        let bill = act(&mut e, c, "politics.bill", json!({"title": k, "ops": [set(k, v)]})).data["bill"].clone();
        let list = ask(&e, c, "bills", json!({}));
        let row = list.as_array().unwrap().iter().find(|b| b["id"] == bill).unwrap().clone();
        let full = ask(&e, c, "bill", json!({"bill": bill}))["forecast"].clone();
        assert_eq!((&row["yes"], &row["needed"], &row["chance"]), (&full["yes"], &full["needed"], &full["chance"]), "{k}");
        let need = if full["veto"] == true { full["needed"].as_f64().unwrap().max(full["override_needed"].as_f64().unwrap()) } else { full["needed"].as_f64().unwrap() };
        let gap = (full["yes"].as_f64().unwrap() - need).abs() / e.world.country(c).politics.seats_total as f64;
        let chance = full["chance"].as_f64().unwrap();
        if gap < 0.18 { assert!((0.01..=0.99).contains(&chance), "{k}: {chance} at a gap of {gap}"); }
    }
}

#[test]
fn negotiation_changes_the_result() {
    let c = id("POL");
    let run = |deal: bool| {
        let mut e = engine(2);
        play(&mut e, c);
        let p = &mut e.world.country_mut(c).politics;
        let partner = p.government.coalition[1..].iter().copied().max_by_key(|i| p.parties[*i as usize].seats).unwrap();
        p.parties[partner as usize].relation = -0.1;
        let v = |e: &Engine, k: &str| e.world.country(c).policy(data().policy(k));
        let mut found = None;
        for (k, sign) in [("corporate_tax", 1.0), ("corporate_tax", -1.0), ("same_sex_rights", 1.0), ("wealth_tax", 1.0), ("immigration", 1.0), ("tuition_fees", 1.0)] {
            for n in 1..20 {
                let op = set(k, v(&e, k) + sign * n as f64 * if k.ends_with("tax") { 0.01 } else { 0.05 });
                let f = ask(&e, c, "forecast", json!({"ops": [op]}));
                let (yes, need) = (f["forecast"]["yes"].as_i64().unwrap(), f["forecast"]["needed"].as_i64().unwrap());
                if yes < need - 8 && yes > need - 90 { found = Some(op); break; }
            }
            if found.is_some() { break; }
        }
        let op = found.expect("a bill on the edge of a majority");
        let o = act(&mut e, c, "politics.bill", json!({"title": "Disputed", "ops": [op]}));
        let bill = o.data["bill"].clone();
        if deal {
            for i in 0..e.world.country(c).politics.parties.len() {
                let who = EntityRef::Party(c, i as u8);
                let offer = ask(&e, c, "offer", json!({"bill": bill, "party": who}));
                if offer.is_null() { continue; }
                let out = act(&mut e, c, "politics.negotiate", offer["params"].clone());
                assert_eq!(out.key, "result.politics.offer_accepted");
                if ask(&e, c, "bill", json!({"bill": bill}))["forecast"]["passes"].as_bool().unwrap() { break; }
            }
            assert!(!e.world.country(c).politics.pledges.iter().filter(|x| x.to.is_some()).collect::<Vec<_>>().is_empty());
        }
        e.step_month(&[]);
        e.step_month(&[]);
        let n = bill.as_u64().unwrap() as u32;
        e.world.country(c).politics.bills.iter().find(|b| b.id == n).unwrap().stage
    };
    assert_eq!(run(false), BillStage::Rejected);
    assert_eq!(run(true), BillStage::Passed);
}

#[test]
fn broken_promise_costs_trust() {
    let mut e = engine(3);
    let c = id("DEU");
    let date = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    let i = (0..p.parties.len()).find(|i| !p.governing(*i as u8) && p.parties[*i].seats > 0).unwrap();
    let before = p.parties[i].relation;
    p.pledges.push(Pledge { to: Some(i as u8), who: None, what: PledgeKind::Law { ops: vec![set("wealth_tax", 0.04)] }, made: date, due: date, kept: None });
    let office = p.portfolio.iter().find(|x| x.1 != i as u8 && x.0 == Office::Finance).unwrap().0;
    p.pledges.push(Pledge { to: Some(i as u8), who: None, what: PledgeKind::Office { office }, made: date, due: date, kept: None });
    e.step_month(&[]);
    assert!(e.world.country(c).politics.parties[i].relation < before - 0.2);
    assert_eq!(events(&e, c, "pledge_broken"), 1);
    let news = e.world.events.iter().find(|x| x.key == "politics.pledge_broken" && x.countries.contains(&c)).unwrap();
    let d = data();
    let what = news.args["what"].as_str().unwrap();
    assert!(what.contains(d.text("pl", "office.finance")) && what.len() > 40, "{what}");
}

#[test]
fn discontent_moves_power_at_elections() {
    let c = id("DEU");
    let run = |approval: f64| {
        let mut e = engine(4);
        let soon = e.world.date.plus(12);
        e.world.country_mut(c).politics.next_election = Some(soon);
        let lead = e.world.country(c).politics.government.coalition[0];
        mood(&mut e, c, approval, if approval < 0.3 { 0.3 } else { 0.03 });
        years(&mut e, 2);
        let p = &e.world.country(c).politics;
        (p.elections[0].votes[lead as usize], p.forming.is_none() && p.government.coalition[0] == lead, p.past.len())
    };
    let (happy, angry) = (run(0.68), run(0.15));
    println!("contented {happy:?} furious {angry:?}");
    assert!(happy.0 > angry.0 * 1.5);
    assert!(happy.1 && !angry.1, "a change of power depends on the mood");
    assert!(angry.2 >= 1);
}

#[test]
fn coalition_breaks_and_country_goes_on() {
    let mut e = engine(5);
    let c = id("POL");
    play(&mut e, c);
    let programme = e.world.country(c).politics.government.promises.clone();
    for i in e.world.country(c).politics.government.coalition.clone().into_iter().skip(1) { e.world.country_mut(c).politics.parties[i as usize].relation = -0.8; }
    e.step_month(&[]);
    assert!(events(&e, c, "coalition_exit") >= 1);
    years(&mut e, 1);
    let co = e.world.country(c);
    assert!(events(&e, c, "government_fall") + events(&e, c, "government_new") >= 1, "a minority without support does not survive");
    let old = co.politics.past.first().expect("previous government");
    assert!(old.score.is_some_and(|s| (0.0..=100.0).contains(&s)) && old.grades.len() >= 6);
    assert_eq!(co.controller, Controller::Player { player: 1 });
    assert!(co.politics.government.since > old.since && !co.politics.government.coalition.is_empty());
    assert!(!co.politics.pledges.is_empty() || co.politics.government.promises != programme);
}

#[test]
fn coup_needs_alienated_army_and_services() {
    let c = id("EGY");
    let run = |bad: bool| {
        let mut e = engine(6);
        if bad {
            let co = e.world.country_mut(c);
            co.politics.pillars = [0.12, 0.15, 0.4, 0.4];
            co.politics.legitimacy = 0.3;
            mood(&mut e, c, 0.25, 0.2);
        }
        years(&mut e, 5);
        (events(&e, c, "coup"), e.world.country(c).politics.regime, e.world.country(c).politics.coup_risk)
    };
    let (bad, calm) = (run(true), run(false));
    println!("{bad:?} {calm:?}");
    assert!(bad.0 >= 1);
    assert_eq!(calm.0, 0);
    assert!(calm.2 < 0.1);
}

#[test]
fn cutting_the_army_turns_it_against_the_state() {
    let c = id("EGY");
    let mut e = engine(7);
    e.step_month(&[]);
    let before = e.world.country(c).politics.pillars;
    let p = data().policy("spend_military");
    let co = e.world.country_mut(c);
    co.policies[p.i()] *= 0.3;
    years(&mut e, 1);
    let co = e.world.country(c);
    assert!(co.politics.pillars[0] < before[0] - 0.2, "{before:?} {:?}", co.politics.pillars);
    assert!((co.politics.pillars[2] - before[2]).abs() < 0.1);
    assert!(co.explain.sum("pillar.army", 12).iter().any(|x| x.key == "why.pillar.military_budget" && x.value < -0.2));
}

#[test]
fn a_miserable_but_cowed_autocracy_simmers_without_boiling_over() {
    let c = id("BLR");
    let mut e = engine(8);
    mood(&mut e, c, 0.1, 0.1);
    for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.fear = 0.3; }
    years(&mut e, 4);
    let p = &e.world.country(c).politics;
    assert_eq!(events(&e, c, "revolution") + events(&e, c, "crackdown") + events(&e, c, "coup"), 0, "revolt {:.2}", p.revolt);
    assert!(p.revolt > 0.15 && p.revolt < 0.9, "revolt {:.2}", p.revolt);
}

#[test]
fn when_the_regime_cannot_hold_the_army_or_the_street_takes_over() {
    let c = id("BLR");
    let fall = |army: f64, street: f64| {
        let mut e = engine(8);
        let co = e.world.country_mut(c);
        co.politics.pillars = [0.3, 0.3, 0.5, 0.5];
        co.politics.pillar_power[0] = army;
        co.politics.legitimacy = 0.1;
        co.politics.revolt = 0.9;
        let ruling = co.politics.government.coalition.clone();
        for (i, q) in co.politics.parties.iter_mut().enumerate() { if !ruling.contains(&(i as u8)) { q.polls = street; q.cells = 0.0; } }
        for r in &mut co.regions { r.unrest = 0.9; }
        mood(&mut e, c, 0.0, 0.8);
        for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.fear = 0.0; }
        for _ in 0..12 { e.step_month(&[]); if events(&e, c, "revolution") + events(&e, c, "coup") > 0 { break; } }
        (events(&e, c, "coup"), events(&e, c, "revolution"), e.world.country(c).politics.regime)
    };
    let (coups, revolutions, regime) = fall(0.95, 0.0);
    assert!(coups == 1 && revolutions == 0 && regime == Regime::Junta, "strong army: {coups} {revolutions} {regime:?}");
    let (coups, revolutions, regime) = fall(0.1, 0.9);
    assert!(coups == 0 && revolutions == 1 && regime != Regime::Junta, "weak army: {coups} {revolutions} {regime:?}");
}

#[test]
fn revolution_when_people_and_soldiers_have_enough() {
    let c = id("BLR");
    let mut e = engine(8);
    let co = e.world.country_mut(c);
    co.politics.pillars = [0.48, 0.5, 0.5, 0.5];
    co.politics.legitimacy = 0.2;
    mood(&mut e, c, 0.05, 0.6);
    for g in e.world.country_mut(c).regions.iter_mut().flat_map(|r| &mut r.groups) { g.fear = 0.0; }
    years(&mut e, 4);
    let n = events(&e, c, "revolution") + events(&e, c, "crackdown") + events(&e, c, "coup");
    assert!(n >= 1);
    assert!(events(&e, c, "revolution") <= 3, "new rulers get a credit of trust");
}

#[test]
fn rigging_saves_votes_and_ruins_legitimacy() {
    let c = id("SRB");
    let run = |rig: bool| {
        let mut e = engine(9);
        play(&mut e, c);
        let d = data();
        let now = e.world.date;
        let co = e.world.country_mut(c);
        co.politics.next_election = Some(now);
        co.policies[d.policy("election_fairness").i()] = 0.55;
        co.services.points = 100.0;
        mood(&mut e, c, 0.25, 0.1);
        if rig { act(&mut e, c, "politics.rig", json!({"scale": 0.3})); }
        e.step_month(&[]);
        let p = &e.world.country(c).politics;
        (p.elections.iter().find(|x| x.kind == ElectionKind::Parliament).unwrap().fraud, p.legitimacy)
    };
    let (clean, dirty) = (run(false), run(true));
    println!("{clean:?} {dirty:?}");
    assert!(dirty.0 > clean.0 + 0.03 && dirty.1 < clean.1 - 0.02);
}

#[test]
fn law_can_be_undone() {
    let mut e = engine(10);
    let c = id("FRA");
    play(&mut e, c);
    let before = e.world.country(c).policies.clone();
    let o = act(&mut e, c, "politics.decree", json!({"title": "Controls", "ops": [set("audit_large", 0.9), {"op": "embargo", "country": "BRA", "on": true, "good": null}]}));
    assert!(e.world.country(c).policies != before && e.world.country(c).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, .. } if country == "BRA")));
    act(&mut e, c, "politics.repeal", json!({"law": o.data["law"]}));
    assert_eq!(e.world.country(c).policies, before);
    assert!(!e.world.country(c).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, .. } if country == "BRA")));
}

#[test]
fn decree_bypassing_parliament_depends_on_regime() {
    let mut e = engine(11);
    let op = json!({"title": "VAT", "ops": [set("vat", 0.3)]});
    assert!(e.execute(Command::new(id("DEU"), Source::Player, "politics.decree", op.clone())).is_err());
    let c = id("SAU");
    play(&mut e, c);
    let before = e.world.country(c).politics.legitimacy;
    act(&mut e, c, "politics.decree", op);
    assert!(e.world.country(c).politics.legitimacy < before);
}

fn person(e: &mut Engine, c: CountryId, party: u8, views: Views, f: impl FnOnce(&mut Person)) -> PersonId {
    let id = PersonId(e.world.people.len() as u32);
    let mut p = Person { id, country: c, first: "Anna".into(), last: format!("Test{}", id.0), female: true, born: 1975, face: 0, roles: vec![Role::Mp, Role::Politician], office: None, party: Some(party), employer: None, region: None, status: LifeStatus::Active, views,
        traits: Traits { ambition: 0.5, courage: 0.5, greed: 0.5, integrity: 0.5, loyalty: 0.5, cunning: 0.5, empathy: 0.5, aggression: 0.3, competence: 0.6 }, opinion: Default::default(), memories: vec![], secrets: vec![], family: vec![], influence: 0.8, wealth: 1.0, stress: 0.0, fear: 0.0, health: 1.0, goal: String::new(), last_act: None, vitals: Default::default(), fortune: Default::default(), backbench: false, served: false, skills: None };
    f(&mut p);
    e.world.people.push(p);
    id
}

#[test]
fn members_deviate_for_their_own_reasons() {
    let mut e = engine(12);
    let c = id("POL");
    play(&mut e, c);
    let p = &e.world.country(c).politics;
    let foe = (0..p.parties.len()).filter(|i| !p.governing(*i as u8)).max_by_key(|i| p.parties[*i].seats).unwrap() as u8;
    let views = p.parties[foe as usize].views;
    let who = person(&mut e, c, foe, views, |x| x.traits.loyalty = 0.1);
    let ops = json!([set("same_sex_rights", 0.8)]);
    let rebels = |e: &Engine| ask(e, c, "forecast", json!({"ops": ops}))["forecast"]["rebels"].as_array().unwrap().iter().filter(|r| r["person"]["id"] == json!(who)).cloned().collect::<Vec<_>>();
    assert!(rebels(&e).is_empty());
    let since = e.world.date;
    e.world.ties.add(Tie { from: EntityRef::Person(who), to: EntityRef::Country(c), kind: TieKind::Leverage, strength: 1.0, since, hidden: true, known_to: vec![c] });
    let r = rebels(&e);
    assert!(r.len() == 1 && r[0]["yes"] == json!(true), "{r:?}");
}

#[test]
fn people_fill_offices_and_can_be_dismissed() {
    let mut e = engine(13);
    let c = id("ITA");
    play(&mut e, c);
    let p = &e.world.country(c).politics;
    let (lead, views) = (p.government.coalition[0], p.parties[p.government.coalition[0] as usize].views);
    let all: Vec<PersonId> = (0..14).map(|_| person(&mut e, c, lead, views, |_| {})).collect();
    let general = person(&mut e, c, lead, views, |x| x.roles = vec![Role::Officer]);
    e.step_month(&[]);
    let p = &e.world.country(c).politics;
    assert_eq!(p.holder(Office::ArmyChief), Some(general));
    let fin = p.holder(Office::Finance).expect("finance minister");
    assert!(all.contains(&fin) && e.world.person(fin).office == Some(Office::Finance));
    act(&mut e, c, "politics.dismiss", json!({"office": "finance"}));
    assert!(e.world.country(c).politics.holder(Office::Finance) != Some(fin) && e.world.person(fin).office != Some(Office::Finance));
}

#[test]
fn old_ruler_dies_and_power_passes_on() {
    let mut e = engine(14);
    let c = id("SAU");
    let r = e.world.country_mut(c).politics.ruler.as_mut().unwrap();
    r.born = 1900;
    let heir = r.heir.as_ref().unwrap().name.clone();
    years(&mut e, 2);
    let p = &e.world.country(c).politics;
    assert_eq!(p.ruler.as_ref().unwrap().name, heir);
    assert_eq!(p.past.first().unwrap().fall.as_deref(), Some("succession"));
    assert_eq!(p.regime, Regime::AbsoluteMonarchy);
}

#[test]
fn a_delegated_field_brings_only_its_own_laws() {
    let mut e = engine(15);
    let c = id("ESP");
    play(&mut e, c);
    act(&mut e, c, "politics.delegate", json!({"domain": "society", "on": true}));
    act(&mut e, c, "politics.delegate", json!({"domain": "security", "on": true}));
    let b = &e.world.country(c).politics.cabinet;
    assert_eq!((b.rein("interior"), b.rein("finance")), (Rein::Run, Rein::Mine));
    let mut laws = 0;
    for _ in 0..12 {
        years(&mut e, 1);
        for x in e.candidates(c).iter().filter(|x| matches!(x.action.as_str(), "politics.bill" | "politics.decree")) {
            let ops: Vec<LawOp> = x.params["ops"].as_array().expect("ops").iter().map(|v| ni_politics::parse_op(v).expect("op")).collect();
            assert_eq!(ni_politics::desk(&data(), &ops), Office::Interior, "{ops:?}");
            laws += 1;
        }
    }
    assert!(laws > 0);
}

#[test]
fn draft_from_plain_text() {
    let e = engine(16);
    let c = id("POL");
    let v = ask(&e, c, "draft", json!({"text": "Podnieś podatek dla bogatych do 45%, zakaz aborcji oraz zbuduj statek na Marsa"}));
    assert_eq!(v["ops"], json!([set("income_tax_high", 0.45), set("abortion_access", 0.0)]));
    assert_eq!(v["unsupported"].as_array().unwrap().len(), 1);
    assert_eq!(v["changes"].as_array().unwrap().len(), 2);
}

#[test]
fn others_do_not_see_plots() {
    let e = engine(17);
    let (a, b) = (id("POL"), id("RUS"));
    let v = Viewer { country: Some(a), omniscient: false };
    assert!(e.query(v, "politics.pillars", &json!({"country": "RUS"})).is_err());
    let g = e.query(v, "politics.government", &json!({"country": "RUS"})).unwrap();
    assert!(g["capital"].is_null() && g["leader"]["name"].as_str().is_some_and(|x| !x.is_empty()));
    assert!(e.query(Viewer { country: Some(b), omniscient: false }, "politics.pillars", &json!({})).is_ok());
}

#[test]
fn every_text_exists_and_runs_repeat() {
    let run = || { let mut e = engine(18); for c in ["VEN", "THA", "IRN", "SDN", "KAZ"] { let c = id(c); mood(&mut e, c, 0.12, 0.5); e.world.country_mut(c).politics.pillars = [0.2; 4]; } years(&mut e, 8); e };
    let (a, b) = (run(), run());
    assert_eq!(a.fingerprint(), b.fingerprint());
    let d = data();
    let mut missing = std::collections::BTreeSet::new();
    let mut need = |k: &str| if !d.has_text(k) { missing.insert(k.to_string()); };
    let args = |a: &Args, need: &mut dyn FnMut(&str)| for v in a.values() { if let Some(k) = v.as_str().and_then(|s| s.strip_prefix('#')) { need(k); } };
    for x in &a.world.events { need(&format!("event.{}.title", x.key)); need(&format!("event.{}.body", x.key)); args(&x.args, &mut need); }
    for x in &a.world.causes { need(&x.key); args(&x.args, &mut need); }
    for c in &a.world.countries { for m in &c.explain.past { for p in m.values().flatten() { need(&p.key); } } }
    for x in a.actions() { need(&format!("action.{}", x.id)); need(&format!("action.{}.desc", x.id)); }
    for o in Office::ALL { need(&format!("office.{}", o.id())); }
    for r in ni_politics::laws::REGIMES { need(&format!("regime.{}", ni_politics::laws::regime_id(r))); }
    for p in &d.policies { need(&format!("domain.{}", p.domain)); }
    for src in [include_str!("../src/actions.rs"), include_str!("../src/moves.rs"), include_str!("../src/parties.rs"), include_str!("../src/appeal.rs"), include_str!("../src/agenda.rs"), include_str!("../src/elections.rs"), include_str!("../src/government.rs"), include_str!("../src/laws.rs"), include_str!("../src/lib.rs"), include_str!("../src/reform.rs"), include_str!("../src/query.rs"), include_str!("../src/parliament.rs"), include_str!("../src/power.rs"), include_str!("../src/query.rs")] {
        for s in src.split('"').skip(1).step_by(2) {
            let known = ["why.", "cause.", "law.", "result.", "pledge.", "election.", "assessment.", "memory.", "party.kind."].iter().any(|p| s.starts_with(p));
            if known && !s.contains(['{', ' ']) && !s.ends_with('.') { need(s); }
            if let Some(k) = s.strip_prefix("politics.").filter(|k| src.contains(&format!("Event::new(\"politics.{k}\""))) { need(&format!("event.politics.{k}.title")); need(&format!("event.politics.{k}.body")); }
        }
        for s in src.split("warn(&mut p, \"").skip(1) { need(&format!("warn.politics.{}", s.split('"').next().unwrap())); }
        for s in src.split("done(w, c, \"").skip(1) { need(&format!("result.politics.{}", s.split('"').next().unwrap())); }
    }
    assert!(missing.is_empty(), "missing texts: {missing:?}");
    for x in &a.world.events { let t = a.world.render(&d, "pl", &format!("event.{}.body", x.key), &x.args); assert!(!t.contains('{'), "{t}"); }
}

#[test]
fn save_keeps_everything() {
    let mut e = engine(19);
    years(&mut e, 1);
    let mut f = Engine::load(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), &e.save().unwrap()).unwrap();
    years(&mut e, 1);
    years(&mut f, 1);
    assert_eq!(e.fingerprint(), f.fingerprint());
}

#[test]
#[ignore]
fn report() {
    let mut e = engine(20);
    e.paranoid = false;
    let t = std::time::Instant::now();
    years(&mut e, 1);
    println!("year: {:?}", t.elapsed());
    years(&mut e, 9);
    println!("10 years: {:?}", t.elapsed());
    let mut n = std::collections::BTreeMap::new();
    for x in &e.world.events { *n.entry(x.key.clone()).or_insert(0) += 1; }
    println!("{n:?}");
    for c in &e.world.countries { if c.full() { let p = &c.politics; println!("{} {:?} {}/{} app {:.2} stab {:.2} leg {:.2} coup {:.3} revolt {:.2} cap {:.0}+{:.1} governments {} coalition {:?} laws {} elections {:?} pil {:.2?}", c.iso3, p.regime, p.coalition_seats(), p.seats_total, p.approval, p.stability, p.legitimacy, p.coup_risk, p.revolt, p.capital, p.capital_gain, p.past.len(), p.government.coalition.iter().map(|i| p.parties[*i as usize].short.as_str()).collect::<Vec<_>>(), p.laws.len(), p.elections.iter().map(|x| format!("{:.0}%", x.fraud * 100.0)).collect::<Vec<_>>(), p.pillars); } }
}

const HOSTS: [&str; 16] = ["DEU", "GBR", "FRA", "ITA", "ESP", "NLD", "BEL", "CHE", "AUT", "SWE", "NOR", "DNK", "IRL", "CAN", "AUS", "NZL"];
fn door_bills(seed: u64, issue: &str, levers: &[&str], set_up: impl Fn(&mut Country)) -> Vec<(String, String, f64)> {
    let mut e = engine(seed);
    let mut found = vec![];
    for _ in 0..4 {
        for k in HOSTS { set_up(e.world.country_mut(id(k))); }
        for k in HOSTS {
            for x in e.candidates(id(k)).iter().filter(|x| x.params["ops"].is_array() && format!("{:?}", x.args).contains(issue)) {
                let ops: Vec<LawOp> = serde_json::from_value(x.params["ops"].clone()).unwrap();
                for op in &ops { if let LawOp::SetPolicy { policy, value } = op { if levers.contains(&policy.as_str()) { found.push((k.to_string(), policy.clone(), value - e.world.country(id(k)).enacted(&data(), data().policy(policy)))); } } }
            }
        }
        e.step_month(&[]);
    }
    found
}
fn worries(c: &mut Country, about: f64) {
    c.society.issues.retain(|x| x.0 != "issue.migration");
    if about > 0.0 { c.society.issues.insert(0, ("issue.migration".into(), about)); }
}

#[test]
fn a_wave_of_newcomers_brings_barriers_and_silences_the_case_for_workers() {
    let run = |about: f64| {
        let set_up = move |c: &mut Country| { c.society.folk.door.case = 0.3; worries(c, about); };
        (door_bills(9, "issue.hands", &["immigration"], set_up), door_bills(9, "issue.migration", &["immigration", "border_control"], set_up))
    };
    let (calm, wave) = (run(0.0), run(0.4));
    println!("proposals to open for want of workers and to put up barriers: {} and {} in calm, {} and {} under a wave of newcomers", calm.0.len(), calm.1.len(), wave.0.len(), wave.1.len());
    let cuts = wave.1.iter().filter(|x| x.1 == "immigration").count();
    println!("of the {} barriers {cuts} cut immigration itself and {} tighten the border", wave.1.len(), wave.1.len() - cuts);
    assert!(!calm.0.is_empty() && calm.1.is_empty(), "{calm:?}");
    assert!(wave.0.is_empty(), "{:?}", wave.0);
    assert!(wave.1.len() >= 3 && wave.1.iter().all(|x| if x.1 == "immigration" { x.2 < 0.0 } else { x.2 > 0.0 }), "{:?}", wave.1);
}

#[test]
fn a_party_of_owners_brings_the_case_for_workers_from_abroad_sooner_than_a_party_of_workers() {
    let run = |with_owners: bool| door_bills(9, "issue.hands", &["immigration"], move |c| {
        c.society.folk.door.case = 0.04;
        worries(c, 0.0);
        let Some(lead) = ni_politics::lead(&c.politics) else { return };
        let owners = GroupKind::Entrepreneurs.i();
        for r in &mut c.regions { for (k, g) in r.groups.iter_mut().enumerate() { if let Some(x) = g.party_support.get_mut(lead as usize) { *x = if (k == owners) == with_owners { 0.6 } else { 0.05 }; } } }
    }).len();
    let (owners, workers) = (run(true), run(false));
    println!("the same small shortage: {owners} proposals to open from cabinets of owners, {workers} from the others");
    assert!(owners >= 1 && workers == 0, "{owners} {workers}");
}

#[test]
fn a_programme_on_immigration_answers_to_the_voters_and_the_employers_of_the_party() {
    use ni_politics::manifesto::{stance, wanted};
    let d = data();
    let p = d.policy("immigration").i();
    for k in ["DEU", "NLD", "SWE", "CAN"] {
        let mut e = engine(9);
        e.step_month(&[]);
        let c = e.world.country_mut(id(k));
        c.society.folk.door = Default::default();
        let lead = ni_politics::lead(&c.politics).unwrap();
        let mut views = c.politics.center;
        views[3] += 0.5;
        let set = |c: &mut Country, nation: f64| { let v = c.politics.center[3] + nation; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.views = c.politics.center; g.views[3] = v; } };
        set(c, 0.5);
        let alike = stance(c, &d, p, &views, lead);
        set(c, -0.2);
        let apart = stance(c, &d, p, &views, lead);
        c.society.folk.door.case = 0.4;
        let short = stance(c, &d, p, &views, lead);
        c.society.folk.door.case = 0.0;
        c.society.folk.door.worry = 0.15;
        let wave = stance(c, &d, p, &views, lead);
        println!("{k}: own {:.3}; wanted with voters alike {:.3}, more open voters {:.3}, with a shortage {:.3}, with a wave {:.3}", alike.own, alike.level, apart.level, short.level, wave.level);
        assert!((alike.level - alike.own).abs() < 1e-9 && apart.level > alike.level && short.level > apart.level && wave.level < apart.level);
        let other = d.policy("spend_health");
        assert_eq!(wanted(c, &d, other.i(), &views, Some(lead)), wanted(c, &d, other.i(), &views, None));
        c.politics.regime = Regime::Autocracy;
        assert_eq!(wanted(c, &d, p, &views, Some(lead)), alike.own);
    }
}

#[test]
fn a_shortage_of_workers_brings_opening_the_door_to_the_agenda_and_no_shortage_does_not() {
    let run = |case: f64| {
        let found = door_bills(9, "issue.hands", &["immigration"], move |c| { c.society.folk.door.case = case; worries(c, 0.0); });
        assert!(found.iter().all(|x| x.2 > 0.0), "{found:?}");
        found.len()
    };
    let (none, short) = (run(0.0), run(0.5));
    println!("proposals to open the door in sixteen states over four months: {none} without a shortage, {short} with one");
    assert!(none == 0 && short >= 3, "{none} {short}");
}

#[test]
fn a_strong_ruler_uses_the_parliament_that_obeys_him() {
    let run = |k: &str, sits: bool| {
        let mut e = engine(18);
        let c = id(k);
        let (mut decrees, mut bills) = (0, 0);
        for _ in 0..12 {
            if !sits { let p = &mut e.world.country_mut(c).politics; p.seats_total = 0; for q in &mut p.parties { q.seats = 0; } }
            for x in e.candidates(c) {
                if x.action == "politics.bill" { bills += 1; }
                if x.action != "politics.decree" { continue; }
                let ops: Vec<LawOp> = x.params["ops"].as_array().expect("ops").iter().map(|v| ni_politics::parse_op(v).expect("op")).collect();
                if ni_politics::laws::decree_cost(e.world.country(c), &data(), e.world.date, &ops).is_some_and(|x| x > 0.0) { decrees += 1; }
            }
            e.step_month(&[]);
        }
        (decrees, bills)
    };
    for k in ["RUS", "TUR"] {
        let (decrees, bills) = run(k, true);
        assert!(decrees == 0 && bills > 0, "{k}: {decrees} decrees in place of a law, {bills} bills");
    }
    for (k, sits) in [("RUS", false), ("SAU", true)] {
        let (decrees, bills) = run(k, sits);
        assert!(decrees > 0 && bills == 0, "{k} without a parliament that makes law: {decrees} decrees, {bills} bills");
    }
}

fn war(e: &mut Engine, by: CountryId, on: CountryId) {
    let since = e.world.date;
    e.world.wars.push(War { name: "trial".into(), attackers: vec![by], defenders: vec![on], since, until: None, goal: String::new(), targets: vec![], score: 0.0, exhaustion: [0.0; 2], losses: [0.0; 2], civilian: 0.0, cause: CauseId(0), front: vec![], outcome: None, ask: None });
}

#[test]
fn stability_falls_with_the_dead_of_a_war_at_home_and_comes_back_with_the_peace() {
    let k = ni_politics::rules::rules(&data()).stability.war[0];
    for iso in ["KEN", "PER", "EGY"] {
        let c = id(iso);
        let run = |dead: f64| {
            let mut e = engine(4);
            e.step_month(&[]);
            let n = dead * e.world.country(c).population() / 1000.0;
            e.world.conflict.movements.push(Movement { id: 9000, name: "Trial|Trial".into(), home: c, phase: Course::War, recent: [n, 0.0, 0.0], ..Default::default() });
            for _ in 0..12 { e.step_month(&[]); }
            let war = e.world.country(c).politics.stability;
            e.world.conflict.movements.retain(|m| m.id != 9000);
            for _ in 0..18 { e.step_month(&[]); }
            (war, e.world.country(c).politics.stability)
        };
        let (calm, war) = (run(0.0), run(100.0));
        let due = k * 101f64.ln();
        println!("{iso}: {:.3} without, {:.3} with 100 killed a year for a million people (the record: {due:.3}); eighteen months after the peace {:.3} and {:.3}", calm.0, war.0, calm.1, war.1);
        assert!((calm.0 - war.0 - due).abs() < 0.3 * due, "{iso}: the war takes something else than the record says");
        assert!((calm.1 - war.1).abs() < 0.1 * due, "{iso}: the war is over and still weighs");
    }
}

#[test]
fn the_emergency_ends_with_the_war_and_the_vote_it_held_back_follows() {
    let run = |peace: bool| {
        let mut e = engine(4);
        e.step_month(&[]);
        let (c, foe) = (id("POL"), id("BLR"));
        war(&mut e, foe, c);
        e.world.country_mut(c).regions[0].occupied_by = Some(foe);
        e.step_month(&[]);
        let due = e.world.date.plus(1);
        e.world.country_mut(c).politics.next_election = Some(due);
        for _ in 0..3 { e.step_month(&[]); }
        assert_eq!(events(&e, c, "election_postponed"), 1);
        let today = e.world.date;
        if peace { for x in &mut e.world.wars { x.until = x.until.or(Some(today)); } }
        e.step_month(&[]);
        let p = &e.world.country(c).politics;
        let found = (p.emergency.is_some(), events(&e, c, "emergency_over"), p.next_election.unwrap().months_since(today));
        for _ in 0..8 { e.step_month(&[]); }
        (found, events(&e, c, "election_postponed"), e.world.country(c).politics.elections.iter().any(|x| x.date > today && x.kind == ElectionKind::Parliament))
    };
    let (war, peace) = (run(false), run(true));
    println!("the war goes on {war:?}, peace {peace:?}");
    assert!(war.0.0 && war.0.1 == 0 && !war.2);
    assert_eq!(peace, ((false, 1, 6), 1, true));
}

#[test]
fn defence_falls_as_fast_as_the_army_goes_home() {
    let cut = |home: f64| {
        let mut e = engine(4);
        let c = id("PER");
        let p = data().policy("spend_military");
        let n = e.world.countries.len();
        e.world.country_mut(c).policies[p.i()] = 0.3;
        let men = 100_000.0;
        e.world.diplomacy.guards.resize_with(n, Guard::default);
        e.world.diplomacy.guards[c.i()] = Guard { want: 0.02, usual: 0.02, last: 0.3, falling: true, army: Some([0.3, men]), ..Default::default() };
        e.world.country_mut(c).military.personnel = men * (1.0 - home);
        ni_politics::defence(&data(), &e.world, c).map(|(op, _)| if let LawOp::SetPolicy { value, .. } = op { value } else { 0.0 }).unwrap()
    };
    let (still, half, gone) = (cut(0.0), cut(0.5), cut(0.99));
    println!("a law on defence with the army whole {still}, half of it home {half}, all of it home {gone}");
    assert!((still - 0.225).abs() < 1e-3 && (half - 0.15).abs() < 1e-3 && (gone - 0.02).abs() < 1e-3);
}

#[test]
fn a_state_invaded_during_the_game_declares_an_emergency() {
    let run = |attacked: bool, played: bool, taken: bool| {
        let mut e = engine(4);
        e.step_month(&[]);
        let (c, foe) = (id("POL"), id("BLR"));
        if played { play(&mut e, c); }
        if attacked { war(&mut e, foe, c); } else { war(&mut e, c, foe); }
        if taken { e.world.country_mut(c).regions[0].occupied_by = Some(foe); }
        e.step_month(&[]);
        (e.world.country(c).politics.emergency.is_some(), events(&e, c, "emergency"))
    };
    assert_eq!(run(true, false, true), (true, 1), "an invaded state goes on as in peace");
    assert_eq!(run(true, false, false), (false, 0), "nobody has crossed the border yet");
    assert_eq!(run(false, false, true), (false, 0), "the one who attacks is not invaded");
    assert_eq!(run(true, true, true), (false, 0), "a player who keeps the office of the interior decides himself");
}

#[test]
fn a_party_that_spends_too_much_on_the_police_cuts_it_and_does_not_sell_it() {
    let mut e = engine(1);
    let d = data();
    let p = d.policy("spend_police");
    let handed = &ni_politics::rules::rules(&d).agenda.handed;
    let (mut cut, mut sold, mut other) = (0, vec![], 0);
    let ids: Vec<CountryId> = e.world.countries.iter().filter(|c| c.full()).map(|c| c.id).collect();
    for c in ids {
        let was = e.world.country(c).policies[p.i()];
        e.world.country_mut(c).policies[p.i()] = (2.0 * was).min(d.policies[p.i()].max);
        for (i, q) in e.world.country(c).politics.parties.iter().enumerate().filter(|x| x.1.live()) {
            let heat = q.views.iter().map(|x| x.abs()).fold(0.0, f64::max);
            for o in ni_politics::ideas(&e.world, &d, c, &q.views, Some(i as u8), 0.6, None).iter().flat_map(|x| &x.ops) {
                match o {
                    LawOp::SetPolicy { policy, value } if policy == "spend_police" && *value < 2.0 * was => cut += 1,
                    LawOp::Institution { institution, provider: Some(Provider::Firms | Provider::Nonprofit), .. } => if handed.contains_key(institution) { let least = 0.6 + 0.4 * d.book.institution(institution).unwrap().essential; if heat <= least { sold.push(format!("{} {institution}", d.countries[c.i()].iso3)); } } else { other += 1; },
                    _ => {}
                }
            }
        }
    }
    println!("{cut} parties would cut the police, {other} would hand over another service, {} a power nobody hands over: {sold:?}", sold.len());
    assert!(cut > 20 && other > 0 && sold.is_empty());
}
