use crate::{rules::{Rules, rules}, abroad::near_or_far, act::knows, border, ends, facts::*};
use ni_core::prelude::*;

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let rule = rules(ctx.data);
    if !w.conflict.ready || !w.country(me).alive() { return vec![]; }
    let c = w.country(me);
    let mut out: Vec<Candidate> = vec![];
    let mut add = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: action.into(), params, key: format!("option.conflict.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let hawk = ni_nations::aggression(w, me);
    let free = c.politics.regime.democratic();
    let s = w.conflict.stances.get(&me).copied().unwrap_or_default();
    let when = format!("{}", w.date.0 / 12);
    let own: Vec<&Movement> = w.conflict.of(me).filter(|m| m.against() == me && !(matches!(m.band, Band::Militia | Band::Mercenary) && m.foe.is_none())).collect();
    let toll: f64 = own.iter().map(|m| m.toll()).sum();
    let held = own.iter().map(|m| m.held).sum::<f64>().min(1.0);
    let threat = (rule.mind.threat[0] * held + ((1.0 + toll).log10() / rule.facts.blaze - rule.mind.threat[1]).max(0.0)).min(rule.mind.threat[2]);
    if threat > rule.mind.threat_from {
        let losing = (rule.mind.losing - own.iter().map(|m| m.odds).fold(f64::MAX, f64::min)).max(0.0);
        if s.approach != Strategy::Force { add("conflict.strategy", json!({"approach": "force", "effort": (rule.mind.force_effort[0] * held + rule.mind.force_effort[1] * losing).min(1.0), "_turn": when}), "force", args! {}, &[("security", rule.mind.force[0] * threat * (rule.mind.force[1] + hawk)), ("survival", rule.mind.force[2] * held), ("stability", rule.mind.force[3]), ("growth", rule.mind.force[4])]); }
        if s.approach != Strategy::Hearts { add("conflict.strategy", json!({"approach": "hearts", "hearts": rule.act.hearts, "_turn": when}), "hearts", args! {}, &[("stability", rule.mind.hearts[0] * threat * (rule.mind.hearts[1] - hawk)), ("ideology", if free { rule.mind.hearts[2] } else { rule.mind.hearts[3] }), ("growth", rule.mind.hearts[4])]); }
        if s.militias < rule.mind.militia_none && held > rule.mind.militia_from[0] && losing > rule.mind.militia_from[1] { add("conflict.militia", json!({"level": rule.mind.militia_level}), "militia", args! {}, &[("security", rule.mind.militia[0] * threat + rule.mind.militia[1] * losing), ("stability", rule.mind.militia[2]), ("ideology", if free { rule.mind.militia[3] } else { 0.0 })]); }
        if s.amnesty.is_none_or(|d| w.date.months_since(d) > rule.mind.amnesty_wait) && toll > rule.mind.amnesty_toll { add("conflict.amnesty", json!({"months": rule.mind.amnesty_months, "_turn": when}), "amnesty", args! {}, &[("stability", rule.mind.amnesty[0] * threat), ("prestige", rule.mind.amnesty[1])]); }
        if losing > rule.mind.hire_from[0] && held > rule.mind.hire_from[1] && !free && usd(c, c.econ.m.gdp) > rule.mind.hire_rich && !w.conflict.of(me).any(|m| m.band == Band::Mercenary) { add("conflict.hire", json!({"men": rule.mind.hire_men}), "hire", args! {}, &[("survival", rule.mind.hire[0] * held), ("security", rule.mind.hire[1] * losing), ("growth", rule.mind.hire[2])]); }
        for m in &own {
            if m.phase == Course::Frozen || m.phase == Course::State { continue; }
            let tired = (f64::from(w.date.months_since(m.opened.unwrap_or(m.founded))) / rule.mind.tired).min(1.0);
            for t in ["ceasefire", "power_sharing", "autonomy"] {
                if t == "autonomy" && m.band != Band::Separatist || m.band == Band::Cartel || ends::willing(rule, w, m, t) < 0.0 { continue; }
                let gain = rule.mind.offer[0] * threat + rule.mind.offer[1] * m.held + rule.mind.offer[2] * tired + rule.mind.offer[3] * (rule.mind.offer[4] - m.odds).max(0.0);
                let price = match t { "ceasefire" => rule.mind.offer_price[0], "power_sharing" => rule.mind.offer_price[1], _ => rule.mind.offer_price[2] } * (rule.mind.offer_hawk[0] + rule.mind.offer_hawk[1] * hawk);
                add("conflict.offer", json!({"movement": m.id, "terms": t, "_turn": format!("{when}:{}", m.id)}), &format!("offer_{t}"), args! {"name" => m.name.clone()}, &[("stability", gain), ("survival", rule.mind.offer_feel[0] * m.held), ("power", -price), ("prestige", rule.mind.offer_feel[1])]);
            }
            for b in m.backing.iter().filter(|b| !b.state && b.known.contains(&me)) {
                if !b.public { add("conflict.expose", json!({"movement": m.id, "country": w.country(b.country).iso3}), "expose", args! {"country" => cref(b.country)}, &[("security", rule.mind.expose[0]), ("prestige", rule.mind.expose[1])]); }
            }
        }
    } else if s.militias > 0.0 { add("conflict.militia", json!({"level": 0.0}), "disband", args! {}, &[("stability", rule.mind.disband[0]), ("growth", rule.mind.disband[1])]); }
    if !own.is_empty() && threat <= rule.mind.threat_from && s.approach == Strategy::Force { add("conflict.strategy", json!({"approach": "contain", "_turn": when}), "contain", args! {}, &[("growth", rule.mind.contain[0]), ("stability", rule.mind.contain[1])]); }
    if held < rule.mind.dismiss_held { for m in w.conflict.of(me).filter(|m| m.band == Band::Mercenary) { add("conflict.dismiss", json!({"movement": m.id, "_turn": m.id.to_string()}), "dismiss", args! {"name" => m.name.clone()}, &[("growth", rule.mind.dismiss)]); } }

    let near = neighbours(w);
    let rich = usd(c, c.econ.m.gdp);
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.phase != Course::State && m.home != me && m.against() != me && !matches!(m.band, Band::Cartel | Band::Mercenary)) {
        let host = m.against();
        if m.band == Band::Militia && m.foe.is_none() || !knows(rule, w, me, m) { continue; }
        let close = near[me.i()].contains(&m.home);
        let mine = m.backing.iter().find(|b| b.country == me);
        let far = near_or_far(w, &near, me, m.home);
        let score = w.diplomacy.score(me, host);
        let who = args! {"name" => m.name.clone(), "country" => cref(host)};
        let tag = format!("{}", m.id);
        if let Some(b) = mine {
            let years = f64::from(w.date.months_since(b.since)) / 12.0;
            if !b.state && (score > rule.mind.cut_from[0] || strapped(rule, c) > rule.mind.cut_from[1]) { add("conflict.cut", json!({"movement": m.id, "_turn": tag}), "cut", who, &[("security", rule.mind.cut[0] + rule.mind.cut[1] * score.max(0.0)), ("growth", rule.mind.cut[2])]); }
            else if b.state && (years > rule.mind.stay_years || m.phase == Course::Frozen || score < 0.0) { add("conflict.troops", json!({"movement": m.id, "men": 0, "_turn": tag}), "withdraw", who, &[("growth", rule.mind.withdraw[0] * years.min(rule.mind.withdraw[1]) + rule.mind.withdraw[2] * (1.0 + b.dead).log10()), ("survival", if free { rule.mind.withdraw[3] * years.min(rule.mind.withdraw[1]) } else { 0.0 }), ("power", rule.mind.withdraw[4] * m.held - rule.mind.withdraw[5]), ("security", if m.phase == Course::Frozen { rule.mind.withdraw[6] } else { rule.mind.withdraw[7] * m.held })]); }
            continue;
        }
        if !close && far < rule.mind.reach { continue; }
        let feud = w.conflict.disputes.iter().filter(|q| q.kind != "backing" && (q.by == me && q.holder == host || q.by == host && q.holder == me)).map(|q| q.weight).fold(0.0, f64::max);
        let tit = w.conflict.of(me).filter(|x| x.against() == me).any(|x| x.backing.iter().any(|b| b.country == host && !b.state && b.known.contains(&me)));
        let hostile = (-score / 100.0).max(0.0);
        if hostile > rule.mind.hostile && m.opened.is_some() && m.phase != Course::Frozen && !(m.band == Band::Jihadist && (free || m.fighters < rule.mind.jihadist_men)) {
            let gain = hostile * (rule.mind.back[0] + rule.mind.back[1] * feud) * (rule.mind.back[2] + rule.mind.back[3] * hawk) + if tit { rule.mind.back[4] } else { 0.0 };
            let money = (m.fighters * rule.mind.back_money[0]).min(rich * rule.mind.back_money[1]).max(rule.mind.back_money[2]);
            add("conflict.back", json!({"movement": m.id, "money": money, "arms": money * rule.mind.back_arms, "training": true, "haven": close, "_turn": tag}), "back", who.clone(), &[("security", gain), ("power", rule.mind.back_feel[0] * gain), ("prestige", if free { rule.mind.back_feel[1] } else { rule.mind.back_feel[2] }), ("stability", if close { rule.mind.back_feel[3] } else { 0.0 })]);
        }
        if score > rule.mind.help_from[0] && m.opened.is_some() && m.phase.armed() && c.military.personnel > rule.mind.help_from[1] && !own.iter().any(|x| x.held > rule.mind.help_from[2]) {
            let danger = m.held.max(m.toll() / rule.mind.danger).min(1.0);
            let need = (rule.mind.help_need[0] + rule.mind.help_need[1] * danger.sqrt() + rule.mind.help_need[2] * (rule.mind.help_need[3] - m.odds).clamp(0.0, 1.0)).min(1.0);
            let kin = f64::from(u8::from(w.diplomacy.treaty(me, host, TreatyKind::Alliance) || w.diplomacy.treaty(me, host, TreatyKind::DefensePact)));
            let spill = f64::from(u8::from(close && own.iter().any(|x| x.band == m.band && x.phase.armed())));
            let rival = f64::from(u8::from(m.backing.iter().any(|b| !b.state && (b.public || b.known.contains(&me)) && w.diplomacy.score(me, b.country) < rule.mind.rival)));
            let gain = need * ((score / 100.0) * rule.mind.help[0] * far.max(rule.mind.help[1]) + rule.mind.help[2] * kin + rule.mind.help[3] * f64::from(u8::from(close)) + rule.mind.help[4] * spill + rule.mind.help[5] * rival + rule.mind.help[6] * c.military.projection.min(1.0) + if m.band == Band::Jihadist { rule.mind.help[7] } else { 0.0 });
            let men = (rule.mind.help_men[0] * c.military.personnel).min(rule.mind.help_men[1]).max(rule.mind.help_men[2]).min(m.fighters * rule.mind.help_men[3]);
            add("conflict.troops", json!({"movement": m.id, "men": men.round(), "_turn": tag}), "intervene", who, &[("power", gain), ("security", rule.mind.help_feel[0] * gain), ("prestige", rule.mind.help_feel[1] * gain), ("growth", rule.mind.help_feel[2]), ("survival", if free { rule.mind.help_feel[3] } else { rule.mind.help_feel[4] })]);
        }
    }
    for q in w.conflict.disputes.iter().filter(|q| q.by == me || q.holder == me) {
        let foe = if q.by == me { q.holder } else { q.by };
        if !w.country(foe).alive() || border::fighting(w, me, foe) { continue; }
        let who = args! {"country" => cref(foe)};
        let iso = &w.country(foe).iso3;
        if q.year > rule.mind.calm_from[0] || q.strain > rule.mind.calm_from[1] && hawk < rule.mind.calm_from[2] { add("conflict.calm", json!({"country": iso, "_turn": when}), "calm", who.clone(), &[("security", rule.mind.calm[0] + rule.mind.calm[1] * (1.0 + q.year).log10()), ("prestige", rule.mind.calm[2] * hawk), ("growth", rule.mind.calm[3] * ni_nations::trade_share(w, me, foe))]); }
        if let Some(b) = q.origin.and_then(|id| w.conflict.get(id)).filter(|m| q.by == me && !ni_nations::demands::asked(w, ctx.data, me, foe) && m.alive() && m.backing.iter().any(|b| b.country == foe && !b.state)) {
            let t = (b.toll() / rule.mind.demand_toll).min(1.0);
            let ratio = c.military.strength() * near_or_far(w, &near, me, foe) / ni_nations::known_strength(w, ctx.data, me, foe).max(1e-6);
            let means = if ratio > rule.mind.demand_war[0] && hawk > rule.mind.demand_war[1] && ni_military::nuclear::fear(w, me, foe) < rule.mind.demand_war[2] { "war" } else { "sanctions" };
            add("nations.demand", json!({"country": iso, "demand": "stop_support", "means": means, "months": rule.mind.demand_months, "third": w.country(me).iso3}), "stop_support", who.clone(), &[("security", rule.mind.demand[0] + rule.mind.demand[1] * t), ("prestige", rule.mind.demand[2])]);
        }
        let Some(m) = border::motive(rule, w, ctx.data, &near, me, foe, q) else { continue };
        if m.worth < rule.mind.war_from[0] || m.win < rule.mind.war_from[1] { continue; }
        let mut p = json!({"country": iso, "goal": m.goal});
        if let Some(r) = m.region { p["region"] = json!(EntityRef::Region(r)); }
        add("nations.war", p, "war", who, &[("power", rule.mind.war[0] * (m.worth - rule.mind.war[1])), ("security", rule.mind.war[2] * (m.worth - rule.mind.war[3])), ("prestige", rule.mind.war[4] * (m.win - rule.mind.war[5])), ("growth", rule.mind.war[6]), ("survival", rule.mind.war[7] * m.win - rule.mind.war[8])]);
    }
    out
}
fn strapped(rule: &Rules, c: &Country) -> f64 { ((c.econ.m.debt / c.econ.m.gdp.max(1e-9) - rule.mind.strapped[0]).max(0.0) + (rule.mind.strapped[1] - c.econ.x.funding).max(0.0) * rule.mind.strapped[2]).min(rule.mind.strapped[3]) }
