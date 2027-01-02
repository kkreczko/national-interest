use crate::{data::GameData, laws::LawOp, model::Country};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Bargain { pub comply: f64, pub wild: f64, pub lever: f64, pub premium: f64, pub idle: [f64; 2] }
impl Bargain {
    pub fn of(d: &GameData) -> &'static Bargain { d.table(|d| serde_json::from_value(d.extra("society/strikes.json").expect("data/society/strikes.json")).expect("data/society/strikes.json")) }
    pub fn held(&self, c: &Country) -> f64 {
        let police = c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.3) } else { 1.0 });
        c.measures.iter().filter_map(|m| match &m.op { LawOp::Ban { subject, on: true, penalty, enforcement, .. } if subject == "strikes" => Some(self.comply + (1.0 - self.comply) * (enforcement * (0.45 + 0.55 * penalty.weight()) * police).clamp(0.0, 1.0)), _ => None }).fold(0.0, f64::max)
    }
    pub fn lost(&self, strikes: f64) -> f64 { self.idle[0] * strikes.clamp(0.0, 1.0).powf(self.idle[1]) }
    pub fn clout(&self, c: &Country, rights: f64) -> f64 { rights * (1.0 - self.lever * self.held(c)) }
    pub fn will(&self, grievance: f64, unions: f64, nerve: f64, held: f64) -> f64 { (grievance * (0.25 + unions) * (1.0 - held) + (grievance - self.wild).max(0.0) * 0.25 * held) * nerve }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_ban_stops_called_strikes_and_leaves_wildcat_ones_under_strong_grievance() {
        let b = Bargain { comply: 0.5, wild: 0.35, lever: 0.5, premium: 0.08, idle: [0.06, 1.5] };
        for g in [0.05, 0.3, 0.6, 1.2] { assert!(b.will(g, 0.5, 1.0, 0.7) < b.will(g, 0.5, 1.0, 0.0), "{g}"); }
        assert_eq!(b.will(0.3, 0.5, 1.0, 1.0), 0.0);
        assert!(b.will(1.2, 0.5, 1.0, 1.0) > 0.1);
        assert!((b.will(0.4, 0.5, 0.8, 0.0) - 0.4 * 0.75 * 0.8).abs() < 1e-12);
    }
}
