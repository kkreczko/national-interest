use crate::{demands::{believed, read, rules, shame, shelter, wish}, diplomacy::shift, menace::{Field, book}, orgs, power::*};
use ni_core::model::nations::{Did, Stood};
use ni_core::prelude::*;

pub fn note(w: &mut World, by: CountryId, friend: CountryId, did: Did) {
    let on = w.date;
    if !w.diplomacy.deeds.iter().any(|x| x.by == by && x.friend == friend && x.did == did && x.on == on) { w.diplomacy.deeds.push(Stood { by, friend, did, on }); }
}
pub fn record(w: &World, by: CountryId) -> f64 {
    let count = |did: Did| w.diplomacy.deeds.iter().filter(|x| x.by == by && x.did == did).count() as f64;
    (1.0 + count(Did::Fought)) / (2.0 + count(Did::Fought) + count(Did::Stayed))
}
fn beaten(theirs: f64, ours: f64) -> f64 { let r = theirs / ours.max(1e-6); r / (1.0 + r) }
fn stake(w: &World, d: &GameData, f: &Field, me: CountryId, friend: CountryId) -> f64 {
    let (k, c) = (rules(d), w.country(me));
    let warm = ((w.diplomacy.score(me, friend) - k.friend) / (100.0 - k.friend)).clamp(0.0, 1.0);
    let land = k.land[1] * warm * (wish(d, c, "security") * f.nearness(w, book(d), friend, me) + k.land_creed * wish(d, c, "ideology"));
    land + wish(d, c, "security") * shelter(w, f, me, friend) + wish(d, c, "growth") * k.trade * trade_share(w, me, friend)
}
pub fn grounds(w: &World, d: &GameData, f: &Field, me: CountryId, friend: CountryId, foe: CountryId) -> Vec<(&'static str, f64)> {
    let pact = allied(w, me, friend);
    if me == friend || me == foe || allied(w, me, foe) || !w.country(me).alive() || !pact && w.diplomacy.score(me, friend) <= rules(d).friend { return vec![]; }
    let (k, c) = (rules(d), w.country(me));
    let theirs = known_strength(w, d, me, foe) * f.arrival(w, book(d), foe, friend);
    let own = known_strength(w, d, me, friend);
    let (alone, joined) = (beaten(theirs, own), beaten(theirs, own + f.power(me) * reach(w, &f.near, me, friend)));
    let effort = k.effort.iter().map(|e| wish(d, c, e.0) * e.1).sum::<f64>();
    let capital = k.capital.join[usize::from(!c.politics.regime.democratic())] * orgs::war_price(w, foe);
    vec![
        ("why.protect.saved", (alone - joined) * stake(w, d, f, me, friend)),
        ("why.protect.word", if pact { -shame(w, d, me, "war") } else { 0.0 }),
        ("why.protect.effort", -joined * effort - crate::brain::effort(c, capital)),
        ("why.protect.trade", -wish(d, c, "growth") * k.trade * trade_share(w, me, foe)),
        ("why.protect.defeat", -wish(d, c, "security") * k.defeat * joined),
        ("why.protect.bomb", -wish(d, c, "security") * k.atom * ni_military::nuclear::fear(w, me, foe)),
    ]
}
pub fn worth(w: &World, d: &GameData, f: &Field, me: CountryId, friend: CountryId, foe: CountryId) -> Option<f64> {
    let v = grounds(w, d, f, me, friend, foe);
    (!v.is_empty()).then(|| v.iter().map(|x| x.1).sum())
}
pub struct Help { pub who: CountryId, pub sure: f64, pub force: f64 }
pub fn expected(w: &World, d: &GameData, f: &Field, eye: CountryId, friend: CountryId, foe: CountryId) -> Vec<Help> {
    w.country_ids().filter_map(|x| {
        let force = known_strength(w, d, eye, x) * reach(w, &f.near, x, friend);
        if at_war(w, x, foe) && x != friend { return Some(Help { who: x, sure: 1.0, force }); }
        let v = worth(w, d, f, x, friend, foe)?;
        let sure = believed(record(w, x), read(w, d, eye, x, "protector", v));
        Some(Help { who: x, sure, force })
    }).collect()
}
pub fn guardians(w: &World, d: &GameData, f: &Field, eye: CountryId, friend: CountryId, foe: CountryId) -> (f64, f64) {
    expected(w, d, f, eye, friend, foe).iter().fold((0.0, 0.0f64), |a, h| (a.0 + h.sure * h.force, a.1.max(h.sure * ni_military::nuclear::fear(w, foe, h.who))))
}
pub fn call(w: &mut World, ctx: &Ctx, i: usize) {
    let f = Field::new(w, ctx.data);
    let (foe, friend, first) = { let x = &w.wars[i]; (x.attackers[0], x.defenders[0], x.since == w.date) };
    for x in w.country_ids().collect::<Vec<_>>() {
        if w.wars[i].attackers.contains(&x) || w.wars[i].defenders.contains(&x) { continue; }
        let pact = allied(w, x, friend);
        if pact && allied(w, x, foe) { if first { shift(w, friend, x, -20.0, 0.5); } continue; }
        let Some(v) = worth(w, ctx.data, &f, x, friend, foe) else { continue };
        if crate::diplomacy::answers_himself(w, x) || crate::diplomacy::by_model(w, x) {
            if first && (pact || v > 0.0) { crate::diplomacy::offer(w, friend, x, OfferKind::CallToArms { war: i as u32 }); }
        } else if v > 0.0 { crate::war::join(w, i, x, friend); }
        else if first && pact { stayed(w, ctx.data, x, friend); }
    }
}
pub fn stayed(w: &mut World, d: &GameData, x: CountryId, friend: CountryId) {
    let k = rules(d);
    note(w, x, friend, Did::Stayed);
    shift(w, friend, x, -20.0, 0.5);
    let r = &mut w.diplomacy.resolve[x.i()];
    *r = (*r - k.shame.war).max(k.word_least[0]);
}
pub fn month(w: &mut World, ctx: &Ctx) {
    for i in 0..w.wars.len() { if w.wars[i].until.is_none() && w.wars[i].since < w.date { call(w, ctx, i); } }
}
