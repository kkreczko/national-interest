use crate::{data::GameData, laws::LawOp, model::Country};
use serde::Deserialize;

pub const RICH: [f64; 10] = [0.9, 0.7, 0.6, 1.6, 2.2, 1.0, 2.6, 0.1, 0.4, 0.05];

#[derive(Clone, Debug, Deserialize)]
pub struct Wealth { pub ratio: f64, pub top: f64, pub alpha: f64, pub floor: f64, pub erosion: f64, pub leave: f64, pub months: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Incomes { pub personal: f64, pub floor: f64, pub elasticity: f64, pub leave: f64, pub months: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Tails { pub reach: f64, pub wealth: Wealth, pub incomes: Incomes }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Base { pub money: f64, pub people: f64, pub alpha: f64 }

impl Tails {
    pub fn load(d: &GameData) -> Self { serde_json::from_value(d.extra("economy/tails.json").expect("data/economy/tails.json")).expect("data/economy/tails.json") }
    pub fn of(d: &GameData) -> &'static Tails { d.table(Tails::load) }

    pub fn wealth(&self, gdp: f64, people: f64, floor: f64) -> Base {
        let (w, n) = (&self.wealth, people.max(1e-9));
        let all = w.ratio * gdp * 1000.0;
        let edge = w.top * all / (self.reach * n) * (w.alpha - 1.0) / w.alpha;
        let above = |t: f64| self.reach * n * edge.powf(w.alpha) * t.powf(1.0 - w.alpha) / (w.alpha - 1.0);
        let money = if floor >= edge { above(floor) } else { all + (above(edge) - all) * floor / edge };
        let share = if floor >= edge { self.reach * (edge / floor).powf(w.alpha) } else { 1.0 - (1.0 - self.reach) * floor / edge };
        Base { money: money / 1000.0, people: share, alpha: w.alpha }
    }
    pub fn incomes(&self, gdp: f64, people: f64, gini: f64, floor: f64) -> Base {
        let n = people.max(1e-9);
        let alpha = 0.5 * (1.0 + 1.0 / gini.clamp(0.15, 0.75));
        let mean = self.incomes.personal * gdp * 1000.0 / n;
        let least = mean * (alpha - 1.0) / alpha;
        let money = if floor >= least { n * least.powf(alpha) * floor.powf(1.0 - alpha) / (alpha - 1.0) } else { n * (mean - floor) };
        Base { money: money / 1000.0, people: (least / floor.max(least)).powf(alpha), alpha }
    }
    pub fn wealth_floor(&self, c: &Country, gdp: f64, people: f64) -> f64 { named(c, "wealth").map(|x| x.1).filter(|x| *x > 0.0).unwrap_or(self.wealth.floor * gdp * 1000.0 / people.max(1e-9)) }
    pub fn wealth_planned(&self, c: &Country, gdp: f64, people: f64, ops: &[LawOp]) -> f64 {
        let asked = ops.iter().rev().find_map(|o| match o { LawOp::Levy { base, rate, above, .. } if base == "wealth" && *rate > 0.0 => Some(*above), _ => None });
        match asked { Some(x) if x > 0.0 => x, Some(_) => self.wealth.floor * gdp * 1000.0 / people.max(1e-9), None => self.wealth_floor(c, gdp, people) }
    }
    pub fn wealth_yield(&self, gdp: f64, people: f64, rate: f64, floor: f64) -> f64 { rate * self.wealth(gdp, people, floor).money * (1.0 - self.wealth_lost(rate)) }
    pub fn income_floor(&self, asked: f64, gdp: f64, people: f64) -> f64 { if asked > 0.0 { asked } else { self.incomes.floor * self.incomes.personal * gdp * 1000.0 / people.max(1e-9) } }
    pub fn wealth_lost(&self, rate: f64) -> f64 { 1.0 - (-self.wealth.erosion * rate.max(0.0)).exp() }
    pub fn income_lost(&self, rate: f64, usual: f64, alpha: f64) -> f64 { if rate <= usual { 0.0 } else { 1.0 - ((1.0 - rate.min(0.99)) / (1.0 - usual.min(0.98))).powf(self.incomes.elasticity * alpha) } }
}
pub fn named(c: &Country, base: &str) -> Option<(f64, f64)> { c.measures.iter().find_map(|m| match &m.op { LawOp::Levy { base: b, rate, above, .. } if b == base && *rate > 0.0 => Some((*rate, *above)), _ => None }) }

#[cfg(test)]
mod tests {
    use super::*;
    fn tails() -> Tails { Tails::load(&GameData::load(&GameData::locate()).expect("game data")) }
    #[test]
    fn a_higher_threshold_leaves_fewer_people_and_less_money() {
        let t = tails();
        for floors in [[0.0, 20e3], [20e3, 100e3], [100e3, 500e3], [500e3, 5e6], [5e6, 5e8]] {
            let (a, b) = (t.wealth(7e5, 3e4, floors[0]), t.wealth(7e5, 3e4, floors[1]));
            assert!(a.money > b.money && a.people > b.people && b.money > 0.0 && b.people < 1.0, "{a:?} {b:?}");
            let (a, b) = (t.incomes(7e5, 3e4, 0.3, floors[0]), t.incomes(7e5, 3e4, 0.3, floors[1]));
            assert!(a.money > b.money && a.people >= b.people && b.money > 0.0, "{a:?} {b:?}");
        }
        assert!((t.wealth(7e5, 3e4, 0.0).money - 4.0 * 7e5).abs() < 1.0);
    }
    #[test]
    fn an_unequal_country_has_more_income_at_the_top() {
        let t = tails();
        assert!(t.incomes(7e5, 3e4, 0.5, 2e5).money > 2.0 * t.incomes(7e5, 3e4, 0.28, 2e5).money);
    }
    #[test]
    fn a_rate_drives_part_of_the_base_away() {
        let t = tails();
        assert!((t.wealth_lost(0.01) - 0.12).abs() < 0.01 && t.wealth_lost(0.0) == 0.0);
        assert!(t.income_lost(0.3, 0.32, 2.0) == 0.0 && t.income_lost(0.9, 0.32, 2.0) > t.income_lost(0.5, 0.32, 2.0));
    }
}
