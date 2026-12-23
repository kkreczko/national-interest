//! Tryb wsadowy bez okna: serie partii do strojenia balansu i porównania algorytmu z modelem.
use crate::{ai, game::*};
use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

pub struct Options { pub years: u32, pub seeds: Vec<u64>, /// Państwa prowadzone przez model w drugim wariancie.
    pub llm: Vec<String>, pub check: bool }

/// Wskaźniki państwa po partii, względem startu.
fn result(e: &Engine, c: CountryId) -> BTreeMap<String, f64> {
    let k = e.world.country(c);
    let first = |m: &str| k.history.get(m).and_then(|h| h.first()).copied().unwrap_or(0.0) as f64;
    let mean = |m: &str| k.history.get(m).map_or(0.0, |h| h.iter().map(|x| *x as f64).sum::<f64>() / h.len().max(1) as f64);
    BTreeMap::from([("gdp_ratio".into(), k.econ.m.gdp_real / first("gdp_real").max(1e-9)), ("population_ratio".into(), k.population() / first("population").max(1e-9)), ("inflation_mean".into(), mean("inflation")), ("unemployment_mean".into(), mean("unemployment")),
        ("approval_mean".into(), mean("approval")), ("stability_mean".into(), mean("stability")), ("debt_to_gdp".into(), k.econ.m.debt / k.econ.m.gdp.max(1e-9)), ("governments".into(), k.politics.past.len() as f64)])
}
pub fn run(data: Arc<GameData>, seed: u64, years: u32, check: bool, llm: Option<(&ni_llm::Hub, &[CountryId])>, mut progress: impl FnMut(&Engine)) -> Engine {
    let mut e = crate::new_engine(data, seed, "pl");
    e.paranoid = check;
    for _ in 0..years * 12 {
        let mut fallback = vec![];
        if let Some((hub, cs)) = llm { for c in cs { if (e.world.date.0 + c.0 as i32) % 3 == 0 {
            match ai::decide_now(hub, &e, *c, "") { Ok(cmds) => for cmd in cmds { let _ = e.execute(cmd); }, Err(_) => fallback.push(*c) }
        } } }
        e.step_month(&fallback);
        progress(&e);
    }
    e
}
pub fn report(data: &Arc<GameData>, o: &Options, hub: Option<&ni_llm::Hub>) -> Result<Value, String> {
    let ids: Vec<CountryId> = o.llm.iter().map(|k| data.find_country(k).ok_or(format!("nieznane państwo {k}"))).collect::<Result<_, _>>()?;
    let mut runs = vec![];
    for seed in &o.seeds {
        for with_model in if ids.is_empty() { vec![false] } else { vec![false, true] } {
            let t = Instant::now();
            let e = run(data.clone(), *seed, o.years, o.check, hub.filter(|_| with_model).map(|h| (h, &ids[..])), |_| {});
            let which: Vec<CountryId> = if ids.is_empty() { e.world.countries.iter().filter(|c| c.full()).map(|c| c.id).collect() } else { ids.clone() };
            runs.push(json!({"seed": seed, "variant": if with_model { "llm" } else { "algorithm" }, "seconds": t.elapsed().as_secs_f64(), "wars": e.world.wars.len(), "events": e.world.events.len(),
                "countries": which.iter().map(|c| (e.world.country(*c).iso3.clone(), json!(result(&e, *c)))).collect::<BTreeMap<_, _>>()}));
        }
    }
    Ok(json!({"years": o.years, "runs": runs}))
}
pub fn compare_in_background(s: &Arc<Shared>, p: &Value) -> Result<Value, String> {
    let list = |k: &str| p[k].as_array().cloned().unwrap_or_default();
    let o = Options { years: p["years"].as_u64().unwrap_or(5).clamp(1, 50) as u32, seeds: list("seeds").iter().filter_map(Value::as_u64).take(10).collect(), llm: list("countries").iter().filter_map(|v| v.as_str().map(str::to_string)).take(8).collect(), check: false };
    if o.seeds.is_empty() || o.llm.is_empty() { return Err("podaj państwa i ziarna".into()); }
    if !s.hub.ready(ni_llm::Task::Nation) { return Err("najpierw skonfiguruj model".into()); }
    { let mut r = s.report.lock().unwrap(); if r["running"] == true { return Err("porównanie już trwa".into()); } *r = json!({"running": true}); }
    let s = s.clone();
    std::thread::spawn(move || {
        let r = report(&s.data, &o, Some(&s.hub)).unwrap_or_else(|e| json!({"error": e}));
        *s.report.lock().unwrap() = r.clone();
        s.push("compare", r);
    });
    Ok(json!({"started": true}))
}
