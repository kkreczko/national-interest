use crate::rules::rules;
use crate::{attitude::*, crew, make::*, ops::*, press};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use EntityRef as E;

pub fn exposure(w: &World, ctx: &Ctx, c: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
    let rule = &rules(ctx.data).ai;
    let d = ctx.data;
    let co = w.country(c);
    let mut sum: BTreeMap<(E, String), f64> = BTreeMap::new();
    let mut add = |e: E, m: f64, k: &str| if m.abs() > rule.exposure_least { *sum.entry((e, format!("why.people.{k}"))).or_default() += m; };
    let agency = |i: u8| E::Agency(c, i);
    let gangs: Vec<(E, f64, &Gang)> = w.gangs.iter().filter_map(|g| { let s = if g.home == c { 1.0 } else { g.presence.iter().find(|p| p.0 == c).map_or(0.0, |p| p.1) }; (s > rule.gang_there).then_some((E::Gang(g.id), s, g)) }).collect();
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => {
                let Some(id) = d.find_policy(policy) else { continue };
                let old = co.policy(id);
                let x = value - old;
                let rel = x / old.max(d.policies[id.i()].max * rule.old_least).max(1e-6);
                let rel = rel.clamp(-1.0, rule.change_most);
                match policy.as_str() {
                    "press_freedom" => { for (i, m) in co.media.iter().enumerate() { let state = m.owner == Some(E::Country(c)); add(E::Media(c, i as u8), x * if state { -rule.press_freedom[0] } else { rule.press_freedom[1] + rule.press_freedom[2] * m.independence }, "press_freedom"); } add(agency(0), -rule.press_freedom[3] * x, "oversight"); add(agency(1), -rule.press_freedom[4] * x, "oversight"); }
                    "state_media" | "propaganda" | "spend_culture" => for (i, m) in co.media.iter().enumerate() { let state = m.owner == Some(E::Country(c)); let k = if policy == "spend_culture" { rule.state_media[0] * rel } else { x }; add(E::Media(c, i as u8), k * if state { rule.state_media[1] } else if policy == "spend_culture" { rule.state_media[2] } else { -rule.state_media[3] * m.independence }, "state_media"); },
                    "internet_control" => { for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -rule.internet_control[0] * x * m.independence, "censorship"); } add(agency(5), rule.internet_control[1] * x, "powers"); }
                    "spend_intelligence" => { for i in [0, 1, 2, 5] { add(agency(i), rule.spend_intelligence * rel, "agency_budget"); } }
                    "spend_police" => { add(agency(3), rule.spend_police[0] * rel, "agency_budget"); for (g, s, _) in &gangs { add(*g, -rule.spend_police[1] * rel * s, "police"); } }
                    "spend_military" => { add(agency(6), rule.spend_military[0] * rel, "agency_budget"); add(agency(2), rule.spend_military[1] * rel, "agency_budget"); }
                    "conscription" => add(agency(6), rule.conscription * x, "manpower"),
                    "surveillance" => { for i in [0, 1, 3, 5] { add(agency(i), rule.surveillance[0] * x, "powers"); } for (g, s, _) in &gangs { add(*g, -rule.surveillance[1] * x * s, "surveillance"); } for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -rule.surveillance[2] * x * m.independence, "surveillance"); } }
                    "police_powers" => { add(agency(3), rule.police_powers[0] * x, "powers"); for (g, s, _) in &gangs { add(*g, -rule.police_powers[1] * x * s, "police"); } }
                    "audit_large" | "audit_small" => add(agency(4), rule.audits * x, "powers"),
                    "judicial_independence" => { add(agency(1), -rule.courts[0] * x, "oversight"); add(agency(3), -rule.courts[1] * x, "oversight"); for (g, s, _) in &gangs { add(*g, -rule.courts[2] * x * s, "courts"); } }
                    "anticorruption" => { for (g, s, _) in &gangs { add(*g, -rule.anticorruption[0] * x * s, "anticorruption"); } for i in [3, 4, 6] { add(agency(i), -rule.anticorruption[1] * x, "oversight"); } }
                    "cyber_defense" => add(agency(5), rule.cyber_defense * x, "agency_budget"),
                    "organized_crime_focus" => { for (g, s, _) in &gangs { add(*g, -rule.crime_focus[0] * x * s, "police"); } add(agency(3), rule.crime_focus[1] * x, "powers"); }
                    "sentencing" => for (g, s, _) in &gangs { add(*g, -rule.sentencing * x * s, "courts"); },
                    "border_control" => for (g, s, _) in &gangs { add(*g, -rule.border_control * x * s, "border"); },
                    "drug_policy" => for (g, s, _) in &gangs { add(*g, rule.drug_policy * x * s, "black_market"); },
                    "cannabis_legal" => for (g, s, _) in &gangs { add(*g, -rule.cannabis_legal * x * s, "black_market"); },
                    _ => {}
                }
            }
            LawOp::GoodLegality { good, legal } => if let Some(id) = d.find_good(good) { for (g, s, gang) in gangs.iter().filter(|g| g.2.goods.contains(&id)) { add(*g, if *legal { rule.goods[0] } else { rule.goods[1] } * s / gang.goods.len().max(1) as f64, "black_market"); } },
            LawOp::ChangeRegime { regime } => if co.politics.regime.democratic() && !regime.democratic() { for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -rule.regime_media * m.independence, "press_freedom"); } },
            _ => {}
        }
    }
    sum.into_iter().map(|((target, key), m)| Exposure { target, magnitude: m.clamp(-1.0, 1.0), money: 0.0, key }).collect()
}

pub fn candidates(w: &World, ctx: &Ctx, a: CountryId) -> Vec<Candidate> {
    let rs = rules(ctx.data);
    let rule = &rs.ai;
    let co = w.country(a);
    if !co.full() || co.services.points < rule.points_from { return vec![]; }
    let d = ctx.data;
    let v = Viewer { country: Some(a), omniscient: false };
    let own = E::Country(a);
    let own_ref = json!(own);
    let Some(lead) = w.people.get(co.politics.leader().i()) else { return vec![] };
    let t = lead.traits;
    let free = policy(w, d, a, "press_freedom");
    let scruple = rule.scruple[0] * t.integrity + if co.politics.regime.democratic() { rule.scruple[1] } else { 0.0 };
    let mut out: Vec<Candidate> = vec![];
    let mut put = |act: &str, params: Value, goals: &[(&str, f64)], args: Args| {
        let mut value: BTreeMap<String, f64> = goals.iter().map(|(k, x)| (k.to_string(), *x)).collect();
        let on = params.get("person").and_then(Value::as_str).and_then(|s| s.parse::<E>().ok());
        let outside = on.map_or(0.0, |e| crate::oversight::outside(w, d, a, act, false, e));
        let wrong = kind(act, rs).map_or(rule.wrong_none, |k| crate::oversight::weight(k, outside));
        if outside > 0.0 { *value.entry("survival".into()).or_default() -= outside * free * rs.ops.scandal_pressure; }
        *value.entry("ideology".into()).or_default() -= wrong * scruple * rule.scruple_cost;
        out.push(Candidate { action: format!("people.{act}"), params, value, key: format!("why.ai.people.{act}"), args });
    };
    let me = |p: PersonId| json!(E::Person(p));
    for f in co.services.findings.iter().filter(|f| f.key == "finding.people.conspirator" && w.date.months_since(f.date) < rule.fresh).take(rule.plotters) {
        if let E::Person(p) = f.about { if w.person(p).active() && w.person(p).country == a { put("arrest", json!({"person": me(p)}), &[("survival", rule.arrest[0]), ("stability", rule.arrest[1])], args! {"who" => f.about}); } }
    }
    let caught = crate::intel::spies(w, a).filter(|(p, f)| w.date.months_since(f.date) < rule.fresh && w.person(*p).country == a && w.person(*p).active() && !crate::intel::leads(w, *p));
    let caught: Vec<Candidate> = caught.map(|(p, _)| Candidate { action: "people.arrest".into(), params: json!({"person": me(p)}), value: [("security".to_string(), rule.agent[0]), ("stability".to_string(), rule.arrest[1])].into(), key: "why.ai.people.spy".into(), args: args! {"who" => E::Person(p)} }).collect();
    let mut gone: Vec<PersonId> = vec![];
    let mut sacked: Vec<Candidate> = vec![];
    for f in co.services.findings.iter().filter(|f| f.key == "finding.people.leaker" && w.date.months_since(f.date) < rule.fresh) {
        let E::Person(p) = f.about else { continue };
        let x = w.person(p);
        if !x.active() || x.country != a || p == lead.id || gone.contains(&p) { continue; }
        gone.push(p);
        if matches!(x.employer, Some(E::Agency(..))) { put("punish", json!({"person": me(p), "how": "dismiss"}), &[("survival", rule.punish[0]), ("stability", rule.punish[1])], args! {"who" => f.about}); }
        else if let Some(o) = x.office.filter(|o| *o != Office::OppositionLeader) { sacked.push(Candidate { action: "politics.dismiss".into(), params: json!({"office": o.id()}), value: [("survival".to_string(), rule.sack[0]), ("stability".to_string(), rule.sack[1])].into_iter().collect(), key: "why.ai.people.punish".into(), args: args! {"who" => f.about} }); }
    }
    let mut foes: Vec<(PersonId, f64)> = w.people.iter().filter(|p| p.country == a && p.active() && !p.backbench && p.influence > rule.foe[0] && p.id != lead.id).map(|p| { let seen = p.opinion_of(own) * (rule.foe[1] + rule.foe[2] * dossier(w, v, p.id)); (p.id, -seen * p.influence) }).filter(|x| x.1 > rule.foe[3]).collect();
    foes.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    let pressure = rule.pressure[0] + rule.pressure[1] * (1.0 - co.politics.approval);
    for (p, h) in foes.iter().take(rule.foes) {
        let x = w.person(*p);
        let who = args! {"who" => E::Person(*p)};
        let dirt = x.secrets.iter().enumerate().filter(|(_, s)| !s.public && s.known_by.contains(&own)).max_by(|a, b| a.1.severity.total_cmp(&b.1.severity)).map(|(i, s)| (i, s.severity));
        match dirt {
            Some((i, s)) if s > rule.blackmail_from => put("blackmail", json!({"person": me(*p), "secret": i, "demand": "support"}), &[("survival", rule.blackmail[0] * h * s * pressure), ("stability", rule.blackmail[1] * h)], who.clone()),
            Some((i, s)) => put("disclose", json!({"person": me(*p), "secret": i, "audience": "public"}), &[("survival", rule.disclose * h * s * pressure)], who.clone()),
            None => put("gather", json!({"person": me(*p)}), &[("survival", rule.gather[0] * h * pressure), ("security", rule.gather[1] * h)], who.clone()),
        }
        if x.party.is_some() || x.office.is_some() { put("deal", json!({"person": me(*p), "demand": "support"}), &[("stability", rule.deal[0] * h), ("survival", rule.deal[1] * h)], who.clone()); }
        if free < rule.beat_from[0] && t.aggression > rule.beat_from[1] { put("intimidate", json!({"person": me(*p), "against": if t.aggression > rule.beat_from[2] { "person" } else { "property" }}), &[("survival", rule.beat[0] * h * pressure), ("power", rule.beat[1] * h)], who.clone()); }
        if free < rule.kill_from[0] && *h > rule.kill_from[1] && t.aggression > rule.kill_from[2] && t.integrity < rule.kill_from[3] { put("assassinate", json!({"person": me(*p), "method": "accident"}), &[("survival", rule.kill[0] * h * pressure), ("power", rule.kill[1])], who); }
    }
    let bold = free < rule.bold[0] || t.integrity < rule.bold[1];
    let ours = |q: &Inquiry| bold && (q.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.actor == a) || match q.about { E::Person(p) => { let x = w.person(p); x.country == a && (x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| co.politics.governing(i))) } E::Country(c) => c == a, _ => false });
    for (c, m, n, q) in w.countries.iter().flat_map(|c| c.media.iter().enumerate().flat_map(move |(m, o)| o.inquiries.iter().enumerate().map(move |(n, q)| (c.id, m, n, q)))).filter(|(c, _, _, q)| !q.killed && press::knows_inquiry(w, a, *c, q, rs) && ours(q)).take(rule.stories) {
        let method = if c == a && free < rule.story_way[0] { "pressure" } else if t.integrity < rule.story_way[1] { "money" } else { "favor" };
        put("kill_story", json!({"media": E::Media(c, m as u8), "story": n, "method": method}), &[("survival", rule.story[0]), ("stability", rule.story[1])], args! {"who" => E::Person(q.journalist)});
    }
    let able = means(w, d, a);
    let expected = crate::files::choose::usual(w, a);
    let mut rivals: Vec<(CountryId, f64)> = w.country_ids().filter(|x| *x != a && w.country(*x).full()).map(|x| (x, w.diplomacy.design(a, x)[0] * able)).filter(|x| x.1 > 0.0).collect();
    rivals.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    for (n, (r, h)) in rivals.iter().enumerate() {
        let there = json!(E::Country(*r));
        let it = w.country(*r);
        let args = args! {"country" => E::Country(*r)};
        let ground = crate::station::at(w, d, a, *r);
        let risk = |id: &str| kind(id, rs).map_or(0.0, |k| -(w.diplomacy.design(a, *r)[1] * k.wrong + w.diplomacy.dread(a, *r)) * traced(w, a, *r, k, true, rs));
        if n < rule.rivals && let Some(p) = crate::files::choose::unread(w, a, *r) { put("gather", json!({"person": me(p)}), &{ let g = h * w.person(p).influence * policy(w, d, *r, "press_freedom") * expected; [("security", rule.gather[1] * h * w.person(p).influence + rule.lie[0] * g + risk("gather")), ("power", rule.lie[1] * g)] }, args! {"who" => E::Person(p)}); }
        if n < rule.rivals && !co.services.focus.contains(r) { put("focus", json!({"country": there, "on": true}), &[("security", rule.focus * h)], args.clone()); }
        for (sector, part) in &crew::rules(d).sectors {
            let new = if matches!(sector.as_str(), "government" | "military") { 1.0 - f64::from(co.services.intel.get(r.i()).copied().unwrap_or(0.0)) } else { 1.0 };
            let g = h * new * if at_war(w, a, *r) && sector == "military" { 1.0 } else { *part };
            let eyes = if matches!(sector.as_str(), "government" | "military") { rule.cyber[0] * h * new * *part } else { 0.0 };
            let spent = if crate::hold::access(w, a, *r, sector).is_some() { eyes } else { 0.0 };
            if eyes > 0.0 { put("implant", json!({"country": there, "sector": sector}), &[("security", eyes + risk("implant"))], args.clone()); }
            put("cyberattack", json!({"country": there, "sector": sector}), &[("security", rule.cyber[0] * g + risk("cyberattack") - spent), ("power", rule.cyber[1] * g)], args.clone());
        }
        if !w.info.campaigns.iter().any(|c| c.actor == a && c.target == *r && c.until > w.date) {
            let bluff = co.military.nukes == 0 || co.military.nuke_reliability > rule.bluff_from;
            let soft = (1.0 - it.society.trust) * policy(w, d, *r, "press_freedom").max(rule.soft_least);
            let mut order = json!({"country": there});
            if bluff { order["metric"] = json!("military"); order["level"] = json!(rule.bluff_level); order["subject"] = own_ref.clone(); }
            put("disinformation", order, &[("security", rule.lie[0] * h + risk("disinformation")), ("power", rule.lie[1] * h * soft)], args.clone());
        }
        if co.econ.x.funding < 1.0 && (!co.politics.regime.democratic() || t.integrity < rule.steal_from) && w.crypto.iter().any(|x| x.holdings.iter().any(|y| y.0 == E::Country(*r) && y.1 > 0.0)) { put("steal_crypto", json!({"holder": there}), &[("wealth", rule.steal[0] * (1.0 - co.econ.x.funding)), ("power", rule.steal[1] * (1.0 - co.econ.x.funding)), ("security", risk("steal_crypto"))], args.clone()); }
        if n > 1 { continue; }
        if it.politics.regime.democratic() || it.politics.parties.len() > 1 {
            let mine = gov(w, a, rs).views;
            if let Some(i) = (0..it.politics.parties.len()).filter(|i| !it.politics.governing(*i as u8) && !it.politics.parties[*i].banned).min_by(|x, y| view_distance(&it.politics.parties[*x].views, &mine).total_cmp(&view_distance(&it.politics.parties[*y].views, &mine))) { put("fund_party", json!({"party": E::Party(*r, i as u8)}), &[("power", rule.party[0] * h * ground), ("security", (rule.party[1] * h + risk("fund_party")) * ground)], args.clone()); }
        }
        let what = if it.services.pressure.strike > it.services.pressure.protest { "union" } else { "protest" };
        put("rouse", json!({"country": there, "what": what}), &[("power", rule.party[0] * h * it.unrest().max(it.politics.revolt) * ground), ("security", (rule.party[1] * h + risk("rouse")) * ground)], args.clone());
        let plotter = !co.politics.regime.democratic() || !it.politics.regime.democratic() && t.integrity < rule.coup_abroad;
        if plotter && *h > rule.coup_from[0] && it.politics.legitimacy < rule.coup_from[1] && t.aggression > rule.coup_from[2] { put("support_coup", json!({"country": there}), &[("power", rule.coup[0] * h * ground), ("security", (rule.coup[1] * h + risk("support_coup")) * ground)], args.clone()); }
        if at_war(w, a, *r) { put("sabotage", json!({"region": E::Region(it.capital), "what": "rail"}), &[("security", rule.sabotage[0]), ("power", rule.sabotage[1])], args.clone()); }
    }
    let burnt: BTreeSet<PersonId> = w.ops.iter().filter(|o| crate::hold::offer(o) && (o.published.is_some() || o.actor == a && (o.status == OpStatus::Failed || crate::hold::going(o)))).filter_map(|o| if let E::Person(p) = o.target { Some(p) } else { None }).collect();
    let mut watched: Vec<(CountryId, f64)> = w.country_ids().filter(|x| *x != a && w.country(*x).full()).map(|x| { let k = w.diplomacy.design(a, x); (x, (k[0] + k[2]) * able * (1.0 - f64::from(co.services.intel.get(x.i()).copied().unwrap_or(0.0)))) }).filter(|x| x.1 > 0.0).collect();
    watched.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    for (r, h) in watched.iter().take(crew::free(w, d, a)) {
        let it = w.country(*r);
        let post = |p: &Person| p.office.is_some() || matches!(p.roles[0], Role::Officer | Role::Spy);
        let ground = crate::station::at(w, d, a, *r);
        let budget = it.econ.m.fx.max(1e-6).recip() * co.econ.m.fx.max(1e-6) * income_unit(w, *r) * rule.agent_pay;
        let sight = f64::from(co.services.intel.get(r.i()).copied().unwrap_or(0.0));
        let handle = |p: &Person| hook(p, a) > 0.0 || p.opinion_of(E::Country(p.country)) * dossier(w, v, p.id) < 0.0;
        let price = |act: &str| kind(act, rs).map_or(0.0, |k| (w.diplomacy.design(a, *r)[1] * k.wrong + w.diplomacy.dread(a, *r)) * traced(w, a, *r, k, true, rs));
        let seen = w.ops.iter().filter(|o| o.actor == *r && o.detected_by.contains(&a) && target_country(w, o.target) == Some(a)).count() as f64;
        let need = |place: &str| match place { "staff" => w.diplomacy.threat(a, *r), "service" => seen / (1.0 + seen), _ => 1.0 };
        let best = crate::station::PLACES.into_iter().filter(|x| !crate::hold::source(w, a, *r, x) && !crate::station::wary(w, d, *r, x)).map(|x| (x, need(x) * crate::station::willing(w, d, a, *r, x, budget))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((place, _)) = best {
            let need = need(place);
            put("source", json!({"country": json!(E::Country(*r)), "place": place, "budget": budget}), &[("security", (rule.agent[0] * h * need - price("source")) * ground), ("power", rule.agent[1] * h * need * ground)], args! {"country" => E::Country(*r), "place" => format!("#place.{place}")});
        }
        let worth = |p: &Person| p.influence * chance(recruit_margin(w, a, p.id, &seen_traits(w, v, p.id, rs), budget, rs), rs) * if crate::hold::guarded(w, *r, E::Person(p.id)) { 1.0 - sight } else { 1.0 };
        if let Some(p) = w.people.iter().filter(|p| p.country == *r && p.active() && p.influence > rule.target && post(p) && handle(p) && !crate::intel::leads(w, p.id) && !burnt.contains(&p.id) && !w.ties.of(E::Person(p.id)).any(|t| t.to == own && t.kind == TieKind::Agent)).max_by(|x, y| worth(x).total_cmp(&worth(y)).then(y.id.cmp(&x.id))) {
            let act = if at_war(w, a, *r) && p.roles.contains(&Role::Officer) { "turn_officer" } else { "recruit" };
            put(act, json!({"person": me(p.id), "budget": budget}), &[("security", (rule.agent[0] * h - price(act)) * ground), ("power", rule.agent[1] * h * ground)], args! {"who" => E::Person(p.id), "country" => E::Country(*r)});
        }
    }
    for (e, o) in crate::hold::exposed(w, a, d) { put("protect", json!({"what": e}), &[("security", rule.focus * kind(&o.kind, rs).map_or(rule.wrong_none, |k| k.wrong))], args! {"target" => e}); }
    let theft = |o: CountryId| { let k = w.diplomacy.design(a, o); (able * (1.0 + k[0]), kind("steal_tech", rs).map_or(0.0, |x| (k[1] * x.wrong + w.diplomacy.dread(a, o)) * traced(w, a, o, x, true, rs))) };
    if let Some(x) = ni_tech::theft_wish(w, d, a, theft) {
        let (own, rival, price) = (x.worth * able, x.worth * able * w.diplomacy.design(a, x.from)[0], theft(x.from).1);
        let goals = if x.goal == "security" { vec![("security", own + rival - price)] } else { vec![(x.goal, own), ("security", rival - price)] };
        put("steal_tech", json!({"country": E::Country(x.from), "field": x.field}), &goals, args! {"country" => E::Country(x.from), "field" => format!("#tech.field.{}", x.field)});
    }
    if let Some((g, x)) = crate::interest::chest::plan(w, ctx, a) {
        let p = E::Party(a, g.party);
        let mut order = json!({"amount": g.amount, "party": p, "way": g.way.id()});
        if let Some(v) = g.via { order["via"] = me(v); }
        put("fund_campaign", order, &[("survival", rs.campaign.worth * x)], args! {"party" => p});
    }
    let near: Vec<(CountryId, f64)> = rivals.iter().take(rule.rivals).copied().collect();
    let weak: Vec<(PersonId, f64)> = foes.iter().take(rule.foes).copied().collect();
    out.extend(crate::files::choose::candidates(w, ctx, a, scruple, &weak, pressure, &near));
    out.extend(sacked);
    out.extend(caught);
    out.extend(crate::info::minds::candidates(w, ctx, a, scruple));
    out
}
