use super::{Range, Seat, occasions, question, seats, task};
use ni_core::prelude::*;
use ni_llm::Hub;

fn letters(q: &ni_llm::Request) -> usize { q.system.chars().count() + q.turns.iter().map(|t| t.text.chars().count()).sum::<usize>() + q.schema.as_ref().map_or(0, |s| s.to_string().len()) }

pub fn estimate(e: &Engine, s: &MindSettings, hub: &Hub) -> Value {
    let rules = MindRules::of(&e.data);
    let (all, range) = (seats(e, s, &[]), Range::new(e, s));
    let rank = |x: &Seat| range.rank(e.world.country(x.country));
    let (mut calls, mut usd, mut priced, mut wait) = (0.0, 0.0, true, Some(0.0));
    let kinds: Vec<Value> = MindKind::ALL.iter().map(|k| {
        let mine: Vec<_> = all.iter().filter(|x| x.kind == *k).collect();
        let step = mine.len().div_ceil(rules.cost.sample.max(1)).max(1);
        let sizes: Vec<Option<usize>> = mine.iter().step_by(step).map(|x| question(e, x).map(|q| letters(&q.ask.request))).collect();
        let asked: Vec<f64> = sizes.iter().flatten().map(|n| *n as f64).collect();
        let (rate, letters) = if *k == MindKind::Club { (rules.club.rate, rules.club.letters) } else { (rules.person.rate, rules.person.letters) };
        let (occasional, open) = (!k.paced() && s.asks(*k), asked.len() as f64 / sizes.len().max(1) as f64);
        let asked = if occasional && asked.is_empty() { vec![letters] } else { asked };
        let measured = hub.mean(task(*k)).filter(|m| m.2 >= rules.cost.measured_after);
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let (tin, tout) = measured.map_or((mean(&asked) / rules.cost.letters_per_token, rules.cost.answer_tokens[k]), |m| (m.0, m.1));
        let (mut actors, mut n, mut money, mut free) = (0.0, 0.0, Some(0.0), false);
        let ranks: Vec<Value> = Rank::ALL.iter().filter_map(|r| {
            let who = if occasional { occasions(e, s, *k, *r) as f64 } else { mine.iter().filter(|x| rank(x) == *r).count() as f64 * open };
            if who <= 0.0 { return None; }
            let every = s.stride(&e.data, *k, *r);
            let m = every.map_or(0.0, |x| if occasional { who * rate } else { who / f64::from(x) });
            let by = hub.quote(task(*k), *r == Rank::Last);
            let cost = by.as_ref().map(|p| m * (tin * p.price_in + tout * p.price_out) / 1e6);
            actors += who;
            n += m;
            money = money.zip(cost).map(|(a, b)| a + b);
            free |= m > 0.0 && by.as_ref().is_some_and(|p| p.needs_key && p.price_in == 0.0 && p.price_out == 0.0);
            Some(json!({"rank": r, "actors": who, "every": every, "calls": m, "provider": by.as_ref().map(|p| &p.label), "usd": cost}))
        }).collect();
        calls += n;
        usd += money.unwrap_or(0.0);
        if n > 0.0 { wait = wait.zip(hub.seconds(task(*k))).map(|(a, s)| a + n * s / hub.hands() as f64); }
        if n > 0.0 && (money.is_none() || free) { priced = false; }
        json!({"kind": k, "actors": actors, "every": s.every(&e.data, *k), "calls": n, "ranks": ranks, "tokens_in": tin, "tokens_out": tout, "measured": measured.is_some(), "provider": hub.quote(task(*k), false).map(|p| p.label), "price_known": money.is_some() && !free, "usd": money})
    }).collect();
    let (limit, used) = hub.purse();
    json!({"kinds": kinds, "calls": calls, "usd": usd, "price_known": priced, "seconds": wait, "hands": hub.hands(), "late_months": rules.late_months, "limit": limit, "used": used, "months_under_limit": if usd > 0.0 { json!(((limit - used).max(0.0) / usd).floor()) } else { Value::Null }})
}
