use crate::{lab, lesson::format, probe};
use ni_core::{engine::metrics, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}}, time::Instant};

pub const AWAKE: [&str; 4] = ["economy", "market", "society", "politics"];
pub const PLAIN: &str = "plain";
pub const PLACEBO: &str = "placebo";
const HERE: &str = "$state";
const TIMES: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Setting { Asleep, Whole }
impl Setting { pub fn id(self) -> &'static str { match self { Setting::Asleep => "asleep", Setting::Whole => "whole" } } }
fn asleep() -> Vec<Setting> { vec![Setting::Asleep] }
fn once() -> u32 { 1 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order { pub action: String, #[serde(default)] pub params: Value, #[serde(default)] pub after: u32, #[serde(default = "once")] pub every: u32, #[serde(default = "once")] pub times: u32, #[serde(default)] pub states: Vec<String>, #[serde(default, skip_serializing_if = "Option::is_none")] pub scale: Option<f64>, #[serde(default, skip_serializing_if = "Option::is_none")] pub add: Option<f64>, #[serde(default)] pub force: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch { pub id: String, pub name: String, #[serde(default)] pub steps: Vec<Order> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How { Change, Rise, Fall, At, Mean, Highest, Lowest }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit { Points, Percent, Times, Level }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Take { pub how: How, #[serde(default)] pub from: u32, pub to: u32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Over { pub figure: String, pub unit: Unit, pub take: Take }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Read { Source, Summary, Memory }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Past { pub case: String, pub series: String, pub from: String, pub take: Take }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record { pub about: String, #[serde(default)] pub past: Option<Past>, #[serde(default)] pub low: Option<f64>, #[serde(default)] pub high: Option<f64>, #[serde(default)] pub source: String, #[serde(default)] pub address: String, #[serde(default)] pub read: Option<Read>, #[serde(default)] pub fetched: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tolerance { #[serde(default)] pub times: Option<f64>, #[serde(default)] pub points: Option<f64>, pub why: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line { pub id: String, pub about: String, pub branch: String, #[serde(default)] pub against: Option<String>, #[serde(default)] pub states: Vec<String>, pub figure: String, pub unit: Unit, pub take: Take, #[serde(default, skip_serializing_if = "Option::is_none")] pub over: Option<Over>, #[serde(default, skip_serializing_if = "Option::is_none")] pub per_gdp: Option<f64>, pub record: Record, pub tolerance: Tolerance, #[serde(default)] pub steady: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case { pub id: String, pub about: String, pub start: i32, #[serde(default = "first")] pub seed: u64, pub warm: u32, pub months: u32, #[serde(default = "once")] pub seeds: u32, #[serde(default = "asleep")] pub settings: Vec<Setting>, pub states: Vec<String>, #[serde(default)] pub setup: Vec<Order>, pub branches: Vec<Branch>, pub lines: Vec<Line>, #[serde(default)] pub paths: Vec<String> }
fn first() -> u64 { 1 }

type Series = BTreeMap<String, BTreeMap<String, Vec<f64>>>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Piece { pub case: String, pub setting: Setting, pub branch: String, pub seed: u32, pub treatment: String, pub code: String, pub months: u32, pub seconds: f64, pub refused: Vec<String>, pub series: Series }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Job { pub case: usize, pub setting: Setting, pub seed: u32, pub branch: usize }

pub fn home() -> PathBuf { std::env::var_os("NI_RECORDS").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("records"), PathBuf::from) }
fn read<T: serde::de::DeserializeOwned>(at: &Path) -> Result<T, String> { serde_json::from_slice(&fs::read(at).map_err(|e| format!("{}: {e}", at.display()))?).map_err(|e| format!("{}: {e}", at.display())) }
pub fn cases(at: &Path) -> Result<Vec<Case>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(at).map_err(|e| format!("{}: {e}", at.display()))?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files.iter().map(|p| { let c: Case = read(p)?; c.check().map_err(|e| format!("{}: {e}", p.display()))?; if p.file_stem().is_none_or(|x| x != c.id.as_str()) { return Err(format!("{}: the file must be named after the case", p.display())); } Ok(c) }).collect()
}
fn digest(bytes: &[u8]) -> String { format!("{:016x}", bytes.chunks(8).fold(0xcbf2_9ce4_8422_2325, |h: u64, c| ni_core::rng::mix(h ^ c.iter().fold(c.len() as u64, |a, b| (a << 8) | u64::from(*b))))) }
pub fn code() -> String { std::env::current_exe().ok().and_then(|p| fs::read(p).ok()).map_or_else(String::new, |b| digest(&b)) }

impl Case {
    pub fn check(&self) -> Result<(), String> {
        let known = |b: &str| self.branches.iter().any(|x| x.id == b);
        if self.branches.first().is_none_or(|b| b.id != PLAIN || !b.steps.is_empty()) || !known(PLACEBO) { return Err("the first branch is “plain”, without steps, and one is “placebo”".into()); }
        if self.states.is_empty() || self.seeds == 0 || self.months == 0 || self.settings.is_empty() || self.lines.is_empty() { return Err("a case needs states, seeds, months, settings and lines".into()); }
        if self.branches.iter().map(|b| &b.id).collect::<BTreeSet<_>>().len() != self.branches.len() || self.lines.iter().map(|b| &b.id).collect::<BTreeSet<_>>().len() != self.lines.len() { return Err("two branches or lines share a name".into()); }
        for o in self.branches.iter().flat_map(|b| &b.steps) { if o.after + o.every * (o.times.max(1) - 1) >= self.months { return Err(format!("{} falls after the end", o.action)); } }
        for l in &self.lines {
            if !known(&l.branch) || l.against.as_deref().is_some_and(|a| !known(a)) { return Err(format!("{}: unknown branch", l.id)); }
            if l.states.iter().any(|s| !self.states.contains(s)) { return Err(format!("{}: a state outside the case", l.id)); }
            if l.over.is_some() && l.against.is_none() { return Err(format!("{}: “over” needs “against”", l.id)); }
            if l.per_gdp.is_some() && (l.against.is_none() || l.over.is_some()) { return Err(format!("{}: “per_gdp” needs “against” and no “over”", l.id)); }
            if l.take.to > self.months || l.over.as_ref().is_some_and(|o| o.take.to > self.months) || l.take.from > l.take.to { return Err(format!("{}: the window is outside the case", l.id)); }
            if l.tolerance.why.trim().is_empty() || l.record.about.trim().is_empty() { return Err(format!("{}: say what the record is and why this tolerance", l.id)); }
            if l.record.past.is_none() && (l.record.low.is_none() && l.record.high.is_none() || l.record.read.is_none() || l.record.source.is_empty()) { return Err(format!("{}: a typed record needs a bound, a source and how it was read", l.id)); }
        }
        Ok(())
    }
    fn expand(&self, orders: &[Order]) -> Vec<Act> {
        let mut out: Vec<Act> = orders.iter().flat_map(|o| {
            let states = if o.states.is_empty() { &self.states } else { &o.states };
            (0..o.times.max(1)).flat_map(move |n| states.iter().map(move |s| Act { step: lab::Step { action: o.action.clone(), params: place(&o.params, s), after: o.after + n * o.every.max(1), country: Some(s.clone()) }, scale: o.scale, add: o.add, force: o.force }))
        }).collect();
        out.sort_by_key(|s| s.step.after);
        out
    }
    fn watched(&self) -> BTreeSet<String> { self.lines.iter().flat_map(|l| std::iter::once(l.figure.clone()).chain(l.over.as_ref().map(|o| o.figure.clone()))).chain(self.paths.iter().cloned()).filter(|k| k.contains('.')).collect() }
    fn world(&self, setting: Setting) -> String { digest(json!({"start": self.start, "seed": self.seed, "warm": self.warm, "setup": self.expand(&self.setup), "setting": setting}).to_string().as_bytes()) }
    fn treatment(&self, setting: Setting, b: &Branch) -> String { digest(json!({"world": self.world(setting), "states": self.states, "months": self.months, "steps": self.expand(&b.steps), "watched": self.watched()}).to_string().as_bytes()) }
    pub fn needed(&self) -> BTreeSet<&str> { [PLAIN, PLACEBO].into_iter().chain(self.lines.iter().flat_map(|l| [Some(l.branch.as_str()), l.against.as_deref()].into_iter().flatten())).chain(self.branches.iter().filter(|_| !self.paths.is_empty()).map(|b| b.id.as_str())).collect() }
}
#[derive(Clone, Debug, Serialize)]
struct Act { step: lab::Step, #[serde(skip_serializing_if = "Option::is_none")] scale: Option<f64>, #[serde(skip_serializing_if = "Option::is_none")] add: Option<f64>, #[serde(skip_serializing_if = "std::ops::Not::not")] force: bool }
const HOMES: &str = "records.house_prices";
impl Act {
    fn perform(&self, e: &mut Engine) -> Result<(), String> {
        let at = || self.step.country.as_deref().unwrap_or_default();
        let mut s = self.step.clone();
        if self.scale.is_some() || self.add.is_some() {
            let c = e.data.find_country(at()).ok_or("unknown country")?;
            let now = match (s.action.as_str(), s.params["policy"].as_str()) {
                ("god.policy", Some(p)) => e.world.country(c).policies[e.data.find_policy(p).ok_or(format!("unknown policy {p}"))?.i()],
                ("economy.set_rate", _) => e.world.country(c).econ.m.policy_rate,
                _ => return Err("“scale” and “add” work on god.policy and economy.set_rate".into()),
            };
            s.params[if s.action == "god.policy" { "value" } else { "rate" }] = json!(now * self.scale.unwrap_or(1.0) + self.add.unwrap_or(0.0));
        }
        if s.action == HOMES {
            let c = e.data.find_country(at()).ok_or("unknown country")?;
            let by = 1.0 + s.params["change"].as_f64().ok_or("missing “change”")?;
            for r in &mut e.world.country_mut(c).regions { r.econ.home.price *= by; }
            return Ok(());
        }
        let free = e.data.find_policy("cb_independence").filter(|_| self.force).zip(e.data.find_country(at()));
        let was = free.map(|(p, c)| std::mem::replace(&mut e.world.country_mut(c).policies[p.i()], 0.0));
        let done = lab::perform(e, &s).map_err(|x| format!("{} in {}: {x}", s.action, at()));
        if let Some(((p, c), was)) = free.zip(was) { e.world.country_mut(c).policies[p.i()] = was; }
        done
    }
}
fn place(v: &Value, state: &str) -> Value {
    match v {
        Value::String(s) if s == HERE => json!(state),
        Value::Array(a) => a.iter().map(|x| place(x, state)).collect(),
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), place(x, state))).collect()),
        x => x.clone(),
    }
}

fn systems(setting: Setting) -> Result<(Vec<Box<dyn System>>, Box<dyn Brain>), String> {
    match setting {
        Setting::Asleep => crate::chosen(&AWAKE.map(String::from)),
        Setting::Whole => Ok((crate::every_system(), Box::new(ni_cabinet::Ministers(Box::new(ni_nations::Strategist))))),
    }
}
fn prepare(c: &Case, setting: Setting, data: Arc<GameData>) -> Result<Vec<u8>, String> {
    let (s, b) = systems(setting)?;
    let mut e = Engine::new(data, s, b, c.seed, "en");
    let steps = c.expand(&c.setup);
    for m in 0..=c.warm {
        for s in steps.iter().filter(|s| if m == c.warm { s.step.after >= m } else { s.step.after == m }) { s.perform(&mut e).map_err(|x| format!("{}: setup {x}", c.id))?; }
        if m < c.warm { e.step_month(&[]); }
    }
    Engine::pack(&e.raw()?)
}
fn short(v: f64) -> f64 { if v == 0.0 || !v.is_finite() { 0.0 } else { let p = 10f64.powi(8 - v.abs().log10().ceil() as i32); if p.is_finite() { (v * p).round() / p } else { v } } }
fn note(e: &Engine, follow: &[(String, CountryId)], watch: &[String], out: &mut Series) {
    for (name, c) in follow {
        let co = e.world.country(*c);
        let area = out.entry(name.clone()).or_default();
        for (k, v) in metrics(co).into_iter().map(|(k, v)| (k.to_string(), v)).chain(probe::core(e, *c)).chain(probe::pick(e, *c, watch)).collect::<BTreeMap<_, _>>() { area.entry(k).or_default().push(short(v)); }
    }
}
fn play(c: &Case, setting: Setting, b: &Branch, seed: u32, data: Arc<GameData>, packed: &[u8], code: &str) -> Result<Piece, String> {
    let began = Instant::now();
    let (s, brain) = systems(setting)?;
    let mut e = Engine::load(data.clone(), s, brain, packed)?;
    if seed > 0 { e.world.seed = lab::again(seed); }
    let follow: Vec<(String, CountryId)> = c.states.iter().map(|k| Ok((k.clone(), data.find_country(k).ok_or(format!("unknown country {k}"))?))).collect::<Result<_, String>>()?;
    let watch: Vec<String> = c.watched().into_iter().collect();
    let steps = c.expand(&b.steps);
    let (mut refused, mut series) = (vec![], Series::new());
    for m in 0..=c.months {
        note(&e, &follow, &watch, &mut series);
        if m == c.months { break; }
        for s in steps.iter().filter(|s| s.step.after == m) { if let Err(x) = s.perform(&mut e) { refused.push(x); } }
        e.step_month(&[]);
    }
    Ok(Piece { case: c.id.clone(), setting, branch: b.id.clone(), seed, treatment: c.treatment(setting, b), code: code.into(), months: c.months, seconds: began.elapsed().as_secs_f64(), refused, series })
}

pub struct Bench { pub cases: Vec<Case>, pub folder: PathBuf, pub code: String, pub any: bool, data: Mutex<BTreeMap<i32, Arc<GameData>>> }
impl Bench {
    pub fn new(cases: Vec<Case>, folder: &Path) -> Self { Bench { cases, folder: folder.into(), code: code(), any: false, data: Mutex::new(BTreeMap::new()) } }
    fn at(&self, j: &Job) -> PathBuf { let c = &self.cases[j.case]; self.folder.join(&c.id).join(j.setting.id()).join(format!("{}-{}.json", c.branches[j.branch].id, j.seed)) }
    pub fn jobs(&self, setting: Option<Setting>) -> Vec<Job> {
        let mut out = vec![];
        for (case, c) in self.cases.iter().enumerate() { for s in c.settings.iter().filter(|s| setting.is_none_or(|w| w == **s)) { for seed in 0..c.seeds { for (branch, b) in c.branches.iter().enumerate() { if c.needed().contains(b.id.as_str()) { out.push(Job { case, setting: *s, seed, branch }); } } } } }
        out
    }
    pub fn piece(&self, j: &Job) -> Option<Piece> {
        let c = &self.cases[j.case];
        read::<Piece>(&self.at(j)).ok().filter(|p| p.treatment == c.treatment(j.setting, &c.branches[j.branch]))
    }
    fn fresh(&self, j: &Job) -> bool { self.piece(j).is_some_and(|p| self.any || p.code == self.code) }
    pub fn left(&self, setting: Option<Setting>) -> Vec<Job> { self.jobs(setting).into_iter().filter(|j| !self.fresh(j)).collect() }
    fn source(&self, start: i32) -> Result<Arc<GameData>, String> {
        let mut all = self.data.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(d) = all.get(&start) { return Ok(d.clone()); }
        let d = Arc::new(GameData::load_start(&GameData::locate(), start)?);
        all.insert(start, d.clone());
        Ok(d)
    }
    fn ready(&self, c: &Case, setting: Setting) -> Result<Vec<u8>, String> {
        let at = self.folder.join("worlds").join(format!("{}-{}.pack", c.world(setting), self.code));
        if let Ok(b) = fs::read(&at) { return Ok(b); }
        let b = prepare(c, setting, self.source(c.start)?)?;
        store(&at, &b)?;
        Ok(b)
    }
    pub fn starts(&self, setting: Option<Setting>) -> BTreeSet<i32> { self.left(setting).iter().map(|j| self.cases[j.case].start).collect() }
    pub fn worlds(&self, setting: Option<Setting>) -> Result<Vec<(String, Setting, u64)>, String> {
        self.cases.iter().flat_map(|c| c.settings.iter().filter(move |s| setting.is_none_or(|x| x == **s)).map(move |s| (c, *s))).map(|(c, s)| {
            let (systems, brain) = systems(s)?;
            Ok((c.id.clone(), s, Engine::load(self.source(c.start)?, systems, brain, &self.ready(c, s)?)?.fingerprint()))
        }).collect()
    }
    pub fn run(&self, setting: Option<Setting>, seconds: f64, hands: usize, say: impl Fn(String) + Sync) -> Result<usize, String> {
        let left = self.left(setting);
        if self.starts(setting).len() > 1 { return Err("one process plays cases of one start of the game only".into()); }
        let began = Instant::now();
        let mut worlds: Vec<(usize, Setting)> = left.iter().map(|j| (j.case, j.setting)).collect();
        worlds.dedup();
        let done = AtomicUsize::new(0);
        let wrong = Mutex::new(None);
        let slowest = Mutex::new(BTreeMap::<Setting, f64>::new());
        let packs = Mutex::new(BTreeMap::<(usize, Setting), Arc<Vec<u8>>>::new());
        let crew = |n: usize, work: &(dyn Fn(usize) -> Result<(), String> + Sync)| {
            let next = AtomicUsize::new(0);
            std::thread::scope(|s| for _ in 0..hands.max(1) { s.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("threads");
                loop { let i = next.fetch_add(1, Ordering::SeqCst); if i >= n || wrong.lock().unwrap().is_some() { break; } if let Err(x) = pool.install(|| work(i)) { *wrong.lock().unwrap() = Some(x); } }
            }); });
        };
        let late = |more: f64| began.elapsed().as_secs_f64() + more > seconds;
        for few in worlds.chunks(hands.max(1)) {
            if late(0.0) { break; }
            crew(few.len(), &|i| { let b = self.ready(&self.cases[few[i].0], few[i].1)?; packs.lock().unwrap().insert(few[i], Arc::new(b)); Ok(()) });
            if let Some(x) = wrong.lock().unwrap().take() { return Err(x); }
            say(format!("{:.0} s: {} worlds ready", began.elapsed().as_secs_f64(), few.len()));
            let mine: Vec<&Job> = left.iter().filter(|j| few.contains(&(j.case, j.setting))).collect();
            crew(mine.len(), &|i| {
                let j = mine[i];
                let c = &self.cases[j.case];
                if late(slowest.lock().unwrap().get(&j.setting).map_or(0.0, |x| x * f64::from(c.months))) { return Ok(()); }
                let pack = packs.lock().unwrap()[&(j.case, j.setting)].clone();
                let p = play(c, j.setting, &c.branches[j.branch], j.seed, self.source(c.start)?, &pack, &self.code)?;
                { let mut s = slowest.lock().unwrap(); let x = s.entry(j.setting).or_default(); *x = x.max(p.seconds / f64::from(c.months)); }
                store(&self.at(j), &serde_json::to_vec(&p).map_err(|e| e.to_string())?)?;
                done.fetch_add(1, Ordering::SeqCst);
                say(format!("{:.0} s: {} {} {}-{} took {:.0} s{}", began.elapsed().as_secs_f64(), c.id, j.setting.id(), p.branch, p.seed, p.seconds, if p.refused.is_empty() { String::new() } else { format!(", refused: {}", p.refused.join("; ")) }));
                Ok(())
            });
            if let Some(x) = wrong.lock().unwrap().take() { return Err(x); }
            packs.lock().unwrap().clear();
        }
        Ok(left.len() - done.load(Ordering::SeqCst))
    }
}
fn store(at: &Path, b: &[u8]) -> Result<(), String> {
    let part = at.with_extension("part");
    fs::create_dir_all(at.parent().unwrap_or(at)).and_then(|()| fs::write(&part, b)).and_then(|()| fs::rename(&part, at)).map_err(|e| format!("{}: {e}", at.display()))
}

pub fn take(v: &[f64], t: &Take, unit: Unit) -> Option<f64> {
    let (a, b) = (t.from as usize, t.to as usize);
    if b >= v.len() { return None; }
    let part = &v[a..=b];
    let (high, low) = (part.iter().copied().fold(f64::NEG_INFINITY, f64::max), part.iter().copied().fold(f64::INFINITY, f64::min));
    let end = match t.how { How::At => return Some(v[b]), How::Mean => return Some(part.iter().sum::<f64>() / part.len() as f64), How::Highest => return Some(high), How::Lowest => return Some(low), How::Change => v[b], How::Rise => high, How::Fall => low };
    match unit { Unit::Points | Unit::Level => Some(end - v[a]), Unit::Percent => (v[a].abs() > 1e-12).then(|| end / v[a] - 1.0), Unit::Times => (v[a].abs() > 1e-12).then(|| end / v[a]) }
}
fn gap(x: f64, y: f64, unit: Unit) -> f64 { match unit { Unit::Points | Unit::Level => x - y, Unit::Percent => x / if y.abs() < 1e-12 { 1.0 } else { y } - 1.0, Unit::Times => x / if y.abs() < 1e-12 { 1.0 } else { y } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict { Passes, Fails, Unjudged }
impl Verdict { pub fn say(self) -> &'static str { match self { Verdict::Passes => "passes", Verdict::Fails => "fails", Verdict::Unjudged => "cannot be judged" } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Judged { pub model: f64, pub low: f64, pub high: f64, pub caused: f64, pub chance: f64, pub count: usize, pub band: (Option<f64>, Option<f64>), pub record: (Option<f64>, Option<f64>), pub source: String, pub verdict: Verdict, pub why: String }

fn median(v: &[f64]) -> f64 { let mut v = v.to_vec(); v.sort_by(f64::total_cmp); let n = v.len(); if n == 0 { 0.0 } else if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 } }
pub struct Known { pub low: Option<f64>, pub high: Option<f64>, pub source: String, pub address: String, pub fetched: String, pub read: Read }
pub fn known(data: &GameData, l: &Line) -> Result<Known, String> {
    let r = &l.record;
    let Some(p) = &r.past else { return Ok(Known { low: r.low, high: r.high, source: r.source.clone(), address: r.address.clone(), fetched: r.fetched.clone(), read: r.read.unwrap_or(Read::Memory) }) };
    let c = format::case(data, &p.case)?;
    let s = c.series.iter().find(|s| s.id == p.series).ok_or(format!("no series {} in {}", p.series, p.case))?;
    let first = format::month(&p.from).zip(format::month(&s.from)).and_then(|(a, b)| (a >= b).then(|| ((a - b) as u32 / s.every) as usize)).ok_or(format!("{}: {} is before the series", l.id, p.from))?;
    let (a, b) = (first + (p.take.from / s.every) as usize, first + (p.take.to / s.every) as usize);
    let part: Vec<f64> = s.values.get(a..=b).ok_or(format!("{}: the series ends too early", l.id))?.iter().flatten().copied().collect();
    if part.len() < b - a { return Err(format!("{}: the series has holes there", l.id)); }
    let x = take(&part, &Take { how: p.take.how, from: 0, to: part.len() as u32 - 1 }, l.unit).ok_or(format!("{}: no value in the record", l.id))?;
    Ok(Known { low: Some(x), high: Some(x), source: format!("{}, {}, {}", s.source, s.code, p.from), address: s.address.clone(), fetched: s.fetched.clone(), read: Read::Source })
}
fn band(low: Option<f64>, high: Option<f64>, t: &Tolerance) -> (Option<f64>, Option<f64>) {
    let (n, p) = (t.times.unwrap_or(1.0), t.points.unwrap_or(0.0));
    (low.map(|x| if x >= 0.0 { x / n } else { x * n } - p), high.map(|x| if x >= 0.0 { x * n } else { x / n } + p))
}
pub fn judge(data: &GameData, c: &Case, l: &Line, pieces: &[Piece]) -> Result<Judged, String> {
    let k = known(data, l)?;
    let path = |b: &str, seed: u32, s: &str, figure: &str| pieces.iter().find(|p| p.branch == b && p.seed == seed).and_then(|p| p.series.get(s)?.get(figure)).ok_or(format!("{}: {figure} is not known for {s}", l.id));
    let apart = |x: &str, y: &str, seed: u32, s: &str, figure: &str, t: &Take, unit: Unit| -> Result<f64, String> {
        let d: Vec<f64> = path(x, seed, s, figure)?.iter().zip(path(y, seed, s, figure)?).map(|(x, y)| gap(*x, *y, unit)).collect();
        take(&d, t, if unit == Unit::Times { Unit::Times } else { Unit::Points }).ok_or(format!("{}: {figure} has no value in the window", l.id))
    };
    let states = if l.states.is_empty() { &c.states } else { &l.states };
    let (mut values, mut caused, mut still) = (vec![], vec![], vec![]);
    for s in states { for seed in 0..c.seeds {
        let x = take(path(&l.branch, seed, s, &l.figure)?, &l.take, l.unit).ok_or(format!("{}: {} has no value in the window", l.id, l.figure))?;
        let per = match (&l.over, &l.against) {
            (Some(o), Some(b)) => { let d = apart(&l.branch, b, seed, s, &o.figure, &o.take, o.unit)?; if d.abs() < 1e-12 { return Err(format!("{}: {} did not move in {s}", l.id, o.figure)); } d }
            _ => l.per_gdp.map_or(Ok(1.0), |k| path(PLAIN, seed, s, "gdp").map(|v| k * v[0]))?,
        };
        values.push(match &l.against { Some(b) => apart(&l.branch, b, seed, s, &l.figure, &l.take, l.unit)? / per, None => x });
        let moved = |b: &str| if l.against.is_some() { apart(b, PLAIN, seed, s, &l.figure, &l.take, l.unit) } else if matches!(l.take.how, How::Rise | How::Fall | How::Highest | How::Lowest) {
            let (x, y) = (path(b, seed, s, &l.figure)?, path(PLAIN, seed, s, &l.figure)?);
            let at = |m: usize| gap(x[m], y[m], l.unit);
            let from = l.take.from as usize;
            let still = if l.unit == Unit::Times { 1.0 } else { 0.0 };
            let begun = if matches!(l.take.how, How::Rise | How::Fall) { at(from) } else { still };
            Ok((from..=l.take.to as usize).map(|m| match l.unit { Unit::Points | Unit::Level => at(m) - begun, Unit::Percent => (1.0 + at(m)) / (1.0 + begun).max(1e-9) - 1.0, Unit::Times => at(m) / begun.max(1e-9) }).fold(still, |a, v| if (v - still).abs() > (a - still).abs() { v } else { a }))
        } else {
            let of = |b: &str| take(path(b, seed, s, &l.figure)?, &l.take, l.unit).ok_or(format!("{}: {} has no value in the window", l.id, l.figure));
            Ok(match l.unit { Unit::Percent => (1.0 + of(b)?) / (1.0 + of(PLAIN)?).max(1e-9) - 1.0, u => gap(of(b)?, of(PLAIN)?, u) })
        };
        caused.push(moved(&l.branch)? / per);
        still.push((moved(PLACEBO)? - if l.unit == Unit::Times { 1.0 } else { 0.0 }) / per);
    } }
    let chance = (still.iter().map(|x| x * x).sum::<f64>() / still.len().max(1) as f64).sqrt();
    let (model, due) = (median(&values), median(&caused) - if l.unit == Unit::Times { 1.0 } else { 0.0 });
    let edge = band(k.low, k.high, &l.tolerance);
    let refused: Vec<&String> = pieces.iter().filter(|p| p.branch == l.branch).flat_map(|p| &p.refused).filter(|x| states.iter().any(|s| x.contains(&format!(" in {s}:")))).collect();
    let inside = edge.0.is_none_or(|x| model >= x) && edge.1.is_none_or(|x| model <= x);
    let near = [edge.0, edge.1].into_iter().flatten().map(|x| (model - x).abs()).fold(f64::INFINITY, f64::min);
    let zero = if l.unit == Unit::Times { 1.0 } else { 0.0 };
    let sign = match edge { (Some(a), _) if a > zero => 1.0, (_, Some(b)) if b < zero => -1.0, _ => 0.0 };
    let idle = l.branch != PLAIN && !l.steady && sign != 0.0 && (due * sign <= 0.0 || due.abs() <= TIMES * chance);
    let (verdict, why) = if k.read != Read::Source { (Verdict::Unjudged, if k.read == Read::Summary { "the record was read in a summary only" } else { "the record is from memory, unchecked" }.to_string()) }
        else if !refused.is_empty() { (Verdict::Unjudged, format!("an order was refused: {}", refused[0])) }
        else if near <= TIMES * chance && chance > 0.0 { (Verdict::Unjudged, "chance alone could carry it over the edge".into()) }
        else if inside && idle { (Verdict::Fails, "inside the band, but the decision did not cause it".into()) }
        else if inside { (Verdict::Passes, String::new()) }
        else { (Verdict::Fails, if idle { "the decision moves it the other way or not at all" } else {
            let under = edge.0.is_some_and(|x| model < x);
            let none = if l.unit == Unit::Times { 1.0 } else { 0.0 };
            match (edge.0.is_some_and(|x| x >= none), edge.1.is_some_and(|x| x <= none)) { (true, false) if under => "weaker than the band", (true, false) => "stronger than the band", (false, true) if under => "stronger than the band", (false, true) => "weaker than the band", _ if under => "below the band", _ => "above the band" }
        }.to_string()) };
    let ends = |f: fn(f64, f64) -> f64, from: f64| values.iter().copied().fold(from, f);
    Ok(Judged { model, low: ends(f64::min, f64::INFINITY), high: ends(f64::max, f64::NEG_INFINITY), caused: due, chance, count: values.len(), band: edge, record: (k.low, k.high), source: k.source, verdict, why })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry { pub verdict: Verdict, pub model: f64 }
pub type Kept = BTreeMap<String, Entry>;
pub struct Row { pub key: String, pub case: usize, pub line: usize, pub setting: Setting, pub result: Result<Judged, String>, pub code: BTreeSet<String> }
pub fn verdicts() -> Kept { read(&home().join("verdicts.json")).unwrap_or_default() }
pub fn keep(k: &Kept) -> Result<(), String> { store(&home().join("verdicts.json"), format!("{}\n", serde_json::to_string_pretty(k).map_err(|e| e.to_string())?).as_bytes()) }
impl Bench {
    pub fn rows(&self) -> Result<Vec<Row>, String> {
        let mut out = vec![];
        for (n, c) in self.cases.iter().enumerate() { for s in &c.settings {
            let jobs: Vec<Job> = self.jobs(Some(*s)).into_iter().filter(|j| j.case == n).collect();
            let pieces: Vec<Piece> = jobs.iter().filter_map(|j| self.piece(j)).collect();
            let data = self.source(c.start)?;
            for (i, l) in c.lines.iter().enumerate() {
                let result = if pieces.len() < jobs.len() { Err(format!("{} of {} pieces are missing", jobs.len() - pieces.len(), jobs.len())) } else { judge(&data, c, l, &pieces) };
                out.push(Row { key: format!("{}/{}/{}", c.id, l.id, s.id()), case: n, line: i, setting: *s, result, code: pieces.iter().map(|p| p.code.clone()).collect() });
            }
        } }
        Ok(out)
    }
}
pub fn paths(b: &Bench) -> Result<String, String> {
    let mut s = String::new();
    for (n, c) in b.cases.iter().enumerate().filter(|(_, c)| !c.paths.is_empty()) { for setting in &c.settings {
        let pieces: Vec<Piece> = b.jobs(Some(*setting)).into_iter().filter(|j| j.case == n).filter_map(|j| b.piece(&j)).collect();
        let quarters: Vec<usize> = (3..=c.months as usize).step_by(3).collect();
        let _ = writeln!(s, "**{}** ({}), difference from nothing done, median of states and seeds, by quarter\n\n| | {} |\n|---|{}", c.id, setting.id(), quarters.iter().map(|m| format!("{}", m / 3)).collect::<Vec<_>>().join(" | "), "---|".repeat(quarters.len()));
        for branch in c.branches.iter().skip(1) { for figure in &c.paths {
            let share = lab::share(figure);
            let at = |m: usize| -> Option<f64> {
                let v: Vec<f64> = pieces.iter().filter(|p| p.branch == branch.id).flat_map(|p| { let plain = pieces.iter().find(|q| q.branch == PLAIN && q.seed == p.seed); c.states.iter().filter_map(move |k| { let (x, y) = (*p.series.get(k)?.get(figure)?.get(m)?, *plain?.series.get(k)?.get(figure)?.get(m)?); Some(if share { x - y } else { x / y - 1.0 }) }) }).collect();
                (!v.is_empty()).then(|| median(&v))
            };
            let _ = writeln!(s, "| {}: {figure} | {} |", branch.name, quarters.iter().map(|m| at(*m).map_or(String::new(), |x| if share { format!("{:+.2}", x * 100.0) } else { format!("{:+.2}%", x * 100.0) })).collect::<Vec<_>>().join(" | "));
        } }
        s.push('\n');
    } }
    Ok(s)
}
fn shown(x: f64, unit: Unit) -> String { match unit { Unit::Points => format!("{:+.1} pts", x * 100.0), Unit::Percent => format!("{:+.1}%", x * 100.0), Unit::Times => format!("×{x:.2}"), Unit::Level => format!("{x:.3}") } }
fn range(r: (Option<f64>, Option<f64>), unit: Unit) -> String { match r { (Some(a), Some(b)) if (a - b).abs() < 1e-12 => shown(a, unit), (Some(a), Some(b)) => format!("{} to {}", shown(a, unit), shown(b, unit)), (Some(a), None) => format!("at least {}", shown(a, unit)), (None, Some(b)) => format!("at most {}", shown(b, unit)), _ => String::new() } }
pub fn table(b: &Bench, rows: &[Row], old: &Kept) -> String {
    let mut s = String::from("| Case, line | World | Model: median (lowest to highest) | Due to the decision (chance) | Record | Accepted | Verdict |\n|---|---|---|---|---|---|---|\n");
    let mut count = BTreeMap::<&str, usize>::new();
    for r in rows {
        let (c, l) = (&b.cases[r.case], &b.cases[r.case].lines[r.line]);
        match &r.result {
            Ok(j) => {
                *count.entry(j.verdict.say()).or_default() += 1;
                let changed = old.get(&r.key).filter(|e| e.verdict != j.verdict).map_or(String::new(), |e| format!(" (was: {})", e.verdict.say()));
                let place = if l.unit == Unit::Times { 1.0 } else { 0.0 };
                let chance = match l.unit { Unit::Points => format!("{:.2} pts", j.chance * 100.0), Unit::Percent => format!("{:.2}%", j.chance * 100.0), _ => format!("{:.4}", j.chance) };
                let _ = writeln!(s, "| **{}**, {} | {} | {} ({} to {}, n={}) | {} ({chance}) | {} | {} | **{}**{changed}{} |", c.id, l.about, r.setting.id(), shown(j.model, l.unit), shown(j.low, l.unit), shown(j.high, l.unit), j.count, shown(j.caused + place, l.unit), range(j.record, l.unit), range(j.band, l.unit), j.verdict.say(), if j.why.is_empty() { String::new() } else { format!(": {}", j.why) });
            }
            Err(x) => { *count.entry("not measured").or_default() += 1; let _ = writeln!(s, "| **{}**, {} | {} | | | | | not measured: {x} |", c.id, l.about, r.setting.id()); }
        }
    }
    let _ = writeln!(s, "\n{}", count.iter().map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join(", "));
    s
}
pub fn sources(b: &Bench) -> Result<String, String> {
    let mut s = String::from("| Case, line | Record | Source | How it was read | Tolerance and its reason |\n|---|---|---|---|---|\n");
    for c in &b.cases { let d = b.source(c.start)?; for l in &c.lines {
        let k = known(&d, l)?;
        let how = match k.read { Read::Source => format!("at the source, {}", k.fetched), Read::Summary => "in a summary only".into(), Read::Memory => "from memory, unchecked".into() };
        let t = match (l.tolerance.times, l.tolerance.points) { (Some(x), _) => format!("×{x}: "), (_, Some(p)) => format!("±{} pts: ", p * 100.0), _ => String::new() };
        let _ = writeln!(s, "| {}, {} | {} | {} {} | {how} | {t}{} |", c.id, l.about, l.record.about, k.source, k.address, l.tolerance.why);
    } }
    Ok(s)
}
