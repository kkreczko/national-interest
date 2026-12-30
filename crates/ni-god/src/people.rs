use crate::{power::*, rules::{Rules, rules}};
use ni_core::prelude::*;

pub const AGES: [&str; 4] = ["all", "children", "working", "old"];
const AXES: [&str; 4] = ["econ", "social", "auth", "foreign"];
type Wave = [[f64; 3]; AGE_BANDS];

fn crowd() -> Kind { Kind::Choice(GroupKind::ALL.iter().map(|g| g.id().to_string()).collect()) }
fn group(a: &Cast) -> Option<GroupKind> { GroupKind::ALL.into_iter().find(|g| g.id() == a.s("group")) }
fn bands(ages: &str) -> std::ops::Range<usize> { match ages { "children" => 0..3, "working" => 3..13, "old" => 13..AGE_BANDS, _ => 0..AGE_BANDS } }
fn home(g: GroupKind) -> std::ops::Range<usize> { match g { GroupKind::Retirees => 12..AGE_BANDS, GroupKind::Students => 3..5, _ => 4..13 } }

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let who = || vec![share("share", 0.001, 0.95, 0.2), pick("ages", &AGES), maybe("group", crowd())];
    let mut mv = who();
    mv.insert(0, ask("to", Kind::Place));
    vec![
        power("remove_people", PEOPLE, Regions, who(), headcount, remove),
        power("add_people", PEOPLE, Regions, vec![num("people", 1.0, 200_000.0, "thousand", 1000.0), pick("ages", &["working", "all", "children", "old"])], |_, a| Ok(guess(&[("people", a.n("people") * 1000.0)])), add),
        power("move_people", PEOPLE, Regions, mv, headcount, relocate),
        power("fertility", PEOPLE, States, vec![num("factor", 0.02, 5.0, "times", 1.5), months(120.0)], plain, |w, a| rate(w, a, "birth")),
        power("mortality", PEOPLE, States, vec![num("factor", 0.1, 20.0, "times", 1.5), months(24.0)], |w, a| Ok(guess(&[("deaths_year", a.aim.states.iter().flat_map(|c| &w.country(*c).regions).map(|r| r.pop.deaths_y).sum::<f64>() * 1000.0 * (a.n("factor") - 1.0))])), |w, a| rate(w, a, "death")),
        power("feeling", PEOPLE, Regions, vec![pick("mood", &["anger", "calm", "fear", "hope"]), share("strength", 0.05, 1.0, 0.5), maybe("group", crowd())], plain, feeling),
        power("beliefs", PEOPLE, Regions, vec![pick("axis", &AXES), num("shift", -1.0, 1.0, "signed", 0.4), maybe("group", crowd())], plain, beliefs),
    ]
}

fn part(r: &Region, a: &Cast) -> f64 {
    let rule = rules(a.ctx.data);
    let k = a.n("share");
    match group(a) { Some(g) => (r.groups[g.i()].size * k).min(rule.people.crowd * r.pop.ages[home(g)].iter().flatten().sum::<f64>()), None => k * r.pop.ages[bands(a.s("ages"))].iter().flatten().sum::<f64>() }
}
fn headcount(w: &World, a: &Cast) -> Result<Guess, String> {
    let n: f64 = a.aim.regions.iter().map(|r| part(w.region(*r), a)).sum();
    if n <= 0.0 { return Err("nobody there fits this description".into()); }
    if a.power.id == "move_people" && a.place(w, "to").regions.iter().all(|r| a.aim.regions.contains(r)) { return Err("choose another place to move them to".into()); }
    Ok(guess(&[("people", n * 1000.0)]))
}

fn rescale(w: &mut World, r: RegionId, was: &Wave) {
    let sum = |x: &[[f64; 3]]| x.iter().flatten().sum::<f64>();
    let (c, slot) = w.region_loc[r.i()];
    let co = w.country_mut(c);
    let x = &mut co.regions[slot as usize];
    let ratio = |v: std::ops::Range<usize>| sum(&x.pop.ages[v.clone()]) / sum(&was[v]).max(1e-9);
    let (work, young, old) = (ratio(3..13), ratio(3..5), ratio(13..AGE_BANDS));
    for (g, k) in x.groups.iter_mut().zip(GroupKind::ALL) { g.size *= match k { GroupKind::Retirees => old, GroupKind::Students => young, _ => work }; }
    if work < 1.0 {
        x.econ.labor *= work;
        x.econ.employed *= work;
        for p in co.econ.plants.iter_mut().filter(|p| p.region == slot) { p.workers *= work; }
    }
}
fn take(w: &mut World, r: RegionId, a: &Cast) -> (Wave, f64) {
    let n = part(w.region(r), a);
    let x = w.region_mut(r);
    let was: Wave = std::array::from_fn(|i| x.pop.ages[i]);
    let span = match group(a) { Some(g) => home(g), None => bands(a.s("ages")) };
    let k = n / x.pop.ages[span.clone()].iter().flatten().sum::<f64>().max(1e-9);
    let mut wave = [[0.0; 3]; AGE_BANDS];
    for i in span { for e in 0..3 { let v = x.pop.ages[i][e] * k; x.pop.ages[i][e] -= v; wave[i][e] = v; } }
    match group(a) {
        None => rescale(w, r, &was),
        Some(g) => {
            let sizes: Vec<f64> = x.groups.iter().map(|q| q.size).collect();
            rescale(w, r, &was);
            for (i, q) in w.region_mut(r).groups.iter_mut().enumerate() { q.size = if i == g.i() { (sizes[i] - n).max(0.0) } else { sizes[i] }; }
        }
    }
    (wave, n)
}
fn settle(w: &mut World, r: RegionId, wave: &Wave, k: f64) {
    let x = w.region_mut(r);
    let was: Wave = std::array::from_fn(|i| x.pop.ages[i]);
    for i in 0..AGE_BANDS { for e in 0..3 { x.pop.ages[i][e] += wave[i][e] * k; } }
    rescale(w, r, &was);
}
fn upset(rule: &Rules, w: &mut World, r: RegionId, k: f64, cause: CauseId) {
    for g in &mut w.region_mut(r).groups { g.fear = (g.fear + rule.people.lost_fear * k).min(rule.people.lost_fear_most); g.shock = (g.shock - rule.people.lost_shock * k).max(rule.people.lost_shock_most); }
    w.impact(EntityRef::Region(r), -(rule.people.lost_mood * k).min(rule.people.lost_mood_most), 0.0, cause);
}
fn weight(rule: &Rules, n: f64) -> f64 { (rule.people.news_base + rule.people.news_grow * (1.0 + n).log10()).min(rule.people.news_most) }

fn remove(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    for (c, list) in by_state(w, &a.aim.regions) {
        let worst = largest(w, &list);
        let (mut n, mut first) = (0.0, None);
        for r in &list {
            let all = w.region(*r).pop.total();
            let (_, gone) = take(w, *r, a);
            n += gone;
            let cause = *first.get_or_insert_with(|| natural(w, "vanished", args! {"region" => EntityRef::Region(worst), "country" => EntityRef::Country(c)}));
            upset(rule, w, *r, gone / all.max(1e-9), cause);
        }
        if let Some(cause) = first { seen(w, "vanished", weight(rule, n), Some(c), Some(worst), cause, args! {"country" => EntityRef::Country(c), "region" => EntityRef::Region(worst), "people" => (n * 1000.0).round(), "regions" => list.len()}); }
        a.add("people", (n * 1000.0).round());
    }
    Ok(())
}
fn add(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let all: f64 = a.aim.regions.iter().map(|r| w.region(*r).pop.total()).sum::<f64>().max(1e-9);
    let n = a.n("people");
    for (c, list) in by_state(w, &a.aim.regions) {
        let mut here = 0.0;
        for r in &list {
            let x = w.region(*r);
            let k = n * x.pop.total() / all;
            let span = bands(a.s("ages"));
            let base: f64 = x.pop.ages[span.clone()].iter().flatten().sum::<f64>().max(1e-9);
            let wave: Wave = std::array::from_fn(|i| if span.contains(&i) { x.pop.ages[i].map(|v| v / base) } else { [0.0; 3] });
            settle(w, *r, &wave, k);
            here += k;
        }
        let pop = w.country(c).population();
        let s = &mut w.country_mut(c).society;
        s.foreign_born = ((s.foreign_born * (pop - here) + here) / pop.max(1e-9)).clamp(0.0, 1.0);
        s.cohesion = (s.cohesion - rule.people.cohesion * here / pop.max(1e-9)).max(rule.people.cohesion_least);
        let top = largest(w, &list);
        let cause = natural(w, "arrived", args! {"region" => EntityRef::Region(top), "country" => EntityRef::Country(c)});
        seen(w, "arrived", weight(rule, here) - rule.people.news_arrived, Some(c), Some(top), cause, args! {"country" => EntityRef::Country(c), "region" => EntityRef::Region(top), "people" => (here * 1000.0).round(), "regions" => list.len()});
        a.add("people", (here * 1000.0).round());
    }
    Ok(())
}
fn carry(w: &mut World, from: RegionId, share: &[f64; 10], to: &[(RegionId, f64)]) {
    let c = w.owner(from);
    for g in 0..10 {
        let acc = w.region(from).groups[g].acc;
        let sum = w.country(c).econ.ledger.balance(acc).max(0.0) * share[g];
        for (r, k) in to {
            let (d, j) = w.region_loc[r.i()];
            let into = w.countries[d.i()].regions[j as usize].groups[g].acc;
            if d == c { w.country_mut(c).econ.ledger.pay(acc, into, sum * k, Flow::Other); continue; }
            let a = &mut w.country_mut(c).econ;
            let (dealer, fx) = (a.fx_dealer, a.m.fx.max(1e-9));
            let sent = a.ledger.pay(acc, dealer, sum * k, Flow::Remittance);
            let b = &mut w.country_mut(d).econ;
            let (dealer, back) = (b.fx_dealer, b.m.fx);
            b.ledger.pay(dealer, into, sent / fx * back, Flow::Remittance);
        }
    }
}
fn relocate(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let goal: Vec<RegionId> = a.place(w, "to").regions.into_iter().filter(|r| !a.aim.regions.contains(r)).collect();
    let all: f64 = goal.iter().map(|r| w.region(*r).pop.total()).sum::<f64>().max(1e-9);
    let to: Vec<(RegionId, f64)> = goal.iter().map(|r| (*r, w.region(*r).pop.total() / all)).collect();
    let mut total = 0.0;
    let top = largest(w, &goal);
    for (c, list) in by_state(w, &a.aim.regions) {
        let worst = largest(w, &list);
        let cause = natural(w, "moved", args! {"region" => EntityRef::Region(worst), "to" => EntityRef::Region(top)});
        let mut n = 0.0;
        for r in &list {
            let sizes: Vec<f64> = w.region(*r).groups.iter().map(|g| g.size).collect();
            let (wave, k) = take(w, *r, a);
            let gone: [f64; 10] = std::array::from_fn(|g| (1.0 - w.region(*r).groups[g].size / sizes[g].max(1e-9)).clamp(0.0, 1.0));
            carry(w, *r, &gone, &to);
            for (q, s) in &to { settle(w, *q, &wave, *s); }
            w.region_mut(*r).pop.migration_y -= k;
            upset(rule, w, *r, rule.people.taken * k / (w.region(*r).pop.total() + k).max(1e-9), cause);
            n += k;
        }
        seen(w, "moved", weight(rule, n) - rule.people.news_moved, Some(c), Some(worst), cause, args! {"country" => EntityRef::Country(c), "region" => EntityRef::Region(worst), "to" => EntityRef::Region(top), "people" => (n * 1000.0).round()});
        total += n;
    }
    for (q, s) in &to { w.region_mut(*q).pop.migration_y += total * s; }
    for (c, list) in by_state(w, &goal) {
        let came: f64 = to.iter().filter(|x| list.contains(&x.0)).map(|x| x.1).sum::<f64>() * total;
        let pop = w.country(c).population().max(1e-9);
        let s = &mut w.country_mut(c).society;
        s.cohesion = (s.cohesion - rule.people.cohesion * came / pop).max(rule.people.cohesion_least);
        if a.aim.states != [c] { s.foreign_born = ((s.foreign_born * (pop - came) + came) / pop).clamp(0.0, 1.0); }
    }
    a.add("people", (total * 1000.0).round());
    Ok(())
}

pub fn scale(c: &mut Country, what: &str, k: f64) { let s = &mut c.society; if what == "birth" { s.birth_k *= k; } else { s.death_k *= k; } }
fn rate(w: &mut World, a: &mut Cast, what: &str) -> Result<(), String> {
    let k = a.n("factor");
    for c in a.aim.states.clone() { scale(w.country_mut(c), what, k); }
    a.spell(w, "rate", what, &[("factor", k)]);
    Ok(())
}

fn feeling(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (mood, k, only) = (a.s("mood").to_string(), a.n("strength"), group(a));
    for r in a.aim.regions.clone() {
        let x = w.region_mut(r);
        for (i, g) in x.groups.iter_mut().enumerate() {
            if only.is_some_and(|o| o.i() != i) { continue; }
            match mood.as_str() {
                "anger" => { g.radicalism = (g.radicalism + rule.people.anger[0] * k).min(1.0); g.shock = (g.shock - rule.people.anger[1] * k).max(rule.people.lost_shock_most); g.fear *= 1.0 - rule.people.anger[2] * k; g.approval *= 1.0 - rule.people.anger[3] * k; g.mood *= 1.0 - rule.people.anger[4] * k; }
                "calm" => { g.radicalism *= 1.0 - k; g.fear *= 1.0 - k; }
                "fear" => { g.fear = (g.fear + rule.people.fear[0] * k).min(1.0); g.radicalism *= 1.0 - rule.people.fear[1] * k; }
                _ => { g.shock = (g.shock + rule.people.hope[0] * k).min(rule.people.hope_most); g.mood += (1.0 - g.mood) * rule.people.hope[1] * k; g.approval += (1.0 - g.approval) * rule.people.hope[2] * k; g.radicalism *= 1.0 - rule.people.hope[3] * k; }
            }
        }
        let part = only.map_or(1.0, |o| x.groups[o.i()].size / x.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9));
        let to = match mood.as_str() { "anger" => Some((x.unrest + rule.people.anger[5] * k * part).min(1.0)), "calm" => Some(x.unrest * (1.0 - k * part)), _ => None };
        if let Some(to) = to { w.stir(r, to, "why.unrest.power", None); }
    }
    a.note("regions", a.aim.regions.len());
    Ok(())
}
fn beliefs(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (axis, d, only) = (AXES.iter().position(|x| *x == a.s("axis")).unwrap_or(0), a.n("shift"), group(a));
    for r in a.aim.regions.clone() {
        for (i, g) in w.region_mut(r).groups.iter_mut().enumerate() {
            if only.is_some_and(|o| o.i() != i) { continue; }
            g.views[axis] = (g.views[axis] + d).clamp(-1.0, 1.0);
            g.roots[axis] = (g.roots[axis] + d).clamp(-1.0, 1.0);
        }
    }
    a.note("regions", a.aim.regions.len());
    Ok(())
}
