use super::{parliaments, question, seats, task};
use ni_core::prelude::*;
use ni_llm::Hub;

fn letters(q: &ni_llm::Request) -> usize { q.system.chars().count() + q.turns.iter().map(|t| t.text.chars().count()).sum::<usize>() + q.schema.as_ref().map_or(0, |s| s.to_string().len()) }

pub fn estimate(e: &Engine, s: &MindSettings, hub: &Hub) -> Value {
    let rules = MindRules::of(&e.data);
    let all = seats(e, s, &[]);
    let (mut calls, mut usd, mut priced, mut wait) = (0.0, 0.0, true, Some(0.0));
    let kinds: Vec<Value> = MindKind::ALL.iter().map(|k| {
        let mine: Vec<_> = all.iter().filter(|x| x.kind == *k).collect();
        let every = s.every(&e.data, *k);
        let step = mine.len().div_ceil(rules.cost.sample.max(1)).max(1);
        let sizes: Vec<Option<usize>> = mine.iter().step_by(step).map(|x| question(e, x).map(|q| letters(&q.ask.request))).collect();
        let asked: Vec<f64> = sizes.iter().flatten().map(|n| *n as f64).collect();
        let club = *k == MindKind::Club && s.asks(*k);
        let actors = if club { parliaments(e, s) as f64 } else { mine.len() as f64 * asked.len() as f64 / sizes.len().max(1) as f64 };
        let asked = if club && asked.is_empty() { vec![rules.club.letters] } else { asked };
        let measured = hub.mean(task(*k)).filter(|m| m.2 >= rules.cost.measured_after);
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let (tin, tout) = measured.map_or((mean(&asked) / rules.cost.letters_per_token, rules.cost.answer_tokens[k]), |m| (m.0, m.1));
        let n = if club { actors * rules.club.rate } else { actors / f64::from(every) };
        let by = hub.quote(task(*k));
        let money = by.as_ref().map(|p| n * (tin * p.price_in + tout * p.price_out) / 1e6);
        let free = by.as_ref().is_some_and(|p| p.needs_key && p.price_in == 0.0 && p.price_out == 0.0);
        calls += n;
        usd += money.unwrap_or(0.0);
        if n > 0.0 { wait = wait.zip(hub.seconds(task(*k))).map(|(a, s)| a + n * s / rules.workers.max(1) as f64); }
        if n > 0.0 && (money.is_none() || free) { priced = false; }
        json!({"kind": k, "actors": actors, "every": every, "calls": n, "tokens_in": tin, "tokens_out": tout, "measured": measured.is_some(), "provider": by.as_ref().map(|p| &p.label), "price_known": by.is_some() && !free, "usd": money})
    }).collect();
    let (limit, used) = hub.purse();
    json!({"kinds": kinds, "calls": calls, "usd": usd, "price_known": priced, "seconds": wait, "patience": rules.patience_seconds, "limit": limit, "used": used, "months_under_limit": if usd > 0.0 { json!(((limit - used).max(0.0) / usd).floor()) } else { Value::Null }})
}
