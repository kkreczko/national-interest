use ni_core::{genesis::{new_world, START_YEAR}, prelude::*};
use ni_server::game::Shared;
use std::{collections::BTreeMap, path::Path, sync::Arc};

fn load(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), year).unwrap()) }
fn members(d: &GameData, bloc: &str) -> usize { d.countries.iter().filter(|c| c.blocs.iter().any(|b| b == bloc)).count() }
fn off(what: &str, got: f64, want: f64, by: f64) -> Option<String> { (!((got / want - 1.0).abs() <= by)).then(|| format!("{what}: {got:.3} instead of {want:.3}")) }
fn within(what: &str, got: f64, want: f64, by: f64) { if let Some(m) = off(what, got, want, by) { panic!("{m}"); } }

const FACTS: [(i32, &str, f64, f64, f64, f64); 32] = [
    (2000, "USA", 10_000.0, 282.0, 0.56, 0.042), (2000, "CHN", 1_250.0, 1_262.0, 0.157, 0.035), (2000, "DEU", 2_050.0, 82.2, 0.60, 0.083), (2000, "POL", 172.0, 38.4, 0.39, 0.145),
    (2000, "RUS", 240.0, 147.0, 0.90, 0.12), (2000, "JPN", 4_800.0, 126.7, 1.20, 0.047), (2000, "IND", 465.0, 1_050.0, 0.71, 0.076), (2000, "BRA", 630.0, 174.0, 0.62, 0.105),
    (2008, "USA", 14_600.0, 303.0, 0.64, 0.052), (2008, "CHN", 4_100.0, 1_325.0, 0.29, 0.042), (2008, "DEU", 3_600.0, 82.2, 0.64, 0.08), (2008, "POL", 480.0, 38.1, 0.44, 0.084),
    (2008, "RUS", 1_500.0, 142.8, 0.08, 0.062), (2008, "JPN", 4_850.0, 128.0, 1.55, 0.039), (2008, "IND", 1_210.0, 1_190.0, 0.74, 0.076), (2008, "BRA", 1_540.0, 191.0, 0.63, 0.088),
    (2014, "USA", 17_200.0, 317.0, 1.04, 0.068), (2014, "CHN", 10_100.0, 1_368.0, 0.37, 0.043), (2014, "DEU", 3_820.0, 80.8, 0.78, 0.05), (2014, "POL", 530.0, 38.0, 0.56, 0.097),
    (2014, "RUS", 2_170.0, 143.7, 0.12, 0.053), (2014, "JPN", 5_050.0, 127.3, 2.1, 0.038), (2014, "IND", 1_950.0, 1_300.0, 0.68, 0.075), (2014, "BRA", 2_460.0, 201.0, 0.6, 0.07),
    (2022, "USA", 24_800.0, 333.0, 1.24, 0.045), (2022, "CHN", 18_000.0, 1_412.0, 0.47, 0.053), (2022, "DEU", 4_200.0, 83.4, 0.68, 0.034), (2022, "POL", 690.0, 37.4, 0.53, 0.031),
    (2022, "RUS", 2_050.0, 145.0, 0.165, 0.043), (2022, "JPN", 4_650.0, 125.3, 2.3, 0.027), (2022, "IND", 3_250.0, 1_415.0, 0.84, 0.065), (2022, "BRA", 1_800.0, 210.0, 0.89, 0.113),
];

#[test]
fn every_year_starts_from_its_own_figures() {
    let root = load(START_YEAR).root.clone();
    assert_eq!(GameData::starts(&root), vec![2000, 2008, 2014, 2022, START_YEAR]);
    assert!(GameData::load_start(&root, 1871).is_err());
    let mut worlds: BTreeMap<i32, Engine> = BTreeMap::new();
    let mut misses: Vec<String> = vec![];
    for (y, iso, gdp, people, debt, jobless) in FACTS {
        let e = worlds.entry(y).or_insert_with(|| ni_server::new_engine(load(y), 3, "pl"));
        let (d, w) = (&e.data, &e.world);
        assert_eq!((w.date, w.settings.start), (Date::new(y, 1), Date::new(y, 1)));
        let c = w.country(d.find_country(iso).unwrap());
        let tag = |k: &str| format!("{iso} {y} {k}");
        let known = d.countries[d.find_country(iso).unwrap().i()].ind("gdp_musd") / 1e3;
        misses.extend([
            off(&tag("GDP in the data"), known, gdp, 0.1),
            off(&tag("GDP in the game"), c.econ.m.gdp / c.econ.m.fx / 1e3, known, 0.15),
            off(&tag("population"), c.population() / 1e3, people, 0.03),
            off(&tag("debt"), c.econ.m.debt / c.econ.m.gdp, debt, 0.15),
            (!((c.econ.m.unemployment - jobless).abs() < 0.015)).then(|| format!("{}: {:.3} instead of {jobless}", tag("unemployment"), c.econ.m.unemployment)),
        ].into_iter().flatten());
    }
    assert!(misses.is_empty(), "{} figures out of bounds:\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn blocs_borders_and_money_match_the_date() {
    for (y, eu, nato, euro) in [(2000, 15, 19, 11), (2008, 27, 26, 15), (2014, 28, 28, 18), (2022, 27, 30, 19)] {
        let d = load(y);
        assert_eq!((members(&d, "EU"), members(&d, "NATO"), members(&d, "EUROZONE")), (eu, nato, euro), "{y}");
        let has = |iso: &str, b: &str| d.countries[d.find_country(iso).unwrap().i()].blocs.iter().any(|x| x == b);
        assert_eq!(has("POL", "EU"), y >= 2008);
        assert_eq!(has("GBR", "EU"), y < 2022);
        for c in d.countries.iter().filter(|c| c.blocs.iter().any(|b| b == "EUROZONE")) { assert_eq!(c.currency.code, "EUR", "{y} {}", c.iso3); }
        assert_eq!(d.countries[d.find_country("HRV").unwrap().i()].currency.code, "HRK");
        let w = new_world(&d, 1, "pl");
        let held = |r: &str| w.region(d.find_region(r).unwrap()).occupied_by;
        assert_eq!(held("UKR-CRI").is_some(), y == 2022, "{y}");
        assert_eq!(held("UKR-DON"), None);
        assert_eq!(w.wars.len(), match y { 2000 => 3, 2022 => 2, _ => 0 });
        for iso in ["USA", "RUS"] { assert!(w.country(d.find_country(iso).unwrap()).full()); }
    }
}

const OCCUPIED: [(i32, &[&str]); 5] = [(2000, &[]), (2008, &[]), (2014, &[]), (2022, &["UKR-CRI"]), (START_YEAR, &["UKR-CRI", "UKR-DON", "UKR-LUH"])];

#[test]
fn nobody_begins_more_occupied_than_history_says() {
    for (y, known) in OCCUPIED {
        let d = load(y);
        let mut e = ni_server::new_engine(d.clone(), 5, "pl");
        let taken = |w: &World| -> std::collections::BTreeSet<String> { w.countries.iter().flat_map(|c| &c.regions).filter(|r| r.occupied_by.is_some()).map(|r| d.regions[r.id.i()].id.clone()).collect() };
        assert_eq!(taken(&e.world), known.iter().map(|x| x.to_string()).collect(), "{y}");
        for c in e.world.countries.iter().filter(|c| c.alive() && !c.regions.is_empty()) { assert!(c.regions.iter().any(|r| r.occupied_by.is_none()), "{y}: {} begins wholly occupied", c.iso3); }
        for x in &e.world.wars { for (r, share) in &x.front { assert!(*share < 1.0, "{y}: {}", d.regions[r.i()].id); } }
        for _ in 0..12 { e.step_month(&[]); }
        for c in e.world.countries.iter().filter(|c| c.alive() && !c.regions.is_empty()) { assert!(c.regions.iter().any(|r| r.occupied_by.is_none()), "{y}: {} is wholly occupied after a year", c.iso3); }
    }
}

#[test]
fn today_ignores_the_scenarios() {
    let (a, b) = (load(START_YEAR), Arc::new(GameData::load(&load(START_YEAR).root).unwrap()));
    let raw: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(a.root.join("world/countries.json")).unwrap()).unwrap();
    let book = refuge_book(&a);
    let beside = |iso: &str| book.beyond[&START_YEAR].get(iso).into_iter().flatten().map(|(home, _)| book.pair(START_YEAR, iso, home).unwrap().people).sum::<f64>();
    for (c, r) in a.countries.iter().zip(&raw) {
        let (gdp, people) = (r["ind"]["gdp_musd"].as_f64().unwrap(), r["ind"]["population"].as_f64().unwrap());
        assert_eq!(c.ind("gdp_musd"), gdp);
        assert!((c.ind("population") - people - beside(&c.iso3)).abs() < 1e-3, "{}", c.iso3);
    }
    let text = |d: &GameData| serde_json::to_string(&new_world(d, 7, "pl")).unwrap();
    assert!(text(&a) == text(&b));
}

fn two_years(y: i32) {
    let d = load(y);
    let mut e = ni_server::new_engine(d, 11, "pl");
    e.paranoid = true;
    for _ in 0..24 { e.step_month(&[]); }
    assert_eq!(e.world.date, Date::new(y + 2, 1));
    let (gdp, people) = e.world.countries.iter().fold((0.0, 0.0), |a, c| (a.0 + c.econ.m.gdp / c.econ.m.fx, a.1 + c.population()));
    assert!(gdp.is_finite() && gdp > 0.0 && people > 5.9e6, "{y}: {gdp} {people}");
}
#[test] fn two_years_from_2000() { two_years(2000); }
#[test] fn two_years_from_2008() { two_years(2008); }
#[test] fn two_years_from_2014() { two_years(2014); }
#[test] fn two_years_from_2022() { two_years(2022); }

#[test]
fn a_save_remembers_its_start() {
    let dir = std::env::temp_dir().join(format!("ni-starts-{}", std::process::id()));
    let s = Shared::new(load(START_YEAR), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "observer", "start": 2008, "seed": 5, "name": "long-ago"})).unwrap();
    let look = |s: &Shared| s.with(|g| Ok((g.meta.start, g.engine.data.start, g.engine.world.date))).unwrap();
    assert_eq!(look(&s), (2008, 2008, Date::new(2008, 1)));
    s.with(|g| s.save(g, "old-start")).unwrap();
    s.new_game(&json!({"mode": "observer", "seed": 5, "name": "today"})).unwrap();
    assert_eq!(look(&s).0, START_YEAR);
    s.load("old-start").unwrap();
    assert_eq!(look(&s), (2008, 2008, Date::new(2008, 1)));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_first_month_leaves_every_chamber_as_it_was_unless_an_event_says_why() {
    const TOLD: [&str; 7] = ["politics.party_merged", "politics.party_split", "politics.party_switch", "politics.party_dissolved", "politics.party_banned", "politics.election", "politics.party_founded"];
    let mut e = ni_server::new_engine(load(START_YEAR), 11, "en");
    let seats = |e: &Engine| e.world.countries.iter().map(|c| c.politics.parties.iter().map(|q| q.seats).collect::<Vec<_>>()).collect::<Vec<_>>();
    let before = seats(&e);
    e.step_month(&[]);
    for ((c, a), b) in e.world.countries.iter().zip(&before).zip(&seats(&e)) {
        let changed: Vec<usize> = (0..b.len()).filter(|i| a.get(*i) != b.get(*i)).collect();
        let told = e.world.events.iter().any(|x| TOLD.contains(&x.key.as_str()) && x.countries.contains(&c.id));
        assert!(changed.is_empty() || told, "{}: {a:?} became {b:?}", c.iso3);
        assert!(!e.world.events.iter().any(|x| matches!(x.key.as_str(), "politics.party_merged" | "politics.party_dissolved") && x.countries.contains(&c.id)), "{}: a party is gone in the first month", c.iso3);
    }
}

fn unled(e: &Engine) -> Vec<String> {
    let w = &e.world;
    let there = |x: Option<PersonId>, c: CountryId| x.and_then(|x| w.people.get(x.i())).is_some_and(|x| x.country == c && matches!(x.status, LifeStatus::Active | LifeStatus::Arrested) && !x.name().is_empty());
    w.country_ids().filter_map(|c| {
        let p = &w.country(c).politics;
        let seats = [("ruler", w.chief(c)), ("head of government", p.holder(Office::HeadOfGovernment)), ("head of state", p.holder(Office::HeadOfState))];
        let empty: Vec<&str> = seats.iter().filter(|x| !there(x.1, c)).map(|x| x.0).collect();
        (!empty.is_empty()).then(|| format!("{} {}: {}", w.date.0, w.country(c).iso3, empty.join(", ")))
    }).collect()
}

#[test]
fn every_state_at_every_start_is_led_by_a_living_person() {
    for y in GameData::starts(&load(START_YEAR).root) {
        let e = ni_server::new_engine(load(y), 3, "pl");
        let none = unled(&e);
        assert!(none.is_empty(), "{y}: {} states without a head: {}", none.len(), none.join("; "));
        for c in e.world.country_ids() { let p = &e.world.country(c).politics; assert_eq!(e.world.person(p.government.leader).name(), p.government.leader_name, "{y} {}", e.world.country(c).iso3); }
    }
}

#[test]
fn newspapers_talks_and_minds_know_the_leader_of_every_state() {
    use ni_server::{dialogue, editorial, minds::{self, Seat}};
    for y in [2000, START_YEAR] {
        let mut e = ni_server::new_engine(load(y), 3, "en");
        let before: Vec<Option<PersonId>> = e.world.slots().map(|c| e.world.chief(c)).collect();
        e.step_month(&[]);
        let (w, d) = (&e.world, &e.data);
        let rs = ni_people::rules::rules(d);
        let (mut opinions, mut asked, mut sheets) = (0, 0, 0);
        for c in w.country_ids() {
            let iso = &w.country(c).iso3;
            let chief = w.chief(c).unwrap_or_else(|| panic!("{y} {iso}: nobody leads"));
            let name = w.person(chief).called("en");
            assert_eq!(ni_people::attitude::gov(w, c, rs).leader, Some(chief), "{y} {iso}: the government people judge");

            let issue = ni_people::press::paper(w, d, c, w.date.plus(-1), "en");
            for x in editorial::sheets(&e, c, "en", &issue).1 { assert_eq!(x["background"]["leader"], json!(name), "{y} {iso}: the background of the newspaper"); sheets += 1; }
            if before[c.i()] == Some(chief) {
                for a in w.country(c).media.iter().flat_map(|m| &m.articles).filter(|a| a.key.starts_with("press.opinion.")) {
                    assert_eq!(a.args.get("leader"), Some(&json!(EntityRef::Person(chief))), "{y} {iso}: the leader in a column");
                    opinions += 1;
                }
            }

            let other = CountryId(if c.0 == 0 { 1 } else { 0 });
            assert!(dialogue::speaks_for_state(w, other, chief), "{y} {iso}: the leader does not speak for the state");
            let talk = ni_people::talk::persona(w, &e.ctx(), Viewer { country: Some(c), omniscient: false }, w.chief(other).unwrap());
            assert_eq!(talk["talks_to"]["leader"], json!(name), "{y} {iso}: the one who talks");

            let seat = Seat { country: c, kind: MindKind::State, field: String::new(), profile: None };
            if let Some(q) = minds::question(&e, &seat) {
                assert_eq!(q.actor, EntityRef::Person(chief), "{y} {iso}: the mind of the state");
                asked += 1;
            }
        }
        println!("{y}: {opinions} columns, {sheets} sheets, {asked} minds of states");
        assert!(opinions > 0 && asked > 0, "{y}: {opinions} columns, {sheets} sheets, {asked} minds of states");
    }
}

#[test]
fn an_office_is_filled_in_the_month_it_falls_vacant() {
    let mut deaths = 0;
    for seed in [7, 11] {
        let mut e = ni_server::new_engine(load(START_YEAR), seed, "en");
        for month in 1..=12 {
            let before: BTreeMap<CountryId, PersonId> = e.world.country_ids().filter_map(|c| e.world.chief(c).map(|x| (c, x))).collect();
            if month == 2 { for c in e.world.country_ids().step_by(4) { if let Some(x) = e.world.chief(c) { e.world.person_mut(x).born -= 40; } } }
            e.step_month(&[]);
            deaths += before.values().filter(|x| e.world.person(**x).status == LifeStatus::Dead).count();
            let none = unled(&e);
            assert!(none.is_empty(), "seed {seed} month {month}: {}", none.join("; "));
        }
    }
    println!("{deaths} rulers died in office");
    assert!(deaths > 0, "nobody died, so nothing was tested");
}
