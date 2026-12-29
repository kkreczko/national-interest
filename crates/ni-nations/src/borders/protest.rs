use super::*;

const REST: i32 = 24;

fn mean(c: &Country, k: usize, f: impl Fn(&Group) -> f64) -> f64 { let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().filter_map(|r| r.groups.get(k)) { s += f(g) * g.size; n += g.size; } s / f64::max(n, 1e-9) }

pub fn grievances(w: &World, d: &GameData, me: CountryId, t: CountryId, farm: f64) -> Vec<(GroupKind, &'static str, f64, f64)> {
    let c = w.country(me);
    let mut out = vec![];
    let farms = farm;
    let rural = c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() > 100.0 && c.population() > 2500.0 && farms * c.econ.m.fx > 0.006 * c.econ.m.gdp;
    if rural && w.borders.level(me, t, Lane::Goods) == Bar::Open {
        let share = effects::food(w, d, me, t) / farms.max(1e-6);
        let usual = w.borders.meals.get(&me).and_then(|v| v.iter().find(|x| x.0 == t)).map_or(share, |x| x.1);
        let angry = (0.52 - mean(c, GroupKind::Farmers.i(), |g| g.approval)).max(0.0) + 0.6 * mean(c, GroupKind::Farmers.i(), |g| g.radicalism);
        let surge = (share / usual.max(1e-6) - 1.12).clamp(0.0, 1.0);
        let v = (share * 5.0).min(1.0) * (1.6 * surge + 0.45 * angry * (share * 4.0).min(1.0));
        if share > 0.02 { out.push((GroupKind::Farmers, "imports", v, share)); }
    }
    let hit: f64 = w.borders.live().filter(|o| o.by == t && o.on.is_none_or(|x| x == me)).map(|o| o.weight() * match o.matter { Lane::Transit => 1.0, Lane::Goods => 0.9, _ => 0.0 }).sum();
    if hit > 0.0 { let v = hit.min(1.5) * (4.0 * trade_share(w, me, t)).min(1.0) * (0.5 + (0.6 - mean(c, GroupKind::Entrepreneurs.i(), |g| g.approval)).max(0.0)); out.push((GroupKind::Entrepreneurs, "permits", v, 0.0)); }
    out
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    let assembly = ctx.data.policy("assembly_rights");
    let near = neighbors(w);
    let wr = &*w;
    let felt: Vec<(CountryId, CountryId, GroupKind, &'static str, f64, f64)> = {
        use rayon::prelude::*;
        let v: Vec<Vec<_>> = wr.countries.par_iter().filter(|c| c.alive()).map(|c| { let farm = effects::farm_income(wr, ctx.data, c.id); near[c.id.i()].iter().filter(|t| !at_war(wr, c.id, **t)).flat_map(|t| grievances(wr, ctx.data, c.id, *t, farm).into_iter().map(move |(g, k, v, share)| (c.id, *t, g, k, v, share))).collect() }).collect();
        v.into_iter().flatten().collect()
    };
    for (me, t, g, _, _, share) in &felt {
        if *g != GroupKind::Farmers { continue; }
        let v = w.borders.meals.entry(*me).or_default();
        match v.iter_mut().find(|x| x.0 == *t) { Some(x) => x.1 += (share - x.1) / 24.0, None => v.push((*t, *share)) }
    }
    let mut anger = std::mem::take(&mut w.borders.anger);
    let mut due = vec![];
    for (me, t, g, key, v, _) in felt {
        let rights = w.country(me).policy(assembly);
        let k = g.i() as u8;
        let i = anger.iter().position(|x| (x.0, x.1, x.2) == (me, t, k));
        if i.is_none() && v <= 0.18 { continue; }
        let i = i.unwrap_or_else(|| { anger.push((me, t, k, 0.0)); anger.len() - 1 });
        let x = &mut anger[i].3;
        *x = (*x + 0.4 * v * (0.3 + 0.9 * rights) - 0.08).clamp(0.0, 1.5);
        if *x >= 1.0 && rights > 0.2 && !w.borders.blockades.iter().any(|b| b.country == me && (b.ended.is_none() || b.on == t && b.ended.as_ref().is_some_and(|e| now.months_since(e.0) < REST))) { *x = 0.0; due.push((me, t, g, key, v)); }
    }
    anger.retain(|x| x.3 > 0.0);
    w.borders.anger = anger;
    let mut last = None;
    for (me, t, g, key, v) in due { if last != Some(me) && start(w, me, t, g, key, v).is_some() { last = Some(me); } }
    run(w, ctx);
    w.borders.blockades.retain(|b| b.ended.as_ref().is_none_or(|e| now.months_since(e.0) < 60));
}

pub fn start(w: &mut World, me: CountryId, t: CountryId, g: GroupKind, key: &str, weight: f64) -> Option<u32> {
    let mut roads: Vec<(f64, u32, u16, u16)> = w.crossings(me, t).filter(|(_, e)| e.mode == Mode::Road && !e.closed && e.capacity > 0.0).map(|(i, e)| (e.capacity, i, e.a, e.b)).collect();
    if roads.is_empty() { return None; }
    roads.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let n = roads.len().div_ceil(2).min(4);
    let place = if w.owner(RegionId(roads[0].2)) == me { roads[0].2 } else { roads[0].3 };
    let edges: Vec<u32> = roads[..n].iter().map(|x| x.1).collect();
    let named = args! {"country" => cref(me), "on" => cref(t), "group" => format!("#group.{}", g.id()), "why" => format!("#border.grievance.{key}"), "region" => EntityRef::Region(RegionId(place)), "count" => n};
    let cause = w.cause(None, "cause.blockade", named.clone(), false);
    w.borders.next += 1;
    let (id, since) = (w.borders.next, w.date);
    for e in &edges { w.borders.shut.entry(*e).or_default().push(Shut { who: Some(me), since, cause: Some(cause), kind: ShutKind::Protest }); }
    w.borders.blockades.push(Blockade { id, country: me, on: t, group: g.i() as u8, edges, grievance: key.into(), weight: weight.clamp(0.1, 1.5), since, stamina: 1.0 + (weight * 2.0).min(2.0), cause, ended: None, promise: None });
    w.derive_borders();
    w.emit(Event::new("blockade_started", 50.0).country(me).country(t).region(RegionId(place)).cause(cause).args(named));
    w.impact(EntityRef::Group(me, g.i() as u8), -0.12, 0.0, cause);
    shift(w, me, t, -1.5, 0.2);
    Some(id)
}

fn run(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    let live: Vec<Blockade> = w.borders.blockades.iter().filter(|b| b.ended.is_none() && b.since < now).cloned().collect();
    for b in live {
        let c = w.country(b.country);
        if !answers_himself(w, b.country) && b.promise.is_none() {
            let hard = c.policy(ctx.data.policy("police_powers"));
            let how = if !c.politics.regime.democratic() || hard > 0.75 { "police" } else if c.econ.x.funding > 0.85 && c.politics.capital > 6.0 { "talk" } else { "wait" };
            let _ = answer(w, ctx, b.id, how);
            continue;
        }
        w.impact(cref(b.on), -0.05, 0.0, b.cause);
        w.impact(EntityRef::Group(b.country, GroupKind::Entrepreneurs.i() as u8), if b.group == GroupKind::Entrepreneurs.i() as u8 { 0.0 } else { -0.05 }, 0.0, b.cause);
        shift(w, b.country, b.on, -1.0, 0.2);
        let Some(x) = w.borders.blockades.iter_mut().find(|x| x.id == b.id) else { continue };
        x.stamina -= 0.45 + 0.25 * (1.0 - b.weight).max(0.0);
        if x.stamina <= 0.0 { close(w, b.id, "tired"); w.impact(EntityRef::Group(b.country, b.group), -0.15, 0.0, b.cause); }
    }
}

fn close(w: &mut World, id: u32, how: &str) {
    let now = w.date;
    let Some(b) = w.borders.blockades.iter_mut().find(|b| b.id == id) else { return };
    b.ended = Some((now, how.into()));
    let b = b.clone();
    w.derive_borders();
    w.emit(Event::new("blockade_ended", 42.0).country(b.country).country(b.on).cause(b.cause).args(args! {"country" => cref(b.country), "on" => cref(b.on), "group" => format!("#group.{}", GroupKind::ALL[b.group as usize].id()), "how" => format!("#border.ended.{how}")}));
}

fn grip(w: &World, d: &GameData, b: &Blockade) -> f64 {
    let c = w.country(b.country);
    0.34 + 0.5 * c.policy(d.policy("police_powers")) - 0.9 * mean(c, b.group as usize, |g| g.radicalism) - 0.3 * b.weight - 0.2 * (0.5 - c.politics.stability).max(0.0)
}
fn bill(w: &World, b: &Blockade) -> f64 { w.country(b.country).econ.m.gdp * 0.0003 * (0.5 + b.weight) }

pub fn preview(w: &World, b: &Blockade, how: &str, p: &mut Preview) -> Result<(), String> {
    let crowd = EntityRef::Group(b.country, b.group);
    p.effects.insert("stamina".into(), b.stamina);
    match how {
        "talk" => {
            p.cost = Cost { capital: 4.0, money: bill(w, b), covert: 0.0 };
            p.winners.push((crowd, 0.35, "why.border.conceded".into()));
            if b.grievance == "imports" { p.losers.push((cref(b.on), -0.2, "why.border.trade".into())); p.warnings.push("warn.blockade_checks".into()); }
        }
        "police" => {
            p.cost.capital = 6.0;
            p.losers.push((crowd, -0.4, "why.border.cleared".into()));
            p.losers.push((EntityRef::Group(b.country, GroupKind::Students.i() as u8), -0.06, "why.border.cleared".into()));
            p.warnings.push("warn.blockade_force".into());
        }
        "wait" => p.warnings.push("warn.blockade_wait".into()),
        _ => return Err("unknown answer".into()),
    }
    Ok(())
}

pub fn answer(w: &mut World, ctx: &Ctx, id: u32, how: &str) -> Result<Outcome, String> {
    let b = w.borders.blocked(id).ok_or("this blockade is over")?.clone();
    let me = b.country;
    let named = args! {"country" => cref(b.on)};
    let cause = w.cause(Some(me), "cause.blockade_answer", args! {"country" => cref(me), "group" => format!("#group.{}", GroupKind::ALL[b.group as usize].id()), "how" => format!("#border.answer.{how}")}, false);
    let crowd = EntityRef::Group(me, b.group);
    let done = |key: &str, data: Value| Ok(Outcome { args: named.clone(), data, ..Outcome::ok(key, cause) });
    match how {
        "talk" => {
            let sum = bill(w, &b);
            let c = w.country_mut(me);
            let folk: f64 = c.regions.iter().map(|r| r.groups[b.group as usize].size).sum::<f64>().max(1e-9);
            let gov = c.econ.gov;
            let mut paid = 0.0;
            for r in &c.regions { let g = &r.groups[b.group as usize]; paid += c.econ.ledger.pay(gov, g.acc, sum * g.size / folk, Flow::Program); }
            w.impact(crowd, 0.35, paid, cause);
            if let Some(x) = w.borders.blockades.iter_mut().find(|x| x.id == id) { x.promise = Some(if b.grievance == "imports" { "checks" } else { "money" }.into()); }
            close(w, id, "agreed");
            if b.grievance == "imports" && w.borders.get(me, Some(b.on), Lane::Goods).is_none() {
                let mut o = BorderOrder::new(me, Some(b.on), Lane::Goods, Bar::Checks, w.date, "promise");
                o.until = Some(w.date.plus(8));
                if check(w, &o).is_ok() { impose(w, ctx, o, "changed"); }
            }
            done("result.blockade_agreed", json!({"ended": true}))
        }
        "police" => {
            let g = grip(w, ctx.data, &b);
            w.impact(crowd, -0.4, 0.0, cause);
            w.impact(EntityRef::Group(me, GroupKind::Students.i() as u8), -0.06, 0.0, cause);
            if g >= 0.0 {
                for r in &mut w.country_mut(me).regions { let x = &mut r.groups[b.group as usize]; x.radicalism = (x.radicalism + 0.02).min(1.0); }
                close(w, id, "cleared");
                return done("result.blockade_cleared", json!({"ended": true}));
            }
            let more: Vec<u32> = w.crossings(me, b.on).filter(|(i, e)| land_road(e) && !b.edges.contains(i)).map(|x| x.0).take(b.edges.len().max(1)).collect();
            let since = w.date;
            for e in &more { w.borders.shut.entry(*e).or_default().push(Shut { who: Some(me), since, cause: Some(cause), kind: ShutKind::Protest }); }
            let places: Vec<u16> = b.edges.iter().flat_map(|e| { let e = &w.network.edges[*e as usize]; [e.a, e.b] }).collect();
            if let Some(x) = w.borders.blockades.iter_mut().find(|x| x.id == id) { x.edges.extend(more); x.stamina = (x.stamina + 1.5).min(5.0); x.weight = (x.weight + 0.2).min(1.5); x.promise = Some("force".into()); }
            let before = w.country(me).unrest();
            for r in &mut w.country_mut(me).regions { let x = &mut r.groups[b.group as usize]; x.radicalism = (x.radicalism + 0.05).min(1.0); if places.contains(&r.id.0) { r.unrest = (r.unrest + 0.08).min(1.0); } }
            w.country_mut(me).blame_unrest("why.unrest.blockade", before, Some(cause));
            crate::orgs::standing_loss(w, me, 0.01);
            w.derive_borders();
            w.emit(Event::new("blockade_grew", 54.0).country(me).country(b.on).cause(cause).args(args! {"country" => cref(me), "on" => cref(b.on), "group" => format!("#group.{}", GroupKind::ALL[b.group as usize].id())}));
            done("result.blockade_grew", json!({"ended": false}))
        }
        "wait" => {
            if let Some(x) = w.borders.blockades.iter_mut().find(|x| x.id == id) { x.promise = Some("wait".into()); }
            done("result.blockade_wait", json!({"ended": false}))
        }
        _ => Err("unknown answer".into()),
    }
}
fn land_road(e: &Edge) -> bool { e.mode == Mode::Road && !e.closed && e.capacity > 0.0 }
