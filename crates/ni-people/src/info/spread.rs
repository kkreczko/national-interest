use super::{book::*, facts::*};
use crate::make::clamp01;
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub const BUDGET: f64 = 0.85;
const HABIT: f64 = 1.0 / 48.0;
const MEDIA_USE: Tally = [0.9, 0.95, 0.85, 0.95, 0.9, 1.0, 0.9, 0.45, 1.25, 0.8];

#[derive(Clone, Copy, Default)]
pub struct Push { pub media: f64, pub social: f64 }
pub type Pushes = BTreeMap<(u32, CountryId), Push>;

fn lean(k: &Kind, v: &Views) -> f64 { if k.length > 0.0 { (k.axes.iter().zip(v).map(|(a, b)| a * b).sum::<f64>() / k.length * 1.5).clamp(-1.0, 1.0) } else { 0.0 } }

pub fn side(k: &Kind, n: &Narrative, c: CountryId) -> f64 { if n.home == c && !(k.tell && n.origin == E::Country(c)) { k.side } else if k.tell && n.origin == E::Country(c) { 1.0 } else { 0.0 } }

pub fn lived(w: &World, k: &Kind, n: &Narrative, c: CountryId, h: &Here) -> f64 {
    if k.tell { return n.against.and_then(|a| w.info.find(a)).map_or(0.2, |t| clamp01((1.0 - t.truth) * 0.8 * (0.4 + h.trust))); }
    if n.home == c { return whole(&h.facts, &k.when); }
    match n.subject {
        E::Country(x) if x == c => 0.0,
        E::Country(x) if matches!(k.subject.as_str(), "foe" | "ally" | "rival" | "culprit") => clamp01(0.3 - w.diplomacy.score(c, x) / 110.0) * (0.35 + 0.65 * n.truth),
        E::Country(_) if k.subject == "government" => 0.35 * n.truth,
        _ => whole(&h.facts, &k.when),
    }
}

pub fn carry(v: &Voice, k: &Kind, n: &Narrative, s: f64, lived: f64, h: &Here) -> f64 {
    let favour = s * v.slant;
    let paid: f64 = v.paid.iter().map(|(x, z)| if n.origin == E::Country(*x) { *z } else if n.subject == E::Country(*x) && k.toward < 0.0 { -z } else { 0.0 }).sum();
    let bound = if s < 0.0 { (1.0 - v.independence) * (1.0 - h.press) + if v.state { 0.6 * h.state } else { 0.0 } } else { 0.0 };
    let x = 0.22 + 0.32 * favour + 0.2 * lean(k, &v.views) + 0.55 * k.heat * (0.55 - v.quality) + 0.45 * (lived - 0.25) + 0.8 * v.quality * (n.truth - 0.45) + 0.45 * paid;
    clamp01(x) * (1.0 - clamp01(bound)) * (1.0 - v.muted)
}

pub fn resonance(k: &Kind, h: &Here, g: usize, s: f64, lived: f64, claim: f64) -> f64 {
    let a = lean(k, &h.views[g]);
    let stance = (s * (h.approval[g] - 0.47) * 2.2).clamp(-1.0, 1.0);
    let doubt = (1.0 - h.trust) * (1.0 - 0.45 * h.education) * (1.0 - 0.5 * h.literacy) + 0.6 * h.split;
    let ready = (0.25 + 0.5 * a + 0.5 * stance + 0.6 * h.radical[g]).max(0.0);
    (k.groups[g] * (0.05 + 0.95 * lived + 0.75 * claim * doubt * doubt * ready) * (1.0 + 0.45 * a) * (1.0 + 0.45 * stance)).clamp(0.01, 1.4)
}

pub fn filter(w: &World, c: CountryId) -> f64 { w.info.land(c).map_or(0.0, |l| clamp01(l.block.max(banned(w, c)) * (1.0 - l.bypass))) }

pub fn step(w: &mut World, ctx: &Ctx, here: &[Here], push: &Pushes) {
    let b = book(ctx.data);
    let mut at: Vec<Vec<(usize, usize)>> = vec![vec![]; here.len()];
    for (i, n) in w.info.list.iter().enumerate() { for (j, s) in n.spots.iter().enumerate() { if s.country.i() < at.len() { at[s.country.i()].push((i, j)); } } }
    let abroad: Vec<Vec<f64>> = w.info.list.par_iter().map(|n| n.spots.iter().map(|s| inflow(w, b, n, s.country)).collect()).collect();
    let world: &World = w;
    let next: Vec<Vec<Spot>> = at.par_iter().enumerate().map(|(c, list)| if list.is_empty() { vec![] } else { town(world, b, ctx.data, CountryId(c as u16), &here[c], list, &abroad, push) }).collect();
    for (list, spots) in at.iter().zip(next) { for ((i, j), s) in list.iter().zip(spots) { w.info.list[*i].spots[*j] = s; } }
}

pub fn forecast(k: &Kind, h: &Here, s: f64, fit: f64, truth: f64, claim: f64, p: Push, months: i32) -> f64 {
    let mean = |f: &dyn Fn(usize) -> f64| (0..10).map(|g| h.size[g] * f(g)).sum::<f64>();
    let lie = (1.0 - truth).powi(2);
    let debunk = clamp01(h.check * lie * 1.3);
    let r = mean(&|g| resonance(k, h, g, s, fit, claim)) * (1.0 - 0.8 * debunk);
    let net = clamp01(h.digital);
    let mut x: f64 = 0.012;
    for _ in 0..months.clamp(1, 36) {
        let flow = 0.03 + (0.42 * net * (0.35 + 0.65 * k.heat) + 0.26) * x + p.media * 0.8 + p.social * net;
        x = clamp01(x + r * flow * 0.8 * (1.0 - x / BUDGET) - x / k.life * (1.3 + 2.2 * debunk) * (1.55 - 0.85 * fit));
    }
    x
}

fn inflow(w: &World, b: &Book, n: &Narrative, c: CountryId) -> f64 {
    let k = b.kind(&n.kind);
    if k.travels <= 0.0 || n.spots.len() < 2 { return 0.0; }
    let kin = |x: CountryId| w.country(c).society.refuge.hosted.iter().find(|y| y.0 == x).map_or(0.0, |y| (y.1 / w.country(c).population().max(1e-9) * 8.0).min(0.4));
    clamp01(n.spots.iter().filter(|s| s.country != c).map(|s| s.reach * (w.info.near.get(c.i()).into_iter().flatten().find(|x| x.0 == s.country).map_or(0.0, |x| x.1) + kin(s.country))).sum::<f64>() * k.travels)
}

struct Row { r: Tally, flow: Tally, fall: Tally }

fn town(w: &World, b: &Book, d: &GameData, c: CountryId, h: &Here, list: &[(usize, usize)], abroad: &[Vec<f64>], push: &Pushes) -> Vec<Spot> {
    let all = &w.info.list;
    let shut = filter(w, c);
    let rules = crate::make::policy(w, d, c, "platform_rules");
    let reach: f64 = h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9);
    let mut sum = [0.0; 10];
    for (i, j) in list { for (x, y) in sum.iter_mut().zip(all[*i].spots[*j].belief) { *x += y; } }
    let mut want = [0.0; 10];
    let rows: Vec<Row> = list.iter().map(|(i, j)| {
        let (n, s) = (&all[*i], &all[*i].spots[*j]);
        let k = b.kind(&n.kind);
        let sd = side(k, n, c);
        let fit = lived(w, k, n, c, h);
        let news: f64 = h.voices.iter().map(|v| v.reach * carry(v, k, n, sd, fit, h)).sum::<f64>() / reach;
        let p = push.get(&(n.id, c)).copied().unwrap_or_default();
        let lie = (1.0 - n.truth).powi(2);
        let debunk = clamp01(h.check * lie * 1.3);
        let block = if sd > 0.0 { 0.35 * shut } else { shut };
        let stale = 1.0 / (1.0 + (w.date.months_since(n.fed.max(s.since)).max(0) as f64 / (5.0 * k.life)).powi(2));
        let caught = if s.exposed.is_some() { 0.3 } else { 1.0 };
        let against: Vec<&Spot> = list.iter().filter(|(x, _)| all[*x].against == Some(n.id)).map(|(x, y)| &all[*x].spots[*y]).collect();
        let mean: f64 = (0..10).map(|g| h.size[g] * s.belief[g]).sum();
        let mut row = Row { r: [0.0; 10], flow: [0.0; 10], fall: [0.0; 10] };
        for g in 0..10 {
            let (x, tired) = (s.belief[g], s.tired[g]);
            let net = clamp01(h.digital * YOUTH[g]) * (1.0 - block);
            let viral = net * (0.35 + 0.65 * k.heat) * (1.0 - 0.45 * rules * lie) * (0.6 * x + 0.4 * mean) * 0.42;
            let word = (0.55 * x + 0.45 * mean) * 0.26;
            let print = MEDIA_USE[g] * (1.0 - 0.3 * net);
            let flow = 0.09 * print * news + viral + word + p.media * print + p.social * net + 0.1 * s.abroad.max(abroad[*i][*j]);
            let deny: f64 = against.iter().map(|z| z.belief[g]).sum();
            row.r[g] = resonance(k, h, g, sd, fit, n.claim) * (1.0 - 0.8 * tired) * stale * (1.0 - 0.8 * debunk) * caught * (1.0 - 0.6 * deny.min(1.0)) * (1.0 + 1.6 * s.freed);
            row.flow[g] = flow;
            let crowd = (sum[g] - x).max(0.0) / BUDGET;
            row.fall[g] = (x / k.life * (1.0 + 1.4 * tired + 0.8 * crowd + 2.2 * debunk + 2.0 * deny + if s.exposed.is_some() { 1.5 } else { 0.0 }) * (1.55 - 0.85 * fit)).min(x);
            want[g] += row.r[g] * row.flow[g];
        }
        row
    }).collect();
    let share: Tally = std::array::from_fn(|g| { let left = (BUDGET - sum[g]).max(0.0); if want[g] > 0.0 { left / BUDGET * (1.0 - (-want[g] * 1.4).exp()) / want[g] * BUDGET } else { 0.0 } });
    list.iter().zip(rows).map(|((i, j), row)| {
        let n = &all[*i];
        let k = b.kind(&n.kind);
        let mut s = n.spots[*j].clone();
        let fit = lived(w, k, n, c, h);
        for g in 0..10 {
            let gain = row.r[g] * row.flow[g] * share[g];
            s.belief[g] = clamp01(s.belief[g] + gain - row.fall[g]);
            s.tired[g] = clamp01(s.tired[g] + s.belief[g] * 0.07 * (1.0 - 0.5 * fit) - 0.025 * s.tired[g]);
        }
        s.before = s.reach;
        s.reach = (0..10).map(|g| h.size[g] * s.belief[g]).sum();
        s.peak = s.peak.max(s.reach);
        s.lived = fit;
        s.abroad = abroad[*i][*j];
        s.freed *= 0.86;
        s
    }).collect()
}

fn fold(a: &mut Sway, b: &Sway, k: f64) {
    for (x, y) in a.views.iter_mut().flatten().zip(b.views.iter().flatten()) { *x += y * k; }
    for (x, y) in a.feel.iter_mut().flatten().zip(b.feel.iter().flatten()) { *x += y * k; }
    for (x, y) in a.whole.iter_mut().zip(b.whole) { *x += y * k; }
    for (c, y) in &b.toward { *a.toward.entry(*c).or_default() += y * k; }
}

pub fn feel_there(k: &Kind, n: &Narrative, c: CountryId, f: usize) -> f64 {
    if n.home == c || k.tell { return k.feel[f]; }
    let here = matches!(k.subject.as_str(), "institution" | "newcomers" | "faith" | "banks");
    match Feel::ALL[f] {
        Feel::Approval | Feel::Trust | Feel::Protest | Feel::Radicalism if !here => 0.0,
        Feel::WarSupport if !matches!(k.subject.as_str(), "foe") => 0.0,
        _ => 0.6 * k.feel[f],
    }
}

pub fn publish(w: &mut World, ctx: &Ctx, here: &[Here], settle: bool) {
    let b = book(ctx.data);
    let mut gross: Vec<Sway> = vec![Sway::default(); here.len()];
    for n in &w.info.list {
        let k = b.kind(&n.kind);
        for s in &n.spots {
            let Some(o) = gross.get_mut(s.country.i()) else { continue };
            let h = &here[s.country.i()];
            for g in 0..10 {
                let x = s.belief[g];
                for f in 0..9 { let v = feel_there(k, n, s.country, f) * x; o.feel[f][g] += v; }
                for a in 0..4 { o.views[g][a] += k.axes[a] * x; }
            }
            if let E::Country(t) = n.subject { if t != s.country && k.toward != 0.0 { *o.toward.entry(t).or_default() += k.toward * s.reach; } }
            let weight: f64 = (0..10).map(|g| feel_there(k, n, s.country, 0) * s.belief[g] * h.size[g]).sum();
            if weight.abs() > 0.002 { o.causes.push((n.cause, weight)); }
        }
    }
    for (c, (o, h)) in gross.iter_mut().zip(here).enumerate() {
        let l = &w.info.lands[c];
        let hard = l.block.max(l.silenced).max(l.shutdowns.iter().map(|s| s.1).fold(0.0, f64::max) * 0.8) + 0.3 * l.revoked.iter().map(|x| x.1).sum::<f64>().min(1.0);
        let seen = hard * (0.4 + 0.6 * h.education) * (0.5 + 0.5 * h.press.max(h.digital));
        for g in 0..10 {
            let young = YOUTH[g].min(1.3);
            o.feel[Feel::Trust as usize][g] -= 0.10 * seen;
            o.feel[Feel::Approval as usize][g] -= 0.045 * seen * young;
            o.feel[Feel::Protest as usize][g] += 0.05 * seen * young;
            o.feel[Feel::Fear as usize][g] += 0.06 * l.silenced;
        }
        for f in 0..9 { o.whole[f] = (0..10).map(|g| o.feel[f][g] * h.size[g]).sum(); }
        o.causes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
        o.causes.truncate(4);
    }
    for (l, o) in w.info.lands.iter_mut().zip(gross) {
        if settle { l.usual = o.clone(); l.usual.causes.clear(); } else {
            let mut gap = o.clone();
            fold(&mut gap, &l.usual, -1.0);
            fold(&mut l.usual, &gap, HABIT);
            l.usual.toward.retain(|_, x| x.abs() > 1e-4);
        }
        let mut net = o;
        fold(&mut net, &l.usual, -1.0);
        l.sway = net;
        l.sway.toward.retain(|_, x| x.abs() > 1e-4);
    }
}
