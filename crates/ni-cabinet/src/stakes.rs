use crate::{fields, rules::rules};
use ni_core::prelude::*;


#[derive(Default)]
pub struct Stake { pub why: Vec<String>, pub grave: bool, pub sole: bool, pub never: bool }

pub fn judge(w: &World, data: &GameData, c: CountryId, who: Option<PersonId>, action: &str, params: &Value, p: &Preview) -> Stake {
    let rule = rules(data);
    let co = w.country(c);
    let gdp = co.econ.m.gdp.max(1e-9);
    let text = |k: &str| params[k].as_str().unwrap_or_default();
    let ops = fields::ops_in(params);
    let mut s = Stake::default();
    s.never = match action {
        "nations.war" | "nations.join_war" | "nations.nuclear_test" | "nations.nuclear_strike" | "nations.nuclear_program" | "nations.cede" | "nations.swap_land" | "nations.unify" | "nations.release_region" | "nations.referendum" | "nations.follow_through"
        | "politics.rig" | "politics.early_election" | "politics.emergency" | "politics.purge" | "people.assassinate" | "people.support_coup" | "people.kidnap" | "military.annex" | "military.release" => true,
        "conflict.clash" => true,
        "conflict.offer" => text("terms") == "independence",
        "nations.crisis" => text("step") != "refuse",
        "nations.demand" => matches!(text("means"), "war" | "nuclear"),
        "nations.peace" => matches!(text("terms"), "cession" | "capitulation"),
        "military.escalate" => ["test", "tactical", "counterforce", "cities"].contains(&text("rung")),
        _ => ops.iter().any(|o| matches!(o, LawOp::ChangeRegime { .. } | LawOp::TermLength { .. } | LawOp::BanParty { .. })),
    };
    let letter = params["offer"].as_f64().and_then(|n| w.diplomacy.offers.iter().find(|o| o.id == n as u32)).is_some_and(|o| match &o.what { OfferKind::Treaty { treaty, .. } => matches!(treaty, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::CustomsUnion | TreatyKind::BasingRights), OfferKind::Contract { .. } => false, _ => true });
    s.sole = s.never || matches!(action, "nations.peace" | "nations.answer" | "nations.bloc" | "politics.dismiss" | "politics.coalition" | "politics.inquiry_testify" | "politics.inquiry_answer" | "economy.currency_regime" | "economy.redenominate" | "economy.deposit_freeze" | "nations.surrender_suspect" | "nations.fund_program")
        || action == "conflict.offer" && text("terms") != "ceasefire" || action == "conflict.troops" && params["men"].as_f64().is_some_and(|n| n > 0.0)
        || action == "nations.mobilize" && text("level") == "full" || action == "nations.reply" && letter;
    s.grave = s.sole || matches!(action, "nations.treaty" | "nations.demand" | "nations.mobilize" | "nations.diplomatic_ties" | "nations.talks" | "nations.sanction" | "nations.nuclear_program" | "nations.arms" | "people.arrest" | "people.blackmail" | "people.sabotage" | "people.cyberattack" | "people.intimidate" | "economy.print_money" | "economy.war_economy" | "market.close" | "military.escalate" | "military.strait" | "cabinet.pact" | "conflict.strategy" | "conflict.militia" | "conflict.amnesty" | "conflict.offer" | "conflict.hire" | "conflict.back" | "conflict.expose");
    if s.sole { s.why.push("sole".into()); } else if s.grave { s.why.push("grave".into()); }
    if p.cost.money / gdp > rule.stakes.money { s.why.push("money".into()); }
    let deal = ops.is_empty() || !matches!(action, "politics.bill" | "politics.decree");
    if !deal {
        if ni_politics::laws::fiscal(co, data, &ops).abs() > rule.stakes.budget { s.why.push("budget".into()); }
        if ni_politics::laws::size(co, data, &ops) > rule.stakes.reform { s.why.push("reform".into()); }
        if ops.iter().any(|o| matches!(o, LawOp::Institution { .. } | LawOp::Nationalize { .. } | LawOp::Privatize { .. } | LawOp::Ban { .. } | LawOp::Embargo { .. })) { s.why.push("lasting".into()); }
    }
    if p.cost.capital > rule.stakes.capital { s.why.push("capital".into()); }
    if p.success.is_some_and(|x| x < rule.stakes.odds) { s.why.push("odds".into()); }
    if let Some(x) = who.map(|x| w.person(x)) { if s.why.is_empty() && x.traits.courage < rule.stakes.timid[0] && p.success.is_some_and(|x| x < rule.stakes.timid[1]) { s.why.push("timid".into()); } }
    s
}
