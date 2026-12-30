use crate::ops::{die, public_event};
use crate::rules::{Rules, rules};
use crate::vitals::{Illness, book, care, chief, fatality, hazard, notables, of, pass_away, treat};
use EntityRef as E;
use ni_core::prelude::*;

struct Case { who: PersonId, group: usize, followed: bool, table: f64, frail: f64, ills: Vec<(String, f64)> }
#[derive(Clone, Copy, Default)]
struct Peers { count: f64, table: f64, risk: f64 }

fn living(p: &Person) -> bool { !matches!(p.status, LifeStatus::Dead | LifeStatus::Missing) }

pub fn table(w: &World, d: &GameData, p: &Person) -> f64 {
    let (sex, passed) = (p.female as usize, (w.date.month() - 1) as f64 / 12.0);
    let ages = Folk::age(p.age(w.date).max(0) as usize, passed);
    let read = |rates: &[f64], unit: f64| ages.iter().map(|(a, share)| rates[*a] * unit * share).sum::<f64>();
    let now = &w.country(p.country).society.folk.now[sex];
    if now.len() == LIFE_AGES { return read(now, 1.0); }
    let book = folk_book(d);
    let year = w.date.year();
    let start = book.of(&d.countries[p.country.i()].iso3, year).map(|s| if sex == 0 { &s.2 } else { &s.3 });
    read(start.unwrap_or_else(|| &book.best[&book.near(year)][sex]), 1e-6)
}

pub fn standing(d: &GameData, p: &Person) -> f64 {
    if !p.served && !p.governs() { return 1.0; }
    let rule = &rules(d).vitals;
    rule.standing.get(&d.countries[p.country.i()].iso3).copied().unwrap_or(rule.standing_else)
}

fn illnesses(w: &World, d: &GameData, p: &Person, usual: f64, rs: &'static Rules) -> Vec<(String, f64)> {
    let rule = &rs.vitals;
    let top = p.office.is_some() || chief(w, p.country) == Some(p.id);
    let help = (treat(w, p.id, top, rs) - care(w, p.country, false, rs) + usual).clamp(0.0, 1.0);
    let lasting = p.vitals.ills.iter().filter_map(|z| of(d, &z.kind).map(|i| (z.kind.clone(), 12.0 * i.death * z.grade.powi(rule.chronic_power) * (rule.chronic_help - help))));
    let sudden = |i: &Illness| (i.id.clone(), hazard(p, i, w.date, rs) * fatality(p, i, help, w.date, rs));
    lasting.chain(book(d).iter().filter(|i| !i.chronic).map(sudden)).collect()
}

fn cases(w: &World, d: &GameData, rs: &'static Rules) -> Vec<Case> {
    let followed: std::collections::HashSet<PersonId> = notables(w).into_iter().collect();
    let homes: Vec<f64> = followed.iter().map(|x| care(w, w.person(*x).country, false, rs)).collect();
    let usual = homes.iter().sum::<f64>() / homes.len().max(1) as f64;
    let frailty = &rs.vitals.frailty;
    w.people.iter().filter(|p| living(p)).map(|p| {
        let followed = followed.contains(&p.id);
        Case {
            who: p.id,
            group: Folk::age(p.age(w.date).max(0) as usize + 1, 0.0)[0].0,
            followed,
            table: table(w, d, p) * standing(d, p),
            frail: (frailty[0] - p.health) * (1.0 + frailty[1] * p.stress),
            ills: if followed { illnesses(w, d, p, usual, rs) } else { vec![] },
        }
    }).collect()
}

pub fn risks(w: &World, d: &GameData) -> Vec<(PersonId, f64, Vec<(String, f64)>)> {
    let list = cases(w, d, rules(d));
    let mut peers = [[Peers::default(); LIFE_AGES]; 2];
    for c in &list { let g = &mut peers[c.followed as usize][c.group]; g.count += 1.0; g.table += c.table; }
    let weight = |c: &Case, g: &Peers| c.frail + c.ills.iter().map(|x| x.1).sum::<f64>() * g.count / g.table;
    for c in &list { let g = peers[c.followed as usize][c.group]; peers[c.followed as usize][c.group].risk += c.table * weight(c, &g); }
    list.into_iter().map(|c| {
        let g = &peers[c.followed as usize][c.group];
        let yearly = c.table * weight(&c, g) * g.table / g.risk;
        let mut parts = vec![(String::new(), c.frail * g.table / g.count)];
        parts.extend(c.ills);
        (c.who, yearly, parts)
    }).collect()
}

fn part(w: &mut World, x: PersonId, rs: &'static Rules) {
    let rule = &rs.react;
    let p = w.person(x);
    let (c, infl, age, was) = (p.country, p.influence, p.age(w.date), p.active());
    die(w, x, None, rs);
    if was && infl > rule.died_from { public_event(w, &[c], "people.died", rule.died_loud[0] + rule.died_loud[1] * infl, args! {"who" => E::Person(x), "age" => age}, &[E::Person(x)], None); }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    for p in &mut w.people { p.served |= p.governs(); }
    let followed: std::collections::HashSet<PersonId> = notables(w).into_iter().collect();
    for (x, yearly, parts) in risks(w, ctx.data) {
        let mut rng = ctx.rng("people.death", x.0 as u64);
        if !rng.chance(1.0 - (-yearly / 12.0).exp()) { continue; }
        if !followed.contains(&x) { part(w, x, rs); continue; }
        let of_what = rng.weighted(&parts.iter().map(|p| p.1).collect::<Vec<_>>()).map(|i| parts[i].0.as_str()).filter(|k| !k.is_empty());
        pass_away(w, x, of_what, rs);
    }
}
