use crate::game::*;
use crate::{game::Mode, guide::past::Past};
use crate::scenario::{self, Scenario, run::Running, shelf};
use ni_core::{engine::metrics, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write, fs, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

const WORLD: &str = "world";
const LOUD: f64 = 50.0;
const SHOWN: usize = 60;
pub const HOLIDAY: &str = "Declare a new national holiday.";
const TIMES: f64 = 3.0;
pub const ENOUGH: usize = 3;
pub const LAW: &str = "law";
const SHARES: [&str; 20] = ["core.expected_inflation", "core.credibility", "core.loan_rate", "core.currency_gap", "core.run_on_the_currency", "core.reserves_in_months", "core.bank_panic", "core.bank_trust", "core.credit", "core.bank_capital", "core.central_bank_bonds", "core.market_access", "core.in_default", "core.empty_shelves", "core.unemployment", "core.balance_to_gdp", "core.debt_to_gdp", "core.inequality", "core.shadow_economy", "core.printed"];
const RATES: [&str; 18] = ["growth", "inflation", "unemployment", "approval", "mood", "stability", "trust", "gini", "crime", "legitimacy", "unrest", "coup_risk", "bond_yield", "policy_rate", "shadow_share", "health", "education", "fear"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step { pub action: String, #[serde(default)] pub params: Value, #[serde(default)] pub after: u32, #[serde(default)] pub country: Option<String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Branch { pub name: String, pub steps: Vec<Step>, #[serde(skip_serializing_if = "Option::is_none")] pub scenario: Option<String>, #[serde(skip_serializing_if = "std::ops::Not::not")] pub placebo: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan { pub name: String, pub years: u32, pub runs: u32, pub countries: Vec<String>, pub branches: Vec<Branch>, #[serde(skip_serializing_if = "Option::is_none")] pub start: Option<i32>, #[serde(skip_serializing_if = "Option::is_none")] pub seed: Option<u64>, #[serde(skip_serializing_if = "Vec::is_empty")] pub watch: Vec<String>, #[serde(skip_serializing_if = "Vec::is_empty")] pub awake: Vec<String>, #[serde(skip_serializing_if = "Option::is_none")] pub months: Option<u32> }
impl Plan { pub fn span(&self) -> u32 { self.months.unwrap_or(self.years * 12) } }
impl Default for Plan { fn default() -> Self { Plan { name: String::new(), years: 3, runs: 1, countries: vec![], branches: vec![], start: None, seed: None, watch: vec![], awake: vec![], months: None } } }

type Series = BTreeMap<String, BTreeMap<String, Vec<f64>>>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Title { pub pl: String, pub en: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Happening { pub key: String, pub date: i32, pub title: Title, pub importance: f64, pub countries: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run { pub branch: usize, pub seed: u64, pub series: Series, pub events: Vec<Happening>, pub refused: Vec<String>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub decisions: Vec<Value>, pub seconds: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report { pub plan: Plan, pub start: i32, pub months: u32, pub runs: Vec<Run>, pub cancelled: bool }

#[derive(Default)]
pub struct Lab { pub state: Mutex<Value>, pub stop: AtomicBool }

pub fn check(e: &Engine, p: &mut Plan) -> Result<(), String> {
    if p.branches.is_empty() || p.branches.len() > 6 { return Err("an experiment needs between 1 and 6 branches".into()); }
    if !(1..=50).contains(&p.years) || !(1..=20).contains(&p.runs) { return Err("choose 1 to 50 years and 1 to 20 repetitions".into()); }
    for c in &p.countries { e.data.find_country(c).ok_or(format!("unknown country {c}"))?; }
    if p.branches.iter().any(|b| b.scenario.is_some()) { return Err("scenarios are compared from the library, not from a running world".into()); }
    if p.countries.len() > 12 { return Err("no more than 12 countries can be followed".into()); }
    let span = p.span();
    for (i, b) in p.branches.iter_mut().enumerate() {
        if b.name.trim().is_empty() { b.name = format!("{}", (b'A' + i as u8) as char); }
        for s in &b.steps { if s.after >= span { return Err("a step falls after the end of the experiment".into()); } if !e.actions().any(|a| a.id == s.action) { return Err(format!("unknown action {}", s.action)); } }
        for s in b.steps.iter().filter(|s| s.after == 0) { e.preview(&command(e, s)?)?; }
    }
    if p.name.trim().is_empty() { p.name = format!("{:04}-{:02}", e.world.date.year(), e.world.date.month()); }
    Ok(())
}
fn command(e: &Engine, s: &Step) -> Result<Command, String> {
    let actor = match &s.country { Some(k) => e.data.find_country(k).ok_or(format!("unknown country {k}"))?, None => e.world.country_ids().next().ok_or("choose a country")? };
    Ok(Command::new(actor, Source::Editor, &s.action, if s.params.is_null() { json!({}) } else { s.params.clone() }))
}
pub fn perform(e: &mut Engine, s: &Step) -> Result<(), String> {
    let c = command(e, s)?;
    if s.action != LAW {
        let who = c.actor;
        if s.action.starts_with("editor.") || !e.world.country(who).alive() { return e.execute(c).map(|_| ()); }
        let was = std::mem::replace(&mut e.world.country_mut(who).controller, Controller::Player { player: 0 });
        let done = e.execute(c).map(|_| ());
        e.world.country_mut(who).controller = was;
        return done;
    }
    let (told, _) = crate::programme::enact(e, c.actor, s.params["text"].as_str().ok_or("missing “text”")?)?;
    match told.iter().flat_map(|p| p["done"].as_array().into_iter().flatten()).find_map(|x| x["error"].as_str()) { Some(x) => Err(x.into()), None => Ok(()) }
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
const MADE: [&str; 8] = ["electronics_ind", "car_ind", "machinery_ind", "electrical_ind", "medical_ind", "aerospace", "arms_ind", "advanced_arms"];
const DEARER: [&str; 5] = ["crude_oil", "natural_gas", "cereals", "steel", "freight"];
pub const EXCHANGES: &str = "exchanges";
pub const CURRENCIES: &str = "currencies";

struct Meter { industries: Vec<usize>, goods: Vec<usize>, base: BTreeMap<CountryId, (f64, f64)>, chain: BTreeMap<(CountryId, String), f64> }
impl Meter {
    fn new(d: &GameData) -> Self {
        let industries: Vec<usize> = (0..d.industries.len()).filter(|i| { let id = d.industries[*i].id.as_str(); id.contains("chip") || MADE.contains(&id) }).collect();
        let mut goods: Vec<usize> = industries.iter().flat_map(|i| d.industries[*i].outputs.iter().map(|o| o.0.i())).chain(DEARER.iter().filter_map(|k| d.find_good(k)).map(|g| g.i())).collect();
        goods.sort_unstable();
        goods.dedup();
        Meter { industries, goods, base: BTreeMap::new(), chain: BTreeMap::new() }
    }
    fn world(&mut self, e: &Engine, out: &mut BTreeMap<String, Vec<f64>>) {
        let (w, d) = (&e.world, &e.data);
        let mut put = |k: String, v: f64| out.entry(k).or_default().push(v);
        let alive: Vec<&Country> = w.countries.iter().filter(|c| c.alive()).collect();
        let usd = |c: &Country, v: f64| v / c.econ.m.fx.max(1e-9);
        let mut output = 0.0;
        for c in &alive { let b = *self.base.entry(c.id).or_insert_with(|| (usd(c, c.econ.m.gdp), c.econ.m.gdp_real.max(1e-9))); output += b.0 * c.econ.m.gdp_real / b.1; }
        put("output".into(), output);
        put("trade".into(), alive.iter().map(|c| usd(c, c.econ.m.exports)).sum());
        put("trade_real".into(), alive.iter().map(|c| c.econ.x.import_qty.iter().sum::<f64>() * WEEKS_PER_YEAR).sum());
        put("stock".into(), w.market.index);
        put("fear".into(), w.market.fear);
        for i in &self.industries { put(format!("made.{}", d.industries[*i].id), alive.iter().map(|c| c.econ.x.output.get(*i).copied().unwrap_or(0.0)).sum::<f64>() * WEEKS_PER_YEAR); }
        for g in &self.goods { put(format!("price.{}", d.goods[*g].id), w.trade.world_price.get(*g).copied().unwrap_or(1.0)); }
    }
    fn state(&mut self, e: &Engine, c: CountryId, out: &mut BTreeMap<String, Vec<f64>>) {
        let (co, d) = (e.world.country(c), &e.data);
        let live = f64::from(co.alive());
        let mut put = |k: String, v: f64| out.entry(k).or_default().push(v * live);
        for i in &self.industries { put(format!("made.{}", d.industries[*i].id), co.econ.x.output.get(*i).copied().unwrap_or(0.0) * WEEKS_PER_YEAR); }
        for g in &self.goods { put(format!("price.{}", d.goods[*g].id), co.econ.x.pd.get(*g).copied().unwrap_or(1.0)); }
        let mut caps: BTreeMap<&str, (f64, f64)> = d.industries.iter().filter(|i| !matches!(i.sector.as_str(), "illegal" | "public")).map(|i| (i.sector.as_str(), (0.0, 0.0))).collect();
        for l in &co.market.list {
            let Some(f) = co.firms.get(l.firm as usize) else { continue };
            let Some(x) = caps.get_mut(d.industries[f.industry.i()].sector.as_str()) else { continue };
            let was = l.hist.len().checked_sub(2).map_or(l.last, |n| f64::from(l.hist[n]) * l.last / f64::from(l.hist[n + 1]).max(1e-9));
            x.0 += l.last;
            x.1 += was;
        }
        for (k, (now, was)) in caps {
            let x = self.chain.entry((c, k.into())).or_insert(100.0);
            if now > 0.0 && was > 0.0 { *x *= (now / was).clamp(0.05, 20.0); }
            put(format!("sector.{k}"), *x);
        }
    }
}
fn record(e: &Engine, follow: &[CountryId], watch: &[String], meter: &mut Meter, out: &mut Series) {
    let area = out.entry(WORLD.into()).or_default();
    for (k, v) in whole(&e.world) { area.entry(k).or_default().push(v); }
    meter.world(e, area);
    for c in follow {
        let co = e.world.country(*c);
        let area = out.entry(e.data.countries[c.i()].iso3.clone()).or_default();
        for (k, v) in metrics(co) { area.entry(k.into()).or_default().push(if co.alive() { v } else { 0.0 }); }
        if !watch.is_empty() { for (k, v) in crate::probe::pick(e, *c, watch) { area.entry(k).or_default().push(if co.alive() { v } else { 0.0 }); } }
        meter.state(e, *c, area);
    }
    for c in e.world.countries.iter().filter(|c| c.market.ready) {
        let id = &e.data.countries[c.id.i()].iso3;
        let v = if c.alive() { (c.market.index, 1.0 / c.econ.m.fx.max(1e-9)) } else { (0.0, 0.0) };
        out.entry(EXCHANGES.into()).or_default().entry(id.clone()).or_default().push(v.0);
        out.entry(CURRENCIES.into()).or_default().entry(id.clone()).or_default().push(v.1);
    }
}
#[derive(Clone, Copy)]
enum Hand<'a> { Rules, Minds(&'a dyn ni_llm::Answers, &'a crate::minds::Tape), Past(&'a Past, u32) }
fn run(mut e: Engine, mut story: Option<Running>, mut refused: Vec<String>, by: Hand, p: &Plan, branch: usize, wait: &impl Fn() -> bool, tick: &impl Fn(u32)) -> Result<Option<Run>, String> {
    let t = Instant::now();
    if matches!(by, Hand::Rules) { for c in &mut e.world.countries { if matches!(c.controller, Controller::Player { .. }) { c.controller = Controller::Algorithm; } } }
    let follow: Vec<CountryId> = p.countries.iter().filter_map(|k| e.data.find_country(k)).collect();
    let from = if story.is_some() { 0 } else { e.world.events.len() };
    let mut series = Series::new();
    let mut meter = Meter::new(&e.data);
    for m in 0..p.span() {
        for s in p.branches[branch].steps.iter().filter(|s| s.after == m) { if let Err(x) = perform(&mut e, s) { refused.push(format!("{}: {x}", s.action)); } }
        record(&e, &follow, &p.watch, &mut meter, &mut series);
        match by {
            Hand::Minds(a, t) => { if branch == ANSWERS && m > 0 { t.turn(&mut e)?; } crate::minds::month(&mut e, a, &[]); }
            Hand::Past(x, copy) => x.month(&mut e, m, branch, copy),
            Hand::Rules => {}
        }
        while !e.step(&[]) { if !wait() { return Ok(None); } }
        if let Some(x) = &mut story { for told in scenario::tick(&mut e, x) { for s in told["steps"].as_array().into_iter().flatten() { if let Some(why) = s["error"].as_str() { refused.push(format!("{}: {why}", s["step"]["do"].as_str().unwrap_or("scenario"))); } } } }
        if !wait() { return Ok(None); }
        tick(m + 1);
    }
    record(&e, &follow, &p.watch, &mut meter, &mut series);
    if let Hand::Past(x, copy) = by { x.ended(&e, branch, copy); }
    let w = &e.world;
    let events = w.events[from.min(w.events.len())..].iter().filter(|x| x.importance >= LOUD && x.key != "god.deed").map(|x| Happening { key: x.key.clone(), date: x.date.0, title: { let say = |l: &str| w.render_linked(&e.data, l, &format!("event.{}.title", x.key), &x.args); Title { pl: say("pl"), en: say("en") } }, importance: x.importance, countries: x.countries.iter().map(|c| e.data.countries[c.i()].iso3.clone()).collect() }).collect();
    let decisions = w.minds.record.iter().map(|d| crate::minds::view::plain(&e, d)).collect();
    Ok(Some(Run { branch, seed: w.seed, series, events, refused, decisions, seconds: t.elapsed().as_secs_f64() }))
}
fn stats(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (m, if v.len() < 2 { 0.0 } else { (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() })
}
pub fn share(m: &str) -> bool { RATES.contains(&m) || SHARES.contains(&m) || m.starts_with("good.") && (m.ends_with("_share") || m.ends_with(".unmet")) }
fn effects(r: &Report, area: &str, m: &str) -> Vec<Value> {
    let Some(placebo) = r.plan.branches.iter().position(|b| b.placebo) else { return vec![] };
    let points = share(m);
    let find = |b: usize, seed: u64| r.runs.iter().find(|x| x.branch == b && x.seed == seed)?.series.get(area)?.get(m).filter(|v| v.len() > 1);
    let whole = |v: &[f64]| v[1..].iter().sum::<f64>() / (v.len() - 1) as f64;
    let last = |v: &[f64]| v[v.len() - 1];
    let gaps = |b: usize, take: &dyn Fn(&[f64]) -> f64| -> Vec<f64> {
        r.runs.iter().filter(|x| x.branch == 0).filter_map(|x| {
            let (was, now) = (take(find(0, x.seed)?), take(find(b, x.seed)?));
            if points { Some(now - was) } else { (was.abs() > 1e-9).then(|| now / was - 1.0) }
        }).collect()
    };
    let chance = |take: &dyn Fn(&[f64]) -> f64| {
        let left: Vec<f64> = r.runs.iter().filter(|x| x.branch == 0).filter_map(|x| Some(take(find(0, x.seed)?))).collect();
        let (mean, spread) = stats(&left);
        if points || mean.abs() <= 1e-9 { spread } else { spread / mean.abs() }
    };
    let judge = |b: usize, take: &dyn Fn(&[f64]) -> f64| {
        let (v, still) = (gaps(b, take), gaps(placebo, take));
        let noise = (still.iter().map(|x| x * x).sum::<f64>() / still.len().max(1) as f64).sqrt();
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        let agree = v.iter().all(|x| *x > 0.0) || v.iter().all(|x| *x < 0.0);
        let least = if points { 0.0005 } else { 0.001 };
        json!({"value": mean, "noise": noise, "chance": chance(take), "real": b != 0 && b != placebo && v.len() >= ENOUGH && still.len() >= ENOUGH && agree && mean.abs() > least && mean.abs() > TIMES * noise})
    };
    (0..r.plan.branches.len()).map(|b| json!({"points": points, "average": judge(b, &whole), "end": judge(b, &last)})).collect()
}
pub fn summary(r: &Report) -> Value {
    let mut table: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();
    let Some(first) = r.runs.first() else { return json!({"table": {}, "curves": {}, "only": []}) };
    let mut curves: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();
    for (area, ms) in &first.series { for (m, v) in ms { for b in 0..r.plan.branches.len() {
        let mine: Vec<&Vec<f64>> = r.runs.iter().filter(|x| x.branch == b).filter_map(|x| x.series.get(area)?.get(m)).collect();
        let at = |i: usize| stats(&mine.iter().filter_map(|x| x.get(i).copied()).collect::<Vec<_>>());
        let last = at(v.len().saturating_sub(1));
        table.entry(area.clone()).or_default().entry(m.clone()).or_default().push({ let all: Vec<f64> = (0..v.len()).map(|i| at(i).0).collect(); json!({"start": at(0).0, "mean": last.0, "spread": last.1, "average": all.iter().skip(1).sum::<f64>() / (all.len().max(2) - 1) as f64, "low": all.iter().copied().fold(f64::INFINITY, f64::min), "high": all.iter().copied().fold(f64::NEG_INFINITY, f64::max)}) });
        let line: Vec<(f64, f64)> = (0..v.len()).map(at).collect();
        curves.entry(area.clone()).or_default().entry(m.clone()).or_default().push(json!({"mean": line.iter().map(|x| x.0).collect::<Vec<_>>(), "spread": if mine.len() > 1 { json!(line.iter().map(|x| x.1).collect::<Vec<_>>()) } else { Value::Null }}));
    } } }
    for (area, ms) in &mut table { for (m, line) in ms { for (x, v) in line.iter_mut().zip(effects(r, area, m)) { x["effect"] = v; } } }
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
pub fn again(n: u32) -> u64 { u64::from(n) * 0x9E37_79B9 + 17 }
type Made<'a> = Result<(Engine, Option<Running>, Vec<String>, Hand<'a>), String>;
fn sweep<'a>(p: &Plan, start: Date, make: impl Fn(usize, u32) -> Made<'a>, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let months = p.span();
    let total = months * p.runs * p.branches.len() as u32;
    let mut runs = vec![];
    let mut cancelled = false;
    'all: for n in 0..p.runs { for b in 0..p.branches.len() {
        let before = runs.len() as u32 * months;
        let (e, story, refused, by) = make(b, n)?;
        match run(e, story, refused, by, p, b, &wait, &|m| tell(before + m, total, b))? { Some(x) => runs.push(x), None => { cancelled = true; break 'all; } }
    } }
    Ok(Report { plan: p.clone(), start: start.0, months, runs, cancelled })
}
pub fn execute(data: Arc<GameData>, packed: &[u8], start: Date, p: &Plan, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> { replay(data, packed, start, p, 0, wait, tell) }
pub fn elsewhere(data: Arc<GameData>, packed: &[u8], start: Date, p: &Plan, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> { replay(data, packed, start, p, 1, wait, tell) }
fn replay(data: Arc<GameData>, packed: &[u8], start: Date, p: &Plan, skipped: u32, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let make = |_: usize, n: u32| {
        let (systems, brain) = crate::chosen(&p.awake)?;
        let mut e = Engine::load(data.clone(), systems, brain, packed)?;
        if n + skipped > 0 { e.world.seed = again(n + skipped); }
        Ok((e, None, vec![], Hand::Rules))
    };
    sweep(p, start, make, wait, tell)
}
pub fn compare(data: Arc<GameData>, stories: &[Option<Scenario>], p: &Plan, lang: &str, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let first = p.seed.unwrap_or(1);
    let start = Date::new(data.start, 1);
    let make = |b: usize, n: u32| {
        let seed = if n == 0 { first } else { again(n) };
        let Some(s) = stories.get(b).and_then(Option::as_ref) else {
            let mut e = crate::new_engine(data.clone(), seed, lang);
            let mut refused = vec![];
            if p.branches[b].placebo { for k in &p.countries { let Some(c) = data.find_country(k).filter(|c| e.world.country(*c).full()) else { continue }; if let Err(x) = crate::programme::enact(&mut e, c, HOLIDAY) { refused.push(format!("{k}: {x}")); } } }
            return Ok((e, None, refused, Hand::Rules));
        };
        let (e, r, story) = shelf::trial(data.clone(), s, seed, lang)?;
        let refused = r.steps.iter().filter_map(|v| v.error.as_ref().map(|x| format!("{}: {x}", s.steps[v.index].act.as_deref().unwrap_or("scenario")))).chain(r.problems.iter().map(|x| format!("scenario: {x}"))).collect();
        Ok((e, Some(story), refused, Hand::Rules))
    };
    sweep(p, start, make, wait, tell)
}
pub fn answered(data: Arc<GameData>, tape: &crate::minds::Tape, p: &Plan, lang: &str, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let script = tape.script()?;
    let silent = ni_llm::Script::default();
    let make = |b: usize, n: u32| {
        let mut e = crate::new_engine(data.clone(), if n == 0 { tape.seed } else { again(n) }, lang);
        let mut refused = vec![];
        if !tape.player.is_empty() {
            let c = data.find_country(&tape.player).ok_or(format!("unknown country {}", tape.player))?;
            e.execute(control(&data, c, &Controller::Player { player: 0 }))?;
            e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "run"})))?;
        }
        if p.branches[b].placebo { for k in &p.countries { let Some(c) = data.find_country(k).filter(|c| e.world.country(*c).full()) else { continue }; if let Err(x) = crate::programme::enact(&mut e, c, HOLIDAY) { refused.push(format!("{k}: {x}")); } } }
        let by: &dyn ni_llm::Answers = if b == ANSWERS { tape.apply(&mut e)?; &script } else { &silent };
        Ok((e, None, refused, Hand::Minds(by, tape)))
    };
    sweep(p, Date::new(data.start, 1), make, wait, tell)
}
pub fn alone(data: Arc<GameData>, seed: u64, p: &Plan, lang: &str, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let (silent, tape) = (ni_llm::Script::default(), crate::minds::Tape::default());
    let make = |b: usize, n: u32| {
        let mut e = crate::new_engine(data.clone(), if n == 0 { seed } else { again(n) }, lang);
        let c = p.countries.first().and_then(|k| data.find_country(k)).ok_or("choose a country")?;
        e.execute(control(&data, c, &Controller::Player { player: 0 }))?;
        e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "run"})))?;
        let refused = if p.branches[b].placebo { crate::programme::enact(&mut e, c, HOLIDAY).err().into_iter().collect() } else { vec![] };
        Ok((e, None, refused, Hand::Minds(&silent, &tape)))
    };
    sweep(p, Date::new(data.start, 1), make, wait, tell)
}
pub fn relived(data: Arc<GameData>, past: &Past, p: &Plan, wait: impl Fn() -> bool, tell: impl Fn(u32, u32, usize)) -> Result<Report, String> {
    let make = |_: usize, n: u32| Ok((Engine::load(data.clone(), crate::systems(), crate::brain(), &past.packed)?, None, vec![], Hand::Past(past, n)));
    sweep(p, past.law.date, make, wait, tell)
}
pub const ANSWERS: usize = 2;
pub fn minds_plan(tape: &crate::minds::Tape) -> Plan {
    let mut countries: Vec<String> = vec![];
    for k in std::iter::once(&tape.player).filter(|k| !k.is_empty()).chain(tape.lines.iter().map(|l| &l.country)) { if !countries.contains(k) && countries.len() < 12 { countries.push(k.clone()); } }
    let branch = |name: &str, placebo: bool| Branch { name: name.into(), placebo, ..Default::default() };
    Plan { name: "minds".into(), runs: 1, countries, branches: vec![branch("the rules alone", false), branch("placebo", true), branch("the recorded answers", false)], start: Some(tape.start), seed: Some(tape.seed), ..Default::default() }
}
pub fn family(data: &GameData, id: &str, wanted: Option<&[String]>, lang: &str) -> Result<(Plan, Vec<Option<Scenario>>), String> {
    let f = shelf::families(data).into_iter().find(|f| f.id == id).ok_or("there is no such family of scenarios")?;
    let all = shelf::library(data);
    let list: Vec<Scenario> = f.scenarios.iter().filter(|k| wanted.is_none_or(|w| w.contains(k))).filter_map(|k| all.iter().find(|s| s.id == *k).cloned()).collect();
    if list.is_empty() { return Err("choose at least one scenario to compare".into()); }
    if list.iter().any(|s| s.start != f.start) { return Err("the compared scenarios must start in the same year".into()); }
    let mut branches = vec![Branch { name: f.plain.get(lang).into(), ..Default::default() }, Branch { name: f.placebo.get(lang).into(), placebo: true, ..Default::default() }];
    branches.extend(list.iter().map(|s| Branch { name: s.name.get(lang).into(), scenario: Some(s.id.clone()), ..Default::default() }));
    let plan = Plan { name: f.name.get(lang).into(), years: f.years, runs: f.runs, countries: f.countries.clone(), branches, start: Some(f.start), seed: Some(f.seed), watch: vec![], awake: vec![], months: None };
    Ok((plan, [None, None].into_iter().chain(list.into_iter().map(Some)).collect()))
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
    let own = s.clone();
    launch(s, plan, move |plan, wait, tell| { let r = execute(data.clone(), &packed, date, plan, wait, tell)?; if tried(&own, &r) { own.put_by("experiments", 1.0); own.take_in(); } Ok(r) })
}
pub fn start_family(s: &Arc<Shared>, p: &Value) -> Result<Value, String> {
    let lang = p["lang"].as_str().unwrap_or("en").to_string();
    let wanted: Option<Vec<String>> = p["scenarios"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
    let (mut plan, stories) = family(&s.data, p["family"].as_str().unwrap_or_default(), wanted.as_deref(), &lang)?;
    if let Some(n) = p["years"].as_u64() { plan.years = n as u32; }
    if let Some(n) = p["runs"].as_u64() { plan.runs = n as u32; }
    if !(1..=50).contains(&plan.years) || !(1..=20).contains(&plan.runs) { return Err("choose 1 to 50 years and 1 to 20 repetitions".into()); }
    let data = s.era(plan.start.unwrap_or(s.data.start))?;
    let own = s.clone();
    launch(s, plan, move |plan, wait, tell| { let r = compare(data.clone(), &stories, plan, &lang, wait, tell)?; tried(&own, &r); Ok(r) })
}
fn tried(s: &Shared, r: &Report) -> bool {
    let done = !r.cancelled && !r.runs.is_empty();
    if done { s.recorded(|x| x.experiments += 1.0); }
    done
}
pub type Wait<'a> = &'a dyn Fn() -> bool;
pub type Tell<'a> = &'a dyn Fn(u32, u32, usize);
pub fn launch(s: &Arc<Shared>, plan: Plan, work: impl Fn(&Plan, Wait, Tell) -> Result<Report, String> + Send + 'static) -> Result<Value, String> {
    { let mut x = s.lab.state.lock().unwrap_or_else(|e| e.into_inner()); if x["running"] == true { return Err("an experiment is already running".into()); } *x = json!({"running": true, "name": plan.name, "done": 0, "total": plan.span() * plan.runs * plan.branches.len() as u32}); }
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
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&plan, &wait, &tell))).unwrap_or_else(|_| Err("simulation error; the experiment was stopped".into()));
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
pub fn load(s: &Shared, name: &str) -> Result<Report, String> { serde_json::from_slice(&fs::read(file(s, name)?.with_extension("json")).map_err(|_| format!("there is no experiment “{name}”"))?).map_err(|e| format!("damaged experiment: {e}")) }
pub fn report(s: &Shared, name: &str) -> Result<Value, String> { Ok(view(name, &file(s, name)?.with_extension("csv").to_string_lossy(), &load(s, name)?)) }
pub fn remove(s: &Shared, name: &str) -> Result<Value, String> { let at = file(s, name)?; for x in ["json", "csv"] { let _ = fs::remove_file(at.with_extension(x)); } Ok(json!({})) }
