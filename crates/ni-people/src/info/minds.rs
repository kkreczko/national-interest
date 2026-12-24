use super::{book::*, facts, moves, spread};
use crate::{attitude::at_war, make::*};
use ni_core::prelude::*;
use EntityRef as E;

pub fn candidates(w: &World, ctx: &Ctx, a: CountryId, scruple: f64) -> Vec<Candidate> {
    if w.info.calm || !w.info.ready { return vec![]; }
    let d = ctx.data;
    let b = book(d);
    let co = w.country(a);
    let Some(l) = w.info.land(a) else { return vec![] };
    let free = co.politics.regime.democratic();
    let press = policy(w, d, a, "press_freedom");
    let now = w.date;
    let gdp = co.econ.m.gdp.max(1.0);
    let mut out: Vec<Candidate> = vec![];
    let mut put = |act: &str, params: Value, goals: &[(&str, f64)], wrong: f64, args: Args| {
        let mut value: std::collections::BTreeMap<String, f64> = goals.iter().map(|(k, x)| (k.to_string(), *x)).collect();
        *value.entry("ideology".into()).or_default() -= wrong * scruple;
        out.push(Candidate { action: format!("people.info_{act}"), params, value, key: format!("why.ai.people.info_{act}"), args });
    };
    let mut told: Vec<(&Narrative, &Spot)> = w.info.list.iter().filter_map(|n| n.spot(a).map(|s| (n, s))).filter(|x| x.1.reach > 0.05).collect();
    told.sort_by(|x, y| y.1.reach.total_cmp(&x.1.reach).then(x.0.id.cmp(&y.0.id)));
    let hurt = |n: &Narrative, s: &Spot| { let k = b.kind(&n.kind); -(spread::feel_there(k, n, a, 0) + 0.5 * spread::feel_there(k, n, a, 1) + if k.id == "bank_panic" { -0.15 } else { 0.0 }) * s.reach };
    for c in w.info.campaigns.iter().filter(|c| c.target == a && c.traced.is_some() && c.exposed.is_none()).take(2) {
        if w.diplomacy.score(a, c.actor) < 45.0 { put("expose", json!({"story": c.story}), &[("security", 0.5), ("survival", 0.25)], 0.0, args! {"country" => E::Country(c.actor)}); }
    }
    let answered = |id: u32| w.info.list.iter().any(|n| n.against == Some(id) && n.home == a);
    if let Some((n, s)) = told.iter().filter(|(n, s)| hurt(n, s) > 0.012 && !answered(n.id) && n.origin != E::Country(a)).max_by(|x, y| hurt(x.0, x.1).total_cmp(&hurt(y.0, y.1)).then(y.0.id.cmp(&x.0.id))) {
        let k = b.kind(&n.kind);
        let pain = hurt(n, s) * 20.0;
        let args = args! {"story" => format!("#story.info.{}", n.kind)};
        if k.side < 0.0 && n.truth < 0.45 { put("rebut", json!({"story": n.id, "how": "facts"}), &[("survival", 0.8 * pain), ("stability", 0.4 * pain)], 0.0, args.clone()); }
        else if k.side < 0.0 && !free { put("rebut", json!({"story": n.id, "how": "deny"}), &[("survival", 0.6 * pain)], 0.3, args.clone()); }
        else if k.side < 0.0 && n.truth > 0.7 && scruple > 0.6 && s.tired.iter().sum::<f64>() < 3.0 { put("rebut", json!({"story": n.id, "how": "admit"}), &[("survival", 0.35 * pain), ("ideology", 0.1)], 0.0, args.clone()); }
        let calm = l.censored.is_none_or(|c| now.months_since(c) > 5);
        if !free && calm && press < 0.45 {
            if l.block < 0.3 && s.reach > 0.2 && facts::internet(w, d, a) > 0.25 { put("censor", json!({"tool": "platforms", "level": 0.7}), &[("survival", 1.0 * pain), ("stability", 0.4 * pain)], 0.5, args.clone()); }
            if let Some((i, _)) = co.media.iter().enumerate().filter(|(i, m)| m.owner != Some(E::Country(a)) && m.independence > 0.35 && !m.journalists.is_empty() && !l.revoked.iter().any(|x| x.0 == *i as u8)).max_by(|x, y| (x.1.independence * x.1.reach).total_cmp(&(y.1.independence * y.1.reach)).then(y.0.cmp(&x.0))) {
                put("censor", json!({"tool": if pain > 0.5 { "licence" } else { "arrest" }, "media": E::Media(a, i as u8)}), &[("survival", 0.7 * pain)], 0.7, args.clone());
            }
            if let Some(r) = co.regions.iter().filter(|r| r.unrest > 0.45 && !l.shutdowns.iter().any(|x| x.0 == r.id)).max_by(|x, y| x.unrest.total_cmp(&y.unrest).then(y.id.cmp(&x.id))) { put("censor", json!({"tool": "shutdown", "level": 0.8, "months": 2, "region": E::Region(r.id)}), &[("survival", 0.6 * r.unrest), ("stability", 0.5 * r.unrest)], 0.5, args! {"story" => E::Region(r.id)}); }
        }
    }
    let quiet = told.iter().all(|(n, s)| hurt(n, s) < 0.008);
    if (free && press > 0.45 || quiet) && l.block > 0.0 && l.censored.is_none_or(|c| now.months_since(c) > 9) { put("censor", json!({"tool": "lift"}), &[("growth", 0.4 * l.digital_loss + 0.05), ("ideology", if free { 0.4 } else { 0.05 })], 0.0, args! {"story" => E::Country(a)}); }
    let hit = w.info.unmasked.iter().any(|u| u.against == a && now.months_since(u.date) < 18);
    if free && (hit || l.sway.all(Feel::Trust) < -0.03) && l.checkers_goal < 0.4 { put("checkers", json!({"level": 0.5}), &[("security", if hit { 0.45 } else { 0.2 }), ("stability", 0.15)], 0.0, args! {}); }
    let busy = |id: &str| w.info.campaigns.iter().any(|c| c.actor == a && c.target == a && c.until > now && w.info.find(c.story).is_some_and(|n| n.kind == id)) || l.told.get(&format!("own.{id}")).is_some_and(|x| now.months_since(*x) < 18);
    let threat = w.country_ids().filter(|x| *x != a).map(|x| (x, w.diplomacy.threat(a, x) + if at_war(w, a, x) { 0.6 } else { 0.0 })).max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0)));
    let will = if free { 0.25 } else { 0.6 } + 0.5 * policy(w, d, a, "propaganda");
    if let Some((x, t)) = threat.filter(|t| t.1 > 0.35) { if !busy("enemy_gates") { put("campaign", json!({"story": "enemy_gates", "subject": E::Country(x), "budget": gdp * 2e-6, "months": 12}), &[("security", 0.35 * t), ("survival", 0.35 * will * t)], 0.15, args! {"story" => "#story.info.enemy_gates"}); } }
    if !free && !busy("leader_cult") { put("campaign", json!({"story": "leader_cult", "budget": gdp * 2e-6, "months": 24}), &[("survival", 0.4 * will), ("prestige", 0.15)], 0.3, args! {"story" => "#story.info.leader_cult"}); }
    if co.econ.m.growth > 0.03 && co.econ.m.inflation < 0.06 && !busy("good_times") { put("campaign", json!({"story": "good_times", "budget": gdp * 1.5e-6, "months": 10}), &[("survival", 0.3 * will)], 0.05, args! {"story" => "#story.info.good_times"}); }
    let foes: Vec<(CountryId, f64)> = { let mut v: Vec<(CountryId, f64)> = w.country_ids().filter(|x| *x != a && w.country(*x).full()).map(|x| (x, -w.diplomacy.score(a, x) / 100.0 + 0.4 * w.diplomacy.threat(a, x) + if at_war(w, a, x) { 0.5 } else { 0.0 })).filter(|x| x.1 > 0.3).collect(); v.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0))); v.truncate(3); v };
    if let Some((_, h)) = foes.first() {
        let able = moves::craft(w, a);
        if able > 0.35 && l.trolls_goal < 0.3 && l.trolls_known.is_none() && (!free || *h > 0.8) { put("trolls", json!({"level": if free { 0.3 } else { 0.6 }}), &[("security", 0.3 * h), ("power", 0.35 * h * able)], 0.45, args! {}); }
        for (x, h) in &foes {
            let real = w.info.list.iter().filter(|n| n.home == *x && n.truth > 0.45 && b.kind(&n.kind).side < 0.0 && n.spot(*x).is_some_and(|s| s.reach > 0.1) && !(n.subject == E::Country(a))).max_by(|p, q| { let f = |n: &Narrative| n.spot(*x).map_or(0.0, |s| s.reach); f(p).total_cmp(&f(q)).then(q.id.cmp(&p.id)) });
            let Some(n) = real else { continue };
            if able > 0.4 && !w.info.campaigns.iter().any(|c| c.actor == a && c.target == *x && c.until > now) { put("amplify", json!({"story": n.id, "country": E::Country(*x), "budget": gdp * 1e-6, "months": 9}), &[("power", 0.35 * h), ("security", 0.15 * h)], 0.3, args! {"country" => E::Country(*x), "story" => format!("#story.info.{}", n.kind)}); }
        }
    }
    out
}
