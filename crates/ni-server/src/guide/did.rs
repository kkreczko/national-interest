use super::past::{Origin, Past, WITH, WITHOUT};
use crate::{cards::Desk, game::{Game, Shared}, lab, office, probe};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

#[derive(Clone, Deserialize)]
pub struct Rules { pub copies: u32, pub sure: f64, pub spans: Vec<u32>, pub figures: Vec<String>, pub groups: usize, pub felt: Vec<String>, pub kinds: BTreeMap<String, Vec<String>>, pub least: f64 }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| d.extra("guide/did.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/guide/did.json does not hold how the work of a law is measured")) } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Row { pub topic: String, pub own: bool, pub flow: bool, pub points: bool, pub value: f64, pub wide: f64, pub now: f64, pub real: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Did { pub months: u32, pub until: Date, pub copies: u32, pub same: bool, pub orders: u32, pub lost: u32, pub seconds: f64, pub rows: Vec<Row> }

const SHARES: [&str; 6] = ["percent", "percent0", "rate", "signed", "index100", "score"];

fn inside(t: f64, dof: u32) -> f64 {
    let (a, n) = ((t / f64::from(dof).sqrt()).atan(), dof);
    let (s, c) = a.sin_cos();
    let (mut term, mut sum) = (if n % 2 == 1 { c } else { 1.0 }, 0.0);
    let mut k = if n % 2 == 1 { 3 } else { 2 };
    while k <= n { sum += term; term *= c * c * f64::from(k - 1) / f64::from(k); k += 2; }
    if n % 2 == 1 { (a + s * sum) * std::f64::consts::FRAC_2_PI } else { s * sum }
}
pub fn student(sure: f64, dof: u32) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    while inside(high, dof) < sure { high *= 2.0; }
    for _ in 0..80 { let t = (low + high) / 2.0; if inside(t, dof) < sure { low = t; } else { high = t; } }
    high
}

fn mine(g: &Game, v: Viewer) -> Result<CountryId, String> { v.country.filter(|c| v.sees(*c) && g.engine.world.country(*c).human()).ok_or("choose a country".into()) }
fn law(g: &Game, c: CountryId, id: &Value) -> Result<Law, String> { g.engine.world.country(c).politics.laws.iter().find(|l| id.as_u64() == Some(u64::from(l.cause.0)) && !l.repealed).cloned().ok_or("there is no such law in force".into()) }

pub fn named(w: &World, ctx: &Ctx, c: CountryId, l: &Law) -> Vec<String> {
    let (d, rule) = (ctx.data, Rules::of(ctx.data));
    let mut out = office::meant(d, &l.ops);
    for o in &l.ops { if let Some(k) = json!(o)["op"].as_str().and_then(|k| rule.kinds.get(k)) { out.extend(k.iter().cloned()); } }
    let mut touched: Vec<u8> = vec![];
    for x in ctx.exposure(w, c, &l.previous).into_iter().chain(ctx.exposure(w, c, &l.ops)) { if let EntityRef::Group(k, g) = x.target && k == c && x.magnitude != 0.0 && !touched.contains(&g) && touched.len() < rule.groups { touched.push(g); } }
    for g in touched { out.extend(rule.felt.iter().map(|f| format!("{f}/{}", GroupKind::ALL[g as usize].id()))); }
    let mut seen = BTreeSet::new();
    out.retain(|k| d.concepts.find(k).is_some() && seen.insert(k.clone()));
    out
}
fn key(topic: &str) -> String {
    match topic { "balance_gdp" => probe::BALANCE.into(), "trade.balance" => probe::TRADE.into(), k => k.strip_prefix("budget.").map_or_else(|| format!("card.{k}"), |i| format!("line.{i}")) }
}
fn looked(c: &Country, rule: &Rules, own: &[String]) -> Vec<String> {
    let lines = c.econ.x.budget.revenue.iter().chain(&c.econ.x.budget.spending).map(|i| format!("budget.{}", i.key));
    let mut seen = BTreeSet::new();
    own.iter().cloned().chain(rule.figures.iter().cloned()).chain(lines).filter(|k| seen.insert(k.clone())).collect()
}

pub fn rows(d: &GameData, iso: &str, r: &lab::Report, topics: &[String], own: &[String]) -> Vec<Row> {
    let rule = Rules::of(d);
    let seeds: Vec<u64> = r.runs.iter().filter(|x| x.branch == WITH).map(|x| x.seed).collect();
    let line = |b: usize, seed: u64, k: &str| r.runs.iter().find(|x| x.branch == b && x.seed == seed)?.series.get(iso)?.get(k).filter(|v| v.len() > 1);
    let found: Vec<(Row, Vec<f64>)> = topics.iter().filter_map(|t| {
        let k = key(t);
        let unit = d.concepts.find(t)?.1.unit.as_str();
        let flow = k.starts_with("line.") || k == probe::BALANCE;
        let points = flow || k == probe::TRADE || SHARES.contains(&unit);
        let take = |v: &[f64]| if flow { v[1..].iter().sum::<f64>() / (v.len() - 1) as f64 } else { v[v.len() - 1] };
        let gaps: Vec<f64> = seeds.iter().filter_map(|s| {
            let (was, now) = (take(line(WITHOUT, *s, &k)?), take(line(WITH, *s, &k)?));
            if points { Some(now - was) } else { (was * now > 0.0).then(|| now / was - 1.0) }
        }).collect();
        if gaps.len() < 2 || gaps.len() < seeds.len() { return None; }
        let now = take(line(WITH, seeds[0], &k)?);
        if now == 0.0 && gaps.iter().all(|x| *x == 0.0) { return None; }
        Some((Row { topic: t.clone(), own: own.contains(t), flow, points, now, ..Default::default() }, gaps))
    }).collect();
    let others = found.iter().filter(|x| !x.0.own).count().max(1) as f64;
    let mut out: Vec<Row> = found.into_iter().map(|(mut x, gaps)| {
        let n = gaps.len() as f64;
        let mean = gaps.iter().sum::<f64>() / n;
        let error = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
        let sure = if x.own { rule.sure } else { 1.0 - (1.0 - rule.sure) / others };
        x.value = mean;
        x.wide = error * student(sure, gaps.len() as u32 - 1);
        x.real = mean.abs() > x.wide && mean.abs() >= rule.least;
        x
    }).collect();
    let order = |x: &Row| (!x.own, !x.real, -(x.value.abs() / x.wide.max(1e-12)).min(1e12));
    out.sort_by(|a, b| { let (a, b) = (order(a), order(b)); a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)) });
    out
}

pub struct Job { pub plan: lab::Plan, pub origin: Origin, pub topics: Vec<String>, pub own: Vec<String>, pub era: i32, pub iso: String, pub reach: u32 }
pub fn job(s: &Shared, g: &Game, c: CountryId, id: &Value, months: Option<u32>, copies: Option<u32>) -> Result<Job, String> {
    let (e, rule) = (&g.engine, Rules::of(&g.engine.data));
    let (w, d) = (&e.world, &e.data);
    let law = law(g, c, id)?;
    let age = (w.date.0 - law.date.0).max(0) as u32;
    if age < 1 { return Err("the work of a law can be measured once it has been in force for a month".into()); }
    let months = months.unwrap_or(age);
    if months != age && !(rule.spans.contains(&months) && months < age) { return Err("choose one of the offered lengths of the measurement".into()); }
    let co = w.country(c);
    let iso = d.countries[c.i()].iso3.clone();
    let own = named(w, &e.ctx(), c, &law);
    let topics = looked(co, rule, &own);
    let mut watch: Vec<String> = topics.iter().map(|t| key(t)).collect();
    watch.extend(law.ops.iter().filter_map(|o| match o { LawOp::SetPolicy { policy, .. } => Some(format!("policy.{policy}")), _ => None }));
    let branch = |k: &str| lab::Branch { name: d.text(&g.meta.lang, k).into(), ..Default::default() };
    let name: String = law.title.chars().filter(|x| x.is_alphanumeric() || *x == ' ').take(34).collect();
    let plan = lab::Plan { name: format!("{} {} {:04}-{:02}", d.text(&g.meta.lang, "guide.did.file"), name.trim(), w.date.year(), w.date.month()), years: months.div_ceil(12), months: Some(months), runs: copies.unwrap_or(rule.copies), countries: vec![iso.clone()], watch, branches: vec![branch("guide.did.without"), branch("guide.did.with")], ..Default::default() };
    let saves = s.kept_before(g, law.date);
    let whole = g.meta.scenario.is_none();
    let from = saves.first().map(|x| x.0).or(whole.then_some(w.settings.start)).ok_or("the world from before this law cannot be rebuilt: no automatic save is as old, and a scenario set up its beginning")?;
    let origin = Origin { saves: saves.into_iter().map(|x| x.1).collect(), whole, seed: w.seed, lang: w.settings.lang.clone(), log: e.log.clone(), country: c, laws: co.politics.laws.iter().map(|l| (l.cause.0, (l.title.clone(), l.date))).collect(), history: co.history.clone(), law: law.clone() };
    Ok(Job { plan, topics, own, era: g.meta.start, iso, reach: (law.date.0 - from.0).max(0) as u32, origin })
}
pub fn measure(data: Arc<GameData>, j: Job, wait: lab::Wait, tell: lab::Tell) -> Result<(lab::Report, Option<Did>), String> {
    let began = std::time::Instant::now();
    let whole = j.reach + j.plan.span() * j.plan.runs * j.plan.branches.len() as u32;
    let nothing = |plan: &lab::Plan, start: Date| lab::Report { plan: plan.clone(), start: start.0, months: plan.span(), runs: vec![], cancelled: true };
    let start = j.origin.law.date;
    let Some(past) = Past::rebuild(&data, j.origin, wait, &|n| tell(n.min(j.reach), whole, WITHOUT))? else { return Ok((nothing(&j.plan, start), None)) };
    let r = lab::relived(data.clone(), &past, &j.plan, wait, |done, _, b| tell(j.reach + done, whole, b))?;
    if r.cancelled { return Ok((nothing(&j.plan, start), None)); }
    let told = *past.told.lock().unwrap_or_else(|e| e.into_inner());
    let did = Did { months: j.plan.span(), until: start.plus(j.plan.span() as i32), copies: j.plan.runs, same: told.same == Some(true), orders: told.orders, lost: told.lost, seconds: began.elapsed().as_secs_f64(), rows: rows(&data, &j.iso, &r, &j.topics, &j.own) };
    Ok((r, Some(did)))
}
pub fn start(s: &Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, p: &Value) -> Result<Value, String> {
    let (c, born, j) = s.with_idle(|g| { let c = mine(g, v(g)?)?; Ok((c, g.meta.born, job(s, g, c, &p["law"], p["months"].as_u64().map(|m| m as u32), None)?)) })?;
    let data = s.era(j.era)?;
    let (own, id, job) = (s.clone(), j.origin.law.cause.0, std::sync::Mutex::new(Some(j)));
    let plan = job.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|j| j.plan.clone()).unwrap_or_default();
    lab::launch(s, plan, move |_, wait, tell| {
        let j = job.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or("the measurement has already been made")?;
        let (r, did) = measure(data.clone(), j, wait, tell)?;
        let here = own.with(|g| Ok(g.meta.born == born)).unwrap_or(false);
        let mut o = own.office.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = did.filter(|_| here && o.country == Some(c)) { o.did.insert(id, x); }
        Ok(r)
    })
}

fn shown(desk: &Desk, c: CountryId, r: &Row) -> Option<Value> {
    let (w, d) = (&desk.g.engine.world, &desk.g.engine.data);
    let (gdp, spends) = (w.country(c).econ.m.gdp, r.topic.strip_prefix("budget.").is_some_and(|k| w.country(c).econ.x.budget.spending.iter().any(|i| i.key == k)));
    let concept = d.concepts.find(&r.topic)?.1;
    let unit = concept.unit.clone();
    let (now, without, unit) = if r.flow { (r.now * gdp, (r.now - r.value) * gdp, "money".to_string()) } else if r.points { (r.now, r.now - r.value, if unit == "usd" { "percent".into() } else { unit }) } else { (r.now, r.now / (1.0 + r.value), unit) };
    Some(json!({"topic": r.topic, "name": desk.title(&r.topic)?, "unit": unit, "good": if spends { 0 } else { concept.good }, "own": r.own, "flow": r.flow, "points": r.points, "value": r.value, "low": r.value - r.wide, "high": r.value + r.wide, "now": now, "without": without, "real": r.real, "money": r.flow.then_some([r.value * gdp, (r.value - r.wide) * gdp, (r.value + r.wide) * gdp])}))
}
pub(crate) fn first(desk: &Desk, o: &office::Office, c: CountryId, law: CauseId, n: usize) -> Vec<Value> {
    o.did.get(&law.0).filter(|_| o.country == Some(c)).map(|x| x.rows.iter().filter(|r| r.real).filter_map(|r| shown(desk, c, r)).take(n).collect()).unwrap_or_default()
}
pub fn read(s: &Shared, g: &Game, v: Viewer, p: &Value, lang: &str) -> Result<Value, String> {
    let c = mine(g, v)?;
    let (w, d) = (&g.engine.world, &g.engine.data);
    let l = law(g, c, &p["law"])?;
    let rule = Rules::of(d);
    let age = (w.date.0 - l.date.0).max(0) as u32;
    let desk = Desk { g, v, lang, months: 12 };
    let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
    let did = o.did.get(&l.cause.0).filter(|_| o.country == Some(c)).map(|x| {
        let rows: Vec<Value> = x.rows.iter().filter_map(|r| shown(&desk, c, r)).collect();
        json!({"months": x.months, "until": x.until, "copies": x.copies, "same": x.same, "orders": x.orders, "lost": x.lost, "seconds": x.seconds, "sure": rule.sure, "rows": rows})
    });
    let month = s.plans.month();
    let job = job(s, g, c, &p["law"], None, None);
    let spans: Vec<u32> = rule.spans.iter().copied().filter(|n| *n < age).chain((age > 0).then_some(age)).collect();
    let choices: Vec<Value> = job.as_ref().map(|j| spans.iter().map(|n| json!({"months": n, "whole": *n == age, "seconds": (month > 0.0).then(|| (month * f64::from(j.reach + n * rule.copies * 2)).round())})).collect()).unwrap_or_default();
    Ok(json!({"law": l.cause, "title": l.title, "date": l.date, "age": age, "copies": rule.copies, "sure": rule.sure, "cannot": job.err(), "choices": choices, "did": did, "money": desk.money(c)}))
}
