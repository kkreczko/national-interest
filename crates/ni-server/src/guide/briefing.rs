use super::{actions, tasks::Facts, turn::{self, middle}};
use crate::{cards::Desk, game::{Game, Mode}, office::{self, Office}};
use ni_core::prelude::*;
use ni_politics::{mandate, tenure, yields};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Named { Law(String), People(String) }
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Line { At(f64), Named(Named), Median(String) }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Problem { pub id: String, pub family: String, pub topic: String, pub figure: String, pub unit: String, pub less: bool, pub line: Option<Line>, pub who: String, pub issue: String, #[serde(rename = "do")] pub levers: Vec<String>, pub look: Vec<String>, pub facts: Vec<String> }
#[derive(Clone, Deserialize)]
pub struct Rules { pub shown: usize, laws: usize, parts: usize, ties: usize, told: Vec<String>, aside: Vec<String>, pub sections: BTreeMap<String, String>, pub families: BTreeMap<String, Vec<String>>, pub problems: Vec<Problem> }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| serde_json::from_value(d.extra("guide/briefing.json").expect("data/guide/briefing.json is missing")).expect("data/guide/briefing.json does not hold the problems of a state")) } }

pub const BUILT: [&str; 13] = ["health", "schools", "crime", "deficit", "housing", "honesty", "freedom", "power", "damage", "at_war", "wars_near", "partner", "seats"];

fn fights(x: &War, c: CountryId) -> bool { x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)) }
fn leaver(w: &World, d: &GameData, c: CountryId) -> Option<(u8, f64)> {
    let p = &w.country(c).politics;
    if !tenure::runs(p) || p.forming.is_some() { return None; }
    let rival = tenure::rival(p, &tenure::book(d).w).map(|x| x.1);
    p.government.coalition.iter().skip(1).map(|i| (*i, tenure::case(w, d, c, *i, rival.as_deref()).value)).max_by(|a, b| a.1.total_cmp(&b.1))
}
pub fn figure(e: &Engine, c: CountryId, x: &Problem) -> Option<f64> {
    let (w, d) = (&e.world, &e.data);
    let co = w.country(c);
    let mean = |f: fn(&Region) -> f64| co.regions.iter().map(f).sum::<f64>() / co.regions.len().max(1) as f64;
    match x.figure.as_str() {
        "" if x.id == "reserves" && ni_economy::money::strong(co) => None,
        "" => office::figure(e, c, &x.topic).or_else(|| co.history.get(&e.data.concepts.find(&x.topic)?.1.history)?.last().map(|v| f64::from(*v))),
        "health" => Some(co.society.health),
        "schools" => Some(co.society.education),
        "crime" => Some(co.society.crime),
        "deficit" => office::figure(e, c, "balance_gdp").map(|v| -v),
        "housing" => Some(mean(|r| r.econ.housing)),
        "power" => Some(mean(|r| r.econ.power)),
        "damage" => Some(mean(|r| r.damage)),
        "honesty" => Some(co.honesty()),
        "freedom" => Some(co.policy(d.policy("press_freedom"))),
        "at_war" => Some(w.wars.iter().filter(|x| fights(x, c)).count() as f64),
        "wars_near" => { let near = w.neighbours(c); Some(w.wars.iter().filter(|x| !fights(x, c) && near.iter().any(|n| fights(x, *n))).count() as f64) }
        "partner" => leaver(w, d, c).map(|x| x.1),
        "seats" => (co.politics.regime.democratic() && co.politics.seats_total > 0).then(|| f64::from(co.politics.coalition_seats()) / f64::from(co.politics.seats_total)),
        _ => None,
    }.filter(|v| v.is_finite())
}

pub(super) fn unit<'a>(d: &'a GameData, x: &'a Problem) -> &'a str { if !x.unit.is_empty() { &x.unit } else { d.concepts.find(&x.topic).map_or("number", |k| k.1.unit.as_str()) } }

impl Problem { fn own(&self) -> bool { ["", "deficit", "health", "schools", "crime"].contains(&self.figure.as_str()) } }

pub struct Found<'a> { pub what: &'a Problem, pub now: f64, pub line: f64, pub law: bool, pub middle: f64, pub far: f64, pub place: usize, pub of: usize }

fn judge<'a>(e: &Engine, c: CountryId, all: &[CountryId], x: &'a Problem) -> Option<Found<'a>> {
    let now = figure(e, c, x)?;
    let sign = if x.less { -1.0 } else { 1.0 };
    let mut v: Vec<f64> = all.iter().filter_map(|k| figure(e, *k, x)).collect();
    let of = v.len();
    let place = 1 + v.iter().filter(|y| (**y - now) * sign > 0.0).count();
    let usual = middle(&mut v);
    let spread = v.iter().map(|y| (y - usual).abs()).sum::<f64>() / of.max(1) as f64;
    let law = ni_economy::procedure::rules(&e.data);
    let bound = matches!(x.line, Some(Line::Named(Named::Law(_)))) && ni_economy::procedure::member(e.world.country(c));
    let line = match x.line.as_ref()? {
        Line::At(v) => *v,
        Line::Named(Named::Law(k)) if bound => if k == "debt" { law.debt } else { law.deficit },
        Line::Named(Named::People(k)) => ni_society::Heard::of(&e.data).line(k)?,
        _ => usual,
    };
    let step = turn::Rules::of(&e.data).step(unit(&e.data, x));
    let over = (now - line) * sign;
    let far = if over > 0.0 && over < step { 0.0 } else { over / spread.max(step) };
    Some(Found { what: x, now, line, law: bound, middle: usual, far, place, of }).filter(|f| f.far.is_finite())
}

pub fn near<'a>(e: &'a Engine, c: CountryId, found: &[(Found, Vec<Found>)], n: usize) -> Vec<Found<'a>> {
    let all = full(e);
    let mut list: Vec<Found> = Rules::of(&e.data).problems.iter().filter(|x| !matches!(x.line, Some(Line::At(v)) if v <= 0.0) && !found.iter().any(|y| y.0.what.family == x.family)).filter_map(|x| judge(e, c, &all, x)).filter(|x| x.far <= 0.0).collect();
    list.sort_by(|a, b| b.far.total_cmp(&a.far).then(a.what.id.cmp(&b.what.id)));
    let mut seen = BTreeSet::new();
    list.retain(|x| seen.insert(x.what.family.as_str()));
    list.truncate(n);
    list
}
pub(super) fn full(e: &Engine) -> Vec<CountryId> { e.world.countries.iter().filter(|x| x.alive() && x.full()).map(|x| x.id).collect() }

pub fn rank(e: &Engine, c: CountryId) -> Vec<(Found<'_>, Vec<Found<'_>>)> {
    let all = full(e);
    let mut list: Vec<Found> = Rules::of(&e.data).problems.iter().filter_map(|x| judge(e, c, &all, x)).filter(|x| x.far > 0.0).collect();
    list.sort_by(|a, b| b.far.total_cmp(&a.far).then(a.what.id.cmp(&b.what.id)));
    let mut out: Vec<(Found, Vec<Found>)> = vec![];
    for x in list { match out.iter_mut().find(|y| y.0.what.family == x.what.family) { Some(y) => y.1.push(x), None => out.push((x, vec![])) } }
    out
}

pub(super) struct Reader<'a> { pub desk: Desk<'a>, pub c: CountryId, rule: &'a Rules }
impl<'a> Reader<'a> { pub fn new(g: &'a Game, v: Viewer, c: CountryId, lang: &'a str) -> Self { Reader { desk: Desk { g, v, lang, months: 12 }, c, rule: Rules::of(&g.engine.data) } } }
impl Reader<'_> {
    pub fn e(&self) -> &Engine { &self.desk.g.engine }
    fn names(&self, list: impl Iterator<Item = CountryId>) -> String { list.map(|x| self.e().world.name(&self.e().data, EntityRef::Country(x), self.desk.lang)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ") }
    fn args(&self, x: &Problem) -> Args {
        let (w, d, c) = (&self.e().world, &self.e().data, self.c);
        match x.id.as_str() {
            "partner" => leaver(w, d, c).map(|x| args! {"party" => EntityRef::Party(c, x.0)}).unwrap_or_default(),
            "war_own" => args! {"states" => self.names(w.wars.iter().filter(|x| fights(x, c)).flat_map(|x| if x.attackers.contains(&c) { &x.defenders } else { &x.attackers }).copied())},
            "war_near" => { let near = w.neighbours(c); args! {"states" => self.names(w.wars.iter().filter(|x| !fights(x, c) && near.iter().any(|n| fights(x, *n))).flat_map(|x| x.attackers.iter().chain(&x.defenders)).copied())} }
            _ => args! {},
        }
    }
    pub fn say(&self, x: &Problem, part: &str) -> String { let (w, d) = (&self.e().world, &self.e().data); w.render(d, self.desk.lang, &format!("guide.problem.{}{part}", x.id), &self.args(x)) }
    pub fn whose(&self, f: &Found) -> String { self.desk.t(&format!("guide.line.{}", if f.law { "law" } else { match &f.what.line { Some(Line::Median(_) | Line::Named(Named::Law(_))) => "median", _ => &f.what.who } })) }
    fn face(&self, f: &Found) -> Value {
        let x = f.what;
        json!({"id": x.id, "family": x.family, "title": self.say(x, ""), "name": self.desk.t(&format!("guide.problem.{}.figure", x.id)), "topic": x.topic, "unit": unit(&self.e().data, x), "less": x.less, "now": f.now, "line": f.line, "far": f.far,
            "whose": self.whose(f), "median": f.middle, "place": f.place, "of": f.of})
    }
    fn tie(&self, topic: &str) -> Option<Value> {
        let (e, x) = (self.e(), self.e().data.concepts.find(topic)?.1);
        let v = if x.kind == "metric" { office::figure(e, self.c, topic) } else { None };
        Some(json!({"topic": topic, "name": self.desk.title(topic)?, "value": v, "unit": x.unit, "good": x.good}))
    }
    fn fact(&self, topic: &str) -> Option<Value> {
        let (e, w) = (self.e(), &self.e().world);
        let mut v = self.tie(topic).filter(|v| !v["value"].is_null())?;
        let (now, co) = (v["value"].as_f64()?, w.country(self.c));
        v["beside"] = match v["unit"].as_str().unwrap_or_default() {
            "money" => json!({"kind": "gdp", "value": now / co.econ.m.gdp.max(1e-9)}),
            "people" => json!({"kind": "people", "value": now / co.population().max(1e-9)}),
            _ => { let mut all: Vec<f64> = full(e).into_iter().filter_map(|c| office::figure(e, c, topic)).collect(); if all.iter().all(|x| *x == now) { return None; } json!({"kind": "median", "value": middle(&mut all)}) }
        };
        Some(v)
    }
    fn path(&self) -> Value {
        let (r, now) = (ni_economy::procedure::rules(&self.e().data), self.e().world.date);
        self.e().world.country(self.c).econ.x.fiscal.procedure.as_ref().map_or(Value::Null, |p| json!({"now": ni_economy::procedure::asked(r, p, now), "pace": p.pace, "end": ni_economy::procedure::asked(r, p, p.due), "due": p.due}))
    }
    pub fn movers(&self, topic: &str) -> Vec<Value> {
        let d = &self.e().data;
        let sign = |list: &[String]| list.iter().find(|a| a.trim_start_matches(['+', '-', '~']) == topic).map(|a| match a.chars().next() { Some('+') => 1, Some('-') => -1, _ => 0 });
        let mut out: Vec<Value> = d.concepts.iter().filter(|(k, x)| x.kind == "metric" && !k.contains('*') && k.as_str() != topic).filter_map(|(k, x)| { let s = sign(&x.affects)?; let mut v = self.tie(k).filter(|v| !v["value"].is_null())?; v["sign"] = json!(s); Some(v) }).collect();
        out.sort_by_key(|v| v["sign"] == 0);
        out.truncate(self.rule.ties);
        out
    }
    pub fn moves(&self, topic: &str) -> Vec<Value> {
        let Some((_, x, _)) = self.e().data.concepts.find(topic) else { return vec![] };
        let list = match topic.strip_prefix("policy.") { Some(id) => self.desk.uses(&format!("policy:{id}")), None => self.desk.affects(&x.affects) };
        list.into_iter().filter_map(|a| { let mut v = self.tie(a["topic"].as_str()?)?; v["sign"] = a["sign"].clone(); Some(v) }).take(self.rule.ties).collect()
    }
    fn laws(&self, x: &Problem) -> Vec<Value> {
        if x.issue.is_empty() { return vec![]; }
        ni_politics::answers(&self.e().world, &self.e().data, self.c, &x.issue).into_iter().take(self.rule.laws).map(|op| self.law(vec![op])).collect()
    }
    pub fn law(&self, ops: Vec<LawOp>) -> Value {
        let (e, c) = (self.e(), self.c);
        let (w, d, ctx) = (&e.world, &e.data, e.ctx());
        let (co, seen) = (w.country(c), turn::Rules::of(d).step("number2"));
        let text = ni_politics::laws::describe_ops_for(w, d, Some(c), self.desk.lang, &ops);
        let y = yields::expected(co, d, &ops);
        let held = co.politics.seats_total > 0;
        let n = ni_politics::count(w, &ctx, c, &ops);
        let minds: Vec<Value> = mandate::effects(w, d, c, &ops).iter().filter_map(|k| { let i = k.party?; ((k.after - k.now).abs() >= seen).then(|| json!({"party": EntityRef::Party(c, i), "name": w.name(d, EntityRef::Party(c, i), self.desk.lang), "glad": k.after < k.now, "leaves": k.after > 0.0 && k.now <= 0.0})) }).collect();
        let topic = match &ops[0] { LawOp::SetPolicy { policy, .. } => format!("policy.{policy}"), _ => String::new() };
        json!({"title": ni_politics::title(w, d, &ops), "text": text.join(" "), "ops": ops, "topic": topic, "vote": held.then(|| json!({"passes": n.passes, "yes": n.yes, "needed": n.needed, "stop": n.stop, "over": n.over})), "budget": (!y.measured.is_empty()).then(|| json!({"low": y.low * co.econ.m.gdp, "high": y.high * co.econ.m.gdp, "months": y.months, "clear": y.clear()})), "minds": minds})
    }
    fn orders(&self, x: &Problem) -> Vec<Value> {
        x.levers.iter().filter(|l| { let id = l.trim_start_matches("action:").split('?').next().unwrap_or_default(); actions::shut(self.desk.g, self.c, id).is_none() }).filter_map(|l| self.desk.lever(l, "")).collect()
    }
    fn whole(&self, f: &Found, rest: &[Found]) -> Value {
        let x = f.what;
        let mut v = self.face(f);
        let card = if !x.own() { Value::Null } else { self.desk.concept(&x.topic, EntityRef::Country(self.c)).unwrap_or(Value::Null) };
        let mut parts: Vec<Value> = card["parts"].as_array().cloned().unwrap_or_default();
        parts.sort_by(|a, b| b["value"].as_f64().unwrap_or(0.0).abs().total_cmp(&a["value"].as_f64().unwrap_or(0.0).abs()));
        parts.truncate(self.rule.parts);
        v["about"] = json!(self.say(x, ".about"));
        v["left"] = json!(self.say(x, ".left"));
        v["parts"] = json!(parts);
        v["parts_unit"] = card["unit"].clone();
        v["changes"] = json!(card["changes"].as_array().cloned().unwrap_or_default());
        v["recorded"] = json!(x.own() && self.e().data.concepts.find(&x.topic).is_some_and(|k| !k.1.changes.is_empty()));
        v["facts"] = json!(x.facts.iter().filter_map(|k| self.fact(k)).collect::<Vec<_>>());
        v["carrier"] = json!(self.desk.title(&x.topic));
        v["through"] = json!(!x.own());
        v["also"] = json!(rest.iter().map(|y| self.face(y)).collect::<Vec<_>>());
        v["path"] = if x.figure == "deficit" { self.path() } else { Value::Null };
        v["movers"] = json!(self.movers(&x.topic).into_iter().filter(|k| !self.rule.told.iter().any(|t| k["topic"] == t.as_str())).collect::<Vec<_>>());
        v["moves"] = json!(self.moves(&x.topic));
        v["laws"] = json!(self.laws(x));
        v["do"] = json!(self.orders(x));
        v["look"] = json!(x.look.iter().filter_map(|p| p.split_once('/')).map(|(panel, tab)| json!({"panel": panel, "tab": tab})).collect::<Vec<_>>());
        v["ranks"] = json!(self.rule.families.get(&x.family));
        v
    }
}

pub fn read(g: &Game, v: Viewer, c: CountryId, o: &Office, lang: &str, gate: bool) -> Value {
    if g.meta.mode != Mode::Play { return json!({"problems": [], "first": false, "ready": true}); }
    let rule = Rules::of(&g.engine.data);
    let w = &g.engine.world;
    let b = &w.country(c).politics.cabinet;
    let orders: u32 = o.given.iter().filter(|x| !rule.aside.contains(x.0)).map(|x| *x.1).sum();
    let first = Facts::new(g, c, o).get("turns") == Some(0.0);
    let ready = !first || !b.priorities.is_empty() && orders > 0;
    if gate { return json!({"first": first, "ready": ready, "orders": orders, "priorities": b.priorities}); }
    let r = Reader::new(g, v, c, lang);
    let found = rank(&g.engine, c);
    json!({
        "state": w.name(&g.engine.data, EntityRef::Country(c), lang), "date": w.date, "first": first, "money": r.desk.money(c),
        "problems": found.iter().take(rule.shown).map(|(x, rest)| r.whole(x, rest)).collect::<Vec<_>>(), "close": near(&g.engine, c, &found, rule.shown.saturating_sub(found.len())).iter().map(|x| r.face(x)).collect::<Vec<_>>(), "others": found.iter().skip(rule.shown).map(|x| r.face(&x.0)).collect::<Vec<_>>(),
        "priorities": b.priorities, "ranks": ni_cabinet::steer::PRIORITIES.iter().map(|p| json!({"id": p, "name": r.desk.t(&format!("cabinet.priority.{p}"))})).collect::<Vec<_>>(),
        "orders": orders, "waits": turn::waiting(g, v, c, o, lang), "ready": ready,
    })
}
