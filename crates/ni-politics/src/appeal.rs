use crate::{government, parties, support, tenure};
use ni_core::{prelude::*, rayon::prelude::*};
use std::collections::BTreeMap;

pub const ISSUES: [(&str, Views); 13] = [
    ("prices", [-0.5, 0.0, 0.0, 0.1]), ("jobs", [-0.2, 0.0, 0.0, 0.2]), ("incomes", [-0.7, 0.0, 0.0, 0.0]), ("health", [-0.5, 0.0, 0.0, 0.0]), ("schools", [-0.35, -0.35, 0.0, 0.0]), ("crime", [0.1, 0.2, 0.7, 0.0]),
    ("housing", [-0.55, -0.1, 0.0, 0.0]), ("corruption", [0.0, 0.0, -0.25, 0.0]), ("migration", [0.0, 0.3, 0.3, 0.6]), ("freedom", [0.0, -0.35, -0.8, 0.0]), ("war", [0.0, 0.0, 0.35, 0.2]), ("inequality", [-0.9, 0.0, 0.0, 0.0]), ("energy", [0.1, 0.0, 0.0, 0.1]),
];
pub fn natural(q: &Party, issue: &str) -> f64 {
    let base = ISSUES.iter().find(|x| x.0 == issue).map_or(0.2, |x| 0.22 + 0.6 * x.1.iter().zip(q.views).map(|(a, b)| a * b).sum::<f64>());
    if q.origin.issue.as_deref().map(|k| k.trim_start_matches("issue.")) == Some(issue) { 0.85 } else { base.clamp(0.0, 0.75) }
}
pub fn owned(q: &Party, issue: &str) -> f64 { let k = issue.trim_start_matches("issue."); q.issues.get(k).copied().unwrap_or_else(|| natural(q, k)) }

pub fn hurdle(co: &Country) -> f64 {
    match co.politics.chamber.voting { Voting::Proportional => co.politics.chamber.threshold, Voting::Mixed => co.politics.chamber.threshold.max(0.04), Voting::Majoritarian => co.politics.chamber.threshold.max(0.08) }
}
pub fn stronghold(co: &Country, i: usize) -> f64 {
    co.regions.iter().map(|r| { let (mut a, mut s) = (0.0, 0.0); for g in &r.groups { let all: f64 = g.party_support.iter().sum(); a += g.size * g.party_support.get(i).copied().unwrap_or(0.0) / all.max(1e-9); s += g.size; } if s > 0.0 { a / s } else { 0.0 } }).fold(0.0, f64::max)
}
pub fn allies(p: &Politics, i: usize) -> impl Iterator<Item = usize> + '_ { let l = p.parties[i].list; (0..p.parties.len()).filter(move |k| *k == i || l.is_some() && p.parties[*k].list == l && p.parties[*k].live()) }

pub fn drivers(w: &World, ctx: &Ctx, c: CountryId, i: usize) -> BTreeMap<String, f64> {
    let co = w.country(c);
    let p = &co.politics;
    let q = &p.parties[i];
    let mut out = BTreeMap::new();
    if !q.live() { return out; }
    let mut put = |k: &str, v: f64| if v.abs() > 5e-4 { out.insert(format!("why.party.{k}"), v); };
    let leader = government::valid(w, c, q.leader).map(|x| w.person(x));
    put("leader", leader.map_or(-0.12, |x| { let t = &x.traits; (0.45 * x.influence + 0.2 * t.cunning + 0.2 * t.empathy + 0.15 * x.skill(Skill::Speech) - 0.45) * 0.9 }));
    let reach: f64 = co.media.iter().map(|m| m.reach).sum();
    let home = EntityRef::Country(c);
    let lead = government::lead(p) == Some(i as u8);
    put("media", co.media.iter().map(|m| m.reach * ((0.27 - view_distance(&m.views, &q.views)) * 1.3 + if m.owner == Some(home) || matches!(m.owner, Some(EntityRef::Agency(..))) { (1.0 - m.independence) * if p.governing(i as u8) { 0.3 } else { -0.15 } } else { 0.0 })).sum::<f64>() / reach.max(1e-9));
    put("money", 0.6 * (q.funds - q.polls).clamp(-0.3, 0.3));
    put("issue", co.society.issues.iter().map(|(k, x)| x * owned(q, k)).sum::<f64>() * 0.9 - if lead { 0.12 * co.society.issues.first().map_or(0.0, |x| x.1) } else { 0.0 });
    put("novelty", q.buzz);
    put("organisation", (q.organisation - 1.0) * 0.8);
    if let (Some(f), true) = (q.founded, q.history.len() >= 4) {
        let h = &q.history;
        if w.date.months_since(f) < 60 { put("momentum", ((h[h.len() - 1] - h[h.len() - 4]) as f64 * 5.0).clamp(-0.12, 0.3)); }
    }
    let near = p.next_election.map_or(0.3, |n| if n.months_since(w.date) <= 12 { 1.0 } else { 0.35 });
    let (need, polls) = (hurdle(co), allies(p, i).map(|k| p.parties[k].polls).sum::<f64>());
    if p.regime.democratic() && polls < need && stronghold(co, i) < 0.2 { put("wasted", -(1.0 - polls / need) * 0.7 * near); }
    put("scandal", -1.1 * q.taint - if lead { 0.25 * co.services.pressure.scandal } else { 0.0 });
    let k = &tenure::book(ctx.data).w;
    put("identity", -tenure::strayed(k, &q.core, &q.views));
    if p.tenure.backers.contains_key(&(i as u8)) { put("backing", -tenure::strayed(k, &q.core, &tenure::line(p, &p.government.coalition))); }
    if !p.regime.democratic() && !p.governing(i as u8) { put("repression", -0.8 * co.policy(ctx.data.policy("party_restrictions")) * (0.5 + 0.5 * co.society.crime.min(1.0))); }
    out
}
pub fn refresh(w: &mut World, ctx: &Ctx) {
    let world = &*w;
    let all: Vec<Vec<BTreeMap<String, f64>>> = world.countries.par_iter().map(|co| (0..co.politics.parties.len()).map(|i| drivers(world, ctx, co.id, i)).collect()).collect();
    for (co, list) in w.countries.iter_mut().zip(all) {
        for (q, d) in co.politics.parties.iter_mut().zip(list) {
            if q.founded.is_none() && q.drivers.is_empty() && q.live() { q.appeal -= d.values().sum::<f64>(); }
            q.drivers = d;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Unmet { pub level: f64, pub barrier: f64, pub parts: Vec<(&'static str, f64)>, pub views: Views, pub groups: Vec<(u8, f64, f64)>, pub region: Option<(RegionId, f64)>, pub issue: Option<(String, f64)>, pub anger: f64 }

pub fn unmet(w: &World, ctx: &Ctx, c: CountryId) -> Unmet {
    let co = w.country(c);
    let p = &co.politics;
    let live: Vec<&Party> = p.parties.iter().filter(|q| q.live()).collect();
    let outside: Vec<bool> = p.parties.iter().enumerate().map(|(i, q)| q.live() && !p.governing(i as u8)).collect();
    let mut cells = vec![];
    let (mut size, mut sums) = (0.0, [0.0; 4]);
    for r in &co.regions { for (k, g) in r.groups.iter().enumerate() {
        if g.size <= 0.0 { continue; }
        let d = live.iter().map(|q| view_distance(&q.views, &g.views)).fold(0.6, f64::min);
        let known: f64 = g.party_support.iter().sum();
        let heard: f64 = g.party_support.iter().zip(&outside).filter(|x| *x.1).map(|x| x.0).sum();
        let v = [0.45 * ((d - 0.12) / 0.16).clamp(0.0, 1.0), 0.3 * ((1.0 - known - 0.15) / 0.25).clamp(0.0, 1.0), 0.4 * ((0.44 - g.approval) / 0.24).clamp(0.0, 1.0) * (1.0 - 0.75 * heard), 0.3 * g.radicalism];
        for (s, x) in sums.iter_mut().zip(v) { *s += x * g.size; }
        size += g.size;
        cells.push((r.id, k, g.size, v.iter().sum::<f64>(), g.views));
    } }
    if size <= 0.0 { return Unmet::default(); }
    let bare = co.society.issues.iter().map(|(k, x)| (k.clone(), x * (1.0 - live.iter().map(|q| owned(q, k)).fold(0.0, f64::max)))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).filter(|x| x.1 > 0.0);
    let burning = 0.6 * bare.as_ref().map_or(0.0, |x| (x.1 - 0.08).max(0.0));
    let graft = 0.12 * p.parties.iter().filter(|q| q.live()).map(|q| q.taint * q.polls).sum::<f64>();
    let parts = vec![("why.unmet.views", sums[0] / size), ("why.unmet.undecided", sums[1] / size), ("why.unmet.anger", sums[2] / size), ("why.unmet.radical", sums[3] / size), ("why.unmet.issue", burning), ("why.unmet.scandal", graft)];
    let level: f64 = parts.iter().map(|x| x.1).sum();
    let mut groups: Vec<(u8, f64, f64)> = (0..10).map(|k| { let v = cells.iter().filter(|x| x.1 == k).fold((0.0, 0.0), |a, x| (a.0 + x.2 * x.3, a.1 + x.2)); (k as u8, if v.1 > 0.0 { v.0 / v.1 } else { 0.0 }, v.1 / size) }).collect();
    groups.sort_by(|a, b| (b.1 * b.1 * b.2).total_cmp(&(a.1 * a.1 * a.2)).then(a.0.cmp(&b.0)));
    let mean = cells.iter().map(|x| x.2 * x.3).sum::<f64>() / size;
    let region = co.regions.iter().filter_map(|r| { let v = cells.iter().filter(|x| x.0 == r.id).fold((0.0, 0.0), |a, x| (a.0 + x.2 * x.3, a.1 + x.2)); let share = v.1 / size; ((0.03..0.4).contains(&share) && co.regions.len() > 2).then(|| (r.id, v.0 / v.1.max(1e-9) / mean.max(1e-9))) }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    let top = groups[0].0 as usize;
    let seed = cells.iter().filter(|x| x.1 == top).fold(([0.0; 4], 0.0), |(mut v, n), x| { let m = x.2 * x.3; for a in 0..4 { v[a] += x.4[a] * m; } (v, n + m) });
    let seed: Views = if seed.1 > 0.0 { seed.0.map(|x| x / seed.1) } else { p.center };
    let (mut views, mut n) = ([0.0; 4], 0.0);
    for x in &cells { let m = x.2 * x.3 * (-view_distance(&x.4, &seed) * 14.0).exp(); for a in 0..4 { views[a] += x.4[a] * m; } n += m; }
    if n > 0.0 { views.iter_mut().for_each(|x| *x /= n); }
    let closed = co.policy(ctx.data.policy("party_restrictions"));
    let barrier = 0.065 + 0.6 * hurdle(co) + 0.08 * closed + 0.02 * live.len().saturating_sub(6) as f64;
    Unmet { level, barrier, parts, views, groups, region, issue: bare, anger: (sums[2] + sums[3]) / size }
}

pub fn platform(q: &Party) -> BTreeMap<String, f64> { ISSUES.iter().map(|x| (x.0.to_string(), natural(q, x.0))).collect() }
pub fn live(w: &mut World, ctx: &Ctx, c: CountryId, u: &Unmet) {
    let date = w.date;
    let limits = w.country(c).policy(ctx.data.policy("party_funding_limits"));
    let backing: Vec<f64> = (0..w.country(c).politics.parties.len()).map(|i| w.ties.of(EntityRef::Party(c, i as u8)).filter(|t| t.kind == TieKind::Funds).map(|t| t.strength).sum::<f64>().min(1.5)).collect();
    let gdp = w.country(c).econ.m.gdp.max(1.0);
    let gifts: Vec<(u8, f64)> = w.impacts.iter().filter(|x| x.money > 0.0).filter_map(|x| if let EntityRef::Party(k, i) = x.target { (k == c).then_some((i, x.money / gdp)) } else { None }).collect();
    let voters: Vec<[f64; 10]> = (0..backing.len()).map(|i| support::electorate(w.country(c), i)).collect();
    let skills: Vec<f64> = w.country(c).politics.parties.iter().map(|q| government::valid(w, c, q.leader).map_or(0.4, |x| w.person(x).skill(Skill::Speech))).collect();
    let co = w.country_mut(c);
    let views: [Views; 10] = std::array::from_fn(|k| { let (mut v, mut n) = ([0.0; 4], 0.0); for g in co.regions.iter().filter_map(|r| r.groups.get(k)) { for a in 0..4 { v[a] += g.views[a] * g.size; } n += g.size; } v.map(|x| x / f64::max(n, 1e-9)) });
    let ids: Vec<RegionId> = co.regions.iter().map(|r| r.id).collect();
    let shares = support::spread(co);
    let sizes: Vec<f64> = { let all: f64 = co.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum(); co.regions.iter().map(|r| r.groups.iter().map(|g| g.size).sum::<f64>() / all.max(1e-9)).collect() };
    let issues = co.society.issues.clone();
    let p = &mut co.politics;
    let free = p.regime.democratic();
    let lead = government::lead(p);
    let to_vote = p.next_election.map_or(99, |n| n.months_since(date));
    let changes: Vec<(String, f64, f64)> = issues.iter().map(|(k, x)| { let old = p.anchors.insert(format!("issue/{k}"), *x).unwrap_or(*x); (k.trim_start_matches("issue.").to_string(), *x, x - old) }).collect();
    for i in 0..p.parties.len() {
        let governs = p.governing(i as u8);
        let q = &mut p.parties[i];
        if q.dissolved.is_some() { continue; }
        q.taint *= 0.94;
        if q.taint < 0.01 { q.taint = 0.0; }
        if !q.live() { continue; }
        if q.issues.is_empty() { q.issues = platform(q); }
        for x in ISSUES { let n = natural(q, x.0); let v = q.issues.entry(x.0.to_string()).or_insert(n); *v += (n - *v) * 0.02; }
        if Some(i as u8) == lead { for (k, x, d) in &changes { let v = q.issues.entry(k.clone()).or_insert(0.2); *v = (*v - 0.012 * x - 0.4 * d).clamp(0.0, 1.0); } }
        q.buzz *= 0.93;
        q.strain *= 0.97;
        q.courted.iter_mut().for_each(|x| *x *= 0.9);
        q.organisation = (q.organisation + if q.polls > 0.02 || q.seats > 0 { 0.008 + 0.022 * skills[i] + 0.05 * q.funds.min(0.3) } else { -0.012 }).clamp(0.05, 1.0);
        let public = if q.seats > 0 || q.vote > 0.03 { 1.0 } else { 0.4 };
        let aim = q.polls * public + backing[i] * 0.07 * (1.0 - 0.7 * limits);
        let first = q.drivers.is_empty() || q.history.is_empty();
        q.funds = if first && q.founded.is_none() { aim } else { q.funds + (aim - q.funds) * 0.05 };
        for g in gifts.iter().filter(|g| g.0 as usize == i) { q.funds = (q.funds + (g.1 * 400.0).min(0.08) * (1.0 - 0.5 * limits)).min(1.0); }
        for ((r, share), size) in ids.iter().zip(&shares[i]).zip(&sizes) {
            let lift = if *size > 0.0 { ((share / size - 1.25) * 0.012).clamp(0.0, 0.01) * (0.4 + q.organisation) } else { 0.0 };
            match q.local.iter_mut().find(|x| x.0 == *r) { Some(x) => x.1 = (x.1 * 0.975 + lift).min(0.45), None => if lift > 0.002 { q.local.push((*r, lift)); } }
        }
        q.local.retain(|x| x.1 > 0.002);
        if free {
            let hunger = ((q.vote - q.polls) / q.vote.max(0.03)).clamp(0.0, 1.0);
            let base: Views = std::array::from_fn(|a| (0..10).map(|k| voters[i][k] * views[k][a]).sum());
            for a in 0..4 { q.views[a] = (q.views[a] + (base[a] - q.views[a]) * 0.0015 + (u.views[a] - q.views[a]) * 0.004 * hunger).clamp(-1.0, 1.0); }
            if (0..=6).contains(&to_vote) && !governs {
                if let Some(k) = (0..10).max_by(|a, b| (voters[i][*a] * u.groups.iter().find(|g| g.0 as usize == *a).map_or(1.0, |g| 0.4 + g.1)).total_cmp(&(voters[i][*b] * u.groups.iter().find(|g| g.0 as usize == *b).map_or(1.0, |g| 0.4 + g.1))).then(b.cmp(a))) { q.courted[k] = (q.courted[k] + 0.02 + 0.1 * q.funds.min(0.4)).min(0.5); }
                if let Some((k, _)) = issues.iter().max_by(|a, b| { let f = |x: &(String, f64)| x.1 * (0.2 + owned(q, &x.0)); f(a).total_cmp(&f(b)).then(b.0.cmp(&a.0)) }) { let v = q.issues.entry(k.trim_start_matches("issue.").to_string()).or_insert(0.2); *v = (*v + 0.015).min(1.0); }
            }
        }
        for a in 0..4 { q.core[a] += (q.views[a] - q.core[a]) * 0.02; }
        q.history.push(q.polls as f32);
        if q.history.len() > 48 { q.history.remove(0); }
    }
    parties::prune(p);
}
