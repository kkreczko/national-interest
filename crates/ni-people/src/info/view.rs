use crate::rules::{Rules, rules};
use super::{book::*, facts, moves, spread};
use crate::{make::clamp01, press::say};
use ni_core::prelude::*;
use EntityRef as E;

fn round(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
pub fn known(w: &World, v: Viewer, n: &Narrative) -> bool {
    v.omniscient || !n.hidden || v.country.is_some_and(|c| n.known_to.contains(&c) || n.origin == E::Country(c)) || w.info.campaigns.iter().any(|c| c.story == n.id && c.exposed.is_some())
}
fn error(w: &World, v: Viewer, c: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.polls; match v.country { _ if v.omniscient => 0.0, Some(x) if x == c => rule.error[0], Some(x) => rule.error[1] + rule.error[2] * (1.0 - w.country(x).services.intel.get(c.i()).copied().unwrap_or(0.0) as f64), None => rule.error[3] } }
fn guess(w: &World, id: u32, c: CountryId, x: f64, e: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.polls;
    if e <= 0.0 { return round(x); }
    let mut r = Rng::derive(w.seed, (w.date.0 / rule.poll_months) as u64, "people.info.poll", (id as u64) << 16 | c.0 as u64);
    (clamp01(x * (1.0 + r.normal().clamp(rule.error_least, rule.error_most) * e)) * 100.0).round() / 100.0
}
pub fn title(w: &World, d: &GameData, lang: &str, n: &Narrative) -> String { say(w, d, lang, &format!("story.info.{}", n.kind), &super::rise::args(n)) }
fn claim(w: &World, d: &GameData, lang: &str, n: &Narrative) -> String {
    let mut a = super::rise::args(n);
    if let Some(t) = n.against.and_then(|t| w.info.find(t)) { a.insert("other".into(), json!(title(w, d, lang, t))); }
    say(w, d, lang, &format!("story.info.{}.claim{}", n.kind, if n.kind == "rebuttal" && n.against.is_none() { "_lost" } else { "" }), &a)
}

pub fn narratives(w: &World, ctx: &Ctx, v: Viewer, c: CountryId, lang: &str) -> Value {
    let rs = rules(ctx.data);
    let rule = &rs.polls;
    let w = w.late();
    let d = ctx.data;
    let b = book(d);
    let own = v.sees(c);
    let e = error(w, v, c, rs);
    let size: Tally = { let co = w.country(c); let mut s = [0.0; 10]; for r in &co.regions { for (k, g) in r.groups.iter().enumerate().take(10) { s[k] += g.size; } } let t = s.iter().sum::<f64>().max(1e-9); s.map(|x| x / t) };
    let mut list: Vec<(&Narrative, &Spot)> = w.info.list.iter().filter_map(|n| n.spot(c).map(|s| (n, s))).filter(|(_, s)| v.omniscient || s.reach > if own { rule.shown[0] } else { rule.shown[1] }).collect();
    list.sort_by(|x, y| y.1.reach.total_cmp(&x.1.reach).then(x.0.id.cmp(&y.0.id)));
    let checked = v.omniscient || w.info.land(c).is_some_and(|l| l.checkers > rule.checked);
    let stories: Vec<Value> = list.iter().take(rule.stories).map(|(n, s)| {
        let k = b.kind(&n.kind);
        let known = known(w, v, n);
        let hint = !known && own && w.info.campaigns.iter().any(|x| x.story == n.id && x.target == c && x.hazard > rule.hint * x.limit);
        let reach = guess(w, n.id, c, s.reach, e, rs);
        let scale = if s.reach > 1e-6 { reach / s.reach } else { 0.0 };
        let change = s.reach - s.before;
        let effects: serde_json::Map<String, Value> = Feel::ALL.iter().filter_map(|f| { let x = (0..10).map(|g| spread::feel_there(k, n, c, *f as usize, rs) * s.belief[g] * size[g]).sum::<f64>() * scale; (x.abs() > rule.effect_least).then(|| (f.id().to_string(), json!(round(x)))) }).collect();
        let basis = if checked || s.exposed.is_some() { Some(if n.truth > rule.basis[0] { "facts" } else if n.truth > rule.basis[1] { "mixed" } else { "none" }) } else { None };
        json!({
            "id": n.id, "kind": n.kind, "name": title(w, d, lang, n), "claim": claim(w, d, lang, n), "subject": n.subject, "subject_name": w.name(d, n.subject, lang), "home": E::Country(n.home), "home_name": w.name(d, E::Country(n.home), lang),
            "born": n.born, "reach": reach, "peak": round(s.peak.max(s.reach) * scale), "trend": if change > rule.trend { "up" } else if change < rule.trend_down { "down" } else { "flat" },
            "groups": GroupKind::ALL.iter().map(|g| json!({"kind": g.id(), "name": d.text(lang, &format!("group.{}", g.id())), "share": round(s.belief[g.i()] * scale)})).collect::<Vec<_>>(),
            "effects": effects, "tired": round((0..10).map(|g| s.tired[g] * size[g]).sum::<f64>()), "lived": round(s.lived), "basis": basis, "basis_name": basis.map(|x| d.text(lang, &format!("info.basis.{x}")).to_string()),
            "truth": v.omniscient.then(|| round(n.truth)), "exposed": s.exposed, "reply": k.tell, "against": n.against, "event": n.event, "hushed": own.then(|| round(s.hushed)),
            "origin": {"known": known, "suspected": hint, "entity": known.then_some(n.origin), "name": known.then(|| w.name(d, n.origin, lang)), "foreign": known && matches!(n.origin, E::Country(x) if x != c), "text": if known { say(w, d, lang, if matches!(n.origin, E::Country(x) if x != n.home) { "info.origin.foreign" } else { "info.origin.known" }, &args! {"who" => source(w, d, lang, n.origin)}) } else { d.text(lang, if hint { "info.origin.suspected" } else { "info.origin.unknown" }).to_string() }},
            "ours": v.country.is_some_and(|x| n.origin == E::Country(x)), "can_expose": own && w.info.campaigns.iter().any(|x| x.story == n.id && x.target == c && x.actor != c && x.traced.is_some() && x.exposed.is_none()),
        })
    }).collect();
    let l = w.info.land(c).cloned().unwrap_or_default();
    let sway: serde_json::Map<String, Value> = Feel::ALL.iter().map(|f| (f.id().to_string(), json!(round(l.sway.all(*f))))).collect();
    let toward: Vec<Value> = l.sway.toward.iter().filter(|x| x.1.abs() > rule.toward_least).map(|(x, y)| json!({"country": E::Country(*x), "name": w.name(d, E::Country(*x), lang), "value": round(*y)})).collect();
    let used: f64 = list.iter().map(|x| x.1.reach).sum();
    let mut out = json!({"country": E::Country(c), "own": own, "stories": stories, "attention": {"used": round(used), "limit": rs.spread.budget}, "pressure": own.then_some(sway), "toward": own.then_some(toward), "trust": round(w.country(c).society.trust)});
    if own {
        let unit = moves::price(w, c, rs);
        out["tools"] = json!({
            "block": l.block, "bypass": round(l.bypass), "silenced": round(l.silenced), "digital_loss": round(l.digital_loss), "internet": round(facts::internet(w, d, c)), "literacy": round(facts::literacy(w, c, rs)),
            "shutdowns": l.shutdowns.iter().map(|s| json!({"region": E::Region(s.0), "name": w.name(d, E::Region(s.0), lang), "level": s.1, "until": s.2})).collect::<Vec<_>>(),
            "revoked": l.revoked.iter().map(|x| json!({"media": E::Media(c, x.0), "name": w.name(d, E::Media(c, x.0), lang)})).collect::<Vec<_>>(),
            "checkers": round(l.checkers), "checkers_goal": l.checkers_goal, "trolls": round(l.trolls), "trolls_goal": l.trolls_goal, "trolls_known": l.trolls_known, "monthly": round((l.trolls * rs.moves.house_cost[0] + l.checkers * rs.moves.house_cost[1]) * unit),
            "platform_rules": crate::make::policy(w, d, c, "platform_rules"), "media_transparency": crate::make::policy(w, d, c, "media_transparency"),
        });
    }
    out
}

pub fn campaigns(w: &World, ctx: &Ctx, v: Viewer, c: Option<CountryId>, lang: &str) -> Value {
    let rs = rules(ctx.data);
    let rule = &rs.polls;
    let d = ctx.data;
    let list: Vec<Value> = w.info.campaigns.iter().rev().filter(|x| v.omniscient && c.is_none_or(|c| x.actor == c || x.target == c) || v.country == Some(x.actor)).filter_map(|x| {
        let n = w.info.find(x.story)?;
        let s = n.spot(x.target);
        let live = x.until > w.date && x.exposed.is_none();
        let quiet = matches!(x.mode.as_str(), "open" | "state");
        let e = if v.omniscient { 0.0 } else { error(w, v, x.target, rs) };
        let check = rule.check[0] + rule.check[1] * w.country(x.target).society.trust;
        let monthly = moves::risk(w, d, x.actor, x.target, x.monthly, check, &x.mode);
        Some(json!({
            "id": x.id, "story": n.id, "name": title(w, d, lang, n), "claim": claim(w, d, lang, n), "actor": E::Country(x.actor), "actor_name": w.name(d, E::Country(x.actor), lang), "target": E::Country(x.target), "target_name": w.name(d, E::Country(x.target), lang),
            "mode": x.mode, "mode_name": d.text(lang, &format!("info.mode.{}", x.mode)), "monthly": x.monthly, "since": x.since, "until": x.until, "live": live, "op": x.op,
            "reach": guess(w, n.id, x.target, s.map_or(0.0, |s| s.reach), e, rs), "trend": s.map_or("flat", |s| if s.reach > s.before + rule.trend { "up" } else if s.reach < s.before - rule.trend { "down" } else { "flat" }),
            "risk": if quiet || !live { 0.0 } else { round(1.0 - (1.0 - monthly).powi(rule.risk_months)) }, "exposed": x.exposed, "traced": v.omniscient.then_some(x.traced),
        }))
    }).take(rule.campaigns).collect();
    json!({"campaigns": list, "trolls": v.country.and_then(|c| w.info.land(c)).map(|l| round(l.trolls)), "craft": v.country.map(|c| round(moves::craft(w, c, rs)))})
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, c: Option<CountryId>, lang: &str) -> Option<Result<Value, String>> {
    Some(match method {
        "narratives" => c.or(v.country).ok_or("name a country".to_string()).map(|c| narratives(w, ctx, v, c, lang)),
        "campaigns" => Ok(campaigns(w, ctx, v, c, lang)),
        _ => return None,
    })
}

fn source(w: &World, d: &GameData, lang: &str, e: E) -> String {
    let name = w.name(d, e, lang);
    let E::Person(p) = e else { return name };
    let x = w.person(p);
    format!("{name} ({})", d.text(lang, &x.office.map(|o| format!("office.{}", o.id())).unwrap_or_else(|| crate::make::role_key(x))))
}

pub fn headlines(w: &World, d: &GameData, c: CountryId, free: f64, slants: &[i8], rng: &mut Rng) -> Vec<(String, &'static str, Args, f64, Option<i8>)> {
    let rule = &rules(d).polls;
    let b = book(d);
    let mut list: Vec<(&Narrative, &Spot)> = w.info.list.iter().filter_map(|n| n.spot(c).filter(|s| s.reach > rule.headline_from).map(|s| (n, s))).collect();
    let mut out = vec![];
    for _ in 0..2 {
        let Some(i) = rng.weighted(&list.iter().map(|(n, s)| (s.reach + rule.headline[0] * (s.reach - s.before).max(0.0)) * (rule.headline[1] + b.kind(&n.kind).heat)).collect::<Vec<_>>()) else { break };
        let (n, s) = list.remove(i);
        let k = b.kind(&n.kind);
        let mut args = super::rise::args(n);
        for (key, tail) in [("a_story", ""), ("a_claim", ".claim"), ("a_press", ".press")] { args.insert(key.into(), json!(format!("#story.info.{}{tail}", n.kind))); }
        if let Some(t) = n.against.and_then(|t| w.info.find(t)) { args.insert("other".into(), json!(format!("#story.info.{}", t.kind))); } else if n.kind == "rebuttal" { continue; }
        let sec = match n.kind.as_str() { "prices" | "jobs" | "bank_panic" | "elites" => "economy", "crime_wave" => "crime", "enemy_gates" | "ally_betrayal" | "war_guilt" | "foreign_model" | "invincible_foe" => "world", _ => "politics" };
        let side = spread::side(k, n, c);
        let (push, doubt) = if side < 0.0 { (-1, 1) } else if side > 0.0 { (1, -1) } else { (0, 0) };
        let can = |s: i8| slants.contains(&s) && (s >= 0 || free > rule.push_free);
        if push != 0 && can(push) { out.push((format!("press.info.push.{}", rng.below(rule.push_texts)), sec, args.clone(), s.reach, Some(push))); } else if side >= 0.0 || free > rule.report_free { out.push((format!("press.info.report.{}", rng.below(rule.report_texts)), sec, args.clone(), s.reach, slants.contains(&0).then_some(0))); }
        if doubt != 0 && can(doubt) && (doubt > 0 || n.truth < rule.doubt_truth) { out.push((format!("press.info.doubt.{}", rng.below(rule.report_texts)), "politics", args, s.reach * rule.doubt_reach, Some(doubt))); }
    }
    out
}
