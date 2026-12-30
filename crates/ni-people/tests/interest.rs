mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::{rules, interest::{self, deals, giving, offers, play, purse, risk, shop}, make::income_unit, vitals};
use std::collections::BTreeSet;

fn begin(seed: u64) -> Engine { let mut e = engine(seed); e.step_month(&[]); assert!(e.world.interest.on()); e }
fn boss(e: &Engine, c: CountryId) -> PersonId { interest::leader(&e.world, c).unwrap() }
fn with(e: &mut Engine, f: impl FnOnce(&mut World, &Ctx)) { let mut w = std::mem::replace(&mut e.world, engine(1).world); { let ctx = e.ctx(); f(&mut w, &ctx); } e.world = w; }
fn endow(e: &mut Engine, p: PersonId, incomes: f64) {
    let c = e.world.person(p).country;
    let v = incomes * income_unit(&e.world, c);
    let x = e.world.person_mut(p);
    purse::absorb(x, ni_people::rules::rules(&e.data));
    purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place: c, value: v, declared: true, trace: 0.2, dirty: 0.0, frozen: None });
    purse::settle(x);
}
fn play(e: &mut Engine, c: CountryId) { e.world.country_mut(c).controller = Controller::Player { player: 0 }; rich(e, c); }
fn person(e: &Engine, c: CountryId, f: impl Fn(&Person) -> bool) -> PersonId { let b = boss(e, c); e.world.people.iter().find(|p| p.country == c && p.active() && p.id != b && f(p)).unwrap().id }

#[test]
fn fortunes_follow_office_and_institutions() {
    let e = begin(3);
    let w = &e.world;
    for p in w.people.iter().filter(|p| p.fortune.ready) {
        assert!(p.fortune.assets.iter().all(|a| a.value.is_finite() && a.value >= 0.0), "{}", p.name());
        assert!((p.wealth - p.fortune.total()).abs() <= 1e-6 * p.wealth.max(1e-9), "{} {} {}", p.name(), p.wealth, p.fortune.total());
    }
    let d = data();
    let hidden = |lo: f64, hi: f64| { let v: Vec<f64> = w.people.iter().filter(|p| p.office.is_some() && w.country(p.country).full() && (lo..hi).contains(&d.countries[p.country.i()].ind("corruption"))).map(|p| p.fortune.hidden() / p.wealth.max(1e-9)).collect(); v.iter().sum::<f64>() / v.len() as f64 };
    let (clean, dirty) = (hidden(0.7, 1.1), hidden(0.0, 0.35));
    assert!(clean < 0.12 && dirty > 2.5 * clean, "{clean} {dirty}");
}

#[test]
fn the_only_person_who_knew_is_the_leaker() {
    let mut e = begin(7);
    let c = id("POL");
    play(&mut e, c);
    let b = boss(&e, c);
    let owner = person(&e, c, |p| matches!(p.roles[0], Role::Owner | Role::Ceo | Role::Banker));
    let u = income_unit(&e.world, c);
    let firm = e.world.country(c).firms[0].id;
    with(&mut e, |w, ctx| {
        { let t = &mut w.person_mut(owner).traits; t.loyalty = 0.0; t.courage = 1.0; t.integrity = 0.8; }
        let n = deals::record(w, deals::New { country: c, what: "permit", payer: E::Firm(firm), by: Some(owner), taker: b, via: None, matter: String::new(), firm: Some(firm), amount: 500.0 * u, rest: 0.0, months: 2, state: DealState::Done, knows: vec![] }, ni_people::rules::rules(&data()));
        let i = w.interest.deals.iter().position(|d| d.id == n).unwrap();
        assert_eq!(w.interest.deals[i].knows, vec![owner]);
        deals::month(w, ctx);
        assert!(w.interest.deals[i].leak.is_none() || deals::motive(w, &w.interest.deals[i], owner, ni_people::rules::rules(&data())).margin() > rules::rules(&data()).leak.threshold);
        deals::renege(w, ctx, i);
        for _ in 0..6 { deals::sour(w, owner, b, -0.6, "memory.interest_cheated", ni_people::rules::rules(&data())); }
        w.date = w.date.plus(5);
        deals::month(w, ctx);
        assert_eq!(w.interest.deals[i].leak.map(|l| l.0), Some(owner), "{:?}", deals::motive(w, &w.interest.deals[i], owner, ni_people::rules::rules(&data())));
        let s = deals::secret_index(w, b, n).unwrap();
        w.person_mut(b).secrets[s].public = true;
        deals::month(w, ctx);
        assert!(w.interest.deals[i].told);
        assert!(w.interest.probes.iter().any(|p| p.who == b));
        let known = w.events.iter().rev().find(|x| x.key == "people.interest_source").unwrap();
        assert!(known.entities.contains(&E::Person(owner)));
    });
}

#[test]
fn an_offer_binds_and_refusal_keeps_hands_clean() {
    let mut e = begin(9);
    let c = id("BGR");
    play(&mut e, c);
    let b = boss(&e, c);
    let owner = person(&e, c, |p| matches!(p.roles[0], Role::Owner | Role::Ceo | Role::Banker));
    let firm = e.world.country(c).firms[2].id;
    let u = income_unit(&e.world, c);
    let want = |what| offers::Want { what, matter: String::new(), firm: Some(firm), from: E::Firm(firm), by: owner, gain: 400.0 * u, amount: 40.0 * u };
    let mut ids = vec![];
    with(&mut e, |w, ctx| { w.interest.offers.clear(); w.interest.deals.clear(); for k in ["permit", "contract", "permit"] { ids.push(offers::approach(w, ctx, c, b, want(k))); } });
    assert_eq!(e.world.interest.offers.len(), 3);
    let talk = e.world.interest.offers[0].talk.unwrap() as usize;
    assert!(!e.world.talks[talk].closed && e.world.talks[talk].pending.len() == 1 && !e.world.talks[talk].lines[0].text.contains('{'), "{:?}", e.world.talks[talk]);
    let was = e.world.firm(firm).tax_evasion;
    e.execute(cmd(c, "people.take_offer", json!({"offer": ids[0]}))).unwrap();
    assert!(e.world.firm(firm).tax_evasion > was);
    assert!(e.world.person(b).fortune.dirty() > 0.0);
    e.execute(cmd(c, "people.take_offer", json!({"offer": ids[1], "way": "shell"}))).unwrap();
    let deal = e.world.interest.deals.iter().find(|d| d.what == "contract").unwrap().clone();
    assert_eq!(deal.state, DealState::Pending);
    e.execute(cmd(c, "people.renege", json!({"deal": deal.id}))).unwrap();
    assert_eq!(e.world.interest.deal(deal.id).unwrap().state, DealState::Broken);
    assert!(e.world.person(owner).opinion_of(E::Person(b)) < 0.0);
    e.execute(cmd(c, "people.refuse_offer", json!({"offer": ids[2], "report": true}))).unwrap();
    assert!(e.world.interest.offers.is_empty() && e.world.interest.lands[c.i()].clean > 0.0);
    let seen = e.query(me(c), "people.purse", &json!({})).unwrap();
    assert!(seen["deals"].as_array().unwrap().len() >= 2 && seen["exposure"]["value"].as_f64().unwrap() > 0.0);
    assert!(e.query(me(id("DEU")), "people.purse", &json!({"country": c.0})).is_err());
}

#[test]
fn a_clean_state_has_little_and_a_corrupt_one_much() {
    let mut e = begin(11);
    for _ in 0..48 { e.step_month(&[]); }
    let d = data();
    let rate = |lo: f64, hi: f64| { let hold: BTreeSet<CountryId> = e.world.countries.iter().filter(|c| c.full() && (lo..hi).contains(&d.countries[c.id.i()].ind("corruption"))).map(|c| c.id).collect(); e.world.interest.deals.iter().filter(|x| hold.contains(&x.country)).count() as f64 / hold.len() as f64 };
    let (clean, dirty) = (rate(0.72, 1.1), rate(0.0, 0.35));
    assert!(dirty > 3.0 * clean && dirty > 2.0, "{clean} {dirty}");
}

#[test]
fn sanctions_freeze_an_account_abroad() {
    let mut e = begin(13);
    let (c, bank) = (id("RUS"), id("CHE"));
    let b = boss(&e, c);
    let u = income_unit(&e.world, c);
    let iso = e.world.country(c).iso3.clone();
    with(&mut e, |w, ctx| {
        let x = w.person_mut(b);
        x.fortune.assets.retain(|a| a.place == c);
        purse::add(&mut x.fortune, Asset { kind: AssetKind::Account, place: bank, value: 500.0 * u, declared: false, trace: 0.4, dirty: 1.0, frozen: None });
        purse::settle(x);
        let before = purse::can_pay(w, b, ni_people::rules::rules(&data()));
        let cause = w.cause(None, "cause.people.interest_out", args! {"who" => E::Person(b)}, false);
        let since = w.date;
        w.country_mut(bank).measures.push(Measure { op: LawOp::Embargo { country: iso, good: None, on: true }, since, until: None, cause });
        risk::freeze(w, ctx);
        assert!(w.person(b).fortune.assets.iter().any(|a| a.place == bank && a.frozen.is_some()));
        assert!(purse::can_pay(w, b, ni_people::rules::rules(&data())) < before - 400.0 * u);
        w.country_mut(bank).measures.clear();
        risk::freeze(w, ctx);
        assert!((purse::can_pay(w, b, ni_people::rules::rules(&data())) - before).abs() < 1e-6 * before);
    });
}

#[test]
fn purchases_change_what_they_claim_to_change() {
    let mut e = begin(15);
    let c = id("BGR");
    play(&mut e, c);
    let b = boss(&e, c);
    endow(&mut e, b, 90000.0);
    let base = ni_people::ops::protection(&e.world, b, ni_people::rules::rules(&data()));
    let own = |e: &mut Engine, g: &str, t: Value| e.execute(cmd(c, "people.buy_private", json!({"good": g, "target": t}))).unwrap_or_else(|x| panic!("{g} {x}"));
    own(&mut e, "guard", json!(null));
    own(&mut e, "bunker", json!(null));
    assert!(ni_people::ops::protection(&e.world, b, ni_people::rules::rules(&data())) > base + 0.1);
    let before = risk::odds(&e.world, &e.ctx(), c, b, None, true).escape;
    let care = vitals::treat(&e.world, b, true, ni_people::rules::rules(&data()));
    for g in ["passport", "refuge", "clinic", "double"] { own(&mut e, g, json!(null)); }
    assert!(risk::odds(&e.world, &e.ctx(), c, b, None, true).escape > before + 0.4);
    assert!(vitals::treat(&e.world, b, true, ni_people::rules::rules(&data())) >= care.max(0.95));
    let trace = |e: &Engine| e.world.person(b).fortune.assets.iter().filter(|a| !a.declared).map(|a| a.trace as f64 * a.value).sum::<f64>();
    e.execute(cmd(c, "people.stash", json!({"amount": 500.0 * income_unit(&e.world, c), "way": "account"}))).unwrap();
    let (loud, kept) = (trace(&e), e.world.person(b).fortune.hidden());
    own(&mut e, "shells", json!(null));
    assert!(trace(&e) / e.world.person(b).fortune.hidden() < 0.8 * loud / kept);
    let outlet = e.world.country(c).media.iter().position(|m| m.owner != Some(E::Country(c))).unwrap();
    let free = e.world.country(c).media[outlet].independence;
    own(&mut e, "newspaper", json!(E::Media(c, outlet as u8)));
    let m = &e.world.country(c).media[outlet];
    assert!(m.independence < free && matches!(m.owner, Some(E::Person(_))));
    own(&mut e, "monument", json!(null));
    assert!(e.world.country(c).politics.anchors["legacy"] > 0.0);
    own(&mut e, "yacht", json!(null));
    assert!(e.world.person(b).secrets.iter().any(|s| s.key == "lavish_life"));
    assert!(e.execute(cmd(c, "people.buy_private", json!({"good": "style_cell"}))).is_err());
    own(&mut e, "style_gilded", json!(null));
    assert_eq!(e.world.interest.lands[c.i()].skin, "gilded");
}

#[test]
fn a_clean_leader_reaches_the_cell() {
    let mut e = begin(17);
    let c = id("DNK");
    play(&mut e, c);
    let b = boss(&e, c);
    { let x = e.world.person_mut(b); let list = std::mem::take(&mut x.fortune.assets); for mut a in list { a.declared = true; a.dirty = 0.0; purse::add(&mut x.fortune, a); } purse::settle(x); }
    let u = income_unit(&e.world, c);
    { let x = e.world.person_mut(b); purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place: c, value: 0.6 * u, declared: false, trace: 0.2, dirty: 0.5, frozen: None }); purse::settle(x); }
    e.execute(cmd(c, "people.declaration", json!({"honest": true}))).unwrap();
    assert_eq!(e.world.person(b).fortune.hidden(), 0.0);
    assert_eq!(e.world.person(b).fortune.dirty(), 0.0);
    for _ in 0..30 { if e.world.interest.lands[c.i()].clean >= 0.25 { break; } e.step_month(&[]); if boss(&e, c) != b { return; } }
    let before: f64 = e.world.country(c).society.trust;
    e.execute(cmd(c, "people.buy_private", json!({"good": "style_cell"}))).unwrap();
    assert_eq!(e.world.interest.lands[c.i()].skin, "cell");
    assert!(before > 0.0);
}

fn silent(rein: Rein) -> (usize, usize, Option<bool>) {
    let mut e = begin(23);
    let c = id("POL");
    play(&mut e, c);
    e.world.country_mut(c).politics.cabinet.reins.insert("justice".into(), rein);
    for _ in 0..15 {
        let b = boss(&e, c);
        let u = income_unit(&e.world, c);
        if e.world.person(b).fortune.hidden() < 5.0 * u { let x = e.world.person_mut(b); purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place: c, value: 20.0 * u, declared: false, trace: 0.2, dirty: 0.5, frozen: None }); purse::settle(x); }
        e.step_month(&[]);
    }
    let n = |k: &str| e.world.events.iter().filter(|x| x.key == k).count();
    (n("people.interest_undeclared"), n("people.interest_filed"), e.world.interest.lands[c.i()].filed.map(|f| f.1))
}

#[test]
fn a_delegated_office_files_the_declaration_a_silent_leader_owes() {
    let (mine, run) = (silent(Rein::Mine), silent(Rein::Run));
    println!("mine {mine:?} run {run:?}");
    assert!(mine.0 >= 1 && mine.1 == 0, "a leader who keeps justice and stays silent is asked in public");
    assert!(run.0 == 0 && run.1 >= 1 && run.2 == Some(false), "the office files the cautious declaration itself");
}

#[test]
fn a_lost_office_ends_in_exile_or_court() {
    let mut e = begin(19);
    let c = id("BGR");
    let b = boss(&e, c);
    let heir = person(&e, c, |p| p.roles.contains(&Role::Mp));
    let u = income_unit(&e.world, c);
    with(&mut e, |w, ctx| {
        for _ in 0..3 { deals::record(w, deals::New { country: c, what: "contract", payer: E::Firm(FirmId::new(c, 0)), by: Some(heir), taker: b, via: None, matter: String::new(), firm: None, amount: 3000.0 * u, rest: 0.0, months: 1, state: DealState::Done, knows: vec![] }, ni_people::rules::rules(&data())); }
        for s in &mut w.person_mut(b).secrets { s.known_by.push(E::Country(c)); s.severity = 0.85; }
        for _ in 0..4 { deals::sour(w, heir, b, -0.6, "memory.interest_cheated", ni_people::rules::rules(&data())); }
        let mut poor = w.clone();
        risk::fate(&mut poor, ctx, c, b, heir);
        assert!(poor.interest.probes.iter().any(|p| p.who == b && p.by == "successor"), "{:?}", risk::odds(&poor, ctx, c, b, Some(heir), false));
        let away = ctx.data.find_country("ARE").unwrap();
        let since = w.date;
        for g in ["refuge", "passport", "guard"] { w.person_mut(b).fortune.goods.push(Owned { id: g.into(), since, paid: 1.0, target: Some(E::Country(away)), out: false }); }
        risk::fate(w, ctx, c, b, heir);
        assert_eq!(w.person(b).status, LifeStatus::Exiled);
        assert!(w.events.iter().any(|x| x.key == "people.interest_fate_exile"));
    });
}

#[test]
fn an_open_case_reaches_a_verdict() {
    let mut e = begin(21);
    let c = id("DEU");
    play(&mut e, c);
    let u = income_unit(&e.world, c);
    let p = person(&e, c, |p| p.roles.contains(&Role::Mp) && p.office.is_none());
    with(&mut e, |w, _| { purse::receive(w, &data(), p, 800.0 * u, "cash"); deals::record(w, deals::New { country: c, what: "vote", payer: E::Firm(FirmId::new(c, 0)), by: None, taker: p, via: None, matter: String::new(), firm: None, amount: 800.0 * u, rest: 0.0, months: 1, state: DealState::Done, knows: vec![] }, ni_people::rules::rules(&data())); });
    e.execute(cmd(c, "people.probe", json!({"person": E::Person(p)}))).unwrap();
    for _ in 0..70 { e.step_month(&[]); if !e.world.interest.probes.iter().any(|q| q.who == p && q.stage.open()) { break; } }
    let q = e.world.interest.probes.iter().find(|q| q.who == p).unwrap();
    assert_eq!(q.stage, ProbeStage::Convicted, "{q:?} {}", risk::guilt(&e.world, p, ni_people::rules::rules(&data())));
    assert!(q.taken > 0.0);
}

#[test]
fn money_has_no_gaps_over_twenty_years() {
    let mut e = begin(23);
    let sum = |e: &Engine| { let mut v: Vec<f64> = e.world.people.iter().filter(|p| p.active()).map(|p| p.wealth / income_unit(&e.world, p.country)).collect(); v.sort_by(f64::total_cmp); (v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1]) };
    let first = sum(&e);
    for n in 0..240 {
        e.step_month(&[]);
        if n % 12 == 0 { for p in &e.world.people { assert!(p.wealth.is_finite() && p.wealth >= 0.0 && p.fortune.assets.iter().all(|a| a.value >= 0.0 && a.value.is_finite()), "{} {}", p.name(), p.wealth); } }
    }
    let last = sum(&e);
    assert!(last.0 < 6.0 * first.0 && last.1 < 6.0 * first.1 && last.2 < 12.0 * first.2, "{first:?} {last:?}");
    assert!(last.0 > 0.15 * first.0, "{first:?} {last:?}");
}

#[test]
fn refusing_depends_on_character_and_law() {
    let e = begin(25);
    let w = &e.world;
    let ctx = e.ctx();
    let share = |k: &str| { let c = id(k); let v: Vec<bool> = w.people.iter().filter(|p| p.country == c && p.active() && purse::powerful(p)).map(|p| giving::margin(w, &ctx, c, p.id, &p.traits, "loyalty", "", false, 0.6 * p.wealth + 5.0 * income_unit(w, c)).unwrap() > 0.0).collect(); v.iter().filter(|x| **x).count() as f64 / v.len().max(1) as f64 };
    assert!(share("NGA") > share("DNK"), "{} {}", share("NGA"), share("DNK"));
}

#[test]
fn every_text_exists() {
    let d = data();
    let mut missing = BTreeSet::new();
    let mut need = |k: String| if !d.has_text(&k) { missing.insert(k); };
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/interest")).unwrap() {
        let s = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for lit in s.split('"') {
            if !lit.contains('.') || lit.ends_with('.') || !lit.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_') { continue; }
            match lit.split('.').next().unwrap() { "memory" | "finding" | "warn" | "cause" | "result" => need(lit.to_string()), "people" if lit.starts_with("people.interest_") => { need(format!("event.{lit}.title")); need(format!("event.{lit}.body")); } _ => {} }
        }
    }
    for k in deals::SOLD.iter().chain(&deals::OWN).chain(&["kin", "obey"]) { need(format!("interest.what.{k}")); if *k != "obey" { let s = deals::secret_of(k); need(format!("secret.{s}")); need(format!("story.{s}")); } }
    for k in ["bribe_given", "slush_fund", "lavish_life", "secret_purchase", "hidden_wealth", "bought_outlet"] { need(format!("secret.{k}")); need(format!("story.{k}")); }
    for k in ["contract", "permit", "law_for", "law_against", "wish", "post", "secrets", "kin"] { need(format!("offer.{k}")); need(format!("offer.{k}_debt")); }
    for g in shop::book(&d) { assert!(interest::acts::GOODS.contains(&g.id.as_str())); need(format!("interest.good.{}", g.id)); need(format!("interest.good.{}.about", g.id)); }
    assert_eq!(shop::book(&d).len(), interest::acts::GOODS.len());
    for k in FLOWS { need(format!("interest.flow.{k}")); }
    for k in AssetKind::ALL { need(format!("interest.asset.{}", k.id())); }
    for k in interest::acts::WAYS { need(format!("interest.way.{k}")); }
    for k in ["assets", "deals", "show", "foreign", "probe", "lawyers", "foundation"] { need(format!("interest.risk.{k}")); }
    for k in ["press", "reported", "declaration", "successor", "order", "testimony"] { need(format!("interest.by.{k}")); }
    for k in ["clean", "years", "survivor", "victory", "beloved", "legacy"] { need(format!("interest.trophy.{k}")); }
    for k in ["inquiry", "charged", "convicted", "acquitted", "dropped"] { need(format!("interest.stage.{k}")); }
    for k in ["pending", "done", "broken", "out"] { need(format!("interest.state.{k}")); }
    assert!(missing.is_empty(), "missing: {missing:#?}");
}

#[test]
fn a_case_stays_with_the_judge_it_was_given_to() {
    let mut e = begin(29);
    let c = id("DEU");
    let bench: Vec<PersonId> = e.world.people.iter().filter(|p| p.country == c && p.active() && p.roles.contains(&Role::Judge)).map(|p| p.id).collect();
    assert!(bench.len() > 1, "{bench:?}");
    let accused: Vec<PersonId> = e.world.people.iter().filter(|p| p.country == c && p.active() && p.roles.contains(&Role::Mp)).map(|p| p.id).take(bench.len() + 1).collect();
    with(&mut e, |w, ctx| {
        w.interest.probes.clear();
        let mut given = vec![];
        for x in &accused {
            risk::open(w, ctx, c, *x, "order", 0.9).unwrap();
            let i = w.interest.probes.len() - 1;
            given.push(risk::assign(w, i).unwrap());
        }
        let first: BTreeSet<PersonId> = given[..bench.len()].iter().copied().collect();
        assert_eq!(first.len(), bench.len(), "everybody on the bench has a case before anybody has two: {given:?}");
        assert_eq!(given[bench.len()], given[0]);
        for i in 0..accused.len() { assert_eq!(risk::assign(w, i), Some(given[i])); }
        w.person_mut(given[0]).status = LifeStatus::Retired;
        let next = risk::assign(w, 0).unwrap();
        assert!(next != given[0] && bench.contains(&next));
        w.interest.probes[1].who = given[1];
        assert_ne!(risk::assign(w, 1), Some(given[1]), "nobody judges their own case");
    });
}

#[test]
fn a_company_goes_to_the_minister_who_signs() {
    let mut e = begin(31);
    let c = id("DEU");
    let rs = rules::rules(&data());
    with(&mut e, |w, _| {
        let holder = |w: &World, o: Office| w.country(c).politics.holder(o).unwrap();
        assert_eq!(play::signs(w, c, "permit", rs), Some(holder(w, Office::Finance)));
        assert_eq!(play::signs(w, c, "contract", rs), Some(holder(w, Office::Economy)));
        let region = w.country(c).regions[0].id;
        let work = |kind, started| Project { kind, owner: c, region, to: None, size: 1.0, cost: 100.0, spent: 0.0, started, months: 24, contractor: None, cause: CauseId(0), done: false, progress: 0.0, price: 100.0, cancelled: false };
        let now = w.date;
        w.network.projects.push(work(ProjectKind::Hospital, now.plus(-2)));
        assert_eq!(play::signs(w, c, "contract", rs), Some(holder(w, Office::Health)));
        w.network.projects.push(work(ProjectKind::PowerLine, now));
        assert_eq!(play::signs(w, c, "contract", rs), Some(holder(w, Office::Energy)));
        let head = holder(w, Office::HeadOfGovernment);
        w.country_mut(c).politics.offices.retain(|o| o.0 != Office::Energy);
        assert_eq!(play::signs(w, c, "contract", rs), Some(head));
    });
}

#[test]
fn bribes_reach_only_those_who_decide() {
    let mut e = begin(33);
    let (mut permits, mut verdicts) = (0, 0);
    for _ in 0..96 {
        let before = e.world.interest.deals.iter().map(|d| d.id).max().unwrap_or(0);
        let finance: BTreeSet<PersonId> = e.world.countries.iter().filter_map(|c| play::signs(&e.world, c.id, "permit", rules::rules(&e.data))).collect();
        e.step_month(&[]);
        for d in e.world.interest.deals.iter().filter(|d| d.id > before && Some(d.taker) != interest::leader(&e.world, d.country)) {
            if d.what == "permit" { permits += 1; assert!(finance.contains(&d.taker) || play::signs(&e.world, d.country, "permit", rules::rules(&e.data)) == Some(d.taker), "{d:?}"); }
            if d.what == "verdict" { verdicts += 1; assert!(e.world.interest.probes.iter().any(|p| p.judge == Some(d.taker) && Some(p.who) == d.by), "{d:?}"); }
        }
    }
    println!("in 96 months: tax relief {permits}, verdicts {verdicts}");
    assert!(permits > 0);
}

#[test]
fn a_trial_lasts_as_the_queue_of_the_courts_says() {
    let mut e = begin(35);
    let rs = rules::rules(&data());
    let mut months = |queue: f64| {
        let c = id("POL");
        let x = &mut e.world.country_mut(c).society.prisons;
        (x.queue, x.judged) = (queue, 1.0);
        risk::trial_months(&e.world, c, rs)
    };
    let (short, middle, long, twice) = (months(2.0), months(4.25), months(28.33), months(8.5));
    println!("months of a trial: queue of 2.0 {short:.1}, 4.25 {middle:.1}, 28.33 {long:.1}");
    assert!((middle - 11.4).abs() < 0.05 && (short - 8.0).abs() < 0.05 && (long - 28.0).abs() < 0.1);
    assert!((twice / middle - 1.39).abs() < 0.01);
}
