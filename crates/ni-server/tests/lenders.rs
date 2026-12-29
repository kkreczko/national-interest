use ni_core::prelude::*;
use ni_server::{cards::card, programme::enact, game::{Game, Meta}};
use serde_json::{json, Value};
use std::sync::Arc;

const AT: [&str; 5] = ["ITA", "POL", "ZAF", "HUN", "GEO"];
const SEEDS: [u64; 3] = [1, 2, 3];
const YEARS: i32 = 5;

#[derive(Clone, Default, Debug)]
struct Seen { law: f64, courts: f64, spread: f64, bond: f64, direct: f64, built: f64, parts: Vec<(String, f64)> }

fn world(d: &Arc<GameData>, seed: u64, law: Option<&str>) -> Vec<Seen> {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for iso in AT { if let Some(text) = law { let (points, _) = enact(&mut e, d.find_country(iso).unwrap(), text).unwrap(); for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()) && p["done"].as_array().is_some_and(|l| !l.is_empty()), "{iso} could not read: {text}: {p}"); } } }
    for _ in 0..YEARS * 12 { e.step_month(&[]); }
    let first = d.find_country(AT[0]).unwrap();
    let meta: Meta = serde_json::from_value(json!({"name": "lenders", "mode": "play", "lang": "en", "players": [{"id": 0, "name": "me", "country": first, "turn_months": 1, "ready": false, "online": true, "interrupt": 60.0}]})).unwrap();
    let g = Game { engine: e, meta };
    AT.iter().map(|iso| {
        let id = d.find_country(iso).unwrap();
        let c = g.engine.world.country(id);
        let x = &c.econ.x;
        let r: Value = card(&g, Viewer { country: Some(id), omniscient: true }, &json!({"topic": "spread", "subject": EntityRef::Country(id)})).unwrap();
        let parts = r["parts"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap_or_default().to_string(), p["value"].as_f64().unwrap_or(0.0))).collect();
        Seen { law: c.bureaus.fair, courts: c.policies[d.policy("judicial_independence").i()], spread: x.spread, bond: c.econ.m.bond_yield, direct: x.direct[1], built: x.final_year.iter().map(|v| v[2]).sum::<f64>() / x.final_year.len().max(1) as f64 * 12.0 / c.econ.m.gdp, parts }
    }).collect()
}

fn holds(name: &str, sign: f64, moved: &[f64], quiet: &[f64]) -> Vec<String> {
    let n = moved.len() as f64;
    let mean = moved.iter().sum::<f64>() / n;
    let error = (moved.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
    let still = quiet.iter().map(|v| v.abs()).sum::<f64>() / n;
    let same = moved.iter().filter(|v| **v * sign > 0.0).count();
    println!("{name}: {same} of {} runs of the same sign, mean {mean:+.5}, {:.1} standard errors from zero, {:.1} times the placebo's {still:.5}", moved.len(), mean.abs() / error.max(1e-12), mean.abs() / still.max(1e-12));
    let mut bad = vec![];
    if same < moved.len() { bad.push(format!("{name}: the sign turns")); }
    if mean.abs() < 3.0 * error { bad.push(format!("{name}: within three standard errors")); }
    if mean.abs() < 3.0 * still { bad.push(format!("{name}: under three times the placebo")); }
    bad
}

#[test]
fn a_government_that_breaks_its_courts_pays_more_and_sees_fewer_investors() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let worlds: Vec<[Vec<Seen>; 3]> = SEEDS.iter().map(|seed| std::thread::scope(|s| {
        let runs = [None, Some("Increase lobbying transparency."), Some("Cut judicial independence by 60%.")].map(|law| { let d = &d; s.spawn(move || world(d, *seed, law)) });
        runs.map(|r| r.join().unwrap())
    })).collect();
    let mut moved: [Vec<f64>; 3] = Default::default();
    let mut quiet: [Vec<f64>; 3] = Default::default();
    for (seed, [base, same, with]) in SEEDS.iter().zip(&worlds) {
        for (i, iso) in AT.iter().enumerate() {
            let (a, b, c) = (&base[i], &same[i], &with[i]);
            println!("seed {seed} {iso}: courts {:.2}, {:.2}, {:.2}; rule of law {:.3}, {:.3}, {:.3}; premium {:.4}, {:.4}, {:.4}; yield {:.4}, {:.4}, {:.4}; direct investment {:.4}, {:.4}, {:.4}; all investment {:.4}, {:.4}, {:.4} (untouched, placebo, law)", a.courts, b.courts, c.courts, a.law, b.law, c.law, a.spread, b.spread, c.spread, a.bond, b.bond, c.bond, a.direct, b.direct, c.direct, a.built, b.built, c.built);
            for (name, v) in &c.parts { let old = b.parts.iter().find(|p| p.0 == *name).map_or(0.0, |p| p.1); if (v - old).abs() > 5e-5 { println!("    {name}: {:+.2} points under the placebo, {:+.2} under the law", 100.0 * old, 100.0 * v); } }
            for (k, f) in [(|x: &Seen| x.spread) as fn(&Seen) -> f64, |x| x.direct.max(1e-9).ln(), |x| x.built].into_iter().enumerate() { moved[k].push(f(c) - f(b)); quiet[k].push(f(b) - f(a)); }
        }
    }
    let mut bad = holds("premium", 1.0, &moved[0], &quiet[0]);
    bad.extend(holds("logarithm of direct investment", -1.0, &moved[1], &quiet[1]));
    println!("not claimed, only shown: {:?}", holds("all investment to output", -1.0, &moved[2], &quiet[2]));
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn nothing_is_priced_before_the_rule_of_law_moves() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let e = ni_server::new_engine(d.clone(), 1, "en");
    let r = lend_rules(&d);
    assert!(r.starts.len() > 1 && r.law > 0.0 && r.direct > 0.0);
    for c in e.world.countries.iter().filter(|c| c.alive()) {
        assert!(c.bureaus.turned(r.law_span).abs() < 1e-9 && (c.econ.x.direct[0] - c.econ.x.direct[1]).abs() < 1e-9 && c.econ.x.direct[0] > 0.0 && c.econ.x.direct[2] <= 1.0, "{}: {:?}", c.iso3, c.econ.x.direct);
    }
}

#[test]
fn the_cards_name_the_rule_of_law_in_both_languages() {
    let d = GameData::load(&GameData::locate()).unwrap();
    for k in ["card.spread_law", "card.law_evidence", "card.direct_usual", "card.direct_share", "concept.rule_of_law", "concept.rule_of_law.about", "concept.direct_investment", "concept.direct_investment.about"] { assert!(d.has_text(k), "{k}"); }
}
