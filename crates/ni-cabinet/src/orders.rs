use crate::{levers, rules::Rules};
use ni_core::prelude::*;

pub struct Preset { pub id: &'static str, pub lever: &'static str, pub bound: Bound, pub field: &'static str }
const fn p(id: &'static str, lever: &'static str, bound: Bound, field: &'static str) -> Preset { Preset { id, lever, bound, field } }
pub const PRESETS: [Preset; 16] = [
    p("no_new_taxes", "domain:tax", Bound::NoRise, "finance"),
    p("no_welfare_cuts", "domain:welfare", Bound::NoCut, "economy"),
    p("deficit_cap", "deficit", Bound::Ceiling, "finance"),
    p("no_printing", "action:economy.print_money", Bound::Forbid, "bank"),
    p("no_sell_off", "op:privatize", Bound::Forbid, "finance"),
    p("ask_unions", "domain:labor", Bound::Ask, "economy"),
    p("ask_rights", "domain:rights", Bound::Ask, "interior"),
    p("no_decrees", "action:politics.decree", Bound::Forbid, "chamber"),
    p("defence_floor", "policy:spend_military", Bound::Floor, "defence"),
    p("no_arms_abroad", "action:nations.arms", Bound::Forbid, "defence"),
    p("no_new_sanctions", "action:nations.sanction", Bound::Forbid, "foreign"),
    p("ask_treaties", "action:nations.treaty", Bound::Ask, "foreign"),
    p("health_floor", "policy:spend_health", Bound::NoCut, "health"),
    p("schools_floor", "policy:spend_education", Bound::NoCut, "education"),
    p("no_dirty_work", "action:people.*", Bound::Forbid, "services"),
    p("no_force", "op:force", Bound::Forbid, "interior"),
];

pub fn level(rule: &Rules, id: &str) -> f64 { match id { "deficit_cap" => rule.orders.deficit_cap, "defence_floor" => rule.orders.defence_floor, _ => 0.0 } }
fn levy(ops: &[LawOp]) -> bool { ops.iter().any(|x| matches!(x, LawOp::Levy { rate, amount, .. } if *rate > 0.0 || *amount > 0.0)) }
fn acts(lever: &str, action: &str) -> bool { lever.strip_prefix("action:").is_some_and(|a| a.strip_suffix('*').map_or(a == action, |head| action.starts_with(head))) }

pub fn check(co: &Country, data: &GameData, action: &str, params: &Value, ops: &[LawOp], keys: &[String]) -> (Option<u32>, Option<u32>) {
    let (mut stop, mut ask) = (None, None);
    for o in &co.politics.cabinet.orders {
        let changes = ni_politics::laws::changes(co, data, ops);
        let within = |id: PolicyId| { let d = &data.policies[id.i()]; o.lever.strip_prefix("domain:").map_or_else(|| o.lever.strip_prefix("policy:") == Some(d.id.as_str()), |x| x == d.domain) };
        let hit = acts(&o.lever, action) || levers::touches(keys, &o.lever) || changes.iter().any(|x| within(x.0)) || o.lever == "domain:tax" && levy(ops) || match o.lever.as_str() {
            "op:privatize" => ops.iter().any(|x| matches!(x, LawOp::Privatize { .. }) || matches!(x, LawOp::Institution { provider: Some(Provider::Firms), .. })),
            "op:force" => action == "society.calm" && params["method"] == "force" || matches!(action, "politics.force_region" | "politics.purge"),
            _ => false,
        };
        if !hit { continue; }
        let broken = match o.bound {
            Bound::Forbid => true,
            Bound::Ask => { ask = Some(o.id); false }
            Bound::NoRise => changes.iter().any(|x| within(x.0) && x.2 > x.1 + 1e-9) || o.lever == "domain:tax" && levy(ops),
            Bound::NoCut => changes.iter().any(|x| within(x.0) && x.2 < x.1 - 1e-9),
            Bound::Floor => changes.iter().any(|x| within(x.0) && x.2 < o.value - 1e-9 && x.2 < x.1),
            Bound::Ceiling => changes.iter().any(|x| within(x.0) && x.2 > o.value + 1e-9 && x.2 > x.1),
        };
        if broken { stop = Some(o.id); }
    }
    (stop, ask)
}

pub fn levy_free(co: &Country) -> bool { !co.politics.cabinet.orders.iter().any(|o| o.lever == "domain:tax" && o.bound == Bound::NoRise) }
