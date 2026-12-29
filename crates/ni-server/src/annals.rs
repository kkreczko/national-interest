use crate::{game::{Game, Mode}, tally::{self, FIRSTS, Moment, Peak, RECORDS, Tally}};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::Mutex};

pub const VERSION: u32 = 1;
const FILE: &str = "record.json";
static ONE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson { pub times: u32, pub at: u64 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry { pub name: String, pub country: Option<String>, pub words: BTreeMap<String, String>, pub mode: String, pub start: i32, pub date: Date, pub at: u64, pub tally: Tally, pub series: Value }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Annals {
    pub version: u32, pub time: f64, pub turns: f64, pub experiments: f64, pub codes: f64, pub files: f64,
    pub lessons: BTreeMap<String, Lesson>, pub scenarios: BTreeMap<String, u64>,
    pub games: BTreeMap<String, Entry>, pub aside: Option<String>,
}

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn key(g: &Game) -> String { format!("{}-{:x}-{}", g.meta.start, g.engine.world.seed, g.meta.born) }

pub fn read(dir: &Path) -> Annals {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    open(dir).0
}
fn open(dir: &Path) -> (Annals, bool) {
    let at = dir.join(FILE);
    let raw = match fs::read(&at) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (fresh(), true),
        Err(e) => { eprintln!("the record of all games cannot be read: {e}"); return (fresh(), false) }
    };
    if let Ok(x) = serde_json::from_slice::<Annals>(&raw) { if x.version == VERSION { return (x, true); } }
    let name = (0..).map(|i| if i == 0 { format!("record-set-aside-{}.json", now()) } else { format!("record-set-aside-{}-{i}.json", now()) }).find(|n| !dir.join(n).exists()).unwrap_or_default();
    if let Err(e) = fs::rename(&at, dir.join(&name)) { eprintln!("the damaged record of all games cannot be set aside: {e}"); return (fresh(), false); }
    let x = Annals { aside: Some(name), ..fresh() };
    if let Err(e) = write(dir, &x) { eprintln!("{e}"); }
    (x, true)
}
fn fresh() -> Annals { Annals { version: VERSION, ..Default::default() } }
fn write(dir: &Path, x: &Annals) -> Result<(), String> {
    let at = dir.join(FILE);
    let tmp: PathBuf = dir.join(format!("{FILE}.{}.tmp", std::process::id()));
    let raw = serde_json::to_vec(x).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir).and_then(|_| fs::write(&tmp, raw)).and_then(|_| fs::rename(&tmp, &at)).map_err(|e| format!("the record of all games cannot be written: {e}"))
}
pub fn change(dir: &Path, f: impl FnOnce(&mut Annals)) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (mut x, safe) = open(dir);
    if !safe { return Err("the record of all games cannot be read".into()); }
    f(&mut x);
    write(dir, &x)
}

pub fn entry(g: &Game) -> Entry {
    let t = Tally::of(g, &BTreeMap::new());
    let (w, d) = (&g.engine.world, &g.engine.data);
    let words = t.country.map(|c| ["pl", "en"].map(|l| (l.to_string(), w.name(d, EntityRef::Country(c), l))).into()).unwrap_or_default();
    Entry { name: g.meta.name.clone(), country: t.country.map(|c| w.country(c).iso3.clone()), words, mode: called(g.meta.mode).into(), start: g.meta.start, date: w.date, at: now(), series: tally::series(g, &t), tally: t }
}
pub fn keep(dir: &Path, g: &Game, turns: f64) -> Result<(), String> {
    let (key, e) = (key(g), entry(g));
    change(dir, |x| { x.turns += turns; x.games.insert(key, e); })
}

fn called(m: Mode) -> &'static str { match m { Mode::Play => "play", Mode::Observer => "observer", Mode::Editor => "editor" } }
fn ruled(e: &Entry) -> bool { e.mode == "play" && e.tally.get("ruled") > 0.0 }
fn best<'a>(x: &'a Annals, k: &str, up: bool) -> Option<(&'a String, Peak)> {
    let of = |e: &Entry| if k.ends_with("_end") { (e.tally.wealth > 0.0).then_some(Peak { value: e.tally.wealth, date: e.date }) } else { e.tally.peaks.get(k).copied() };
    x.games.iter().filter(|g| ruled(g.1)).filter_map(|(n, e)| Some((n, of(e)?))).reduce(|a, b| if (b.1.value > a.1.value) == up && b.1.value != a.1.value { b } else { a })
}
pub fn view(x: &Annals, d: &GameData, lang: &str) -> Value {
    let (mut counts, mut ministers) = (BTreeMap::new(), BTreeMap::new());
    for e in x.games.values() {
        for (k, n) in &e.tally.counts { *counts.entry(k.clone()).or_insert(0.0) += n; }
        for (k, n) in &e.tally.ministers { *ministers.entry(k.clone()).or_insert(0.0) += n; }
    }
    for (k, n) in [("time", x.time), ("turns", x.turns), ("experiments", x.experiments)] { counts.insert(k.into(), n); }
    let mode = |m: Mode| x.games.values().filter(|e| e.mode == called(m)).count() as f64;
    let states = x.games.values().filter(|e| ruled(e)).filter_map(|e| e.country.as_deref()).collect::<std::collections::BTreeSet<_>>().len();
    let mut starts = BTreeMap::<i32, u32>::new();
    for e in x.games.values().filter(|e| ruled(e)) { *starts.entry(e.start).or_default() += 1; }
    let finished: u32 = x.lessons.values().map(|l| l.times).sum();
    let plain = |k: &str, n: f64| json!({"id": k, "name": d.text(lang, &format!("annals.{k}")), "about": d.text(lang, &format!("annals.{k}.about")), "unit": "number", "value": n});
    let mut list = tally::sections(d, lang, &counts, &ministers);
    if let Some(v) = list.as_array_mut() {
        if let Some(rows) = v.last_mut().and_then(|s| s["rows"].as_array_mut()) { for (k, n) in [("lessons", f64::from(finished)), ("scenarios", x.scenarios.len() as f64), ("codes", x.codes), ("files", x.files)] { rows.push(plain(k, n)); } }
        v.insert(0, json!({"id": "games", "name": d.text(lang, "annals.games"), "rows": [plain("led", mode(Mode::Play)), plain("watched", mode(Mode::Observer)), plain("edited", mode(Mode::Editor)), plain("states", states as f64)]}));
    }
    let records: Vec<Value> = RECORDS.iter().filter_map(|(k, _, up)| { let (g, p) = best(x, k, *up)?; let mut v = tally::record(d, lang, k, p); v["game"] = json!(g); Some(v) }).collect();
    let mut firsts: Vec<(Moment, Value)> = FIRSTS.iter().filter_map(|k| {
        let (g, m) = x.games.iter().filter(|g| ruled(g.1)).filter_map(|(n, e)| e.tally.firsts.get(*k).filter(|m| m.at.is_some()).map(|m| (n, *m))).min_by_key(|y| (y.1.at, y.1.date))?;
        Some((m, json!({"id": k, "name": d.text(lang, &format!("tally.{k}")), "date": m.date, "at": m.at, "game": g})))
    }).collect();
    firsts.sort_by_key(|x| (x.0.at, x.0.date));
    let mut games: Vec<(&String, &Entry)> = x.games.iter().collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.1.at));
    let games: Vec<Value> = games.into_iter().map(|(k, e)| json!({"id": k, "name": e.name, "country": e.country, "words": e.words, "mode": e.mode, "start": e.start, "since": e.tally.since, "date": e.date, "at": e.at, "late": e.tally.late, "time": e.tally.get("time") / 3600.0, "turns": e.tally.get("turns"), "months": e.tally.get("ruled"), "series": e.series})).collect();
    json!({"version": x.version, "aside": x.aside, "sections": list, "starts": starts, "records": records, "firsts": firsts.into_iter().map(|x| x.1).collect::<Vec<_>>(), "games": games})
}

pub fn handle(s: &crate::game::Shared, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "record.all" => Ok(view(&read(&s.home), &s.data, p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or("en"))),
        "record.game" => s.with(|g| if crate::lesson::is_open(s) { Err("a lesson is not kept in the record".into()) } else { Ok(tally::view(g, &s.extra())) }),
        "record.time" => { s.played(p); Ok(json!({})) }
        "record.shared" => {
            let code = match p["way"].as_str() { Some("code") => true, Some("file") => false, _ => return Err("a scenario is shared as a code or as a file".into()) };
            s.recorded(|x| if code { x.codes += 1.0 } else { x.files += 1.0 });
            Ok(json!({}))
        }
        _ => Err(format!("unknown method {method}")),
    }
}
