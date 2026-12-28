use crate::honest;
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
    let b = &co.bureaus;
    let r = bureau_rules(ctx.data);
    let sees = v.sees(c);
    let desks: Vec<Value> = (0..7).map(|k| {
        let x = &b.desks[k];
        let mut why = if sees { honest::levers(w, ctx.data, c, k) } else { vec![] };
        why.retain(|x| x.1.abs() > 0.02);
        why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        json!({"id": DESKS[k], "name": t(&format!("desk.{}", DESKS[k])), "honest": round(x.honest, 3), "honest_start": round(x.root, 3), "taken": round(x.taken, 5), "inquiry": x.inquiry.filter(|q| *q > w.date).map(|q| q.0), "why": why.iter().map(|(k, v)| json!({"id": k, "text": t(&format!("why.honest.{k}")), "value": round(*v, 2)})).collect::<Vec<_>>()})
    }).collect();
    let affairs: Vec<Value> = b.affairs.iter().rev().take(12).map(|a| json!({"date": a.date.0, "desk": DESKS[a.desk as usize], "body": t(&format!("desk.{}", DESKS[a.desk as usize])), "who": E::Person(a.who), "name": w.person(a.who).called(&lang), "amount": a.amount, "by": t(&format!("affair.by.{}", a.by)), "end": a.end, "end_text": t(&format!("affair.end.{}", a.end))})).collect();
    let pull: f64 = (0..7).map(|k| r.weight[k] * honest::aim(w, ctx.data, c, k)).sum::<f64>() / r.weight.iter().sum::<f64>();
    Some(Ok(json!({"clean": round(b.clean, 3), "clean_start": round(b.clean0, 3), "clean_year_ago": b.trend.iter().rev().nth(12).map(|x| round(x.0 as f64, 3)), "clean_ahead": round(pull, 3), "graft": round(b.graft, 5), "fair": round(b.fair, 3), "fair_start": round(b.fair0, 3), "bite": round(b.bite, 2), "desks": desks, "affairs": affairs, "sees": sees})))
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = ask.country;
    let b = &w.country(c).bureaus;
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
        _ => None,
    }
}
