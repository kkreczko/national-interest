use crate::rules::rules;
use super::{book::*, facts, moves, spread};
use crate::{attitude::at_war, make::*};
use ni_core::prelude::*;
use EntityRef as E;

pub fn candidates(w: &World, ctx: &Ctx, a: CountryId, scruple: f64) -> Vec<Candidate> {
    let rs = rules(ctx.data);
    let rule = &rs.minds;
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
    let mut told: Vec<(&Narrative, &Spot)> = w.info.list.iter().filter_map(|n| n.spot(a).map(|s| (n, s))).filter(|x| x.1.reach > rule.told).collect();
    told.sort_by(|x, y| y.1.reach.total_cmp(&x.1.reach).then(x.0.id.cmp(&y.0.id)));
    let hurt = |n: &Narrative, s: &Spot| { let k = b.kind(&n.kind); -(spread::feel_there(k, n, a, 0, rs) + rule.hurt[0] * spread::feel_there(k, n, a, 1, rs) + if k.id == "bank_panic" { -rule.hurt[1] } else { 0.0 }) * s.reach };
    for c in w.info.campaigns.iter().filter(|c| c.target == a && c.traced.is_some() && c.exposed.is_none()).take(rule.traced) {
        if w.diplomacy.score(a, c.actor) < rule.friendly { put("expose", json!({"story": c.story}), &[("security", rule.expose[0]), ("survival", rule.expose[1])], 0.0, args! {"country" => E::Country(c.actor)}); }
    }
    let answered = |id: u32| w.info.list.iter().any(|n| n.against == Some(id) && n.home == a);
    if let Some((n, s)) = told.iter().filter(|(n, s)| hurt(n, s) > rule.hurt_from && !answered(n.id) && n.origin != E::Country(a)).max_by(|x, y| hurt(x.0, x.1).total_cmp(&hurt(y.0, y.1)).then(y.0.id.cmp(&x.0.id))) {
        let k = b.kind(&n.kind);
        let pain = hurt(n, s) * rule.pain;
        let args = args! {"story" => format!("#story.info.{}", n.kind)};
        if k.side < 0.0 && n.truth < rule.facts[0] { put("rebut", json!({"story": n.id, "how": "facts"}), &[("survival", rule.facts[1] * pain), ("stability", rule.facts[2] * pain)], 0.0, args.clone()); }
        else if k.side < 0.0 && !free { put("rebut", json!({"story": n.id, "how": "deny"}), &[("survival", rule.deny[0] * pain)], rule.deny[1], args.clone()); }
        else if k.side < 0.0 && n.truth > rule.admit[0] && scruple > rule.admit[1] && s.tired.iter().sum::<f64>() < rule.admit[2] { put("rebut", json!({"story": n.id, "how": "admit"}), &[("survival", rule.admit[3] * pain), ("ideology", rule.admit[4])], 0.0, args.clone()); }
        let calm = l.censored.is_none_or(|c| now.months_since(c) > rule.censor_wait);
        if !free && calm && press < rule.censor_free {
            if l.block < rule.block_from[0] && s.reach > rule.block_from[1] && facts::internet(w, d, a) > rule.block_from[2] { put("censor", json!({"tool": "platforms", "level": rule.block[0]}), &[("survival", rule.block[1] * pain), ("stability", rule.block[2] * pain)], rule.block[3], args.clone()); }
            if let Some((i, _)) = co.media.iter().enumerate().filter(|(i, m)| m.owner != Some(E::Country(a)) && m.independence > rule.outlet_free && !m.journalists.is_empty() && !l.revoked.iter().any(|x| x.0 == *i as u8)).max_by(|x, y| (x.1.independence * x.1.reach).total_cmp(&(y.1.independence * y.1.reach)).then(y.0.cmp(&x.0))) {
                put("censor", json!({"tool": if pain > rule.strike[0] { "licence" } else { "arrest" }, "media": E::Media(a, i as u8)}), &[("survival", rule.strike[1] * pain)], rule.strike[2], args.clone());
            }
            if let Some(r) = co.regions.iter().filter(|r| r.unrest > rule.cut_from && !l.shutdowns.iter().any(|x| x.0 == r.id)).max_by(|x, y| x.unrest.total_cmp(&y.unrest).then(y.id.cmp(&x.id))) { put("censor", json!({"tool": "shutdown", "level": rule.cut[0], "months": rule.cut_months, "region": E::Region(r.id)}), &[("survival", rule.cut[1] * r.unrest), ("stability", rule.cut[2] * r.unrest)], rule.cut[3], args! {"story" => E::Region(r.id)}); }
        }
    }
    let quiet = told.iter().all(|(n, s)| hurt(n, s) < rule.quiet);
    if (free && press > rule.lift_free || quiet) && l.block > 0.0 && l.censored.is_none_or(|c| now.months_since(c) > rule.lift_wait) { put("censor", json!({"tool": "lift"}), &[("growth", rule.lift[0] * l.digital_loss + rule.lift[1]), ("ideology", if free { rule.lift[2] } else { rule.lift[3] })], 0.0, args! {"story" => E::Country(a)}); }
    let hit = w.info.unmasked.iter().any(|u| u.against == a && now.months_since(u.date) < rule.hit_months);
    if free && (hit || l.sway.all(Feel::Trust) < rule.checkers_from[0]) && l.checkers_goal < rule.checkers_from[1] { put("checkers", json!({"level": rule.checkers[0]}), &[("security", if hit { rule.checkers[1] } else { rule.checkers[2] }), ("stability", rule.checkers[3])], 0.0, args! {}); }
    let busy = |id: &str| w.info.campaigns.iter().any(|c| c.actor == a && c.target == a && c.until > now && w.info.find(c.story).is_some_and(|n| n.kind == id)) || l.told.get(&format!("own.{id}")).is_some_and(|x| now.months_since(*x) < rule.busy_months);
    let threat = w.country_ids().filter(|x| *x != a).map(|x| (x, w.diplomacy.threat(a, x) + if at_war(w, a, x) { rule.at_war } else { 0.0 })).max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0)));
    let will = if free { rule.will[0] } else { rule.will[1] } + rule.will[2] * policy(w, d, a, "propaganda");
    if let Some((x, t)) = threat.filter(|t| t.1 > rule.foe_story[0]) { if !busy("enemy_gates") { put("campaign", json!({"story": "enemy_gates", "subject": E::Country(x), "budget": gdp * rule.foe_story[1], "months": rule.foe_months}), &[("security", rule.foe_story[2] * t), ("survival", rule.foe_story[3] * will * t)], rule.foe_story[4], args! {"story" => "#story.info.enemy_gates"}); } }
    if !free && !busy("leader_cult") { put("campaign", json!({"story": "leader_cult", "budget": gdp * rule.cult_story[0], "months": rule.cult_months}), &[("survival", rule.cult_story[1] * will), ("prestige", rule.cult_story[2])], rule.cult_story[3], args! {"story" => "#story.info.leader_cult"}); }
    if co.econ.m.growth > rule.good_story[0] && co.econ.m.inflation < rule.good_story[1] && !busy("good_times") { put("campaign", json!({"story": "good_times", "budget": gdp * rule.good_story[2], "months": rule.good_months}), &[("survival", rule.good_story[3] * will)], rule.good_story[4], args! {"story" => "#story.info.good_times"}); }
    let foes: Vec<(CountryId, f64)> = { let mut v: Vec<(CountryId, f64)> = w.country_ids().filter(|x| *x != a && w.country(*x).full()).map(|x| (x, -w.diplomacy.score(a, x) / 100.0 + rule.foe[0] * w.diplomacy.threat(a, x) + if at_war(w, a, x) { rule.foe[1] } else { 0.0 })).filter(|x| x.1 > rule.foe[2]).collect(); v.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0))); v.truncate(rule.foes); v };
    if let Some((_, h)) = foes.first() {
        let able = moves::craft(w, a, rs);
        if able > rule.trolls_from[0] && l.trolls_goal < rule.trolls_from[1] && l.trolls_known.is_none() && (!free || *h > rule.trolls_from[2]) { put("trolls", json!({"level": if free { rule.trolls[0] } else { rule.trolls[1] }}), &[("security", rule.trolls[2] * h), ("power", rule.trolls[3] * h * able)], rule.trolls[4], args! {}); }
        for (x, h) in &foes {
            let real = w.info.list.iter().filter(|n| n.home == *x && n.truth > rule.louder_from[0] && b.kind(&n.kind).side < 0.0 && n.spot(*x).is_some_and(|s| s.reach > rule.louder_from[1]) && !(n.subject == E::Country(a))).max_by(|p, q| { let f = |n: &Narrative| n.spot(*x).map_or(0.0, |s| s.reach); f(p).total_cmp(&f(q)).then(q.id.cmp(&p.id)) });
            let Some(n) = real else { continue };
            if able > rule.louder_from[2] && !w.info.campaigns.iter().any(|c| c.actor == a && c.target == *x && c.until > now) { put("amplify", json!({"story": n.id, "country": E::Country(*x), "budget": gdp * rule.louder[0], "months": rule.louder_months}), &[("power", rule.louder[1] * h), ("security", rule.louder[2] * h)], rule.louder[3], args! {"country" => E::Country(*x), "story" => format!("#story.info.{}", n.kind)}); }
        }
    }
    out
}
