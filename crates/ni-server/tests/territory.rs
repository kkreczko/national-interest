use ni_core::prelude::*;
use serde_json::json;
use std::{path::Path, sync::Arc};

fn data(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), year).unwrap()) }
fn game(year: i32, seed: u64) -> Engine { let mut e = ni_server::new_engine(data(year), seed, "pl"); e.paranoid = true; e }
fn who(e: &Engine, iso: &str) -> CountryId { e.data.find_country(iso).unwrap_or_else(|| panic!("{iso}")) }
fn at(e: &Engine, r: &str) -> RegionId { e.data.find_region(r).unwrap_or_else(|| panic!("{r}")) }
fn edit(e: &mut Engine, action: &str, v: serde_json::Value) -> Result<Outcome, String> { e.execute(Command::new(CountryId(0), Source::Editor, action, v)) }
fn act(e: &mut Engine, me: CountryId, action: &str, v: serde_json::Value) -> Result<Outcome, String> { e.world.country_mut(me).politics.capital = 100.0; e.execute(Command::new(me, Source::Player, action, v)) }
fn people(e: &Engine) -> f64 { e.world.countries.iter().map(|c| c.population()).sum() }

fn sound(e: &Engine) {
    let w = &e.world;
    w.borders().unwrap();
    e.check().unwrap();
    for c in &w.countries {
        let tag = format!("{} {:?}", c.iso3, w.date);
        assert_eq!(c.regions.is_empty(), !c.alive(), "{tag}");
        for (l, r) in c.regions.iter().enumerate() {
            assert_eq!(w.region_loc[r.id.i()], (c.id, l as u16), "{tag}");
            let groups: f64 = r.groups.iter().map(|g| g.size).sum();
            let adults = r.pop.total() - r.pop.aged(0, 15);
            let moving = c.society.refuge.abroad() + c.society.refuge.guests() + c.society.refuge.displaced > 0.01 * c.population();
            assert!((groups / adults.max(1e-9) - 1.0).abs() < if moving { 0.35 } else { 0.12 }, "{tag} region {}: groups {groups:.1}, adults {adults:.1}", e.data.regions[r.id.i()].id);
        }
        if !c.alive() { assert!(c.population() == 0.0, "{tag} people without land"); continue; }
        assert!(c.regions.iter().any(|r| r.id == c.capital), "{tag} capital outside the state");
        for p in &c.econ.plants { assert!((p.region as usize) < c.regions.len(), "{tag} plant outside the state"); assert!(p.owner.is_none_or(|f| f.country() == c.id && f.idx() < c.firms.len()), "{tag} plant without an owner"); }
        let near = |x: Option<PersonId>| x.is_none_or(|x| w.person(x).country == c.id);
        let next = &c.politics.succession;
        assert!(near(next.blessed) && near(next.testament) && near(next.acting.as_ref().and_then(|a| a.who)), "{tag} {} counts on a foreign successor", c.iso3);
        assert!(c.politics.crisis.open.as_ref().is_none_or(|o| o.foe.is_none_or(|f| f != c.id && w.country(f).alive())), "{tag} {} has a crisis with a dead state", c.iso3);
        for (x, _) in c.society.refuge.out.iter().chain(&c.society.refuge.hosted) { assert!(*x != c.id && w.country(*x).alive(), "{tag} refugees tied to {}", w.country(*x).iso3); }
        let seats: u32 = c.politics.parties.iter().map(|p| p.seats).sum();
        assert!(seats <= c.politics.seats_total.max(1), "{tag}: {seats} seats out of {}", c.politics.seats_total);
        assert!(w.people.get(c.politics.government.leader.i()).is_some_and(|p| p.country == c.id), "{tag} government without a head");
    }
}
fn run(e: &mut Engine, months: usize) { for _ in 0..months { e.step_month(&[]); sound(e); } }

#[test]
fn a_region_changes_state_and_currency() {
    let mut e = game(2027, 5);
    run(&mut e, 2);
    let (de, pl, r) = (who(&e, "DEU"), who(&e, "POL"), at(&e, "DEU-SN"));
    let before = (e.world.country(de).econ.m.gdp, e.world.country(pl).econ.m.gdp, e.world.region(r).pop.total(), people(&e), e.world.country(de).econ.m.debt, e.world.country(pl).econ.m.debt);
    let (output, wage) = (e.world.region(r).econ.gdp_y, e.world.country(pl).econ.m.wage);
    edit(&mut e, "editor.border", json!({"regions": ["DEU-SN"], "country": "POL"})).unwrap();
    run(&mut e, 1);
    assert_eq!(e.world.owner(r), pl);
    assert!(output > 0.0 && wage > 0.0);
    assert!((people(&e) / before.3 - 1.0).abs() < 0.005, "world population {} → {}", before.3, people(&e));
    assert!(e.world.country(de).econ.m.debt < before.4 && e.world.country(pl).econ.m.debt > before.5);
    assert_eq!(e.world.territory.past.len(), 1);
    assert!(e.world.territory.stamp > 0);
    run(&mut e, 12);
    let (g, p) = (e.world.country(de).econ.m.gdp / before.0, e.world.country(pl).econ.m.gdp / before.1);
    println!("GDP after a year: DEU ×{g:.3}, POL ×{p:.3}; POL unemployment {:.3}, inflation {:.3}", e.world.country(pl).econ.m.unemployment, e.world.country(pl).econ.m.inflation);
    assert!((0.8..1.08).contains(&g) && (1.02..1.5).contains(&p), "DEU {g:.3} POL {p:.3}");
}

#[test]
fn a_state_under_the_deficit_procedure_takes_and_gives_land() {
    for (region, to, held) in [("DEU-SN", "POL", "POL"), ("POL-DS", "DEU", "POL")] {
        let mut e = game(2027, 6);
        run(&mut e, 2);
        let r = at(&e, region);
        let (from, to, held) = (e.world.owner(r), who(&e, to), who(&e, held));
        let under = |c: CountryId| e.world.country(c).econ.x.fiscal.procedure.is_some();
        assert!(under(from) != under(to), "{region}: one side of the border is under the procedure and the other is not");
        let sums = |e: &Engine| {
            let (a, b) = (&e.world.country(from).econ, &e.world.country(to).econ);
            [(&a.x.output, &b.x.output), (&a.supply, &b.supply)].map(|(x, y)| x.iter().zip(y).map(|(x, y)| x + y).collect::<Vec<f64>>())
        };
        let terms = |e: &Engine| { let c = &e.world.country(held).econ; let p = c.x.fiscal.procedure.as_ref().unwrap(); [p.base / c.m.gdp, p.path / c.m.gdp, p.raised / c.m.gdp] };
        let (was, ruled) = (sums(&e), terms(&e));
        let name = e.data.countries[to.i()].iso3.clone();
        edit(&mut e, "editor.border", json!({"regions": [region], "country": name})).unwrap();
        edit(&mut e, "editor.settle", json!({})).unwrap();
        assert_eq!(e.world.owner(r), to);
        let now = (sums(&e), terms(&e));
        println!("{region}: base, path and raised to output {ruled:.4?} before, {:.4?} after", now.1);
        for (what, (x, y)) in ["output", "supply"].iter().zip(was.iter().zip(&now.0)) {
            for (n, (x, y)) in x.iter().zip(y).enumerate() { assert!((x - y).abs() <= 1e-6 * x.abs().max(1e-9), "{region}: {what} {n} of the two states {x} before and {y} after"); }
        }
        for (x, y) in ruled.iter().zip(&now.1) { assert!((x - y).abs() < 1e-6, "{region}: {ruled:?} before, {:?} after", now.1); }
        run(&mut e, 1);
    }
}

#[test]
fn what_was_paid_ahead_is_owed_by_those_who_got_it() {
    let mut e = game(2027, 7);
    run(&mut e, 1);
    let es = who(&e, "ESP");
    act(&mut e, es, "economy.pay_ahead", json!({"kind": "pensions", "part": 0.3, "months": 4.0})).unwrap();
    run(&mut e, 3);
    let owed = |e: &Engine, c: CountryId| e.world.country(c).econ.x.ahead.owed;
    let (was, people) = (owed(&e, es), e.world.country(es).population());
    assert!(was > 0.0);
    edit(&mut e, "editor.border", json!({"regions": ["ESP-CT"], "state": "CAT", "coin": "keep", "basis": "consent"})).unwrap();
    edit(&mut e, "editor.settle", json!({})).unwrap();
    let ct = who(&e, "CAT");
    let (left, gone) = (owed(&e, es), owed(&e, ct));
    println!("owed {was:.1} by all, {left:.1} by Spain and {gone:.1} by Catalonia");
    assert!(((left + gone) / was - 1.0).abs() < 1e-6, "{was} {left} {gone}");
    assert!((gone / was - e.world.country(ct).population() / people).abs() < 0.01);
    let ratio = |e: &Engine| owed(e, es) / e.world.country(es).econ.m.gdp;
    let before = ratio(&e);
    ni_economy::money::rescale(&mut e.world, es, 1000.0);
    assert!((ratio(&e) / before - 1.0).abs() < 1e-6, "{before} {}", ratio(&e));
}

#[test]
fn a_new_state_lives_two_years() {
    for (iso, regions, coin) in [("CAT", "ESP-CT", "own"), ("SCT", "GBR-SCT", "keep")] {
        let mut e = game(2027, 9);
        run(&mut e, 1);
        let n = e.world.countries.len();
        let from = e.world.owner(at(&e, regions));
        let pop = people(&e);
        edit(&mut e, "editor.border", json!({"regions": [regions], "state": iso, "coin": coin, "basis": "consent", "army": 0.5, "support": 0.6})).unwrap();
        run(&mut e, 1);
        assert_eq!((e.world.countries.len(), e.data.countries.len()), (n + 1, n + 1));
        let c = who(&e, iso);
        assert!((people(&e) / pop - 1.0).abs() < 0.005);
        let x = e.world.country(c);
        assert!(x.alive() && x.econ.m.gdp > 0.0 && x.military.personnel > 0.0, "{iso}");
        assert_eq!(x.currency.code == e.world.country(from).currency.code, coin == "keep");
        assert!(!x.politics.offices.is_empty(), "{iso} has no government");
        assert!(e.world.territory.statehood(c).unwrap().recognised.len() > 60, "{iso}: {}", e.world.territory.statehood(c).unwrap().recognised.len());
        let start = x.econ.m.gdp_real;
        run(&mut e, 24);
        let x = e.world.country(c);
        println!("{iso}: real GDP ×{:.3}, unemployment {:.3}, inflation {:.3}, debt/GDP {:.2}, legitimacy {:.2}, troops {:.1}", x.econ.m.gdp_real / start, x.econ.m.unemployment, x.econ.m.inflation, x.econ.m.debt / x.econ.m.gdp, x.politics.legitimacy, x.military.personnel);
        assert!((0.6..1.4).contains(&(x.econ.m.gdp_real / start)), "{iso} {:.3}", x.econ.m.gdp_real / start);
        assert!(x.econ.m.unemployment < 0.35 && x.econ.m.inflation.abs() < 0.6);
    }
}

#[test]
fn a_state_without_land_disappears() {
    let mut e = game(2027, 3);
    run(&mut e, 1);
    let (sv, cz) = (who(&e, "SVK"), who(&e, "CZE"));
    let (pop, debt) = (people(&e), e.world.country(cz).econ.m.debt / e.world.country(cz).econ.m.fx);
    let (g, h) = (e.world.country(cz).econ.m.gdp, e.world.country(sv).econ.m.gdp);
    act(&mut e, cz, "nations.unify", json!({"country": "SVK", "into": "us"})).unwrap();
    let cause = e.world.cause(Some(cz), "cause.union", args! {"from" => EntityRef::Country(sv), "to" => EntityRef::Country(cz)}, false);
    if !e.world.territory.queue.iter().any(|x| x.from == sv) {
        let regions = e.world.country(sv).regions.iter().map(|r| r.id).collect();
        let due = e.world.date;
        ni_nations::territory::queue(&mut e.world, Handover { kind: Passing::Union, basis: Basis::Consent, from: sv, to: Some(cz), regions, by: Some(cz), debt: 1.0, army: 1.0, coin: Coin::Keep, support: 0.6, due, cause, ..Default::default() });
    }
    run(&mut e, 4);
    assert!(!e.world.country(sv).alive());
    assert!(e.world.country(cz).econ.m.debt / e.world.country(cz).econ.m.fx > debt);
    assert!((people(&e) / pop - 1.0).abs() < 0.01);
    assert!(e.world.wars.iter().all(|w| w.until.is_some() || !w.attackers.contains(&sv) && !w.defenders.contains(&sv)));
    assert!(e.world.diplomacy.treaties.iter().all(|t| !t.members.contains(&sv)));
    run(&mut e, 24);
    let x = e.world.country(cz);
    println!("CZE+SVK: GDP ×{:.3} of the sum, unemployment {:.3}, inflation {:.3}", x.econ.m.gdp / (g + h), x.econ.m.unemployment, x.econ.m.inflation);
    assert!((0.75..1.5).contains(&(x.econ.m.gdp / (g + h))));
    let copy = Engine::load(e.data.clone(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    assert_eq!(copy.fingerprint(), e.fingerprint());
}

#[test]
fn a_seized_region_is_not_forgiven() {
    let mut e = game(2027, 4);
    run(&mut e, 1);
    let (hu, ro, r) = (who(&e, "HUN"), who(&e, "ROU"), at(&e, "ROU-NV"));
    let before: Vec<f64> = e.world.slots().map(|c| e.world.diplomacy.score(hu, c)).collect();
    edit(&mut e, "editor.border", json!({"regions": ["ROU-NV"], "country": "HUN", "kind": "annexation", "basis": "conquest"})).unwrap();
    run(&mut e, 1);
    let x = e.world.territory.contest(r).expect("a border dispute").clone();
    let total = e.world.country_ids().count();
    println!("annexation recognised by {} of {total}", x.accepted.len());
    assert!(x.accepted.len() * 5 < total && !x.accepted.contains(&ro));
    assert!(e.world.territory.claim(ro, r) > 0.5);
    let colder = e.world.country_ids().filter(|c| *c != hu && !x.accepted.contains(c)).filter(|c| e.world.diplomacy.score(hu, *c) < before[c.i()] - 3.0).count();
    assert!(colder * 2 > total, "colder relations with {colder}");
    let agenda = ni_nations::orgs::agenda::issues(&e.world);
    assert!(agenda.iter().any(|i| i.key == "annexation" && i.target == hu), "organisations do not see the annexation");
    act(&mut e, ro, "nations.recognise", json!({"country": "HUN", "step": "accept"})).unwrap();
    assert_eq!(e.world.territory.claim(ro, r), 0.0);
    run(&mut e, 12);
}

#[test]
fn peace_can_move_a_border() {
    let mut e = game(2027, 6);
    run(&mut e, 1);
    let (ru, ua) = (who(&e, "RUS"), who(&e, "UKR"));
    let i = e.world.wars.iter().position(|w| w.until.is_none() && w.attackers.contains(&ru) && w.defenders.contains(&ua)).unwrap();
    let held: Vec<RegionId> = e.world.country(ua).regions.iter().filter(|r| r.occupied_by == Some(ru)).map(|r| r.id).collect();
    assert!(!held.is_empty() && held.len() < e.world.country(ua).regions.len());
    let pop = people(&e);
    ni_nations::war::settle(&mut e.world, &data(2027), i, "cession", ru, 0.0);
    run(&mut e, 2);
    for r in &held { assert_eq!(e.world.owner(*r), ru); assert_eq!(e.world.region(*r).occupied_by, None); }
    assert!(e.world.territory.past.iter().all(|h| h.basis == Basis::Treaty));
    assert!((people(&e) / pop - 1.0).abs() < 0.01);
    run(&mut e, 12);
    println!("after a year: UKR GDP {:.0}, RUS {:.0}, recognised by {}", e.world.country(ua).econ.m.gdp / e.world.country(ua).econ.m.fx, e.world.country(ru).econ.m.gdp / e.world.country(ru).econ.m.fx, e.world.territory.contests.last().map_or(0, |x| x.accepted.len()));
}

#[test]
fn a_referendum_follows_its_people() {
    let mut e = game(2027, 8);
    run(&mut e, 1);
    let (uk, sct) = (who(&e, "GBR"), at(&e, "GBR-SCT"));
    let (d, w) = (e.data.clone(), &e.world);
    let ask = |w: &World, r: &str| ni_nations::territory::poll::support(w, &d, d.find_region(r).unwrap(), Question::Independence, None, true);
    let (scots, tibet, sachsen, tatar) = (ask(w, "GBR-SCT"), ask(w, "CHN-XZ"), ask(w, "DEU-SN"), ask(w, "RUS-TA"));
    println!("for independence: Scotland {:.3}, Tibet {:.3}, Saxony {:.3}, Tatarstan {:.3}", scots.yes, tibet.yes, sachsen.yes, tatar.yes);
    assert!((0.38..0.56).contains(&scots.yes) && tibet.yes > 0.5 && sachsen.yes < 0.2 && tatar.yes < 0.5);
    act(&mut e, uk, "nations.referendum", json!({"region": "GBR-SCT", "question": "independence"})).unwrap();
    let mut copy = Engine::load(e.data.clone(), ni_server::systems(), ni_server::brain(), &e.save().unwrap()).unwrap();
    copy.paranoid = true;
    for _ in 0..10 { e.step_month(&[]); copy.step_month(&[]); assert_eq!(e.fingerprint(), copy.fingerprint()); }
    sound(&e);
    let p = e.world.territory.polls.last().unwrap();
    assert!(p.held && p.turnout > 0.4);
    assert_eq!(e.world.owner(sct) != uk, p.yes > 0.5);
    println!("referendum: {:.3} yes, turnout {:.3}", p.yes, p.turnout);
}

#[test]
fn a_quiet_world_keeps_its_borders() {
    let mut e = game(2027, 1);
    let owners: Vec<_> = e.world.region_loc.clone();
    let taiwan = who(&e, "TWN");
    let island = e.world.territory.claims.len();
    assert!(island == 6 && e.world.territory.claims.iter().all(|c| e.world.region_loc[c.region.i()].0 == taiwan));
    run(&mut e, 12);
    assert_eq!(owners, e.world.region_loc);
    let t = &e.world.territory;
    assert!(t.queue.is_empty() && t.past.is_empty() && t.polls.is_empty() && t.crises.is_empty() && t.exiles.is_empty(), "{:?}", t.crises);
    assert_eq!((t.claims.len(), t.states.len(), t.contests.len()), (island, 1, 1));
}

fn victims(e: &Engine, me: CountryId) -> std::collections::BTreeSet<CountryId> {
    let mut seen = std::collections::BTreeSet::new();
    while let Some(x) = ni_tech::theft_wish(&e.world, &e.data, me, |o| if seen.contains(&o) { (0.0, 1e9) } else { (1.0, 0.0) }) { if !seen.insert(x.from) { break; } }
    seen
}

#[test]
fn the_world_goes_on_without_the_states_that_ended() {
    let mut e = game(2027, 13);
    run(&mut e, 1);
    let ended = [("SVK", "CZE"), ("BTN", "IND"), ("LSO", "ZAF")].map(|(x, heir)| (who(&e, x), heir));
    for (x, heir) in ended {
        let regions: Vec<&str> = e.world.country(x).regions.iter().map(|r| e.data.regions[r.id.i()].id.as_str()).collect();
        let order = json!({"regions": regions, "country": heir, "kind": "union", "basis": "consent"});
        edit(&mut e, "editor.border", order).unwrap();
    }
    run(&mut e, 12);
    let gone = ended.map(|x| x.0);
    println!("{} states, ended {gone:?}", e.world.countries.len());
    assert!(gone.iter().all(|x| !e.world.country(*x).alive()));
    let mut asked = 0;
    for me in ["POL", "CHN", "RUS", "IND", "IRN"].map(|k| who(&e, k)) {
        for x in victims(&e, me) {
            let found = ni_tech::theft_wish(&e.world, &e.data, me, |o| if o == x { (1.0, 0.0) } else { (0.0, 1e9) }).unwrap();
            assert!(!gone.contains(&x) && found.from == x, "{}: {} is worth robbing, {} was chosen", e.world.country(me).iso3, e.world.country(x).iso3, e.world.country(found.from).iso3);
            asked += 1;
        }
    }
    println!("{asked} victims weighed");
    assert!(asked > 0);
}

#[test]
fn union_and_breakup_repeat_exactly() {
    let play = || {
        let mut e = game(2027, 11);
        run(&mut e, 1);
        edit(&mut e, "editor.border", json!({"regions": ["TUR-TRC", "TUR-TRB"], "state": "KRD", "kind": "secession", "basis": "declaration", "coin": "own", "army": 0.3, "support": 0.7})).unwrap();
        edit(&mut e, "editor.border", json!({"regions": ["RUS-CAU"], "state": "CCN", "kind": "secession", "basis": "declaration", "coin": "keep", "army": 0.3, "support": 0.6})).unwrap();
        run(&mut e, 8);
        let k = who(&e, "KRD");
        edit(&mut e, "editor.border", json!({"regions": ["TUR-TRC", "TUR-TRB"], "country": "TUR", "kind": "restitution", "basis": "conquest"})).unwrap();
        run(&mut e, 6);
        assert!(!e.world.country(k).alive());
        assert!(e.world.territory.statehood(k).unwrap().ended.is_some());
        e.fingerprint()
    };
    assert_eq!(play(), play());
}

#[test]
fn people_keep_their_names_and_newcomers_match_the_culture() {
    let mut e = game(2027, 9);
    run(&mut e, 1);
    let before: Vec<(String, String)> = e.world.people.iter().map(|p| (p.first.clone(), p.last.clone())).collect();
    for (iso, regions) in [("SCT", json!(["GBR-SCT"])), ("CAT", json!(["ESP-CT"])), ("KRD", json!(["TUR-TRC", "TUR-TRB"]))] {
        edit(&mut e, "editor.border", json!({"regions": regions, "state": iso, "kind": "secession", "basis": "consent", "coin": "keep", "army": 0.4, "support": 0.6})).unwrap();
    }
    run(&mut e, 6);
    for (p, (first, last)) in e.world.people.iter().zip(&before) { assert!(&p.first == first && &p.last == last, "{first} {last} became {} {}", p.first, p.last); }
    let map = e.data.extra("people/cultures.json").unwrap();
    for (iso, home) in [("SCT", "GBR"), ("CAT", "ESP"), ("KRD", "TUR")] {
        let c = who(&e, iso);
        let mut known = std::collections::BTreeSet::new();
        for k in [iso, home] {
            for culture in map["countries"][k].as_object().unwrap().keys() {
                for raw in e.data.extra(&format!("people/names/{culture}.json")).unwrap()["last"].as_array().unwrap() { for x in raw.as_str().unwrap().split(['|', '/']) { known.insert(x.to_string()); } }
            }
        }
        let people: Vec<&Person> = e.world.people.iter().filter(|p| p.country == c).collect();
        let odd: Vec<String> = people.iter().filter(|p| !known.contains(&p.last)).map(|p| format!("{} {}", p.first, p.last)).collect();
        println!("{iso}: {} people, {} new, unusual names {odd:?}", people.len(), people.iter().filter(|p| p.id.i() >= before.len()).count());
        assert!(people.len() > 10 && odd.len() * 20 <= people.len(), "{iso}: {odd:?}");
    }
}

#[test]
fn every_text_exists_in_both_languages() {
    let d = data(2027);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = vec!["ni-nations/src/territory/mod.rs", "ni-nations/src/territory/poll.rs", "ni-nations/src/territory/acts.rs", "ni-nations/src/territory/view.rs"];
    files.extend(["ni-politics/src/territory.rs", "ni-people/src/territory.rs", "ni-society/src/territory.rs", "ni-economy/src/territory.rs", "ni-military/src/territory.rs"]);
    let mut missing = vec![];
    for f in files {
        for s in std::fs::read_to_string(root.join(f)).unwrap().split('"').skip(1).step_by(2) {
            let known = ["why.", "warn.", "cause.", "result.", "memory.", "option.", "basis.", "question.", "claim."].iter().any(|p| s.starts_with(p) && s.len() > p.len() && !s.contains('{'));
            if known && !d.has_text(s) { missing.push(s.to_string()); }
            if s.starts_with("territory.") && !(d.has_text(&format!("event.{s}.title")) && d.has_text(&format!("event.{s}.body"))) { missing.push(format!("event.{s}")); }
        }
    }
    for a in ni_nations::territory::acts::defs() {
        for k in [format!("action.{}", a.id), format!("action.{}.desc", a.id)] { if !d.has_text(&k) { missing.push(k); } }
    }
    for x in Basis::ALL { if !d.has_text(&format!("basis.{}", x.id())) { missing.push(x.id().into()); } }
    for x in Passing::ALL { if !d.has_text(&format!("passing.{}", x.id())) { missing.push(x.id().into()); } }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn yugoslavia_falls_apart() {
    let mut e = game(2000, 2);
    let yu = who(&e, "SRB");
    assert!(e.data.find_country("MNE").is_none() && e.data.find_country("KOS").is_none());
    run(&mut e, 1);
    act(&mut e, yu, "nations.release_region", json!({"region": "MNE-PC", "debt": 0.5, "coin": "own"})).unwrap();
    run(&mut e, 4);
    let me = who(&e, "MNE");
    assert_eq!(e.world.country(me).regions.len(), 2);
    assert_eq!(e.world.owner(at(&e, "MNE-NO")), me);
    run(&mut e, 24);
    println!("Montenegro: GDP {:.0} m USD, unemployment {:.3}, inflation {:.3}; movements: {:?}", e.world.country(me).econ.m.gdp / e.world.country(me).econ.m.fx, e.world.country(me).econ.m.unemployment, e.world.country(me).econ.m.inflation, e.world.territory.crises.iter().map(|x| (e.data.regions[x.regions[0].i()].id.clone(), x.stage.clone(), x.support)).collect::<Vec<_>>());
}
