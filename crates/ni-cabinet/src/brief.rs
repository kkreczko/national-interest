use crate::{fields, steer, view::Q};
use ni_core::prelude::*;

const ABROAD: [&str; 4] = ["foreign", "defence", "staff", "services"];

fn news(w: &World, ctx: &Ctx, me: CountryId, sees: impl Fn(&Event) -> bool) -> Vec<String> {
    let (lang, r) = (&w.settings.lang, &MindRules::of(ctx.data).news);
    w.events.iter().rev().take_while(|e| w.date.months_since(e.date) <= r.months).filter(|e| sees(e) && e.importance >= if e.countries.contains(&me) { r.own } else { r.other }).take(r.most).map(|e| format!("{}-{:02}: {}", e.date.year(), e.date.month(), w.render(ctx.data, lang, &format!("event.{}.title", e.key), &e.args))).collect()
}
pub fn public_news(w: &World, ctx: &Ctx, me: CountryId) -> Vec<String> { news(w, ctx, me, |e| e.visibility == Visibility::Public) }

pub fn briefing(w: &World, ctx: &Ctx, me: CountryId, field: &str, who: PersonId) -> Value {
    let lang = w.settings.lang.as_str();
    let past = &MindRules::of(ctx.data).news;
    let round = |x: f64| (x * 100.0).round() / 100.0;
    let (co, p) = (w.country(me), w.person(who));
    let b = &co.politics.cabinet;
    let q = Q { w, ctx, c: me, lang, all: false };
    let text = |k: String| ctx.data.text(lang, &k).to_string();
    let mut out = json!({
        "minister": {"name": p.called(lang), "age": p.age(w.date), "integrity": round(p.traits.integrity), "ambition": round(p.traits.ambition), "loyalty": round(p.traits.loyalty), "courage": round(p.traits.courage), "skill_in_this_post": round(steer::skill(w, ctx.data, me, field)), "patience_with_the_leader": text(format!("cabinet.mood.{}", q.mood(b.strain.get(&who).copied().unwrap_or(0.0))))},
        "priorities_of_the_leader_in_order": b.priorities.iter().map(|k| text(format!("cabinet.priority.{k}"))).collect::<Vec<_>>(),
        "standing_instructions_of_the_leader": b.orders.iter().map(|o| q.order(o)["text"].clone()).collect::<Vec<_>>(),
        "how_the_post_is_run_as_told_to_the_leader": text(format!("cabinet.rein.{}.about", b.rein(field).id())),
        "political_capital_free_for_the_cabinet": (co.politics.capital - b.reserve).max(0.0).round(),
        "what_this_post_did_lately": b.deeds.iter().rev().filter(|d| d.field == field).take(past.past).map(|d| w.render(ctx.data, lang, &d.key, &d.args)).collect::<Vec<_>>(),
        "refused_by_the_leader_lately": b.matters.iter().rev().filter(|m| m.field == field && m.state == ReferralState::Declined && m.closed.is_some_and(|d| w.date.months_since(d) < past.refused_months)).take(past.past).map(|m| w.render(ctx.data, lang, &m.key, &m.args)).collect::<Vec<_>>(),
    });
    let state = ni_nations::briefing(w, ctx, me);
    let mut keys = vec!["date", "regime", "approval", "stability", "months_to_election", "government", "economy", "top_public_issues", "blocs"];
    if ABROAD.contains(&field) { keys.extend(["military", "countries", "wars", "threats"]); }
    if field == "services" { keys.push("covert_points"); }
    for k in keys { out[k] = state[k].clone(); }
    out["recent_events"] = json!(if field == "services" { news(w, ctx, me, |e| e.visible_to(me)) } else { public_news(w, ctx, me) });
    out
}

pub fn effects(w: &World, ctx: &Ctx, me: CountryId, params: &Value, live: &Preview) -> Vec<Value> {
    let q = Q { w, ctx, c: me, lang: w.settings.lang.as_str(), all: false };
    q.effects(params, Some(live)).into_iter().filter(|x| x["key"] != "budget").map(|x| json!({"figure": x["name"], "change": (x["value"].as_f64().unwrap_or_default() * 1e4).round() / 1e4})).collect()
}

pub fn offers(w: &World, ctx: &Ctx, me: CountryId, field: &str, options: Vec<Candidate>, most: usize, but: Option<&str>) -> Vec<Candidate> {
    let desk = steer::desk(w, ctx, me, options);
    let mut list: Vec<Candidate> = desk.open(field).filter(|o| but.is_none_or(|l| desk.free_of(o, l))).cloned().collect();
    for o in &mut list { o.value.remove("whim"); }
    let co = w.country(me);
    list.sort_by(|a, b| ni_nations::worth(co, b).total_cmp(&ni_nations::worth(co, a)));
    list.truncate(most);
    list
}

pub fn usual_moves(w: &World, ctx: &Ctx, me: CountryId, field: &str, options: Vec<Candidate>, but: Option<&str>) -> Vec<Candidate> {
    let desk = steer::desk(w, ctx, me, options);
    steer::choose(w, ctx, me, &desk).into_iter().map(|x| x.1).filter(|o| but.is_none_or(|l| desk.free_of(o, l)) && fields::of(ctx.data, &o.action, &o.params) == Some(field)).collect()
}

pub fn entrust(w: &World, ctx: &Ctx, me: CountryId, field: &str, options: Vec<Candidate>, wish: &Candidate, reason: &str) -> Result<Command, String> {
    let desk = steer::desk(w, ctx, me, options);
    let o = desk.open(field).find(|o| o.action == wish.action && steer::same(&o.params, &wish.params)).ok_or("this move is no longer possible")?.clone();
    let co = w.country(me);
    let free = (co.politics.capital - co.politics.cabinet.reserve).max(0.0);
    let plain = Command::new(me, Source::Llm, &o.action, o.params.clone());
    let cost = ctx.systems.iter().find(|s| o.action.split('.').next() == Some(s.id())).ok_or("this move is no longer possible")?.preview(w, ctx, &plain)?.cost.capital;
    if cost > free { return Err(format!("not enough political capital: {cost:.0} needed, {free:.0} available")); }
    let case = desk.case(&o).ok_or("this move is no longer possible")?;
    let mut params = o.params.clone();
    if let Some(m) = params.as_object_mut() { m.insert(MIND.into(), json!(w.minds.next)); if !reason.is_empty() { m.insert("_reason".into(), json!(reason)); } }
    let mut open = co.politics.cabinet.open().count();
    let mut cmd = steer::send(w, ctx, me, case, Command::new(me, Source::Llm, &o.action, params), o, &mut open).ok_or("too many matters already wait for the leader")?;
    cmd.params[MIND] = json!(w.minds.next);
    Ok(cmd)
}
