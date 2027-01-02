mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

fn led(e: &mut Engine, c: CountryId) { e.world.country_mut(c).controller = Controller::Player { player: 0 }; rich(e, c); }
fn politician(e: &Engine, c: CountryId) -> PersonId { e.world.people.iter().filter(|p| p.country == c && p.active() && p.office.is_none() && p.party.is_some() && e.world.country(c).politics.leader() != p.id).max_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id }
fn hidden(e: &mut Engine, p: PersonId, key: &str, severity: f64) -> usize {
    e.world.person_mut(p).secrets.push(Secret { key: key.into(), args: args! {"year" => 2020}, severity, known_by: vec![], public: false, fake: false });
    e.world.person(p).secrets.len() - 1
}
fn file(e: &Engine, c: CountryId, p: PersonId) -> Value { e.query(me(c), "people.files", &json!({"about": E::Person(p)})).unwrap().as_array().unwrap().first().cloned().unwrap_or_default() }

#[test]
fn what_an_operation_finds_stays_in_a_file_after_it_ends() {
    let mut e = engine(1);
    let c = id("POL");
    led(&mut e, c);
    let p = politician(&e, c);
    e.world.person_mut(p).secrets.clear();
    e.world.ties.cut(E::Person(p), |t| t.hidden);
    let firm = e.world.country(c).firms[0].id;
    e.world.ties.add(Tie { from: E::Person(p), to: E::Firm(firm), kind: TieKind::Owes, strength: 0.6, since: e.world.date, hidden: true, known_to: vec![] });
    assert!(file(&e, c, p).is_null(), "nothing is known yet");
    let op = e.execute(cmd(c, "people.surveil", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    for _ in 0..4 { e.step_month(&[]); }
    assert_eq!(e.world.ops[op].status, OpStatus::Succeeded);
    let f = file(&e, c, p);
    let leaf = f["leaves"].as_array().unwrap().iter().find(|l| l["key"] == "tie").unwrap().clone();
    assert_eq!((leaf["op"].as_u64(), leaf["names"][0]["id"].clone()), (Some(op as u64), json!(E::Firm(firm))), "{f}");
    assert_eq!(leaf["breach"].as_f64().unwrap() > 0.0, oversight::breach(&e.world.ops[op]) > 0.0);
    assert!(f["strength"].as_f64().unwrap() > 0.0 && !f["knows"].as_array().unwrap().is_empty());
    e.world.country_mut(c).services.findings.clear();
    e.world.country_mut(c).services.watched.clear();
    for _ in 0..2 { e.step_month(&[]); }
    assert!(file(&e, c, p)["leaves"].as_array().unwrap().iter().any(|l| l["key"] == "tie"), "the file outlives the operation and the finding");
}

#[test]
fn a_save_without_files_shows_what_its_services_know() {
    let mut e = engine(2);
    let c = id("DEU");
    rich(&mut e, c);
    let p = politician(&e, c);
    let n = hidden(&mut e, p, "bribe_taken", 0.7);
    let op = e.execute(cmd(c, "people.gather", json!({"person": E::Person(p)}))).unwrap().data["op"].as_u64().unwrap() as usize;
    e.world.ops[op].status = OpStatus::Succeeded;
    e.world.person_mut(p).secrets[n].known_by.push(E::Country(c));
    assert!(e.world.country(c).services.files.is_empty());
    led(&mut e, c);
    let f = file(&e, c, p);
    let leaf = f["leaves"].as_array().unwrap().iter().find(|l| l["text"] == e.data.text("pl", "secret.bribe_taken")).unwrap().clone();
    assert_eq!(leaf["op"].as_u64(), Some(op as u64));
    assert!(e.query(me(c), "people.files", &json!({})).unwrap().as_array().unwrap().iter().any(|x| x["id"] == json!(E::Person(p))));
    assert!(e.query(me(id("FRA")), "people.files", &json!({"country": E::Country(c)})).unwrap().as_array().unwrap().iter().all(|x| x["leaves"].as_array().unwrap().iter().all(|l| l["op"].as_u64() != Some(op as u64))), "another state sees only its own");
}
