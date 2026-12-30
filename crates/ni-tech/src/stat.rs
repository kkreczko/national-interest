use crate::{overrun::Spread, rules::Rules};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const N: usize = TECH_FIELDS.len();
pub const MILITARY: std::ops::Range<usize> = 9..N;
pub fn field(k: &str) -> Option<usize> { TECH_FIELDS.iter().position(|x| *x == k) }
type Weights = Vec<(usize, f64)>;

#[derive(Clone, Debug)]
pub struct Break { pub id: String, pub year: i32, pub first: Option<CountryId>, pub kind: String, pub lag: Option<f64>, pub needs: Weights, pub after: Vec<String>, pub cost: f64, pub months: f64, pub risk: f64, pub effects: Vec<(String, f64)>, pub prestige: f64, pub holders: Vec<(CountryId, i32)>, pub secret: bool, pub overrun: Spread }
#[derive(Clone, Debug)]
pub struct Mega { pub id: String, pub cost: f64, pub months: f64, pub risk: f64, pub needs: Weights, pub boost: Weights, pub effects: Vec<(String, f64)>, pub prestige: f64, pub overrun: Spread }
#[derive(Clone, Debug)]
pub struct Race { pub id: String, pub opens: i32, pub stages: Vec<String> }
#[derive(Clone, Debug, Default)]
pub struct Trade { pub mix: Weights, pub research: f64, pub gain: f64 }

pub struct Stat {
    pub breaks: Vec<Break>, pub megas: Vec<Mega>, pub races: Vec<Race>, pub trades: Vec<Trade>, pub keys: Vec<String>,
    pub gap: BTreeMap<CountryId, [f64; N]>, pub past: BTreeMap<CountryId, Vec<(f64, f64)>>,
    pub p: Policies, pub tech_goods: Vec<GoodId>, pub r: Rules,
}
pub struct Policies { pub research: PolicyId, pub hightech: PolicyId, pub military: PolicyId, pub controls: PolicyId, pub foreign: PolicyId, pub anticorruption: PolicyId, pub regulation: PolicyId, pub engineering: PolicyId, pub cyber: PolicyId }

pub const TECH_GOODS: [&str; 11] = ["semiconductors", "advanced_chips", "chip_equipment", "computers", "telecom_equipment", "instruments", "robots", "machinery", "aircraft", "electrical_equipment", "advanced_weapons"];

fn weights(v: &Value) -> Weights { v.as_object().into_iter().flatten().filter_map(|(k, x)| Some((field(k)?, x.as_f64()?))).collect() }
fn pairs(v: &Value) -> Vec<(String, f64)> { v.as_object().into_iter().flatten().filter_map(|(k, x)| Some((k.clone(), x.as_f64()?))).collect() }

impl Stat {
    pub fn load(d: &GameData) -> Stat {
        let file = |k: &str| d.extra(&format!("tech/{k}.json")).unwrap_or_else(|| panic!("missing file tech/{k}.json"));
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let words = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>();
        let num = |v: &Value| v.as_f64().unwrap_or(0.0);
        let r = Rules::load(d);
        let spreads: BTreeMap<&str, Spread> = r.act.overrun.iter().map(|(k, x)| (k.as_str(), Spread::fit(*x))).collect();
        let spread = |class: &str| *spreads.get(class).unwrap_or_else(|| panic!("act.overrun has no class {class}"));
        let of_field = |needs: &Value| r.act.overrun_field.iter().find(|x| needs.get(&x[0]).is_some()).map_or(&r.act.overrun_other, |x| &x[1]);
        let of_project = |id: &str| r.act.overrun_project.get(id).unwrap_or_else(|| panic!("act.overrun_project has no {id}"));
        let breaks: Vec<Break> = list(&file("breakthroughs")).iter().map(|x| Break {
            id: text(&x["id"]), year: num(&x["year"]) as i32, first: x["first"].as_str().and_then(|k| d.find_country(k)), kind: text(&x["kind"]), lag: x["lag"].as_f64(), needs: weights(&x["needs"]), after: words(&x["after"]),
            cost: num(&x["cost"]) * 1000.0, months: num(&x["months"]), risk: num(&x["risk"]), effects: pairs(&x["effects"]), prestige: num(&x["prestige"]),
            holders: x["holders"].as_object().into_iter().flatten().filter_map(|(k, y)| Some((d.find_country(k)?, y.as_i64()? as i32))).collect(), secret: x["secret"].as_bool().unwrap_or(false),
            overrun: spread(of_field(&x["needs"])),
        }).collect();
        let megas = list(&file("megaprojects")).iter().map(|x| Mega { id: text(&x["id"]), cost: num(&x["cost"]) * 1000.0, months: num(&x["months"]), risk: num(&x["risk"]), needs: weights(&x["needs"]), boost: weights(&x["boost"]), effects: pairs(&x["effects"]), prestige: num(&x["prestige"]), overrun: spread(of_project(&text(&x["id"]))) }).collect();
        let races = list(&file("races")).iter().map(|x| Race { id: text(&x["id"]), opens: num(&x["opens"]) as i32, stages: words(&x["stages"]) }).collect();
        let trades = { let f = file("industries"); d.industries.iter().map(|i| { let x = &f[&i.id]; Trade { mix: weights(&x["mix"]), research: num(&x["research"]), gain: num(&x["gain"]) } }).collect() };
        let l = file("levels");
        let order: Vec<Option<usize>> = words(&l["fields"]).iter().map(|k| field(k)).collect();
        let gap = l["gap"].as_object().into_iter().flatten().filter_map(|(k, v)| { let mut a = [0.0; N]; for (i, x) in order.iter().zip(v.as_array()?) { if let Some(i) = i { a[*i] = num(x); } } Some((d.find_country(k)?, a)) }).collect();
        let past = l["past"].as_object().into_iter().flatten().filter_map(|(k, v)| { let mut a: Vec<(f64, f64)> = v.as_object()?.iter().filter_map(|(y, x)| Some((y.parse().ok()?, x.as_f64()?))).collect(); a.push((ni_core::genesis::START_YEAR as f64, 0.0)); a.sort_by(|a, b| a.0.total_cmp(&b.0)); Some((d.find_country(k)?, a)) }).collect();
        let p = Policies { research: d.policy("spend_research"), hightech: d.policy("subsidy_hightech"), military: d.policy("spend_military"), controls: d.policy("export_controls"), foreign: d.policy("foreign_ownership"), anticorruption: d.policy("anticorruption"), regulation: d.policy("business_regulation"), engineering: d.policy("engineering_focus"), cyber: d.policy("cyber_defense") };
        Stat { breaks, megas, races, trades, keys: d.industries.iter().map(|i| format!("industry.{}", i.id)).collect(), gap, past, p, tech_goods: TECH_GOODS.iter().filter_map(|k| d.find_good(k)).collect(), r }
    }
    pub fn find(&self, id: &str) -> Option<&Break> { self.breaks.iter().find(|b| b.id == id) }
    pub fn mega(&self, id: &str) -> Option<&Mega> { self.megas.iter().find(|m| m.id == id) }
    pub fn overrun(&self, id: &str, mega: bool) -> Option<Spread> { if mega { self.mega(id).map(|m| m.overrun) } else { self.find(id).map(|b| b.overrun) } }
    pub fn race_of(&self, id: &str) -> Option<&Race> { self.races.iter().find(|r| r.stages.iter().any(|s| s == id)) }
}
