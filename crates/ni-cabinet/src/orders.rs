use crate::levers;
use ni_core::prelude::*;

pub struct Preset { pub id: &'static str, pub lever: &'static str, pub bound: Bound, pub value: f64, pub field: &'static str }
const fn p(id: &'static str, lever: &'static str, bound: Bound, value: f64, field: &'static str) -> Preset { Preset { id, lever, bound, value, field } }
pub const PRESETS: [Preset; 16] = [
    p("no_new_taxes", "domain:tax", Bound::NoRise, 0.0, "finance"),
    p("no_welfare_cuts", "domain:welfare", Bound::NoCut, 0.0, "economy"),
    p("deficit_cap", "deficit", Bound::Ceiling, 0.03, "finance"),
    p("no_printing", "action:economy.print_money", Bound::Forbid, 0.0, "bank"),
    p("no_sell_off", "op:privatize", Bound::Forbid, 0.0, "finance"),
    p("ask_unions", "domain:labor", Bound::Ask, 0.0, "economy"),
    p("ask_rights", "domain:rights", Bound::Ask, 0.0, "interior"),
    p("no_decrees", "action:politics.decree", Bound::Forbid, 0.0, "chamber"),
    p("defence_floor", "policy:spend_military", Bound::Floor, 0.02, "defence"),
    p("no_arms_abroad", "action:nations.arms", Bound::Forbid, 0.0, "defence"),
    p("no_new_sanctions", "action:nations.sanction", Bound::Forbid, 0.0, "foreign"),
    p("ask_treaties", "action:nations.treaty", Bound::Ask, 0.0, "foreign"),
    p("health_floor", "policy:spend_health", Bound::NoCut, 0.0, "health"),
    p("schools_floor", "policy:spend_education", Bound::NoCut, 0.0, "education"),
    p("no_dirty_work", "action:people.*", Bound::Forbid, 0.0, "services"),
    p("no_force", "op:force", Bound::Forbid, 0.0, "interior"),
];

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
