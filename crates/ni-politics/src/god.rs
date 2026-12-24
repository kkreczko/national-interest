use crate::{elections, government, power, support};
use ni_core::prelude::*;

pub fn regime(w: &mut World, ctx: &Ctx, c: CountryId, now: Regime) { power::regime(w, ctx, c, now, "law.title.revolution"); }

pub fn coup(w: &mut World, ctx: &Ctx, c: CountryId, pillar: u8) {
    let members = power::recruits(w, c, pillar);
    let since = w.date;
    w.country_mut(c).politics.plot = Some(Plot { since, strength: 1.0, exposure: 0.0, pillar, members, foreign: None });
    power::topple(w, ctx, c);
}

pub fn uprising(w: &mut World, ctx: &Ctx, c: CountryId, wins: bool) {
    let p = &mut w.country_mut(c).politics;
    let was = p.pillar_power;
    p.revolt = 10.0;
    if wins { for i in 0..2 { p.pillars[i] = p.pillars[i].min(0.48); } p.pillar_power[0] = 0.01; }
    power::revolt(w, ctx, c);
    if wins { w.country_mut(c).politics.pillar_power = was; }
}

pub fn vote(w: &mut World, ctx: &Ctx, c: CountryId) {
    let p = &w.country(c).politics;
    if p.presidency.is_some() { support::polls(w.country_mut(c)); elections::president(w, ctx, c); }
    match w.country(c).politics.regime { Regime::Presidential if w.country(c).politics.next_election.is_none() => {} Regime::OneParty => elections::congress(w, ctx, c), _ => elections::parliament(w, ctx, c) }
}

pub fn enthrone(w: &mut World, ctx: &Ctx, c: CountryId, who: PersonId) {
    let party = w.person(who).party;
    let p = &mut w.country_mut(c).politics;
    if let Some(i) = party.filter(|i| p.parties.get(*i as usize).is_some_and(Party::live)) { p.government.coalition.retain(|x| *x != i); p.government.coalition.insert(0, i); }
    if let Some(r) = &mut p.ruler { r.person = Some(who); }
    government::install(w, ctx, c, Some(who), "succession");
    let (name, female, born) = { let x = w.person(who); (x.name(), x.female, x.born) };
    if let Some(r) = &mut w.country_mut(c).politics.ruler { (r.name, r.female, r.born) = (name, female, born); }
}

pub fn back(c: &mut Country, party: usize, share: f64) {
    support::fit(c, &[(party, share)]);
    support::settle(c);
    support::polls(c);
}
