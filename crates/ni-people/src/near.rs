use crate::attitude::at_war;
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Near { Own, Enemy, Ally, Neighbour, World }
impl Near {
    pub fn id(self) -> &'static str { match self { Near::Own => "own", Near::Enemy => "enemy", Near::Ally => "ally", Near::Neighbour => "neighbour", Near::World => "world" } }
    pub fn concerns(self) -> bool { self != Near::World }
}

pub struct Circle { of: CountryId, near: BTreeMap<CountryId, Near> }
impl Circle {
    pub fn of(w: &World, c: CountryId) -> Circle {
        let borders = w.neighbours(c);
        let near = w.country_ids().filter(|x| *x != c).filter_map(|x| {
            let n = if hostile(w, c, x) { Near::Enemy } else if [TreatyKind::Alliance, TreatyKind::DefensePact].into_iter().any(|k| w.diplomacy.treaty(c, x, k)) { Near::Ally } else if borders.contains(&x) { Near::Neighbour } else { return None };
            Some((x, n))
        }).collect();
        Circle { of: c, near }
    }
    pub fn state(&self, x: CountryId) -> Near { if x == self.of { Near::Own } else { self.near.get(&x).copied().unwrap_or(Near::World) } }
    pub fn event(&self, e: &Event) -> Near { e.countries.iter().map(|x| self.state(*x)).min().unwrap_or(Near::World) }
}

fn hostile(w: &World, a: CountryId, b: CountryId) -> bool {
    let bars = |x: CountryId, y: CountryId| w.orgs.regimes.iter().all(|r| r.target != y || r.ended.is_some()) && w.country(x).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, on: true, .. } if *country == w.country(y).iso3));
    at_war(w, a, b) || bars(a, b) || bars(b, a)
        || w.diplomacy.threats.iter().any(|t| !t.resolved && (t.from == a && t.to == b || t.from == b && t.to == a))
        || w.conflict.disputes.iter().any(|q| q.kind != "backing" && (q.by == a && q.holder == b || q.by == b && q.holder == a))
}
