use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{path::Path, sync::{Arc, OnceLock}};

const FIGURES: [&str; 14] = ["growth", "inflation", "unemployment", "balance", "balance_gdp", "debt", "debt_gdp", "bond_yield", "approval", "stability", "fx", "wage", "polls", "trade.balance"];
const ONWARD: [&str; 14] = ["crime", "education", "trust", "prisoners", "prison_cost", "births_per_woman", "net_migration", "crime_toll", "investment", "business", "productivity", "home.price", "visitors", "capital_inflow"];
const MONTHS: usize = 15;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap())).clone() }
fn world(seed: u64, kept: bool) -> Engine {
    let d = data();
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    e.execute(ni_server::game::control(&d, d.find_country("POL").unwrap(), &Controller::Player { player: 0 })).unwrap();
    for c in &mut e.world.countries { c.why.off = !kept; }
    e
}
fn told(e: &Engine) -> Vec<u8> {
    let mut w: World = serde_json::from_value(serde_json::to_value(&e.world).unwrap()).unwrap();
    for c in &mut w.countries { c.why = Default::default(); }
    serde_json::to_vec(&w).unwrap()
}
fn run() -> &'static (Engine, usize) {
    static E: OnceLock<(Engine, usize)> = OnceLock::new();
    E.get_or_init(|| {
        let (mut e, mut led) = (world(11, true), 0);
        let me = data().find_country("POL").unwrap();
        let lead = |e: &Engine| e.world.country(me).politics.government.coalition.first().copied();
        for month in 1..=MONTHS {
            let old = lead(&e);
            e.step_month(&[]);
            led = if lead(&e) == old { led + 1 } else { 0 };
            assert_eq!(e.world.country(me).why.trails.get("polls").map_or(0, |t| t.months.len()), led, "month {month}: the record of polls is that of the party that leads the government");
        }
        (e, led)
    })
}
fn played() -> &'static Engine { &run().0 }

#[test]
fn keeping_the_reasons_changes_no_result() {
    let (mut a, mut b) = (world(3, true), world(3, false));
    let me = data().find_country("POL").unwrap();
    for month in 0..6 {
        if month == 2 { for e in [&mut a, &mut b] { let v = data().policy("vat"); e.world.country_mut(me).policies[v.i()] += 0.02; } }
        a.step_month(&[]);
        b.step_month(&[]);
    }
    let kept: std::collections::BTreeSet<&String> = b.world.countries.iter().flat_map(|c| c.why.trails.keys()).collect();
    assert!(kept.is_empty(), "kept with the record off: {kept:?}");
    assert!(a.world.country(me).why.trails.len() > FIGURES.len());
    assert!(told(&a) == told(&b), "the world is another one when the reasons are kept");
}

#[test]
fn parts_add_up_to_the_change_in_every_state() {
    let e = played();
    let mut seen = 0;
    for c in e.world.countries.iter().filter(|c| c.alive()) {
        for (name, t) in &c.why.trails {
            for months in [1, 12] {
                let Some(x) = t.change(months) else { continue };
                let sum: f64 = x.steps.iter().map(|s| s.value).sum();
                let size = x.moved().max(x.from.abs()).max(x.to.abs()).max(1e-9);
                assert!((sum - (x.to - x.from)).abs() < 1e-6 * size, "{} {name}, {months} months: {} -> {}, parts {sum}", c.iso3, x.from, x.to);
                seen += 1;
            }
            if let Some(v) = ni_core::why::figure(c, name) { assert!((t.months.back().map_or(v, |m| m.value) - v).abs() < 1e-12 * v.abs().max(1.0), "{} {name}: the record ends at another value", c.iso3); }
        }
    }
    assert!(seen > 3000, "{seen}");
    let me = e.world.country(data().find_country("POL").unwrap());
    for f in FIGURES {
        let kept = if f == "polls" { run().1 } else { MONTHS };
        for m in [1, 12] { assert_eq!(me.why.change(f, m).map_or(0, |x| x.months), m.min(kept), "{f}"); }
    }
}

#[test]
fn little_of_a_change_is_left_unexplained() {
    let c = played().world.country(data().find_country("POL").unwrap());
    let mut bad = vec![];
    for f in FIGURES {
        let mut v: Vec<f64> = c.why.trails[f].months.iter().map(|m| { let k = &c.why.trails[f].keys; let (rest, all) = m.steps.iter().fold((0.0, 0.0), |a, s| (a.0 + if k[s.0 as usize].0 == ni_core::why::REST { s.1.abs() as f64 } else { 0.0 }, a.1 + s.1.abs() as f64)); rest / all.max(1e-12) }).collect();
        v.sort_by(f64::total_cmp);
        let (mid, bound) = (v[v.len() / 2], if f == "wage" { 0.1 } else { 0.02 });
        if mid > bound { bad.push(format!("{f}: {:.1}%", mid * 100.0)); }
    }
    for f in ["approval", "stability"] {
        let mut v: Vec<f64> = played().world.countries.iter().filter_map(|c| c.why.change(f, 12)).map(|x| x.rest().abs() / x.moved().max(1e-12)).collect();
        v.sort_by(f64::total_cmp);
        if v[v.len() * 9 / 10] > 0.05 { bad.push(format!("{f} of all states: {:.1}%", v[v.len() * 9 / 10] * 100.0)); }
    }
    assert!(bad.is_empty(), "{}", bad.join(", "));
}

fn game() -> Arc<Shared> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("why-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"name": "why", "mode": "play", "country": "POL", "seed": 11, "lang": "en"})).unwrap();
    s
}

#[test]
fn a_figure_can_be_followed_down_to_its_roots() {
    let s = game();
    let ask = |method: &str, p: Value| handle(&s, 0, method, &p);
    assert!(ask("explain.why", json!({"figure": "inflation"})).is_err());
    s.with_idle(|g| { g.engine.world.countries.clone_from(&played().world.countries); g.engine.world.date = played().world.date; g.engine.world.causes.clone_from(&played().world.causes); g.engine.world.events.clone_from(&played().world.events); g.engine.world.people.clone_from(&played().world.people); Ok(()) }).unwrap();
    let raw = |v: &Value| v.as_str().is_none_or(|t| t.is_empty() || !t.contains(' ') && t.contains('.'));
    let us = EntityRef::Country(data().find_country("POL").unwrap());
    let lead = s.with(|g| Ok(g.engine.world.country(data().find_country("POL").unwrap()).politics.government.coalition[0])).unwrap();
    for lang in ["pl", "en"] {
        for f in FIGURES.iter().chain(&ONWARD).map(|f| if *f == "polls" { EntityRef::Party(data().find_country("POL").unwrap(), lead).to_string() } else { f.to_string() }) {
            for months in [1, 12] {
                let v = ask("explain.why", json!({"figure": f, "months": months, "lang": lang})).unwrap_or_else(|e| panic!("{f}: {e}"));
                let sum: f64 = v["parts"].as_array().unwrap().iter().map(|p| p["value"].as_f64().unwrap()).sum();
                let (a, b) = (v["from"].as_f64().unwrap(), v["to"].as_f64().unwrap());
                assert!((b - a - sum).abs() < 1e-6 * a.abs().max(b.abs()).max(sum.abs()), "{f}: {a} -> {b}, {sum}");
                assert!(!raw(&v["name"]) && v["parts"].as_array().unwrap().iter().all(|p| !raw(&p["name"])), "{lang} {f}: {v}");
            }
            assert_eq!(ask("explain.card", json!({"topic": f, "subject": if f.starts_with("party") { json!(f) } else { json!(us) }})).unwrap()["why"], true, "{f}");
        }
        let top = ask("explain.why", json!({"figure": "inflation", "lang": lang})).unwrap();
        assert_eq!(top["sides"].as_array().unwrap().len(), 2);
        let energy = top["parts"].as_array().unwrap().iter().find(|p| p["key"] == "why.shelf.energy").unwrap()["next"].clone();
        let second = ask("explain.why", json!({"figure": energy, "lang": lang})).unwrap();
        let good = second["parts"].as_array().unwrap().iter().find(|p| p["next"].as_str().is_some_and(|n| n.starts_with("shop."))).unwrap()["next"].clone();
        assert!(ask("explain.why", json!({"figure": good, "lang": lang})).unwrap()["parts"].as_array().unwrap().len() > 3);
        assert!(ask("explain.why", json!({"figure": "supply.natural_gas", "lang": lang})).unwrap()["parts"].as_array().unwrap().iter().any(|p| p["key"].as_str().unwrap().starts_with("country:")));
        let chain = ask("explain.chain", json!({"figure": "inflation", "depth": 4, "lang": lang})).unwrap();
        let rows = chain["rows"].as_array().unwrap();
        assert!(rows.len() > 8 && rows.iter().enumerate().skip(1).all(|(i, r)| r["id"] == i && (r["parent"].as_u64().unwrap() as usize) < i && !raw(&r["name"]) && !r["name"].as_str().unwrap().contains("war.")), "{chain}");
    }
    let list = |v: &Value| v.as_array().unwrap().clone();
    let touched = |f: &str| ask("explain.why", json!({"figure": f, "months": 12})).unwrap()["touches"].clone();
    let moved = list(&touched("inflation")["moved"]);
    assert!(!moved.is_empty());
    for x in &moved {
        let back = ask("explain.why", json!({"figure": x["figure"], "months": 12})).unwrap();
        let from: f64 = list(&back["parts"]).iter().filter(|p| p["next"] == "inflation").map(|p| p["value"].as_f64().unwrap()).sum();
        assert!(!raw(&x["name"]) && (from - x["value"].as_f64().unwrap()).abs() < 1e-9 * from.abs().max(1.0), "{x}: its own record gives {from}");
    }
    for f in ["crime", "education", "stability"] {
        let moved = list(&touched(f)["moved"]);
        assert!(moved.len() > 1 && moved.iter().all(|x| x["open"]["panel"].is_string() && x["value"] != 0.0), "{f}: {moved:?}");
    }
    let gas = touched("good.price/natural_gas");
    let chain = ask("economy.chain", json!({"good": "natural_gas", "up": 0, "down": 1, "wide": 12})).unwrap();
    for x in list(&gas["builds"]) {
        let to = json!(x["figure"].as_str().unwrap().replace("good.", "good:"));
        let Some(l) = list(&chain["links"]).into_iter().find(|l| l["to"] == to) else { continue };
        assert!((l["cost"].as_f64().unwrap() - x["share"].as_f64().unwrap()).abs() < 1e-9, "{x} {l}");
    }
    assert!(!list(&gas["builds"]).is_empty() && list(&chain["links"]).len() > 1);
    let them = EntityRef::Country(data().find_country("DEU").unwrap());
    assert!(ask("explain.why", json!({"figure": "inflation", "subject": them})).is_ok());
    assert!(ask("explain.why", json!({"figure": "approval", "subject": them})).is_err());
    assert!(ask("explain.why", json!({"figure": "good.natural_gas", "subject": them})).is_err());
    assert!(ask("explain.why", json!({"figure": "nothing"})).is_err());
}
