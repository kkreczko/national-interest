use crate::{P, demography, folk};
use ni_core::prelude::*;

type Pool = [[f64; 3]; AGE_BANDS];

pub(crate) fn door(c: &Country, p: &P, r: &FolkRules) -> f64 { (r.door[0] + r.door[1] * p.get(c, "immigration")) * (r.guard[0] - r.guard[1] * p.get(c, "border_control")) }
fn goes(c: &Country, r: &FolkRules) -> f64 { r.guests.get(&c.iso3).copied().unwrap_or(r.kin_home) }
fn union(a: &Country, b: &Country) -> bool { ["EU"].iter().any(|k| a.blocs.iter().any(|x| x == k) && b.blocs.iter().any(|x| x == k)) }

pub fn init(w: &mut World, d: &GameData, p: &P) {
    let book = folk_book(d);
    let r = folk_rules(d);
    let table = book.kin.get(&book.near(w.date.year()));
    let mut net = vec![0.0; w.countries.len()];
    let pairs = || table.into_iter().flatten().flat_map(|(into, list)| list.iter().map(move |(home, v)| (into, home, v[0] / 1000.0))).filter_map(|(into, home, n)| Some((d.find_country(into)?, d.find_country(home)?, n))).filter(|x| x.0 != x.1);
    let mut abroad = vec![0.0; w.countries.len()];
    for (_, o, n) in pairs() { abroad[o.i()] += n; }
    let crowd: Vec<f64> = w.countries.iter().map(|c| (abroad[c.id.i()] / c.population().max(1e-9)).max(r.kin_least).powf(-r.kin_crowd)).collect();
    let (all, held) = pairs().fold((0.0, 0.0), |a, (_, o, n)| (a.0 + n, a.1 + n * crowd[o.i()]));
    let even = all / f64::max(held, 1e-9);
    for c in &mut w.countries {
        let mut list = vec![];
        for (home, v) in table.and_then(|t| t.get(&c.iso3)).into_iter().flatten() {
            let Some(from) = d.find_country(home).filter(|x| *x != c.id) else { continue };
            let (now, was) = (v[0] / 1000.0, v[1] / 1000.0);
            let usual = r.kin_new * now * crowd[from.i()] * even;
            let fled = refuge_book(d).pair(w.date.year(), &c.iso3, home).map_or([0.0; 2], |x| [(x.people / 1000.0).min(now), (x.before / 1000.0).min(was)]);
            let own = (now - fled[0] - was + fled[1]) / r.kin_years + (r.kin_home + r.kin_dead) * (now - fled[0] + was - fled[1]) / 2.0;
            let extra = (goes(c, r) - r.kin_home) * (now - fled[0]);
            let yearly = (usual + r.kin_own * (own - usual)).clamp(r.kin_bound[0] * usual, r.kin_bound[1] * usual) + extra;
            list.push(Kin { from, people: now, yearly, first: now, came: yearly, back: goes(c, r) * (now - fled[0]) });
            let more = yearly - goes(c, r) * (now - fled[0]);
            net[c.id.i()] += more;
            net[from.i()] -= more;
        }
        c.society.foreign_born = (list.iter().map(|k| k.people).sum::<f64>() / c.population().max(1e-9)).clamp(0.0, 0.95);
        let gate = door(c, p, r);
        c.society.folk.start.insert("door".into(), gate);
        c.society.folk.kin = list;
    }
    for (c, n) in w.countries.iter_mut().zip(net) {
        c.society.migration = n;
        let all = c.population().max(1e-9);
        for x in &mut c.regions { x.pop.migration_y = n * x.pop.total() / all; }
    }
}

fn drawn(c: &Country, d: &GameData, r: &FolkRules) -> ([f64; 3], f64) {
    let pay = &c.econ.x.wage;
    let mean = pay.iter().sum::<f64>() / 3.0;
    let by = crime_rules(d).leave;
    let pull = [0, 1, 2].map(|e| by[e] * if mean > 1e-9 { (pay[e] / mean).max(0.05).powf(-r.wage_here) } else { 1.0 });
    let (mut s, mut n) = (0.0, 1e-12);
    for x in &c.regions { for (a, shape) in x.pop.ages.iter().zip(&r.movers).skip(GROWN) { for e in 0..3 { s += a[e] * shape * pull[e]; n += a[e] * shape; } } }
    (pull, s / n)
}
const GROWN: usize = 4;
struct Side { alive: bool, people: f64, grown: f64, wealth: f64, afford: f64, jobs: f64, gate: f64, hunger: f64, pull: [f64; 3], mean: f64, schooled: f64 }

pub fn month(w: &mut World, d: &GameData, p: &P) {
    let r = folk_rules(d);
    if w.countries.iter().all(|c| c.society.folk.kin.is_empty()) { init(w, d, p); }
    for c in w.countries.iter_mut().filter(|c| !c.society.folk.start.contains_key("drawn")) { let v = drawn(c, d, r).1; c.society.folk.start.insert("drawn".into(), v); }
    let n = w.countries.len();
    let side: Vec<Side> = w.countries.iter().map(|c| {
        let f = &c.society.folk;
        let ratio = |now: f64, k: &str| { let was = f.at(k); if was > 1e-12 && now.is_finite() { (now / was).clamp(0.02, 50.0) } else { 1.0 } };
        let wealth = ratio(folk::wealth(c), "wealth");
        let (pull, mean) = drawn(c, d, r);
        let income = d.countries[c.id.i()].ind("gdp_pc_ppp") * wealth;
        Side { alive: c.alive(), people: c.population(), grown: ratio(c.population(), "people"), wealth, afford: ((income - r.wage_afford[0]) / (r.wage_afford[1] - r.wage_afford[0])).clamp(0.0, 1.0), jobs: c.econ.m.unemployment - f.at("jobless"), gate: ratio(door(c, p, r), "door"), hunger: crate::hunger::excess(c), pull, mean, schooled: ratio(mean, "drawn") }
    }).collect();
    let mut abroad = vec![[0.0; 2]; n];
    for c in w.countries.iter().filter(|c| c.alive()) { for x in &c.society.folk.kin { if let Some(a) = abroad.get_mut(x.from.i()) { a[0] += x.people; a[1] += x.first; } } }
    let crowd: Vec<f64> = abroad.iter().zip(&side).map(|(a, s)| { let was = s.people / s.grown; if a[1] > 1e-9 { (a[0] / s.people.max(1e-9) / (a[1] / was.max(1e-9))).clamp(0.1, 10.0).powf(-r.kin_crowd) } else { 1.0 } }).collect();
    let mut moves: Vec<(usize, usize, usize, f64)> = vec![];
    let mut back: Vec<(usize, usize, usize, f64)> = vec![];
    for c in w.countries.iter().filter(|c| c.alive()) {
        let i = c.id.i();
        for (k, x) in c.society.folk.kin.iter().enumerate() {
            let o = x.from.i();
            if o >= n || !side[o].alive { continue; }
            let (a, b) = (&side[o], &side[i]);
            let entry = w.borders.entry(c.id, x.from);
            let gate = if union(c, w.country(x.from)) { 1.0 } else { b.gate };
            let change = (x.people.max(1e-9) / x.first.max(1e-9)).powf(r.kin_pull) * a.grown.powf(1.0 - r.kin_pull) * b.wealth.powf(r.wage_there) * a.wealth.powf(-r.wage_here * a.afford) * (r.jobs_here * a.jobs - r.jobs_there * b.jobs).exp() * gate * crowd[o] * a.schooled;
            moves.push((i, o, k, x.yearly * change.clamp(r.change_bound[0], r.change_bound[1]) * entry / 12.0));
            back.push((i, o, k, (x.people - c.society.refuge.early(x.from)).max(0.0) * (goes(c, r) * (r.jobs_there * b.jobs - r.jobs_here * a.jobs).clamp(-1.5, 1.5).exp() / 12.0).min(0.2) * (1.0 - a.hunger)));
        }
    }
    let mut out = vec![0.0; n];
    for m in &moves { out[m.1] += m.3; }
    let cap: Vec<f64> = out.iter().zip(&side).map(|(x, s)| (r.leave_most / 12.0 * s.people / x.max(1e-12)).min(1.0)).collect();
    for m in &mut moves { m.3 *= cap[m.1]; }
    let mut flee: Vec<(usize, usize, f64)> = vec![];
    for (o, s) in side.iter().enumerate().filter(|(_, s)| s.alive && s.hunger > 0.0) {
        let all = s.people * r.flee_hunger * s.hunger / 12.0;
        let home = CountryId(o as u16);
        let near: Vec<(usize, f64)> = w.neighbours(home).into_iter().filter(|x| side[x.i()].alive).map(|x| (x.i(), side[x.i()].people.powf(0.5) * w.borders.entry(x, home) * (1.0 - side[x.i()].hunger))).collect();
        let sum: f64 = near.iter().map(|x| x.1).sum();
        if sum > 0.0 { flee.extend(near.iter().map(|(i, x)| (*i, o, all * r.flee_near * x / sum))); }
        let far = all * if sum > 0.0 { 1.0 - r.flee_near } else { 1.0 };
        let ways = out[o] * cap[o];
        if ways > 1e-12 { for m in moves.iter_mut().filter(|m| m.1 == o) { m.3 *= 1.0 + far / ways; } }
    }
    for (i, o, x) in flee {
        let list = &mut w.countries[i].society.folk.kin;
        let k = list.iter().position(|k| k.from.i() == o).unwrap_or_else(|| { list.push(Kin { from: CountryId(o as u16), first: x * 12.0, people: 0.0, yearly: r.kin_new * x * 12.0, ..Default::default() }); list.len() - 1 });
        moves.push((i, o, k, x));
    }
    let mut leave = vec![[0.0; 2]; n];
    let mut enter = vec![[0.0; 2]; n];
    let fresh = |x: &mut f64, now: f64| *x += (now * 12.0 - *x) / 12.0;
    let mut news: Vec<Vec<[f64; 2]>> = w.countries.iter().map(|c| vec![[0.0; 2]; c.society.folk.kin.len()]).collect();
    for (i, o, k, x) in &moves { leave[*o][0] += x; enter[*i][0] += x; news[*i][*k][0] += x; }
    for (i, o, k, x) in &back { leave[*i][1] += x; enter[*o][1] += x; news[*i][*k][1] += x; }
    for (c, v) in w.countries.iter_mut().zip(&news) {
        for (x, [a, b]) in c.society.folk.kin.iter_mut().zip(v) {
            x.people = (x.people * (1.0 - r.kin_dead / 12.0) + a - b).max(0.0);
            fresh(&mut x.came, *a);
            fresh(&mut x.back, *b);
        }
    }
    let mut pool: [Pool; 2] = [[[0.0; 3]; AGE_BANDS]; 2];
    let mut gone = vec![0.0; n];
    for (c, l) in w.countries.iter_mut().zip(&leave) {
        for (q, shape) in [&r.movers, &r.returners].into_iter().enumerate() {
            let s = &side[c.id.i()];
            let tilt = |i: usize, e: usize| if q == 1 || i < GROWN { 1.0 } else { s.pull[e] / s.mean };
            let base: f64 = c.regions.iter().flat_map(|x| x.pop.ages.iter().zip(shape).enumerate().map(|(i, (a, s))| (0..3).map(|e| a[e] * tilt(i, e)).sum::<f64>() * s)).sum();
            let k = l[q] / base.max(1e-9);
            for x in &mut c.regions { for (i, a) in x.pop.ages.iter_mut().enumerate() { for e in 0..3 { let m = (a[e] * shape[i] * tilt(i, e) * k).min(a[e] * 0.2); a[e] -= m; pool[q][i][e] += m; gone[c.id.i()] += m; } } }
        }
    }
    let moved = [0, 1].map(|q| pool[q].iter().flatten().sum::<f64>());
    let room = [0, 1].map(|q| enter.iter().map(|x| x[q]).sum::<f64>().max(1e-12));
    for c in &mut w.countries {
        let i = c.id.i();
        let s = [0, 1].map(|q| enter[i][q] / room[q]);
        let got = moved[0] * s[0] + moved[1] * s[1];
        let weight: Vec<f64> = c.regions.iter().map(|x| x.pop.total() * (x.econ.gdp_y / x.pop.total().max(1e-9)).max(1e-6).sqrt() * (1.0 - x.damage)).collect();
        let sum = weight.iter().sum::<f64>();
        let even = 1.0 / weight.len().max(1) as f64;
        for (x, k) in c.regions.iter_mut().zip(&weight) { for (b, a) in x.pop.ages.iter_mut().enumerate() { for e in 0..3 { a[e] += (pool[0][b][e] * s[0] + pool[1][b][e] * s[1]) * if sum > 0.0 { k / sum } else { even }; } } }
        let net = got - gone[i];
        fresh(&mut c.society.migration, net);
        let more = gone[i] * (1.0 - 1.0 / side[i].schooled.max(1e-6));
        c.why.follow("net_migration", [("why.move.came", got * 12.0), ("why.move.left", -(gone[i] - more) * 12.0), ("why.move.schooling", -more * 12.0)], 1.0 / 12.0, 1.0);
        fresh(&mut c.society.folk.came, got);
        fresh(&mut c.society.folk.left, gone[i]);
        let all = c.population().max(1e-9);
        let born = c.society.foreign_born * (all - net);
        c.society.foreign_born = ((born * (1.0 - r.kin_dead / 12.0) + enter[i][0] - leave[i][1]) / all).clamp(0.0, 0.95);
        demography::internal(c, d);
        for x in &mut c.regions { x.pop.migration_y = c.society.migration * x.pop.total() / all; }
    }
}

pub fn redraw(w: &mut World, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let k = if ch.ended { 1.0 } else { ch.people };
    let old = w.country(a).society.folk.kin.clone();
    let part = w.country(a).society.folk.at("people") * k;
    if ch.founded { let f = &mut w.country_mut(b).society.folk; f.kin.clear(); f.start.insert("people".into(), 0.0); }
    *w.country_mut(b).society.folk.start.entry("people".into()).or_default() += part;
    if !ch.ended { if let Some(x) = w.country_mut(a).society.folk.start.get_mut("people") { *x -= part; } }
    let add = |list: &mut Vec<Kin>, x: &Kin, from: CountryId, k: f64| {
        let part = Kin { from, people: x.people * k, yearly: x.yearly * k, first: x.first * k, came: x.came * k, back: x.back * k };
        match list.iter_mut().find(|y| y.from == from) { Some(y) => for (p, q) in [(&mut y.people, part.people), (&mut y.yearly, part.yearly), (&mut y.first, part.first), (&mut y.came, part.came), (&mut y.back, part.back)] { *p += q; }, None => list.push(part) }
    };
    for x in &old { if x.from != b { add(&mut w.country_mut(b).society.folk.kin, x, x.from, k); } }
    for x in &mut w.country_mut(a).society.folk.kin { for v in [&mut x.people, &mut x.yearly, &mut x.first, &mut x.came, &mut x.back] { *v *= 1.0 - k; } }
    for c in w.countries.iter_mut().filter(|c| c.id != a && c.id != b) {
        let Some(i) = c.society.folk.kin.iter().position(|x| x.from == a) else { continue };
        let x = c.society.folk.kin[i].clone();
        add(&mut c.society.folk.kin, &x, b, k);
        for v in { let x = &mut c.society.folk.kin[i]; [&mut x.people, &mut x.yearly, &mut x.first, &mut x.came, &mut x.back] } { *v *= 1.0 - k; }
    }
    for c in &mut w.countries { let me = c.id; c.society.folk.kin.retain(|x| x.from != me && x.people + x.yearly > 1e-9); }
}
