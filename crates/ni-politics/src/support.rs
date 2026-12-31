use ni_core::prelude::*;

pub const UNDECIDED: f64 = 0.15;
pub const DRIFT: f64 = 0.18;
pub const MOOD: f64 = 2.4;

pub fn blame(p: &Politics, i: usize) -> f64 {
    let co = &p.government.coalition;
    match co.iter().position(|x| *x as usize == i) { Some(0) => 1.0, Some(_) => 0.55, None => if p.parties[i].relation > 0.0 { -0.15 } else { -0.35 } }
}
pub fn pulls(p: &Politics) -> Vec<f64> { p.parties.iter().map(|q| q.appeal + q.drivers.values().sum::<f64>()).collect() }
pub fn extreme(views: &Views) -> f64 { (views.iter().map(|x| x * x).sum::<f64>().sqrt() - 0.8).max(0.0) }
pub fn local(q: &Party, region: RegionId, kind: usize) -> f64 { q.strongholds.iter().find(|s| s.0 == region).map_or(0.0, |s| s.1) + q.local.iter().find(|s| s.0 == region).map_or(0.0, |s| s.1) + q.courted.get(kind).copied().unwrap_or(0.0) }
pub fn idle(approval: f64) -> f64 { (-(1.2 * (approval - 0.5))).exp() }
#[allow(clippy::too_many_arguments)]
pub fn draw(pull: f64, views: &Views, extreme: f64, b: f64, local: f64, voters: &Views, approval: f64, radicalism: f64, fear: f64) -> f64 {
    let d2: f64 = views.iter().zip(voters).map(|(a, b)| (a - b).powi(2)).sum();
    let anger = if b < 0.0 { radicalism * extreme * 2.0 } else { -radicalism * 0.6 };
    let fear = if b > 0.0 { fear * 0.6 } else { 0.0 };
    let u = pull - 1.5 * d2 + MOOD * b * (approval - 0.5) + anger + local + fear;
    u.clamp(-30.0, 30.0).exp()
}
pub fn target(p: &Politics, pulls: &[f64], g: &Group, kind: usize, region: RegionId, out: &mut Vec<f64>) {
    out.clear();
    let mut sum = idle(g.approval);
    for (i, q) in p.parties.iter().enumerate() {
        if !q.live() { out.push(0.0); continue; }
        let e = draw(pulls[i], &q.views, extreme(&q.views), blame(p, i), local(q, region, kind), &g.views, g.approval, g.radicalism, g.fear);
        sum += e;
        out.push(e);
    }
    out.iter_mut().for_each(|x| *x /= sum);
}

pub fn calibrate(c: &mut Country) {
    let want: Vec<(usize, f64)> = c.politics.parties.iter().enumerate().filter(|(_, p)| p.live()).map(|(i, p)| (i, p.polls.max(0.002) * (1.0 - UNDECIDED))).collect();
    fit(c, &want);
    settle(c);
}
pub fn fit(c: &mut Country, want: &[(usize, f64)]) {
    let n = c.politics.parties.len();
    let total: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum();
    if want.is_empty() || total <= 0.0 { return; }
    let mut buf = vec![];
    for _ in 0..60 {
        let pull = pulls(&c.politics);
        let mut got = vec![0.0; n];
        for r in &c.regions { for (k, g) in r.groups.iter().enumerate() { target(&c.politics, &pull, g, k, r.id, &mut buf); for i in 0..n { got[i] += buf[i] * g.size / total; } } }
        let mut worst: f64 = 0.0;
        for (i, x) in want { let e = (x.max(1e-5) / got[*i].max(1e-9)).ln().clamp(-6.0, 6.0); worst = worst.max(e.abs()); c.politics.parties[*i].appeal += e * 0.9; }
        if worst < 0.01 { break; }
    }
}
pub fn settle(c: &mut Country) {
    let pull = pulls(&c.politics);
    let Country { politics, regions, .. } = c;
    for r in regions { for (k, g) in r.groups.iter_mut().enumerate() { let mut buf = std::mem::take(&mut g.party_support); target(politics, &pull, g, k, r.id, &mut buf); g.party_support = buf; } }
}
pub fn cast(c: &Country, g: &Group, at: usize, k: usize, lifts: Option<&[Vec<[f64; 10]>]>) -> Vec<f64> {
    let live = |i: usize, x: f64| if c.politics.parties[i].live() { x } else { 0.0 };
    let n = c.politics.parties.len();
    let was: Vec<f64> = g.party_support.iter().enumerate().take(n).map(|(i, x)| live(i, *x)).collect();
    let Some(l) = lifts else { return was };
    let up: Vec<f64> = was.iter().enumerate().map(|(i, x)| x * l[i].get(at).map_or(0.0, |r| r[k]).exp()).collect();
    let sum = 1.0 - was.iter().sum::<f64>() + up.iter().sum::<f64>();
    up.iter().map(|x| x / sum.max(1e-9)).collect()
}
pub fn national(c: &Country, party: usize) -> f64 { let t = totals(c, |_, _| 1.0); let n: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum(); t.get(party).copied().unwrap_or(0.0) / n.max(1e-9) }

pub fn update(c: &mut Country) {
    let n = c.politics.parties.len();
    let pull = pulls(&c.politics);
    let mut buf = vec![];
    for r in &mut c.regions { for (k, g) in r.groups.iter_mut().enumerate() {
        target(&c.politics, &pull, g, k, r.id, &mut buf);
        g.party_support.resize(n, 0.0);
        for i in 0..n { if c.politics.parties[i].live() { g.party_support[i] += (buf[i] - g.party_support[i]) * DRIFT; } else { g.party_support[i] = 0.0; } }
    } }
    polls(c);
    crate::ballot::trace(c);
}
pub fn polls(c: &mut Country) {
    let sums = totals(c, |_, _| 1.0);
    let all: f64 = sums.iter().sum();
    for (p, s) in c.politics.parties.iter_mut().zip(sums) { p.polls = if all > 0.0 { s / all } else { 0.0 }; }
}
pub fn totals(c: &Country, weight: impl Fn(&Region, usize) -> f64) -> Vec<f64> {
    let mut s = vec![0.0; c.politics.parties.len()];
    for r in &c.regions { for (k, g) in r.groups.iter().enumerate() { let w = g.size * weight(r, k); for (i, x) in g.party_support.iter().enumerate().take(s.len()) { s[i] += w * x; } } }
    s
}
pub fn electorate(c: &Country, party: usize) -> [f64; 10] {
    let mut e = [0.0; 10];
    for r in &c.regions { for (k, g) in r.groups.iter().enumerate().take(10) { e[k] += g.size * g.party_support.get(party).copied().unwrap_or(0.0); } }
    let s: f64 = e.iter().sum();
    if s > 0.0 { e.iter_mut().for_each(|x| *x /= s); }
    e
}
pub fn regional_share(c: &Country, party: usize, region: RegionId) -> f64 {
    let per = |r: &Region| r.groups.iter().map(|g| g.size * g.party_support.get(party).copied().unwrap_or(0.0)).sum::<f64>();
    let all: f64 = c.regions.iter().map(per).sum();
    c.regions.iter().find(|r| r.id == region).map_or(0.0, |r| per(r) / all.max(1e-9))
}

pub fn spread(c: &Country) -> Vec<Vec<f64>> {
    let n = c.politics.parties.len();
    let mut out = vec![vec![0.0; c.regions.len()]; n];
    for (k, r) in c.regions.iter().enumerate() { for g in &r.groups { for (i, x) in g.party_support.iter().enumerate().take(n) { out[i][k] += g.size * x; } } }
    for v in &mut out { let s: f64 = v.iter().sum(); if s > 0.0 { v.iter_mut().for_each(|x| *x /= s); } }
    out
}

pub fn approval(c: &Country) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.size * g.approval; n += g.size; }
    if n > 0.0 { s / n } else { c.politics.approval }
}
pub fn update_approval(c: &mut Country) {
    c.politics.approval = approval(c).clamp(0.0, 1.0);
    let gone = c.why.struck("approval");
    c.why.add("approval", "why.passed", None, -gone);
}
