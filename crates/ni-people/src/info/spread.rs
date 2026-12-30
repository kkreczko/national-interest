use crate::rules::{Rules, rules};
use super::{book::*, facts::*};
use crate::make::clamp01;
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;



#[derive(Clone, Copy, Default)]
pub struct Push { pub media: f64, pub social: f64 }
pub type Pushes = BTreeMap<(u32, CountryId), Push>;

fn lean(k: &Kind, v: &Views, rs: &'static Rules) -> f64 { let rule = &rs.spread; if k.length > 0.0 { (k.axes.iter().zip(v).map(|(a, b)| a * b).sum::<f64>() / k.length * rule.lean).clamp(-1.0, 1.0) } else { 0.0 } }

pub fn side(k: &Kind, n: &Narrative, c: CountryId) -> f64 { if n.home == c && !(k.tell && n.origin == E::Country(c)) { k.side } else if k.tell && n.origin == E::Country(c) { 1.0 } else { 0.0 } }

pub fn lived(w: &World, k: &Kind, n: &Narrative, c: CountryId, h: &Here, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    if k.tell { return n.against.and_then(|a| w.info.find(a)).map_or(rule.rebuttal_none, |t| clamp01((1.0 - t.truth) * rule.rebuttal[0] * (rule.rebuttal[1] + h.trust))); }
    if n.home == c { return whole(&h.facts, &k.when); }
    match n.subject {
        E::Country(x) if x == c => 0.0,
        E::Country(x) if matches!(k.subject.as_str(), "foe" | "ally" | "rival" | "culprit") => clamp01(rule.lived_state[0] - w.diplomacy.score(c, x) / rule.lived_state[1]) * (rule.lived_state[2] + rule.lived_state[3] * n.truth),
        E::Country(_) if k.subject == "government" => rule.lived_government * n.truth,
        _ => whole(&h.facts, &k.when),
    }
}

pub fn carry(v: &Voice, k: &Kind, n: &Narrative, s: f64, lived: f64, h: &Here, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    let favour = s * v.slant;
    let paid: f64 = v.paid.iter().map(|(x, z)| if n.origin == E::Country(*x) { *z } else if n.subject == E::Country(*x) && k.toward < 0.0 { -z } else { 0.0 }).sum();
    let bound = if s < 0.0 { (1.0 - v.independence) * (1.0 - h.press) + if v.state { rule.muzzle_state * h.state } else { 0.0 } } else { 0.0 };
    let x = rule.carry[0] + rule.carry[1] * favour + rule.carry[2] * lean(k, &v.views, rs) + rule.carry[3] * k.heat * (rule.carry[4] - v.quality) + rule.carry[5] * (lived - rule.carry[6]) + rule.carry[7] * v.quality * (n.truth - rule.carry[8]) + rule.carry[9] * paid;
    clamp01(x) * (1.0 - clamp01(bound)) * (1.0 - v.muted)
}

pub fn resonance(k: &Kind, h: &Here, g: usize, s: f64, lived: f64, claim: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    let a = lean(k, &h.views[g], rs);
    let stance = (s * (h.approval[g] - rule.stance[0]) * rule.stance[1]).clamp(-1.0, 1.0);
    let doubt = (1.0 - h.trust) * (1.0 - rule.doubt[0] * h.education) * (1.0 - rule.doubt[1] * h.literacy) + rule.doubt[2] * h.split;
    let ready = (rule.ready[0] + rule.ready[1] * a + rule.ready[2] * stance + rule.ready[3] * h.radical[g]).max(0.0);
    (k.groups[g] * (rule.resonance[0] + rule.resonance[1] * lived + rule.resonance[2] * claim * doubt * doubt * ready) * (1.0 + rule.resonance[3] * a) * (1.0 + rule.resonance[4] * stance)).clamp(rule.resonance[5], rule.resonance[6])
}

pub fn filter(w: &World, c: CountryId, rs: &'static Rules) -> f64 { w.info.land(c).map_or(0.0, |l| clamp01(l.block.max(banned(w, c, rs)) * (1.0 - l.bypass))) }

pub fn step(w: &mut World, ctx: &Ctx, here: &[Here], push: &Pushes) {
    let rs = rules(ctx.data);
    let b = book(ctx.data);
    let mut at: Vec<Vec<(usize, usize)>> = vec![vec![]; here.len()];
    for (i, n) in w.info.list.iter().enumerate() { for (j, s) in n.spots.iter().enumerate() { if s.country.i() < at.len() { at[s.country.i()].push((i, j)); } } }
    let abroad: Vec<Vec<f64>> = w.info.list.par_iter().map(|n| n.spots.iter().map(|s| inflow(w, b, n, s.country, rs)).collect()).collect();
    let world: &World = w;
    let next: Vec<Vec<Spot>> = at.par_iter().enumerate().map(|(c, list)| if list.is_empty() { vec![] } else { town(world, b, ctx.data, CountryId(c as u16), &here[c], list, &abroad, push) }).collect();
    for (list, spots) in at.iter().zip(next) { for ((i, j), s) in list.iter().zip(spots) { w.info.list[*i].spots[*j] = s; } }
}

pub fn forecast(k: &Kind, h: &Here, s: f64, fit: f64, truth: f64, claim: f64, p: Push, months: i32, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    let mean = |f: &dyn Fn(usize) -> f64| (0..10).map(|g| h.size[g] * f(g)).sum::<f64>();
    let lie = (1.0 - truth).powi(rule.lie_power);
    let debunk = clamp01(h.check * lie * rule.debunk);
    let r = mean(&|g| resonance(k, h, g, s, fit, claim, rs)) * (1.0 - rule.debunk_hold * debunk);
    let net = clamp01(h.digital);
    let mut x: f64 = rule.start;
    for _ in 0..months.clamp(1, rule.forecast_most) {
        let flow = rule.flow_base + (rule.viral[0] * net * (rule.viral[1] + rule.viral[2] * k.heat) + rule.word) * x + p.media * rule.flow_media + p.social * net;
        x = clamp01(x + r * flow * rule.flow_part * (1.0 - x / rule.budget) - x / k.life * (rule.fade[0] + rule.fade[1] * debunk) * (rule.fade[2] - rule.fade[3] * fit));
    }
    x
}

fn inflow(w: &World, b: &Book, n: &Narrative, c: CountryId, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    let k = b.kind(&n.kind);
    if k.travels <= 0.0 || n.spots.len() < 2 { return 0.0; }
    let kin = |x: CountryId| w.country(c).society.refuge.hosted.iter().find(|y| y.0 == x).map_or(0.0, |y| (y.1 / w.country(c).population().max(1e-9) * rule.kin[0]).min(rule.kin[1]));
    clamp01(n.spots.iter().filter(|s| s.country != c).map(|s| s.reach * (w.info.near.get(c.i()).into_iter().flatten().find(|x| x.0 == s.country).map_or(0.0, |x| x.1) + kin(s.country))).sum::<f64>() * k.travels)
}

struct Row { r: Tally, flow: Tally, fall: Tally }

fn town(w: &World, b: &Book, d: &GameData, c: CountryId, h: &Here, list: &[(usize, usize)], abroad: &[Vec<f64>], push: &Pushes) -> Vec<Spot> {
    let rs = rules(d);
    let rule = &rs.spread;
    let all = &w.info.list;
    let shut = filter(w, c, rs);
    let tamed = crate::make::policy(w, d, c, "platform_rules");
    let reach: f64 = h.voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9);
    let mut sum = [0.0; 10];
    for (i, j) in list { for (x, y) in sum.iter_mut().zip(all[*i].spots[*j].belief) { *x += y; } }
    let mut want = [0.0; 10];
    let rows: Vec<Row> = list.iter().map(|(i, j)| {
        let (n, s) = (&all[*i], &all[*i].spots[*j]);
        let k = b.kind(&n.kind);
        let sd = side(k, n, c);
        let fit = lived(w, k, n, c, h, rs);
        let news: f64 = h.voices.iter().map(|v| v.reach * carry(v, k, n, sd, fit, h, rs)).sum::<f64>() / reach;
        let p = push.get(&(n.id, c)).copied().unwrap_or_default();
        let lie = (1.0 - n.truth).powi(rule.lie_power);
        let debunk = clamp01(h.check * lie * rule.debunk);
        let block = if sd > 0.0 { rule.block_friendly * shut } else { shut };
        let stale = 1.0 / (1.0 + (w.date.months_since(n.fed.max(s.since)).max(0) as f64 / (rule.stale * k.life)).powi(rule.stale_power));
        let caught = if s.exposed.is_some() { rule.caught } else { 1.0 };
        let against: Vec<&Spot> = list.iter().filter(|(x, _)| all[*x].against == Some(n.id)).map(|(x, y)| &all[*x].spots[*y]).collect();
        let mean: f64 = (0..10).map(|g| h.size[g] * s.belief[g]).sum();
        let mut row = Row { r: [0.0; 10], flow: [0.0; 10], fall: [0.0; 10] };
        for g in 0..10 {
            let (x, tired) = (s.belief[g], s.tired[g]);
            let net = clamp01(h.digital * rs.facts.youth[g]) * (1.0 - block);
            let viral = net * (rule.viral[1] + rule.viral[2] * k.heat) * (1.0 - rule.rules * tamed * lie) * (rule.mix[0] * x + rule.mix[1] * mean) * rule.viral[0];
            let word = (rule.word_mix[0] * x + rule.word_mix[1] * mean) * rule.word;
            let print = rule.media_use[g] * (1.0 - rule.print_net * net);
            let flow = rule.print * print * news + viral + word + p.media * print + p.social * net + rule.abroad * s.abroad.max(abroad[*i][*j]);
            let deny: f64 = against.iter().map(|z| z.belief[g]).sum();
            row.r[g] = resonance(k, h, g, sd, fit, n.claim, rs) * (1.0 - rule.hold[0] * tired) * stale * (1.0 - rule.debunk_hold * debunk) * caught * (1.0 - rule.hold[1] * deny.min(1.0)) * (1.0 + rule.hold[2] * s.freed);
            row.flow[g] = flow;
            let crowd = (sum[g] - x).max(0.0) / rule.budget;
            row.fall[g] = (x / k.life * (1.0 + rule.fall[0] * tired + rule.fall[1] * crowd + rule.fade[1] * debunk + rule.fall[2] * deny + if s.exposed.is_some() { rule.fall[3] } else { 0.0 }) * (rule.fade[2] - rule.fade[3] * fit)).min(x);
            want[g] += row.r[g] * row.flow[g];
        }
        row
    }).collect();
    let share: Tally = std::array::from_fn(|g| { let left = (rule.budget - sum[g]).max(0.0); if want[g] > 0.0 { left / rule.budget * (1.0 - (-want[g] * rule.want).exp()) / want[g] * rule.budget } else { 0.0 } });
    list.iter().zip(rows).map(|((i, j), row)| {
        let n = &all[*i];
        let k = b.kind(&n.kind);
        let mut s = n.spots[*j].clone();
        let fit = lived(w, k, n, c, h, rs);
        for g in 0..10 {
            let gain = row.r[g] * row.flow[g] * share[g];
            s.belief[g] = clamp01(s.belief[g] + gain - row.fall[g]);
            s.tired[g] = clamp01(s.tired[g] + s.belief[g] * rule.tired[0] * (1.0 - rule.tired[1] * fit) - rule.tired[2] * s.tired[g]);
        }
        s.before = s.reach;
        s.reach = (0..10).map(|g| h.size[g] * s.belief[g]).sum();
        s.peak = s.peak.max(s.reach);
        s.lived = fit;
        s.abroad = abroad[*i][*j];
        s.freed *= rule.freed_keep;
        s
    }).collect()
}

fn fold(a: &mut Sway, b: &Sway, k: f64) {
    for (x, y) in a.views.iter_mut().flatten().zip(b.views.iter().flatten()) { *x += y * k; }
    for (x, y) in a.feel.iter_mut().flatten().zip(b.feel.iter().flatten()) { *x += y * k; }
    for (x, y) in a.whole.iter_mut().zip(b.whole) { *x += y * k; }
    for (c, y) in &b.toward { *a.toward.entry(*c).or_default() += y * k; }
}

pub fn feel_there(k: &Kind, n: &Narrative, c: CountryId, f: usize, rs: &'static Rules) -> f64 {
    let rule = &rs.spread;
    if n.home == c || k.tell { return k.feel[f]; }
    let here = matches!(k.subject.as_str(), "institution" | "newcomers" | "faith" | "banks");
    match Feel::ALL[f] {
        Feel::Approval | Feel::Trust | Feel::Protest | Feel::Radicalism if !here => 0.0,
        Feel::WarSupport if !matches!(k.subject.as_str(), "foe") => 0.0,
        _ => rule.feel_abroad * k.feel[f],
    }
}

pub fn publish(w: &mut World, ctx: &Ctx, here: &[Here], settle: bool) {
    let rs = rules(ctx.data);
    let rule = &rs.spread;
    let b = book(ctx.data);
    let mut gross: Vec<Sway> = vec![Sway::default(); here.len()];
    for n in &w.info.list {
        let k = b.kind(&n.kind);
        for s in &n.spots {
            let Some(o) = gross.get_mut(s.country.i()) else { continue };
            let h = &here[s.country.i()];
            for g in 0..10 {
                let x = s.belief[g];
                for f in 0..9 { let v = feel_there(k, n, s.country, f, rs) * x; o.feel[f][g] += v; }
                for a in 0..4 { o.views[g][a] += k.axes[a] * x; }
            }
            if let E::Country(t) = n.subject { if t != s.country && k.toward != 0.0 { *o.toward.entry(t).or_default() += k.toward * s.reach; } }
            let weight: f64 = (0..10).map(|g| feel_there(k, n, s.country, 0, rs) * s.belief[g] * h.size[g]).sum();
            if weight.abs() > rule.cause_least { o.causes.push((n.cause, weight)); }
        }
    }
    for (c, (o, h)) in gross.iter_mut().zip(here).enumerate() {
        let l = &w.info.lands[c];
        let hard = l.block.max(l.silenced).max(l.shutdowns.iter().map(|s| s.1).fold(0.0, f64::max) * rule.grip[0]) + rule.grip[1] * l.revoked.iter().map(|x| x.1).sum::<f64>().min(1.0);
        let seen = hard * (rule.seen[0] + rule.seen[1] * h.education) * (rule.seen[2] + rule.seen[3] * h.press.max(h.digital));
        for g in 0..10 {
            let young = rs.facts.youth[g].min(rule.young_most);
            o.feel[Feel::Trust as usize][g] -= rule.grip_trust * seen;
            o.feel[Feel::Approval as usize][g] -= rule.grip_approval * seen * young;
            o.feel[Feel::Protest as usize][g] += rule.grip_protest * seen * young;
            o.feel[Feel::Fear as usize][g] += rule.grip_fear * l.silenced;
        }
        for f in 0..9 { o.whole[f] = (0..10).map(|g| o.feel[f][g] * h.size[g]).sum(); }
        o.causes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
        o.causes.truncate(rule.causes);
    }
    for (l, o) in w.info.lands.iter_mut().zip(gross) {
        if settle { l.usual = o.clone(); l.usual.causes.clear(); } else {
            let mut gap = o.clone();
            fold(&mut gap, &l.usual, -1.0);
            fold(&mut l.usual, &gap, 1.0 / rule.habit_months);
            l.usual.toward.retain(|_, x| x.abs() > rule.toward_least);
        }
        let mut net = o;
        fold(&mut net, &l.usual, -1.0);
        l.sway = net;
        l.sway.toward.retain(|_, x| x.abs() > rule.toward_least);
    }
}
