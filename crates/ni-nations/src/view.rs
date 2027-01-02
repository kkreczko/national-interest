use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;

pub fn round(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }
pub fn weariness(w: &World, d: &GameData, me: CountryId, foe: CountryId) -> Value { ni_people::estimate(w, me, foe, "exhaustion", ni_people::rules::rules(d)).map_or(Value::Null, |e| json!({"from": round(e.low, 2), "to": round(e.high, 2)})) }
fn once(list: impl Iterator<Item = String>) -> Vec<String> { let mut out: Vec<String> = vec![]; for x in list { if !out.contains(&x) { out.push(x); } } out }
pub fn known(w: &World, ctx: &Ctx, near: &std::collections::BTreeSet<CountryId>, me: CountryId, x: CountryId) -> Value {
    let lang = &w.settings.lang;
    let c = w.country(x);
    let mut v = json!({"name": w.name(ctx.data, cref(x), lang), "relations": round(w.diplomacy.score(me, x), 0), "threat_to_us": round(w.diplomacy.threat(me, x), 2), "estimated_strength_vs_us": round(known_strength(w, ctx.data, me, x) / strength(w.country(me)).max(1e-6), 2), "trade_share": round(trade_share(w, me, x), 3), "neighbour": near.contains(&x), "allied": allied(w, me, x),
        "nuclear": c.military.nukes > 0, "nuclear_arsenal_believed_working": if c.military.nukes > 0 { json!(round(nuke_belief(w, ctx.data, me, x), 2)) } else { Value::Null }, "credibility_of_their_threats": round(w.diplomacy.resolve[x.i()], 2), "intelligence_quality": round(intel(w, me, x), 2)});
    let foes: Vec<String> = wars_of(w, x).flat_map(|q| if q.attackers.contains(&x) { &q.defenders } else { &q.attackers }).map(|f| w.name(ctx.data, cref(*f), lang)).collect();
    let bonds = once(w.diplomacy.treaties.iter().filter(|t| t.members.contains(&me) && t.members.contains(&x)).map(|t| crate::diplomacy::title(ctx.data, lang, t)));
    for (k, list) in [("fights_against", foes), ("treaties_with_us", bonds)] { if !list.is_empty() { v[k] = json!(list); } }
    for (k, n) in [("our_income_from_firms_there_musd_a_year", ni_economy::held::earned(w, me, x)), ("their_income_from_firms_here_musd_a_year", ni_economy::held::earned(w, x, me)), ("our_income_they_hold_back_musd", ni_economy::held::total(w, x, me)), ("their_income_we_hold_back_musd", ni_economy::held::total(w, me, x))] { if n >= 1.0 { v[k] = json!(n.round()); } }
    for (k, a, b) in [("energy_from_them_nobody_else_can_send", me, x), ("energy_from_us_nobody_else_can_send_them", x, me)] {
        let list: Vec<Value> = ni_economy::needs::of(w, a, b).filter(|n| n.loss as f64 >= ni_economy::needs::rules(ctx.data).shown).map(|n| json!({"good": ctx.data.text(lang, &format!("good.{}", ctx.data.goods[n.good.i()].id)), "share_of_use": round(n.share as f64, 2), "not_replaceable": round(n.gap as f64, 2), "stock_weeks": round(n.weeks as f64, 0), "loss_of_gdp_percent": round(100.0 * n.loss as f64, 1)})).collect();
        if !list.is_empty() { v[k] = json!(list); }
    }
    for (k, n) in [("trade_bans_we_keep_on_them", embargoed(w, me, x)), ("trade_bans_they_keep_on_us", embargoed(w, x, me))] { if n > 0 { v[k] = json!(n); } }
    v
}
pub fn briefing(w: &World, ctx: &Ctx, me: CountryId) -> Value {
    let lang = &w.settings.lang;
    let c = w.country(me);
    let m = &c.econ.m;
    let name = |x: CountryId| w.name(ctx.data, cref(x), lang);
    let names = |v: &[CountryId]| v.iter().map(|x| name(*x)).collect::<Vec<_>>();
    let text = |k: &str| ctx.data.text(lang, k).to_string();
    let mut others: Vec<CountryId> = w.country_ids().filter(|x| *x != me).collect();
    others.sort_by(|a, b| { let f = |x: &CountryId| w.diplomacy.score(me, *x).abs() / 100.0 + 2.0 * trade_share(w, me, *x) + 2.0 * w.diplomacy.threat(me, *x); f(b).total_cmp(&f(a)) });
    let near = &neighbors(w)[me.i()];
    let lead = w.people.get(c.politics.leader().i());
    let before: std::collections::BTreeMap<&str, f64> = ["growth", "inflation", "unemployment", "approval"].into_iter().filter_map(|k| { let v = c.history.get(k)?; Some((k, round(*v.get(v.len().checked_sub(12)?)? as f64, 3))) }).collect();
    let sides = |ours: bool| {
        let po = &c.politics;
        let mut list: Vec<(usize, &Party)> = po.parties.iter().enumerate().filter(|(i, p)| po.governing(*i as u8) == ours && !p.banned && (p.seats > 0 || ours)).collect();
        list.sort_by(|a, b| b.1.seats.cmp(&a.1.seats).then(a.0.cmp(&b.0)));
        let whole = po.parties.iter().map(|p| p.seats).sum::<u32>().max(1) as f64;
        let lean = |p: &Party| { let mut v: Vec<(usize, f64)> = p.views.iter().copied().enumerate().filter(|x| x.1.abs() > 0.15).collect(); v.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs())); v.into_iter().map(|(i, x)| text(&format!("axis.{}.{}", ["econ", "social", "auth", "foreign"][i], if x > 0.0 { "up" } else { "down" }))).collect::<Vec<_>>() };
        list.into_iter().take(4).map(|(_, p)| json!({"party": if lang == "pl" { &p.name_pl } else { &p.name_en }, "seats": round(p.seats as f64 / whole, 2), "polls": round(p.polls, 2), "wants": lean(p)})).collect::<Vec<_>>()
    };
    json!({
        "date": format!("{}-{:02}", w.date.year(), w.date.month()),
        "leader": lead.map(|p| json!({"name": p.called(lang), "ambition": round(p.traits.ambition, 2), "aggression": round(p.traits.aggression, 2), "integrity": round(p.traits.integrity, 2)})),
        "regime": c.politics.regime, "approval": round(c.politics.approval, 2), "stability": round(c.politics.stability, 2), "coup_risk": round(c.politics.coup_risk, 2), "months_to_election": c.politics.next_election.map(|d| d.months_since(w.date)),
        "political_capital": round(c.politics.capital, 0), "covert_points": round(c.services.points, 0),
        "economy": {"growth": round(m.growth, 3), "inflation": round(m.inflation, 3), "unemployment": round(m.unemployment, 3), "debt_to_gdp": round(m.debt / m.gdp.max(1e-9), 2), "budget_balance_to_gdp": round((m.revenue - m.spending) / m.gdp.max(1e-9), 3), "interest_on_new_debt": round(m.bond_yield, 3), "gdp_in_billions_of_dollars": round(m.gdp / m.fx.max(1e-12) / 1e3, 1), "population_in_millions": round(c.population() / 1e3, 1),
            "a_year_ago": before},
        "government": {"in_power": sides(true), "opposition": sides(false)},
        "top_public_issues": c.society.issues.iter().take(3).map(|x| text(&x.0)).collect::<Vec<_>>(),
        "goals": c.ai.goals.iter().map(|(k, v)| (text(&format!("goalname.{k}")), round(*v, 2))).collect::<std::collections::BTreeMap<_, _>>(),
        "blocs": c.blocs,
        "military": {"mobilization": c.military.mobilization, "morale": round(c.military.morale, 2), "supplies": round(c.military.supplies, 2), "nuclear_warheads": c.military.nukes, "own_assessment_they_work": round(c.military.nuke_reliability, 2)},
        "countries": others.iter().take(14).map(|x| known(w, ctx, near, me, *x)).collect::<Vec<_>>(),
        "wars": wars_of(w, me).map(|x| {
            let s = usize::from(x.defenders.contains(&me));
            let foe = if s == 0 { x.defenders[0] } else { x.attackers[0] };
            json!({"attackers": names(&x.attackers), "defenders": names(&x.defenders), "months": w.date.months_since(x.since), "attacker_advantage": round(x.score, 0), "our_exhaustion": round(x.exhaustion[s], 2), "their_exhaustion_as_our_services_judge": weariness(w, ctx.data, me, foe)})
        }).collect::<Vec<_>>(),
        "wars_of_other_states": w.wars.iter().filter(|x| x.until.is_none() && !x.attackers.contains(&me) && !x.defenders.contains(&me)).map(|x| json!({"attackers": names(&x.attackers), "defenders": names(&x.defenders), "months": w.date.months_since(x.since), "attacker_advantage": round(x.score, 0)})).collect::<Vec<_>>(),
        "what_our_services_expect": crate::warn::heard(w, ctx.data, me, lang),
        "our_services": ni_people::station::brief(w, ctx.data, me, lang),
        "threats": w.diplomacy.threats.iter().filter(|t| !t.resolved && (t.to == me || t.from == me)).map(|t| json!({"from": name(t.from), "to": name(t.to), "demand": text(&format!("demand.{}", t.demand)), "means": text(&format!("means.{}", t.action)), "their_words": t.params["text"], "months_left": t.deadline.months_since(w.date)})).collect::<Vec<_>>(),
        "recent_events": once(w.events.iter().rev().take_while(|e| w.date.months_since(e.date) <= 3).filter(|e| e.visible_to(me) && e.importance >= if e.countries.contains(&me) { 35.0 } else { 65.0 }).map(|e| format!("{}-{:02}: {}", e.date.year(), e.date.month(), w.render(ctx.data, lang, &format!("event.{}.title", e.key), &e.args)))).into_iter().take(12).collect::<Vec<_>>(),
        "our_recent_moves": c.ai.log.iter().rev().take(6).map(|x| x.1.clone()).collect::<Vec<_>>(),
    })
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let lang = &w.settings.lang;
    let who = |k: &str| p[k].as_str().and_then(|x| ctx.data.find_country(x)).or_else(|| p[k].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)));
    let me = who("country").or(v.country);
    let text = |k: &str| ctx.data.text(lang, k).to_string();
    Some(match method {
        "relations" => { let Some(me) = me else { return Some(Err("choose a country".into())) }; Ok(json!(w.country_ids().filter(|x| *x != me).map(|x| json!({"country": x, "score": round(w.diplomacy.score(me, x), 1), "trust": if v.sees(me) { json!(round(w.diplomacy.trust(me, x), 2)) } else { Value::Null }, "threat": if v.sees(me) { json!(round(w.diplomacy.threat(me, x), 2)) } else { Value::Null }, "trade": round(trade_share(w, me, x), 4), "income": [ni_economy::held::earned(w, me, x).round(), ni_economy::held::earned(w, x, me).round()], "held": [ni_economy::held::total(w, x, me).round(), ni_economy::held::total(w, me, x).round()], "need": [round(ni_economy::needs::loss(w, me, x), 4), round(ni_economy::needs::loss(w, x, me), 4)], "allied": allied(w, me, x), "war": at_war(w, me, x), "broken": crate::pacts::broken(w, me, x), "sanctions": [embargoed(w, me, x), embargoed(w, x, me)], "credibility": round(w.diplomacy.resolve[x.i()], 2)})).collect::<Vec<_>>())) }
        "warnings" => { let Some(me) = me else { return Some(Err("choose a country".into())) }; if !v.sees(me) { return Some(Err("these are another country's services".into())); } Ok(crate::warn::view(w, ctx.data, me, p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(lang))) }
        "orgs" => Ok(crate::orgs::query(w, ctx, v, me)),
        "deals" => { let Some(me) = me else { return Some(Err("choose a country".into())) }; Ok(crate::deals::view(w, ctx, v, me)) }
        "answers" => { let Some(me) = me else { return Some(Err("choose a country".into())) }; Ok(crate::answers::view(w, ctx, me)) }
        "treaties" => Ok(json!(w.diplomacy.treaties.iter().filter(|t| me.is_none_or(|m| t.members.contains(&m)) && (!t.secret || t.members.iter().any(|m| v.sees(*m)))).map(|t| json!({"kind": kind_id(t.kind), "text": crate::diplomacy::title(ctx.data, lang, t), "members": t.members, "since": t.since, "until": t.until, "secret": t.secret, "pays": t.support().map(|(from, _, p)| json!({"from": from, "musd": round(p.share * usd(w.country(from), w.country(from).econ.m.gdp), 0)}))})).collect::<Vec<_>>())),
        "wars" => Ok(json!(w.wars.iter().map(|x| json!({"name": if x.name.is_empty() { w.render(ctx.data, lang, "war.generic", &args! {"a" => cref(x.attackers[0]), "b" => cref(x.defenders[0])}) } else { text(&x.name) }, "attackers": x.attackers, "defenders": x.defenders, "since": x.since, "until": x.until, "outcome": x.outcome.as_ref().map(|o| text(&format!("peace.{o}"))), "score": round(x.score, 1), "exhaustion": x.exhaustion, "losses": x.losses.map(|l| (l / 1000.0).round()), "civilian": (x.civilian / 1000.0).round(), "front": x.front, "goal": text(&format!("goal.{}", x.goal))})).collect::<Vec<_>>())),
        "threats" => Ok(json!(w.diplomacy.threats.iter().filter(|t| !t.resolved && (t.nuclear || t.action == "war" || v.sees(t.from) || v.sees(t.to))).map(|t| json!({"id": t.id, "from": t.from, "to": t.to, "demand": text(&format!("demand.{}", t.demand)), "means": text(&format!("means.{}", t.action)), "text": t.params["text"], "made": t.made, "deadline": t.deadline, "nuclear": t.nuclear, "believed": if v.omniscient { json!(round(t.believed, 2)) } else { Value::Null }})).collect::<Vec<_>>())),
        "offers" => Ok(json!(w.diplomacy.offers.iter().filter(|o| v.sees(o.to) || v.sees(o.from)).collect::<Vec<_>>())),
        "accession" => { let Some(me) = me else { return Some(Err("choose a country".into())) }; let founded: Vec<&str> = w.diplomacy.founded.iter().map(|f| f.name.as_str()).filter(|n| w.countries.iter().any(|c| c.in_bloc(n))).collect(); Ok(json!(BLOCS.iter().copied().chain(founded.iter().copied()).map(|b| json!({"bloc": b, "founded": founded.contains(&b), "members": w.countries.iter().filter(|c| c.in_bloc(b)).map(|c| c.id).collect::<Vec<_>>(), "stances": w.diplomacy.stands.iter().filter(|s| s.country == me && s.bloc == b).map(|s| json!({"topic": s.topic, "name": text(&format!("topic.{}", s.topic)), "support": s.support})).collect::<Vec<_>>(), "blocked": crate::pacts::TOPICS.iter().filter(|_| matches!(b, "EU" | "EAEU")).map(|t| json!({"name": text(&format!("topic.{t}")), "against": round(crate::pacts::against(w, b, t, None), 2)})).collect::<Vec<_>>(), "member": w.country(me).in_bloc(b), "progress": w.diplomacy.accessions.iter().find(|a| a.country == me && a.bloc == b).map(|a| round(a.progress, 3)), "terms": bloc_terms(w, ctx, me, b).iter().map(|(k, x)| json!({"key": k, "text": text(k), "value": round(*x, 2)})).collect::<Vec<_>>()})).collect::<Vec<_>>())) }
        "military" => { let Some(x) = me else { return Some(Err("choose a country".into())) }; let c = w.country(x); Ok(if v.sees(x) { let mut o = json!(c.military); o["strength"] = json!(round(strength(c), 1)); o } else { let Some(m) = v.country else { return Some(Err("no data".into())) }; json!({"estimated": true, "strength": round(known_strength(w, ctx.data, m, x), 1), "intel": round(intel(w, m, x), 2), "mobilization": c.military.mobilization, "nuclear": c.military.nukes > 0, "nuke_belief": round(nuke_belief(w, ctx.data, m, x), 2), "program": intel(w, m, x) > 0.5 && c.military.nuke_program > 0.0}) }) }
        "ai" => { let Some(x) = me else { return Some(Err("choose a country".into())) }; if !v.sees(x) { return Some(Err("you do not know this country's plans".into())); } let a = &w.late().country(x).ai; Ok(json!({"plan": text(&a.plan), "goals": a.goals.iter().map(|(k, v)| json!({"key": k, "text": text(&format!("goalname.{k}")), "value": round(*v, 2)})).collect::<Vec<_>>(), "log": a.log})) }
        _ => return None,
    })
}
