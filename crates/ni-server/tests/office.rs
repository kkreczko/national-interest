use ni_core::prelude::*;
use ni_server::{game::Shared, office::{self, Office}, views::handle};
use std::{path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn game(name: &str) -> (Arc<Shared>, std::path::PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("office-{name}-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    (s, dir)
}

#[test]
fn every_figure_with_a_card_is_written_down_once_a_month() {
    let d = data();
    let me = d.find_country("POL");
    let mut e = ni_server::new_engine(d.clone(), 7, "en");
    let mut o = Office::default();
    for _ in 0..3 { o.take(&e, me); o.take(&e, me); e.step_month(&[]); }
    assert_eq!(o.months, 3);
    assert!(o.lines.len() > 150, "{} of {} figures", o.lines.len(), office::topics(&d).len());
    assert!(o.lines.values().all(|v| v.len() <= 3) && o.lines["balance_gdp"].len() == 3);
    let m = &e.world.country(me.unwrap()).econ.m;
    assert!((f64::from(o.lines["balance_gdp"][2]) - (m.revenue - m.spending) / m.gdp).abs() < 0.05);
    let own = e.world.country(me.unwrap());
    assert_eq!(o.regions.len(), own.regions.len());
    assert!(o.regions.values().all(|r| office::PLACES.iter().all(|k| r[*k].len() == 3 && r[*k].iter().all(|v| v.is_finite()))));
    let share = own.regions.iter().map(|r| f64::from(o.regions[&r.id.0]["output"][2]) * r.pop.total()).sum::<f64>() / own.population();
    assert!((share - 1.0).abs() < 0.02, "the regions make the average of the state, {share}");
    let before = o.clone();
    e.world.country_mut(me.unwrap()).history.get_mut("wage").unwrap().iter_mut().for_each(|x| *x /= 4.0);
    o.take(&e, me);
    let (money, share) = ("balance", "balance_gdp");
    assert!((o.lines[money][0] / before.lines[money][0] - 0.25).abs() < 1e-4 && o.lines[share][0] == before.lines[share][0]);
    o.take(&e, d.find_country("DEU"));
    assert_eq!((o.country, o.months), (d.find_country("DEU"), 1));
}

#[test]
fn the_office_names_the_figures_of_a_law_and_goes_with_the_save() {
    let (s, dir) = game("law");
    let d = data();
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p);
    let list = ask("office.figures", json!({})).unwrap();
    let ids: Vec<&str> = list.as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert!(ids.contains(&"inflation") && ids.contains(&"balance_gdp") && list.as_array().unwrap().iter().all(|x| x["name"].as_str().is_some_and(|n| !n.is_empty() && !n.starts_with("concept."))));
    let me = d.find_country("POL").unwrap();
    s.with_idle(|g| { let date = g.engine.world.date; g.engine.world.country_mut(me).politics.laws.push(Law { title: "VAT".into(), ops: vec![LawOp::SetPolicy { policy: "vat".into(), value: 0.2 }], date, cause: Default::default(), previous: vec![], decree: false, repealed: false }); Ok(()) }).unwrap();
    let laws = ask("office.laws", json!({})).unwrap();
    let figures: Vec<&str> = laws[0]["figures"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert!(figures.contains(&"inflation") && figures.contains(&"revenue") && !figures.contains(&"crime"), "{figures:?}");
    assert_eq!(ask("office.series", json!({"topics": ["nothing"]})).unwrap_err(), "the office keeps no figure “nothing”");
    let kept = ask("office.series", json!({"topics": ["balance_gdp"]})).unwrap();
    ask("game.save", json!({"name": "kept"})).unwrap();
    assert!(dir.join("saves/kept.office").exists());
    s.load("kept").unwrap();
    assert_eq!(ask("office.series", json!({"topics": ["balance_gdp"]})).unwrap(), kept);
    std::fs::remove_file(dir.join("saves/kept.office")).unwrap();
    s.load("kept").unwrap();
    assert_eq!(ask("office.series", json!({"topics": ["balance_gdp"]})).unwrap_err(), "the office keeps no figure “balance_gdp”");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_trial_offers_the_levers_of_the_first_figure_and_puts_doubtful_ones_last() {
    let (s, dir) = game("trial");
    let ask = |from: &str, to: &str| handle(&s, 0, "office.trial", &json!({"from": from, "to": to}));
    let v = ask("crime", "trust").unwrap();
    let levers = v["levers"].as_array().unwrap();
    assert_eq!(levers.last().map(|x| (&x["policy"], &x["both"])), Some((&json!("anticorruption"), &json!(true))));
    assert!(levers.len() > 1 && levers[0]["both"] == false && levers.iter().all(|x| x["from_text"] != x["to_text"]), "{levers:?}");
    assert_eq!(ask("bond_yield", "gini").unwrap()["levers"], json!([]));
    assert_eq!(handle(&s, 0, "office.attempt", &json!({"from": "crime", "to": "gini", "policy": "vat"})).unwrap_err(), "this lever does not move the figure");
    assert_eq!(handle(&s, 0, "office.alone", &json!({})).unwrap_err(), "a rule can be played again after its first year");
    std::fs::remove_dir_all(&dir).ok();
}
