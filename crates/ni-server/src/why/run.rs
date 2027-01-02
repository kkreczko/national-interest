use super::{Change, Links, Part, Reader, allowed, gather, sides};
use crate::{cards::Desk, game::Game};
use ni_core::{prelude::*, why::REST};
use ni_economy::stat::Stat;
use std::collections::BTreeSet;

const FAR: usize = 8;

struct Run { trails: Vec<String>, body: Value }

impl Reader<'_> {
    fn figure(&self, trail: &str, x: &Change, share: Option<f64>) -> Value {
        let (k, (unit, good)) = (self.scale(trail, x), self.unit(trail));
        json!({"figure": trail, "topic": self.topic(trail), "name": self.title(trail), "from": x.from * k, "to": x.to * k, "unit": unit, "good": good, "share": share})
    }
    fn run(&self, trail: &str, months: usize) -> Option<Run> {
        let (mut at, mut share) = (trail.to_string(), None);
        let (mut trails, mut steps, mut root) = (vec![], vec![], Value::Null);
        while trails.len() < FAR {
            let Some(x) = self.trail(&at).and_then(|t| t.change(months)).filter(|x| x.to != x.from) else { break };
            let parts = gather(&x);
            steps.push(self.figure(&at, &x, share));
            trails.push(at.clone());
            let whole: f64 = parts.iter().map(|p| p.value.abs()).sum();
            let pushes = |p: &&Part| p.key != REST && p.value * (x.to - x.from) > 0.0;
            let Some(p) = parts.iter().filter(pushes).max_by(|a, b| a.value.abs().total_cmp(&b.value.abs())) else { break };
            let part = p.value.abs() / whole;
            match self.next(&at, &p.key, months).filter(|n| !trails.contains(n) && self.trail(n).and_then(|t| t.change(months)).is_some_and(|c| c.to != c.from)) {
                Some(n) => (at, share) = (n, Some(part)),
                None => {
                    let cause = self.roots(&at, p, x.since.unwrap_or(self.w().date)).into_iter().next();
                    root = json!({"name": self.word(&p.key), "share": part, "cause": cause.as_ref().map(|c| c["text"].clone()), "date": cause.as_ref().map(|c| c["date"].clone())});
                    break;
                }
            }
        }
        steps.reverse();
        (trails.len() > 1).then(|| Run { trails, body: json!({"steps": steps, "root": root}) })
    }
}

pub fn runs(g: &Game, v: Viewer, lang: &str, c: CountryId, months: usize, topics: &[String], most: usize) -> Vec<Value> {
    let k = Links::of(&g.engine.data);
    let r = Reader { desk: Desk { g, v, lang, months }, c, k, st: Stat::new(&g.engine.data) };
    let mut list: Vec<Run> = topics.iter().filter(|t| allowed(g, v, c, t)).filter_map(|t| r.run(&sides(k, &g.engine.world, c, t).first()?.trail, months)).collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.trails.len()));
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = vec![];
    for x in list {
        if out.len() == most { break; }
        if x.trails.iter().any(|t| seen.contains(t)) { continue; }
        seen.extend(x.trails);
        out.push(x.body);
    }
    out
}
