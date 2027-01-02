use crate::{cards::Desk, digest::{self, Entry}, game::Game, office::{self, Office}, why};
use ni_core::prelude::*;
use ni_people::near::Circle;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Order { pub date: Date, pub action: String, pub params: Value, pub key: String, pub args: Args, pub data: Value, pub cause: Option<CauseId> }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark { pub date: Date, pub events: u32 }

#[derive(Clone, Deserialize)]
pub struct Body { pub id: String, pub page: String, pub events: Vec<String> }
#[derive(Clone, Deserialize)]
pub struct Rules { past: usize, shown: usize, chains: usize, each: usize, back: i32, ahead: i32, steps: BTreeMap<String, f64>, ratio: Vec<String>, pub bodies: Vec<Body>, pub states: Vec<String>, pub completed: Vec<String>, spread: f64 }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| d.extra("guide/turn.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/guide/turn.json does not hold the rules of the page of a turn")) } }

impl Rules { pub fn step(&self, unit: &str) -> f64 { if unit == "number" { 0.0 } else { self.steps.get(unit).copied().unwrap_or(0.0) } } }

impl Office {
    pub fn begin(&mut self, w: &World) { if self.country.is_some() { self.turns.retain(|t| t.date != w.date); self.turns.push(Mark { date: w.date, events: w.events.len() as u32 }); } }
    pub fn heard(&mut self, d: &GameData, w: &World, c: &Command, o: &Outcome) {
        if self.country != Some(c.actor) { return; }
        *self.given.entry(c.action.clone()).or_default() += 1;
        let back = Rules::of(d).back;
        self.orders.retain(|x| w.date.0 - x.date.0 <= back);
        self.orders.push(Order { date: w.date, action: c.action.clone(), params: c.params.clone(), key: o.key.clone(), args: o.args.clone(), data: o.data.clone(), cause: o.cause });
    }
}

pub(crate) fn middle(v: &mut [f64]) -> f64 {
    if v.is_empty() { return 0.0; }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    (v[(n - 1) / 2] + v[n / 2]) / 2.0
}

struct Moved { from: f64, to: f64, times: f64, own: bool }
struct Usual<'a> { rule: &'a Rules, g: &'a Game, c: CountryId, start: Date, months: usize }
impl Usual<'_> {
    fn scale(&self, unit: &str, v: &[f64]) -> Option<(bool, f64)> {
        let step = *self.rule.steps.get(unit)?;
        if !self.rule.ratio.iter().any(|u| u == unit) { return Some((false, step)); }
        if v.iter().all(|x| *x > 0.0) { return Some((true, step)); }
        let size = v.iter().map(|x| x.abs()).sum::<f64>() / v.len().max(1) as f64;
        (size > 0.0).then_some((false, step * size))
    }
    fn others(&self, history: &str, log: bool) -> Option<(f64, f64)> {
        let w = &self.g.engine.world;
        let at = (self.start.0 - w.settings.start.0) as usize;
        let mut moves: Vec<f64> = w.countries.iter().filter(|c| c.id != self.c && c.alive() && c.full()).filter_map(|c| {
            let v = c.history.get(history)?;
            let (a, b) = (*v.get(at)? as f64, *v.get(at + self.months)? as f64);
            if log { (a > 0.0 && b > 0.0).then(|| (b / a).ln()) } else { Some(b - a) }
        }).filter(|x| x.is_finite()).collect();
        if moves.len() < self.rule.past { return None; }
        let m = middle(&mut moves);
        let mut off: Vec<f64> = moves.iter().map(|x| (x - m).abs()).collect();
        Some((m, middle(&mut off) / self.rule.spread))
    }
    fn judge(&self, x: &ni_core::card::Concept, l: &office::Line) -> Option<Moved> {
        let at = usize::try_from(self.start.0 - l.from.0).ok()?;
        let (from, to) = ((*l.values.get(at)?)?, (*l.values.get(at + self.months)?)?);
        let past: Vec<f64> = l.values[..=at].iter().rev().map_while(|v| *v).collect::<Vec<_>>().into_iter().rev().collect();
        let mut all = past.clone();
        all.push(to);
        let (log, step) = self.scale(&x.unit, &all)?;
        let f = |v: f64| if log { v.ln() } else { v };
        let moved = f(to) - f(from);
        if moved.abs() < step { return None; }
        let steps: Vec<f64> = past.windows(2).map(|p| f(p[1]) - f(p[0])).collect();
        let n = self.months as f64;
        let (usual, spread, own) = if steps.len() >= self.rule.past {
            let m = steps.iter().sum::<f64>() / steps.len() as f64;
            let s = (steps.iter().map(|v| (v - m).powi(2)).sum::<f64>() / steps.len() as f64).sqrt();
            (m * n, s * n.sqrt(), true)
        } else if !x.history.is_empty() && (log || !self.rule.ratio.contains(&x.unit)) {
            let (m, s) = self.others(&x.history, log)?;
            (m, s, false)
        } else { return None };
        Some(Moved { from, to, times: (moved - usual).abs() / spread.max(step), own })
    }
}

struct Reader<'a> { circle: Circle, desk: Desk<'a>, c: CountryId, o: &'a Office, rule: &'a Rules, start: Mark, months: usize }
impl Reader<'_> {
    fn g(&self) -> &Game { self.desk.g }
    fn w(&self) -> &World { &self.g().engine.world }
    fn d(&self) -> &GameData { &self.g().engine.data }
    fn co(&self) -> &Country { self.w().country(self.c) }
    fn say(&self, key: &str, args: &Args) -> String { self.w().render_linked(self.d(), self.desk.lang, key, args) }

    fn figures(&self) -> Value {
        let g = self.g();
        let u = Usual { rule: self.rule, g, c: self.c, start: self.start.date, months: self.months };
        let (mut list, mut unknown) = (vec![], 0);
        for (k, x) in self.d().concepts.iter().filter(|(k, x)| x.kind == "metric" && !k.contains('*')) {
            let Some(l) = office::line(g, self.o, self.c, k) else { continue };
            match u.judge(x, &l) { Some(m) if m.times >= 1.0 => list.push((k, x, m)), Some(_) => {}, None => unknown += 1 }
        }
        list.sort_by(|a, b| b.2.times.total_cmp(&a.2.times).then(a.0.cmp(b.0)));
        let topics: Vec<String> = list.iter().map(|x| x.0.to_string()).collect();
        let mut pages = BTreeSet::new();
        let over = list.len();
        let rows: Vec<Value> = list.into_iter().filter(|(_, x, _)| pages.insert((x.panel.clone(), x.tab.clone()))).take(self.rule.shown).filter_map(|(k, x, m)| {
            let known = why::known(g, self.desk.v, self.c, k);
            let reasons: Vec<Value> = why::moved(g, self.desk.v, self.desk.lang, self.c, k, self.months).unwrap_or_default().into_iter().filter(|r| r["value"].as_f64().is_some_and(|v| v * (m.to - m.from) > 0.0)).take(2).collect();
            Some(json!({"topic": k, "name": self.desk.title(k)?, "unit": x.unit, "good": x.good, "from": m.from, "to": m.to, "times": m.times, "against": if m.own { "own" } else { "others" }, "why": known, "reasons": reasons, "affects": self.desk.affects(&x.affects).into_iter().take(3).collect::<Vec<_>>()}))
        }).collect();
        json!({"list": rows, "over": over, "unranked": unknown, "chains": why::runs(g, self.desk.v, self.desk.lang, self.c, self.months, &topics, self.rule.chains)})
    }

    fn event(&self, e: &Event) -> Value {
        json!({"id": e.id, "date": e.date, "title": self.w().render(self.d(), self.desk.lang, &format!("event.{}.title", e.key), &e.args), "body": self.say(&format!("event.{}.body", e.key), &e.args), "importance": e.importance, "by_model": self.w().minds.behind_event(e).is_some()})
    }
    fn entry(&self, x: &Entry) -> Value {
        let mut v = self.event(x.head);
        v["near"] = json!(x.near.id());
        v["alike"] = json!(x.rest.iter().map(|e| self.event(e)).collect::<Vec<_>>());
        v
    }
    fn same<'a>(&self, list: impl IntoIterator<Item = &'a Event>) -> Vec<Entry<'a>> { digest::same(self.d(), Some(&self.circle), list) }
    fn news(&self) -> impl Iterator<Item = &Event> {
        let v = self.desk.v;
        self.w().events.iter().skip(self.start.events as usize).filter(move |e| v.omniscient || v.country.is_some_and(|c| e.visible_to(c)))
    }
    fn decided(&self) -> Value {
        let near: BTreeSet<CountryId> = self.w().neighbours(self.c).into_iter().collect();
        let mine: BTreeSet<CauseId> = self.o.orders.iter().filter_map(|x| x.cause).collect();
        let actor = |e: &Event| e.cause.and_then(|c| self.w().causes.get(c.i())).and_then(|c| c.actor);
        let mut groups: BTreeMap<String, Vec<&Event>> = BTreeMap::new();
        for e in self.news().filter(|e| e.cause.is_none_or(|c| !mine.contains(&c))) {
            let here = e.countries.contains(&self.c);
            if here && let Some(b) = self.rule.bodies.iter().find(|b| b.events.contains(&e.key)) { groups.entry(b.id.clone()).or_default().push(e); continue; }
            let whose = actor(e).filter(|a| *a != self.c).or_else(|| e.countries.iter().copied().find(|x| *x != self.c));
            if !self.rule.states.contains(&e.key) || actor(e) == Some(self.c) { continue; }
            let Some(other) = whose else { continue };
            if near.contains(&other) { groups.entry("neighbours".into()).or_default().push(e); } else if here { groups.entry("abroad".into()).or_default().push(e); }
        }
        let order = self.rule.bodies.iter().map(|b| (b.id.as_str(), b.page.as_str())).chain([("neighbours", "foreign/relations"), ("abroad", "foreign/relations")]);
        json!(order.filter_map(|(id, page)| {
            let mut list = self.same(groups.remove(id)?);
            list.sort_by(|a, b| a.near.cmp(&b.near).then(b.head.importance.total_cmp(&a.head.importance)).then(a.head.id.cmp(&b.head.id)));
            let (panel, tab) = page.split_once('/')?;
            Some(json!({"id": id, "name": self.desk.t(&format!("guide.body.{id}")), "panel": panel, "tab": tab, "more": list.len().saturating_sub(self.rule.each), "events": list.iter().take(self.rule.each).map(|e| self.entry(e)).collect::<Vec<_>>()}))
        }).collect::<Vec<_>>())
    }

    fn waits(&self) -> Value {
        let (w, co) = (self.w(), self.co());
        let mut out: Vec<(i32, Value)> = ni_cabinet::inbox::open(w, &self.g().engine.ctx(), self.c).into_iter().filter(|x| !x.handled).map(|x| (x.call.due.0, json!({"kind": "call", "id": x.call.id, "due": x.call.due}))).collect();
        out.extend(co.politics.bills.iter().filter(|b| b.stage == BillStage::Debate).map(|b| (b.vote_on.0, json!({"kind": "bill", "id": b.id, "title": b.title, "ours": b.government >= 1.0, "due": b.vote_on}))));
        let soon = w.date.plus(self.rule.ahead);
        out.extend(co.politics.next_election.filter(|d| *d <= soon).map(|d| (d.0, json!({"kind": "election", "id": "election", "due": d}))));
        out.sort_by_key(|x| x.0);
        let calls: BTreeMap<String, Value> = self.desk.ask("cabinet.inbox", json!({"country": self.c}))["calls"].as_array().into_iter().flatten().filter_map(|x| Some((x["id"].as_str()?.to_string(), x.clone()))).collect();
        json!(out.into_iter().filter_map(|(_, mut x)| {
            if x["kind"] == "call" { let k = calls.get(x["id"].as_str()?)?; x["title"] = k["title"].clone(); x["text"] = if k["text"] == "" { k["now"][0].clone() } else { k["text"].clone() }; x["class"] = k["class_name"].clone(); }
            x["left"] = json!(x["due"].as_i64().unwrap_or(0) - w.date.0 as i64);
            Some(x)
        }).collect::<Vec<_>>())
    }

    fn lines(&self, ops: &[LawOp]) -> Vec<Value> {
        let levers: BTreeSet<String> = ops.iter().filter_map(|x| match x { LawOp::SetPolicy { policy, .. } => Some(format!("policy:{policy}")), _ => None }).collect();
        if levers.is_empty() { return vec![]; }
        self.d().concepts.iter().filter(|(k, x)| k.starts_with("budget.") && x.levers.iter().any(|l| levers.contains(l))).filter_map(|(k, x)| {
            let l = office::line(self.g(), self.o, self.c, k)?;
            let at = usize::try_from(self.start.date.0 - l.from.0).ok()?;
            let (from, to) = ((*l.values.get(at)?)?, (*l.values.get(at + self.months)?)?);
            (from != to).then(|| json!({"topic": k, "name": self.desk.title(k).unwrap_or_default(), "unit": x.unit, "good": x.good, "from": from, "to": to}))
        }).collect()
    }
    fn orders(&self) -> Value {
        let (d, w, co) = (self.d(), self.w(), self.co());
        let now = w.date;
        let rows: Vec<Value> = self.o.orders.iter().rev().filter_map(|x| {
            let fresh = x.date >= self.start.date;
            let bill = x.data["bill"].as_u64().and_then(|n| co.politics.bills.iter().find(|b| b.id as u64 == n));
            let voted = bill.filter(|b| b.stage != BillStage::Debate);
            let cause = bill.and_then(|b| b.cause).or(x.cause);
            let law = cause.and_then(|k| co.politics.laws.iter().find(|l| l.cause == k));
            let moved = cause.map(|k| why::done(self.g(), self.desk.v, self.desk.lang, self.c, k, self.months)).unwrap_or_default();
            let events: Vec<Value> = cause.or(x.cause).map(|k| self.same(self.news().filter(|e| e.cause == Some(k) || e.cause == x.cause && x.cause.is_some())).iter().take(self.rule.each).map(|e| self.entry(e)).collect()).unwrap_or_default();
            if !fresh && moved.is_empty() && events.is_empty() { return None; }
            let ops: Vec<LawOp> = law.map(|l| l.ops.clone()).unwrap_or_default();
            let state = match (bill.map(|b| &b.stage), law) {
                (Some(BillStage::Debate), _) => "debate", (Some(BillStage::Rejected), _) => "rejected", (Some(BillStage::Withdrawn), _) => "withdrawn",
                (_, Some(l)) => if co.politics.delivery.list.iter().any(|r| r.law == l.cause) { "delivery" } else { "law" },
                _ => "done",
            };
            let rollout = cause.and_then(|k| co.politics.delivery.list.iter().find(|r| r.law == k));
            Some(json!({"date": x.date, "action": x.action, "name": self.desk.t(&format!("action.{}", x.action)), "text": self.say(&x.key, &x.args), "fresh": fresh, "state": state, "vote_on": bill.filter(|b| b.stage == BillStage::Debate).map(|b| b.vote_on), "bill": bill.map(|b| b.id), "law": law.map(|l| l.cause), "did": law.map(|l| super::did::first(&self.desk, self.o, self.c, l.cause, self.rule.each)).unwrap_or_default(),
                "voted": voted.is_some(), "done": rollout.map(|r| r.done), "moved": moved, "lines": self.lines(&ops), "events": events, "traced": cause.is_some(), "known": d.has_text(&format!("action.{}", x.action)), "age": now.0 - x.date.0}))
        }).collect();
        json!(rows)
    }
}

impl Reader<'_> {
    fn completed(&self) -> Value {
        let mine: BTreeSet<CauseId> = self.o.orders.iter().filter_map(|x| x.cause).collect();
        let list = self.news().filter(|e| e.countries.first() == Some(&self.c) && self.rule.completed.contains(&e.key) && e.cause.is_none_or(|c| !mine.contains(&c)));
        json!(self.same(list).iter().map(|e| self.entry(e)).collect::<Vec<_>>())
    }
}

pub fn waiting(g: &Game, v: Viewer, c: CountryId, o: &Office, lang: &str) -> Value {
    let w = &g.engine.world;
    Reader { circle: Circle::of(w, c), desk: Desk { g, v, lang, months: 1 }, c, o, rule: Rules::of(&g.engine.data), start: Mark { date: w.date, events: w.events.len() as u32 }, months: 0 }.waits()
}

pub fn read(g: &Game, v: Viewer, c: CountryId, o: &Office, lang: &str) -> Result<Value, String> {
    let w = &g.engine.world;
    let rule = Rules::of(&g.engine.data);
    let start = o.turns.iter().rev().find(|t| t.date < w.date).copied();
    let months = start.map_or(0, |t| (w.date.0 - t.date.0) as usize);
    let r = Reader { circle: Circle::of(w, c), desk: Desk { g, v, lang, months: months.max(1) }, c, o, rule, start: start.unwrap_or(Mark { date: w.date, events: w.events.len() as u32 }), months };
    let (figures, decided, completed) = if months > 0 { (r.figures(), r.decided(), r.completed()) } else { (json!({"list": [], "over": 0, "unranked": 0, "chains": []}), json!([]), json!([])) };
    Ok(json!({"from": r.start.date, "to": w.date, "months": months, "money": r.desk.money(c), "figures": figures, "decided": decided, "completed": completed, "waits": r.waits(), "orders": r.orders()}))
}
