mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::{info::{book, facts}, *};
use std::collections::BTreeSet;

fn quiet(e: &mut Engine) {
    e.world.info.ready = true;
    ni_people::info::fit(&mut e.world, &data());
}
fn steady(e: &mut Engine, k: &str) {
    let c = e.world.country_mut(id(k));
    c.econ.m.inflation = 0.02;
    c.econ.m.unemployment = 0.045;
    c.econ.x.u_natural = 0.045;
    c.econ.m.growth = 0.02;
    c.econ.m.gini = 0.3;
    c.econ.x.trust_bank = 0.9;
    c.society.crime = 0.2;
}
fn mood(e: &mut Engine, k: &str, trust: f64, approval: f64, radical: f64, cohesion: f64) {
    let c = e.world.country_mut(id(k));
    c.society.trust = trust;
    c.society.cohesion = cohesion;
    for r in &mut c.regions { for (i, g) in r.groups.iter_mut().enumerate() { g.approval = approval; g.radicalism = radical; if cohesion < 0.4 { let s = if i % 2 == 0 { 0.5 } else { -0.5 }; g.views = [s, s, s, 0.4]; } else { g.views = [0.0; 4]; } } }
}
fn rule(e: &mut Engine, k: &str, policy: &str, x: f64) { let p = data().policy(policy); e.world.country_mut(id(k)).policies[p.i()] = x; }
fn story(e: &mut Engine, k: &str, kind: &str, truth: f64, hidden: Option<&str>) -> u32 {
    let c = id(k);
    let origin = hidden.map_or(E::Party(c, 0), |x| E::Country(id(x)));
    let theme = ni_people::info::rise::Theme { subject: E::Country(c), other: None, faith: None };
    ni_people::info::rise::born(&mut e.world, ni_people::info::rise::Birth { kind: kind.into(), home: c, theme, truth, origin, hidden: hidden.is_some(), claim: 0.6, event: None, against: None, denial: false }, ni_people::rules::rules(&e.data))
}
fn reach(e: &Engine, n: u32, k: &str) -> f64 { e.world.info.find(n).and_then(|n| n.spot(id(k))).map_or(0.0, |s| s.reach) }
fn peak(e: &mut Engine, n: u32, k: &str, months: usize) -> f64 { let mut top = reach(e, n, k); for _ in 0..months { e.step_month(&[]); top = top.max(reach(e, n, k)); } top }
fn covert(e: &mut Engine, from: &str, to: &str, story: u32, usual: f64, months: i32) -> u32 {
    let monthly = e.world.country(id(from)).econ.m.gdp * usual;
    let data = data();
    let (seed, tick) = (e.world.seed, 0);
    let ctx = Ctx { data: &data, seed, tick, systems: &[] };
    ni_people::info::moves::launch(&mut e.world, &ctx, ni_people::info::moves::Launch { actor: id(from), target: id(to), story, mode: "covert", monthly, months, op: None })
}

#[test]
fn blame_for_prices_needs_real_prices() {
    let run = |inflation: f64| { let mut e = engine(5); quiet(&mut e); for k in ["POL", "CZE"] { steady(&mut e, k); } e.world.country_mut(id("POL")).econ.m.inflation = inflation; let n = story(&mut e, "POL", "prices", if inflation > 0.1 { 0.9 } else { 0.05 }, None); peak(&mut e, n, "POL", 18) };
    let (dear, calm) = (run(0.17), run(0.02));
    println!("reach with high inflation {dear:.3}, with stable prices {calm:.3}");
    assert!(dear > 0.25, "{dear}");
    assert!(calm < 0.05 && dear > 5.0 * calm, "{dear} {calm}");
}

#[test]
fn a_groundless_foreign_campaign_depends_on_the_society_it_meets() {
    let stage = |seed: u64, open: bool| {
        let mut e = engine(seed);
        quiet(&mut e);
        steady(&mut e, "POL");
        mood(&mut e, "POL", if open { 0.75 } else { 0.22 }, if open { 0.6 } else { 0.3 }, if open { 0.03 } else { 0.35 }, if open { 0.85 } else { 0.25 });
        e.world.country_mut(id("POL")).society.education = if open { 0.85 } else { 0.5 };
        for (p, x) in [("press_freedom", if open { 0.95 } else { 0.45 }), ("state_media", if open { 0.1 } else { 0.6 }), ("media_transparency", if open { 0.8 } else { 0.1 })] { rule(&mut e, "POL", p, x); }
        for m in &mut e.world.country_mut(id("POL")).media { m.quality = if open { 0.85 } else { 0.35 }; m.independence = if open { 0.85 } else { 0.35 }; }
        let s = &mut e.world.country_mut(id("POL")).services;
        (s.counter, s.cyber) = if open { (0.8, 0.7) } else { (0.35, 0.3) };
        let n = story(&mut e, "POL", "stolen_election", 0.04, Some("RUS"));
        covert(&mut e, "RUS", "POL", n, 1.5e-6, 24);
        (e, n)
    };
    let (mut small, mut large, mut traced, mut tough, mut hazard) = (0.0, 0.0, 0, 0, [0.0; 2]);
    for seed in 1..=6 {
        let (mut a, n) = stage(seed, true);
        small += peak(&mut a, n, "POL", 14) / 6.0;
        hazard[0] += a.world.info.campaigns.iter().map(|c| c.hazard).sum::<f64>() / 6.0;
        traced += usize::from(a.world.info.campaigns.iter().any(|c| c.traced.is_some()));
        let (mut b, n) = stage(seed, false);
        large += peak(&mut b, n, "POL", 14) / 6.0;
        hazard[1] += b.world.info.campaigns.iter().map(|c| c.hazard).sum::<f64>() / 6.0;
        tough += usize::from(b.world.info.campaigns.iter().any(|c| c.traced.is_some()));
    }
    println!("reach {small:.3} in a trusting society, {large:.3} in a polarised one; traced {traced} and {tough} of 6, hazard {hazard:.2?}");
    assert!(small < 0.08, "{small}");
    assert!(large > 0.16 && large > 2.5 * small, "{large}");
    assert!(traced >= 4 && hazard[0] > 1.5 * hazard[1], "{traced} {tough} {hazard:?}");
}

#[test]
fn exposure_cuts_the_story_and_is_public() {
    let mut e = engine(8);
    quiet(&mut e);
    steady(&mut e, "POL");
    mood(&mut e, "POL", 0.22, 0.3, 0.35, 0.25);
    e.world.country_mut(id("POL")).society.education = 0.5;
    for m in &mut e.world.country_mut(id("POL")).media { m.quality = 0.35; m.independence = 0.35; }
    let n = story(&mut e, "POL", "stolen_election", 0.05, Some("RUS"));
    let c = covert(&mut e, "RUS", "POL", n, 3e-6, 40);
    for x in &mut e.world.info.campaigns { x.limit = 1e9; }
    peak(&mut e, n, "POL", 10);
    let before = reach(&e, n, "POL");
    assert!(before > 0.05, "{before}");
    rich(&mut e, id("POL"));
    let order = cmd(id("POL"), "people.info_expose", json!({"story": n}));
    assert!(e.preview(&order).is_err());
    let v = e.query(me(id("POL")), "people.narratives", &json!({})).unwrap();
    let seen = v["stories"].as_array().unwrap().iter().find(|x| x["id"] == json!(n)).unwrap().clone();
    assert_eq!(seen["origin"]["known"], json!(false));
    assert!(seen["origin"]["entity"].is_null() && !seen.to_string().contains(&E::Country(id("RUS")).to_string()));
    let i = e.world.info.campaigns.iter().position(|x| x.id == c).unwrap();
    ni_people::info::moves::trace(&mut e.world, i, ni_people::rules::rules(&data()));
    e.execute(order).unwrap();
    let after = reach(&e, n, "POL");
    assert!(after < 0.8 * before, "{before} {after}");
    assert!(e.world.info.unmasked.iter().any(|u| u.by == id("RUS") && u.against == id("POL")));
    assert!(e.world.events.iter().any(|x| x.key == "people.info_exposed" && x.visibility == Visibility::Public));
    let later = { for _ in 0..8 { e.step_month(&[]); } reach(&e, n, "POL") };
    assert!(later < after, "{after} {later}");
}

#[test]
fn a_silenced_truth_comes_back_stronger() {
    let run = |seed: u64, hush: bool| {
        let mut e = engine(seed);
        quiet(&mut e);
        steady(&mut e, "TUR");
        mood(&mut e, "TUR", 0.45, 0.42, 0.1, 0.55);
        rule(&mut e, "TUR", "press_freedom", 0.5);
        e.world.country_mut(id("TUR")).services.pressure.scandal = 0.9;
        let n = story(&mut e, "TUR", "corruption", 0.9, None);
        if let Some(s) = e.world.info.find_mut(n) { s.subject = E::Country(id("TUR")); s.spots[0].belief = [0.08; 10]; s.spots[0].reach = 0.08; }
        rich(&mut e, id("TUR"));
        if hush {
            e.execute(cmd(id("TUR"), "people.info_censor", json!({"tool": "platforms", "level": 1.0}))).unwrap();
            e.execute(cmd(id("TUR"), "people.info_censor", json!({"tool": "licence", "media": E::Media(id("TUR"), 1)}))).unwrap();
        }
        let (mut early, mut top, mut out) = (0.0, 0.0f64, None);
        let mut trust = 0.0;
        for m in 0..48 {
            e.world.country_mut(id("TUR")).services.pressure.scandal = 0.9 * 0.975f64.powi(m);
            e.step_month(&[]);
            if m == 4 { early = reach(&e, n, "TUR"); trust = e.world.info.sway(id("TUR")).unwrap().all(Feel::Trust); }
            if out.is_none() && e.world.events.iter().any(|x| x.key == "people.info_hush_out" && x.countries.contains(&id("TUR"))) { out = Some(m); }
            if out.is_some() || !hush { top = top.max(reach(&e, n, "TUR")); }
        }
        (early, top, out, trust)
    };
    let (mut early, mut late, mut trust) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    let mut n = 0.0;
    for seed in 1..=5 {
        let (a, b) = (run(seed, false), run(seed, true));
        println!("free {a:?}\nhushed {b:?}");
        early[0] += a.0; early[1] += b.0; trust[0] += a.3; trust[1] += b.3;
        if b.2.is_some() { late[0] += a.1; late[1] += b.1; n += 1.0; }
    }
    assert!(n >= 3.0, "the story stayed hidden");
    assert!(early[1] < 0.85 * early[0], "{early:?}");
    assert!(late[1] > late[0], "{late:?}");
    assert!(trust[1] < trust[0], "{trust:?}");
}

#[test]
fn stories_share_attention() {
    let mut e = engine(3);
    quiet(&mut e);
    let alone = { let mut e = engine(3); quiet(&mut e); steady(&mut e, "POL"); e.world.country_mut(id("POL")).econ.m.inflation = 0.2; let n = story(&mut e, "POL", "prices", 0.9, None); peak(&mut e, n, "POL", 14) };
    steady(&mut e, "POL");
    let c = e.world.country_mut(id("POL"));
    c.econ.m.inflation = 0.2;
    c.econ.m.unemployment = 0.25;
    c.society.crime = 0.8;
    c.econ.m.gini = 0.6;
    let n = story(&mut e, "POL", "prices", 0.9, None);
    story(&mut e, "POL", "jobs", 0.9, None);
    for _ in 0..14 {
        e.step_month(&[]);
        for g in 0..10 { let s: f64 = e.world.info.list.iter().filter_map(|n| n.spot(id("POL"))).map(|s| s.belief[g]).sum(); assert!(s <= rules::rules(&data()).spread.budget + 1e-6, "{s}"); }
    }
    let shared = e.world.info.find(n).and_then(|n| n.spot(id("POL"))).map_or(0.0, |s| s.peak);
    println!("alone {alone:.3}, against another strong story {shared:.3}");
    assert!(shared < 0.9 * alone, "{alone} {shared}");
}

#[test]
fn twenty_calm_years() {
    let mut e = engine(11);
    e.paranoid = false;
    let (mut most, mut kinds, mut worst) = (0, BTreeSet::new(), 0.0f64);
    let mut born = 0;
    let t = std::time::Instant::now();
    for m in 0..240 {
        e.step_month(&[]);
        most = most.max(e.world.info.list.len());
        born = born.max(e.world.info.next);
        for n in &e.world.info.list { kinds.insert(n.kind.clone()); }
        if m > 24 { for l in &e.world.info.lands { for f in Feel::ALL { worst = worst.max(l.sway.all(f).abs()); } } }
    }
    let spent: f64 = e.spent().iter().filter(|x| x.0.contains("people")).map(|x| x.1).sum();
    println!("at most {most} stories, {born} born, {} kinds, strongest pressure {worst:.3}, {:.1?}, people {spent:.0} ms", kinds.len(), t.elapsed());
    assert!(most < 197 * 12, "{most}");
    assert!(kinds.len() >= 8, "{kinds:?}");
    assert!(worst < 0.35, "{worst}");
    let ids: Vec<u32> = e.world.info.list.iter().map(|n| n.id).collect();
    assert!(ids.is_sorted());
    assert!(e.world.info.list.iter().any(|n| e.world.date.months_since(n.born) < 60));
    let old: Vec<u32> = e.world.info.list.iter().filter(|n| e.world.date.months_since(n.born) > 200).map(|n| n.id).collect();
    assert!(old.len() < e.world.info.list.len() / 2, "{} of {}", old.len(), e.world.info.list.len());
}

#[test]
fn the_same_seed_tells_the_same_stories_and_saves_load() {
    let run = || { let mut e = engine(21); for _ in 0..8 { e.step_month(&[]); } e };
    let (mut a, b) = (run(), run());
    assert_eq!(a.fingerprint(), b.fingerprint());
    let bytes = a.save().unwrap();
    let mut c = Engine::load(data(), systems(), Box::new(Idle), &bytes).unwrap();
    for _ in 0..4 { a.step_month(&[]); c.step_month(&[]); }
    assert_eq!(a.fingerprint(), c.fingerprint());
}

#[test]
fn an_old_save_without_the_new_policies_loads() {
    let mut e = engine(2);
    for c in &mut e.world.countries { let n = c.policies.len() - 2; c.policies.truncate(n); }
    e.world.info = Info::default();
    let bytes = e.save().unwrap();
    let mut e = Engine::load(data(), systems(), Box::new(Idle), &bytes).unwrap();
    e.step_month(&[]);
    assert!(e.world.info.ready && !e.world.info.list.is_empty());
}

#[test]
fn covert_disinformation_plants_a_story() {
    let mut e = engine(4);
    rich(&mut e, id("RUS"));
    e.world.country_mut(id("RUS")).services.foreign = 1.0;
    e.world.country_mut(id("RUS")).services.cyber = 1.0;
    let money = e.world.country(id("RUS")).econ.m.gdp * 6e-6;
    for x in ["POL", "DEU", "FRA", "CZE"] { rich(&mut e, id("RUS")); e.execute(cmd(id("RUS"), "people.disinformation", json!({"country": E::Country(id(x)), "budget": money}))).unwrap(); }
    for _ in 0..4 { e.step_month(&[]); }
    let list: Vec<&InfoCampaign> = e.world.info.campaigns.iter().filter(|c| c.actor == id("RUS")).collect();
    assert!(!list.is_empty());
    for c in &list { let n = e.world.info.find(c.story).unwrap(); assert!(n.spot(c.target).is_some() && c.op.is_some() && (n.hidden || n.origin != E::Country(id("RUS")))); }
    let ours = e.query(me(id("RUS")), "people.campaigns", &json!({})).unwrap();
    assert_eq!(ours["campaigns"].as_array().unwrap().len(), list.len());
    let theirs = e.query(me(id("POL")), "people.campaigns", &json!({})).unwrap();
    assert!(theirs["campaigns"].as_array().unwrap().is_empty());
}

#[test]
fn a_false_denial_turns_against_the_government() {
    let mut lied = 0;
    for seed in 1..=5 {
        let mut e = engine(seed);
        quiet(&mut e);
        steady(&mut e, "POL");
        e.world.country_mut(id("POL")).services.pressure.scandal = 0.9;
        let n = story(&mut e, "POL", "corruption", 0.95, None);
        if let Some(s) = e.world.info.find_mut(n) { s.spots[0].belief = [0.2; 10]; s.spots[0].reach = 0.2; }
        rich(&mut e, id("POL"));
        e.execute(cmd(id("POL"), "people.info_rebut", json!({"story": n, "how": "deny"}))).unwrap();
        for _ in 0..24 { e.world.country_mut(id("POL")).services.pressure.scandal = 0.9; e.step_month(&[]); }
        lied += usize::from(e.world.events.iter().any(|x| x.key == "people.info_lie_out" && x.countries.contains(&id("POL"))));
    }
    assert!(lied >= 3, "{lied}");
}

#[test]
fn every_story_has_words_and_people_fit_their_country() {
    let d = data();
    let b = book::book(&d);
    let told: Vec<&str> = b.kinds.iter().filter(|k| !k.tell).map(|k| k.id.as_str()).collect();
    assert_eq!(told, book::STORIES);
    assert_eq!(b.kinds.iter().filter(|k| k.plant).map(|k| k.id.as_str()).collect::<Vec<_>>(), book::PLANTABLE);
    let mut missing = BTreeSet::new();
    let mut need = |k: String| if !d.has_text(&k) { missing.insert(k); };
    for k in &b.kinds { for t in ["", ".claim", ".press"] { need(format!("story.info.{}{t}", k.id)); } }
    for a in info::actions() { need(a.id.clone()); }
    missing.retain(|k| !k.starts_with("people."));
    let mut need = |k: String| if !d.has_text(&k) { missing.insert(k); };
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/info")).unwrap() {
        let s = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for lit in s.split('"').skip(1).step_by(2) {
            if !lit.contains('.') || lit.ends_with('.') || !lit.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_') { continue; }
            match lit.split('.').next().unwrap() {
                "warn" | "why" | "cause" | "result" | "finding" | "info" => need(lit.to_string()),
                "people" if s.contains(&format!("_event(w, &[a], \"{lit}\"")) || lit.starts_with("people.info_") && ["rise", "exposed", "traced", "trolls_found", "censored", "lifted", "hush_out", "lie_out", "campaign", "rebut", "pressure_out"].iter().any(|x| lit.ends_with(x)) => { need(format!("event.{lit}.title")); need(format!("event.{lit}.body")); }
                _ => {}
            }
        }
    }
    for a in ["campaign", "rebut", "censor", "lift", "checkers", "trolls", "amplify", "trace", "trace_none", "expose", "outlet_fund", "outlet_fund_no", "outlet_warn", "outlet_warn_no", "outlet_stop"] { for t in ["cause", "result"] { need(format!("{t}.people.info_{a}")); } }
    for a in ["campaign", "rebut", "censor", "checkers", "trolls", "amplify", "expose"] { need(format!("why.ai.people.info_{a}")); }
    for x in info::acts::TOOLS { need(format!("choice.info_censor.tool.{x}")); }
    for x in info::acts::ANSWERS { need(format!("choice.info_rebut.how.{x}")); }
    for x in ["covert", "amplify", "open", "state"] { need(format!("info.mode.{x}")); }
    for x in ["facts", "mixed", "none"] { need(format!("info.basis.{x}")); }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn newsroom_and_panel_texts_are_rendered() {
    let mut e = engine(31);
    let c = id("POL");
    { let co = e.world.country_mut(c); co.econ.m.inflation = 0.2; co.econ.m.unemployment = 0.16; }
    let mut seen = 0;
    for _ in 0..12 {
        e.step_month(&[]);
        for lang in ["pl", "en"] {
            let p = newspaper(&e.world, &e.ctx(), me(c), e.world.date.plus(-1), lang);
            for a in p["articles"].as_array().unwrap() { let s = format!("{} {}", a["title"].as_str().unwrap(), a["body"].as_str().unwrap()); assert!(!s.contains(['{', '}', '#']), "{s}"); }
            for k in ["POL", "RUS", "FRA"] {
                let v = e.query(me(c), "people.narratives", &json!({"country": E::Country(id(k)), "lang": lang})).unwrap();
                for x in v["stories"].as_array().unwrap() { for f in ["name", "claim"] { let s = x[f].as_str().unwrap(); assert!(!s.contains(['{', '}', '#']), "{s}"); } }
            }
        }
        seen += e.world.country(c).media.iter().flat_map(|m| &m.articles).filter(|a| a.key.starts_with("press.info")).count();
    }
    assert!(seen > 0);
}

#[test]
fn governments_find_a_use_for_the_tools() {
    let mut e = engine(41);
    for c in e.world.country_ids().collect::<Vec<_>>() { rich(&mut e, c); }
    { let c = e.world.country_mut(id("RUS")); c.econ.m.inflation = 0.25; }
    let mut used = BTreeSet::new();
    for _ in 0..18 {
        for c in e.world.country_ids().filter(|c| e.world.country(*c).full()).collect::<Vec<_>>() {
            for k in e.candidates(c).into_iter().filter(|k| k.action.starts_with("people.info_")) { let o = Command::new(c, Source::Algorithm, &k.action, k.params.clone()); assert!(data().has_text(&k.key), "{}", k.key); if e.execute(o).is_ok() { used.insert(k.action); } }
        }
        e.step_month(&[]);
    }
    println!("{used:?}");
    assert!(used.len() >= 5, "{used:?}");
    let facts = facts::one(&e.world, &data(), id("RUS"));
    assert!(facts.facts[book::fact("inflation")] > 0.9);
}

#[test]
fn stories_follow_the_land_when_borders_change() {
    let mut e = engine(6);
    for _ in 0..6 { e.step_month(&[]); }
    let (a, b) = (id("SVK"), id("CZE"));
    let n = story(&mut e, "SVK", "neglect", 0.5, None);
    if let Some(s) = e.world.info.find_mut(n) { s.spots[0].belief = [0.3; 10]; s.spots[0].reach = 0.3; }
    let regions: Vec<RegionId> = e.world.country(a).regions.iter().map(|r| r.id).collect();
    let cause = e.world.cause(None, "cause.start", args! {}, false);
    let next = e.world.territory.id();
    let due = e.world.date;
    e.world.territory.queue.push(Handover { id: next, kind: Passing::ALL[0], basis: Basis::Consent, from: a, to: Some(b), state: None, regions, by: None, debt: 1.0, coin: Coin::ALL[0], army: 1.0, regime: None, support: 0.7, price: 0.0, due, cause });
    e.step_month(&[]);
    assert!(!e.world.country(a).alive());
    let gone = |e: &Engine| e.world.info.list.iter().all(|n| n.home != a && n.spot(a).is_none());
    assert!(gone(&e) && e.world.info.find(n).is_some_and(|n| n.home == b));
    for g in 0..10 { assert!(e.world.info.list.iter().filter_map(|n| n.spot(b)).map(|s| s.belief[g]).sum::<f64>() <= rules::rules(&data()).spread.budget + 1e-6); }
    for _ in 0..6 { e.step_month(&[]); }
    assert!(gone(&e));
}
