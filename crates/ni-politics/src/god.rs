use crate::{brand, elections, government, parties, power, support};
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

fn monarch(w: &World, x: PersonId, heir: Option<PersonId>, clarity: f64) -> Ruler {
    let q = w.person(x);
    let heir = heir.map(|h| { let h = w.person(h); Heir { person: Some(h.id), name: h.name(), female: h.female, born: h.born } });
    Ruler { person: Some(x), name: q.name(), female: q.female, born: q.born, heir, clarity, ..Default::default() }
}
pub fn crown(w: &mut World, ctx: &Ctx, c: CountryId, who: PersonId, heir: Option<PersonId>, clarity: f64) {
    let r = monarch(w, who, heir, clarity);
    let name = r.name.clone();
    let p = &mut w.country_mut(c).politics;
    p.ruler = Some(r);
    p.succession = Succession::default();
    let (now, sides) = (p.regime, p.government.coalition.clone());
    if now.democratic() { government::staff(w, c); }
    else if matches!(now, Regime::AbsoluteMonarchy | Regime::Theocracy) { government::change(w, ctx, c, sides, Some((Some(who), name)), "succession", None); }
    else { enthrone(w, ctx, c, who); }
}

pub fn has_room(c: &Country) -> bool { parties::room(&c.politics) }
pub fn free_name(d: &GameData, c: &Country, name: &str) -> bool { brand::allowed(d, name) && !c.politics.parties.iter().any(|p| p.live() && [&p.name_pl, &p.name_en].iter().any(|n| n.eq_ignore_ascii_case(name.trim()))) }
pub fn kinds() -> &'static [&'static str] { &parties::KINDS }

pub struct Club { pub kind: String, pub views: Views, pub founder: PersonId, pub names: [String; 2], pub share: f64 }
pub fn party(w: &mut World, ctx: &Ctx, c: CountryId, x: &Club) -> usize {
    let cause = w.cause(None, "cause.party_founded", args! {"who" => EntityRef::Person(x.founder), "country" => EntityRef::Country(c), "group" => EntityRef::Group(c, 0)}, false);
    let i = parties::create(w, ctx, c, &parties::Seed { kind: x.kind.clone(), views: x.views, founder: Some(x.founder), name: Some(x.names[1].clone()), money: 0.1, cause: Some(cause), buzz: 0.4, ..Default::default() }) as usize;
    if !x.names[0].trim().is_empty() { w.country_mut(c).politics.parties[i].name_pl = x.names[0].trim().chars().take(60).collect(); }
    parties::enter(w, ctx, c, i, x.share);
    back(w.country_mut(c), i, x.share);
    i
}
pub fn govern(w: &mut World, ctx: &Ctx, c: CountryId, party: u8) {
    vote(w, ctx, c);
    let q = &w.country(c).politics.parties[party as usize];
    let (who, name) = (q.leader, q.leader_name.clone());
    let face = who.map(|x| w.person(x)).map(|x| (x.female, x.born));
    let year = w.date.year();
    let p = &mut w.country_mut(c).politics;
    if let Some(x) = &mut p.presidency { (x.person, x.name, x.female, x.party) = (who, name.clone(), face.is_some_and(|f| f.0), Some(party)); }
    if let Some(r) = p.ruler.as_mut().filter(|_| matches!(p.regime, Regime::OneParty | Regime::Junta | Regime::Autocracy)) { *r = Ruler { person: who, name: name.clone(), female: face.is_some_and(|f| f.0), born: face.map_or(year - 55, |f| f.1), heir: None, clarity: 0.2, ..Default::default() }; }
    government::change(w, ctx, c, vec![party], Some((who, name)), "election", None);
}
pub fn outlaw(w: &mut World, ctx: &Ctx, c: CountryId, party: u8, on: bool) { parties::ban(w, ctx, c, party, on); }
pub fn call(w: &mut World, c: CountryId, months: i32) {
    let when = w.date.plus(months);
    let p = &mut w.country_mut(c).politics;
    if p.next_election.is_some() || !matches!(p.regime, Regime::Presidential) { p.next_election = Some(when); }
    if let Some(x) = &mut p.presidency { x.next = when; }
}
