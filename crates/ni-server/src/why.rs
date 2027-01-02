use crate::{cards::Desk, game::Game};
use ni_core::{prelude::*, why::{Change, KEEP, REST, Trail}};
use ni_economy::stat::Stat;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

mod run;
mod touch;
pub use run::runs;
pub use touch::touches;

#[derive(Clone, Deserialize)]
struct Side { id: String, trail: String }
#[derive(Clone, Deserialize)]
pub struct Links { figures: BTreeMap<String, Vec<Side>>, families: BTreeMap<String, String>, links: BTreeMap<String, String>, imports: Vec<String>, inputs: BTreeMap<String, bool>, disasters: Vec<String>, wars: Vec<String>, flights: Vec<String>, laws: BTreeMap<String, Vec<String>> }
impl Links { fn of(d: &GameData) -> &Links { d.table(|d| d.extra("economy/why.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/economy/why.json does not hold the links between figures")) } }

const POLLS: &str = "polls";
const WIDE: usize = 5;
const DEEP: usize = 5;
const CAUSES: usize = 3;
const SMALL: f64 = 0.03;
const SEEN: f64 = 0.001;

struct Part { key: String, value: f64, causes: Vec<(CauseId, f64)> }
fn gather(x: &Change) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for s in &x.steps {
        let i = out.iter().position(|p| p.key == s.key).unwrap_or_else(|| { out.push(Part { key: s.key.clone(), value: 0.0, causes: vec![] }); out.len() - 1 });
        out[i].value += s.value;
        if let Some(c) = s.cause { out[i].causes.push((c, s.value)); }
    }
    out.sort_by(|a, b| (a.key == REST).cmp(&(b.key == REST)).then(b.value.abs().total_cmp(&a.value.abs())).then(a.key.cmp(&b.key)));
    out
}

fn priced(trail: &str) -> Option<&str> { trail.strip_prefix("good.").or_else(|| trail.strip_prefix("shop.")) }

struct Reader<'a> { desk: Desk<'a>, c: CountryId, k: &'a Links, st: Stat }

impl<'a> Reader<'a> {
    fn w(&self) -> &World { &self.desk.g.engine.world }
    fn d(&self) -> &GameData { &self.desk.g.engine.data }
    fn co(&self) -> &Country { self.w().country(self.c) }
    fn trail(&self, name: &str) -> Option<&Trail> { self.co().why.trails.get(name).filter(|t| !t.months.is_empty()) }
    fn t(&self, key: &str) -> String { self.desk.t(key) }
    fn put(&self, key: &str, args: &[(&str, String)]) -> String { args.iter().fold(self.t(key), |s, (k, v)| s.replace(&format!("{{{k}}}"), v)) }
    fn topic(&self, trail: &str) -> Option<String> {
        if trail == POLLS { return self.co().why.ballot.as_ref().map(|b| EntityRef::Party(self.c, b.party).to_string()); }
        if self.k.figures.contains_key(trail) { return Some(trail.into()); }
        if let Some(g) = trail.strip_prefix("good.").or_else(|| trail.strip_prefix("shop.")) { return Some(format!("good.price/{g}")); }
        if let Some(g) = trail.strip_prefix("supply.") { return Some(format!("trade.good_imports/{g}")); }
        None
    }
    fn title(&self, trail: &str) -> String {
        let bare = trail.split(':').next().unwrap_or(trail);
        if bare == POLLS { return self.t("why.of.polls"); }
        if let Some(g) = bare.strip_prefix("good.") { return self.put("why.of.price", &[("good", self.t(&format!("good.{g}")))]); }
        if let Some(g) = bare.strip_prefix("shop.") { return self.put("why.of.shop", &[("good", self.t(&format!("good.{g}")))]); }
        if let Some(g) = bare.strip_prefix("supply.") { return self.put("why.of.supply", &[("good", self.t(&format!("good.{g}")))]); }
        if let Some(k) = bare.strip_prefix("inflation.") { return self.put("why.of.within", &[("whole", self.t("concept.inflation")), ("part", self.t(&format!("why.shelf.{k}")))]); }
        for side in ["out", "in"] { if let Some(k) = bare.strip_prefix(&format!("trade.{side}.")) { return self.put(&format!("why.of.trade.{side}"), &[("what", self.t(&format!("category.{k}")))]); } }
        self.t(&format!("concept.{bare}"))
    }
    fn unit(&self, trail: &str) -> (String, i32) {
        let bare = trail.split(':').next().unwrap_or(trail);
        if let Some(c) = self.d().concepts.find(bare).filter(|_| self.k.figures.contains_key(bare)) { return (c.1.unit.clone(), c.1.good as i32); }
        match bare.split('.').next().unwrap_or(bare) { "inflation" => ("percent".into(), -1), "good" | "shop" => ("index100".into(), -1), "supply" => ("percent0".into(), 1), "trade" => ("usd".into(), 1), "spread" => ("rate".into(), -1), _ => ("percent".into(), 1) }
    }
    fn word(&self, key: &str) -> String {
        if let Ok(e) = key.parse::<EntityRef>() { return self.w().name(self.d(), e, self.desk.lang); }
        for side in ["out", "in"] { if let Some(k) = key.strip_prefix(&format!("trade.{side}.")) { return self.put(&format!("why.trade.{side}"), &[("what", self.t(&format!("category.{k}")))]); } }
        self.t(key)
    }
    fn price(&self, g: usize, months: usize) -> f64 { self.trail(&format!("good.{}", self.d().goods[g].id)).and_then(|t| t.change(months)).map_or(0.0, |x| x.to - x.from) }
    fn input(&self, good: usize, energy: bool, months: usize) -> Option<String> {
        let x = &self.co().econ.x;
        let i = self.st.makers.get(good)?.iter().max_by(|a, b| x.output[a.0].total_cmp(&x.output[b.0]))?.0;
        self.st.recipe(self.d(), i, &x.intensity, x.gasless).into_iter().filter(|(g, _)| *g != good && self.st.energy[*g] == energy).map(|(g, a)| (g, a * self.price(g, months))).filter(|v| v.1 != 0.0).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).map(|v| format!("good.{}", self.d().goods[v.0].id))
    }
    fn next(&self, trail: &str, key: &str, months: usize) -> Option<String> {
        let to = if let Some(g) = priced(trail).and_then(|id| self.d().find_good(id)) {
            let id = &self.d().goods[g.i()].id;
            if self.k.imports.iter().any(|k| k == key) { Some(format!("supply.{id}")) } else if let Some(e) = self.k.inputs.get(key) { self.input(g.i(), *e, months) } else { self.k.links.get(key).cloned() }
        } else if let Some(g) = key.strip_prefix("good.") { Some(if trail.starts_with("trade.in.") { format!("supply.{g}") } else if trail.starts_with("inflation.") { format!("shop.{g}") } else { key.to_string() }) } else if key.starts_with("trade.") { Some(key.to_string()) } else { self.k.links.get(key).cloned() };
        to.filter(|t| t != trail && self.trail(t).is_some())
    }
    fn cause(&self, id: CauseId, value: Option<f64>) -> Option<Value> {
        let w = self.w();
        let c = w.causes.get(id.i()).filter(|c| !c.secret || self.desk.v.omniscient || c.actor == self.desk.v.country)?;
        let event = w.events.iter().rev().find(|e| e.cause == Some(id) && (self.desk.v.omniscient || self.desk.v.country.is_some_and(|v| e.visible_to(v)))).map(|e| e.id);
        Some(json!({"id": id.0, "text": w.render(self.d(), self.desk.lang, &c.key, &c.args), "date": c.date.0, "value": value, "event": event, "by_model": w.minds.behind_cause(id).is_some()}))
    }
    fn war(&self, x: &War) -> Value {
        let text = match (x.name.is_empty(), x.attackers.first(), x.defenders.first()) {
            (true, Some(a), Some(b)) => self.w().render(self.d(), self.desk.lang, "war.generic", &args! {"a" => EntityRef::Country(*a), "b" => EntityRef::Country(*b)}),
            _ => self.t(&x.name),
        };
        json!({"id": x.cause.0, "text": text, "date": x.since.0})
    }
    fn laws(&self, policies: &[String], since: Date) -> Vec<Value> {
        self.co().politics.laws.iter().rev().take_while(|l| l.date >= since).filter(|l| !l.repealed && l.ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policies.contains(policy)))).map(|l| json!({"id": l.cause.0, "text": self.put("why.root.law", &[("title", l.title.clone())]), "date": l.date.0})).collect()
    }
    fn roots(&self, trail: &str, part: &Part, since: Date) -> Vec<Value> {
        let (w, c) = (self.w(), self.co());
        let mut out: Vec<Value> = part.causes.iter().filter_map(|(c, v)| self.cause(*c, Some(*v))).collect();
        if part.key.starts_with("budget.") {
            let levers: Vec<String> = self.d().concepts.find(&part.key).map(|x| x.1.levers.iter().filter_map(|l| l.strip_prefix("policy:")).map(String::from).collect()).unwrap_or_default();
            out.extend(self.laws(&levers, since.plus(-12)));
        } else if let Some(list) = self.k.laws.get(&part.key) { out.extend(self.laws(list, since)); }
        if self.k.wars.contains(&part.key) {
            out.extend(w.wars.iter().filter(|x| (x.attackers.contains(&c.id) || x.defenders.contains(&c.id)) && x.until.is_none_or(|u| u >= since)).map(|x| self.war(x)));
            out.extend(w.conflict.of(c.id).filter(|m| m.against() == c.id && m.phase.armed()).map(|m| json!({"id": m.cause.0, "text": m.name, "date": m.opened.unwrap_or(m.founded).0})));
        }
        if self.k.flights.contains(&part.key) {
            let mut from = c.society.refuge.hosted.clone();
            from.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (o, _) in from.iter().take(CAUSES) { out.extend(w.wars.iter().filter(|x| (x.attackers.contains(o) || x.defenders.contains(o)) && x.until.is_none_or(|u| u >= since)).map(|x| self.war(x))); }
        }
        if part.key == "budget.projects" {
            let mut list: Vec<_> = w.network.projects.iter().filter(|x| x.owner == c.id && !x.cancelled && (!x.done || x.started >= since)).collect();
            list.sort_by(|a, b| b.cost.total_cmp(&a.cost));
            out.extend(list.iter().filter_map(|x| self.cause(x.cause, None)));
        }
        if self.k.disasters.contains(&part.key) {
            let good = priced(trail).and_then(|id| self.d().find_good(id));
            let sector = ni_economy::why::SECTORS.iter().position(|s| s.rsplit('.').next() == part.key.rsplit('.').next());
            let mine = |p: &Plant| match (good, sector) { (Some(g), _) => self.st.makers[g.i()].iter().any(|m| m.0 == p.industry.i()), (_, Some(s)) => self.st.sec[p.industry.i()] as usize == s, _ => false };
            let mut room = vec![0.0; c.regions.len()];
            for p in c.econ.plants.iter().filter(|p| mine(p)) { room[p.region as usize] += p.capacity; }
            let whole = room.iter().sum::<f64>().max(1e-9);
            let crops: f64 = c.why.book.real.iter().rev().take(12).map(|v| v[0]).sum();
            let farmed = match good { Some(g) => self.st.food[g.i()], None => sector == Some(0) };
            let mut list: Vec<(f64, CauseId)> = w.climate.disasters.iter().filter(|x| x.country == c.id && x.started >= since).map(|x| {
                let lost: f64 = x.sites.iter().filter_map(|s| c.regions.iter().position(|r| r.id == s.region).map(|n| room[n] / whole * s.damage)).sum();
                (lost + if farmed && crops > 0.0 { x.loss_crops / crops } else { 0.0 }, x.cause)
            }).filter(|x| x.0 > SEEN).collect();
            list.sort_by(|a, b| b.0.total_cmp(&a.0));
            out.extend(list.iter().filter_map(|x| self.cause(x.1, None)));
        }
        let mut seen = BTreeSet::new();
        out.retain(|x| seen.insert(x["id"].as_u64()));
        out.sort_by(|a, b| b["value"].as_f64().unwrap_or(0.0).abs().total_cmp(&a["value"].as_f64().unwrap_or(0.0).abs()));
        out.truncate(WIDE);
        out
    }
    fn scale(&self, trail: &str, x: &Change) -> f64 { if trail.starts_with("supply.") { let whole = if x.from > 0.0 { x.from } else { x.to }; if whole > 0.0 { 1.0 / whole } else { 1.0 } } else { 1.0 } }

    fn view(&self, topic: &str, sides: &[Side], trail: &str, months: usize, path: &[String]) -> Result<Value, String> {
        let t = self.trail(trail).ok_or("the record of this figure begins next month")?;
        let x = t.change(months).ok_or("the record of this figure begins next month")?;
        let k = self.scale(trail, &x);
        let since = x.since.unwrap_or(self.w().date);
        let (unit, good) = self.unit(trail);
        let parts: Vec<Value> = gather(&x).iter().map(|p| {
            let next = self.next(trail, &p.key, months);
            let topic = next.as_deref().and_then(|n| self.topic(n)).or_else(|| Some(p.key.clone()).filter(|k| self.desk.title(k).is_some()));
            json!({"key": p.key, "name": self.word(&p.key), "value": p.value * k, "rest": p.key == REST, "next": next, "topic": topic, "roots": self.roots(trail, p, since)})
        }).collect();
        let first = t.months.front().map(|m| m.value - m.steps.iter().map(|s| s.1 as f64).sum::<f64>()).unwrap_or(x.from);
        let course: Vec<Value> = t.months.iter().map(|m| json!([m.at.0, m.value * k])).collect();
        Ok(json!({"figure": topic, "trail": trail, "topic": self.topic(trail.split(':').next().unwrap_or(trail)), "name": self.title(trail), "unit": unit, "good": good, "money": self.desk.money(self.c), "subject": EntityRef::Country(self.c), "from": x.from * k, "to": x.to * k, "months": x.months, "kept": t.months.len(), "since": since.0, "first": first * k, "course": course, "parts": parts, "path": path.iter().map(|t| json!({"figure": t, "name": self.title(t)})).collect::<Vec<_>>(),
            "sides": self.sides(sides), "touches": self.touched(topic, Some(trail), months)}))
    }

    fn course(&self, trail: &Trail, key: Option<&str>, months: usize, k: f64) -> Vec<Value> {
        let skip = trail.months.len().saturating_sub(months);
        trail.months.iter().skip(skip).map(|m| { let v: f64 = m.steps.iter().filter(|s| key.is_none_or(|k| trail.keys[s.0 as usize].0 == k)).map(|s| s.1 as f64).sum(); json!([m.at.0, v * k]) }).collect()
    }
    fn grow(&self, rows: &mut Vec<Value>, seen: &mut BTreeSet<String>, at: usize, trail: &str, months: usize, depth: usize, wide: usize) {
        let Some((t, x)) = self.trail(trail).and_then(|t| Some((t, t.change(months)?))) else { return };
        let k = self.scale(trail, &x);
        let (unit, good) = self.unit(trail);
        let since = x.since.unwrap_or(self.w().date);
        let list = gather(&x);
        let whole: f64 = list.iter().map(|p| p.value.abs()).sum::<f64>().max(1e-12);
        let shown: Vec<&Part> = list.iter().filter(|p| p.key != REST && p.value.abs() > SMALL * whole).take(wide).collect();
        let next: Vec<Option<String>> = shown.iter().map(|p| self.next(trail, &p.key, months).filter(|n| seen.insert(n.clone()))).collect();
        for (p, next) in shown.iter().zip(next) {
            let id = rows.len();
            rows.push(json!({"id": id, "parent": at, "kind": "part", "trail": trail, "key": p.key, "name": self.word(&p.key), "value": p.value * k, "share": p.value.abs() / whole, "unit": unit, "good": good, "next": next, "course": self.course(t, Some(&p.key), months, k)}));
            for r in self.roots(trail, p, since).into_iter().take(CAUSES) { let n = rows.len(); rows.push(json!({"id": n, "parent": id, "kind": "cause", "name": r["text"], "date": r["date"], "value": r["value"].as_f64().map(|v| v * k), "event": r["event"], "cause": r["id"], "unit": unit, "good": good})); }
            if let Some(n) = next.filter(|_| depth > 1) { self.grow(rows, seen, id, &n, months, depth - 1, wide.min(CAUSES)); }
        }
    }
    fn sides(&self, list: &[Side]) -> Vec<Value> { list.iter().filter(|s| self.trail(&s.trail).is_some()).map(|s| json!({"id": s.id, "trail": s.trail, "name": self.t(&format!("why.view.{}", s.id))})).collect() }
    fn chain(&self, topic: &str, sides: &[Side], trail: &str, months: usize, depth: usize, wide: usize) -> Result<Value, String> {
        let t = self.trail(trail).ok_or("the record of this figure begins next month")?;
        let x = t.change(months).ok_or("the record of this figure begins next month")?;
        let (unit, good) = self.unit(trail);
        let k = self.scale(trail, &x);
        let mut rows = vec![json!({"id": 0, "parent": null, "kind": "figure", "trail": trail, "name": self.title(trail), "value": (x.to - x.from) * k, "from": x.from * k, "to": x.to * k, "unit": unit, "good": good, "course": self.course(t, None, months, k)})];
        let mut seen = BTreeSet::from([trail.split(':').next().unwrap_or(trail).to_string(), trail.to_string()]);
        self.grow(&mut rows, &mut seen, 0, trail, months, depth, wide);
        Ok(json!({"figure": topic, "trail": trail, "name": self.title(trail), "money": self.desk.money(self.c), "subject": EntityRef::Country(self.c), "since": x.since.unwrap_or(self.w().date).0, "until": t.months.back().map_or(self.w().date.0, |m| m.at.0), "months": x.months, "topic": self.topic(trail.split(':').next().unwrap_or(trail)), "kept": t.months.len(), "sides": self.sides(sides), "rows": rows}))
    }
}

fn sides(k: &Links, w: &World, c: CountryId, topic: &str) -> Vec<Side> {
    let one = |t: String| vec![Side { id: "cause".into(), trail: t }];
    if let Ok(EntityRef::Party(o, i)) = topic.parse::<EntityRef>() { return if o == c && w.country(c).why.ballot.as_ref().is_some_and(|b| b.party == i) { one(POLLS.into()) } else { vec![] }; }
    if topic == POLLS { return one(POLLS.into()); }
    if let Some(v) = k.figures.get(topic) { return v.clone(); }
    if let Some((from, to)) = k.families.iter().find(|(f, _)| topic.starts_with(f.as_str())) { return one(format!("{to}{}", &topic[from.len()..])); }
    let base = topic.split(':').next().unwrap_or(topic);
    if let Some(v) = k.figures.get(base) { return v.clone(); }
    if w.country(c).why.trails.contains_key(topic) { one(topic.into()) } else { vec![] }
}
fn allowed(g: &Game, v: Viewer, c: CountryId, topic: &str) -> bool { v.sees(c) || g.engine.data.concepts.find(topic).is_some_and(|x| !x.1.inside && !x.1.secret) && Links::of(&g.engine.data).figures.contains_key(topic) }

pub fn known(g: &Game, v: Viewer, c: CountryId, topic: &str) -> bool {
    let w = &g.engine.world;
    allowed(g, v, c, topic) && sides(Links::of(&g.engine.data), w, c, topic).iter().any(|s| w.country(c).why.trails.get(&s.trail).is_some_and(|t| !t.months.is_empty()))
}

const LINES: usize = 8;
pub fn moved(g: &Game, v: Viewer, lang: &str, c: CountryId, topic: &str, months: usize) -> Option<Vec<Value>> {
    if !known(g, v, c, topic) { return None; }
    let k = Links::of(&g.engine.data);
    let r = Reader { desk: Desk { g, v, lang, months }, c, k, st: Stat::new(&g.engine.data) };
    let trail = &sides(k, &g.engine.world, c, topic).first()?.trail.clone();
    let x = r.trail(trail)?.change(months)?;
    let (unit, _) = r.unit(trail);
    let part = if matches!(unit.as_str(), "percent" | "percent0" | "rate" | "signed") { 1.0 } else { 1.0 / x.from.abs().max(1e-9) };
    let since = x.since.unwrap_or(g.engine.world.date);
    Some(gather(&x).iter().take(LINES).map(|p| {
        let root = r.roots(trail, p, since).into_iter().next();
        json!({"text": r.word(&p.key), "value": p.value * part, "points": false, "cause": root.as_ref().map(|c| c["text"].clone()), "by_model": root.is_some_and(|c| c["by_model"] == true)})
    }).collect())
}

pub fn done(g: &Game, v: Viewer, lang: &str, c: CountryId, cause: CauseId, months: usize) -> Vec<Value> {
    if !v.sees(c) { return vec![]; }
    let (d, k) = (&g.engine.data, Links::of(&g.engine.data));
    let co = g.engine.world.country(c);
    let r = Reader { desk: Desk { g, v, lang, months }, c, k, st: Stat::new(d) };
    let mut out: Vec<(f64, Value)> = vec![];
    for (id, list) in k.figures.iter().filter(|(id, _)| id.as_str() != "fx_change") {
        let Some(x) = list.first().and_then(|s| r.trail(&s.trail)).and_then(|t| t.change(months)) else { continue };
        let sum: f64 = x.steps.iter().filter(|s| s.cause == Some(cause)).map(|s| s.value).sum();
        if sum == 0.0 { continue; }
        let (unit, good) = r.unit(id);
        out.push((sum.abs() / x.moved().max(1e-12), json!({"topic": id, "name": r.title(id), "value": sum, "unit": unit, "good": good, "share": sum.abs() / x.moved().max(1e-12)})));
    }
    for id in co.explain.topics().filter(|id| !k.figures.contains_key(*id)) {
        let Some((_, x, _)) = d.concepts.find(id).filter(|x| x.1.kind == "metric") else { continue };
        let all = co.explain.sum(id, months);
        let sum: f64 = all.iter().filter(|p| p.cause == Some(cause)).map(|p| p.value).sum();
        let whole = all.iter().map(|p| p.value.abs()).sum::<f64>().max(1e-12);
        if sum != 0.0 && let Some(name) = r.desk.title(id) { out.push((sum.abs() / whole, json!({"topic": id, "name": name, "value": sum, "unit": x.unit, "good": x.good, "share": sum.abs() / whole}))); }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().take(WIDE).map(|x| x.1).collect()
}

pub fn read(g: &Game, v: Viewer, p: &Value, chain: bool) -> Result<Value, String> {
    let topic = p["figure"].as_str().ok_or("no figure given")?;
    let d = &g.engine.data;
    let own = match topic.parse::<EntityRef>() { Ok(EntityRef::Party(c, _)) => Some(c), _ => None };
    let c = match p["subject"].as_str().filter(|s| !s.is_empty()) { Some(s) => match s.parse::<EntityRef>() { Ok(EntityRef::Country(c)) if c.i() < g.engine.world.countries.len() => c, _ => return Err(format!("unknown subject {s}")) }, None => own.or(v.country).ok_or("choose a country")? };
    if !allowed(g, v, c, topic) { return Err("only that state's government knows the reasons".into()); }
    let k = Links::of(d);
    let list = sides(k, &g.engine.world, c, topic);
    let side = p["side"].as_str().unwrap_or_default();
    let pick = list.iter().find(|s| s.id == side || s.trail == topic && side.is_empty()).or(list.first()).ok_or(format!("nothing is kept about {topic}"))?;
    let lang = p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(&g.meta.lang);
    let months = p["months"].as_u64().unwrap_or(12).clamp(1, KEEP as u64) as usize;
    let r = Reader { desk: Desk { g, v, lang, months }, c, k, st: Stat::new(d) };
    if chain { r.chain(topic, &list, &pick.trail, months, p["depth"].as_u64().unwrap_or(3).clamp(1, DEEP as u64) as usize, p["wide"].as_u64().unwrap_or(4).clamp(1, WIDE as u64) as usize) } else { r.view(topic, &list, &pick.trail, months, &p["path"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).take(DEEP * 2).collect::<Vec<_>>()) }
}
