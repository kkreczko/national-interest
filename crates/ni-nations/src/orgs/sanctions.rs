use super::*;

const ARMS: [&str; 5] = ["small_arms", "military_vehicles", "advanced_weapons", "drones", "warships"];
pub fn breadth(scope: &str) -> u8 { match scope { "everything" => 9, "supervised" | "sectoral" => 6, "technology" => 4, "finance" | "energy" => 3, _ => 1 } }
#[derive(serde::Deserialize)]
struct Lists { scopes: std::collections::BTreeMap<String, Vec<String>> }
fn goods(d: &GameData, scope: &str) -> Vec<Option<String>> {
    let lists = d.table(|d| serde_json::from_value::<Lists>(d.extra("nations/orgs.json").expect("missing data/nations/orgs.json")).expect("data/nations/orgs.json"));
    if let Some(l) = lists.scopes.get(scope) { return l.iter().map(|g| Some(g.clone())).collect(); }
    let arms = || ARMS.iter().map(|g| Some(g.to_string()));
    match scope {
        "arms" => arms().collect(),
        "supervised" => { let mut v = scope_goods("technology"); for g in arms() { if !v.contains(&g) { v.push(g); } } v }
        _ => scope_goods(scope),
    }
}
pub fn temptation(w: &World, c: CountryId, t: CountryId) -> f64 {
    let co = w.country(c);
    let master = w.warfare.puppets.iter().any(|p| p.country == c && p.master == t);
    w.diplomacy.score(c, t) / 100.0 + 1.3 * trade_share(w, c, t).min(0.4) + if allied(w, c, t) { 0.25 } else { 0.0 } + if master { 0.6 } else { 0.0 } + if co.politics.regime.democratic() { -0.12 } else { 0.08 } - 0.3 * w.diplomacy.threat(c, t) - 0.38
}
fn enforce(w: &mut World, ctx: &Ctx, c: CountryId, t: CountryId, scope: &str, cause: CauseId) {
    let k = w.country(t).iso3.clone();
    let has = |w: &World, g: &Option<String>| w.country(c).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, good, on: true } if *country == k && (good.is_none() || good == g)));
    let ops: Vec<LawOp> = goods(ctx.data, scope).into_iter().filter(|g| !has(w, g)).map(|good| LawOp::Embargo { country: k.clone(), good, on: true }).collect();
    if !ops.is_empty() { ni_core::laws::enact(w, ctx.data, c, &ops, cause); }
}
fn drop_measures(w: &mut World, c: CountryId, cause: CauseId) { w.country_mut(c).measures.retain(|m| !(m.cause == cause && matches!(m.op, LawOp::Embargo { .. }))); }
pub fn release(w: &mut World, c: CountryId) { for r in w.orgs.regimes.clone() { drop_measures(w, c, r.cause); } for r in &mut w.orgs.regimes { r.evaders.retain(|e| e.country != c); } }
#[allow(clippy::too_many_arguments)]
pub fn open(w: &mut World, ctx: &Ctx, t: CountryId, scope: &str, since: Date, yes: &[CountryId], cause: CauseId, past: bool) {
    let id = fresh(w);
    let old: Vec<(u32, CauseId)> = w.orgs.regimes.iter().filter(|r| r.target == t && r.ended.is_none() && breadth(&r.scope) < breadth(scope)).map(|r| (r.id, r.cause)).collect();
    let mut evaders = vec![];
    let now = w.date;
    for c in members(w, "un") {
        if c == t { continue; }
        let hidden = temptation(w, c, t) - if yes.contains(&c) { 0.25 } else { 0.0 } > 0.0 && !answers_himself(w, c);
        if hidden { evaders.push(Evader { country: c, since: now, trace: 0.0, known: None }); } else { enforce(w, ctx, c, t, scope, cause); }
    }
    let first = Date(since.0.max(now.0)).plus(12);
    w.orgs.regimes.push(SanctionRegime { id, target: t, scope: scope.into(), since, review: if past { now.plus(3 + (id as i32 * 5) % 10) } else { first }, ended: None, cause, evaders });
    if scope == "everything" { for (_, c) in &old { for x in w.country_ids().collect::<Vec<_>>() { drop_measures(w, x, *c); } } for r in &mut w.orgs.regimes { if old.iter().any(|o| o.0 == r.id) { r.ended = Some(now); } } }
    if past { return; }
    let hurt: f64 = w.country_ids().filter(|c| bound(w, *c, t) > 0).map(|c| trade_share(w, t, c)).sum();
    w.impact(cref(t), -(0.15 + 0.5 * hurt).min(0.6), 0.0, cause);
}
pub fn close(w: &mut World, id: u32, cause: CauseId) {
    let now = w.date;
    let Some(r) = w.orgs.regimes.iter_mut().find(|r| r.id == id && r.ended.is_none()) else { return };
    r.ended = Some(now);
    let (t, c) = (r.target, r.cause);
    for x in w.country_ids().collect::<Vec<_>>() { drop_measures(w, x, c); }
    isolate(w, t, -0.3);
    w.impact(cref(t), 0.25, 0.0, cause);
    w.emit(Event::new("un_sanctions_lifted", 58.0).country(t).cause(cause).args(args! {"to" => cref(t)}));
}

pub fn preview(w: &World, cmd: &Command) -> Result<Preview, String> {
    let id = cmd.num("regime")? as u32;
    let r = w.orgs.regimes.iter().find(|r| r.id == id && r.ended.is_none()).ok_or("these sanctions are no longer in force")?;
    if r.target == cmd.actor { return Err("these sanctions target us".into()); }
    if !w.orgs.member("un", cmd.actor) { return Err("we are not a member of this organisation".into()); }
    let evades = r.evaders.iter().any(|e| e.country == cmd.actor);
    let mut p = Preview::default();
    match cmd.str("step")? {
        "evade" => { if evades { return Err("we are already evading these sanctions".into()); } p.cost.capital = 3.0; p.effects.insert("trade_regained".into(), trade_share(w, cmd.actor, r.target)); p.warnings.push("warn.evasion".into()); p.winners.push((cref(r.target), 0.3, "why.relations".into())); }
        "enforce" => { if !evades { return Err("we already enforce these sanctions".into()); } p.cost.capital = 2.0; p.losers.push((cref(r.target), -0.2, "why.relations".into())); }
        _ => return Err("unknown step".into()),
    }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let (me, id) = (cmd.actor, cmd.num("regime")? as u32);
    let i = w.orgs.regimes.iter().position(|r| r.id == id).ok_or("these sanctions are no longer in force")?;
    let r = w.orgs.regimes[i].clone();
    let cause = w.cause(Some(me), "cause.un_compliance", args! {"from" => cref(me), "to" => cref(r.target)}, true);
    if cmd.str("step")? == "evade" {
        let since = w.date;
        w.orgs.regimes[i].evaders.push(Evader { country: me, since, trace: 0.0, known: None });
        drop_measures(w, me, r.cause);
        shift(w, me, r.target, 4.0, 0.5);
        done("result.un_evading", cause, args! {"country" => cref(r.target)})
    } else {
        w.orgs.regimes[i].evaders.retain(|e| e.country != me);
        enforce(w, ctx, me, r.target, &r.scope, r.cause);
        shift(w, me, r.target, -5.0, 0.4);
        done("result.un_enforcing", cause, args! {"country" => cref(r.target)})
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for i in 0..w.orgs.regimes.len() {
        let r = w.orgs.regimes[i].clone();
        if r.ended.is_some() { continue; }
        let t = r.target;
        if now.0 % 6 == (r.id % 6) as i32 {
            for c in members(w, "un") {
                if c == t || answers_himself(w, c) { continue; }
                let wants = temptation(w, c, t) - 0.7 * w.orgs.isolated(c);
                match r.evaders.iter().find(|e| e.country == c) {
                    Some(e) if wants < if e.known.is_some() { 0.12 } else { -0.12 } => { w.orgs.regimes[i].evaders.retain(|e| e.country != c); enforce(w, ctx, c, t, &r.scope, r.cause); }
                    None if wants > 0.1 => { drop_measures(w, c, r.cause); w.orgs.regimes[i].evaders.push(Evader { country: c, since: now, trace: 0.0, known: None }); }
                    None => enforce(w, ctx, c, t, &r.scope, r.cause),
                    _ => {}
                }
            }
        }
        let watch: Vec<CountryId> = w.orgs.council(now).into_iter().filter(|x| w.diplomacy.score(*x, t) < 0.0).collect();
        for k in 0..w.orgs.regimes[i].evaders.len() {
            let e = w.orgs.regimes[i].evaders[k].clone();
            if e.known.is_some() { if now.months_since(e.since) % 3 == 0 { isolate(w, e.country, 0.012); } continue; }
            let eye = watch.iter().filter(|x| **x != e.country).map(|x| intel(w, *x, e.country).max(0.7 * intel(w, *x, t))).fold(0.0, f64::max);
            let volume = (4.0 * trade_share(w, t, e.country)).min(1.0) + 0.15;
            let trace = e.trace + 0.12 * eye * volume * breadth(&r.scope) as f64 / 3.0;
            w.orgs.regimes[i].evaders[k].trace = trace;
            if trace < 1.0 { continue; }
            w.orgs.regimes[i].evaders[k].known = Some(now);
            isolate(w, e.country, 0.08);
            standing_loss(w, e.country, 0.02);
            let cause = w.cause(Some(e.country), "cause.un_evasion", args! {"from" => cref(e.country), "to" => cref(t)}, false);
            for x in &watch { if *x != e.country { shift(w, *x, e.country, -7.0, 0.5); } }
            w.impact(cref(e.country), -0.12, 0.0, cause);
            w.emit(Event::new("un_evasion", 52.0).country(e.country).country(t).cause(cause).args(args! {"from" => cref(e.country), "to" => cref(t)}));
        }
        if now >= r.review {
            w.orgs.regimes[i].review = now.plus(12);
            let gravity = agenda::about(w, t).map_or(0.0, |x| x.gravity).max(0.75 * agenda::turmoil(w.country(t)));
            if !w.orgs.drafts.iter().any(|d| d.lifts == Some(r.id) && d.stage == Stage::Tabled) {
                let victim = agenda::about(w, t).and_then(|x| x.victim);
                let d = Draft { kind: "lift".into(), scope: r.scope.clone(), target: t, victim, matter: "review".into(), gravity, tabled: now, vote_on: now.plus(1), lifts: Some(r.id), ..Default::default() };
                let b = vote::poll(w, ctx, &d, &council::voters(w, &d), true);
                if council::passes(&d, &b) || b.iter().any(|x| x.why.iter().any(|y| y.0.ends_with("lobbied"))) { council::table(w, d); } else {
                    let Some(who) = b.iter().min_by(|a, b| b.veto.cmp(&a.veto).then(a.score.total_cmp(&b.score))).map(|x| cref(x.country)) else { continue };
                    w.emit(Event::new("un_sanctions_kept", 45.0).country(t).cause(r.cause).args(args! {"to" => cref(t), "from" => who, "yes" => vote::tally(&b).0}));
                }
            }
        }
    }
    w.orgs.regimes.retain(|r| r.ended.is_none_or(|e| now.months_since(e) < 60));
}
