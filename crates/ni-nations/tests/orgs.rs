use ni_core::model::orgs::*;
use ni_core::prelude::*;
use ni_nations::orgs::{self, council, court, fund, vote};
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn at(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(&GameData::locate(), year).unwrap()) }
fn systems() -> Vec<Box<dyn System>> { vec![Box::new(ni_people::PeopleSystem), Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)] }
fn build(d: Arc<GameData>, seed: u64) -> Engine {
    let mut e = Engine::new(d, systems(), Box::new(Strategist), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
    e
}
fn engine(seed: u64) -> Engine { build(data(), seed) }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn act(e: &mut Engine, k: &str, action: &str, p: Value) -> Result<Outcome, String> { e.execute(Command::new(id(k), Source::Editor, &format!("nations.{action}"), p)) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn draft(e: &Engine, kind: &str, target: &str, gravity: f64) -> Draft { let _ = e; Draft { kind: kind.into(), scope: if kind == "arms" { "arms".into() } else if kind == "sanctions" { "everything".into() } else { String::new() }, target: id(target), matter: "war".into(), gravity, ..Default::default() } }
fn ballot(e: &Engine, who: &str, d: &Draft) -> Ballot { vote::ballot(&e.world, &e.ctx(), id(who), d, false) }
fn relation(e: &mut Engine, a: &str, b: &str, s: f64) { let r = e.world.diplomacy.rel_mut(id(a), id(b)); r.score = s; r.base = s; }
fn events(e: &Engine, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key).count() }
fn bound(e: &Engine, on: &str) -> usize { e.world.country_ids().filter(|c| orgs::bound(&e.world, *c, id(on)) > 0).count() }

#[test]
fn permanent_member_shields_its_ally_and_punishes_its_enemy() {
    let e = engine(1);
    let ally = ballot(&e, "RUS", &draft(&e, "sanctions", "BLR", 0.7));
    let foe = ballot(&e, "RUS", &draft(&e, "sanctions", "UKR", 0.7));
    println!("Belarus {:.2} {:?}\nUkraine {:.2} {:?}", ally.score, ally.why, foe.score, foe.why);
    assert!(ally.veto && ally.vote < 0 && foe.vote > 0 && !foe.veto);
    assert!(ballot(&e, "USA", &draft(&e, "sanctions", "ISR", 0.6)).veto);
    assert!(ballot(&e, "USA", &draft(&e, "sanctions", "PRK", 0.6)).vote > 0);
    let war = e.world.orgs.agenda.iter().find(|x| x.target == id("RUS")).unwrap();
    assert!(war.options.iter().filter(|f| f.kind != "peacekeeping").all(|f| f.vetoes.contains(&id("RUS"))), "{:?}", war.options);
}

#[test]
fn adopted_sanctions_bind_everyone_and_can_be_lifted() {
    let mut e = engine(2);
    let t = "NIC";
    assert_eq!(bound(&e, t), 0);
    for c in e.world.country_ids() { let r = e.world.diplomacy.rel_mut(c, id(t)); if r.score > -30.0 { r.score = -30.0; r.base = -30.0; } }
    relation(&mut e, "CUB", t, 90.0);
    let mut d = draft(&e, "sanctions", t, 0.9);
    d.sponsor = Some(id("USA"));
    d.vote_on = e.world.date;
    council::table(&mut e.world, d);
    months(&mut e, 1);
    let last = e.world.orgs.drafts.iter().find(|d| d.target == id(t) && !d.assembly).unwrap().clone();
    println!("for {} against {} {:?}", last.yes, last.no, last.stage);
    assert_eq!(last.stage, Stage::Passed);
    let n = bound(&e, t);
    println!("{n} countries carry out the sanctions");
    assert!(n > 170 && orgs::bound(&e.world, id("CUB"), id(t)) == 0);
    let r = e.world.orgs.regimes.iter().find(|r| r.target == id(t)).unwrap().clone();
    assert!(r.evaders.iter().any(|x| x.country == id("CUB")));
    assert!(e.world.orgs.isolated(id(t)) > 0.3);
    assert!(act(&mut e, "POL", "lift_sanctions", json!({"country": t})).is_err());
    act(&mut e, "POL", "regime_policy", json!({"regime": r.id, "step": "evade"})).unwrap();
    assert_eq!(orgs::bound(&e.world, id("POL"), id(t)), 0);
    e.world.orgs.agenda.clear();
    for c in e.world.country_ids() { let x = e.world.diplomacy.rel_mut(c, id(t)); x.score = 20.0; x.base = 20.0; }
    act(&mut e, "MEX", "resolution", json!({"country": t, "kind": "lift"})).unwrap();
    months(&mut e, 2);
    assert_eq!(bound(&e, t), 0);
    assert!(events(&e, "un_sanctions_lifted") >= 1);
}

#[test]
fn hidden_evasion_is_uncovered_by_good_intelligence() {
    let run = |seen: f32| {
        let mut e = engine(3);
        let n = e.world.countries.len();
        for c in e.world.country_ids() { let r = e.world.diplomacy.rel_mut(c, id("NIC")); r.score = -40.0; r.base = -40.0; }
        relation(&mut e, "CUB", "NIC", 90.0);
        let cause = e.world.cause(None, "cause.history", args! {}, false);
        let (since, ctx_data) = (e.world.date, data());
        let mut w = e.world.clone();
        orgs::sanctions::open(&mut w, &Ctx { data: &ctx_data, seed: 1, tick: 0, systems: &[] }, id("NIC"), "everything", since, &[], cause, false);
        e.world = w;
        for r in &mut e.world.orgs.regimes { r.review = r.review.plus(60); }
        for _ in 0..26 {
            for k in ["USA", "GBR", "FRA"] { let s = &mut e.world.country_mut(id(k)).services.intel; s.resize(n, 0.2); for v in s.iter_mut() { *v = seen; } }
            months(&mut e, 1);
        }
        e.world.orgs.regimes.iter().flat_map(|r| &r.evaders).filter(|x| x.known.is_some()).count()
    };
    let (blind, sharp) = (run(0.05), run(0.95));
    println!("evasion detected: weak intelligence {blind}, good {sharp}");
    assert!(sharp > blind);
}

#[test]
fn lobbying_moves_the_undecided_but_not_enemies() {
    let mut e = engine(4);
    let mut d = draft(&e, "condemn", "RUS", 0.5);
    d.victim = Some(id("UKR"));
    d.sponsor = Some(id("POL"));
    d.vote_on = e.world.date.plus(3);
    let council = e.world.orgs.council(e.world.date);
    let soft = council.iter().copied().find(|c| !e.world.orgs.permanent.contains(c) && vote::ballot(&e.world, &e.ctx(), *c, &d, false).score.abs() < 0.6).unwrap();
    let k = e.world.country(soft).iso3.clone();
    relation(&mut e, &k, "POL", 35.0);
    relation(&mut e, "RUS", "POL", -80.0);
    let mut near: Vec<(f64, f64)> = (-100..=100).map(|r| { relation(&mut e, &k, "RUS", r as f64); ((vote::ballot(&e.world, &e.ctx(), soft, &d, false).score + 0.02).abs(), r as f64) }).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    relation(&mut e, &k, "RUS", near[0].1);
    let n = council::table(&mut e.world, d);
    let look = |e: &Engine, k: &str| vote::ballot(&e.world, &e.ctx(), id(k), e.world.orgs.drafts.iter().find(|d| d.id == n).unwrap(), true);
    let (before, enemy) = (look(&e, &k), look(&e, "RUS"));
    let look_ahead = |e: &mut Engine, seen: f32| {
        let count = e.world.countries.len();
        let s = &mut e.world.country_mut(id("POL")).services.intel;
        s.resize(count, 0.2);
        s[id(&k).i()] = seen;
        e.preview(&Command::new(id("POL"), Source::Player, "nations.lobby", json!({"draft": n, "country": k, "side": "for", "means": "persuade"}))).unwrap()
    };
    let (fog, clear) = (look_ahead(&mut e, 0.0), look_ahead(&mut e, 1.0));
    assert!(fog.success.is_none() && !fog.effects.contains_key("vote_before") && clear.effects.contains_key("vote_before"));
    act(&mut e, "POL", "lobby", json!({"draft": n, "country": k, "side": "for", "means": "aid", "share": 0.0005})).unwrap();
    act(&mut e, "POL", "lobby", json!({"draft": n, "country": "RUS", "side": "for", "means": "aid", "share": 0.0005})).unwrap();
    let (after, still) = (look(&e, &k), look(&e, "RUS"));
    println!("{k}: {:.2} ({}) -> {:.2} ({}), RUS {:.2} -> {:.2}", before.score, before.vote, after.score, after.vote, enemy.score, still.score);
    assert!(before.vote <= 0 && after.vote > 0);
    assert!(still.vote < 0 && (still.score - enemy.score).abs() < 0.02);
}

fn crisis(e: &mut Engine, k: &str) {
    let c = e.world.country_mut(id(k));
    c.econ.x.funding = 0.6;
    c.econ.x.default_months = 2;
    c.econ.m.inflation = 0.3;
    c.econ.m.spending = c.econ.m.revenue + 0.07 * c.econ.m.gdp;
}
#[test]
fn rescue_programme_pays_for_reforms_and_stops_after_a_breach() {
    let run = |obey: bool| {
        let mut e = engine(5);
        e.world.country_mut(id("ARG")).controller = Controller::Player { player: 0 };
        assert!(act(&mut e, "ARG", "fund_program", json!({"share": 0.05})).is_err());
        crisis(&mut e, "ARG");
        let p = e.preview(&Command::new(id("ARG"), Source::Editor, "nations.fund_program", json!({"share": 0.05}))).unwrap();
        println!("support {:?}", p.effects);
        act(&mut e, "ARG", "fund_program", json!({"share": 0.05})).unwrap();
        for m in 0..30 {
            crisis(&mut e, "ARG");
            if obey && m > 1 {
                let list: Vec<String> = e.world.orgs.programmes[0].conditions.iter().map(|c| c.key.clone()).collect();
                for k in list { let _ = act(&mut e, "ARG", "fund_comply", json!({"condition": k})); }
            }
            months(&mut e, 1);
        }
        let q = e.world.orgs.programmes.iter().find(|p| p.country == id("ARG")).unwrap().clone();
        println!("obedient {obey}: {:?} instalments {} slips {} paid out {:.0} of {:.0} conditions {:?}", q.phase, q.paid, q.strikes, q.drawn, q.total, q.conditions.iter().map(|c| (&c.key, c.target, c.met)).collect::<Vec<_>>());
        assert_eq!(e.world.events.iter().filter(|x| x.key == "fund_agreed" && x.countries[0] == id("ARG")).count(), 1);
        q
    };
    let (good, bad) = (run(true), run(false));
    assert!(good.paid == 8 && good.drawn > 0.9 * good.total && good.phase == LoanPhase::Repaying);
    assert!(bad.paid < 6 && bad.phase == LoanPhase::Broken && bad.drawn < good.drawn);
    assert!(good.conditions.len() >= 3);
}

#[test]
fn the_fund_counts_a_law_that_is_passed_and_not_the_pace_of_the_offices() {
    use ni_core::model::rollout::{RollStep, Rollout};
    let run = |passed: bool| {
        let mut e = engine(5);
        e.world.country_mut(id("ARG")).controller = Controller::Player { player: 0 };
        crisis(&mut e, "ARG");
        let bank = data().policy("cb_independence");
        e.world.country_mut(id("ARG")).policies[bank.i()] = 0.3;
        act(&mut e, "ARG", "fund_program", json!({"share": 0.05})).unwrap();
        let x = e.world.orgs.programmes[0].conditions.iter().find(|x| x.key == "cb_independence").unwrap().clone();
        if passed {
            let step = RollStep::Policy { policy: x.key.clone(), from: x.from, to: x.target, set: x.from, need: 4.0 };
            e.world.country_mut(id("ARG")).politics.delivery.list.push(Rollout { steps: vec![step], ..Default::default() });
        }
        months(&mut e, 5);
        assert!(e.world.country(id("ARG")).policy(bank) < x.target - 0.1);
        e.world.orgs.programmes[0].conditions.iter().find(|y| y.key == x.key).unwrap().met
    };
    assert!(run(true));
    assert!(!run(false));
}

#[test]
fn creditors_refuse_an_isolated_enemy() {
    let mut e = engine(6);
    for k in ["USA", "DEU", "JPN", "FRA", "GBR", "ITA", "CAN", "ESP", "KOR", "AUS", "IND", "CHN", "BRA"] { relation(&mut e, k, "ARG", -70.0); }
    crisis(&mut e, "ARG");
    let p = e.preview(&Command::new(id("ARG"), Source::Editor, "nations.fund_program", json!({"share": 0.05}))).unwrap();
    assert_eq!(p.success, Some(0.0), "{:?}", p.effects);
    assert!(fund::need(e.world.country(id("DEU"))) < 0.2);
}

#[test]
fn indictment_needs_evidence_and_names_a_person() {
    let run = |civilian: f64| {
        let mut e = build(at(2008), 7);
        for k in ["PER", "ECU"] { e.world.country_mut(id(k)).controller = Controller::Player { player: 0 }; }
        act(&mut e, "PER", "war", json!({"country": "ECU", "goal": "punish"})).unwrap();
        for _ in 0..40 {
            for c in ["PER", "ECU"] { let n = e.world.countries.len(); let _ = n; e.world.country_mut(id(c)).politics.capital = 50.0; }
            if let Some(x) = e.world.wars.iter_mut().find(|x| x.attackers[0] == id("PER")) { x.civilian = civilian; if x.until.is_some() { x.until = None; } x.goal = "punish".into(); }
            months(&mut e, 1);
        }
        e
    };
    let (quiet, bloody) = (run(0.0), run(90_000.0));
    let case = |e: &Engine| e.world.orgs.dossiers.iter().find(|d| d.country == id("PER")).cloned();
    println!("without victims {:?}\nmassacre {:?}", case(&quiet).map(|d| (d.stage, d.evidence, d.facts)), case(&bloody).map(|d| (d.stage, d.evidence, d.facts.clone(), d.suspects.clone())));
    assert!(case(&quiet).is_none_or(|d| d.stage < Trial::Indicted));
    let d = case(&bloody).unwrap();
    assert!(d.stage == Trial::Indicted && !d.suspects.is_empty() && d.evidence > court::CHARGE);
    let p = d.suspects[0].person;
    assert!(bloody.world.orgs.wanted(p) && bloody.world.person(p).country == id("PER"));
    assert!(bloody.world.orgs.isolated(id("PER")) > quiet.world.orgs.isolated(id("PER")) + 0.1);
}

#[test]
fn council_rotates_and_matches_the_start_year() {
    let names = |e: &Engine| { let mut v: Vec<String> = e.world.orgs.council(e.world.date).iter().map(|c| e.world.country(*c).iso3.clone()).collect(); v.sort(); v };
    let (old, new) = (build(at(2000), 1), engine(1));
    println!("2000 {:?}\n2027 {:?}", names(&old), names(&new));
    assert!(names(&old).len() == 15 && names(&new).len() == 15);
    assert!(names(&old).contains(&"CAN".into()) && names(&new).contains(&"LVA".into()) && names(&old) != names(&new));
    assert!(!old.world.orgs.member("un", id("CHE")) && new.world.orgs.member("un", id("CHE")));
    assert!(!old.world.orgs.member("court", id("DEU")) && new.world.orgs.member("court", id("DEU")));
    assert!(!new.world.orgs.member("un", id("TWN")) && !old.world.orgs.member("trade", id("CHN")));
    let mut e = new;
    let first = names(&e);
    months(&mut e, 13);
    let second = names(&e);
    months(&mut e, 12);
    println!("2028 {second:?}\n2029 {:?}", names(&e));
    assert_eq!(second.len(), 15);
    assert_eq!(names(&e).len(), 15);
    assert_eq!(first.iter().filter(|x| second.contains(x)).count(), 10);
    for k in ["CHN", "FRA", "GBR", "RUS", "USA"] { assert!(names(&e).contains(&k.into())); }
    let groups = e.world.orgs.seats.iter().filter(|s| s.until >= e.world.date && s.from <= e.world.date).map(|s| s.group.clone()).collect::<Vec<_>>();
    assert_eq!(["africa", "asia", "east", "latin", "west"].map(|g| groups.iter().filter(|x| *x == g).count()), [3, 2, 1, 2, 2]);
}

#[test]
fn peacekeepers_calm_a_country_and_cost_the_senders() {
    let run = |sent: bool| {
        let mut e = engine(8);
        if sent { let cause = e.world.cause(None, "cause.history", args! {}, false); orgs::mission::send(&mut e.world, id("MLI"), None, 0.6, cause); }
        for _ in 0..18 { for r in &mut e.world.country_mut(id("MLI")).regions { r.unrest = (r.unrest + 0.02).min(0.9); } months(&mut e, 1); }
        let c = e.world.country(id("MLI"));
        (c.regions.iter().map(|r| r.unrest).sum::<f64>() / c.regions.len() as f64, e.world.orgs.missions.iter().find(|m| m.host == id("MLI")).cloned())
    };
    let ((with, m), (without, _)) = (run(true), run(false));
    let m = m.unwrap();
    println!("unrest with a mission {with:.2}, without {without:.2}; soldiers {:.0} of {:.0}, killed {:.0}, countries {:?}", m.strength(), m.wanted, m.dead, m.troops.len());
    assert!(with < without - 0.08 && m.strength() > 1000.0 && m.dead > 0.0);
}

#[test]
fn a_secret_bomb_programme_is_reported_sooner_with_inspectors_inside() {
    let run = |access: &str| {
        let mut e = engine(9);
        e.world.country_mut(id("EGY")).controller = Controller::Player { player: 0 };
        if access != "full" { act(&mut e, "EGY", "inspectors", json!({"access": access})).unwrap(); }
        for m in 0..48 { e.world.country_mut(id("EGY")).military.nuke_program = 0.6; months(&mut e, 1); if e.world.orgs.safeguards[id("EGY").i()].reported.is_some() { return m; } }
        99
    };
    let (full, limited) = (run("full"), run("limited"));
    println!("report: full access after {full} months, limited after {limited}");
    assert!(full < limited && full < 30);
}

#[test]
fn leaving_and_dues_have_consequences() {
    let mut e = engine(10);
    e.world.country_mut(id("USA")).controller = Controller::Player { player: 0 };
    let before = e.world.orgs.isolated(id("USA"));
    act(&mut e, "USA", "dues", json!({"step": "withhold"})).unwrap();
    months(&mut e, 26);
    assert!(e.world.orgs.arrears[id("USA").i()] >= 2.0 && !vote::electors(&e.world).contains(&id("USA")));
    act(&mut e, "USA", "org", json!({"body": "un", "step": "leave"})).unwrap();
    assert!(e.world.orgs.isolated(id("USA")) > before + 0.3 && !e.world.orgs.council(e.world.date).contains(&id("USA")));
    assert!(act(&mut e, "USA", "resolution", json!({"country": "RUS", "kind": "condemn"})).is_err());
    act(&mut e, "USA", "org", json!({"body": "un", "step": "join"})).unwrap();
}

#[test]
fn six_years_repeat_exactly_survive_a_save_and_are_translated() {
    let run = || { let mut e = engine(11); months(&mut e, 72); e };
    let started = std::time::Instant::now();
    let (a, b) = (run(), run());
    println!("two runs of 6 years: {:.1} s; {:?}", started.elapsed().as_secs_f64(), a.spent().iter().filter(|x| x.0.contains("nations")).collect::<Vec<_>>());
    assert_eq!(a.fingerprint(), b.fingerprint());
    let mut kinds = std::collections::BTreeMap::new();
    for x in &a.world.events { *kinds.entry(x.key.clone()).or_insert(0) += 1; }
    println!("{kinds:?}");
    let d = data();
    for x in &a.world.events { for p in ["title", "body"] { assert!(d.has_text(&format!("event.{}.{p}", x.key)), "{}", x.key); } for v in x.args.values().filter_map(Value::as_str) { if let Some(k) = v.strip_prefix('#') { assert!(d.has_text(k), "{k}"); } } }
    for c in &a.world.causes { assert!(d.has_text(&c.key), "{}", c.key); }
    for c in a.world.country_ids() { for o in a.candidates(c) { assert!(d.has_text(&o.key), "{}", o.key); } }
    for x in &a.world.orgs.drafts { println!("{} {} -> {} ({}) {:?} {}:{} weight {:.2}", x.tabled.year(), x.kind, a.world.country(x.target).iso3, x.sponsor.map_or("-".into(), |s| a.world.country(s).iso3.clone()), x.stage, x.yes, x.no, x.gravity); for b in &x.ballots { for w in &b.why { assert!(d.has_text(&w.0), "{}", w.0); } } }
    let mut c = Engine::load(data(), systems(), Box::new(Strategist), &a.save().unwrap()).unwrap();
    let mut a = a;
    months(&mut a, 6);
    months(&mut c, 6);
    assert_eq!(a.fingerprint(), c.fingerprint());
    let v = a.query(Viewer { country: Some(id("POL")), omniscient: false }, "nations.orgs", &json!({})).unwrap();
    assert_eq!(v["council"].as_array().unwrap().len(), 15);
}
