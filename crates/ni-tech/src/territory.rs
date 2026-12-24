use ni_core::prelude::*;

pub fn change(w: &mut World, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let old = w.country(a).tech.clone();
    let part = { let c = w.country(b); ch.moved.iter().map(|m| c.regions[m.now].pop.total()).sum::<f64>() / c.population().max(1e-9) };
    let t = &mut w.country_mut(b).tech;
    if ch.founded { t.prestige *= 0.2; } else {
        for (k, v) in &old.level { let x = t.level.entry(k.clone()).or_insert(*v); if *v > *x { *x += (*v - *x) * (part * if ch.ended { 1.6 } else { 0.7 }).min(1.0); } }
        if ch.ended {
            for (k, d) in &old.done { t.done.entry(k.clone()).or_insert(*d); }
            for (k, d) in &old.built { t.built.entry(k.clone()).or_insert(*d); }
            t.prestige = t.prestige.max(0.7 * old.prestige);
        }
    }
    if !ch.ended { return; }
    for v in w.progress.leader.values_mut() { if *v == a { *v = b; } }
    w.country_mut(a).tech.ventures.clear();
    for c in &mut w.countries {
        c.tech.controls.retain(|x| x.country != a);
        c.tech.licences.retain(|x| x.from != a);
        for v in &mut c.tech.ventures { v.partners.retain(|p| p.0 != a); }
    }
}
