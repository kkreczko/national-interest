use super::{poll, *};

pub const IDS: [&str; 10] = ["cede", "request_land", "swap_land", "unify", "referendum", "release_region", "autonomy", "recognise", "land_claim", "crisis"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("nations.")) }

pub fn rare(o: &Candidate) -> bool { owns(&o.action) || o.key == "option.peace_cession" || o.key == "option.demand_cede_region" }

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let who = || param("country", ParamKind::Country);
    let land = || param("region", ParamKind::Region);
    vec![
        action("nations.cede", "foreign", false, vec![who(), land(), optional("price", num(0.0, 0.5, "gdp"))]),
        action("nations.request_land", "foreign", false, vec![who(), land(), optional("price", num(0.0, 0.5, "gdp"))]),
        action("nations.swap_land", "foreign", false, vec![who(), land(), param("other", ParamKind::Region)]),
        action("nations.unify", "foreign", false, vec![who(), param("into", choice(&["us", "them"]))]),
        action("nations.referendum", "politics", false, vec![land(), param("question", choice(&["independence", "join"])), optional("country", ParamKind::Country)]),
        action("nations.release_region", "politics", false, vec![land(), optional("debt", num(0.0, 1.5, "share")), optional("coin", choice(&["own", "keep"]))]),
        action("nations.autonomy", "politics", false, vec![land(), param("level", num(0.0, 1.0, "share"))]),
        action("nations.recognise", "foreign", false, vec![who(), param("step", choice(&["accept", "revoke"]))]),
        action("nations.land_claim", "foreign", false, vec![land(), param("step", choice(&["raise", "drop"]))]),
        action("nations.crisis", "politics", false, vec![param("crisis", num(0.0, 1e9, "id")), param("step", choice(&["autonomy", "referendum", "release", "refuse"]))]),
    ]
}

fn place(w: &World, ctx: &Ctx, cmd: &Command, k: &str) -> Result<RegionId, String> {
    let r = match cmd.entity(k) { Ok(EntityRef::Region(r)) => r, _ => ctx.data.find_region(cmd.str(k)?).ok_or("unknown region")? };
    if r.i() < w.region_loc.len() { Ok(r) } else { Err("unknown region".into()) }
}
fn mine(w: &World, me: CountryId, r: RegionId) -> Result<RegionId, String> {
    if w.owner(r) != me { return Err("this region is not ours".into()); }
    if w.territory.moving(r) { return Err("this region is already being transferred".into()); }
    if w.country(me).regions.len() < 2 { return Err("this is our only region".into()); }
    if w.region(r).occupied_by.is_some() { return Err("this region is under occupation".into()); }
    Ok(r)
}
fn other(w: &World, ctx: &Ctx, cmd: &Command) -> Result<CountryId, String> {
    let c = cmd.country(ctx.data, "country")?;
    if c == cmd.actor { return Err("choose another country".into()); }
    if !w.country(c).alive() { return Err("this state no longer exists".into()); }
    if at_war(w, cmd.actor, c) { return Err("peace first".into()); }
    Ok(c)
}
fn usd(w: &World, c: CountryId) -> f64 { let m = &w.country(c).econ.m; m.gdp / m.fx.max(1e-9) }
fn share(w: &World, r: RegionId) -> f64 { let c = w.country(w.owner(r)); w.region(r).pop.total() / c.population().max(1e-9) }
fn worth(w: &World, r: RegionId) -> f64 { let c = w.country(w.owner(r)); w.region(r).econ.gdp_y.max(0.0) / c.econ.m.fx.max(1e-9) }
fn nation(c: &Country) -> f64 { let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.views[3] * g.size; n += g.size; } s / f64::max(n, 1e-9) }

pub fn take(w: &World, ctx: &Ctx, me: CountryId, r: RegionId, price: f64) -> Vec<(&'static str, f64)> {
    let from = w.owner(r);
    let mut v = vec![("why.land_gain", 0.15 + 0.6 * (worth(w, r) / usd(w, me).max(1e-9)).sqrt().min(1.0)), ("why.old_claim", 0.8 * w.territory.claim(me, r)), ("why.price", -3.0 * price / usd(w, me).max(1e-9))];
    let feeling = poll::support(w, ctx.data, r, Question::Join, Some(me), true);
    v.push(("why.peoples_will", 0.9 * (poll::backing(w, r, &feeling) - 0.4)));
    v.push(("why.relations", 0.2 * w.diplomacy.score(me, from) / 100.0));
    v.push(("why.damage", -0.8 * w.region(r).damage));
    v.retain(|x| x.1.abs() > 0.005);
    v
}
pub fn give(w: &World, ctx: &Ctx, me: CountryId, r: RegionId, to: CountryId, price: f64) -> Vec<(&'static str, f64)> {
    let c = w.country(me);
    let k = share(w, r);
    let mut v = vec![("why.land_loss", -0.7 - 2.5 * k - if c.capital == r { 3.0 } else { 0.0 }), ("why.price", 0.28 * (price / worth(w, r).max(1e-9)).min(6.0))];
    v.push(("why.pride", -0.1 - 0.4 * nation(c).max(0.0) - 0.25 * aggression(w, me)));
    v.push(("why.their_claim", 0.25 * w.territory.claim(to, r)));
    v.push(("why.relations", 0.35 * w.diplomacy.score(me, to) / 100.0));
    let want = poll::support(w, ctx.data, r, Question::Join, Some(to), true);
    v.push(("why.peoples_will", 0.6 * (poll::backing(w, r, &want) - 0.5).max(0.0)));
    v.push(("why.empty_purse", 0.8 * (0.95 - c.econ.x.funding).max(0.0)));
    v.retain(|x| x.1.abs() > 0.005);
    v
}
pub fn marry(w: &World, me: CountryId, with: CountryId, into: CountryId) -> Vec<(&'static str, f64)> {
    let (a, b) = (w.country(me), w.country(with));
    let pc = |c: &Country| c.econ.m.gdp_real.max(1e-9) / c.population().max(1e-9);
    let kin = [(me, with), (with, me)].iter().any(|(x, y)| w.territory.statehood(*x).is_some_and(|s| s.parent == *y)) || a.currency.code == b.currency.code;
    let mut v = vec![("why.sovereignty", -0.75 - 0.5 * nation(a) - if into == me { 0.0 } else { 0.45 })];
    v.push(("why.relations", 0.9 * (w.diplomacy.score(me, with) - 55.0) / 45.0));
    v.push(("why.common_past", if kin { 0.45 } else { 0.0 }));
    v.push(("why.prosperity", 0.35 * (pc(b) / pc(a)).ln().clamp(-1.5, 1.5)));
    v.push(("why.common_threat", 0.5 * common_threat(w, me, with)));
    v.push(("why.regime_gap", if a.politics.regime.democratic() == b.politics.regime.democratic() { 0.1 } else { -0.7 }));
    v.push(("why.size", if into == me { 0.15 } else { -0.12 * (usd(w, me) / usd(w, with).max(1e-9)).max(1e-3).ln().clamp(-2.0, 4.0) }));
    v.push(("why.master", if w.warfare.puppets.iter().any(|p| p.country == me && p.master == with) { 1.4 } else { 0.0 }));
    v.push(("why.debt", -0.5 * (b.econ.m.debt / b.econ.m.gdp.max(1e-9) - 0.9).max(0.0)));
    v.retain(|x| x.1.abs() > 0.005);
    v
}
pub fn value(w: &World, ctx: &Ctx, me: CountryId, o: &Offer) -> f64 {
    match &o.what {
        OfferKind::Land { regions, price, swap, ask } => {
            if regions.iter().chain(swap).any(|r| w.territory.moving(*r)) { return -1.0; }
            let mut s = 0.0;
            for r in regions { s += if *ask { sum(&give(w, ctx, me, *r, o.from, *price)) } else { sum(&take(w, ctx, me, *r, *price)) }; }
            for r in swap { s += if *ask { sum(&take(w, ctx, me, *r, 0.0)) } else { sum(&give(w, ctx, me, *r, o.from, 0.0)) }; }
            s
        }
        OfferKind::Union { into } => sum(&marry(w, me, o.from, *into)),
        _ => 0.0,
    }
}
pub fn agree(w: &mut World, ctx: &Ctx, o: &Offer) {
    let _ = ctx;
    match &o.what {
        OfferKind::Land { regions, price, swap, ask } => {
            let (giver, taker) = if *ask { (o.to, o.from) } else { (o.from, o.to) };
            let cause = w.cause(Some(giver), "cause.land_deal", args! {"from" => cref(giver), "to" => cref(taker), "region" => name(regions[0])}, false);
            let back = regions.iter().all(|r| w.territory.claim(taker, *r) > 0.6);
            let deal = |from: CountryId, to: CountryId, regions: Vec<RegionId>, price: f64| Handover { kind: if price > 0.0 { Passing::Sale } else if back { Passing::Restitution } else { Passing::Cession }, basis: Basis::Consent, from, to: Some(to), regions, by: Some(to), price, cause, ..Default::default() };
            queue(w, deal(giver, taker, regions.clone(), *price));
            if !swap.is_empty() { queue(w, deal(taker, giver, swap.clone(), 0.0)); }
            shift(w, giver, taker, 8.0, 0.6);
            for (c, r) in regions.iter().map(|r| (giver, *r)).chain(swap.iter().map(|r| (taker, *r))) { let k = share(w, r); w.impact(cref(c), -(0.15 + 1.2 * k).min(0.8) * if swap.is_empty() { 1.0 } else { 0.5 }, 0.0, cause); }
        }
        OfferKind::Union { into } => {
            let from = if *into == o.from { o.to } else { o.from };
            let cause = w.cause(Some(o.from), "cause.union", args! {"from" => cref(from), "to" => cref(*into)}, false);
            let regions: Vec<RegionId> = w.country(from).regions.iter().map(|r| r.id).collect();
            queue(w, Handover { kind: Passing::Union, basis: Basis::Consent, from, to: Some(*into), regions, by: Some(*into), debt: 1.0, army: 1.0, coin: Coin::Keep, support: 0.6, due: w.date.plus(3), cause, ..Default::default() });
            w.emit(Event::new("territory.union_agreed", 92.0).country(*into).country(from).cause(cause).args(args! {"from" => cref(from), "to" => cref(*into)}));
        }
        _ => {}
    }
}

fn dispute(w: &World, holder: CountryId) -> Option<usize> { w.territory.contests.iter().rposition(|x| x.settled.is_none() && x.holder == holder) }
fn reasons(p: &mut Preview, who: EntityRef, v: &[(&'static str, f64)]) { for (k, x) in v { let e = (who, *x, k.to_string()); if *x > 0.0 { p.winners.push(e) } else { p.losers.push(e) } } }
fn step(v: &str) -> Result<&str, String> { if ["autonomy", "referendum", "release", "refuse"].contains(&v) { Ok(v) } else { Err("unknown step".into()) } }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("nations.") {
        "cede" => {
            let t = other(w, ctx, cmd)?;
            let r = mine(w, me, place(w, ctx, cmd, "region")?)?;
            if c.capital == r { return Err("we will not give up the capital".into()); }
            let v = take(w, ctx, t, r, cmd.opt_num("price", 0.0).clamp(0.0, 0.5) * usd(w, t));
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, cref(t), &v);
            p.cost.capital = 15.0 + 70.0 * share(w, r);
            p.warnings.push("warn.land_loss".into());
        }
        "request_land" => {
            let t = other(w, ctx, cmd)?;
            let r = mine(w, t, place(w, ctx, cmd, "region")?).map_err(|e| if e == "this region is not ours" { "this region does not belong to the addressee".to_string() } else { e })?;
            let price = cmd.opt_num("price", 0.0).clamp(0.0, 0.5);
            let v = give(w, ctx, t, r, me, price * usd(w, me));
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, cref(t), &v);
            p.cost.capital = 8.0;
            if price > 0.0 { p.effects.insert("land_price".into(), price); }
        }
        "swap_land" => {
            let t = other(w, ctx, cmd)?;
            let r = mine(w, me, place(w, ctx, cmd, "region")?)?;
            let q = mine(w, t, place(w, ctx, cmd, "other")?).map_err(|e| if e == "this region is not ours" { "this region does not belong to the addressee".to_string() } else { e })?;
            if c.capital == r { return Err("we will not give up the capital".into()); }
            let mut v = take(w, ctx, t, r, 0.0);
            v.extend(give(w, ctx, t, q, me, 0.0));
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, cref(t), &v);
            p.cost.capital = 15.0 + 45.0 * share(w, r);
        }
        "unify" => {
            let t = other(w, ctx, cmd)?;
            let into = match cmd.str("into")? { "us" => me, "them" => t, _ => return Err("unknown option".into()) };
            let v = marry(w, t, me, into);
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, cref(t), &v);
            p.cost.capital = 60.0;
            if wars_of(w, t).next().is_some() { p.warnings.push("warn.inherit_war".into()); }
            p.warnings.push(if into == me { "warn.union_debt" } else { "warn.union_end" }.into());
        }
        "referendum" => {
            let r = mine(w, me, place(w, ctx, cmd, "region")?)?;
            let q = Question::parse(cmd.str("question")?).ok_or("unknown question")?;
            let to = if q == Question::Join { Some(other(w, ctx, cmd)?) } else { None };
            if c.capital == r { return Err("the capital cannot vote to leave".into()); }
            if w.territory.polls.iter().any(|p| p.region == r && !p.held) { return Err("a vote has already been called".into()); }
            let t = poll::support(w, ctx.data, r, q, to, true);
            p.effects.insert("poll_yes".into(), t.yes);
            p.effects.insert("poll_turnout".into(), t.turnout);
            reasons(&mut p, name(r), &t.why);
            p.cost.capital = 18.0 + 25.0 * share(w, r);
            p.warnings.push("warn.poll_binding".into());
        }
        "release_region" => {
            let r = mine(w, me, place(w, ctx, cmd, "region")?)?;
            if c.capital == r { return Err("we will not give up the capital".into()); }
            let t = poll::support(w, ctx.data, r, Question::Independence, None, true);
            reasons(&mut p, name(r), &t.why);
            p.effects.insert("poll_yes".into(), t.yes);
            p.cost.capital = 20.0 + 70.0 * share(w, r);
            p.warnings.push("warn.land_loss".into());
        }
        "autonomy" => {
            let r = mine(w, me, place(w, ctx, cmd, "region")?)?;
            let now = poll::autonomy(w, r);
            let to = cmd.num("level")?.clamp(0.0, 1.0);
            if (to - now).abs() < 0.05 { return Err("this region already has that much self-rule".into()); }
            p.cost.capital = 6.0 + 22.0 * (to - now).abs();
            p.effects.insert("autonomy".into(), to);
            let drop = 1.3 * (now - to);
            reasons(&mut p, name(r), &[(if to > now { "why.autonomy" } else { "why.lost_autonomy" }, -drop)]);
            if to < now { p.warnings.push("warn.autonomy_cut".into()); }
        }
        "recognise" => {
            let t = cmd.country(ctx.data, "country")?;
            if t == me { return Err("choose another country".into()); }
            let i = dispute(w, t).ok_or("there is no disputed border change here")?;
            let x = &w.territory.contests[i];
            let yes = x.accepted.contains(&me);
            match cmd.str("step")? {
                "accept" => { if yes { return Err("we already recognise it".into()); } p.cost.capital = if x.loser == me { 45.0 } else { 6.0 }; p.winners.push((cref(t), 0.4, "why.relations".into())); if x.loser != me && w.country(x.loser).alive() { p.losers.push((cref(x.loser), -0.45, "why.relations".into())); } else { p.warnings.push("warn.give_up_claim".into()); } }
                "revoke" => { if !yes { return Err("we do not recognise it anyway".into()); } if x.by_treaty(me) { return Err("our own consent cannot be withdrawn".into()); } p.cost.capital = 8.0; p.losers.push((cref(t), -0.6, "why.relations".into())); }
                _ => return Err("unknown step".into()),
            }
        }
        "land_claim" => {
            let r = place(w, ctx, cmd, "region")?;
            let t = w.owner(r);
            let has = w.territory.claim(me, r) > 0.0;
            match cmd.str("step")? {
                "raise" => { if t == me { return Err("this region is already ours".into()); } if w.territory.claim(me, r) > 0.35 { return Err("we already claim this region".into()); } p.cost.capital = 10.0; p.losers.push((cref(t), -0.4, "why.relations".into())); p.warnings.push("warn.claim".into()); }
                "drop" => { if !has { return Err("we make no such claim".into()); } p.cost.capital = 12.0; p.winners.push((cref(t), 0.35, "why.relations".into())); }
                _ => return Err("unknown step".into()),
            }
        }
        "crisis" => {
            let id = cmd.num("crisis")? as u32;
            let x = w.territory.crises.iter().find(|x| x.id == id && x.ended.is_none()).ok_or("this dispute is already closed")?;
            if x.country != me { return Err("this is not our matter".into()); }
            let s = step(cmd.str("step")?)?;
            if x.answer.as_deref() == Some(s) { return Err("we have already given this answer".into()); }
            let r = x.regions[0];
            let t = poll::support(w, ctx.data, r, Question::Independence, None, true);
            p.effects.insert("poll_yes".into(), t.yes);
            reasons(&mut p, name(r), &t.why);
            p.cost.capital = match s { "autonomy" => 16.0, "referendum" => 20.0, "release" => 20.0 + 70.0 * share(w, r), _ => 2.0 };
            match s { "release" => p.warnings.push("warn.land_loss".into()), "refuse" => p.warnings.push("warn.crisis_refused".into()), "referendum" => p.warnings.push("warn.poll_binding".into()), _ => {} }
        }
        _ => return Err("unknown action".into()),
    }
    Ok(p)
}

pub fn grant(w: &mut World, r: RegionId, level: f64, cause: CauseId) {
    let today = w.date;
    let was = w.territory.autonomy(r);
    let e = w.territory.rule.entry(r).or_default();
    (e.autonomy, e.since, e.cause) = (level, today, Some(cause));
    if level > was { e.goal = 0.0; }
    let c = w.owner(r);
    let x = w.region_mut(r);
    x.unrest = (x.unrest - 0.35 * (level - was)).clamp(0.0, 1.0);
    for k in 0..10 { w.impact(EntityRef::Group(c, k), -0.04 * (level - was).max(0.0), 0.0, cause); }
    w.emit(Event::new(if level > was { "territory.autonomy_granted" } else { "territory.autonomy_cut" }, 56.0).country(c).region(r).cause(cause).args(args! {"region" => name(r), "country" => cref(c), "level" => (level * 100.0).round()}));
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    preview(w, ctx, cmd)?;
    let today = w.date;
    let done = |key: &str, cause: CauseId, a: Args| Ok(Outcome { args: a, ..Outcome::ok(key, cause) });
    let get = |w: &World, k: &str| place(w, ctx, cmd, k);
    match cmd.action.trim_start_matches("nations.") {
        "cede" => { let (t, r) = (other(w, ctx, cmd)?, get(w, "region")?); let price = cmd.opt_num("price", 0.0).clamp(0.0, 0.5) * usd(w, t); crate::actions::propose(w, ctx, me, t, OfferKind::Land { regions: vec![r], price, swap: vec![], ask: false }, |w| sum(&take(w, ctx, t, r, price))) }
        "request_land" => { let (t, r) = (other(w, ctx, cmd)?, get(w, "region")?); let price = cmd.opt_num("price", 0.0).clamp(0.0, 0.5) * usd(w, me); crate::actions::propose(w, ctx, me, t, OfferKind::Land { regions: vec![r], price, swap: vec![], ask: true }, |w| sum(&give(w, ctx, t, r, me, price))) }
        "swap_land" => { let (t, r, q) = (other(w, ctx, cmd)?, get(w, "region")?, get(w, "other")?); crate::actions::propose(w, ctx, me, t, OfferKind::Land { regions: vec![r], price: 0.0, swap: vec![q], ask: false }, |w| sum(&take(w, ctx, t, r, 0.0)) + sum(&give(w, ctx, t, q, me, 0.0))) }
        "unify" => { let t = other(w, ctx, cmd)?; let into = if cmd.str("into")? == "us" { me } else { t }; crate::actions::propose(w, ctx, me, t, OfferKind::Union { into }, |w| sum(&marry(w, t, me, into))) }
        "referendum" => {
            let r = get(w, "region")?;
            let q = Question::parse(cmd.str("question")?).unwrap_or_default();
            let to = if q == Question::Join { Some(other(w, ctx, cmd)?) } else { None };
            let cause = w.cause(Some(me), "cause.referendum", args! {"country" => cref(me), "region" => name(r)}, false);
            poll::call(w, r, me, q, to, None, true, cause);
            done("result.poll_called", cause, args! {"region" => name(r)})
        }
        "release_region" => {
            let r = get(w, "region")?;
            let cause = w.cause(Some(me), "cause.release_region", args! {"country" => cref(me), "region" => name(r)}, false);
            let support = poll::support(w, ctx.data, r, Question::Independence, None, true).yes;
            let regions = poll::whole(w, ctx.data, r);
            let coin = cmd.str("coin").ok().and_then(Coin::parse).unwrap_or_default();
            let (state, regime) = (known(ctx.data, r).map(|k| k.iso3.clone()), Some(w.country(me).politics.regime));
            queue(w, Handover { kind: Passing::Secession, basis: Basis::Consent, from: me, to: None, state, regions, by: Some(me), debt: cmd.opt_num("debt", 1.0).clamp(0.0, 1.5), coin, army: 0.5, regime, support, due: today.plus(2), cause, ..Default::default() });
            done("result.region_released", cause, args! {"region" => name(r)})
        }
        "autonomy" => {
            let r = get(w, "region")?;
            let cause = w.cause(Some(me), "cause.autonomy", args! {"country" => cref(me), "region" => name(r)}, false);
            grant(w, r, cmd.num("level")?.clamp(0.0, 1.0), cause);
            done("result.autonomy", cause, args! {"region" => name(r)})
        }
        "recognise" => {
            let t = cmd.country(ctx.data, "country")?;
            let i = dispute(w, t).ok_or("there is no disputed border change here")?;
            let cause = w.cause(Some(me), "cause.recognition", args! {"from" => cref(me), "to" => cref(t)}, false);
            if cmd.str("step")? == "accept" { accept_land(w, i, me, cause); done("result.recognised", cause, args! {"country" => cref(t)}) } else { revoke(w, i, me); done("result.unrecognised", cause, args! {"country" => cref(t)}) }
        }
        "land_claim" => {
            let r = get(w, "region")?;
            let t = w.owner(r);
            let cause = w.cause(Some(me), "cause.land_claim", args! {"from" => cref(me), "to" => cref(t), "region" => name(r)}, false);
            let up = cmd.str("step")? == "raise";
            w.territory.claims.retain(|c| !(c.by == me && c.region == r));
            if up { w.territory.claims.push(Claim { region: r, by: me, weight: if ctx.data.regions[r.i()].iso3 == w.country(me).iso3 { 0.7 } else { 0.4 }, since: today, key: "stated".into(), cause: Some(cause) }); }
            shift(w, me, t, if up { -22.0 } else { 16.0 }, 0.7);
            w.emit(Event::new(if up { "territory.claimed" } else { "territory.claim_dropped" }, 58.0).country(me).country(t).region(r).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "region" => name(r)}));
            done(if up { "result.claim_raised" } else { "result.claim_dropped" }, cause, args! {"region" => name(r)})
        }
        "crisis" => {
            let id = cmd.num("crisis")? as u32;
            let i = w.territory.crises.iter().position(|x| x.id == id).ok_or("this dispute is already closed")?;
            let s = cmd.str("step")?.to_string();
            let r = w.territory.crises[i].regions[0];
            let cause = w.cause(Some(me), "cause.crisis_answer", args! {"country" => cref(me), "region" => name(r), "step" => format!("#crisis.{s}")}, false);
            let declared = w.territory.crises[i].stage == "declared";
            w.territory.crises[i].answer = Some(s.clone());
            match s.as_str() {
                "autonomy" => { let to = (w.territory.autonomy(r) + 0.45).min(1.0); grant(w, r, to, cause); if !declared { let x = &mut w.territory.crises[i]; x.ended = Some(today); x.outcome = "autonomy".into(); } }
                "referendum" => { poll::call(w, r, me, Question::Independence, None, w.territory.crises[i].state.clone(), true, cause); let x = &mut w.territory.crises[i]; x.ended = Some(today); x.outcome = "referendum".into(); }
                "release" => { poll::free(w, i, Basis::Consent, cause, 1.0, Coin::Own, 0.6); }
                _ => { let x = w.region_mut(r); x.unrest = (x.unrest + 0.08).min(1.0); }
            }
            done("result.crisis_answered", cause, args! {"region" => name(r)})
        }
        _ => Err("unknown action".into()),
    }
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let mut out = vec![];
    if w.territory.is_empty() && w.wars.iter().all(|x| x.until.is_some() || x.attackers.first() != Some(&me) && x.defenders.first() != Some(&me)) { return out; }
    let c = w.country(me);
    let free = c.politics.regime.democratic();
    let iso = |x: CountryId| w.country(x).iso3.clone();
    let mut add = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("nations.{action}"), params, key: format!("option.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    for x in w.territory.crises.iter().filter(|x| x.ended.is_none() && x.country == me && x.answer.is_none()) {
        let r = x.regions[0];
        let t = poll::support(w, ctx.data, r, Question::Independence, None, true);
        let tag = args! {"region" => name(r)};
        let hawk = aggression(w, me);
        add("crisis", json!({"crisis": x.id, "step": "autonomy"}), "crisis_autonomy", tag.clone(), &[("stability", 0.55 - 0.25 * hawk), ("power", -0.15), ("prestige", if free { 0.1 } else { -0.2 })]);
        if free && t.yes < 0.52 { add("crisis", json!({"crisis": x.id, "step": "referendum"}), "crisis_referendum", tag.clone(), &[("stability", 0.35 + 1.5 * (0.5 - t.yes)), ("ideology", 0.25), ("power", -0.2)]); }
        if free && t.yes > 0.72 && !ctx.data.regions[r.i()].iso3.eq(&c.iso3) { add("crisis", json!({"crisis": x.id, "step": "release"}), "crisis_release", tag.clone(), &[("stability", 0.35), ("power", -0.5), ("prestige", -0.1)]); }
        add("crisis", json!({"crisis": x.id, "step": "refuse"}), "crisis_refuse", tag, &[("power", 0.25 + 0.3 * hawk), ("stability", if free { -0.2 } else { 0.05 }), ("prestige", 0.1)]);
    }
    for (i, x) in w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()) {
        let (a, b) = (x.attackers[0], x.defenders[0]);
        if a != me && b != me { continue; }
        let foe = if a == me { b } else { a };
        if super::spoils(w, &x.attackers, &x.defenders).is_empty() && super::spoils(w, &x.defenders, &x.attackers).is_empty() { continue; }
        let (v, theirs) = (sum(&war::peace_value(w, i, me, "cession", 0.0)), sum(&war::peace_value(w, i, foe, "cession", 0.0)));
        if v > 0.0 && (theirs > 0.0 || answers_himself(w, foe) && w.date.months_since(x.since) > 12) { add("peace", json!({"country": iso(foe), "terms": "cession"}), "peace_cession", args! {"country" => cref(foe)}, &[("security", 0.35 + v), ("survival", 0.25 + v), ("growth", 0.2)]); }
    }
    if w.territory.claims.iter().any(|k| k.by == me && k.weight > 0.4) {
        let near = neighbors(w);
        let goal = |g: &str, x: f64| x * c.ai.goals.get(g).copied().unwrap_or(0.4);
        let holders: BTreeSet<CountryId> = w.territory.claims.iter().filter(|k| k.by == me && k.weight > 0.4 && !w.territory.moving(k.region)).map(|k| w.owner(k.region)).collect();
        for x in holders {
            if x == me || at_war(w, me, x) || w.country(x).regions.len() < 2 || w.diplomacy.threats.iter().any(|t| t.from == me && t.to == x && (!t.resolved || t.demand == "cede_region" && w.date.months_since(t.made) < 24)) { continue; }
            let ratio = strength(c) * reach(w, &near, me, x) / known_strength(w, me, x).max(1e-6);
            if ratio < 2.0 || ni_military::nuclear::fear(w, me, x) > 0.3 || w.diplomacy.score(me, x) > 10.0 { continue; }
            let known = crate::power::intel(w, me, x);
            let belief = belief(w, &near, me, x, "war").iter().product::<f64>() * harm(w, &near, me, x, "war");
            let refused: f64 = defied(w, me, x, "war").into_iter().map(|(g, v)| goal(g, v)).sum();
            let best = w.territory.claims.iter().filter(|k| k.by == me && k.weight > 0.4 && w.owner(k.region) == x && !w.territory.moving(k.region) && w.country(x).capital != k.region).map(|k| {
                let odds = yields(belief - demand_cost(w, me, x, "cede_region", &json!({"region": EntityRef::Region(k.region)})), known);
                (odds * (goal("power", 0.5 * k.weight) + goal("prestige", 0.35 * k.weight)) + (1.0 - odds) * refused, k)
            }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.region.cmp(&a.1.region)));
            let Some((_, k)) = best.filter(|b| b.0 > 0.0) else { continue };
            let region = ctx.data.regions[k.region.i()].id.clone();
            add("demand", json!({"country": iso(x), "demand": "cede_region", "means": "war", "months": 4, "region": region}), "demand_cede_region", args! {"country" => cref(x), "region" => name(k.region)}, &[("power", 0.5 * k.weight), ("prestige", 0.35 * k.weight), ("security", -0.15), ("growth", -0.2)]);
        }
    }
    out
}
