use crate::{night::{Claim, Count, KINDS, reasons}, query::Q};
use ni_core::prelude::*;

fn fine(x: f64) -> Value { json!((x * 1e4).round() / 1e4) }
fn list(v: &[f64]) -> Vec<Value> { v.iter().map(|x| fine(*x)).collect() }

pub fn entries(q: &Q, n: &Night, seats: &[u32]) -> Vec<Value> {
    let p = q.pol();
    let round = |x: f64| (x * 1000.0).round() / 10.0;
    reasons(n, crate::rules::rules(q.ctx.data).parties.pooled, seats).into_iter().enumerate().map(|(i, x)| {
        let Some(x) = x.filter(|x| i < p.parties.len() && x.with.iter().all(|j| (*j as usize) < p.parties.len())) else { return Value::Null };
        let (names, shorts): (Vec<String>, Vec<String>) = x.with.iter().map(|j| (q.w.name(q.ctx.data, EntityRef::Party(q.c, *j), q.lang), p.parties[*j as usize].short.clone())).unzip();
        let args = args! {"who" => names.join(", "), "shorts" => shorts.join(", "), "head" => names[0].clone(), "region" => x.region.map_or(String::new(), |r| q.w.name(q.ctx.data, EntityRef::Region(r), q.lang)), "share" => round(x.share), "threshold" => round(n.chamber.threshold)};
        let say = |k: &str| q.w.render(q.ctx.data, q.lang, k, &args);
        json!({"rule": x.rule, "with": x.with, "region": x.region, "share": fine(x.share), "threshold": n.chamber.threshold, "short": say(&format!("entry.{}.short", x.rule)), "text": say(&format!("entry.{}", x.rule))})
    }).collect()
}
pub fn view(q: &Q, params: &Value) -> Result<Value, String> {
    let p = q.pol();
    let (date, kind) = (params["date"].as_i64(), params["kind"].as_str());
    let e = p.elections.iter().rev().find(|e| e.night.is_some() && date.is_none_or(|d| e.date.0 as i64 == d) && kind.is_none_or(|k| json!(e.kind) == json!(k))).ok_or("no night of a vote is kept")?;
    let n = e.night.as_ref().unwrap();
    let rules = night_rules(q.ctx.data);
    let count = Count::new(n, q.ctx.data, &e.seats);
    let hours = count.hours();
    let m = e.votes.len();
    let polled = n.places.iter().any(|x| !x.exit.is_empty());
    let mut regions: Vec<RegionId> = vec![];
    let places: Vec<Value> = n.places.iter().zip(&count.lean).map(|(x, lean)| {
        if regions.last() != Some(&x.region) { regions.push(x.region); }
        json!({"region": regions.len() - 1, "kind": KINDS[x.kind as usize], "voters": x.voters, "votes": x.votes.iter().map(|v| (v * 1e3).round() / 1e3).collect::<Vec<_>>(), "lean": lean.iter().map(|v| (v * 1e3).round() / 1e3).collect::<Vec<_>>(), "closes": x.closes, "asked": x.asked, "exit": (!x.exit.is_empty()).then(|| x.exit.iter().map(|v| fine(*v as f64)).collect::<Vec<_>>())})
    }).collect();
    let frames: Vec<Value> = hours.iter().map(|h| {
        let f = count.frame(*h);
        let all: f64 = f.votes.iter().sum();
        json!({"hour": fine(f.hour), "counted": fine(f.counted), "stations": fine(f.stations), "done": f.done.iter().map(|x| (x * 1e3).round() / 1e3).collect::<Vec<_>>(), "votes": if all > 0.0 { list(&f.votes.iter().map(|v| v / all).collect::<Vec<_>>()) } else { vec![] },
            "ahead": f.ahead.map(|a| json!({"votes": a.votes.iter().map(|v| list(v)).collect::<Vec<_>>(), "seats": a.seats, "lead": list(&a.lead), "majority": list(&a.majority), "stays": fine(a.stays)}))})
    }).collect();
    let moments: Vec<Value> = count.moments(&hours).into_iter().map(|(h, c): (f64, Claim)| json!({"hour": fine(h), "claim": c.id(), "party": c.party()})).collect();
    let name = |i: usize| if i < p.parties.len() { q.party(i as u8) } else { Value::Null };
    let asked: u32 = n.places.iter().map(|x| x.asked).sum();
    let poll = count.poll();
    let entries = entries(q, n, &e.seats);
    Ok(json!({
        "country": q.c, "date": e.date, "kind": e.kind, "kind_name": q.t(match e.kind { ElectionKind::President => "election.president", _ => "election.parliament" }), "turnout": e.turnout,
        "chamber": if q.lang == "pl" { &n.chamber.name_pl } else { &n.chamber.name_en }, "seats_total": n.seats, "majority": if n.seats > 0 { n.seats / 2 + 1 } else { 0 }, "threshold": n.chamber.threshold, "ruled": n.ruled,
        "parties": (0..m).map(|i| json!({"party": name(i), "votes": e.votes[i], "seats": e.seats.get(i), "first": n.first.get(i).copied(), "entry": entries.get(i)})).collect::<Vec<_>>(), "winner": e.winner,
        "regions": regions.iter().map(|r| json!({"id": r, "name": q.w.name(q.ctx.data, EntityRef::Region(*r), q.lang)})).collect::<Vec<_>>(), "places": places, "frames": frames, "moments": moments, "band": rules.band,
        "exit": polled.then(|| json!({"stations": asked, "people": asked * rules.sample[1], "answers": n.answers, "votes": list(&poll), "error": rules.record})),
    }))
}
