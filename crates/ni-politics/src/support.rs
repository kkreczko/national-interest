use ni_core::prelude::*;

const UNDECIDED: f64 = 0.15;
const DRIFT: f64 = 0.18;

fn blame(p: &Politics, i: usize) -> f64 {
    let co = &p.government.coalition;
    match co.iter().position(|x| *x as usize == i) { Some(0) => 1.0, Some(_) => 0.55, None => if p.parties[i].relation > 0.0 { -0.15 } else { -0.35 } }
}
pub fn target(p: &Politics, g: &Group, region: RegionId, out: &mut Vec<f64>) {
    out.clear();
    let mood = g.approval - 0.5;
    let mut sum = (-(1.2 * mood)).exp();
    for (i, q) in p.parties.iter().enumerate() {
        if q.banned { out.push(0.0); continue; }
        let d2: f64 = q.views.iter().zip(g.views).map(|(a, b)| (a - b).powi(2)).sum();
        let extreme = (q.views.iter().map(|x| x * x).sum::<f64>().sqrt() - 0.8).max(0.0);
        let b = blame(p, i);
        let anger = if b < 0.0 { g.radicalism * extreme * 2.0 } else { -g.radicalism * 0.6 };
        let local = q.strongholds.iter().find(|s| s.0 == region).map_or(0.0, |s| s.1);
        let fear = if b > 0.0 { g.fear * 0.6 } else { 0.0 };
        let u = q.appeal - 1.5 * d2 + 2.4 * b * mood + anger + local + fear + 0.5 * (q.funds - q.polls).clamp(-0.3, 0.3);
        let e = u.clamp(-30.0, 30.0).exp();
        sum += e;
        out.push(e);
    }
    out.iter_mut().for_each(|x| *x /= sum);
}

pub fn calibrate(c: &mut Country) {
    let n = c.politics.parties.len();
    let total: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum();
    if n == 0 || total <= 0.0 { return; }
    let want: Vec<f64> = c.politics.parties.iter().map(|p| p.polls.max(0.002) * (1.0 - UNDECIDED)).collect();
    let mut buf = vec![];
    for _ in 0..60 {
        let mut got = vec![0.0; n];
        for r in &c.regions { for g in &r.groups { target(&c.politics, g, r.id, &mut buf); for i in 0..n { got[i] += buf[i] * g.size / total; } } }
        let mut worst: f64 = 0.0;
        for i in 0..n { let e = (want[i] / got[i].max(1e-9)).ln(); worst = worst.max(e.abs()); c.politics.parties[i].appeal += e * 0.9; }
        if worst < 0.01 { break; }
    }
    for ri in 0..c.regions.len() { for gi in 0..c.regions[ri].groups.len() {
        target(&c.politics, &c.regions[ri].groups[gi], c.regions[ri].id, &mut buf);
        c.regions[ri].groups[gi].party_support.clone_from(&buf);
    } }
}

pub fn update(c: &mut Country) {
    let n = c.politics.parties.len();
    let mut buf = vec![];
    for r in &mut c.regions { for g in &mut r.groups {
        target(&c.politics, g, r.id, &mut buf);
        g.party_support.resize(n, 0.0);
        for i in 0..n { g.party_support[i] += (buf[i] - g.party_support[i]) * DRIFT; }
    } }
    polls(c);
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

pub fn approval(c: &Country) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.size * g.approval; n += g.size; }
    if n > 0.0 { s / n } else { c.politics.approval }
}
pub fn update_approval(c: &mut Country) { c.politics.approval = approval(c).clamp(0.0, 1.0); }
