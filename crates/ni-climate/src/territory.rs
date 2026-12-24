use ni_core::{model::climate::Care, prelude::*};

fn mix(x: &mut Care, y: &Care, k: f64) {
    for (a, b) in [(&mut x.rescue, &y.rescue), (&mut x.warning, &y.warning), (&mut x.insurance, &y.insurance)] { a.level += (b.level - a.level) * k; a.base += (b.base - a.base) * k; }
    x.trust += (y.trust - x.trust) * k;
}
pub fn change(w: &mut World, ch: &Change) {
    let (a, b) = (ch.from, ch.to);
    let k = w.country(b).econ.m.fx / w.country(a).econ.m.fx.max(1e-12);
    let k = if k.is_finite() && k > 0.0 { k } else { 1.0 };
    let part = { let c = w.country(b); ch.moved.iter().map(|m| c.regions[m.now].pop.total()).sum::<f64>() / c.population().max(1e-9) };
    let old = w.climate.care[a.i()];
    let mine = &mut w.climate.care[b.i()];
    if ch.founded { mine.spent *= ch.output; mine.paid_out *= ch.output; } else { mix(mine, &old, part); }
    if ch.ended { w.climate.care[a.i()].spent = 0.0; }
    for g in w.climate.disasters.iter_mut().filter(|g| g.ended.is_none() && g.country == a) {
        let Some(worst) = g.sites.iter().max_by(|x, y| x.exposed.total_cmp(&y.exposed)) else { continue };
        if !ch.ended && !ch.has(worst.region) { continue; }
        g.country = b;
        g.probed = None;
        for v in [&mut g.loss, &mut g.loss_crops, &mut g.need, &mut g.stock, &mut g.met, &mut g.spent, &mut g.foreign, &mut g.stolen] { *v *= k; }
        g.offers.retain(|o| o.from != b && o.from != a);
    }
    for r in w.climate.repairs.iter_mut().filter(|r| ch.has(r.region)) { for v in [&mut r.left, &mut r.monthly, &mut r.total, &mut r.stolen] { *v *= k; } }
}
