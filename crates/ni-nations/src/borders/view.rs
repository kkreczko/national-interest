use super::*;

fn word(ctx: &Ctx, lang: &str, key: &str) -> String { ctx.data.text(lang, key).to_string() }
fn tidy(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
fn cause(w: &World, ctx: &Ctx, c: Option<CauseId>) -> Option<String> { c.and_then(|c| w.causes.get(c.i())).map(|c| w.render(ctx.data, &w.settings.lang, &c.key, &c.args)) }

fn order(w: &World, ctx: &Ctx, o: &BorderOrder) -> Value {
    let lang = &w.settings.lang;
    json!({"by": o.by, "on": o.on, "matter": o.matter, "level": o.level, "text": word(ctx, lang, o.what().trim_start_matches('#')), "why": word(ctx, lang, &format!("border.why.{}", o.why)), "rate": tidy(o.rate), "quota": tidy(o.quota),
        "region": o.region, "since": o.since, "until": o.until, "cause": cause(w, ctx, o.cause), "inherited": o.inherited, "warned": o.warned, "weight": tidy(o.weight())})
}
fn blockade(w: &World, ctx: &Ctx, b: &Blockade) -> Value {
    let lang = &w.settings.lang;
    let g = GroupKind::ALL[b.group as usize].id();
    json!({"id": b.id, "country": b.country, "on": b.on, "group": word(ctx, lang, &format!("group.{g}")), "why": word(ctx, lang, &format!("border.grievance.{}", b.grievance)), "since": b.since, "stamina": tidy(b.stamina), "crossings": b.edges, "regions": b.edges.iter().map(|e| { let e = &w.network.edges[*e as usize]; [e.a, e.b] }).collect::<Vec<_>>(),
        "ended": b.ended.as_ref().map(|e| json!({"date": e.0, "how": word(ctx, lang, &format!("border.ended.{}", e.1))}))})
}

fn neighbour(w: &World, ctx: &Ctx, me: CountryId, t: CountryId, fx: f64, sum: &std::collections::BTreeMap<u32, (f64, f64)>) -> Value {
    let lang = &w.settings.lang;
    let regime = |a: CountryId, b: CountryId| -> Value {
        let mut m = serde_json::Map::new();
        for k in [Lane::People, Lane::Goods, Lane::Transit, Lane::Pipes, Lane::Ports, Lane::Air] {
            let o = w.borders.orders.iter().filter(|o| o.by == a && o.matter == k && o.on.is_none_or(|x| x == b)).max_by(|x, y| x.weight().total_cmp(&y.weight()));
            let level = o.map_or(Bar::Open, |o| o.level);
            m.insert(k.id().into(), json!({"level": level, "text": word(ctx, lang, &format!("border.level.{}", level.id())), "inherited": o.is_some_and(|o| o.inherited)}));
        }
        Value::Object(m)
    };
    let list: Vec<Value> = w.crossings(me, t).map(|(i, e)| {
        let why: Vec<Value> = w.late().borders.shut.get(&i).into_iter().flatten().map(|s| json!({"who": s.who, "kind": s.kind, "text": word(ctx, lang, &format!("border.shut.{}", s.kind.id())), "since": s.since, "cause": cause(w, ctx, s.cause)})).collect();
        let (all, passing) = sum.get(&i).copied().unwrap_or_default();
        json!({"id": i, "a": e.a, "b": e.b, "mode": mode_id(e.mode), "mode_text": word(ctx, lang, &format!("border.mode.{}", mode_id(e.mode))), "capacity": tidy(e.capacity), "load": tidy(e.load), "closed": e.closed, "slowed": tidy(e.hold), "value": tidy(all * fx), "transit": tidy(passing * fx), "reasons": why,
            "ours": why_ours(w, me, i)})
    }).collect();
    json!({"country": t, "score": (w.diplomacy.score(me, t) * 10.0).round() / 10.0, "trade": tidy(trade_share(w, me, t)), "union": union(w, me, t), "ours": regime(me, t), "theirs": regime(t, me), "crossings": list,
        "piped": piped(w, me, t)})
}
fn why_ours(w: &World, me: CountryId, i: u32) -> bool { w.borders.shut.get(&i).is_some_and(|v| v.iter().any(|s| s.kind == ShutKind::Other || s.kind == ShutKind::Crossing && s.who == Some(me))) }

pub fn mine(w: &World, ctx: &Ctx, me: CountryId) -> Value {
    let b = &w.borders;
    let fx = w.country(me).econ.m.fx;
    let mut near: Vec<CountryId> = w.network.edges.iter().filter_map(|e| w.crossing(e)).filter_map(|(x, y)| if x == me { Some(y) } else if y == me { Some(x) } else { None }).collect();
    near.sort();
    near.dedup();
    let edges: std::collections::BTreeSet<u32> = w.network.edges.iter().enumerate().filter(|(_, e)| w.crossing(e).is_some_and(|(x, y)| x == me || y == me)).map(|x| x.0 as u32).collect();
    let mut sum: std::collections::BTreeMap<u32, (f64, f64)> = Default::default();
    for r in w.trade.routes.iter().filter(|r| r.load > 0.0) { for e in r.edges.iter().filter(|e| edges.contains(e)) { let x = sum.entry(*e).or_default(); x.0 += r.value * WEEKS_PER_YEAR; if r.from != me && r.to != me { x.1 += r.value * WEEKS_PER_YEAR; } } }
    let mut list: Vec<(f64, Value)> = near.iter().map(|t| (trade_share(w, me, *t), neighbour(w, ctx, me, *t, fx, &sum))).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut pairs: std::collections::BTreeMap<(CountryId, CountryId), (f64, f64)> = Default::default();
    for x in effects::hosted(w, me, None) { let k = pairs.entry((x.0, x.1)).or_default(); k.0 += x.2; k.1 += x.3; }
    let mut pairs: Vec<_> = pairs.into_iter().collect();
    pairs.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(&b.0)));
    let mut across: std::collections::BTreeMap<CountryId, f64> = Default::default();
    let ours: f64 = w.trade.routes.iter().filter(|r| r.load > 0.0 && (r.from == me || r.to == me)).map(|r| { let v = r.value * WEEKS_PER_YEAR; for h in w.hosts(r) { *across.entry(h).or_default() += v; } v }).sum();
    let mut across: Vec<_> = across.into_iter().collect();
    across.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let h = w.late().borders.haul.get(me.i()).copied().unwrap_or_default();
    json!({"country": me, "neighbours": list.into_iter().map(|x| x.1).collect::<Vec<_>>(),
        "transit": {"value": tidy(h.value * WEEKS_PER_YEAR * fx), "usual": tidy(h.norm * WEEKS_PER_YEAR * fx), "kt": tidy(h.kt), "fees": tidy(h.fees * fx), "fees_year": tidy(h.fees_y * fx),
            "flows": pairs.iter().take(12).map(|((a, b), (v, kt))| json!({"from": a, "to": b, "value": tidy(*v * fx), "kt": tidy(*kt)})).collect::<Vec<_>>()},
        "relies_on": across.iter().take(8).map(|(c, v)| json!({"country": c, "share": tidy(v / ours.max(1e-9)), "value": tidy(*v * fx)})).collect::<Vec<_>>(),
        "orders": b.orders.iter().filter(|o| o.by == me).map(|o| order(w, ctx, o)).collect::<Vec<_>>(), "against": b.orders.iter().filter(|o| o.by != me && (o.on == Some(me) || o.on.is_none() && near.contains(&o.by))).map(|o| order(w, ctx, o)).collect::<Vec<_>>(),
        "blockades": b.blockades.iter().filter(|x| x.country == me || x.on == me).map(|x| blockade(w, ctx, x)).collect::<Vec<_>>(),
        "exclaves": effects::exclaves(w, me),
        "past": b.past.iter().rev().filter(|p| p.order.by == me || p.order.on == Some(me)).take(12).map(|p| json!({"order": order(w, ctx, &p.order), "ended": p.ended, "how": word(ctx, &w.settings.lang, &format!("border.how.{}", p.how))})).collect::<Vec<_>>()})
}

pub fn strain(w: &World, me: CountryId, r: RegionId) -> f64 {
    let (mut all, mut hit) = (0.0, 0.0);
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| (e.a == r.0 || e.b == r.0) && e.mode != Mode::Sea) {
        let Some((a, b)) = w.crossing(e) else { continue };
        let other = if a == me { b } else { a };
        let k = e.capacity.sqrt().max(0.5);
        let rule = w.borders.orders.iter().filter(|o| (o.by == me && o.on.is_none_or(|x| x == other) || o.by == other && o.on.is_none_or(|x| x == me)) && o.matter != Lane::Air && o.matter != Lane::Ports).map(|o| o.weight().min(1.0)).fold(0.0, f64::max);
        all += k;
        hit += k * if e.closed || w.borders.shut.contains_key(&(i as u32)) { 1.0 } else { rule.min(0.85) };
    }
    if all > 0.0 { hit / all } else { 0.0 }
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match method {
        "borders" => {
            let me = match &p["country"] { Value::Null => v.country, Value::Number(n) => n.as_u64().map(|x| CountryId(x as u16)), Value::String(s) => ctx.data.find_country(s), _ => None };
            let Some(me) = me.filter(|c| c.i() < w.countries.len()) else { return Some(Err("choose a country".into())) };
            Ok(mine(w, ctx, me))
        }
        "border_orders" => Ok(json!({"orders": w.borders.orders.iter().map(|o| order(w, ctx, o)).collect::<Vec<_>>(), "blockades": w.borders.blockades.iter().filter(|b| b.ended.is_none()).map(|b| blockade(w, ctx, b)).collect::<Vec<_>>(),
            "shut": w.borders.shut.iter().filter(|(_, v)| v.iter().any(|s| s.kind != ShutKind::Derelict)).map(|(i, v)| { let e = &w.network.edges[*i as usize]; json!({"id": i, "a": e.a, "b": e.b, "mode": mode_id(e.mode), "why": v.iter().map(|s| word(ctx, &w.settings.lang, &format!("border.shut.{}", s.kind.id()))).collect::<Vec<_>>()}) }).collect::<Vec<_>>()})),
        _ => return None,
    })
}
