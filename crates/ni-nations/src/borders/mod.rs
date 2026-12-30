pub mod ai;
pub mod effects;
pub mod protest;
pub mod rules;
pub mod view;

use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;

pub const IDS: [&str; 6] = ["border", "crossing", "transit", "pipeline", "closure", "blockade"];
pub fn owns(a: &str) -> bool { a.strip_prefix("nations.").is_some_and(|x| IDS.contains(&x)) }

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let who = || param("country", ParamKind::Country);
    vec![
        action("nations.border", "foreign", false, vec![who(), param("matter", choice(&["people", "goods"])), param("level", choice(&["open", "checks", "closed"])), optional("months", num(1.0, 60.0, "months"))]),
        action("nations.crossing", "foreign", false, vec![param("crossing", num(0.0, 1e6, "id")), param("step", choice(&["shut", "open"]))]),
        action("nations.transit", "foreign", false, vec![optional("country", ParamKind::Country), param("level", choice(&["open", "fee", "quota", "closed"])), optional("rate", num(0.002, 0.3, "share")), optional("quota", num(0.0, 5000.0, "kt")), optional("region", ParamKind::Region)]),
        action("nations.pipeline", "foreign", false, vec![who(), param("level", choice(&["open", "reduced", "closed"]))]),
        action("nations.closure", "foreign", false, vec![who(), param("matter", choice(&["ports", "air"])), param("level", choice(&["open", "closed"]))]),
        action("nations.blockade", "foreign", false, vec![param("blockade", num(0.0, 1e9, "id")), param("answer", choice(&["talk", "police", "wait"]))]),
    ]
}

pub fn adjacent(w: &World, a: CountryId, b: CountryId) -> bool { w.crossings(a, b).next().is_some() }
fn piped(w: &World, a: CountryId, b: CountryId) -> bool { w.crossings(a, b).any(|(_, e)| matches!(e.mode, Mode::PipelineOil | Mode::PipelineGas | Mode::Power)) }

pub fn check(w: &World, o: &BorderOrder) -> Result<(), String> {
    if !o.matter.levels().contains(&o.level) { return Err("this level does not fit this matter".into()); }
    if let Some(t) = o.on { if t == o.by { return Err("choose another country".into()); } if !w.country(t).alive() { return Err("this state no longer exists".into()); } }
    match o.matter {
        Lane::People | Lane::Goods => { let t = o.on.ok_or("name the neighbour")?; if !w.crossings(o.by, t).any(|(_, e)| matches!(e.mode, Mode::Road | Mode::Rail)) { return Err("we share no land border with this country".into()); } }
        Lane::Pipes => { let t = o.on.ok_or("name the neighbour")?; if !piped(w, o.by, t) { return Err("no pipeline or power line crosses the border with this country".into()); } }
        Lane::Ports => { o.on.ok_or("name the country")?; if !w.country(o.by).regions.iter().any(|r| r.coastal) { return Err("we have no seaports".into()); } }
        Lane::Air => { o.on.ok_or("name the country")?; }
        Lane::Transit => if let Some(r) = o.region { if o.on != Some(w.owner(r)) { return Err("this region does not belong to the named country".into()); } if !effects::exclaves(w, w.owner(r)).iter().any(|x| x.contains(&r)) { return Err("this region is not cut off from the rest of its country".into()); } },
    }
    match w.borders.orders.iter().find(|x| x.slot() == o.slot()) {
        None if o.level == Bar::Open => Err("this is already open".into()),
        Some(x) if x.level == o.level && !x.inherited && x.region == o.region && (x.rate - o.rate).abs() < 1e-9 && (x.quota - o.quota).abs() < 1e-9 => Err("this state is already in force".into()),
        _ => Ok(()),
    }
}

fn read(w: &World, ctx: &Ctx, cmd: &Command) -> Result<BorderOrder, String> {
    let me = cmd.actor;
    let level = Bar::parse(cmd.str("level")?).ok_or("unknown state")?;
    let named = || -> Result<Option<CountryId>, String> { if cmd.params.get("country").is_none_or(Value::is_null) { Ok(None) } else { cmd.country(ctx.data, "country").map(Some) } };
    let matter = match cmd.action.trim_start_matches("nations.") { "transit" => Lane::Transit, "pipeline" => Lane::Pipes, _ => Lane::parse(cmd.str("matter")?).ok_or("unknown matter")? };
    let mut o = BorderOrder::new(me, named()?, matter, level, w.date, cmd.str("why").unwrap_or("decision"));
    if level == Bar::Fee { o.rate = cmd.opt_num("rate", 0.02).clamp(0.002, 0.3); }
    if level == Bar::Quota { o.quota = cmd.num("quota").unwrap_or_else(|_| 0.5 * effects::permitted(w, me, o.on)).max(0.0); }
    if matter == Lane::Transit && cmd.params.get("region").is_some_and(|x| !x.is_null()) {
        let r = match cmd.entity("region") { Ok(EntityRef::Region(r)) => r, _ => ctx.data.find_region(cmd.str("region")?).ok_or("unknown region")? };
        if r.i() >= w.region_loc.len() { return Err("unknown region".into()); }
        o.region = Some(r);
        if o.on.is_none() { o.on = Some(w.owner(r)); }
    }
    if let Ok(m) = cmd.num("months") { o.until = Some(w.date.plus(m.clamp(1.0, 60.0) as i32)); }
    Ok(o)
}

fn price(w: &World, o: &BorderOrder) -> f64 {
    let was = w.borders.orders.iter().find(|x| x.slot() == o.slot()).map_or(0.0, BorderOrder::weight);
    let k = match o.matter { Lane::People => 7.0, Lane::Goods => 10.0, Lane::Transit => 8.0, Lane::Pipes => 11.0, Lane::Ports => 6.0, Lane::Air => 5.0 };
    let friend = o.on.is_some_and(|t| allied(w, o.by, t) || union(w, o.by, t));
    let d = o.weight() - was;
    if d <= 0.0 { 2.0 } else { (k * d * if friend { 2.0 } else { 1.0 }).max(2.0).round() }
}
pub fn union(w: &World, a: CountryId, b: CountryId) -> bool { ["EU", "EAEU"].iter().any(|k| w.country(a).in_bloc(k) && w.country(b).in_bloc(k)) }

fn crossing(w: &World, cmd: &Command) -> Result<(u32, CountryId, bool), String> {
    let i = cmd.num("crossing")? as u32;
    let (a, b) = w.network.edges.get(i as usize).and_then(|e| w.crossing(e)).ok_or("this is not a border crossing")?;
    let other = if a == cmd.actor { b } else if b == cmd.actor { a } else { return Err("this crossing is not on our border".into()) };
    let mine = |s: &Shut| s.kind == ShutKind::Other || s.kind == ShutKind::Crossing && s.who == Some(cmd.actor);
    let held = w.borders.shut.get(&i).is_some_and(|v| v.iter().any(mine));
    let shut = match cmd.str("step")? { "shut" => true, "open" => false, _ => return Err("unknown step".into()) };
    if shut && held { return Err("this crossing is already shut".into()); }
    if !shut && !held { return Err("we are not the ones keeping this crossing shut".into()); }
    if shut && w.network.edges[i as usize].capacity <= 0.0 { return Err("nothing runs through this crossing".into()); }
    Ok((i, other, shut))
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let mut p = Preview::default();
    let tell = |p: &mut Preview, v: Vec<Exposure>| for x in v.into_iter().take(14) { let e = (x.target, x.magnitude, x.key); if e.1 > 0.0 { p.winners.push(e) } else { p.losers.push(e) } };
    match cmd.action.trim_start_matches("nations.") {
        "crossing" => {
            let (i, t, shut) = crossing(w, cmd)?;
            let all: f64 = w.crossings(cmd.actor, t).map(|(_, e)| e.capacity * e.load.max(0.02)).sum::<f64>().max(1e-9);
            let e = &w.network.edges[i as usize];
            let part = e.capacity * e.load.max(0.02) / all;
            p.cost.capital = if shut { (1.0 + 7.0 * part).round() } else { 1.0 };
            p.effects.insert("border_share".into(), part);
            let run = effects::through(w, &[i]);
            p.effects.insert("trade_affected".into(), run.iter().map(|x| x.2).sum::<f64>() * w.country(cmd.actor).econ.m.fx);
            let own: f64 = run.iter().filter(|x| x.0 == cmd.actor || x.1 == cmd.actor).map(|x| x.2).sum();
            let k = if shut { -1.0 } else { 0.5 };
            p.losers.push((cref(t), k * (0.05 + 0.4 * part), "why.border.trade".into()));
            if own > 0.0 { p.losers.push((EntityRef::Group(cmd.actor, 6), k * (0.03 + 0.2 * part), "why.border.trade".into())); }
        }
        "blockade" => {
            let b = w.borders.blocked(cmd.num("blockade")? as u32).filter(|b| b.country == cmd.actor).ok_or("this blockade is over")?;
            protest::preview(w, b, cmd.str("answer")?, &mut p)?;
        }
        _ => {
            let o = read(w, ctx, cmd)?;
            check(w, &o)?;
            p.cost.capital = price(w, &o);
            tell(&mut p, effects::exposure(w, ctx, &o));
            let fx = w.country(o.by).econ.m.fx;
            for (k, v) in effects::forecast(w, &o) { p.effects.insert(k.into(), if matches!(k, "transit_value" | "fee_revenue" | "trade_with_them" | "trade_of_others") { v * fx } else { v }); }
            if let Some(t) = o.on {
                if o.level != Bar::Open {
                    if allied(w, o.by, t) { p.warnings.push("warn.border_ally".into()); }
                    if w.country(o.by).in_bloc("EU") && w.country(t).in_bloc("EU") && matches!(o.matter, Lane::People | Lane::Goods) { p.warnings.push("warn.border_union".into()); }
                    if ai::tempted(w, ctx.data, t, &o) { p.warnings.push("warn.border_answer".into()); }
                }
                if o.matter == Lane::Transit && o.level != Bar::Open && w.diplomacy.treaty(o.by, t, TreatyKind::Transit) { p.warnings.push("warn.border_treaty".into()); }
            }
            if o.level == Bar::Fee { p.warnings.push("warn.border_fee".into()); }
        }
    }
    Ok(p)
}

pub fn impose(w: &mut World, ctx: &Ctx, mut o: BorderOrder, how: &str) -> CauseId {
    let hit = effects::exposure(w, ctx, &o);
    let harmed = effects::bystanders(w, &o);
    let lifted = o.level == Bar::Open;
    let shown = if lifted { w.borders.orders.iter().find(|x| x.slot() == o.slot()).map_or(o.what(), BorderOrder::what) } else { o.what() };
    let target = o.on.map_or(json!("#border.everyone"), |t| json!(cref(t)));
    let cause = w.cause(Some(o.by), if lifted { "cause.border_lifted" } else { "cause.border_order" }, args! {"by" => cref(o.by), "on" => target, "what" => shown}, false);
    o.cause = Some(cause);
    let me = o.by;
    let broke = !lifted && o.matter == Lane::Transit && o.on.is_some_and(|t| w.diplomacy.treaty(me, t, TreatyKind::Transit));
    let on = o.on;
    w.order_border(o, how);
    for x in hit { w.impact(x.target, x.magnitude, x.money, cause); }
    for (c, share) in harmed { shift(w, me, c, -(20.0 * share).min(8.0), 0.4); }
    if broke && let Some(t) = on {
        w.diplomacy.treaties.retain(|x| !(x.kind == TreatyKind::Transit && x.members.len() == 2 && x.members.contains(&me) && x.members.contains(&t)));
        *w.diplomacy.trust_mut(t, me) *= 0.75;
        w.emit(Event::new("treaty_broken", 46.0).country(me).country(t).cause(cause).args(args! {"a" => cref(me), "b" => cref(t), "kind" => "#treaty.transit"}));
    }
    cause
}

pub fn toggle(w: &mut World, me: CountryId, i: u32, t: CountryId, shut: bool) -> CauseId {
    let e = &w.network.edges[i as usize];
    let place = args! {"by" => cref(me), "on" => cref(t), "a" => EntityRef::Region(RegionId(e.a)), "b" => EntityRef::Region(RegionId(e.b)), "mode" => format!("#border.mode.{}", mode_id(e.mode))};
    let cause = w.cause(Some(me), if shut { "cause.crossing_shut" } else { "cause.crossing_open" }, place.clone(), false);
    let since = w.date;
    if shut { w.borders.shut.entry(i).or_default().push(Shut { who: Some(me), since, cause: Some(cause), kind: ShutKind::Crossing }); }
    else if let Some(v) = w.borders.shut.get_mut(&i) { v.retain(|s| !(s.kind == ShutKind::Other || s.kind == ShutKind::Crossing && s.who == Some(me))); }
    if !shut { w.network.edges[i as usize].closed = false; }
    w.derive_borders();
    shift(w, me, t, if shut { -4.0 } else { 2.0 }, 0.4);
    w.emit(Event::new(if shut { "crossing_shut" } else { "crossing_open" }, 36.0).country(me).country(t).cause(cause).args(place));
    cause
}
pub fn mode_id(m: Mode) -> &'static str { match m { Mode::Road => "road", Mode::Rail => "rail", Mode::Sea => "sea", Mode::PipelineOil => "oil", Mode::PipelineGas => "gas", Mode::Power => "power" } }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    match cmd.action.trim_start_matches("nations.") {
        "crossing" => {
            let (i, t, shut) = crossing(w, cmd)?;
            let cause = toggle(w, me, i, t, shut);
            Ok(Outcome { args: args! {"country" => cref(t)}, ..Outcome::ok(if shut { "result.crossing_shut" } else { "result.crossing_open" }, cause) })
        }
        "blockade" => {
            let id = cmd.num("blockade")? as u32;
            preview(w, ctx, cmd)?;
            protest::answer(w, ctx, id, cmd.str("answer")?)
        }
        _ => {
            let o = read(w, ctx, cmd)?;
            check(w, &o)?;
            let (what, on, open) = (o.what(), o.on, o.level == Bar::Open);
            let cause = impose(w, ctx, o, "lifted");
            Ok(Outcome { args: args! {"what" => what, "country" => on.map_or(json!("#border.everyone"), |t| json!(cref(t)))}, ..Outcome::ok(if open { "result.border_lifted" } else { "result.border_order" }, cause) })
        }
    }
}

fn count(w: &mut World) {
    if w.borders.haul.len() != w.countries.len() { w.borders.haul = vec![Haul::default(); w.countries.len()]; }
    effects::tally(w);
}
pub fn opening(w: &mut World) { count(w); w.derive_borders(); }
pub fn month(w: &mut World, ctx: &Ctx) {
    count(w);
    if !w.borders.quiet {
        expire(w, ctx);
        ai::month(w, ctx);
        protest::month(w, ctx);
        rules(w);
    }
    w.derive_borders();
    effects::month(w);
}

fn expire(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    let gone: Vec<BorderOrder> = w.borders.orders.iter().filter(|o| o.until.is_some_and(|d| d <= now) || !w.country(o.by).alive() || o.on.is_some_and(|t| !w.country(t).alive() || o.matter.local() && !adjacent(w, o.by, t))).cloned().collect();
    for o in gone {
        if w.country(o.by).alive() { impose(w, ctx, BorderOrder { level: Bar::Open, until: None, region: None, ..o }, "expired"); } else { w.borders.orders.retain(|x| x.slot() != o.slot()); }
    }
}

const PATIENCE: i32 = 6;
fn rules(w: &mut World) {
    let now = w.date;
    let list: Vec<BorderOrder> = w.borders.live().filter(|o| matches!(o.matter, Lane::People | Lane::Goods) && o.on.is_some_and(|t| w.country(o.by).in_bloc("EU") && w.country(t).in_bloc("EU"))).cloned().collect();
    for o in list {
        let t = o.on.unwrap_or(o.by);
        let age = now.months_since(o.since);
        let named = args! {"by" => cref(o.by), "on" => cref(t), "what" => o.what()};
        match o.warned {
            None if age >= PATIENCE => {
                let cause = w.cause(None, "cause.border_breach", named.clone(), false);
                if let Some(x) = w.borders.orders.iter_mut().find(|x| x.slot() == o.slot()) { x.warned = Some(now); }
                w.emit(Event::new("border_breach", 52.0).country(o.by).country(t).cause(cause).args(named));
                w.impact(cref(o.by), -0.12, 0.0, cause);
                shift(w, o.by, t, -4.0, 0.4);
            }
            Some(d) if now.months_since(d) >= PATIENCE && now.months_since(d) % PATIENCE == 0 => {
                let cause = w.cause(None, "cause.border_fine", named.clone(), false);
                let c = w.country_mut(o.by);
                let due = 0.0004 * c.econ.m.gdp * o.weight().max(0.3) / 0.3;
                let (gov, dealer) = (c.econ.gov, c.econ.fx_dealer);
                let paid = c.econ.ledger.pay(gov, dealer, due, Flow::Fee);
                c.econ.x.enter("border_fine", -paid, Flow::Fee);
                crate::orgs::standing_loss(w, o.by, 0.012);
                let club: Vec<CountryId> = w.countries.iter().filter(|c| c.id != o.by && c.alive() && c.in_bloc("EU")).map(|c| c.id).collect();
                for m in club { shift(w, o.by, m, -1.5, 0.5); }
                w.impact(cref(o.by), -0.2, -paid, cause);
                w.emit(Event::new("border_fine", 54.0).country(o.by).country(t).cause(cause).args(args! {"by" => cref(o.by), "on" => cref(t), "what" => o.what(), "amount" => paid.round()}));
            }
            _ => {}
        }
    }
}

pub fn barriers(w: &World, by: CountryId, on: CountryId) -> f64 {
    w.borders.live().filter(|o| o.by == by && o.on == Some(on)).map(|o| o.weight() * match o.matter { Lane::Goods => 0.6, Lane::Transit => 0.4, Lane::Ports => 0.3, Lane::Pipes => 0.4, _ => 0.0 }).sum()
}
pub fn yield_case(w: &mut World, ctx: &Ctx, by: CountryId, on: CountryId) {
    let list: Vec<BorderOrder> = w.borders.live().filter(|o| o.by == by && o.on == Some(on) && matches!(o.matter, Lane::Goods | Lane::Transit | Lane::Ports | Lane::Pipes)).cloned().collect();
    for o in list { impose(w, ctx, BorderOrder { level: Bar::Open, region: None, until: None, why: "ruling".into(), ..o }, "ruling"); }
}
