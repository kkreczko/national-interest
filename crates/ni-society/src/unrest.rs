use crate::{P, opinion};
use ni_core::prelude::*;

pub const UNREST: [&str; 8] = ["why.unrest.radicalism", "why.unrest.disapproval", "why.unrest.grievances", "why.unrest.revolt", "why.unrest.calls", "why.unrest.incident", "why.unrest.fear", "why.unrest.assembly"];

pub const WAVES: [(f64, &str); 3] = [(0.72, "uprising"), (0.45, "riots"), (0.2, "protest")];
pub struct Hand { pub left: f64, shock: f64, fear: f64, rage: f64 }
pub fn hand(how: &str) -> Hand {
    let (left, shock, fear, rage) = match how { "relief" => (0.8, 0.12, 0.0, 0.0), "dialogue" => (0.55, 0.08, 0.0, -0.03), "police" => (0.6, -0.05, 0.12, 0.015), _ => (0.25, -0.3, 0.45, 0.1) };
    Hand { left, shock, fear, rage }
}
const KILLED: [f64; 2] = [0.5, 1.5];
pub fn killed(r: &Region, was: f64) -> [f64; 2] { KILLED.map(|k| (r.pop.total() * was * was * 0.002 * k).ceil()) }
pub fn month(c: &mut Country, ctx: &Ctx, p: &P, sway: &Sway) -> Vec<Event> {
    let mut out = vec![];
    let g = |k| p.get(c, k);
    let (assembly, unions, police) = (g("assembly_rights"), g("union_rights"), g("police_powers"));
    let full = c.full();
    let id = c.id;
    let (sore, revolt, roused) = (c.politics.grievances, c.politics.revolt, c.services.pressure.roused);
    let mut waves: std::collections::BTreeMap<&'static str, Vec<(f64, RegionId, f64)>> = Default::default();
    let (mut loose, mut lost) = (0.0, 0.0);
    let begun = c.society.causes.unrest_by.len() == UNREST.len();
    let mut luck = ctx.rng("society.spark", id.0 as u64);
    for r in &mut c.regions {
        let n: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
        let mean = |f: fn(&Group) -> f64| r.groups.iter().map(|g| f(g) * g.size).sum::<f64>() / n;
        let fear = mean(|g| g.fear);
        let heat = r.groups.iter().enumerate().map(|(i, g)| (2.6 * (g.radicalism - 0.07).max(0.0) + 1.1 * (0.36 - g.approval).max(0.0) + 0.9 * (sore[i.min(9)] - 0.15).max(0.0)).powi(2) * g.size).sum::<f64>() / n;
        let spark = if luck.f() < 0.05 { 0.6 + 1.6 * luck.f() } else { 0.0 };
        let ready = r.groups.iter().enumerate().map(|(i, g)| sway.group(Feel::Protest, i) * g.size).sum::<f64>() / n;
        let steady = (heat.sqrt() + 0.35 * (revolt - 0.35).max(0.0)) * (1.0 + 2.5 * ready).clamp(0.6, 1.6);
        let anger = (steady * (1.0 + spark)).min(1.2);
        let brave = (1.0 - 0.85 * fear).max(0.1);
        let target = (anger * brave * (1.0 + roused) * if anger > 0.45 { 1.15 - 0.15 * assembly } else { 0.55 + 0.45 * assembly }).clamp(0.0, 1.0);
        let target = target.min(0.3) + (target - 0.3).max(0.0) * (1.0 - 0.45 * assembly);
        let old = r.unrest;
        let pace = if target > r.unrest { if spark > 0.0 { 0.6 } else { 0.3 } } else { 0.15 };
        r.unrest += (target - r.unrest) * pace;
        {
            let apart = (old - r.sparks.iter().sum::<f64>()).abs();
            loose += apart;
            lost += apart * pace;
            let mut by = [0.0; UNREST.len()];
            let total = heat.sqrt();
            for (i, g) in r.groups.iter().enumerate() {
                let own = [2.6 * (g.radicalism - 0.07).max(0.0), 1.1 * (0.36 - g.approval).max(0.0), 0.9 * (sore[i.min(9)] - 0.15).max(0.0)];
                let all: f64 = own.iter().sum();
                for k in 0..3 { by[k] += own[k] * all * g.size / (n * total.max(1e-9)); }
            }
            by[3] = 0.35 * (revolt - 0.35).max(0.0);
            by[4] = steady - total - by[3];
            by[5] = anger - steady;
            by[6] = anger * brave - anger;
            by[7] = target - anger * brave;
            if r.sparks.len() == by.len() { for (was, x) in r.sparks.iter_mut().zip(by) { *was += (x - *was) * pace; } }
            else { let k = if target > 1e-6 { r.unrest / target } else { 0.0 }; r.sparks = by.iter().map(|x| x * k).collect(); }
        }
        if r.unrest > 0.5 { r.damage = (r.damage + 0.004 * (r.unrest - 0.5) * (1.0 + police)).min(1.0); }
        if full {
            if let Some(key) = WAVES.into_iter().find(|x| old < x.0 && r.unrest >= x.0).map(|x| x.1) {
                waves.entry(key).or_default().push((n, r.id, (n * r.unrest * 0.03).max(1.0).round()));
            }
        }
    }
    {
        let now = c.unrest();
        let share = if loose > 1e-9 { lost / loose } else { 1.0 };
        let mut told = std::mem::take(&mut c.society.causes.unrest_told);
        let many = c.regions.len().max(1) as f64;
        let by: Vec<f64> = (0..UNREST.len()).map(|k| c.regions.iter().filter_map(|r| r.sparks.get(k)).sum::<f64>() / many).collect();
        if begun {
            let mut rest = now - c.society.causes.unrest;
            for ((key, x), was) in UNREST.iter().zip(&by).zip(&c.society.causes.unrest_by) { rest -= x - was; c.explain.add("unrest", key, x - was, None); }
            fade(&mut told, share, |t, d| { rest -= d; c.explain.add("unrest", &t.key, d, t.cause); });
            c.explain.add("unrest", "why.unrest.events", rest, None);
        } else { told.clear(); }
        c.society.causes.unrest = now;
        c.society.causes.unrest_by = by;
        c.society.causes.unrest_told = told;
    }
    for (key, mut v) in waves {
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let importance = match key { "uprising" => 78.0, "riots" => 58.0, _ => 32.0 };
        let crowd: f64 = v.iter().map(|x| x.2).sum();
        let make = |k: String, weight: f64, x: &(f64, RegionId, f64), crowd: f64| Event::new(&k, weight).country(id).region(x.1).entity(EntityRef::Region(x.1)).args(args! {"region" => EntityRef::Region(x.1), "crowd" => crowd, "country" => EntityRef::Country(id), "n" => v.len()});
        if v.len() < 3 { out.extend(v.iter().map(|x| make(key.into(), importance, x, x.2))); } else {
            let mut e = make(format!("{key}_wave"), importance + 6.0, &v[0], crowd);
            for x in &v[1..] { e = e.entity(EntityRef::Region(x.1)); }
            out.push(e);
        }
    }
    let workers = [GroupKind::Workers, GroupKind::ServiceWorkers, GroupKind::PublicServants];
    let (mut angry, mut n) = (0.0, 0.0);
    for r in &c.regions { for k in workers { let g = &r.groups[k.i()]; angry += g.size * (2.0 * g.radicalism + (0.4 - g.approval).max(0.0) + 1.5 * (-g.shock).max(0.0) - 0.15).max(0.0); n += g.size; } }
    let old = c.society.strikes;
    let nerve = (1.15 - 2.5 * (c.econ.m.unemployment - 0.05)).clamp(0.25, 1.15);
    let rules = ni_core::bargain::Bargain::of(ctx.data);
    let will = rules.will(angry / f64::max(n, 1e-9), unions, nerve, rules.held(c));
    let target = (0.8 * (1.0 - (-1.25 * will).exp()) * (1.0 + 2.0 * c.institutions.effect("strikes"))).clamp(0.0, 1.0);
    c.society.strikes += (target - old) * 0.35;
    if full && old < 0.12 && c.society.strikes >= 0.12 { out.push(Event::new("strike_wave", 48.0).country(id).entity(EntityRef::Country(id)).args(args! {"country" => EntityRef::Country(id)})); }
    let _ = ctx;
    out
}

fn topic(k: &str) -> Option<Views> {
    Some(match k { "health" => [0.0; 4], "tolerance" => [0.0, -0.5, -0.1, -0.3], "tradition" => [0.0, 0.6, 0.1, 0.1], "patriotism" => [0.0, 0.2, 0.2, 0.6], "openness" => [0.1, -0.1, -0.1, -0.6], "enterprise" => [0.6, 0.0, -0.1, 0.0], "solidarity" => [-0.6, 0.0, 0.0, 0.0], "order" => [0.0, 0.1, 0.6, 0.1], "liberty" => [0.1, -0.1, -0.6, 0.0], _ => return None })
}
fn sway(c: &mut Country, dir: Views, strength: f64) {
    for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { for a in 0..4 { let open = (1.0 - (g.roots[a] - dir[a]).abs() * 0.5).max(-0.2); g.views[a] = (g.views[a] + dir[a] * 0.05 * strength * open).clamp(-1.0, 1.0); } }
}
pub fn lessons(c: &mut Country) {
    let budget = crate::program(c, "patriotism").0;
    if budget > 0.0 { let strength = (budget / 0.001).sqrt().min(2.0) * (0.5 + 0.5 * c.society.trust) / 12.0; sway(c, topic("patriotism").unwrap_or_default(), strength); }
}
fn own_region(w: &World, ctx: &Ctx, cmd: &Command) -> Result<RegionId, String> {
    let r = match cmd.entity("region") { Ok(EntityRef::Region(r)) => r, _ => ctx.data.find_region(cmd.str("region")?).ok_or("unknown region")? };
    if w.region_loc.get(r.i()).is_none_or(|x| x.0 != cmd.actor) { return Err("this region is not part of this country".into()); }
    Ok(r)
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let mut p = Preview::default();
    match cmd.action.as_str() {
        "society.campaign" => {
            topic(cmd.str("topic")?).ok_or("unknown topic")?;
            p.cost = Cost { capital: 4.0, money: cmd.num("budget")?.clamp(0.0, 0.005) * c.econ.m.gdp, covert: 0.0 };
        }
        "society.relief" => {
            let r = own_region(w, ctx, cmd)?;
            p.cost = Cost { capital: 2.0, money: cmd.num("budget")?.clamp(0.0, 0.02) * c.econ.m.gdp, covert: 0.0 };
            p.winners.push((EntityRef::Region(r), 0.4, "why.relief".into()));
        }
        _ => {
            let r = own_region(w, ctx, cmd)?;
            if w.region(r).unrest < 0.1 { return Err("this region is calm".into()); }
            let force = cmd.str("method")?;
            p.cost.capital = match force { "dialogue" => 9.0, "police" => 5.0, "force" => 12.0, _ => return Err("unknown method".into()) };
            if force == "force" { p.warnings.push("warn.bloodshed".into()); p.losers.push((EntityRef::Region(r), -0.8, "why.force".into())); }
        }
    }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let cost = preview(w, ctx, cmd)?.cost;
    let me = EntityRef::Country(cmd.actor);
    match cmd.action.as_str() {
        "society.campaign" => {
            let key = cmd.str("topic")?.to_string();
            let dir = topic(&key).ok_or("unknown topic")?;
            let cause = w.cause(Some(cmd.actor), "cause.campaign", args! {"topic" => format!("#topic.{key}")}, false);
            let c = w.country_mut(cmd.actor);
            let strength = (cost.money / c.econ.m.gdp.max(1e-9) / 0.001).sqrt().min(2.0) * (0.5 + 0.5 * c.society.trust);
            pay_media(c, cost.money);
            sway(c, dir, strength);
            if key == "health" { for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.mood = (g.mood + 0.01 * strength).min(1.0); } }
            if key == "health" { c.society.health = (c.society.health + 0.004 * strength).min(1.0); }
            w.emit(Event::new("campaign", 18.0).country(cmd.actor).cause(cause).args(args! {"country" => me, "topic" => format!("#topic.{key}")}));
            Ok(Outcome::ok("result.campaign", cause))
        }
        "society.relief" => {
            let r = own_region(w, ctx, cmd)?;
            let cause = w.cause(Some(cmd.actor), "cause.relief", args! {"region" => EntityRef::Region(r)}, false);
            let (_, i) = w.region_loc[r.i()];
            let c = w.country_mut(cmd.actor);
            let gov = c.econ.gov;
            let before = c.unrest();
            let reg = &mut c.regions[i as usize];
            let need: f64 = reg.groups.iter().map(|g| g.size * (1.5 - g.mood)).sum();
            for g in &mut reg.groups { c.econ.ledger.pay(gov, g.acc, cost.money * g.size * (1.5 - g.mood) / need.max(1e-9), Flow::SocialAid); g.shock = (g.shock + hand("relief").shock).min(0.4); }
            reg.unrest *= hand("relief").left;
            c.blame_unrest("why.unrest.relief", before, Some(cause));
            w.emit(Event::new("relief", 24.0).country(cmd.actor).region(r).cause(cause).args(args! {"country" => me, "region" => EntityRef::Region(r)}));
            Ok(Outcome::ok("result.relief", cause))
        }
        _ => {
            let r = own_region(w, ctx, cmd)?;
            let how = cmd.str("method")?.to_string();
            let cause = w.cause(Some(cmd.actor), &format!("cause.calm_{how}"), args! {"region" => EntityRef::Region(r)}, false);
            let before = w.country(cmd.actor).unrest();
            let reg = w.region_mut(r);
            let was = reg.unrest;
            let Hand { left, shock, fear, rage } = hand(&how);
            reg.unrest *= left;
            for g in &mut reg.groups { g.shock = (g.shock + shock).clamp(-0.6, 0.4); g.fear = (g.fear + fear).min(1.0); g.radicalism = (g.radicalism + rage).clamp(0.0, 1.0); }
            let dead = if how == "force" { { let [low, high] = KILLED; (reg.pop.total() * was * was * 0.002 * (low + (high - low) * ctx.rng("society.force", r.0 as u64).f())).ceil() } } else { 0.0 };
            w.country_mut(cmd.actor).blame_unrest(&format!("why.unrest.{how}"), before, Some(cause));
            if how == "force" {
                for g in w.country_mut(cmd.actor).regions.iter_mut().flat_map(|x| &mut x.groups) { g.shock = (g.shock - 0.06).max(-0.6); g.radicalism = (g.radicalism + 0.02).min(1.0); }
            }
            let e = Event::new(&format!("calm_{how}"), if how == "force" { 74.0 } else { 34.0 }).country(cmd.actor).region(r).entity(EntityRef::Region(r)).cause(cause).args(args! {"country" => me, "region" => EntityRef::Region(r), "dead" => dead});
            w.emit(e);
            Ok(Outcome::ok(&format!("result.calm_{how}"), cause))
        }
    }
}
pub fn pay_media(c: &mut Country, amount: f64) -> f64 {
    let (gov, cap) = (c.econ.gov, c.regions.iter().position(|r| r.id == c.capital).unwrap_or(0));
    match c.regions[cap].econ.small_acc { Some(a) => c.econ.ledger.pay(gov, a, amount, Flow::Program), None => 0.0 }
}

pub fn candidates(w: &World, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let mut out = vec![];
    if !c.full() { return out; }
    let make = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| Candidate { action: action.into(), params, key: key.into(), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    let mut hot: Vec<&Region> = c.regions.iter().filter(|r| r.unrest > 0.25).collect();
    hot.sort_by(|a, b| b.unrest.total_cmp(&a.unrest).then(a.id.cmp(&b.id)));
    for r in hot.into_iter().take(3) {
        let e = EntityRef::Region(r.id);
        for (how, v) in [("dialogue", vec![("stability", 0.5 * r.unrest), ("survival", 0.4 * r.unrest), ("ideology", 0.05)]), ("police", vec![("stability", 0.35 * r.unrest), ("power", 0.2 * r.unrest)]), ("force", vec![("stability", 0.6 * r.unrest - 0.3), ("power", 0.7 * r.unrest), ("prestige", -0.6), ("survival", 0.8 * r.unrest - 0.4)])] {
            out.push(make("society.calm", json!({"region": e, "method": how}), &format!("option.calm_{how}"), args! {"region" => e}, &v));
        }
        out.push(make("society.relief", json!({"region": e, "budget": 0.001}), "option.relief", args! {"region" => e}, &[("stability", 0.3 * r.unrest), ("wealth", -0.05)]));
    }
    if c.politics.approval < 0.42 {
        let rad = opinion::average(c, |g| g.radicalism);
        let t = if c.politics.regime.democratic() { "solidarity" } else { "patriotism" };
        out.push(make("society.campaign", json!({"topic": t, "budget": 0.0004}), "option.campaign", args! {"topic" => format!("#topic.{t}")}, &[("survival", 0.15), ("stability", 0.1 + rad * 0.3), ("wealth", -0.03)]));
    }
    out
}
