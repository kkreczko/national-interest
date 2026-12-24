use super::{poll, *};

fn word(ctx: &Ctx, lang: &str, group: &str, key: &str) -> String { ctx.data.text(lang, &format!("{group}.{key}")).to_string() }
fn tidy(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
fn reasons(w: &World, ctx: &Ctx, why: &[(String, f64)]) -> Vec<Value> { why.iter().map(|(k, v)| json!({"text": ctx.data.text(&w.settings.lang, k), "value": tidy(*v)})).collect() }
fn contest(w: &World, ctx: &Ctx, me: Option<CountryId>, x: &LandContest) -> Value {
    let lang = &w.settings.lang;
    let total = w.country_ids().count().max(1);
    json!({"id": x.id, "holder": x.holder, "loser": x.loser, "regions": x.regions, "since": x.since, "basis": word(ctx, lang, "basis", x.basis.id()), "kind": word(ctx, lang, "passing", x.kind.id()),
        "lawful": x.basis.lawful(), "accepted": x.accepted, "total": total, "settled": x.settled, "we_accept": me.map(|m| x.accepted.contains(&m) || m == x.holder)})
}
fn ballot(w: &World, ctx: &Ctx, p: &Poll) -> Value {
    json!({"id": p.id, "region": p.region, "country": p.country, "question": word(ctx, &w.settings.lang, "question", p.question.id()), "to": p.to, "on": p.on, "held": p.held, "agreed": p.agreed,
        "yes": tidy(p.yes), "turnout": tidy(p.turnout), "groups": p.groups.iter().zip(GroupKind::ALL).map(|(x, k)| json!({"kind": k.id(), "yes": tidy(*x)})).collect::<Vec<_>>(), "why": reasons(w, ctx, &p.why)})
}
fn dispute(w: &World, ctx: &Ctx, x: &LandCrisis) -> Value {
    json!({"id": x.id, "country": x.country, "regions": x.regions, "since": x.since, "stage": x.stage, "support": tidy(x.support), "answer": x.answer.as_ref().map(|a| word(ctx, &w.settings.lang, "crisis", a)), "leader": x.leader, "by": x.by, "ended": x.ended, "outcome": x.outcome})
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let t = &w.territory;
    let lang = &w.settings.lang;
    Some(Ok(match method {
        "land" => {
            let Some(r) = p["region"].as_u64().map(|i| RegionId(i as u16)).filter(|r| r.i() < w.region_loc.len()) else { return Some(Err("unknown region".into())) };
            let owner = w.owner(r);
            let x = w.region(r);
            let mut held = vec![];
            let mut since = None;
            for h in t.past.iter().filter(|h| h.region == r) { held.push(json!({"country": h.from, "since": since, "until": h.date})); since = Some(h.date); }
            let last = t.past.iter().rev().find(|h| h.region == r);
            held.push(json!({"country": owner, "since": since, "until": null, "kind": last.map(|h| word(ctx, lang, "passing", h.kind.id())), "basis": last.map(|h| word(ctx, lang, "basis", h.basis.id())), "cause": last.and_then(|h| w.causes.get(h.cause.i())).filter(|c| !c.secret).map(|c| w.render(ctx.data, lang, &c.key, &c.args))}));
            let free = (w.country(owner).regions.len() > 1 && w.country(owner).capital != r).then(|| poll::support(w, ctx.data, r, Question::Independence, None, true));
            let sees = v.sees(owner);
            let state = known(ctx.data, r);
            json!({"region": r, "country": owner, "held": held,
                "claims": t.claims.iter().filter(|c| c.region == r && c.by != owner).map(|c| json!({"country": c.by, "weight": tidy(c.weight), "since": c.since, "text": word(ctx, lang, "claim", &c.key)})).collect::<Vec<_>>(),
                "contest": t.contest(r).map(|x| contest(w, ctx, v.country, x)), "autonomy": tidy(t.autonomy(r)), "moving": t.queue.iter().find(|h| h.regions.contains(&r)).map(|h| json!({"to": h.to, "due": h.due, "kind": word(ctx, lang, "passing", h.kind.id())})),
                "crisis": t.crises.iter().rev().find(|x| x.ended.is_none() && x.regions.contains(&r)).map(|x| dispute(w, ctx, x)), "polls": t.polls.iter().rev().filter(|p| p.region == r).take(4).map(|p| ballot(w, ctx, p)).collect::<Vec<_>>(),
                "movement": state.map(|s| if lang == "en" { s.name_en.clone() } else { s.name_pl.clone() }), "unrest": tidy(x.unrest),
                "independence": free.map(|f| { let blur = if sees { 100.0 } else { 20.0 }; json!({"yes": (f.yes * blur).round() / blur, "turnout": (f.turnout * blur).round() / blur, "why": reasons(w, ctx, &f.why.iter().map(|(k, x)| (k.to_string(), *x)).collect::<Vec<_>>())}) })})
        }
        "territory" => {
            let me = p["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)).or(v.country);
            let owner = |r: &RegionId| Some(w.owner(*r));
            json!({"stamp": t.stamp, "contests": t.contests.iter().rev().filter(|x| x.settled.is_none()).map(|x| contest(w, ctx, me, x)).collect::<Vec<_>>(),
                "crises": t.crises.iter().rev().filter(|x| x.ended.is_none()).map(|x| dispute(w, ctx, x)).collect::<Vec<_>>(), "polls": t.polls.iter().rev().take(12).map(|p| ballot(w, ctx, p)).collect::<Vec<_>>(),
                "claims": t.claims.iter().filter(|c| me.is_none_or(|m| c.by == m || owner(&c.region) == Some(m))).map(|c| json!({"country": c.by, "region": c.region, "owner": w.owner(c.region), "weight": tidy(c.weight), "since": c.since, "text": word(ctx, lang, "claim", &c.key)})).collect::<Vec<_>>(),
                "states": t.states.iter().map(|s| json!({"country": s.country, "parent": s.parent, "since": s.since, "ended": s.ended, "recognised": s.recognised.len(), "basis": word(ctx, lang, "basis", s.basis.id())})).collect::<Vec<_>>(),
                "exiles": t.exiles.iter().filter(|x| x.ended.is_none()).map(|x| json!({"country": x.country, "since": x.since, "by": x.by, "home": x.home, "leader": x.leader, "recognised": x.recognised.len()})).collect::<Vec<_>>(),
                "past": t.past.iter().rev().take(40).map(|h| json!({"region": h.region, "from": h.from, "to": h.to, "date": h.date, "kind": word(ctx, lang, "passing", h.kind.id()), "basis": word(ctx, lang, "basis", h.basis.id())})).collect::<Vec<_>>()})
        }
        _ => return None,
    }))
}
