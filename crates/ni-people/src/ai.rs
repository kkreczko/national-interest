use crate::{attitude::*, make::*, ops::*, press};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub fn exposure(w: &World, ctx: &Ctx, c: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
    let d = ctx.data;
    let co = w.country(c);
    let mut sum: BTreeMap<(E, String), f64> = BTreeMap::new();
    let mut add = |e: E, m: f64, k: &str| if m.abs() > 0.004 { *sum.entry((e, format!("why.people.{k}"))).or_default() += m; };
    let agency = |i: u8| E::Agency(c, i);
    let gangs: Vec<(E, f64, &Gang)> = w.gangs.iter().filter_map(|g| { let s = if g.home == c { 1.0 } else { g.presence.iter().find(|p| p.0 == c).map_or(0.0, |p| p.1) }; (s > 0.05).then_some((E::Gang(g.id), s, g)) }).collect();
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => {
                let Some(id) = d.find_policy(policy) else { continue };
                let old = co.policy(id);
                let x = value - old;
                let rel = x / old.max(d.policies[id.i()].max * 0.02).max(1e-6);
                let rel = rel.clamp(-1.0, 1.5);
                match policy.as_str() {
                    "press_freedom" => { for (i, m) in co.media.iter().enumerate() { let state = m.owner == Some(E::Country(c)); add(E::Media(c, i as u8), x * if state { -0.4 } else { 0.4 + 0.8 * m.independence }, "press_freedom"); } add(agency(0), -0.15 * x, "oversight"); add(agency(1), -0.25 * x, "oversight"); }
                    "state_media" | "propaganda" | "spend_culture" => for (i, m) in co.media.iter().enumerate() { let state = m.owner == Some(E::Country(c)); let k = if policy == "spend_culture" { 0.3 * rel } else { x }; add(E::Media(c, i as u8), k * if state { 0.7 } else if policy == "spend_culture" { 0.2 } else { -0.45 * m.independence }, "state_media"); },
                    "internet_control" => { for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -0.6 * x * m.independence, "censorship"); } add(agency(5), 0.3 * x, "powers"); }
                    "spend_intelligence" => { for i in [0, 1, 2, 5] { add(agency(i), 0.6 * rel, "agency_budget"); } }
                    "spend_police" => { add(agency(3), 0.7 * rel, "agency_budget"); for (g, s, _) in &gangs { add(*g, -0.35 * rel * s, "police"); } }
                    "spend_military" => { add(agency(6), 0.8 * rel, "agency_budget"); add(agency(2), 0.4 * rel, "agency_budget"); }
                    "conscription" => add(agency(6), 0.15 * x, "manpower"),
                    "surveillance" => { for i in [0, 1, 3, 5] { add(agency(i), 0.45 * x, "powers"); } for (g, s, _) in &gangs { add(*g, -0.35 * x * s, "surveillance"); } for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -0.25 * x * m.independence, "surveillance"); } }
                    "police_powers" => { add(agency(3), 0.5 * x, "powers"); for (g, s, _) in &gangs { add(*g, -0.4 * x * s, "police"); } }
                    "audit_large" | "audit_small" => add(agency(4), 0.35 * x, "powers"),
                    "judicial_independence" => { add(agency(1), -0.2 * x, "oversight"); add(agency(3), -0.15 * x, "oversight"); for (g, s, _) in &gangs { add(*g, -0.2 * x * s, "courts"); } }
                    "anticorruption" => { for (g, s, _) in &gangs { add(*g, -0.45 * x * s, "anticorruption"); } for i in [3, 4, 6] { add(agency(i), -0.1 * x, "oversight"); } }
                    "cyber_defense" => add(agency(5), 0.6 * x, "agency_budget"),
                    "organized_crime_focus" => { for (g, s, _) in &gangs { add(*g, -0.9 * x * s, "police"); } add(agency(3), 0.2 * x, "powers"); }
                    "sentencing" => for (g, s, _) in &gangs { add(*g, -0.25 * x * s, "courts"); },
                    "border_control" => for (g, s, _) in &gangs { add(*g, -0.45 * x * s, "border"); },
                    "drug_policy" => for (g, s, _) in &gangs { add(*g, 0.35 * x * s, "black_market"); },
                    "cannabis_legal" => for (g, s, _) in &gangs { add(*g, -0.45 * x * s, "black_market"); },
                    _ => {}
                }
            }
            LawOp::GoodLegality { good, legal } => if let Some(id) = d.find_good(good) { for (g, s, gang) in gangs.iter().filter(|g| g.2.goods.contains(&id)) { add(*g, if *legal { -0.8 } else { 0.4 } * s / gang.goods.len().max(1) as f64, "black_market"); } },
            LawOp::ChangeRegime { regime } => if co.politics.regime.democratic() && !regime.democratic() { for (i, m) in co.media.iter().enumerate() { add(E::Media(c, i as u8), -0.8 * m.independence, "press_freedom"); } },
            _ => {}
        }
    }
    sum.into_iter().map(|((target, key), m)| Exposure { target, magnitude: m.clamp(-1.0, 1.0), money: 0.0, key }).collect()
}

pub fn candidates(w: &World, ctx: &Ctx, a: CountryId) -> Vec<Candidate> {
    let co = w.country(a);
    if !co.full() || co.services.points < 2.0 { return vec![]; }
    let d = ctx.data;
    let v = Viewer { country: Some(a), omniscient: false };
    let own = E::Country(a);
    let own_ref = json!(own);
    let Some(lead) = w.people.get(co.politics.leader().i()) else { return vec![] };
    let t = lead.traits;
    let free = policy(w, d, a, "press_freedom");
    let scruple = 0.5 * t.integrity + if co.politics.regime.democratic() { 0.35 } else { 0.0 };
    let mut out: Vec<Candidate> = vec![];
    let mut put = |act: &str, params: Value, goals: &[(&str, f64)], args: Args| {
        let mut value: BTreeMap<String, f64> = goals.iter().map(|(k, x)| (k.to_string(), *x)).collect();
        let wrong = kind(act).map_or(0.2, |k| k.wrong);
        *value.entry("ideology".into()).or_default() -= wrong * scruple * 0.8;
        out.push(Candidate { action: format!("people.{act}"), params, value, key: format!("why.ai.people.{act}"), args });
    };
    let me = |p: PersonId| json!(E::Person(p));
    for f in co.services.findings.iter().filter(|f| f.key == "finding.people.conspirator" && w.date.months_since(f.date) < 6).take(2) {
        if let E::Person(p) = f.about { if w.person(p).active() && w.person(p).country == a { put("arrest", json!({"person": me(p)}), &[("survival", 0.55), ("stability", 0.25)], args! {"who" => f.about}); } }
    }
    let mut gone: Vec<PersonId> = vec![];
    let mut sacked: Vec<Candidate> = vec![];
    for f in co.services.findings.iter().filter(|f| f.key == "finding.people.leaker" && w.date.months_since(f.date) < 6) {
        let E::Person(p) = f.about else { continue };
        let x = w.person(p);
        if !x.active() || x.country != a || p == lead.id || gone.contains(&p) { continue; }
        gone.push(p);
        if matches!(x.employer, Some(E::Agency(..))) { put("punish", json!({"person": me(p), "how": "dismiss"}), &[("survival", 0.5), ("stability", 0.2)], args! {"who" => f.about}); }
        else if let Some(o) = x.office.filter(|o| *o != Office::OppositionLeader) { sacked.push(Candidate { action: "politics.dismiss".into(), params: json!({"office": o.id()}), value: [("survival".to_string(), 0.5), ("stability".to_string(), 0.15)].into_iter().collect(), key: "why.ai.people.punish".into(), args: args! {"who" => f.about} }); }
    }
    let mut foes: Vec<(PersonId, f64)> = w.people.iter().filter(|p| p.country == a && p.active() && !p.backbench && p.influence > 0.3 && p.id != lead.id).map(|p| { let seen = p.opinion_of(own) * (0.4 + 0.6 * dossier(w, v, p.id)); (p.id, -seen * p.influence) }).filter(|x| x.1 > 0.08).collect();
    foes.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    let pressure = 0.5 + 0.5 * (1.0 - co.politics.approval);
    for (p, h) in foes.iter().take(3) {
        let x = w.person(*p);
        let who = args! {"who" => E::Person(*p)};
        let dirt = x.secrets.iter().enumerate().filter(|(_, s)| !s.public && s.known_by.contains(&own)).max_by(|a, b| a.1.severity.total_cmp(&b.1.severity)).map(|(i, s)| (i, s.severity));
        match dirt {
            Some((i, s)) if s > 0.45 => put("blackmail", json!({"person": me(*p), "secret": i, "demand": "support"}), &[("survival", 0.9 * h * s * pressure), ("stability", 0.3 * h)], who.clone()),
            Some((i, s)) => put("disclose", json!({"person": me(*p), "secret": i, "audience": "public"}), &[("survival", 0.6 * h * s * pressure)], who.clone()),
            None => put("gather", json!({"person": me(*p)}), &[("survival", 0.35 * h * pressure), ("security", 0.1 * h)], who.clone()),
        }
        if x.party.is_some() || x.office.is_some() { put("deal", json!({"person": me(*p), "demand": "support"}), &[("stability", 0.5 * h), ("survival", 0.3 * h)], who.clone()); }
        if free < 0.35 && t.aggression > 0.5 { put("intimidate", json!({"person": me(*p), "against": if t.aggression > 0.7 { "person" } else { "property" }}), &[("survival", 1.1 * h * pressure), ("power", 0.3 * h)], who.clone()); }
        if free < 0.25 && *h > 0.35 && t.aggression > 0.65 && t.integrity < 0.35 { put("assassinate", json!({"person": me(*p), "method": "accident"}), &[("survival", 1.6 * h * pressure), ("power", 0.4)], who); }
    }
    let bold = free < 0.6 || t.integrity < 0.4;
    let ours = |q: &Inquiry| bold && (q.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.actor == a) || match q.about { E::Person(p) => { let x = w.person(p); x.country == a && (x.office.is_some_and(|o| o != Office::OppositionLeader) || x.party.is_some_and(|i| co.politics.governing(i))) } E::Country(c) => c == a, _ => false });
    for (c, m, n, q) in w.countries.iter().flat_map(|c| c.media.iter().enumerate().flat_map(move |(m, o)| o.inquiries.iter().enumerate().map(move |(n, q)| (c.id, m, n, q)))).filter(|(c, _, _, q)| !q.killed && press::knows_inquiry(w, a, *c, q) && ours(q)).take(2) {
        let method = if c == a && free < 0.4 { "pressure" } else if t.integrity < 0.45 { "money" } else { "favor" };
        put("kill_story", json!({"media": E::Media(c, m as u8), "story": n, "method": method}), &[("survival", 0.4), ("stability", 0.15)], args! {"who" => E::Person(q.journalist)});
    }
    let mut rivals: Vec<(CountryId, f64)> = w.country_ids().filter(|x| *x != a && w.country(*x).full()).map(|x| (x, -w.diplomacy.score(a, x) / 100.0 + 0.5 * w.diplomacy.threat(a, x) + if at_war(w, a, x) { 0.6 } else { 0.0 })).filter(|x| x.1 > 0.25).collect();
    rivals.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    for (n, (r, h)) in rivals.iter().take(3).enumerate() {
        let there = json!(E::Country(*r));
        let it = w.country(*r);
        let args = args! {"country" => E::Country(*r)};
        if !co.services.focus.contains(r) { put("focus", json!({"country": there, "on": true}), &[("security", 0.25 * h)], args.clone()); }
        if n > 1 { continue; }
        if co.services.cyber > 0.45 { put("cyberattack", json!({"country": there, "sector": if at_war(w, a, *r) { "military" } else { "government" }}), &[("security", 0.35 * h), ("power", 0.25 * h)], args.clone()); }
        if co.services.foreign > 0.4 {
            if !w.info.campaigns.iter().any(|c| c.actor == a && c.target == *r && c.until > w.date) {
                let bluff = co.military.nukes == 0 || co.military.nuke_reliability > 0.5;
                let soft = (1.0 - it.society.trust) * policy(w, d, *r, "press_freedom").max(0.3);
                let mut order = json!({"country": there});
                if bluff { order["metric"] = json!("military"); order["level"] = json!(0.9); order["subject"] = own_ref.clone(); }
                put("disinformation", order, &[("security", 0.2 * h), ("power", 0.35 * h * soft)], args.clone());
            }
            if it.politics.regime.democratic() || it.politics.parties.len() > 1 {
                let mine = gov(w, a).views;
                if let Some(i) = (0..it.politics.parties.len()).filter(|i| !it.politics.governing(*i as u8) && !it.politics.parties[*i].banned).min_by(|x, y| view_distance(&it.politics.parties[*x].views, &mine).total_cmp(&view_distance(&it.politics.parties[*y].views, &mine))) { put("fund_party", json!({"party": E::Party(*r, i as u8)}), &[("power", 0.4 * h), ("security", 0.15 * h)], args.clone()); }
            }
            let post = |p: &Person| p.office.is_some() || matches!(p.roles[0], Role::Officer | Role::Spy);
            if let Some(p) = w.people.iter().filter(|p| p.country == *r && p.active() && p.influence > 0.25 && post(p) && Some(p.id) != Some(it.politics.leader()) && !w.ties.of(E::Person(p.id)).any(|t| t.to == own && t.kind == TieKind::Agent)).max_by(|x, y| { let f = |p: &Person| p.influence - 0.5 * p.opinion_of(E::Country(*r)); f(x).total_cmp(&f(y)).then(y.id.cmp(&x.id)) }) {
                let budget = it.econ.m.fx.max(1e-6).recip() * co.econ.m.fx.max(1e-6) * income_unit(w, *r) * 20.0;
                let act = if at_war(w, a, *r) && p.roles.contains(&Role::Officer) { "turn_officer" } else { "recruit" };
                put(act, json!({"person": me(p.id), "budget": budget}), &[("security", 0.45 * h), ("power", 0.1 * h)], args! {"who" => E::Person(p.id), "country" => E::Country(*r)});
            }
            let plotter = !co.politics.regime.democratic() || co.services.foreign > 0.7 && !it.politics.regime.democratic() && t.integrity < 0.5;
            if plotter && *h > 0.7 && it.politics.legitimacy < 0.5 && t.aggression > 0.5 { put("support_coup", json!({"country": there}), &[("power", 0.7 * h), ("security", 0.3 * h)], args.clone()); }
            if at_war(w, a, *r) { put("sabotage", json!({"region": E::Region(it.capital), "what": "rail"}), &[("security", 0.6), ("power", 0.3)], args.clone()); }
        }
        if co.services.cyber > 0.5 && co.econ.m.debt > co.econ.m.gdp && (!co.politics.regime.democratic() || t.integrity < 0.3) && w.crypto.iter().any(|x| x.holdings.iter().any(|y| y.0 == E::Country(*r) && y.1 > 0.0)) { put("steal_crypto", json!({"holder": there}), &[("wealth", 0.45), ("power", 0.1)], args); }
    }
    out.extend(sacked);
    out.extend(crate::info::minds::candidates(w, ctx, a, scruple));
    out
}
