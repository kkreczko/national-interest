use super::{format::*, step};
use ni_core::{engine::metrics, prelude::*};
use ni_god::Target;
use ni_politics::laws::regime_id;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::Arc};

const REGIMES: [Regime; 9] = [Regime::Parliamentary, Regime::SemiPresidential, Regime::Presidential, Regime::ConstitutionalMonarchy, Regime::AbsoluteMonarchy, Regime::OneParty, Regime::Theocracy, Regime::Junta, Regime::Autocracy];
pub const FIGURES: [&str; 20] = ["growth", "inflation", "unemployment", "approval", "mood", "stability", "trust", "legitimacy", "unrest", "coup_risk", "gini", "crime", "health", "education", "policy_rate", "bond_yield", "shadow_share", "population", "stock_index", "gdp"];
pub fn regimes() -> Vec<&'static str> { REGIMES.iter().map(|r| regime_id(*r)).chain(["democratic", "other"]).collect() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Live { pub moment: Moment, pub due: Date, pub until: Option<Date>, #[serde(default)] pub heard: BTreeSet<usize>, #[serde(default)] pub hidden: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Later { pub country: CountryId, pub due: Date, pub action: Value }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Running { pub id: String, pub name: Words, pub about: Words, pub limits: Words, pub lead: Option<CountryId>, pub since: Date, pub waiting: Vec<Live>, pub later: Vec<Later>, pub told: Vec<Value> }

#[derive(Clone, Debug, Default, Serialize)]
pub struct Verdict { pub index: usize, pub error: Option<String>, pub warnings: Vec<String> }
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report { pub ok: bool, pub failed: usize, pub problems: Vec<String>, pub steps: Vec<Verdict>, pub moments: Vec<Value>, pub before: Value, pub after: Value, pub states: Vec<Value>, pub headlines: Vec<Value> }

pub fn lead(e: &Engine, s: &Scenario) -> Result<Option<CountryId>, String> {
    let Some(k) = s.country.as_deref().filter(|k| !k.trim().is_empty()) else { return Ok(None) };
    ni_god::target::state(&e.world, &e.data, k).map(Some)
}

pub fn snapshot(e: &Engine) -> Value {
    let w = &e.world;
    let alive = || w.countries.iter().filter(|c| c.alive());
    let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    json!({"states": alive().count(), "population": alive().map(Country::population).sum::<f64>(), "gdp": alive().map(usd).sum::<f64>(), "wars": w.wars.iter().filter(|x| x.until.is_none()).count(), "democracies": alive().filter(|c| c.politics.regime.democratic()).count(), "crowns": alive().filter(|c| matches!(c.politics.regime, Regime::AbsoluteMonarchy | Regime::ConstitutionalMonarchy)).count(),
        "nuclear": alive().filter(|c| c.military.nukes > 0).count(), "warheads": alive().map(|c| c.military.nukes as u64).sum::<u64>(), "occupied": alive().flat_map(|c| &c.regions).filter(|r| r.occupied_by.is_some()).count(), "warming": w.climate.warming})
}
fn portrait(e: &Engine, c: CountryId) -> Value {
    let w = &e.world;
    let co = w.country(c);
    let name = |x: EntityRef| Words { pl: w.name(&e.data, x, "pl"), en: w.name(&e.data, x, "en") };
    let x = co.politics.leader();
    json!({"id": EntityRef::Country(c), "iso3": e.data.countries[c.i()].iso3, "name": name(EntityRef::Country(c)), "regime": regime_id(co.politics.regime), "leader": w.people.get(x.i()).map(|_| name(EntityRef::Person(x))), "population": co.population(), "gdp": co.econ.m.gdp / co.econ.m.fx.max(1e-9), "debt": co.econ.m.debt / co.econ.m.gdp.max(1e-9), "blocs": co.blocs, "approval": co.politics.approval, "wars": w.wars.iter().filter(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))).count()})
}
fn headlines(e: &Engine, from: usize) -> Vec<Value> {
    let w = &e.world;
    let mut v: Vec<&Event> = w.events.iter().skip(from).filter(|x| x.visibility == Visibility::Public && x.key != "god.deed").collect();
    v.sort_by(|a, b| b.importance.total_cmp(&a.importance));
    let mut seen = BTreeSet::new();
    v.iter().map(|x| { let t = |l: &str| w.render(&e.data, l, &format!("event.{}.title", x.key), &x.args); Words { pl: t("pl"), en: t("en") } }).filter(|x| seen.insert(x.en.clone())).take(12).map(|x| json!(x)).collect()
}

fn condition(e: &Engine, c: &Condition) -> Result<(), String> {
    let kinds = [c.figure.is_some(), c.event.is_some(), c.war.is_some(), c.alive.is_some(), c.regime.is_some()].iter().filter(|x| **x).count();
    if kinds != 1 { return Err("a condition watches exactly one thing".into()); }
    if let Some(k) = &c.figure {
        if !metrics(&e.world.countries[0]).iter().any(|m| m.0 == k) { return Err(format!("unknown figure {k}")); }
        if c.above.is_none() == c.below.is_none() || [c.above, c.below].into_iter().flatten().any(|x| !x.is_finite()) { return Err("give either “above” or “below” for the figure".into()); }
        if c.of.is_null() { return Err("say whose figure is watched".into()); }
    }
    if let Some(k) = &c.event { if !e.data.has_text(&format!("event.{k}.title")) { return Err(format!("unknown event {k}")); } }
    if let Some(r) = &c.regime { if r != "democratic" && r != "other" && !REGIMES.iter().any(|x| regime_id(*x) == r) { return Err(format!("unknown regime {r}")); } if c.of.is_null() { return Err("say whose figure is watched".into()); } }
    Target::read(&c.of).map(|_| ())
}
fn due(m: &Moment, start: Date) -> Result<Date, String> {
    match (&m.at, m.after) {
        (Some(_), Some(_)) => Err("give either a date or a number of months, not both".into()),
        (Some(s), None) => { let d = month(s).ok_or("write the date as year and month, for example 2028-03")?; if d <= start { Err("this date is not after the start of the game".into()) } else { Ok(d) } }
        (None, Some(n)) => if (1..=1200).contains(&n) { Ok(start.plus(n)) } else { Err("choose between 1 and 1200 months".into()) },
        (None, None) => if m.when.is_empty() { Err("say when this happens: a date, a number of months or a condition".into()) } else { Ok(start.plus(1)) },
    }
}
fn moment(e: &Engine, m: &Moment) -> Result<Date, String> {
    let d = due(m, e.world.date)?;
    if m.steps.is_empty() { return Err("this moment has no steps".into()); }
    if m.within.is_some_and(|n| !(1..=1200).contains(&n)) { return Err("choose between 1 and 1200 months".into()); }
    m.when.iter().try_for_each(|c| condition(e, c))?;
    Ok(d)
}

pub fn prepare(data: Arc<GameData>, s: &Scenario, seed: u64, lang: &str) -> Result<(Engine, Report, Running), String> {
    if data.start != s.start { return Err(format!("this scenario starts in {}", s.start)); }
    let mut e = crate::new_engine(data, seed, lang);
    let mut r = Report { before: snapshot(&e), ..Default::default() };
    let mut me = lead(&e, s).unwrap_or(None);
    if s.seed.is_none() && s.steps.iter().chain(s.timeline.iter().flat_map(|m| &m.steps)).any(step::personal) { r.problems.push("a step names a person or a firm by number; fix the seed or name the office instead".into()); }
    let from = e.world.events.len();
    let mut run = Running { id: s.id.clone(), name: s.name.clone(), about: s.about.clone(), limits: s.limits.clone(), lead: me, since: e.world.date, ..Default::default() };
    for (index, x) in s.steps.iter().enumerate() {
        let done = step::perform(&mut e, x, me);
        let due = e.world.date.plus(crate::programme::PATIENCE);
        r.steps.push(match done {
            Ok(d) => { run.later.extend(d.later.into_iter().map(|(country, action)| Later { country, due, action })); Verdict { index, error: None, warnings: d.warnings } }
            Err(x) if s.kind == Kind::Programme => Verdict { index, error: None, warnings: vec![x] },
            Err(x) => Verdict { index, error: Some(x), warnings: vec![] },
        });
    }
    if me.is_none() { me = lead(&e, s).unwrap_or_else(|x| { r.problems.push(x); None }); run.lead = me; }
    if let Some(c) = me { if !e.world.country(c).alive() { r.problems.push("this state no longer exists".into()); } else if !e.world.country(c).full() { r.problems.push("this country is not playable".into()); } }
    for (i, m) in s.timeline.iter().enumerate() {
        let when = moment(&e, m);
        let steps: Vec<Verdict> = m.steps.iter().enumerate().map(|(index, x)| match step::check(&e, x, me) { Ok(warnings) => Verdict { index, error: None, warnings }, Err(x) => Verdict { index, error: Some(x), warnings: vec![] } }).collect();
        r.failed += usize::from(when.is_err()) + steps.iter().filter(|x| x.error.is_some()).count();
        r.moments.push(json!({"index": i, "error": when.as_ref().err(), "date": when.as_ref().ok(), "steps": steps}));
        if let Ok(due) = when { run.waiting.push(Live { moment: m.clone(), due, until: m.within.map(|n| due.plus(n)), heard: Default::default(), hidden: false }); }
    }
    r.failed += r.steps.iter().filter(|x| x.error.is_some()).count() + r.problems.len();
    r.ok = r.failed == 0;
    r.after = snapshot(&e);
    r.headlines = headlines(&e, from);
    let mut faces: Vec<CountryId> = me.into_iter().filter(|c| e.world.country(*c).alive()).collect();
    let mut touched: Vec<CountryId> = e.world.god.list.iter().filter(|d| d.states.len() <= 12).flat_map(|d| d.states.iter().copied()).filter(|c| e.world.country(*c).alive()).collect();
    touched.sort_by(|a, b| { let k = |c: &CountryId| { let m = &e.world.country(*c).econ.m; m.gdp / m.fx.max(1e-9) }; k(b).total_cmp(&k(a)).then(a.cmp(b)) });
    for c in touched { if !faces.contains(&c) { faces.push(c); } }
    r.states = faces.into_iter().take(12).map(|c| portrait(&e, c)).collect();
    if r.ok { if let Err(x) = e.check() { r.ok = false; r.failed += 1; r.problems.push(format!("the world does not add up after these steps: {x}")); } }
    Ok((e, r, run))
}
pub fn first_trouble(r: &Report) -> Option<String> {
    if let Some(x) = r.problems.first() { return Some(x.clone()); }
    if let Some(v) = r.steps.iter().find(|x| x.error.is_some()) { return Some(format!("step {}: {}", v.index + 1, v.error.as_deref().unwrap_or_default())); }
    r.moments.iter().find_map(|m| { let n = m["index"].as_u64().unwrap_or(0) + 1; m["error"].as_str().map(str::to_string).or_else(|| m["steps"].as_array().into_iter().flatten().find_map(|x| x["error"].as_str().map(str::to_string))).map(|x| format!("moment {n}: {x}")) })
}

fn holds(e: &Engine, c: &Condition, heard: bool) -> bool {
    let w = &e.world;
    let states = || Target::read(&c.of).and_then(|t| t.aim(w, &e.data)).map(|a| a.states).unwrap_or_default();
    let find = |k: &str| ni_god::target::state(w, &e.data, k).ok();
    let on = c.on.unwrap_or(true);
    if let Some(k) = &c.figure { return states().iter().any(|s| metrics(w.country(*s)).iter().find(|m| m.0 == k).is_some_and(|m| c.above.is_none_or(|x| m.1 > x) && c.below.is_none_or(|x| m.1 < x))); }
    if c.event.is_some() { return heard == on; }
    if let Some([a, b]) = &c.war { return (match (find(a), find(b)) { (Some(a), Some(b)) => w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a))), _ => false }) == on; }
    if let Some(k) = &c.alive { return find(k).is_some() == on; }
    if let Some(r) = &c.regime { return states().iter().any(|s| { let now = w.country(*s).politics.regime; match r.as_str() { "democratic" => now.democratic(), "other" => !now.democratic(), k => regime_id(now) == k } }) == on; }
    false
}
fn listen(e: &Engine, l: &mut Live) {
    let now = e.world.date;
    for (i, c) in l.moment.when.iter().enumerate() {
        let Some(k) = &c.event else { continue };
        if l.heard.contains(&i) { continue; }
        let of = (!c.of.is_null()).then(|| Target::read(&c.of).and_then(|t| t.aim(&e.world, &e.data)).map(|a| a.states).unwrap_or_default());
        let from = e.world.events.partition_point(|x| x.date < now.plus(-1));
        if e.world.events[from..].iter().any(|x| x.key == *k && of.as_ref().is_none_or(|v| x.countries.iter().any(|c| v.contains(c)))) { l.heard.insert(i); }
    }
}
pub fn tick(e: &mut Engine, run: &mut Running) -> Vec<Value> {
    let now = e.world.date;
    let mut told = vec![];
    let ripe: Vec<Later> = { let (a, b) = std::mem::take(&mut run.later).into_iter().partition(|x| x.due <= now); run.later = b; a };
    for x in ripe { for t in crate::programme::follow(e, x.country, std::slice::from_ref(&x.action)) { told.push(json!({"date": now, "text": t})); } }
    for l in &mut run.waiting { listen(e, l); }
    let mut i = 0;
    while i < run.waiting.len() {
        let l = &run.waiting[i];
        if l.due > now { i += 1; continue; }
        let met = l.moment.when.iter().enumerate().all(|(k, c)| holds(e, c, l.heard.contains(&k)));
        if !met { if l.until.is_some_and(|u| u <= now) { run.waiting.remove(i); } else { i += 1; } continue; }
        let l = run.waiting.remove(i);
        let steps: Vec<Value> = l.moment.steps.iter().map(|s| match step::perform(e, s, run.lead.filter(|c| e.world.country(*c).alive())) {
            Ok(d) => { run.later.extend(d.later.into_iter().map(|(country, action)| Later { country, due: now.plus(crate::programme::PATIENCE), action })); json!({"step": s, "warnings": d.warnings}) }
            Err(x) => json!({"step": s, "error": x}),
        }).collect();
        told.push(json!({"date": now, "note": l.moment.note, "steps": steps}));
    }
    run.told.extend(told.iter().cloned());
    told
}
