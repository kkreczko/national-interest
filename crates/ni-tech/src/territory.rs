use crate::stat::Stat;
use ni_core::prelude::*;

pub fn change(w: &mut World, st: &Stat, ch: &Change) {
    let rule = &st.r.territory;
    let (a, b) = (ch.from, ch.to);
    let old = w.country(a).tech.clone();
    let part = { let c = w.country(b); ch.moved.iter().map(|m| c.regions[m.now].pop.total()).sum::<f64>() / c.population().max(1e-9) };
    let t = &mut w.country_mut(b).tech;
    if ch.founded { t.prestige *= rule.founded; } else {
        for (k, v) in &old.level { let x = t.level.entry(k.clone()).or_insert(*v); if *v > *x { *x += (*v - *x) * (part * if ch.ended { rule.ended } else { rule.ceded }).min(1.0); } }
        if ch.ended {
            for (k, d) in &old.done { t.done.entry(k.clone()).or_insert(*d); }
            for (k, d) in &old.built { t.built.entry(k.clone()).or_insert(*d); }
            t.prestige = t.prestige.max(rule.ended_fame * old.prestige);
        }
    }
    if !ch.ended { return; }
    for v in w.progress.leader.values_mut() { if *v == a { *v = b; } }
    for list in w.progress.work.values_mut() {
        let Some(i) = list.iter().position(|x| x.0 == a) else { continue };
        let done = list.remove(i).1;
        match list.iter_mut().find(|x| x.0 == b) { Some(x) => x.1 += done, None => list.push((b, done)) }
    }
    w.country_mut(a).tech.ventures.clear();
    w.country_mut(a).tech.spying.clear();
    w.country_mut(a).tech.stolen.clear();
    for c in &mut w.countries {
        c.tech.controls.retain(|x| x.country != a);
        c.tech.licences.retain(|x| x.from != a);
        c.tech.spying.retain(|x| x.from != a);
        for v in &mut c.tech.ventures { v.partners.retain(|p| p.0 != a); }
    }
}
