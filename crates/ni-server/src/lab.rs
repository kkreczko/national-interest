use crate::game::*;
use crate::game::Mode;
use ni_core::{engine::metrics, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write, fs, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

const WORLD: &str = "world";
const LOUD: f64 = 50.0;
const SHOWN: usize = 60;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step { pub action: String, #[serde(default)] pub params: Value, #[serde(default)] pub after: u32, #[serde(default)] pub country: Option<String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Branch { pub name: String, pub steps: Vec<Step> }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan { pub name: String, pub years: u32, pub runs: u32, pub countries: Vec<String>, pub branches: Vec<Branch> }
impl Default for Plan { fn default() -> Self { Plan { name: String::new(), years: 3, runs: 1, countries: vec![], branches: vec![] } } }

type Series = BTreeMap<String, BTreeMap<String, Vec<f64>>>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Title { pub pl: String, pub en: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Happening { pub key: String, pub date: i32, pub title: Title, pub importance: f64, pub countries: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run { pub branch: usize, pub seed: u64, pub series: Series, pub events: Vec<Happening>, pub refused: Vec<String>, pub seconds: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report { pub plan: Plan, pub start: i32, pub months: u32, pub runs: Vec<Run>, pub cancelled: bool }

#[derive(Default)]
pub struct Lab { pub state: Mutex<Value>, pub stop: AtomicBool }

pub fn check(e: &Engine, p: &mut Plan) -> Result<(), String> {
    if p.branches.is_empty() || p.branches.len() > 6 { return Err("an experiment needs between 1 and 6 branches".into()); }
    if !(1..=50).contains(&p.years) || !(1..=20).contains(&p.runs) { return Err("choose 1 to 50 years and 1 to 20 repetitions".into()); }
    for c in &p.countries { e.data.find_country(c).ok_or(format!("unknown country {c}"))?; }
    if p.countries.len() > 12 { return Err("no more than 12 countries can be followed".into()); }
    for (i, b) in p.branches.iter_mut().enumerate() {
        if b.name.trim().is_empty() { b.name = format!("{}", (b'A' + i as u8) as char); }
        for s in &b.steps { if s.after >= p.years * 12 { return Err("a step falls after the end of the experiment".into()); } if !e.actions().any(|a| a.id == s.action) { return Err(format!("unknown action {}", s.action)); } }
        for s in b.steps.iter().filter(|s| s.after == 0) { e.preview(&command(e, s)?)?; }
    }
    if p.name.trim().is_empty() { p.name = format!("{:04}-{:02}", e.world.date.year(), e.world.date.month()); }
    Ok(())
}
fn command(e: &Engine, s: &Step) -> Result<Command, String> {
    let actor = match &s.country { Some(k) => e.data.find_country(k).ok_or(format!("unknown country {k}"))?, None => e.world.country_ids().next().ok_or("choose a country")? };
    Ok(Command::new(actor, Source::Editor, &s.action, if s.params.is_null() { json!({}) } else { s.params.clone() }))
}
fn whole(w: &World) -> BTreeMap<String, f64> {
    let alive = || w.countries.iter().filter(|c| c.alive());
    let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    let (gdp, people) = alive().fold((0.0, 0.0), |s, c| (s.0 + usd(c), s.1 + c.population()));
    let by_gdp = |f: &dyn Fn(&Country) -> f64| alive().map(|c| usd(c) * f(c)).sum::<f64>() / gdp.max(1e-9);
    let by_people = |f: &dyn Fn(&Country) -> f64| alive().map(|c| c.population() * f(c)).sum::<f64>() / people.max(1e-9);
    BTreeMap::from([
        ("gdp".into(), gdp), ("population".into(), people), ("states".into(), alive().count() as f64), ("wars".into(), w.wars.iter().filter(|x| x.until.is_none()).count() as f64),
        ("growth".into(), by_gdp(&|c| c.econ.m.growth)), ("inflation".into(), by_gdp(&|c| c.econ.m.inflation.min(1.0))), ("unemployment".into(), by_people(&|c| c.econ.m.unemployment)),
        ("approval".into(), by_people(&|c| c.politics.approval)), ("mood".into(), by_people(&|c| c.society.mood)), ("stability".into(), by_people(&|c| c.politics.stability)),
        ("democracies".into(), alive().filter(|c| c.politics.regime.democratic()).count() as f64), ("warming".into(), w.climate.warming),
    ])
}
fn record(e: &Engine, follow: &[CountryId], out: &mut Series) {
    for (k, v) in whole(&e.world) { out.entry(WORLD.into()).or_default().entry(k).or_default().push(v); }
    for c in follow {
        let co = e.world.country(*c);
        let area = out.entry(e.data.countries[c.i()].iso3.clone()).or_default();
        for (k, v) in metrics(co) { area.entry(k.into()).or_default().push(if co.alive() { v } else { 0.0 }); }
    }
}
fn run(data: Arc<GameData>, raw: &[u8], p: &Plan, branch: usize, seed: Option<u64>, wait: &impl Fn() -> bool, tick: &impl Fn(u32)) -> Result<Option<Run>, String> {
    let t = Instant::now();
    let mut e = Engine::load(data, crate::systems(), crate::brain(), raw)?;
    if let Some(s) = seed { e.world.seed = s; }
    for c in &mut e.world.countries { if matches!(c.controller, Controller::Player { .. }) { c.controller = Controller::Algorithm; } }
    let follow: Vec<CountryId> = p.countries.iter().filter_map(|k| e.data.find_country(k)).collect();
    let from = e.world.events.len();
    let mut series = Series::new();
    let mut refused = vec![];
    for m in 0..p.years * 12 {
        for s in p.branches[branch].steps.iter().filter(|s| s.after == m) { if let Err(x) = command(&e, s).and_then(|c| e.execute(c)) { refused.push(format!("{}: {x}", s.action)); } }
        record(&e, &follow, &mut series);
        while !e.step(&[]) { if !wait() { return Ok(None); } }
        if !wait() { return Ok(None); }
        tick(m + 1);
    }
    record(&e, &follow, &mut series);
    let w = &e.world;
    let events = w.events[from..].iter().filter(|x| x.importance >= LOUD && x.key != "god.deed").map(|x| Happening { key: x.key.clone(), date: x.date.0, title: { let say = |l: &str| w.render_linked(&e.data, l, &format!("event.{}.title", x.key), &x.args); Title { pl: say("pl"), en: say("en") } }, importance: x.importance, countries: x.countries.iter().map(|c| e.data.countries[c.i()].iso3.clone()).collect() }).collect();
    Ok(Some(Run { branch, seed: w.seed, series, events, refused, seconds: t.elapsed().as_secs_f64() }))
}
fn stats(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (m, if v.len() < 2 { 0.0 } else { (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() })
}
pub fn summary(r: &Report) -> Value {
    let mut table: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();
    let Some(first) = r.runs.first() else { return json!({"table": {}, "curves": {}, "only": []}) };
    let mut curves: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();
    for (area, ms) in &first.series { for (m, v) in ms { for b in 0..r.plan.branches.len() {
        let mine: Vec<&Vec<f64>> = r.runs.iter().filter(|x| x.branch == b).filter_map(|x| x.series.get(area)?.get(m)).collect();
        let at = |i: usize| stats(&mine.iter().filter_map(|x| x.get(i).copied()).collect::<Vec<_>>());
        let last = at(v.len().saturating_sub(1));
        table.entry(area.clone()).or_default().entry(m.clone()).or_default().push(json!({"start": at(0).0, "mean": last.0, "spread": last.1}));
        let line: Vec<(f64, f64)> = (0..v.len()).map(at).collect();
        curves.entry(area.clone()).or_default().entry(m.clone()).or_default().push(json!({"mean": line.iter().map(|x| x.0).collect::<Vec<_>>(), "spread": if mine.len() > 1 { json!(line.iter().map(|x| x.1).collect::<Vec<_>>()) } else { Value::Null }}));
    } } }
    let done: Vec<f64> = (0..r.plan.branches.len()).map(|b| r.runs.iter().filter(|x| x.branch == b).count() as f64).collect();
    let mut seen: BTreeMap<(String, Vec<String>), (Vec<BTreeSet<u64>>, &Happening)> = BTreeMap::new();
    for x in &r.runs { for h in &x.events {
        let slot = seen.entry((h.key.clone(), h.countries.iter().take(2).cloned().collect())).or_insert_with(|| (vec![BTreeSet::new(); done.len()], h));
        slot.0[x.branch].insert(x.seed);
        if h.importance > slot.1.importance { slot.1 = h; }
    } }
    let mut only: Vec<(f64, Value)> = seen.into_values().filter_map(|(runs, h)| {
        let share: Vec<f64> = runs.iter().zip(&done).map(|(s, n)| s.len() as f64 / n.max(1.0)).collect();
        let gap = share.iter().copied().fold(0.0, f64::max) - share.iter().copied().fold(1.0, f64::min);
        (gap > 0.4 && done.len() > 1).then(|| (gap * h.importance, json!({"key": h.key, "title": h.title, "date": h.date, "importance": h.importance, "countries": h.countries, "share": share})))
    }).collect();
    only.sort_by(|a, b| b.0.total_cmp(&a.0));
    json!({"table": table, "curves": curves, "only": only.into_iter().take(SHOWN).map(|x| x.1).collect::<Vec<_>>()})
}
pub fn csv(r: &Report) -> String {
    let mut s = String::from("branch,seed,year,month,area,metric,value\n");
    let clean = |x: &str| format!("\"{}\"", x.replace('"', "\"\""));
    for x in &r.runs { for (area, ms) in &x.series { for (m, v) in ms { for (i, y) in v.iter().enumerate() {
        let d = Date(r.start + i as i32);
        let _ = writeln!(s, "{},{},{},{},{area},{m},{y}", clean(&r.plan.branches[x.branch].name), x.seed, d.year(), d.month());
    } } } }
    s
}
pub fn execute(data: Arc<GameData>, packed: &[u8], start: Date, p: &Plan, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let months = p.years * 12;
    let total = months * p.runs * p.branches.len() as u32;
    let mut runs = vec![];
    let mut cancelled = false;
    'all: for n in 0..p.runs { for b in 0..p.branches.len() {
        let before = runs.len() as u32 * months;
        match run(data.clone(), packed, p, b, (n > 0).then(|| u64::from(n) * 0x9E37_79B9 + 17), &wait, &|m| tell(before + m, total, b))? { Some(x) => runs.push(x), None => { cancelled = true; break 'all; } }
    } }
    Ok(Report { plan: p.clone(), start: start.0, months, runs, cancelled })
}

fn folder(s: &Shared) -> PathBuf { s.saves.join("experiments") }
fn file(s: &Shared, name: &str) -> Result<PathBuf, String> {
    let clean: String = name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect();
    if clean.is_empty() { Err("enter a name".into()) } else { Ok(folder(s).join(clean)) }
}
fn keep(s: &Shared, r: &Report) -> Result<(String, String), String> {
    let mut at = file(s, &r.plan.name)?;
    let stem = at.file_name().map_or(String::new(), |x| x.to_string_lossy().into_owned());
    let mut n = 2;
    while at.with_extension("json").exists() { at = folder(s).join(format!("{stem} {n}")); n += 1; }
    fs::create_dir_all(folder(s)).map_err(|e| e.to_string())?;
    let table = at.with_extension("csv");
    fs::write(&table, csv(r)).and_then(|()| fs::write(at.with_extension("json"), serde_json::to_vec(r).unwrap_or_default())).map_err(|e| format!("saving failed: {e}"))?;
    Ok((at.file_name().map_or(String::new(), |x| x.to_string_lossy().into_owned()), table.to_string_lossy().into_owned()))
}
fn view(name: &str, csv: &str, r: &Report) -> Value {
    let mut v = summary(r);
    v["name"] = json!(name);
    v["csv"] = json!(csv);
    v["plan"] = json!(r.plan);
    v["start"] = json!(r.start);
    v["months"] = json!(r.months);
    v["cancelled"] = json!(r.cancelled);
    v["runs"] = json!(r.runs.iter().map(|x| json!({"branch": x.branch, "seed": x.seed, "seconds": x.seconds, "refused": x.refused, "events": x.events.len()})).collect::<Vec<_>>());
    v
}

pub fn start(s: &Arc<Shared>, p: &Value) -> Result<Value, String> {
    let mut plan: Plan = serde_json::from_value(p["plan"].clone()).map_err(|e| format!("the experiment cannot be read: {e}"))?;
    let (packed, date, era) = s.with_idle(|g| {
        if g.meta.mode == Mode::Play { return Err("available in observer and editor modes".into()); }
        check(&g.engine, &mut plan)?;
        Ok((Engine::pack(&g.engine.raw()?)?, g.engine.world.date, g.meta.start))
    })?;
    let data = s.era(era)?;
    { let mut x = s.lab.state.lock().unwrap_or_else(|e| e.into_inner()); if x["running"] == true { return Err("an experiment is already running".into()); } *x = json!({"running": true, "name": plan.name, "done": 0, "total": plan.years * 12 * plan.runs * plan.branches.len() as u32}); }
    s.lab.stop.store(false, Ordering::SeqCst);
    let s = s.clone();
    let name = plan.name.clone();
    std::thread::spawn(move || {
        let began = Instant::now();
        let wait = || { while s.busy() && !s.lab.stop.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(50)); } !s.lab.stop.load(Ordering::SeqCst) };
        let tell = |done: u32, total: u32, branch: usize| {
            let left = began.elapsed().as_secs_f64() / f64::from(done.max(1)) * f64::from(total - done);
            let v = json!({"running": true, "name": plan.name, "done": done, "total": total, "branch": plan.branches[branch].name, "seconds_left": left.round()});
            *s.lab.state.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
            s.push("lab", v);
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute(data, &packed, date, &plan, wait, tell))).unwrap_or_else(|_| Err("simulation error; the experiment was stopped".into()));
        let v = match r {
            Ok(r) if r.runs.is_empty() => json!({"running": false, "cancelled": true}),
            Ok(r) => keep(&s, &r).map_or_else(|e| json!({"running": false, "error": e}), |(n, c)| json!({"running": false, "result": n, "csv": c, "cancelled": r.cancelled})),
            Err(e) => json!({"running": false, "error": e}),
        };
        *s.lab.state.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
        s.push("lab", v);
    });
    Ok(json!({"started": true, "name": name}))
}
pub fn status(s: &Shared) -> Value { let v = s.lab.state.lock().unwrap_or_else(|e| e.into_inner()).clone(); if v.is_null() { json!({"running": false}) } else { v } }
pub fn cancel(s: &Shared) -> Value { s.lab.stop.store(true, Ordering::SeqCst); json!({}) }
pub fn list(s: &Shared) -> Value {
    let mut v: Vec<(std::time::SystemTime, String)> = fs::read_dir(folder(s)).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path().file_stem()?.to_string_lossy().into_owned()))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    json!(v.into_iter().map(|x| x.1).collect::<Vec<_>>())
}
pub fn report(s: &Shared, name: &str) -> Result<Value, String> {
    let at = file(s, name)?;
    let r: Report = serde_json::from_slice(&fs::read(at.with_extension("json")).map_err(|_| format!("there is no experiment “{name}”"))?).map_err(|e| format!("damaged experiment: {e}"))?;
    Ok(view(name, &at.with_extension("csv").to_string_lossy(), &r))
}
pub fn remove(s: &Shared, name: &str) -> Result<Value, String> { let at = file(s, name)?; for x in ["json", "csv"] { let _ = fs::remove_file(at.with_extension(x)); } Ok(json!({})) }
