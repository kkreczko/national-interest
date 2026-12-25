use crate::{borders, diplomacy, orgs, pacts, war};
use ni_core::prelude::*;

pub fn relate(w: &mut World, a: CountryId, b: CountryId, score: f64) {
    let gap = score - w.diplomacy.score(a, b);
    diplomacy::shift(w, a, b, gap, 1.0);
    let r = w.diplomacy.rel_mut(a, b);
    r.base = score.clamp(-100.0, 100.0);
}
pub fn pact(w: &mut World, a: CountryId, b: CountryId, kind: TreatyKind, on: bool) {
    if on { diplomacy::sign(w, a, b, kind, false, None); }
    else { w.diplomacy.treaties.retain(|t| !(t.kind == kind && t.members.len() == 2 && t.members.contains(&a) && t.members.contains(&b))); diplomacy::shift(w, a, b, -12.0, 0.6); }
}
pub fn end(w: &mut World, i: usize, terms: &str, winner: CountryId) { war::settle(w, i, terms, winner, 0.0); }
pub fn shut(w: &mut World, ctx: &Ctx, by: CountryId, on: CountryId, matter: Lane, level: Bar, months: i32) -> Result<(), String> {
    let mut o = BorderOrder::new(by, Some(on), matter, level, w.date, "decision");
    if months > 0 { o.until = Some(w.date.plus(months)); }
    borders::check(w, &o)?;
    borders::impose(w, ctx, o, "decision");
    Ok(())
}

pub fn wall(w: &mut World, ctx: &Ctx, by: CountryId, all: bool, months: i32) -> usize {
    let lanes: &[Lane] = if all { &[Lane::People, Lane::Goods, Lane::Ports, Lane::Air] } else { &[Lane::People, Lane::Air] };
    let near: Vec<CountryId> = w.country_ids().filter(|x| *x != by && w.country(*x).alive() && borders::adjacent(w, by, *x)).collect();
    let mut n = 0;
    for l in lanes {
        let onto: Vec<Option<CountryId>> = if matches!(l, Lane::People | Lane::Goods) { near.iter().map(|x| Some(*x)).collect() } else { vec![None] };
        for on in onto {
            let mut o = BorderOrder::new(by, on, *l, Bar::Closed, w.date, "decision");
            if months > 0 { o.until = Some(w.date.plus(months)); }
            if borders::check(w, &o).is_ok() { borders::impose(w, ctx, o, "decision"); n += 1; }
        }
    }
    n
}

pub const BLOCS: [&str; 7] = diplomacy::BLOCS;
pub fn blocs(w: &World) -> Vec<String> {
    let mut v: Vec<String> = w.countries.iter().filter(|c| c.alive()).flat_map(|c| c.blocs.iter().cloned()).collect();
    v.extend(BLOCS.map(String::from));
    v.sort();
    v.dedup();
    v
}
pub fn found(w: &mut World, members: &[CountryId], name: &str, union: bool) -> CauseId {
    let by = members[0];
    let since = w.date;
    let cause = w.cause(Some(by), "cause.bloc_founded", args! {"country" => EntityRef::Country(by), "bloc" => name}, false);
    w.diplomacy.founded.push(Founded { name: name.into(), by, union, since, invited: vec![] });
    for c in members { w.country_mut(*c).blocs.push(name.into()); }
    w.diplomacy.treaties.push(Treaty { kind: pacts::kind(union), members: members.to_vec(), since, until: None, name: Some(name.into()), secret: false });
    for (i, a) in members.iter().enumerate() { for b in &members[..i] { diplomacy::shift(w, *a, *b, 7.0, 0.7); } }
    let mut e = Event::new("bloc_founded", 60.0 + 3.0 * members.len().min(8) as f64).country(by).cause(cause).args(args! {"country" => EntityRef::Country(by), "bloc" => name, "n" => members.len()});
    for c in &members[1..] { e = e.country(*c); }
    w.emit(e);
    cause
}
pub fn join(w: &mut World, c: CountryId, bloc: &str) { if !w.country(c).in_bloc(bloc) { diplomacy::enter(w, c, bloc); w.diplomacy.accessions.retain(|x| x.country != c || x.bloc != bloc); } }
pub fn leave(w: &mut World, c: CountryId, bloc: &str) { diplomacy::leave(w, c, bloc); }
pub fn dissolve(w: &mut World, bloc: &str) -> usize {
    let mut n = 0;
    for c in &mut w.countries { let was = c.blocs.len(); c.blocs.retain(|b| b != bloc); n += was - c.blocs.len(); }
    let d = &mut w.diplomacy;
    d.treaties.retain(|t| t.name.as_deref() != Some(bloc));
    d.founded.retain(|f| f.name != bloc);
    d.stands.retain(|s| s.bloc != bloc);
    d.accessions.retain(|a| a.bloc != bloc);
    n
}
pub fn sanctioned(w: &World, by: CountryId, on: CountryId) -> bool { orgs::own_sanctions(w, by, on) > 0 }
pub fn sanction(w: &mut World, ctx: &Ctx, by: CountryId, on: CountryId, scope: &str) {
    let cause = w.cause(Some(by), "cause.sanctions", args! {"from" => EntityRef::Country(by), "to" => EntityRef::Country(on)}, false);
    diplomacy::sanction(w, ctx, by, on, scope, cause);
}
pub fn lift(w: &mut World, by: CountryId, on: CountryId) {
    let k = w.country(on).iso3.clone();
    let un = orgs::causes_on(w, on);
    w.country_mut(by).measures.retain(|m| un.contains(&m.cause) || !matches!(&m.op, LawOp::Embargo { country, .. } if *country == k));
    diplomacy::shift(w, by, on, 18.0, 0.5);
}
pub fn enlist(w: &mut World, c: CountryId, side: CountryId) -> usize {
    let list: Vec<usize> = (0..w.wars.len()).filter(|i| { let x = &w.wars[*i]; let on = |v: &[CountryId], y: CountryId| v.contains(&y); x.until.is_none() && (on(&x.attackers, side) || on(&x.defenders, side)) && !on(&x.attackers, c) && !on(&x.defenders, c) }).collect();
    for i in &list { war::join(w, *i, c, side); }
    list.len()
}
pub fn puppet(w: &mut World, c: CountryId, master: CountryId, on: bool) {
    w.warfare.puppets.retain(|p| p.country != c);
    if !on { diplomacy::shift(w, master, c, 20.0, 0.5); return; }
    let since = w.date;
    w.warfare.puppets.push(Puppet { country: c, master, since });
    diplomacy::sign(w, master, c, TreatyKind::Alliance, false, None);
    diplomacy::sign(w, master, c, TreatyKind::BasingRights, false, None);
    let r = w.diplomacy.rel_mut(master, c);
    (r.score, r.base) = (r.score.max(10.0), r.base.max(10.0));
    let cause = w.cause(Some(master), "cause.god.puppet", args! {"country" => EntityRef::Country(c), "to" => EntityRef::Country(master)}, false);
    w.emit(Event::new("puppet_state", 86.0).country(master).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "master" => EntityRef::Country(master)}));
}
