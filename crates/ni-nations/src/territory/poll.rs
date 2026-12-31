use super::*;

const LAG: i32 = 5;
fn lg(p: f64) -> f64 { let p = p.clamp(0.01, 0.99); (p / (1.0 - p)).ln() }
fn sig(x: f64) -> f64 { 1.0 / (1.0 + (-x).exp()) }

pub fn autonomy(w: &World, r: RegionId) -> f64 { w.territory.autonomy(r) }

pub struct Tally { pub yes: f64, pub turnout: f64, pub groups: Vec<f64>, pub why: Vec<(&'static str, f64)> }

fn place(w: &World, d: &GameData, r: RegionId, q: Question, to: Option<CountryId>) -> Vec<(&'static str, f64)> {
    let c = w.country(w.owner(r));
    let x = w.region(r);
    let was = |k: CountryId| d.regions[r.i()].iso3 == w.country(k).iso3 || w.territory.past.iter().any(|p| p.region == r && p.from == k);
    let seed = known(d, r);
    let mut v = vec![];
    match (q, to) {
        (Question::Join, Some(t)) => {
            let kin = seed.is_some_and(|k| k.parent.as_deref() == Some(w.country(t).iso3.as_str()));
            v.push(("why.identity", if was(t) { 0.9 } else if kin { 0.5 } else { -2.4 }));
            let pc = |c: &Country| c.econ.m.gdp_real.max(1e-9) / c.population().max(1e-9);
            v.push(("why.prosperity", 0.55 * (pc(w.country(t)) / pc(c)).ln().clamp(-2.0, 2.0)));
            v.push(("why.free_country", 0.35 * (f64::from(u8::from(w.country(t).politics.regime.democratic())) - f64::from(u8::from(c.politics.regime.democratic())))));
            v.push(("why.their_government", 1.2 * (w.country(t).politics.approval - 0.45)));
        }
        _ => {
            v.push(("why.identity", lg(seed.map_or(0.06, |k| k.drive))));
            let own = |r: &Region| r.econ.gdp_y / r.pop.total().max(1e-9);
            let rest: (f64, f64) = c.regions.iter().filter(|y| y.id != r).fold((0.0, 0.0), |a, y| (a.0 + y.econ.gdp_y, a.1 + y.pop.total()));
            if rest.1 > 0.0 && rest.0 > 0.0 { v.push(("why.prosperity", 0.4 * (own(x) / (rest.0 / rest.1)).max(0.05).ln().clamp(-1.0, 1.0))); }
            if !was(c.id) { v.push(("why.taken_by_force", 0.9)); }
        }
    }
    let rights = c.policy(d.policy("minority_rights"));
    if seed.is_some() { v.push(("why.rights", 1.1 * (0.5 - rights))); }
    v.push(("why.autonomy", -1.3 * autonomy(w, r)));
    v.push(("why.jobs", 2.5 * (x.econ.unemployment - c.econ.m.unemployment).clamp(-0.2, 0.2)));
    v.push(("why.unrest", 0.7 * (x.unrest - 0.2).max(0.0) + 0.8 * x.damage));
    if let Some(s) = w.territory.rule.get(&r) && let Some(a) = s.asked && s.goal < 0.0 { v.push(("why.refused", 0.45 * (1.0 - w.date.months_since(a) as f64 / 120.0).max(0.0))); }
    v.retain(|x| x.1.abs() > 0.005);
    v
}

pub fn whole(w: &World, d: &GameData, r: RegionId) -> Vec<RegionId> {
    let owner = w.owner(r);
    let c = w.country(owner);
    let list: Vec<RegionId> = known(d, r).into_iter().flat_map(|k| &k.regions).filter_map(|x| d.find_region(x)).filter(|x| w.owner(*x) == owner && *x != c.capital && !w.territory.moving(*x)).collect();
    if list.contains(&r) && list.len() < c.regions.len() { list } else { vec![r] }
}
pub fn support(w: &World, d: &GameData, r: RegionId, q: Question, to: Option<CountryId>, agreed: bool) -> Tally {
    let list = if q == Question::Independence { whole(w, d, r) } else { vec![r] };
    if list.len() == 1 { return one(w, d, r, q, to, agreed); }
    let parts: Vec<(f64, Tally)> = list.iter().map(|x| (w.region(*x).groups.iter().map(|g| g.size).sum(), one(w, d, *x, q, to, agreed))).collect();
    let all: f64 = parts.iter().map(|p| p.0).sum::<f64>().max(1e-9);
    let cast: f64 = parts.iter().map(|p| p.0 * p.1.turnout).sum();
    let (yes, turnout) = (parts.iter().map(|p| p.0 * p.1.turnout * p.1.yes).sum::<f64>() / cast.max(1e-9), cast / all);
    let groups = (0..parts[0].1.groups.len()).map(|k| parts.iter().map(|p| p.0 * p.1.groups[k]).sum::<f64>() / all).collect();
    let why = parts.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1.why).unwrap_or_default();
    Tally { yes, turnout, groups, why }
}
fn one(w: &World, d: &GameData, r: RegionId, q: Question, to: Option<CountryId>, agreed: bool) -> Tally {
    let why = place(w, d, r, q, to);
    let base: f64 = why.iter().map(|x| x.1).sum();
    let x = w.region(r);
    let (mut yes, mut cast, mut all, mut groups) = (0.0, 0.0, 0.0, vec![]);
    let (mut anger, mut views) = (0.0, 0.0);
    for g in &x.groups {
        let (a, b) = (2.2 * (0.45 - g.approval), if q == Question::Join { 0.25 * g.views[1] } else { 0.45 * g.views[3] - 0.15 * g.views[2] });
        let p = sig(base + a + b);
        anger += a * g.size;
        views += b * g.size;
        groups.push(p);
        let keen = 0.42 + 0.48 * (2.0 * p - 1.0).abs().sqrt();
        let (come, stay) = (keen * p, keen * (1.0 - p) * if agreed { 1.0 } else { 0.22 });
        yes += come * g.size;
        cast += (come + stay) * g.size;
        all += g.size;
    }
    let mut why = why;
    if all > 0.0 { why.push(("why.approval", anger / all)); why.push(("why.views", views / all)); }
    why.retain(|x| x.1.abs() > 0.005);
    why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(b.0)));
    Tally { yes: if cast > 0.0 { yes / cast } else { 0.0 }, turnout: if all > 0.0 { cast / all } else { 0.0 }, groups, why }
}
pub fn backing(w: &World, r: RegionId, t: &Tally) -> f64 { let x = w.region(r); let n: f64 = x.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9); x.groups.iter().zip(&t.groups).map(|(g, p)| g.size * p).sum::<f64>() / n }

#[allow(clippy::too_many_arguments)]
pub fn call(w: &mut World, r: RegionId, by: CountryId, q: Question, to: Option<CountryId>, state: Option<String>, agreed: bool, cause: CauseId) -> u32 {
    let (id, today, country) = (w.territory.id(), w.date, w.owner(r));
    w.territory.polls.push(Poll { id, region: r, country, by, question: q, to, state, called: today, on: today.plus(LAG), agreed, cause, ..Default::default() });
    w.emit(Event::new("territory.poll_called", 66.0).country(country).region(r).cause(cause).args(args! {"region" => name(r), "country" => cref(country), "question" => format!("#question.{}", q.id()), "months" => LAG}));
    id
}
fn hold(w: &mut World, ctx: &Ctx, i: usize) {
    let p = w.territory.polls[i].clone();
    let today = w.date;
    w.territory.polls[i].held = true;
    if w.owner(p.region) != p.country || p.to.is_some_and(|t| !w.country(t).alive()) { return; }
    let t = support(w, ctx.data, p.region, p.question, p.to, p.agreed);
    let q = &mut w.territory.polls[i];
    (q.yes, q.turnout, q.groups) = (t.yes, t.turnout, t.groups.clone());
    q.why = t.why.iter().map(|x| (x.0.to_string(), x.1)).collect();
    let won = t.yes > 0.5;
    let cause = w.cause(Some(p.country), "cause.plebiscite", args! {"region" => name(p.region), "yes" => (t.yes * 1000.0).round() / 10.0, "turnout" => (t.turnout * 1000.0).round() / 10.0}, false);
    let key = match (p.question, won) { (Question::Independence, true) => "territory.poll_leave", (Question::Independence, false) => "territory.poll_stay", (Question::Join, true) => "territory.poll_join", (Question::Join, false) => "territory.poll_keep" };
    w.emit(Event::new(key, 80.0).country(p.country).region(p.region).cause(cause).args(args! {"region" => name(p.region), "country" => cref(p.country), "to" => p.to.map_or(json!(null), |t| json!(cref(t))), "yes" => (t.yes * 1000.0).round() / 10.0, "turnout" => (t.turnout * 1000.0).round() / 10.0}));
    if won && p.agreed {
        let regions = if p.question == Question::Join { vec![p.region] } else { whole(w, ctx.data, p.region) };
        let (kind, regime) = if p.question == Question::Join { (Passing::Cession, None) } else { (Passing::Secession, Some(w.country(p.country).politics.regime)) };
        queue(w, Handover { kind, basis: Basis::Plebiscite, from: p.country, to: p.to, state: state_of(ctx.data, &p), regions, by: Some(p.by), debt: 1.0, coin: if w.country(p.country).econ.x.cur.regime == FxRegime::Union { Coin::Keep } else { Coin::Own }, army: 0.6, regime, support: t.yes, due: today, cause, ..Default::default() });
        return;
    }
    let e = w.territory.rule.entry(p.region).or_default();
    e.drive = t.yes;
    e.asked = Some(today);
    e.goal = if won { -1.0 } else { 0.3 };
    e.cause = Some(cause);
    if !won { let c = w.country_mut(p.country); c.politics.legitimacy = (c.politics.legitimacy + 0.02).min(1.0); }
}
fn state_of(d: &GameData, p: &Poll) -> Option<String> { p.state.clone().or_else(|| if p.question == Question::Independence { known(d, p.region).map(|k| k.iso3.clone()) } else { None }) }

pub fn demand(w: &mut World, d: &GameData, r: RegionId, step: &str, level: f64) -> CauseId {
    let country = w.owner(r);
    let regions = whole(w, d, r);
    let (id, today) = (w.territory.id(), w.date);
    let cause = w.cause(None, "cause.separatists", args! {"region" => name(r), "country" => cref(country)}, false);
    w.territory.crises.push(LandCrisis { id, regions, country, since: today, stage: step.into(), support: level, state: known(d, r).map(|k| k.iso3.clone()), leader: None, by: None, answer: None, ended: None, outcome: String::new(), cause });
    w.emit(Event::new(if step == "declared" { "territory.declaration" } else { "territory.demands" }, if step == "declared" { 88.0 } else { 58.0 }).country(country).region(r).cause(cause).args(args! {"region" => name(r), "country" => cref(country), "support" => (level * 100.0).round()}));
    cause
}
pub fn declare(w: &mut World, d: &GameData, regions: &[RegionId], leader: Option<PersonId>, by: Option<CountryId>, support: f64) -> Option<u32> {
    let r = *regions.first()?;
    let country = w.owner(r);
    if w.country(country).regions.len() <= regions.len() || regions.iter().any(|x| w.owner(*x) != country || w.territory.moving(*x)) { return None; }
    if w.territory.crises.iter().any(|x| x.ended.is_none() && x.stage == "declared" && x.regions.contains(&r)) { return None; }
    let today = w.date;
    for x in w.territory.crises.iter_mut().filter(|x| x.ended.is_none() && x.regions.iter().any(|y| regions.contains(y))) { x.ended = Some(today); x.outcome = "declared".into(); }
    let cause = demand(w, d, r, "declared", support);
    let x = w.territory.crises.last_mut()?;
    x.regions = regions.to_vec();
    x.leader = leader;
    x.by = by;
    let id = x.id;
    for r in regions { let to = (w.region(*r).unrest + 0.25).min(1.0); w.stir(*r, to, "why.unrest.secession", Some(cause)); }
    let c = &mut w.country_mut(country).politics;
    let was = c.stability;
    c.stability = (c.stability - 0.06).max(0.05);
    let fall = c.stability - was;
    w.country_mut(country).why.strike("stability", "why.stability.shock", Some(cause), fall);
    w.impact(cref(country), -0.35, 0.0, cause);
    Some(id)
}
pub fn free(w: &mut World, i: usize, basis: Basis, cause: CauseId, debt: f64, coin: Coin, army: f64) -> u32 {
    let x = w.territory.crises[i].clone();
    let regime = Some(w.country(x.country).politics.regime);
    queue(w, Handover { kind: Passing::Secession, basis, from: x.country, to: None, state: x.state.clone(), regions: x.regions.clone(), by: x.by, debt, coin, army, regime, support: x.support, cause, ..Default::default() })
}

fn restless(w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let mut hot: Vec<(RegionId, f64)> = vec![];
    let settled = w.date.months_since(w.settings.start) >= 12 && w.territory.crises.iter().all(|x| w.date.months_since(x.since) >= 4);
    for k in d.dormant.iter().filter(|k| !k.reserve && k.drive >= 0.3 && settled) {
        for r in k.regions.iter().filter_map(|x| d.find_region(x)) {
            let c = w.country(w.owner(r));
            if c.iso3 == k.iso3 || c.regions.len() < 2 || c.capital == r || w.region(r).occupied_by.is_some() || w.territory.moving(r) || whole(w, d, r)[0] != r { continue; }
            let slot = (w.date.0 + r.0 as i32) % 6 == 0;
            if !slot || w.territory.polls.iter().any(|p| p.region == r && (!p.held || w.date.months_since(p.on) < 24)) || w.territory.crises.iter().any(|x| x.regions.contains(&r) && (x.ended.is_none() || x.ended.is_some_and(|e| w.date.months_since(e) < 48))) { continue; }
            let t = support(w, d, r, Question::Independence, None, true);
            let v = backing(w, r, &t);
            let grip = if c.politics.regime.democratic() { 0.0 } else { 0.35 * c.politics.stability };
            if v - grip > 0.56 { hot.push((r, v)); }
        }
    }
    hot.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    for (r, v) in hot.into_iter().take(1) {
        let asked = w.territory.rule.get(&r).is_some_and(|x| x.goal < 0.0);
        let shaken = w.country(w.owner(r)).politics.stability < 0.3;
        if asked && v > 0.62 || shaken && v > 0.68 { declare(w, d, &[r], None, None, v); } else { demand(w, d, r, "demands", v); }
    }
    for i in 0..w.territory.crises.len() {
        let x = w.territory.crises[i].clone();
        if x.ended.is_some() { continue; }
        let r = x.regions[0];
        let t = support(w, d, r, Question::Independence, None, true);
        let v = backing(w, r, &t);
        w.territory.crises[i].support = v;
        let age = w.date.months_since(x.since);
        let today = w.date;
        if x.stage == "declared" {
            for r in &x.regions { let to = (w.region(*r).unrest + 0.04 * v).min(1.0); w.stir(*r, to, "why.unrest.secession", Some(x.cause)); }
            if v < 0.35 { let q = &mut w.territory.crises[i]; q.ended = Some(today); q.outcome = "faded".into(); w.emit(Event::new("territory.crisis_faded", 45.0).country(x.country).region(r).cause(x.cause).args(args! {"region" => name(r), "country" => cref(x.country)})); }
        } else if v < 0.45 || age > 24 && x.answer.is_some() { let q = &mut w.territory.crises[i]; q.ended = Some(today); q.outcome = "faded".into(); }
        else if age >= 9 && x.answer.is_none() || x.answer.as_deref() == Some("refuse") && age >= 6 {
            let e = w.territory.rule.entry(r).or_default();
            e.goal = -1.0;
            e.asked = Some(today);
            if v > 0.6 { declare(w, d, &x.regions, x.leader, x.by, v); } else { let q = &mut w.territory.crises[i]; q.ended = Some(today); q.outcome = "refused".into(); let to = (w.region(r).unrest + 0.12).min(1.0); w.stir(r, to, "why.unrest.secession", Some(x.cause)); }
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    for i in 0..w.territory.polls.len() { if !w.territory.polls[i].held && w.territory.polls[i].on <= w.date { hold(w, ctx, i); } }
    restless(w, ctx);
    let calm: Vec<(RegionId, f64)> = w.territory.rule.iter().filter(|x| x.1.autonomy > 0.0).map(|x| (*x.0, x.1.autonomy)).collect();
    for (r, a) in calm { let to = w.region(r).unrest * (1.0 - 0.015 * a); let cause = w.territory.rule.get(&r).and_then(|x| x.cause); w.stir(r, to, "why.unrest.autonomy", cause); }
}
