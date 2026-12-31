use crate::{P, demography, faith, migrate};
use ni_core::prelude::*;

const YOUNG: [f64; AGE_BANDS] = [1.0, 1.0, 1.0, 1.2, 1.5, 1.5, 1.4, 1.3, 1.1, 1.0, 0.9, 0.8, 0.7, 0.5, 0.4, 0.3, 0.2];

fn alien(r: &Region, all: &Flock) -> f64 { r.pop.faith.share.iter().zip(all).map(|(a, b)| (a - b).max(0.0)).sum::<f64>().clamp(0.0, 1.0) }

fn flight(w: &mut World, ch: &Change) -> f64 {
    if ch.ended { return 0.0; }
    let base = match ch.basis { Basis::Conquest => 0.055, Basis::Declaration => 0.03, Basis::Treaty => 0.014, Basis::Consent => 0.004, Basis::Plebiscite => 0.007 };
    let new = faith::flock(w.country(ch.to));
    let mut wave = [[0.0; 3]; AGE_BANDS];
    for m in &ch.moved {
        let r = &mut w.country_mut(ch.to).regions[m.now];
        let odd = if ch.founded { 0.0 } else { alien(r, &new) };
        let k = (base * (1.0 + 1.5 * odd + 2.0 * r.damage + r.unrest)).min(0.3);
        let before = r.pop.total();
        for (i, a) in r.pop.ages.iter_mut().enumerate() { for e in 0..3 { let x = a[e] * (k * YOUNG[i] * [0.8, 1.0, 1.35][e]).min(0.5); a[e] -= x; wave[i][e] += x; } }
        let left = r.pop.total() / before.max(1e-9);
        for g in &mut r.groups { g.size *= left; }
    }
    let c = w.country_mut(ch.from);
    let all = c.population().max(1e-9);
    let n: f64 = wave.iter().flatten().sum();
    let near: Vec<f64> = c.regions.iter().map(|r| r.pop.total() * (1.0 - r.damage) * if r.id == c.capital { 1.6 } else { 1.0 }).collect();
    let sum = near.iter().sum::<f64>().max(1e-9);
    for (r, x) in c.regions.iter_mut().zip(&near) {
        let before = r.pop.total();
        for (i, a) in r.pop.ages.iter_mut().enumerate() { for e in 0..3 { a[e] += wave[i][e] * x / sum; } }
        let up = r.pop.total() / before.max(1e-9);
        for g in &mut r.groups { g.size *= up; }
        r.pop.migration_y += n * x / sum;
    }
    c.society.migration += n;
    c.society.cohesion = (c.society.cohesion - 0.3 * n / all).max(0.05);
    n
}

fn blend(b: &mut Society, a: &Society, k: f64) {
    let mix = |x: &mut f64, y: f64| *x += (y - *x) * k;
    for (x, y) in [(&mut b.mood, a.mood), (&mut b.trust, a.trust), (&mut b.education, a.education), (&mut b.health, a.health), (&mut b.crime, a.crime), (&mut b.foreign_born, a.foreign_born), (&mut b.strikes, a.strikes), (&mut b.birth_k, a.birth_k), (&mut b.death_k, a.death_k)] { mix(x, y); }
    for (x, y) in b.graduates.iter_mut().zip(a.graduates) { mix(x, y); }
    for (x, y) in [(&mut b.ills.addiction, a.ills.addiction), (&mut b.ills.resistance, a.ills.resistance), (&mut b.ills.elder, a.ills.elder)] { mix(x, y); }
    for (x, y) in b.ills.body.now.iter_mut().chain(&mut b.ills.body.late).chain(&mut b.ills.body.mind).chain(&mut b.ills.body.facts).zip(a.ills.body.now.iter().chain(&a.ills.body.late).chain(&a.ills.body.mind).chain(&a.ills.body.facts)) { mix(x, *y); }
    for (x, y) in b.ills.body.rates.iter_mut().zip(&a.ills.body.rates) { for (p, q) in x.iter_mut().zip(y) { mix(p, *q); } }
    for (x, y) in b.ills.body.mix.iter_mut().zip(&a.ills.body.mix) { for (p, q) in x.iter_mut().zip(y) { mix(p, *q); } }
    let (f, g) = (&mut b.folk, &a.folk);
    for s in 0..2 { for (x, y) in f.dying[s].iter_mut().chain(&mut f.best[s]).chain(&mut f.now[s]).zip(g.dying[s].iter().chain(&g.best[s]).chain(&g.now[s])) { mix(x, *y); } }
    if f.missed.len() == g.missed.len() { for (x, y) in f.missed.iter_mut().zip(&g.missed) { mix(x, *y); } if let (Some(x), Some(y)) = (f.start.get_mut("missed"), g.start.get("missed")) { mix(x, *y); } }
    for (x, y) in f.schooled.iter_mut().chain(&mut f.curve).zip(g.schooled.iter().chain(&g.curve)) { mix(x, *y); }
    for (x, y) in [(&mut f.children, g.children), (&mut f.planned, g.planned), (&mut f.girls, g.girls), (&mut f.late, g.late), (&mut f.learnt, g.learnt), (&mut f.taught, g.taught)] { mix(x, y); }
    if b.hospitals.ready && a.hospitals.ready { b.hospitals.blend(&a.hospitals, k); }
    if b.prisons.ready && a.prisons.ready { b.prisons.blend(&a.prisons, k); }
    if let (Some(x), Some(y)) = (&mut b.anchor, &a.anchor) { for (x, y) in x.iter_mut().zip(y) { mix(x, *y); } }
    for (x, y) in b.generations.list.iter_mut().zip(&a.generations.list) { for (p, q) in x.weight.iter_mut().zip(y.weight) { mix(p, q); } for (p, q) in x.views.iter_mut().zip(y.views) { mix(p, q); } mix(&mut x.trust, y.trust); mix(&mut x.protest, y.protest); }
}

fn shift(list: &mut Vec<(CountryId, f64)>, from: CountryId, to: CountryId, k: f64) {
    let Some(i) = list.iter().position(|x| x.0 == from) else { return };
    let v = list[i].1 * k;
    list[i].1 -= v;
    if v > 0.0 { match list.iter_mut().find(|x| x.0 == to) { Some(x) => x.1 += v, None => list.push((to, v)) } }
}
fn refugees(w: &mut World, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let old = w.country(a).society.refuge.clone();
    let n = w.country(b).regions.len();
    let r = &mut w.country_mut(b).society.refuge;
    if ch.founded { *r = Refuge { rot0: old.rot0, closed: old.closed, camps: old.camps, ..Default::default() }; }
    for v in [&mut r.danger, &mut r.base, &mut r.dry] { v.resize(n, 0.0); }
    for m in &ch.moved { for (v, o) in [(&mut r.danger, &old.danger), (&mut r.base, &old.base), (&mut r.dry, &old.dry)] { v[m.now] = o.get(m.was).copied().unwrap_or(0.0); } }
    let left = w.country(a).regions.len();
    let r = &mut w.country_mut(a).society.refuge;
    for (v, o) in [(&mut r.danger, &old.danger), (&mut r.base, &old.base), (&mut r.dry, &old.dry)] {
        *v = vec![0.0; left];
        for (was, now) in ch.kept.iter().enumerate() { if let Some(now) = now { v[*now] = o.get(was).copied().unwrap_or(0.0); } }
    }
    let k = if ch.ended { 1.0 } else { ch.people };
    for (home, x) in &old.hosted {
        let part = x * k;
        for y in &mut w.country_mut(a).society.refuge.hosted { if y.0 == *home { y.1 -= part; } }
        let known = old.early(*home) * k;
        for y in &mut w.country_mut(a).society.refuge.counted { if y.0 == *home { y.1 -= known; } }
        if *home != b {
            let list = &mut w.country_mut(b).society.refuge.counted;
            match list.iter_mut().find(|y| y.0 == *home) { Some(y) => y.1 += known, None => list.push((*home, known)) }
            let list = &mut w.country_mut(b).society.refuge.hosted;
            match list.iter_mut().find(|y| y.0 == *home) { Some(y) => y.1 += part, None => list.push((*home, part)) }
        }
        shift(&mut w.country_mut(*home).society.refuge.out, a, b, k);
    }
    for (part, at) in [(old.settled * k, 0), (old.year * k, 1), (old.known * k, 2)] {
        for (id, sign) in [(a, -1.0), (b, 1.0)] {
            let r = &mut w.country_mut(id).society.refuge;
            *[&mut r.settled, &mut r.year, &mut r.known][at] += sign * part;
        }
    }
    if ch.ended || ch.founded {
        for (host, x) in &old.out {
            let part = x * k;
            for y in &mut w.country_mut(a).society.refuge.out { if y.0 == *host { y.1 -= part; } }
            if *host != b {
                let list = &mut w.country_mut(b).society.refuge.out;
                match list.iter_mut().find(|y| y.0 == *host) { Some(y) => y.1 += part, None => list.push((*host, part)) }
            }
            shift(&mut w.country_mut(*host).society.refuge.hosted, a, b, k);
            shift(&mut w.country_mut(*host).society.refuge.counted, a, b, k);
        }
        let part = old.displaced * k;
        w.country_mut(a).society.refuge.displaced -= part;
        w.country_mut(b).society.refuge.displaced += part;
    }
    for c in &mut w.countries { let me = c.id; for v in [&mut c.society.refuge.out, &mut c.society.refuge.hosted, &mut c.society.refuge.counted] { v.retain(|x| x.0 != me && x.1 > 0.0); } }
    if ch.ended { w.country_mut(a).society.refuge = Refuge::default(); }
}

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let p = P::new(ctx.data);
    refugees(w, ch);
    migrate::redraw(w, ch);
    let fled = flight(w, ch);
    let a = w.country(ch.from).society.clone();
    let all = faith::flock(w.country(ch.to));
    let c = w.country_mut(ch.to);
    let part = ch.moved.iter().map(|m| c.regions[m.now].pop.total()).sum::<f64>() / c.population().max(1e-9);
    let staff = ch.moved.iter().map(|m| c.regions[m.now].ward.staff[0]).sum::<f64>();
    if !ch.founded { blend(&mut c.society, &a, part); }
    let share = (staff / a.hospitals.working[0].max(1e-9)).clamp(0.0, 1.0);
    if a.hospitals.ready {
        let taken = w.country_mut(ch.from).society.hospitals.split(share);
        let h = &mut w.country_mut(ch.to).society.hospitals;
        if h.ready && !ch.founded { h.join(&taken); } else { *h = taken; }
    }
    let c = w.country_mut(ch.to);
    let (joy, anger, fear) = match ch.basis {
        Basis::Plebiscite => (0.12 * (2.0 * ch.support - 0.9), 0.02, 0.0), Basis::Consent => (0.03, 0.0, 0.0), Basis::Treaty => (-0.03, 0.03, 0.02),
        Basis::Declaration => (0.1 * (2.0 * ch.support - 0.9), 0.06, 0.05), Basis::Conquest => (-0.16, 0.09, 0.12),
    };
    let before = c.unrest();
    let liked = crate::opinion::average(c, |g| g.approval);
    for m in &ch.moved {
        let r = &mut c.regions[m.now];
        let odd = if ch.founded { 0.0 } else { alien(r, &all) };
        for g in &mut r.groups {
            let own = g.views[3].max(0.0);
            let lift = joy - if ch.basis == Basis::Conquest { 0.12 * own + 0.1 * odd } else { 0.05 * odd };
            g.approval = (g.approval + 1.6 * lift).clamp(0.05, 0.95);
            g.mood = (g.mood + 0.8 * lift).clamp(0.02, 0.98);
            g.radicalism = (g.radicalism + anger * (0.5 + own + odd)).clamp(0.0, 1.0);
            g.fear = (g.fear + fear).clamp(0.0, 1.0);
            g.shock += lift;
        }
        r.unrest = (r.unrest + if sours(ch) { 0.12 + 0.15 * odd } else { -0.3 * r.unrest }).clamp(0.0, 1.0);
        r.pop.faith.tension = (r.pop.faith.tension + 0.08 * odd).min(1.0);
    }
    c.blame_unrest("why.unrest.annexed", before, None);
    landed(c, liked, ch.cause);
    c.society.cohesion = if ch.founded { (0.4 + 0.45 * ch.support).clamp(0.2, 0.85) } else { (c.society.cohesion - 0.25 * part * if ch.basis == Basis::Conquest { 1.0 } else { 0.4 }).max(0.05) };
    if ch.founded {
        c.society.migration = 0.0;
        c.society.response = Default::default();
        faith::renew(c, ctx.data, &p);
        demography::anchor(c, ctx.data, &p, prison_rules(ctx.data), folk_rules(ctx.data));
    }
    let loss = match ch.basis { Basis::Conquest => 0.14, Basis::Declaration => 0.12, Basis::Treaty => 0.09, Basis::Consent => 0.03, Basis::Plebiscite => 0.03 } * (ch.people.sqrt() * 1.6).min(1.0);
    let c = w.country_mut(ch.from);
    let liked = crate::opinion::average(c, |g| g.approval);
    for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) {
        let k = loss * (0.55 + 0.9 * g.views[3].max(-0.4));
        g.approval = (g.approval - k).clamp(0.03, 0.97);
        g.mood = (g.mood - 0.5 * k).clamp(0.02, 0.98);
        g.radicalism = (g.radicalism + 0.25 * k).min(1.0);
        g.shock -= 0.5 * k;
    }
    landed(c, liked, ch.cause);
    if fled > 5.0 {
        let e = Event::new("territory.exodus", (34.0 + 9.0 * (fled / 5.0).ln()).min(72.0)).country(ch.from).country(ch.to).region(ch.moved[0].region).cause(ch.cause).args(args! {"region" => EntityRef::Region(ch.moved[0].region), "from" => EntityRef::Country(ch.from), "country" => EntityRef::Country(ch.to), "people" => (fled * 1000.0).round()});
        w.emit(e);
    }
}
fn landed(c: &mut Country, was: f64, cause: CauseId) { let now = crate::opinion::average(c, |g| g.approval); c.why.add("approval", "why.land", Some(cause), now - was); }
fn sours(ch: &Change) -> bool { matches!(ch.basis, Basis::Conquest | Basis::Treaty) }
