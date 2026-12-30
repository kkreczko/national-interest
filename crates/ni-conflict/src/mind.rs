use crate::{abroad::near_or_far, act::knows, border, ends, facts::*, fight};
use ni_core::prelude::*;

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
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
    let threat = (2.0 * held + ((1.0 + toll).log10() / 4.5 - 0.2).max(0.0)).min(1.2);
    if threat > 0.15 {
        let losing = (0.8 - own.iter().map(|m| m.odds).fold(9.0, f64::min)).max(0.0);
        if s.approach != Strategy::Force { add("conflict.strategy", json!({"approach": "force", "effort": (0.4 * held + 0.3 * losing).min(1.0), "_turn": when}), "force", args! {}, &[("security", 0.45 * threat * (0.5 + hawk)), ("survival", 0.35 * held), ("stability", -0.12), ("growth", -0.05)]); }
        if s.approach != Strategy::Hearts { add("conflict.strategy", json!({"approach": "hearts", "hearts": 0.5, "_turn": when}), "hearts", args! {}, &[("stability", 0.45 * threat * (1.2 - hawk)), ("ideology", if free { 0.15 } else { -0.05 }), ("growth", -0.06)]); }
        if s.militias < 0.05 && held > 0.06 && losing > 0.2 { add("conflict.militia", json!({"level": 0.35}), "militia", args! {}, &[("security", 0.5 * threat + 0.2 * losing), ("stability", -0.08), ("ideology", if free { -0.15 } else { 0.0 })]); }
        if s.amnesty.is_none_or(|d| w.date.months_since(d) > 24) && toll > 50.0 { add("conflict.amnesty", json!({"months": 12, "_turn": when}), "amnesty", args! {}, &[("stability", 0.22 * threat), ("prestige", -0.05)]); }
        if losing > 0.4 && held > 0.15 && !free && usd(c, c.econ.m.gdp) > 3000.0 && !w.conflict.of(me).any(|m| m.band == Band::Mercenary) { add("conflict.hire", json!({"men": 2500}), "hire", args! {}, &[("survival", 0.45 * held), ("security", 0.3 * losing), ("growth", -0.1)]); }
        for m in &own {
            if m.phase == Course::Frozen || m.phase == Course::State { continue; }
            let tired = (f64::from(w.date.months_since(m.opened.unwrap_or(m.founded))) / 120.0).min(1.0);
            for t in ["ceasefire", "power_sharing", "autonomy"] {
                if t == "autonomy" && m.band != Band::Separatist || m.band == Band::Cartel || ends::willing(w, m, t) < 0.0 { continue; }
                let gain = 0.2 * threat + 0.5 * m.held + 0.2 * tired + 0.25 * (0.5 - m.odds).max(0.0);
                let price = match t { "ceasefire" => 0.2, "power_sharing" => 0.42, _ => 0.3 } * (0.7 + 0.6 * hawk);
                add("conflict.offer", json!({"movement": m.id, "terms": t, "_turn": format!("{when}:{}", m.id)}), &format!("offer_{t}"), args! {"name" => m.name.clone()}, &[("stability", gain), ("survival", 0.6 * m.held), ("power", -price), ("prestige", -0.1)]);
            }
            for b in m.backing.iter().filter(|b| !b.state && b.known.contains(&me)) {
                if !b.public { add("conflict.expose", json!({"movement": m.id, "country": w.country(b.country).iso3}), "expose", args! {"country" => cref(b.country)}, &[("security", 0.25), ("prestige", 0.15)]); }
            }
        }
    } else if s.militias > 0.0 { add("conflict.militia", json!({"level": 0.0}), "disband", args! {}, &[("stability", 0.25), ("growth", 0.05)]); }
    if !own.is_empty() && threat <= 0.15 && s.approach == Strategy::Force { add("conflict.strategy", json!({"approach": "contain", "_turn": when}), "contain", args! {}, &[("growth", 0.12), ("stability", 0.12)]); }
    if held < 0.02 { for m in w.conflict.of(me).filter(|m| m.band == Band::Mercenary) { add("conflict.dismiss", json!({"movement": m.id, "_turn": m.id.to_string()}), "dismiss", args! {"name" => m.name.clone()}, &[("growth", 0.2)]); } }

    let near = neighbours(w);
    let rich = usd(c, c.econ.m.gdp);
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.phase != Course::State && m.home != me && m.against() != me && !matches!(m.band, Band::Cartel | Band::Mercenary)) {
        let host = m.against();
        if m.band == Band::Militia && m.foe.is_none() || !knows(w, me, m) { continue; }
        let close = near[me.i()].contains(&m.home);
        let mine = m.backing.iter().find(|b| b.country == me);
        let far = near_or_far(w, &near, me, m.home);
        let score = w.diplomacy.score(me, host);
        let who = args! {"name" => m.name.clone(), "country" => cref(host)};
        let tag = format!("{}", m.id);
        if let Some(b) = mine {
            let years = f64::from(w.date.months_since(b.since)) / 12.0;
            if !b.state && (score > 5.0 || strapped(c) > 0.8) { add("conflict.cut", json!({"movement": m.id, "_turn": tag}), "cut", who, &[("security", 0.2 + 0.004 * score.max(0.0)), ("growth", 0.1)]); }
            else if b.state && (years > 2.0 || m.phase == Course::Frozen || score < 0.0) { add("conflict.troops", json!({"movement": m.id, "men": 0, "_turn": tag}), "withdraw", who, &[("growth", 0.05 * years.min(6.0) + 0.06 * (1.0 + b.dead).log10()), ("survival", if free { 0.05 * years.min(6.0) } else { 0.0 }), ("power", -0.9 * m.held - 0.1), ("security", if m.phase == Course::Frozen { 0.1 } else { -0.35 * m.held })]); }
            continue;
        }
        if !close && far < 0.12 { continue; }
        let feud = w.conflict.disputes.iter().filter(|q| q.kind != "backing" && (q.by == me && q.holder == host || q.by == host && q.holder == me)).map(|q| q.weight).fold(0.0, f64::max);
        let tit = w.conflict.of(me).filter(|x| x.against() == me).any(|x| x.backing.iter().any(|b| b.country == host && !b.state && b.known.contains(&me)));
        let hostile = (-score / 100.0).max(0.0);
        if hostile > 0.25 && m.opened.is_some() && m.phase != Course::Frozen && !(m.band == Band::Jihadist && (free || m.fighters < 500.0)) {
            let gain = hostile * (0.25 + 0.6 * feud) * (0.5 + 0.8 * hawk) + if tit { 0.25 } else { 0.0 };
            let money = (m.fighters * 0.0008).min(rich * 0.0004).max(0.2);
            add("conflict.back", json!({"movement": m.id, "money": money, "arms": money * 0.6, "training": true, "haven": close, "_turn": tag}), "back", who.clone(), &[("security", gain), ("power", 0.5 * gain), ("prestige", if free { -0.12 } else { -0.04 }), ("stability", if close { -0.05 } else { 0.0 })]);
        }
        if score > 10.0 && m.opened.is_some() && m.phase.armed() && c.military.personnel > 15_000.0 && !own.iter().any(|x| x.held > 0.1) {
            let danger = m.held.max(m.toll() / 20_000.0).min(1.0);
            let need = (0.35 + 0.8 * danger.sqrt() + 0.4 * (1.4 - m.odds).clamp(0.0, 1.0)).min(1.0);
            let kin = f64::from(u8::from(w.diplomacy.treaty(me, host, TreatyKind::Alliance) || w.diplomacy.treaty(me, host, TreatyKind::DefensePact)));
            let spill = f64::from(u8::from(close && own.iter().any(|x| x.band == m.band && x.phase.armed())));
            let rival = f64::from(u8::from(m.backing.iter().any(|b| !b.state && (b.public || b.known.contains(&me)) && w.diplomacy.score(me, b.country) < -30.0)));
            let gain = need * ((score / 100.0) * 0.6 * far.max(0.2) + 0.3 * kin + 0.3 * f64::from(u8::from(close)) + 0.35 * spill + 0.25 * rival + 0.2 * c.military.projection.min(1.0) + if m.band == Band::Jihadist { 0.3 } else { 0.0 });
            let men = (0.03 * c.military.personnel).min(30_000.0).max(500.0).min(m.fighters * 1.5);
            add("conflict.troops", json!({"movement": m.id, "men": men.round(), "_turn": tag}), "intervene", who, &[("power", gain), ("security", 0.6 * gain), ("prestige", 0.2 * gain), ("growth", -0.08), ("survival", if free { -0.12 } else { -0.03 })]);
        }
    }
    for q in w.conflict.disputes.iter().filter(|q| q.by == me || q.holder == me) {
        let foe = if q.by == me { q.holder } else { q.by };
        if !w.country(foe).alive() || border::fighting(w, me, foe) { continue; }
        let who = args! {"country" => cref(foe)};
        let iso = &w.country(foe).iso3;
        if q.year > 40.0 || q.strain > 0.65 && hawk < 0.35 { add("conflict.calm", json!({"country": iso, "_turn": when}), "calm", who.clone(), &[("security", 0.15 + 0.1 * (1.0 + q.year).log10()), ("prestige", -0.12 * hawk), ("growth", 2.0 * ni_nations::trade_share(w, me, foe))]); }
        if let Some(b) = q.origin.and_then(|id| w.conflict.get(id)).filter(|m| q.by == me && !ni_nations::demands::asked(w, ctx.data, me, foe) && m.alive() && m.backing.iter().any(|b| b.country == foe && !b.state)) {
            let t = (b.toll() / 1500.0).min(1.0);
            let ratio = c.military.strength() * near_or_far(w, &near, me, foe) / ni_nations::known_strength(w, ctx.data, me, foe).max(1e-6);
            let means = if ratio > 1.6 && hawk > 0.35 && ni_military::nuclear::fear(w, me, foe) < 0.3 { "war" } else { "sanctions" };
            add("nations.demand", json!({"country": iso, "demand": "stop_support", "means": means, "months": 3, "third": w.country(me).iso3}), "stop_support", who.clone(), &[("security", 0.25 + 0.4 * t), ("prestige", 0.1)]);
        }
        let Some(m) = border::motive(w, ctx.data, &near, me, foe, q) else { continue };
        if m.worth < 0.35 || m.win < 0.4 { continue; }
        let mut p = json!({"country": iso, "goal": m.goal});
        if let Some(r) = m.region { p["region"] = json!(EntityRef::Region(r)); }
        add("nations.war", p, "war", who, &[("power", 1.1 * (m.worth - 0.2)), ("security", 0.6 * (m.worth - 0.3)), ("prestige", 0.3 * (m.win - 0.4)), ("growth", -0.1), ("survival", 0.4 * m.win - 0.3)]);
    }
    let _ = fight::WAR;
    out
}
fn strapped(c: &Country) -> f64 { ((c.econ.m.debt / c.econ.m.gdp.max(1e-9) - 0.9).max(0.0) + (0.95 - c.econ.x.funding).max(0.0) * 3.0).min(3.0) }
