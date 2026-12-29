use crate::{honest, staff};
use ni_core::prelude::*;
use EntityRef as E;

fn round(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    if method != "bodies" { return None; }
    let named = params["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| params["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)));
    let Some(c) = named.or(v.country) else { return Some(Err("unknown country".into())) };
    let lang = w.settings.lang.clone();
    let t = |k: &str| ctx.data.text(&lang, k).to_string();
    let co = w.country(c);
    let b = &*staff::shown(co, ctx.data);
    let r = bureau_rules(ctx.data);
    let sees = v.sees(c);
    let desks: Vec<Value> = (0..7).map(|k| {
        let x = &b.desks[k];
        let mut why = if sees { honest::levers(w, ctx.data, c, k) } else { vec![] };
        why.retain(|x| x.1.abs() > 0.02);
        why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        json!({"id": DESKS[k], "name": t(&format!("desk.{}", DESKS[k])), "honest": round(x.honest, 3), "honest_start": round(x.root, 3), "taken": round(x.taken, 5), "able": round(x.able, 3), "work": round(x.work, 3), "staff": x.staff.round(), "empty": if k < staff::STAFFED { round((1.0 - x.staff / x.posts.max(1e-9)).max(0.0), 3) } else { 0.0 }, "left": x.left.round(), "hired": x.hired.round(), "parts": if sees { staff::parts(co, ctx.data, k).iter().filter(|x| x.1.abs() > 0.004).map(|(k, v)| json!({"id": k, "text": t(&format!("why.able.{k}")), "value": round(*v, 3)})).collect::<Vec<_>>() } else { vec![] }, "inquiry": x.inquiry.filter(|q| *q > w.date).map(|q| q.0), "why": why.iter().map(|(k, v)| json!({"id": k, "text": t(&format!("why.honest.{k}")), "value": round(*v, 2)})).collect::<Vec<_>>()})
    }).collect();
    let affairs: Vec<Value> = b.affairs.iter().rev().take(12).map(|a| json!({"date": a.date.0, "desk": DESKS[a.desk as usize], "body": t(&format!("desk.{}", DESKS[a.desk as usize])), "who": E::Person(a.who), "name": w.person(a.who).called(&lang), "amount": a.amount, "by": t(&format!("affair.by.{}", a.by)), "end": a.end, "end_text": t(&format!("affair.end.{}", a.end))})).collect();
    let gap = staff::gap(b, r);
    let pull: f64 = (0..7).map(|k| r.weight[k] * honest::aim(w, ctx.data, c, k)).sum::<f64>() / r.weight.iter().sum::<f64>();
    Some(Ok(json!({"clean": round(b.clean, 3), "clean_start": round(b.clean0, 3), "clean_year_ago": b.trend.iter().rev().nth(12).map(|x| round(x.0 as f64, 3)), "clean_ahead": round(pull, 3), "graft": round(b.graft, 5), "fair": round(b.fair, 3), "fair_start": round(b.fair0, 3), "bite": round(b.bite, 2), "able": round(b.able, 3), "able_start": round(b.able0, 3), "able_year_ago": b.trend.iter().rev().nth(12).map(|x| round(x.1 as f64, 3)), "officials": b.desks[..staff::STAFFED].iter().map(|x| x.staff).sum::<f64>().round(), "strain": round(b.strain.min(1.0), 3), "strike": round(b.strike, 3), "pay": round(b.pay, 3), "pay_expected": round(b.hope, 3), "frozen": b.freeze.map(|x| x.months_since(w.date).max(0)), "tax_gap": gap.map(|x| round(x, 3)), "permit_days": staff::permit(co, r).map(f64::round), "desks": desks, "affairs": affairs, "sees": sees})))
}

fn vacant(x: &Desk) -> f64 { (1.0 - x.staff / x.posts.max(1e-9)).max(0.0) }

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = ask.country;
    let co = w.country(c);
    let b = &*staff::shown(co, ctx.data);
    let r = bureau_rules(ctx.data);
    let parts = |card: Card, k: usize| { let mut card = card; for (id, v) in honest::levers(w, ctx.data, c, k) { if v.abs() > 0.02 { card = card.fact(&format!("#why.honest.{id}"), v, "score", ""); } } card };
    match ask.concept {
        "corruption" => {
            let mut card = Card::of(1.0 - b.clean).fact("#card.state_start", 1.0 - b.clean0, "percent", "");
            card.year_ago = b.trend.iter().rev().nth(12).map(|x| 1.0 - x.0 as f64);
            for k in 0..7 { card = card.fact(&format!("#desk.{}", DESKS[k]), 1.0 - b.desks[k].honest, "percent", &format!("bribery/{}", DESKS[k])); }
            Some(card)
        }
        "bribery" => { let k = DESKS.iter().position(|x| *x == ask.item)?; Some(parts(Card::of(1.0 - b.desks[k].honest).fact("#card.state_start", 1.0 - b.desks[k].root, "percent", ""), k)) }
        "graft" => { let mut card = Card::of(b.graft); for k in 0..7 { card = card.fact(&format!("#desk.{}", DESKS[k]), b.desks[k].taken, "percent", ""); } Some(card) }
        "rule_of_law" => Some(Card::of(b.fair).fact("#card.state_start", b.fair0, "percent", "").fact("#concept.policy.judicial_independence", co.policies[ctx.data.policy("judicial_independence").i()], "percent", "policy.judicial_independence").fact("#desk.courts", 1.0 - b.desks[COURTS].honest, "percent", "bribery/courts")),
        "effectiveness" => {
            let mut card = Card::of(b.able).fact("#card.state_start", b.able0, "percent", "");
            card.year_ago = b.trend.iter().rev().nth(12).map(|x| x.1 as f64);
            for k in 0..staff::STAFFED { card = card.fact(&format!("#desk.{}", DESKS[k]), b.desks[k].work, "percent", &format!("office_work/{}", DESKS[k])); }
            Some(card)
        }
        "office_work" => {
            let k = DESKS.iter().position(|x| *x == ask.item).filter(|k| *k < staff::STAFFED)?;
            let x = &b.desks[k];
            let mut card = Card::of(x.work);
            for (id, v) in staff::parts(co, ctx.data, k) { if v.abs() > 0.004 { card = card.fact(&format!("#why.able.{id}"), v, "score", ""); } }
            Some(card.fact("#card.empty_offices", vacant(x), "percent", &format!("office_empty/{}", ask.item)).fact("#card.officials_left", x.left.round(), "number", "").fact("#card.officials_hired", x.hired.round(), "number", ""))
        }
        "office_staff" => {
            let x = &b.desks[DESKS.iter().position(|x| *x == ask.item).filter(|k| *k < staff::STAFFED)?];
            Some(Card::of(x.staff.round()).fact("#card.office_posts", x.posts.round(), "number", "").fact("#card.officials_left", x.left.round(), "number", "").fact("#card.officials_hired", x.hired.round(), "number", ""))
        }
        "office_empty" => {
            let x = &b.desks[DESKS.iter().position(|x| *x == ask.item).filter(|k| *k < staff::STAFFED)?];
            Some(Card::of(vacant(x)).fact("#card.office_posts", x.posts.round(), "number", "").fact("#card.office_filled", x.staff.round(), "number", &format!("office_staff/{}", ask.item)))
        }
        "officials" => { let mut card = Card::of(b.desks[..staff::STAFFED].iter().map(|x| x.staff).sum::<f64>().round()); for k in 0..staff::STAFFED { card = card.fact(&format!("#desk.{}", DESKS[k]), b.desks[k].staff.round(), "number", &format!("office_staff/{}", DESKS[k])); } Some(card) }
        "officials_anger" => Some(Card::of(b.strain.min(1.0)).fact("#card.pay_now", b.pay, "number", "policy.public_wages").fact("#card.pay_expected", b.hope, "number", "")),
        "tax_gap" => { let [usual, now] = staff::gap(b, r); Some(Card::of(now).fact("#card.gap_start", usual, "percent", "")) }
        "permit_days" => { let [usual, now] = staff::permit(co, r); Some(Card::of(now.round()).fact("#card.gap_start", usual.round(), "number", "")) }
        _ => None,
    }
}
