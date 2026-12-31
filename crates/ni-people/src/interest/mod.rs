pub mod acts;
pub mod chest;
pub mod deals;
pub mod giving;
pub mod offers;
pub mod play;
pub mod purse;
pub mod risk;
pub mod shop;
pub mod view;
use crate::rules::rules;
pub use acts::{actions, apply, owns, preview};
use crate::make::{clamp01, policy};
use ni_core::prelude::*;

pub fn lawless(w: &World, d: &GameData, c: CountryId) -> f64 {
    let rule = &rules(d).law;
    let n = w.country(c).clean();
    let v = |k: &str| policy(w, d, c, k);
    let shadow = w.country(c).econ.m.shadow_share;
    let reform = v("anticorruption") - USUAL * w.country(c).bureaus.clean0;
    clamp01(1.0 - rule.lawless[0] * n - rule.lawless[1] * v("judicial_independence") - rule.lawless[2] * v("press_freedom") - rule.lawless[3] * v("lobbying_transparency") + rule.lawless[4] * (shadow - rule.lawless[5]) - rule.lawless[6] * reform)
}
pub fn strength(w: &World, d: &GameData, c: CountryId) -> f64 {
    let rule = &rules(d).law;
    let v = |k: &str| policy(w, d, c, k);
    let able = w.country(c).able();
    clamp01(rule.strength[0] * v("anticorruption") + rule.strength[1] * v("judicial_independence") + rule.strength[2] * v("press_freedom") + rule.strength[3] * able)
}
pub fn fit(w: &mut World) { let n = w.countries.len(); w.interest.lands.resize_with(n, LandInterest::default); }
pub fn leader(w: &World, c: CountryId) -> Option<PersonId> { crate::vitals::chief(w, c).filter(|p| w.person(*p).status != LifeStatus::Dead) }
pub fn played(w: &World, c: CountryId) -> bool { matches!(w.country(c).controller, Controller::Player { .. }) }

fn begin(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    purse::seed(w, ctx, true);
    w.interest.ready = true;
    for c in w.country_ids() {
        let (fx, now, unit) = (w.country(c).econ.m.fx, w.date, crate::make::income_unit(w, c));
        let l = leader(w, c);
        let rot = lawless(w, ctx.data, c);
        let share = l.map_or(0.0, |p| offers::habit(w, p, rot, rs));
        let x = &mut w.interest.lands[c.i()];
        *x = LandInterest { leader: l.unwrap_or_default(), since: now, fx, unit, last_offer: now.plus(-1), kickback: share, ..Default::default() };
    }
    for c in w.country_ids() { if played(w, c) { w.interest.lands[c.i()].kickback = 0.0; } }
    risk::whisper(w, ctx);
}
pub fn opening(w: &mut World, ctx: &Ctx) {
    if w.interest.off { return; }
    fit(w);
    if !w.interest.ready { begin(w, ctx); }
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    if w.interest.off { return; }
    fit(w);
    if !w.interest.ready { begin(w, ctx); }
    purse::month(w, ctx);
    risk::changes(w, ctx);
    let hold: Vec<CountryId> = w.country_ids().filter(|c| w.country(*c).full()).collect();
    play::fills(w, rs);
    risk::watch(w, ctx);
    offers::expire(w, ctx);
    for c in &hold { offers::month(w, ctx, *c); }
    for c in &hold { play::month(w, ctx, *c); }
    chest::audit(w, ctx);
    deals::month(w, ctx);
    shop::month(w, ctx);
    risk::month(w, ctx);
}

pub fn territory(w: &mut World, _ctx: &Ctx, ch: &Change) {
    let rs = rules(_ctx.data);
    fit(w);
    if !w.interest.on() { return; }
    let k = crate::ops::fx(w, ch.from, ch.to, 1.0);
    let (a, b) = (ch.from, ch.to);
    for p in w.people.iter_mut().filter(|p| p.country == b && p.fortune.assets.iter().any(|x| x.place == a) && !p.fortune.assets.iter().any(|x| x.place == b)) {
        purse::absorb(p, rs);
        for x in &mut p.fortune.assets { if x.place == a { x.place = b; } x.value *= k; }
        p.fortune.shares *= k;
        purse::settle(p);
    }
    if ch.ended { w.interest.offers.retain(|o| o.country != a); for x in &mut w.interest.deals { if x.country == a { x.country = b; } } w.interest.probes.retain(|p| p.country != a || !p.stage.open()); }
}
