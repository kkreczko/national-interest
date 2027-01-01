use crate::{game::{Game, Shared}, guide::{did::Did, tasks::Step, turn::{Mark, Order}}, lab};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

pub const KIND: &str = "office";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Office { pub country: Option<CountryId>, pub since: Date, pub months: usize, pub wage: f32, pub lines: BTreeMap<String, Vec<f32>>, pub regions: BTreeMap<u16, BTreeMap<String, Vec<f32>>>, pub turns: Vec<Mark>, pub orders: Vec<Order>, pub given: BTreeMap<String, u32>, pub tasks: BTreeMap<String, Step>, pub did: BTreeMap<u32, Did> }

pub fn topics(d: &GameData) -> Vec<&str> {
    d.concepts.iter().filter(|(k, c)| c.kind == "metric" && c.history.is_empty() && !k.contains('*')).map(|(k, _)| k.as_str()).collect()
}
pub fn figure(e: &Engine, c: CountryId, topic: &str) -> Option<f64> {
    let (w, ctx) = (&e.world, e.ctx());
    let (concept, _, item) = e.data.concepts.find(topic)?;
    let ask = CardAsk { viewer: Viewer { country: Some(c), omniscient: false }, concept, item: &item, subject: EntityRef::Country(c), country: c, sees: true, lang: "en" };
    ctx.systems.iter().find_map(|s| s.card(w, &ctx, &ask)).and_then(|x| x.value).filter(|v| v.is_finite())
}
pub const PLACES: [&str; 9] = ["unemployment", "output", "people", "approval", "mood", "unrest", "damage", "transport", "housing"];
fn place(c: &Country, r: &Region, k: &str) -> f64 {
    let size: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
    let felt = |f: fn(&Group) -> f64| r.groups.iter().map(|g| f(g) * g.size).sum::<f64>() / size;
    let (gdp, people) = c.regions.iter().fold((0.0, 0.0), |a, x| (a.0 + x.econ.gdp_y, a.1 + x.pop.total()));
    match k {
        "unemployment" => r.econ.unemployment, "people" => r.pop.total(), "unrest" => r.unrest, "damage" => r.damage, "transport" => r.econ.transport, "housing" => r.econ.housing,
        "approval" => felt(|g| g.approval), "mood" => felt(|g| g.mood),
        "output" => r.econ.gdp_y / r.pop.total().max(1e-9) / (gdp / people.max(1e-9)).max(1e-9),
        _ => f64::NAN,
    }
}
fn in_money(unit: &str) -> bool { matches!(unit, "money" | "price" | "wage" | "rate_usd") }

impl Office {
    pub fn read(at: &Path) -> Self { std::fs::read(at).ok().and_then(|b| zstd::decode_all(&b[..]).ok()).and_then(|b| rmp_serde::from_slice(&b).ok()).unwrap_or_default() }
    pub fn packed(&self) -> Result<Vec<u8>, String> { rmp_serde::to_vec_named(self).map_err(|e| e.to_string()).and_then(|raw| Engine::pack(&raw)) }

    pub fn take(&mut self, e: &Engine, me: Option<CountryId>) {
        let w = &e.world;
        if me != self.country || w.date < self.since { *self = Office { country: me, since: w.date, ..Default::default() }; }
        let Some(c) = me else { return };
        let at = (w.date.0 - self.since.0) as usize;
        if at < self.months { return; }
        self.revalue(&e.data, w.country(c));
        for k in topics(&e.data) {
            let Some(v) = figure(e, c, k) else { continue };
            let line = self.lines.entry(k.into()).or_default();
            line.resize(at, f32::NAN);
            line.push(v as f32);
        }
        let own = w.country(c);
        for r in &own.regions {
            let kept = self.regions.entry(r.id.0).or_default();
            for k in PLACES {
                let line = kept.entry(k.into()).or_default();
                line.resize(at, f32::NAN);
                line.push(place(own, r, k) as f32);
            }
        }
        self.months = at + 1;
    }
    fn revalue(&mut self, d: &GameData, c: &Country) {
        let wage = c.history.get("wage").and_then(|v| v.first()).copied().unwrap_or(0.0);
        if self.wage > 0.0 && wage > 0.0 && wage != self.wage {
            let k = wage / self.wage;
            for (id, line) in &mut self.lines { if d.concepts.find(id).is_some_and(|x| in_money(&x.1.unit)) { line.iter_mut().for_each(|v| *v *= k); } }
        }
        self.wage = wage;
    }
}

pub(crate) struct Line { pub from: Date, pub values: Vec<Option<f64>> }
fn sharp(x: f32) -> Option<f64> { format!("{x:.5e}").parse::<f64>().ok().filter(|x| x.is_finite()) }
pub(crate) fn line(g: &Game, o: &Office, c: CountryId, topic: &str) -> Option<Line> {
    let w = &g.engine.world;
    let kept = &g.engine.data.concepts.find(topic)?.1.history;
    if !kept.is_empty() { return Some(Line { from: w.settings.start, values: w.country(c).history.get(kept)?.iter().map(|x| sharp(*x)).collect() }); }
    let mut values: Vec<Option<f64>> = o.lines.get(topic)?.iter().map(|x| sharp(*x)).collect();
    values.resize(o.months, None);
    Some(Line { from: o.since, values })
}

fn figures(g: &Game, o: &Office, c: CountryId) -> Value {
    let d = &g.engine.data;
    let list: Vec<Value> = d.concepts.iter().filter(|(k, x)| x.kind == "metric" && !k.contains('*')).filter_map(|(k, x)| {
        let l = line(g, o, c, k)?;
        let known = l.values.iter().flatten().count();
        let moves = l.values.iter().flatten().any(|v| Some(*v) != l.values.iter().flatten().next().copied());
        Some(json!({"id": k, "name": crate::cards::title(g, k)?, "unit": x.unit, "good": x.good, "panel": x.panel, "from": l.from, "known": known, "moves": moves}))
    }).collect();
    json!(list)
}
pub(crate) fn meant(d: &GameData, ops: &[LawOp]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for id in ops.iter().filter_map(|x| match x { LawOp::SetPolicy { policy, .. } => Some(format!("policy:{policy}")), _ => None }) {
        for k in d.concepts.iter().filter(|(k, c)| c.kind == "metric" && !k.contains('*') && c.levers.contains(&id)).map(|x| x.0) { if !out.contains(k) { out.push(k.clone()); } }
    }
    out
}
fn laws(g: &Game, o: &Office, c: CountryId) -> Value {
    let d = &g.engine.data;
    json!(g.engine.world.country(c).politics.laws.iter().rev().map(|l| json!({"id": l.cause, "title": l.title, "date": l.date, "decree": l.decree, "repealed": l.repealed,
        "figures": meant(d, &l.ops).into_iter().filter(|k| line(g, o, c, k).is_some()).collect::<Vec<_>>()})).collect::<Vec<_>>())
}

pub fn handle(s: &Shared, v: impl Fn(&Game) -> Result<Viewer, String>, method: &str, p: &Value) -> Result<Value, String> {
    s.with(|g| {
        let c = v(g)?.country.ok_or("choose a country")?;
        let o = s.office.lock().unwrap_or_else(|e| e.into_inner());
        if o.country.is_some_and(|x| x != c) { return Err("the office keeps the figures of its own state only".into()); }
        match method {
            "office.figures" => Ok(figures(g, &o, c)),
            "office.laws" => Ok(laws(g, &o, c)),
            "office.series" => {
                let mut out = serde_json::Map::new();
                for k in p["topics"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    let l = line(g, &o, c, k).ok_or(format!("the office keeps no figure “{k}”"))?;
                    out.insert(k.into(), json!({"start": l.from, "values": l.values}));
                }
                let x = g.engine.world.country(c);
                Ok(json!({"series": out, "money": {"code": x.currency.code, "per_unit": x.currency.per_usd, "fx": x.econ.m.fx}}))
            }
            "office.regions" => {
                let k = p["figure"].as_str().unwrap_or(PLACES[0]);
                if !PLACES.contains(&k) { return Err(format!("the office keeps no figure “{k}”")); }
                let list: Vec<Value> = g.engine.world.country(c).regions.iter().filter_map(|r| {
                    let mut v: Vec<Option<f64>> = o.regions.get(&r.id.0)?.get(k)?.iter().map(|x| sharp(*x)).collect();
                    v.resize(o.months, None);
                    Some(json!({"region": r.id, "name": g.engine.world.name(&g.engine.data, EntityRef::Region(r.id), &g.meta.lang), "values": v}))
                }).collect();
                Ok(json!({"figure": k, "figures": PLACES, "from": o.since, "list": list}))
            }
            "office.trial" => {
                let (from, to) = (tied(p, "from")?, tied(p, "to")?);
                let plan = lab::Plan::default();
                Ok(json!({"levers": levers(g, c, from, to), "years": plan.years, "worlds": lab::ENOUGH, "state": g.engine.data.countries[c.i()].iso3, "watched": {"from": from.watched, "to": to.watched}}))
            }
            _ => Err(format!("unknown method {method}")),
        }
    })
}

struct Tied { id: &'static str, concept: &'static str, watched: &'static str }
const TIED: [Tied; 12] = [
    Tied { id: "gdp_real", concept: "gdp_real", watched: "gdp_real" }, Tied { id: "gdp_head", concept: "gdp_pc", watched: "gdp_real" }, Tied { id: "growth", concept: "growth", watched: "growth" },
    Tied { id: "inflation", concept: "inflation", watched: "inflation" }, Tied { id: "unemployment", concept: "unemployment", watched: "unemployment" }, Tied { id: "debt", concept: "debt_gdp", watched: "core.debt_to_gdp" },
    Tied { id: "bond_yield", concept: "bond_yield", watched: "bond_yield" }, Tied { id: "gini", concept: "gini", watched: "gini" }, Tied { id: "health", concept: "health", watched: "health" },
    Tied { id: "education", concept: "education", watched: "education" }, Tied { id: "crime", concept: "crime", watched: "crime" }, Tied { id: "trust", concept: "trust", watched: "trust" },
];
const MOVED: f64 = 0.1;

fn tied(p: &Value, side: &str) -> Result<&'static Tied, String> { let k = p[side].as_str().unwrap_or_default(); TIED.iter().find(|t| t.id == k).ok_or(format!("unknown figure {k}")) }
fn pulls(d: &GameData, t: &Tied, policy: &str) -> bool { d.concepts.find(t.concept).is_some_and(|c| c.1.levers.contains(&format!("policy:{policy}"))) }
fn levers(g: &Game, c: CountryId, from: &Tied, to: &Tied) -> Vec<Value> {
    let (d, co) = (&g.engine.data, g.engine.world.country(c));
    let mut out: Vec<Value> = d.policies.iter().filter(|p| pulls(d, from, &p.id)).map(|p| {
        let now = co.policy(d.policy(&p.id));
        let step = (p.max - p.min) * MOVED;
        let then = if now + step <= p.max { now + step } else { now - step };
        let say = |v: f64| ni_politics::laws::format_value(d, &g.meta.lang, p, v);
        json!({"policy": p.id, "name": d.text(&g.meta.lang, &format!("policy.{}", p.id)), "to": then, "from_text": say(now), "to_text": say(then), "both": pulls(d, to, &p.id)})
    }).collect();
    out.sort_by_key(|x| x["both"] == true);
    out
}
pub fn attempt(s: &std::sync::Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, p: &Value) -> Result<Value, String> {
    let (from, to) = (tied(p, "from")?, tied(p, "to")?);
    let wanted = p["policy"].as_str().unwrap_or_default();
    let (packed, date, era, plan) = s.with_idle(|g| {
        let c = v(g)?.country.ok_or("choose a country")?;
        let l = levers(g, c, from, to).into_iter().find(|x| x["policy"] == wanted).ok_or("this lever does not move the figure")?;
        let iso = g.engine.data.countries[c.i()].iso3.clone();
        let step = |action: &str, params: Value| vec![lab::Step { action: action.into(), params, after: 0, country: Some(iso.clone()) }];
        let branch = |name: &str, placebo: bool, steps: Vec<lab::Step>| lab::Branch { name: g.engine.data.text(&g.meta.lang, name).into(), placebo, steps, ..Default::default() };
        let plan = lab::Plan {
            name: format!("{} {:04}-{:02}", l["name"].as_str().unwrap_or_default(), date_of(g).year(), date_of(g).month()), runs: lab::ENOUGH as u32, countries: vec![iso.clone()], watch: vec!["core.debt_to_gdp".into()],
            branches: vec![branch("office.branch.plain", false, vec![]), branch("office.branch.placebo", true, step(lab::LAW, json!({"text": lab::HOLIDAY}))), branch("office.branch.moved", false, step("god.policy", json!({"target": {"states": [iso.clone()]}, "policy": wanted, "value": l["to"]})))],
            ..Default::default()
        };
        Ok((Engine::pack(&g.engine.raw()?)?, date_of(g), g.meta.start, plan))
    })?;
    let data = s.era(era)?;
    lab::launch(s, plan, move |plan, wait, tell| lab::elsewhere(data.clone(), &packed, date, plan, wait, tell))
}
fn date_of(g: &Game) -> Date { g.engine.world.date }

const ALONE: [&str; 2] = ["office.branch.alone", "office.branch.alone_placebo"];
pub fn alone(s: &std::sync::Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>) -> Result<Value, String> {
    let (seed, lang, era, plan) = s.with_idle(|g| {
        let w = &g.engine.world;
        let c = v(g)?.country.ok_or("choose a country")?;
        let t = crate::tally::Tally::of(g, &BTreeMap::new());
        if t.late || t.since != w.settings.start || t.country != Some(c) || g.meta.scenario.is_some() || g.meta.programme.is_some() { return Err("only a rule that began with the world can be played again without you".into()); }
        let months = w.date.0 - w.settings.start.0;
        if months < 12 { return Err("a rule can be played again after its first year".into()); }
        let d = &g.engine.data;
        let iso = d.countries[c.i()].iso3.clone();
        let branches = ALONE.iter().enumerate().map(|(i, k)| lab::Branch { name: d.text(&g.meta.lang, k).into(), placebo: i > 0, ..Default::default() }).collect();
        let name = format!("{} {iso} {:04}-{:02}", d.text(&g.meta.lang, ALONE[0]), w.date.year(), w.date.month());
        Ok((w.seed, g.meta.lang.clone(), g.meta.start, lab::Plan { name, years: (months / 12) as u32, runs: lab::ENOUGH as u32, countries: vec![iso], branches, ..Default::default() }))
    })?;
    let data = s.era(era)?;
    lab::launch(s, plan, move |plan, wait, tell| lab::alone(data.clone(), seed, plan, &lang, wait, tell))
}
