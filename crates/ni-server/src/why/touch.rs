use super::{Links, Reader, gather, priced, sides};
use crate::{cards::Desk, game::Game};
use ni_core::{prelude::*, why::REST};
use ni_economy::{goods, stat::Stat};
use std::collections::BTreeSet;

const SHOWN: usize = 8;
const FAINT: f64 = 0.01;

struct Hit { of: String, weight: f64, body: Value }

impl Reader<'_> {
    fn door(&self, topic: &str) -> Value {
        let Some((_, c, item)) = self.d().concepts.find(topic) else { return Value::Null };
        if c.panel.is_empty() { return Value::Null; }
        let mut v = json!({"panel": c.panel, "tab": c.tab});
        for (kind, key) in [("good.", "good"), ("industry.", "industry")] { if c.item.starts_with(kind) && !item.is_empty() { v[key] = json!(item.split(':').next()); } }
        v
    }
    fn hit(&self, trail: &str, value: f64, share: f64, unit: &str, good: i32) -> Hit {
        let topic = self.topic(trail);
        let door = topic.as_deref().map_or(Value::Null, |t| self.door(t));
        Hit { of: trail.into(), weight: share, body: json!({"figure": trail, "topic": topic, "name": self.title(trail), "value": value, "share": share, "unit": unit, "good": good, "open": door}) }
    }
    fn recorded(&self, aims: &BTreeSet<String>, months: usize, out: &mut Vec<Hit>) {
        let good = aims.iter().any(|t| priced(t).is_some());
        for (name, t) in &self.co().why.trails {
            if name.contains(':') || aims.contains(name) || name.starts_with("supply.") || good && priced(name).is_some() { continue; }
            let Some(x) = t.change(months) else { continue };
            let parts = gather(&x);
            let whole: f64 = parts.iter().filter(|p| p.key != REST).map(|p| p.value.abs()).sum();
            let value: f64 = parts.iter().filter(|p| self.next(name, &p.key, months).is_some_and(|n| aims.contains(&n))).map(|p| p.value).sum();
            if whole <= 0.0 || value.abs() < FAINT * whole { continue; }
            let (unit, good) = self.unit(name);
            out.push(self.hit(name, value * self.scale(name, &x), value.abs() / whole, &unit, good));
        }
        let c = self.co();
        for id in c.explain.topics().filter(|id| !self.k.figures.contains_key(*id)) {
            let Some((_, x, _)) = self.d().concepts.find(id).filter(|x| x.1.kind == "metric" && (!x.1.secret && !x.1.inside || self.desk.v.sees(self.c))) else { continue };
            let Some(name) = self.desk.title(id) else { continue };
            let all = c.explain.sum(id, months);
            let whole: f64 = all.iter().map(|p| p.value.abs()).sum();
            let value: f64 = all.iter().filter(|p| aims.contains(&p.key) || self.k.links.get(&p.key).is_some_and(|t| aims.contains(t))).map(|p| p.value).sum();
            if whole <= 0.0 || value.abs() < FAINT * whole { continue; }
            out.push(Hit { of: id.into(), weight: value.abs() / whole, body: json!({"figure": null, "topic": id, "name": name, "value": value, "share": value.abs() / whole, "unit": x.unit, "good": x.good, "open": self.door(id)}) });
        }
    }
    fn built(&self, g: usize, months: usize) -> Vec<Value> {
        goods::touches(&self.st, self.d(), self.co(), g, months).into_iter().take(SHOWN).map(|t| {
            let id = &self.d().goods[t.good].id;
            let topic = format!("good.price/{id}");
            json!({"figure": format!("good.{id}"), "topic": topic, "name": self.t(&format!("good.{id}")), "value": t.push, "share": t.share, "unit": "signed", "good": -1, "open": self.door(&topic)})
        }).collect()
    }
    pub(super) fn touched(&self, topic: &str, trail: Option<&str>, months: usize) -> Value {
        let mut aims: BTreeSet<String> = BTreeSet::from([topic.to_string()]);
        aims.extend(trail.map(|t| t.split(':').next().unwrap_or(t).to_string()));
        let good = trail.and_then(priced).or_else(|| topic.strip_prefix("good.").and_then(|t| t.split_once('/')).map(|t| t.1.split(':').next().unwrap_or(t.1))).and_then(|id| self.d().find_good(id)).map(|g| g.i()).filter(|g| !self.st.illegal[*g]);
        if let Some(g) = good { let id = &self.d().goods[g].id; aims.insert(format!("good.{id}")); aims.insert(format!("shop.{id}")); }
        let mut out = vec![];
        self.recorded(&aims, months, &mut out);
        out.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.of.cmp(&b.of)));
        json!({"months": months, "money": self.desk.money(self.c), "moved": out.into_iter().take(SHOWN).map(|h| h.body).collect::<Vec<_>>(), "builds": good.map_or(vec![], |g| self.built(g, months))})
    }
}

pub fn touches(g: &Game, v: Viewer, lang: &str, c: CountryId, topic: &str, months: usize) -> Value {
    let k = Links::of(&g.engine.data);
    let r = Reader { desk: Desk { g, v, lang, months }, c, k, st: Stat::new(&g.engine.data) };
    let side = sides(k, &g.engine.world, c, topic).first().map(|s| s.trail.clone());
    r.touched(topic, side.as_deref(), months)
}
