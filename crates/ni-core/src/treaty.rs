use crate::{data::GameData, ids::CountryId, laws::LawOp, model::{Country, Date, World}};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way { #[default] Any, Up, Down }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Handed { pub what: String, pub articles: String, pub policy: String, pub op: String, pub subject: String, pub way: Way, pub free: Vec<String>, pub save: Vec<String>, pub currency: String }

#[derive(Clone, Debug, Deserialize)]
pub struct Union { pub act: String, pub matters: Vec<Handed> }

#[derive(Deserialize)]
struct Book { unions: BTreeMap<String, Union> }

pub fn unions(data: &GameData) -> &'static BTreeMap<String, Union> {
    data.table(|d| serde_json::from_value::<Book>(d.extra("politics/treaties.json").expect("data/politics/treaties.json is missing")).expect("data/politics/treaties.json does not hold every rule").unions)
}

impl Handed {
    fn covers(&self, data: &GameData, c: &Country, date: Date, op: &LawOp) -> bool {
        if !self.currency.is_empty() && c.currency.code != self.currency { return false; }
        if self.save.iter().any(|k| c.econ.x.quiet.iter().any(|q| q.0 == *k && q.1 > date)) { return false; }
        match op {
            LawOp::SetPolicy { policy, value } if *policy == self.policy => data.find_policy(policy).is_some_and(|p| {
                let (now, d) = (c.enacted(data, p), &data.policies[p.i()]);
                let same = (d.max - d.min) * 1e-6;
                match self.way { Way::Any => (value - now).abs() > same, Way::Up => value - now > same, Way::Down => now - value > same }
            }),
            LawOp::Tariff { country, good, rate } if self.op == "tariff" => *rate > 0.0 || !c.measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: a, good: b, .. } if a == country && b == good)),
            LawOp::ExportBan { good, on: true } if self.op == "export_ban" => !self.free.contains(good),
            LawOp::Ban { subject, on: true, .. } if self.op == "ban" => *subject == self.subject,
            LawOp::Levy { base, rate, amount, .. } if self.op == "levy" => *base == self.subject && (*rate > 0.0 || *amount > 0.0),
            _ => false,
        }
    }
}

pub fn bar(data: &GameData, c: &Country, date: Date, op: &LawOp) -> Option<(&'static Union, &'static Handed)> {
    unions(data).iter().filter(|(k, _)| c.in_bloc(k)).find_map(|(_, u)| u.matters.iter().find(|h| h.covers(data, c, date, op)).map(|h| (u, h)))
}
pub fn barred(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> bool { ops.iter().any(|o| bar(data, w.country(c), w.date, o).is_some()) }

pub fn reason(what: &str) -> &'static str {
    match what {
        "tariff" => "the customs tariff is set by the customs union, not by its member",
        "exports" => "exports are free and only the customs union may restrict them",
        "capital" => "a member may not restrict movements of money and capital",
        "bank" => "a member may not weaken the independence of its central bank",
        "money" => "monetary policy belongs to the central bank of the common currency",
        _ => "this matter belongs to the union, not to its member",
    }
}
pub fn allowed(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Result<(), String> {
    match ops.iter().find_map(|o| bar(data, w.country(c), w.date, o)) {
        Some((u, h)) => Err(format!("{} ({}, art. {}); the state would have to leave the union first", reason(&h.what), u.act, h.articles)),
        None => Ok(()),
    }
}
