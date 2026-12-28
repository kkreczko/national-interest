use super::{Tape, adopt, cost, person::{private, title}, task};
use crate::game::{Game, Mode, Shared};
use ni_core::prelude::*;
use std::sync::Arc;

fn settings(g: &Game, p: &Value) -> Result<MindSettings, String> {
    let s: MindSettings = match p.get("settings").filter(|v| !v.is_null()) { Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("these settings cannot be read: {e}"))?, None => g.engine.world.settings.minds.clone() };
    let rules = MindRules::of(&g.engine.data);
    if let Some(k) = s.states.iter().find(|k| g.engine.data.find_country(k).is_none()) { return Err(format!("unknown country {k}")); }
    if s.every.values().any(|n| !rules.every_choices.contains(n)) { return Err("this pace is not offered".into()); }
    if s.wait_seconds.is_some_and(|n| !rules.wait_choices.contains(&n)) { return Err("this wait is not offered".into()); }
    Ok(s)
}

fn info(s: &Shared, g: &Game) -> Value {
    let (w, d) = (&g.engine.world, &g.engine.data);
    let now = &w.settings.minds;
    json!({
        "settings": now, "reaches": Reach::ALL, "paces": MindRules::of(d).every_choices, "spreads": Pace::ALL, "waits": Wait::ALL, "wait_choices": MindRules::of(d).wait_choices, "waiting": s.waiting(), "recorded": w.minds.next, "replay": s.plans.taped(),
        "kinds": MindKind::ALL.iter().map(|k| json!({"kind": k, "every": now.every(d, *k), "paced": k.paced(), "ready": s.hub.ready(task(*k))})).collect::<Vec<_>>(),
        "named": w.countries.iter().filter(|c| matches!(c.controller, Controller::Llm { .. })).map(|c| c.id).collect::<Vec<_>>(),
    })
}

fn moves(g: &Game, c: CountryId, list: &[Choice]) -> Value {
    let (w, data, lang) = (&g.engine.world, &g.engine.data, &g.meta.lang);
    json!(list.iter().map(|x| {
        let ops = ni_cabinet::fields::ops_in(&x.params);
        json!({"act": if super::bank::names_rate(&x.action) || x.action.starts_with("firm.") || x.action == WHIP || x.action.starts_with("person.") { String::new() } else { data.text(lang, &format!("action.{}", x.action)).to_string() }, "text": w.render(data, lang, &x.key, &x.args), "details": ni_politics::laws::describe_ops_for(w, data, Some(c), lang, &ops), "reason": x.reason, "refused": x.refused})
    }).collect::<Vec<_>>())
}

fn open(w: &World, v: Viewer, d: &Decision) -> bool {
    if private(d) { return v.omniscient; }
    match d.field.parse() { Ok(EntityRef::Firm(f)) if d.kind == MindKind::Firm => v.omniscient || v.country == Some(d.country) && w.firm(f).ownership == Ownership::State, _ => v.sees(d.country) }
}
pub fn open_to(w: &World, v: Viewer, id: u32) -> Option<u32> { w.minds.record.binary_search_by_key(&id, |d| d.id).ok().filter(|i| open(w, v, &w.minds.record[*i])).map(|_| id) }

pub fn decision(g: &Game, v: Viewer, d: &Decision) -> Value {
    let (w, data, lang) = (&g.engine.world, &g.engine.data, &g.meta.lang);
    let mut out = json!({
        "id": d.id, "date": d.date, "country": d.country, "actor": d.actor, "actor_name": w.name(data, d.actor, lang), "kind": d.kind, "field": d.field, "field_name": if d.field.is_empty() || d.kind == MindKind::Club { String::new() } else if d.kind == MindKind::Person { data.text(lang, &title(d)).to_string() } else if let (MindKind::Firm, Ok(f)) = (d.kind, d.field.parse()) { w.name(data, f, lang) } else { data.text(lang, &format!("cabinet.field.{}", d.field)).to_string() },
        "by": d.by, "provider": d.provider, "differs": d.differs(), "open": open(w, v, d),
    });
    if open(w, v, d) {
        out["note"] = json!(d.note);
        out["line"] = json!(d.line);
        out["chosen"] = moves(g, d.country, &d.chosen);
        out["rules"] = moves(g, d.country, &d.rules);
    } else { out["differs"] = Value::Null; }
    out
}

fn record(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let only = p["country"].as_u64().map(|i| CountryId(i as u16)).or_else(|| p["country"].as_str().and_then(|k| g.engine.data.find_country(k)));
    let kind = p["kind"].as_str().filter(|k| !k.is_empty());
    let limit = p["limit"].as_u64().unwrap_or(60).min(400) as usize;
    let one = p["decision"].as_u64();
    let mine = || w.minds.record.iter().filter(|d| one.is_none_or(|i| u64::from(d.id) == i) && only.is_none_or(|c| d.country == c) && kind.is_none_or(|k| d.kind.id() == k) && (v.omniscient || !private(d)));
    let mut counts = std::collections::BTreeMap::<&str, u32>::new();
    for d in mine() { *counts.entry(d.by.id()).or_default() += 1; }
    Ok(json!({"counts": counts, "differs": mine().filter(|d| open(w, v, d) && d.differs()).count(), "lost": w.minds.lost, "answers": g.meta.answers.iter().rev().take(12).collect::<Vec<_>>(), "list": mine().rev().filter(|d| p["by"].as_str().is_none_or(|b| b.is_empty() || (b == "model") == (d.by == Decider::Model))).take(limit).map(|d| decision(g, v, d)).collect::<Vec<_>>()}))
}

pub fn handle(s: &Arc<Shared>, v: impl Fn(&Game) -> Result<Viewer, String>, host: bool, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "minds.info" => s.with(|g| Ok(info(s, g))),
        "minds.estimate" => s.with(|g| {
            let (to, rules) = (settings(g, p)?, MindRules::of(&g.engine.data));
            let mut out = cost::estimate(&g.engine, &to, &s.hub);
            let turn = g.meta.players.iter().filter(|p| p.online).map(|p| p.turn_months).min().unwrap_or(1);
            let speeds: std::collections::BTreeMap<String, super::room::Lane> = MindKind::ALL.iter().filter(|k| to.asks(**k)).flat_map(|k| [false, true].map(|small| s.hub.speed(task(*k), small, None, rules.answer_seconds))).flatten().map(|v| (v.provider, super::room::Lane { hands: v.at_once, flying: 0, mean: v.mean, slow: v.slow })).collect();
            out["room"] = json!(s.plans.month_seconds(rules, &to, turn).map(|t| speeds.values().map(|l| l.a_month(t)).sum::<f64>()));
            Ok(out)
        }),
        "minds.record" => s.with(|g| record(g, v(g)?, p)),
        "minds.set" if !host => Err("only the host changes this".into()),
        "minds.set" => {
            let out = s.with_idle(|g| { let to = settings(g, p)?; adopt(&mut g.engine, &to)?; Ok(info(s, g)) })?;
            s.plans.clear();
            s.with(|g| { s.plan_ahead(g); Ok(()) })?;
            Ok(out)
        }
        "minds.hurry" if !host => Err("only the host changes this".into()),
        "minds.hurry" => { s.hurry(); Ok(Value::Null) }
        "minds.answers" => s.with(|g| if g.meta.mode == Mode::Play { Err("available in observer and editor modes".into()) } else { Ok(json!(Tape::of(&g.engine))) }),
        _ => Err(format!("unknown method {method}")),
    }
}

pub fn plain(e: &Engine, d: &Decision) -> Value {
    let (w, data) = (&e.world, &e.data);
    let say = |v: &[Choice]| v.iter().map(|c| w.render(data, "en", &c.key, &c.args) + &c.refused.as_ref().map_or(String::new(), |r| format!(" (refused: {r})"))).collect::<Vec<_>>();
    json!({"date": format!("{}-{:02}", d.date.year(), d.date.month()), "country": w.country(d.country).iso3, "kind": d.kind, "field": d.field, "by": d.by, "note": d.note, "provider": d.provider, "differs": d.differs(), "chosen": say(&d.chosen), "rules": say(&d.rules), "reasons": d.chosen.iter().map(|c| &c.reason).filter(|r| !r.is_empty()).collect::<Vec<_>>()})
}
