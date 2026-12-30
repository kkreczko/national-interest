use crate::rules::{Rules, rules};
use super::fit;
use ni_core::prelude::*;
use EntityRef as E;

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let rs = rules(ctx.data);
    fit(w, ctx.data);
    let (a, b, date) = (ch.from, ch.to, ch.date);
    let info = &mut w.info;
    let gone: Vec<(RegionId, f64, Date)> = info.lands[a.i()].shutdowns.iter().filter(|s| ch.has(s.0)).copied().collect();
    info.lands[a.i()].shutdowns.retain(|s| !ch.has(s.0));
    if !ch.founded && !ch.ended { return; }
    if ch.founded {
        info.lands[b.i()] = InfoLand { sway: info.lands[a.i()].sway.clone(), usual: info.lands[a.i()].usual.clone(), ..Default::default() };
        info.lands[b.i()].shutdowns = gone;
        for n in &mut info.list { if let Some(s) = n.spot(a).cloned() && n.spot(b).is_none() { n.spots.push(Spot { country: b, since: date, hushed: 0.0, leak: 0.0, told: 0, ..s }); } }
    }
    if ch.ended {
        for n in &mut info.list {
            if let Some(i) = n.spots.iter().position(|s| s.country == a) {
                let mut s = n.spots.remove(i);
                if n.spot(b).is_none() { for x in &mut s.belief { *x *= ch.people; } s.reach *= ch.people; s.country = b; s.since = date; n.spots.push(s); }
            }
            let of_a = |e: E| match e { E::Party(c, _) | E::Media(c, _) | E::Agency(c, _) | E::Group(c, _) | E::Industry(c, _) | E::Country(c) => c == a, _ => false };
            if of_a(n.origin) { n.origin = E::Country(b); }
            if n.home != a { continue; }
            n.home = b;
            if of_a(n.subject) { n.subject = E::Country(b); }
            if n.other.is_some_and(of_a) { n.other = Some(E::Country(b)); }
        }
        for c in &mut info.campaigns { if (c.actor == a || c.target == a) && c.until > date { c.until = date; } }
        info.lands[a.i()] = InfoLand::default();
        info.unmasked.retain(|u| u.by != a && u.against != a);
    }
    crowd(w, b, rs);
}

fn crowd(w: &mut World, c: CountryId, rs: &'static Rules) {
    let mut sum = [0.0; 10];
    for s in w.info.list.iter().filter_map(|n| n.spot(c)) { for (x, y) in sum.iter_mut().zip(s.belief) { *x += y; } }
    for n in &mut w.info.list { if let Some(s) = n.spot_mut(c) { for (g, x) in s.belief.iter_mut().enumerate() { if sum[g] > rs.spread.budget { *x *= rs.spread.budget / sum[g]; } } } }
}
