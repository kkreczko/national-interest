use crate::{content::Content, dialogue::moving};
use ni_core::prelude::*;

fn since(e: &Engine, c: CountryId, now: f64, start: f64, show: impl Fn(f64) -> String) -> Value {
    let r = &Content::of(&e.data).facts;
    let long = e.world.country(c).history.get("cpi").map_or(0, |h| h.len().saturating_sub(1));
    let mut v = json!({"now": show(now)});
    if long >= r.least && start > 0.0 {
        let (a, b) = (show(now), show(start));
        v["trend"] = json!(if a == b { "steady" } else { crate::grounds::moved(now, start, r.steady) });
        v["before"] = json!(b);
        v["months_between"] = json!(long);
    }
    v
}
fn whole(x: f64) -> String { format!("{x:.0}") }
fn heads(x: f64) -> String { let k = 10f64.powi((x.abs().max(1.0).log10().floor() as i32 - 2).max(0)); whole((x / k).round() * k) }
fn share(x: f64) -> String { format!("{:.0}%", 100.0 * x) }

pub fn hospitals(e: &Engine, c: CountryId, lang: &str) -> Value {
    let co = e.world.country(c);
    let h = &co.society.hospitals;
    if !h.ready { return Value::Null; }
    let people = co.population().max(1e-9);
    let mut v = json!({
        "wait_for_planned_treatment": since(e, c, h.wait, h.at("wait"), |x| format!("{x:.1} weeks")),
        "people_waiting": since(e, c, h.queue * 1000.0, h.at("queue") * people * 1000.0, heads),
        "deaths_a_year_that_good_care_would_have_prevented": since(e, c, h.lost() * 1000.0, h.at("lost") * people * 1000.0, heads),
        "doctors_per_1000_people": since(e, c, h.pool[0] / people, h.at("doctors"), |x| format!("{x:.1}")),
        "nurses_per_1000_people": since(e, c, h.pool[1] / people, h.at("nurses"), |x| format!("{x:.1}")),
        "posts_of_doctors_without_a_doctor": share(h.vacant(0).max(0.0)), "posts_of_nurses_without_a_nurse": share(h.vacant(1).max(0.0)),
        "doctors_who_leave_the_country_in_a_year": heads(h.left[0]), "doctors_who_come_from_abroad_in_a_year": heads(h.came[0]),
        "medicines_needed_that_are_there": share(h.drugs), "doctors_and_nurses_on_strike": h.strike > 0.0,
    });
    if let Some((to, _)) = h.gone.iter().filter(|x| x.1 >= 1.0).max_by(|a, b| a.1.total_cmp(&b.1)) { v["most_of_the_leaving_doctors_go_to"] = json!(e.world.name(&e.data, EntityRef::Country(*to), lang)); }
    v
}

pub fn prisons(e: &Engine, c: CountryId) -> Value {
    let co = e.world.country(c);
    let x = &co.society.prisons;
    if !x.ready { return Value::Null; }
    let (k, ago) = (co.population() * 1000.0 / 1e5, |d: Date| e.world.date.months_since(d));
    let mut v = json!({
        "prisoners": since(e, c, x.total() * k, x.at("total") * k, heads),
        "prisoners_for_100_places": since(e, c, 100.0 * x.crowd(), 100.0 * x.at("crowd"), whole),
        "held_without_a_verdict": share(x.remand() / x.total().max(1e-9)),
        "months_a_case_waits_in_court": since(e, c, x.backlog(), x.at("backlog"), |x| format!("{x:.1}")),
        "posts_of_guards_without_a_guard": share(x.short_of_staff()), "deaths_in_prison_a_year": heads(x.died * k * 12.0),
    });
    if let Some(d) = x.amnesty { v["last_amnesty"] = json!({"months_ago": ago(d), "prisoners_freed": heads(x.freed * k)}); } else { v["last_amnesty"] = json!("none since the game began"); }
    if let Some(d) = x.riot { v["last_riot"] = json!({"months_ago": ago(d), "riots_in_all": x.riots}); } else { v["last_riot"] = json!("none since the game began"); }
    if let Some(d) = x.ruling { v["last_judgment_against_the_state_over_conditions"] = json!({"months_ago": ago(d), "judgments_in_all": x.rulings}); }
    v
}

pub fn purse(e: &Engine, c: CountryId) -> Value {
    let co = e.world.country(c);
    let (m, x) = (&co.econ.m, &co.econ.x);
    let gdp = m.gdp.max(1e-9);
    let past = |co: &Country, k: &str, n: usize| co.history.get(k).and_then(|h| h.len().checked_sub(n + 1).map(|i| f64::from(h[i])));
    let money = |v: f64| format!("{:.1} billion {}", v * co.currency.per_usd / 1000.0, co.currency.code);
    let late: Vec<&Credit> = x.credits.iter().filter(|k| k.missed > 0 && k.owed > 0.0).collect();
    let mut v = json!({
        "debt": moving(e, c, m.debt, |co, n| past(co, "debt", n), money), "debt_to_gdp": moving(e, c, m.debt / gdp, |co, n| Some(past(co, "debt", n)? / past(co, "gdp", n)?.max(1e-9)), |x| format!("{:.1}%", 100.0 * x)),
        "shortfall_of_the_budget_to_gdp": format!("{:.1}%", 100.0 * (m.spending - m.revenue) / gdp), "part_of_the_money_it_asks_for_that_lenders_give": share(x.funding.clamp(0.0, 1.0)),
        "payments_overdue_to_states_and_funds": late.iter().map(|k| json!({"debt": money(k.owed), "instalments_missed": k.missed})).collect::<Vec<_>>(),
    });
    if x.fiscal.held > 0.005 { v["part_of_planned_spending_it_holds_back_to_save"] = json!(share(x.fiscal.held)); }
    if x.default_months > 0 { v["it_stopped_paying_its_debt_and_nobody_lends_to_it"] = json!(true); }
    v
}

pub fn beside(e: &Engine, c: CountryId, lang: &str, event: &str) -> Value {
    let has = |list: &str| list.split('|').any(|k| event.starts_with(k));
    let r = &Content::of(&e.data).press.beside;
    match r.iter().find(|x| has(x.1)).map(|x| x.0.as_str()) {
        Some("hospitals") => json!({"hospitals": hospitals(e, c, lang)}),
        Some("prisons") => json!({"prisons": prisons(e, c)}),
        Some("public_debt") => json!({"public_debt": purse(e, c)}),
        _ => json!({}),
    }
}
