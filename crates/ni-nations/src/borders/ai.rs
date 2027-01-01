use super::*;

pub struct Want { pub on: CountryId, pub matter: Lane, pub level: Bar, pub why: &'static str, pub weight: f64, pub region: Option<RegionId>, pub rate: f64 }


fn view(c: &Country) -> f64 { let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.views[3] * g.size; n += g.size; } s / f64::max(n, 1e-9) }
fn sick(w: &World, c: CountryId) -> f64 {
    let co = w.country(c);
    let n = co.population().max(1e-9);
    w.plagues.list.iter().filter(|g| g.over.is_none() && g.known.is_some()).map(|g| {
        let deadly = (g.lethal.iter().sum::<f64>() / g.lethal.len().max(1) as f64 * 40.0).clamp(0.15, 1.6);
        deadly * co.regions.iter().map(|r| g.spots.get(r.id.i()).map_or(0.0, |s| s.i + s.e) * r.pop.total()).sum::<f64>() / n
    }).sum()
}
fn quarrel(w: &World, me: CountryId, t: CountryId) -> f64 {
    let r = w.diplomacy.rel(me, t);
    let live = w.diplomacy.threats.iter().any(|x| !x.resolved && (x.from == me && x.to == t || x.from == t && x.to == me));
    let raid = w.wars.iter().any(|x| x.until.is_none() && x.attackers.contains(&t) && w.date.months_since(x.since) < 9);
    0.7 * ((r.base - r.score - 6.0) / 20.0).clamp(0.0, 1.0) + 0.35 * f64::from(live) + 0.3 * f64::from(raid)
}
fn aggressor(w: &World, c: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && x.attackers.contains(&c)) }
fn sanctions(w: &World, me: CountryId, t: CountryId) -> f64 {
    let k = &w.country(t).iso3;
    w.country(me).measures.iter().map(|m| match &m.op { LawOp::Embargo { country, good, on: true } if country == k => if good.is_none() { 1.0 } else { 0.12 }, _ => 0.0 }).sum::<f64>().min(1.5)
}

pub struct Mood { fresh: bool, spread: f64, total: Vec<f64>, ill: Vec<f64>, near: Vec<std::collections::BTreeSet<CountryId>>, cut: Vec<Vec<Vec<RegionId>>> }
impl Mood {
    pub fn new(w: &World) -> Self {
        let raging = w.plagues.list.iter().any(|g| g.over.is_none() && g.known.is_some());
        let near = neighbors(w);
        let cut = w.countries.iter().map(|c| if c.regions.len() > 1 && c.alive() && aggressor(w, c.id) { effects::exclaves(w, c.id) } else { vec![] }).collect();
        let ill: Vec<f64> = w.countries.iter().map(|c| if raging && c.alive() { sick(w, c.id) } else { 0.0 }).collect();
        let (hit, all) = w.countries.iter().zip(&ill).fold((0.0, 1e-9), |a, (c, x)| { let n = c.population(); (a.0 + if *x > 0.0004 { n } else { 0.0 }, a.1 + n) });
        let mut total = vec![0.0; w.countries.len()];
        for (i, row) in w.trade.flow.iter().enumerate() { for (j, x) in row.iter().enumerate() { if i < total.len() && j < total.len() { total[i] += *x as f64; total[j] += *x as f64; } } }
        Mood { fresh: false, spread: hit / all, total, ill, near, cut }
    }
    fn share(&self, w: &World, c: CountryId, with: CountryId) -> f64 {
        let f = &w.trade.flow;
        let one = |a: usize, b: usize| f.get(a).and_then(|r| r.get(b)).copied().unwrap_or(0.0) as f64;
        let all = self.total[c.i()];
        if all > 0.0 { (one(c.i(), with.i()) + one(with.i(), c.i())) / all } else { 0.0 }
    }
}

pub fn wants(w: &World, d: &GameData, m: &Mood, me: CountryId) -> Vec<Want> {
    let mut out: Vec<Want> = vec![];
    let mut enclave: Vec<Want> = vec![];
    let k = super::rules::rules(d);
    let c = w.country(me);
    let hawk = aggression(w, me);
    let nation = view(c);
    let mut add = |on: CountryId, matter: Lane, level: Bar, why: &'static str, weight: f64| {
        if weight < k.stay * 0.5 { return; }
        match out.iter_mut().find(|x| x.on == on && x.matter == matter && x.region.is_none()) {
            Some(x) => if (level, weight) > (x.level, x.weight) && weight >= k.start.min(x.weight) { *x = Want { on, matter, level, why, weight, region: None, rate: 0.0 }; },
            None => out.push(Want { on, matter, level, why, weight, region: None, rate: 0.0 }),
        }
    };
    for t in &m.near[me.i()] {
        let t = *t;
        let (score, threat) = (w.diplomacy.score(me, t), w.diplomacy.threat(me, t));
        let club = union(w, me, t);
        if at_war(w, me, t) { for (k, v) in [(Lane::People, 1.0), (Lane::Goods, 1.0), (Lane::Transit, 1.0), (Lane::Pipes, 0.75)] { add(t, k, Bar::Closed, "war", v); } continue; }
        let tense = ((-score - 55.0) / 45.0).max(0.0) + 0.6 * (threat - 0.3).max(0.0);
        let mine = |k: Lane| w.borders.get(me, Some(t), k).filter(|o| o.inherited).map(|o| o.level);
        let old = if m.fresh { Some(if tense > 0.95 { Bar::Closed } else { Bar::Checks }) } else { mine(Lane::People) };
        if score < -45.0 {
            let v = 0.2 * tense.min(1.2) + quarrel(w, me, t);
            if let Some(level) = old.filter(|_| score < -55.0) { add(t, Lane::People, if v > 0.95 { Bar::Closed } else { level }, "tension", v.max(tense + 0.3)); } else { add(t, Lane::People, if v > 0.95 { Bar::Closed } else { Bar::Checks }, "tension", v); }
        }
        let gap = m.ill[t.i()] - 1.6 * m.ill[me.i()];
        let local = (1.0 - 5.0 * m.spread).clamp(0.0, 1.0);
        if gap > 0.0008 && local > 0.0 { let v = local * (gap / 0.006).min(1.3); add(t, Lane::People, if v > 0.85 && !club { Bar::Closed } else { Bar::Checks }, "plague", v + 0.15 * local); }
        let r = &c.society.refuge;
        let guests = (r.hosted.iter().find(|x| x.0 == t).map_or(0.0, |x| x.1) - r.early(t)).max(0.0) / c.population().max(1e-9);
        let flood = 3.0 * (guests - 0.004).max(0.0).min(0.1) + 0.9 * (r.strain - 0.3).max(0.0) * (guests / 0.01).min(1.0);
        if flood > 0.02 && w.country(t).society.refuge.worst() > 0.15 { let v = flood * (0.8 + nation) + 0.25 * (c.policy(d.policy("border_control")) - 0.4); add(t, Lane::People, if v > 0.9 { Bar::Closed } else { Bar::Checks }, "refugees", v); }
        let barrier = crate::orgs::member::barriers(w, t, me);
        if barrier > 0.2 && !club && score < 10.0 { add(t, Lane::Goods, Bar::Checks, "trade", 0.55 * barrier.min(1.0) + 0.1 - 1.2 * m.share(w, me, t) + 0.2 * hawk); }
        let (need, p) = (effects::lever(w, d, t, me), &k.pressure);
        if need > p.need && score < p.score && !club {
            let spur = p.embargo * sanctions(w, t, me).min(1.0) + p.border * f64::from(w.borders.live().any(|o| o.by == t && o.on == Some(me) && o.why != "answer")) + p.threat * f64::from(w.diplomacy.threats.iter().any(|x| !x.resolved && x.from == me && x.to == t));
            let loss = p.trade * m.share(w, me, t);
            add(t, Lane::Pipes, if need > p.shut[0] && spur > p.shut[1] { Bar::Closed } else { Bar::Reduced }, "pressure", p.dependence[0] * need.min(p.dependence[1]) + spur + p.aggression * hawk - p.reluctance - loss);
        }
        for o in w.borders.orders.iter().filter(|o| o.by == t && o.on == Some(me) && !matches!(o.why.as_str(), "answer" | "plague" | "refugees" | "promise" | "ruling") && (!o.inherited || m.fresh || mine(o.matter).is_some())) {
            let ours = m.share(w, me, t);
            let pride = 0.45 + 0.35 * nation.max(0.0) + 0.3 * hawk - 0.006 * score.max(-60.0) - 2.2 * ours - if club { 0.5 } else { 0.0 };
            let level = match (o.matter, if o.inherited && !m.fresh { mine(o.matter).unwrap_or(o.level).min(o.level) } else { o.level }) { (Lane::Transit, Bar::Fee | Bar::Quota) => Bar::Fee, (_, x) => x };
            if o.matter == Lane::Pipes { if ours < 0.2 { add(t, Lane::Goods, Bar::Checks, "answer", pride * o.weight().min(1.0)); } continue; }
            if o.matter == Lane::Transit && !w.borders.get(me, Some(t), Lane::Transit).is_some_and(|x| x.why == "answer") && effects::carried(w, me, Some(t)).1 < 0.5 { add(t, Lane::Goods, Bar::Checks, "answer", pride * o.weight().min(1.0)); continue; }
            add(t, o.matter, level, "answer", pride * (0.55 + 0.45 * o.weight().min(1.0)));
        }
        let hot = sanctions(w, me, t);
        if hot > 0.9 { add(t, Lane::Transit, Bar::Closed, "sanctions", 0.4 + 0.3 * hot + 0.3 * threat); }
        if score < -65.0 && threat > 0.45 && aggressor(w, t) && !m.cut[t.i()].is_empty() {
            let v = 0.25 + 0.5 * threat + 0.15 * hot + 0.15 * f64::from(w.borders.live().any(|o| o.by == t && o.on == Some(me)));
            for part in &m.cut[t.i()] { if part.iter().any(|r| w.crossings(me, t).any(|(_, e)| e.a == r.0 || e.b == r.0)) { enclave.push(Want { on: t, matter: Lane::Transit, level: Bar::Closed, why: "exclave", weight: v - 0.2, region: Some(part[0]), rate: 0.0 }); } }
        }
    }
    for t in w.country_ids() {
        if t == me || w.diplomacy.score(me, t) > -35.0 { continue; }
        let hot = sanctions(w, me, t);
        let fight = at_war(w, me, t);
        let struck = aggressor(w, t);
        if !fight && m.share(w, me, t) < 0.002 && !m.near[me.i()].contains(&t) { continue; }
        if !fight && !(struck && hot >= 0.1) && !w.borders.orders.iter().any(|o| o.by == t && o.on == Some(me) && matches!(o.matter, Lane::Air | Lane::Ports)) { continue; }
        let v = if fight { 1.0 } else { 0.35 * hot.min(1.0) + if struck { 0.35 } else { -0.35 } + ((-w.diplomacy.score(me, t) - 50.0) / 100.0).max(0.0) };
        add(t, Lane::Air, Bar::Closed, if fight { "war" } else { "sanctions" }, v);
        if c.regions.iter().any(|r| r.coastal) && (fight || hot > 0.6) { add(t, Lane::Ports, Bar::Closed, if fight { "war" } else { "sanctions" }, v - 0.05); }
        for o in w.borders.orders.iter().filter(|o| o.by == t && o.on == Some(me) && o.why != "answer" && matches!(o.matter, Lane::Air | Lane::Ports)) { if o.matter == Lane::Air || c.regions.iter().any(|r| r.coastal) { add(t, o.matter, Bar::Closed, "answer", 0.62 + 0.3 * hawk); } }
    }
    for x in enclave { if x.weight > k.stay * 0.5 && !out.iter().any(|y| y.on == x.on && y.matter == Lane::Transit && y.weight >= k.start) { out.retain(|y| !(y.on == x.on && y.matter == Lane::Transit)); out.push(x); } }
    out
}

fn pride(w: &World, me: CountryId, t: CountryId) -> f64 {
    0.45 + 0.35 * view(w.country(me)).max(0.0) + 0.3 * aggression(w, me) - 0.006 * w.diplomacy.score(me, t).max(-60.0) - 2.2 * trade_share(w, me, t) - if union(w, me, t) { 0.5 } else { 0.0 }
}
pub fn tempted(w: &World, d: &GameData, t: CountryId, o: &BorderOrder) -> bool { !answers_himself(w, t) && pride(w, t, o.by) * (0.55 + 0.45 * o.weight().min(1.0)) >= super::rules::rules(d).start }

fn fits(w: &World, me: CountryId, x: &Want) -> Option<BorderOrder> {
    let mut o = BorderOrder::new(me, Some(x.on), x.matter, x.level, w.date, x.why);
    o.region = x.region;
    if x.level == Bar::Fee { o.rate = if x.rate > 0.0 { x.rate } else { 0.03 }; }
    if x.level == Bar::Quota { o.quota = 0.4 * effects::permitted(w, me, Some(x.on)); }
    check(w, &o).ok().map(|_| o)
}

pub fn init(w: &mut World, ctx: &Ctx) {
    if !w.borders.orders.is_empty() { return; }
    let k = super::rules::rules(ctx.data);
    for pass in 0..2 {
        let m = Mood { fresh: true, ..Mood::new(w) };
        let mut fresh = vec![];
        for me in w.country_ids() { for x in wants(w, ctx.data, &m, me) { if x.weight >= k.start && (pass == 1 || x.why != "answer") && w.borders.get(me, Some(x.on), x.matter).is_none() && let Some(o) = fits(w, me, &x) { fresh.push(BorderOrder { inherited: true, ..o }); } } }
        for o in fresh { w.borders.put(o); }
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let k = super::rules::rules(ctx.data);
    let mood = Mood::new(w);
    let now = w.date;
    let lang = w.settings.lang.clone();
    let plans: Vec<(CountryId, Vec<Want>)> = {
        use rayon::prelude::*;
        let (wr, mood) = (&*w, &mood);
        let ids: Vec<CountryId> = wr.country_ids().filter(|c| !answers_himself(wr, *c)).collect();
        ids.into_par_iter().map(|c| (c, wants(wr, ctx.data, mood, c))).collect()
    };
    for (me, list) in plans {
        let own: Vec<BorderOrder> = w.borders.orders.iter().filter(|o| o.by == me && o.until.is_none() && o.on.is_some() && !matches!(o.why.as_str(), "decision" | "law" | "promise")).cloned().collect();
        for o in &own {
            let want = list.iter().find(|x| Some(x.on) == o.on && x.matter == o.matter && x.region.is_some() == o.region.is_some());
            let need = if o.warned.is_some() { 0.9 } else { k.stay };
            let age = now.months_since(o.since);
            if want.is_none_or(|x| x.weight < need || x.why == "answer" && o.why != "answer" && !o.inherited) && (age >= 2 || o.inherited) {
                let hostile = o.on.is_some_and(|t| w.diplomacy.score(me, t) < -40.0);
                let back = match o.root.filter(|_| hostile) { Some(level) => BorderOrder { level, region: None, until: None, since: w.date, inherited: true, ..o.clone() }, None => BorderOrder { level: Bar::Open, region: None, until: None, ..o.clone() } };
                impose(w, ctx, back, "stood_down");
                note(w, ctx, me, o, "border.ai.lifted", &lang);
            }
        }
        let mut moves = 0;
        let mut list = list;
        list.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.on.cmp(&b.on)).then(a.matter.cmp(&b.matter)));
        for x in &list {
            if x.weight < k.start || moves >= 2 && x.why != "war" { continue; }
            let old = own.iter().find(|o| o.on == Some(x.on) && o.matter == x.matter);
            if let Some(o) = old {
                if o.level == x.level && o.region.is_some() == x.region.is_some() || now.months_since(o.since) < 3 && x.why != "war" && !o.inherited { continue; }
                if o.warned.is_some() || o.inherited && x.why != "war" && o.level >= x.level { continue; }
            } else if w.borders.orders.iter().any(|o| o.by == me && o.on == Some(x.on) && o.matter == x.matter) { continue; }
            if x.why != "war" && w.borders.past.iter().rev().take(200).any(|p| p.order.by == me && p.order.on == Some(x.on) && p.order.matter == x.matter && now.months_since(p.ended) < k.rest) { continue; }
            let Some(o) = fits(w, me, x) else { continue };
            let cost = if x.why == "war" { 0.0 } else { price(w, &o) };
            if w.country(me).politics.capital < cost + 4.0 && x.why != "war" { continue; }
            w.country_mut(me).politics.capital -= cost;
            impose(w, ctx, o.clone(), "changed");
            note(w, ctx, me, &o, "border.ai.ordered", &lang);
            moves += 1;
        }
    }
}

fn note(w: &mut World, ctx: &Ctx, me: CountryId, o: &BorderOrder, key: &str, lang: &str) {
    let who = o.on.map_or_else(|| ctx.data.text(lang, "border.everyone").to_string(), |t| w.name(ctx.data, cref(t), lang));
    let line = ctx.data.text(lang, key).replace("{what}", ctx.data.text(lang, o.what().trim_start_matches('#'))).replace("{on}", &who).replace("{why}", ctx.data.text(lang, &format!("border.why.{}", o.why)));
    let date = w.date;
    let a = &mut w.country_mut(me).ai;
    a.log.push((date, line));
    if a.log.len() > 60 { let n = a.log.len() - 60; a.log.drain(..n); }
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    if !answers_himself(w, me) || w.borders.quiet { return vec![]; }
    let k = super::rules::rules(ctx.data);
    let mood = Mood::new(w);
    let list = wants(w, ctx.data, &mood, me);
    let mut out = vec![];
    let command = |o: &BorderOrder, level: Bar| -> (String, Value) {
        let iso = o.on.map(|t| w.country(t).iso3.clone());
        match o.matter {
            Lane::Transit => ("nations.transit".into(), json!({"country": iso, "level": level.id(), "why": o.why})),
            Lane::Pipes => ("nations.pipeline".into(), json!({"country": iso, "level": level.id(), "why": o.why})),
            Lane::Ports | Lane::Air => ("nations.closure".into(), json!({"country": iso, "matter": o.matter.id(), "level": level.id(), "why": o.why})),
            _ => ("nations.border".into(), json!({"country": iso, "matter": o.matter.id(), "level": level.id(), "why": o.why})),
        }
    };
    for x in list.iter().filter(|x| x.weight >= k.start && x.region.is_none()) {
        if w.borders.get(me, Some(x.on), x.matter).is_some_and(|o| o.level == x.level) { continue; }
        let Some(o) = fits(w, me, x) else { continue };
        let (action, params) = command(&o, x.level);
        out.push(Candidate { action, params, key: "option.border_order".into(), args: args! {"country" => cref(x.on), "what" => o.what(), "why" => format!("#border.why.{}", x.why)}, value: [("security".to_string(), 0.6 * x.weight), ("prestige".to_string(), 0.2 * x.weight)].into() });
    }
    for o in w.borders.orders.iter().filter(|o| o.by == me && o.on.is_some()) {
        if list.iter().any(|x| Some(x.on) == o.on && x.matter == o.matter && x.weight >= k.stay) { continue; }
        let (action, params) = command(o, Bar::Open);
        out.push(Candidate { action, params, key: "option.border_lift".into(), args: args! {"country" => o.on.map(cref), "what" => o.what()}, value: [("wealth".to_string(), 0.3), ("security".to_string(), 0.15)].into() });
    }
    for b in w.borders.blockades.iter().filter(|b| b.country == me && b.ended.is_none()) {
        for (a, v) in [("talk", 0.4), ("police", 0.25)] { out.push(Candidate { action: "nations.blockade".into(), params: json!({"blockade": b.id, "answer": a}), key: format!("option.blockade_{a}"), args: args! {"country" => cref(b.on)}, value: [("survival".to_string(), v), ("growth".to_string(), 0.3)].into() }); }
    }
    out
}
