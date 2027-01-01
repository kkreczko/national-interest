use crate::{cards::Desk, game::{Game, Shared}, lab};
use ni_core::prelude::*;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Deserialize)]
pub struct Rules { pub years: Vec<u32>, pub weighed: Vec<String>, pub watched: BTreeMap<String, String> }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| d.extra("guide/trial.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/guide/trial.json does not hold what is watched when an order is tried")) } }

const PLAIN: &str = "office.branch.plain";
const PLACEBO: &str = "office.branch.placebo";
const TRIED: usize = 2;

fn mine(g: &Game, v: Viewer) -> Result<CountryId, String> { v.country.filter(|c| v.sees(*c) && g.engine.world.country(*c).alive()).ok_or("choose a country".into()) }
fn read(v: &Value) -> Result<Vec<LawOp>, String> { serde_json::from_value(v.clone()).map_err(|e| format!("unclear content of the bill: {e}")) }
fn changes(g: &Game, c: CountryId, p: &Value) -> Result<Option<Vec<LawOp>>, String> {
    let (w, d) = (&g.engine.world, &g.engine.data);
    let (action, given) = (p["action"].as_str().unwrap_or_default(), &p["params"]);
    let ops: Vec<LawOp> = if p["ops"].is_array() { read(&p["ops"])? } else {
        match action {
            "politics.bill" | "politics.decree" | "politics.amend" => read(&given["ops"])?,
            "politics.repeal" => w.country(c).politics.laws.iter().find(|l| given["law"].as_u64() == Some(u64::from(l.cause.0)) && !l.repealed).ok_or("there is no such law in force")?.previous.clone(),
            "politics.hear" => match ni_politics::tabled(w, d, c, given["petition"].as_u64().unwrap_or_default() as u32, given["reply"].as_str().unwrap_or_default()) { ops if ops.is_empty() => return Ok(None), ops => ops },
            _ => return Ok(None),
        }
    };
    ni_core::laws::validate(w, d, c, &ops).map(Some)
}
fn order(g: &Game, c: CountryId, p: &Value) -> Result<(String, lab::Step), String> {
    let d = &g.engine.data;
    let iso = d.countries[c.i()].iso3.clone();
    let (name, action, params) = match changes(g, c, p)? {
        Some(ops) => (d.text(&g.meta.lang, "guide.trial.law").to_string(), "politics.decree".to_string(), json!({"title": "-", "ops": ops})),
        None => { let action = p["action"].as_str().ok_or("no action given")?; (d.text(&g.meta.lang, &format!("action.{action}")).to_string(), action.to_string(), p["params"].clone()) }
    };
    if action.starts_with("god.") || action.starts_with("editor.") { return Err("only an order of a government can be tried".into()); }
    g.engine.preview(&Command::new(c, Source::Editor, &action, params.clone()))?;
    Ok((name, lab::Step { action, params, after: 0, country: Some(iso) }))
}

pub fn offer(s: &Shared, g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let c = mine(g, v)?;
    let (w, d, lang) = (&g.engine.world, &g.engine.data, p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(&g.meta.lang));
    let rule = Rules::of(d);
    let ops = changes(g, c, p)?;
    let action = p["action"].as_str().unwrap_or_default();
    let touches = ops.is_some() || rule.weighed.iter().any(|a| a == action) || g.engine.preview(&Command::new(c, Source::Player, action, p["params"].clone())).is_ok_and(|x| x.cost.money != 0.0);
    let brings = ops.map(|ops| { let co = w.country(c); ni_politics::yields::expected(co, d, &ops).view(co.econ.m.gdp, &ni_politics::describe_ops(w, d, lang, &ops)) });
    let month = s.plans.month();
    let runs = (lab::ENOUGH * 3) as f64;
    Ok(json!({"touches": touches, "yield": brings, "worlds": lab::ENOUGH, "choices": rule.years.iter().map(|y| json!({"years": y, "seconds": (month > 0.0).then(|| (month * runs * f64::from(*y) * 12.0).round())})).collect::<Vec<_>>()}))
}

pub fn start(s: &Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, p: &Value) -> Result<Value, String> {
    let (packed, date, era, plan) = s.with_idle(|g| {
        let c = mine(g, v(g)?)?;
        let d = &g.engine.data;
        let rule = Rules::of(d);
        let years = p["years"].as_u64().map_or(rule.years[0], |y| y as u32);
        if !rule.years.contains(&years) { return Err("choose one of the offered lengths of the trial".into()); }
        let (name, step) = order(g, c, p)?;
        let iso = d.countries[c.i()].iso3.clone();
        let branch = |name: &str, placebo: bool, steps: Vec<lab::Step>| lab::Branch { name: d.text(&g.meta.lang, name).into(), placebo, steps, ..Default::default() };
        let holiday = lab::Step { action: lab::LAW.into(), params: json!({"text": lab::HOLIDAY}), after: 0, country: Some(iso.clone()) };
        let now = g.engine.world.date;
        let plan = lab::Plan { name: format!("{name} {:04}-{:02}", now.year(), now.month()), years, runs: lab::ENOUGH as u32, countries: vec![iso], watch: rule.watched.keys().filter(|k| k.starts_with("core.")).cloned().collect(),
            branches: vec![branch(PLAIN, false, vec![]), branch(PLACEBO, true, vec![holiday]), branch("guide.trial.tried", false, vec![step])], ..Default::default() };
        Ok((Engine::pack(&g.engine.raw()?)?, now, g.meta.start, plan))
    })?;
    let data = s.era(era)?;
    lab::launch(s, plan, move |plan, wait, tell| lab::elsewhere(data.clone(), &packed, date, plan, wait, tell))
}

pub fn tell(s: &Shared, g: &Game, v: Viewer, name: &str) -> Result<Value, String> {
    let c = mine(g, v)?;
    let r = lab::load(s, name)?;
    let iso = g.engine.data.countries[c.i()].iso3.as_str();
    if r.plan.branches.len() != TRIED + 1 || !r.plan.countries.iter().any(|k| k == iso) { return Err(format!("there is no experiment “{name}”")); }
    let whole = lab::summary(&r);
    let table = &whole["table"][iso];
    let desk = Desk { g, v, lang: &g.meta.lang, months: 12 };
    let mut rows: Vec<(f64, Value)> = Rules::of(&g.engine.data).watched.iter().filter_map(|(metric, topic)| {
        let x = &table[metric][TRIED]["effect"];
        let end = &x["end"];
        let (value, noise) = (end["value"].as_f64()?, end["noise"].as_f64()?);
        let real = end["real"] == true;
        let good = g.engine.data.concepts.find(topic).map_or(0, |k| k.1.good);
        Some((if real { value.abs() / noise.max(1e-9) } else { -1.0 }, json!({"topic": topic, "name": desk.title(topic)?, "value": value, "noise": noise, "points": x["points"], "good": good, "real": real})))
    }).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let refused: Vec<&String> = r.runs.iter().filter(|x| x.branch == TRIED).flat_map(|x| &x.refused).collect();
    Ok(json!({"name": name, "months": r.months, "worlds": r.plan.runs, "cancelled": r.cancelled, "refused": refused.first(), "rows": rows.into_iter().map(|x| x.1).collect::<Vec<_>>()}))
}
