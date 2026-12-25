use ni_core::{genesis::START_YEAR, prelude::*};
use std::{path::Path, sync::Arc};

const SLAVIC: [&str; 4] = ["RUS", "UKR", "BLR", "BGR"];

fn engine(seed: u64, lang: &str) -> Engine {
    let d = Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), START_YEAR).unwrap());
    let mut e = ni_server::new_engine(d, seed, lang);
    for _ in 0..2 { e.step_month(&[]); }
    e
}
fn people<'a>(e: &'a Engine, iso: &str) -> Vec<&'a Person> {
    let c = e.data.find_country(iso).unwrap();
    e.world.people.iter().filter(|p| p.country == c).collect()
}
fn polish(name: &str) -> bool {
    let n = name.to_lowercase();
    n.chars().any(|c| "ąćęłńóśźżw".contains(c)) || ["sz", "cz", "iej"].iter().any(|x| n.contains(x))
}
fn show(e: &Engine, iso: &str, method: &str, lang: &str) -> String {
    let c = e.data.find_country(iso).unwrap();
    let v = Viewer { country: Some(c), omniscient: true };
    e.query(v, method, &json!({"country": iso, "lang": lang, "person": EntityRef::Person(people(e, iso)[0].id)})).unwrap_or_else(|x| panic!("{method}: {x}")).to_string()
}

#[test]
fn eastern_names_follow_the_language_of_the_game() {
    let mut e = engine(5, "en");
    for iso in SLAVIC {
        let p = people(&e, iso);
        assert!(p.len() > 60, "{iso}: {}", p.len());
        let shown = |x: &Person, l: &str| e.world.name(&e.data, EntityRef::Person(x.id), l);
        for x in &p {
            assert!(!polish(&shown(x, "en")), "{iso}: {} in an English game", shown(x, "en"));
            for r in &x.family { assert!(!polish(spelled(&r.name, "en")), "{iso}: {} in an English family", r.name); }
        }
        let kept = p.iter().filter(|x| polish(&shown(x, "pl"))).count();
        assert!(kept * 2 > p.len(), "{iso}: only {kept} of {} names keep a Polish form", p.len());
    }
    let ruler = |e: &Engine| ["pl", "en"].map(|l| e.world.name(&e.data, EntityRef::Person(e.world.country(e.data.find_country("RUS").unwrap()).politics.leader()), l));
    assert_eq!(ruler(&e), ["Maksim Tierientjew", "Maksim Terentyev"]);
    for (lang, yes, no) in [("en", "Terentyev", "Tierientjew"), ("pl", "Tierientjew", "Terentyev")] {
        e.world.settings.lang = lang.into();
        for method in ["politics.government", "people.list", "politics.succession"] {
            let text = show(&e, "RUS", method, lang);
            assert!(text.contains(yes) && !text.contains(no), "{method} in {lang}");
        }
    }
}

fn unlinked(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        out.push_str(&rest[..i]);
        out.push_str(rest[i + 2..i + j].split_once('|').map_or(&rest[i + 2..i + j], |x| x.1));
        rest = &rest[i + j + 2..];
    }
    out + rest
}

#[test]
fn no_view_or_event_shows_both_spellings() {
    let mut e = engine(6, "en");
    for _ in 0..10 { e.step_month(&[]); }
    for lang in ["en", "pl"] {
        e.world.settings.lang = lang.into();
        for iso in SLAVIC {
            for method in ["politics.government", "politics.parties", "politics.people", "politics.powers", "politics.succession", "politics.assessment", "people.list", "people.person", "people.newspaper", "people.media", "society.faith", "military.forces", "crisis.current", "nations.orgs"] {
                let text = unlinked(&show(&e, iso, method, lang));
                assert!(!text.contains('|'), "{method} for {iso} in {lang}: {:?}", text.find('|').map(|i| text.chars().skip(i.saturating_sub(60)).take(120).collect::<String>()));
            }
        }
        for x in &e.world.events {
            let text = e.world.render(&e.data, lang, &format!("event.{}", x.key), &x.args);
            assert!(!text.contains('|'), "{}: {text}", x.key);
        }
    }
}

#[test]
fn names_come_from_the_culture_of_the_country() {
    let e = engine(7, "en");
    for (iso, culture) in [("GBR", "english"), ("FRA", "french"), ("USA", "american"), ("POL", "polish")] {
        let given = e.data.extra(&format!("people/names/{culture}.json")).unwrap();
        let last: Vec<&str> = given["last"].as_array().unwrap().iter().filter_map(Value::as_str).flat_map(|x| x.split(['|', '/'])).collect();
        let setup = e.data.extra(&format!("politics/{iso}.json")).unwrap();
        let written: Vec<&str> = setup["parties"].as_array().unwrap().iter().map(|p| &p["leader"]).chain([&setup["president"]["name"], &setup["ruler"]["name"], &setup["ruler"]["heir"]["name"]]).filter_map(Value::as_str).collect();
        let p = people(&e, iso);
        assert!(p.len() > 60);
        for x in p { assert!(last.contains(&x.last.as_str()) || written.contains(&x.name().as_str()), "{iso}: {} is not a name from this country", x.name()); }
    }
}
