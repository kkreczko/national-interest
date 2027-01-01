use crate::{cards::Desk, game::Game, office::{self, Office}};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Side { Number(f64), Fact(String) }
#[derive(Clone, Debug, Deserialize)]
pub struct Test(pub String, pub String, pub Side);
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Task { pub id: String, pub when: Vec<Test>, pub hold: Vec<Test>, pub done: Vec<Test>, pub facts: Vec<String>, pub look: Vec<String>, #[serde(rename = "do")] pub levers: Vec<String> }
#[derive(Clone, Deserialize)]
pub struct Rules { pub tasks: Vec<Task>, shown: usize }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| serde_json::from_value(d.extra("guide/tasks.json").expect("data/guide/tasks.json is missing")).expect("data/guide/tasks.json does not hold the tasks of a first game")) } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Step { pub since: Date, pub done: Option<Date>, pub was: BTreeMap<String, f64> }

pub const BUILT: [&str; 16] = ["turns", "waits", "settled", "laws", "seats", "partners", "majority", "election", "at_war", "wars_near", "deficit", "procedure", "procedure_room", "over_target", "interest", "growth"];

pub struct Facts<'a> { g: &'a Game, c: CountryId, o: &'a Office }
impl<'a> Facts<'a> {
    pub fn new(g: &'a Game, c: CountryId, o: &'a Office) -> Self { Facts { g, c, o } }
    fn figure(&self, topic: &str) -> Option<f64> { office::line(self.g, self.o, self.c, topic)?.values.last().copied().flatten() }
    pub fn get(&self, name: &str) -> Option<f64> {
        let (w, d) = (&self.g.engine.world, &self.g.engine.data);
        let co = w.country(self.c);
        let p = &co.politics;
        let fights = |x: &War, c: CountryId| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c));
        if let Some(k) = name.strip_prefix("given:") { return Some(self.o.given.iter().filter(|(a, _)| a.starts_with(k)).map(|x| f64::from(*x.1)).sum()); }
        Some(match name {
            "turns" => self.o.turns.iter().filter(|t| t.date < w.date).count() as f64,
            "waits" => ni_cabinet::inbox::open(w, &self.g.engine.ctx(), self.c).iter().filter(|x| !x.handled).count() as f64,
            "settled" => p.cabinet.settled.len() as f64,
            "laws" => p.laws.iter().filter(|l| l.date >= self.o.since && !l.repealed).count() as f64,
            "seats" => f64::from(p.seats_total),
            "partners" => p.government.coalition.len().saturating_sub(1) as f64,
            "majority" => if p.seats_total == 0 { return None } else { f64::from(p.coalition_seats()) / f64::from(p.seats_total) },
            "election" => f64::from(p.next_election?.0 - w.date.0),
            "at_war" => w.wars.iter().filter(|x| fights(x, self.c)).count() as f64,
            "wars_near" => { let near = w.neighbours(self.c); w.wars.iter().filter(|x| near.iter().any(|n| fights(x, *n))).count() as f64 }
            "deficit" => -self.figure("balance_gdp")?,
            "procedure" => f64::from(u8::from(co.econ.x.fiscal.procedure.is_some())),
            "procedure_room" => d.extra("economy/procedure.json")?["over"].as_f64()?,
            "over_target" => self.figure("inflation")? - self.figure("inflation_target")?,
            _ => self.figure(name)?,
        })
    }
    fn holds(&self, t: &Test, was: &BTreeMap<String, f64>) -> Option<bool> {
        let x = self.get(&t.0)?;
        let y = match &t.2 { Side::Number(n) => *n, Side::Fact(f) => match f.strip_prefix("was:") { Some(k) => *was.get(k)?, None => self.get(f)? } };
        Some(match t.1.as_str() { ">" => x > y, ">=" => x >= y, "<" => x < y, "<=" => x <= y, _ => return None })
    }
}

pub fn look(g: &Game, o: &mut Office) {
    let Some(c) = o.country.filter(|c| g.engine.world.country(*c).alive()) else { return };
    let now = g.engine.world.date;
    let mut fresh: Vec<(String, Step)> = vec![];
    {
        let f = Facts::new(g, c, o);
        for t in &Rules::of(&g.engine.data).tasks {
            let old = o.tasks.get(&t.id);
            if old.is_some_and(|s| s.done.is_some()) { continue; }
            let mut step = match old {
                Some(s) => s.clone(),
                None if t.when.iter().all(|x| f.holds(x, &BTreeMap::new()) == Some(true)) => {
                    let was = t.done.iter().chain(&t.hold).filter_map(|x| match &x.2 { Side::Fact(k) => k.strip_prefix("was:"), Side::Number(_) => None }).filter_map(|k| Some((k.to_string(), f.get(k)?))).collect();
                    Step { since: now, done: None, was }
                }
                None => continue,
            };
            if t.done.iter().any(|x| f.holds(x, &step.was) == Some(true)) { step.done = Some(now); }
            fresh.push((t.id.clone(), step));
        }
    }
    o.tasks.extend(fresh);
}

pub fn read(g: &Game, v: Viewer, c: CountryId, o: &mut Office, lang: &str) -> Value {
    look(g, o);
    let rule = Rules::of(&g.engine.data);
    let desk = Desk { g, v, lang, months: 12 };
    let f = Facts::new(g, c, o);
    let list: Vec<Value> = rule.tasks.iter().filter_map(|t| {
        let s = o.tasks.get(&t.id)?;
        let facts: Vec<Value> = t.facts.iter().filter_map(|k| { let x = g.engine.data.concepts.find(k)?.1; Some(json!({"topic": k, "name": desk.title(k)?, "value": f.figure(k)?, "unit": x.unit, "good": x.good})) }).collect();
        let held: Vec<bool> = t.hold.iter().filter_map(|x| f.holds(x, &s.was)).collect();
        Some(json!({"id": t.id, "title": desk.t(&format!("guide.task.{}", t.id)), "about": desk.t(&format!("guide.task.{}.about", t.id)), "how": desk.t(&format!("guide.task.{}.how", t.id)), "since": s.since, "done": s.done, "holds": if held.is_empty() { Value::Null } else { json!(held.iter().all(|x| *x)) },
            "facts": facts, "look": t.look.iter().filter_map(|p| p.split_once('/')).map(|(panel, tab)| json!({"panel": panel, "tab": tab})).collect::<Vec<_>>(), "do": t.levers.iter().filter_map(|l| desk.lever(l, "")).collect::<Vec<_>>()}))
    }).collect();
    json!({"shown": rule.shown, "money": desk.money(c), "done": list.iter().filter(|x| !x["done"].is_null()).count(), "tasks": list})
}
