use crate::{book::*, facts::*, fight};
use ni_core::prelude::*;
use ni_people::make::{Maker, Spec};
use EntityRef as E;

pub const KINDS: [Band; 4] = [Band::Insurgency, Band::Separatist, Band::Jihadist, Band::Cartel];
const APPEAL: [[f64; 10]; 4] = [
    [0.8, 1.0, 0.7, 0.5, 0.4, 0.25, 0.3, 0.9, 0.35, 1.0],
    [0.8, 0.9, 0.75, 0.8, 0.75, 0.4, 0.6, 1.0, 0.6, 0.9],
    [0.6, 0.8, 0.5, 0.25, 0.2, 0.15, 0.25, 0.7, 0.3, 0.9],
    [0.4, 0.4, 0.3, 0.1, 0.05, 0.1, 0.15, 0.35, 0.05, 0.8],
];
pub fn slot(b: Band) -> usize { match b { Band::Insurgency | Band::Militia => 0, Band::Separatist => 1, Band::Jihadist => 2, Band::Cartel | Band::Mercenary => 3 } }

pub fn drive(w: &World, d: &GameData, r: RegionId) -> f64 {
    let known = ni_nations::territory::known(d, r).map_or(0.0, |k| if d.find_country(&k.iso3).is_some_and(|c| w.country(c).alive()) { 0.0 } else { k.drive });
    let rule = w.territory.rule.get(&r);
    (known + 0.5 * rule.map_or(0.0, |x| x.drive)) * (1.0 - 0.6 * w.territory.autonomy(r))
}
pub fn terms(f: &Facts, o: &Odds) -> Vec<(&'static str, f64)> {
    vec![("why.conflict.weak", o.weak * f.weak), ("why.conflict.poor", o.poor * f.poor), ("why.conflict.excluded", o.excluded * f.excluded), ("why.conflict.people", o.people * f.people), ("why.conflict.faith", o.sunni * f.sunni)]
}
pub fn risk(d: &GameData, f: &Facts, band: Band) -> f64 { let o = book(d).odds(slot(band)); o.weak * f.weak + o.poor * f.poor }
pub fn hazard(b: &Book, f: &Facts, k: usize) -> f64 {
    let o = b.odds(k);
    (o.constant + terms(f, o).iter().map(|x| x.1).sum::<f64>() + f.shock).min(1.5).exp() * if k < 3 { b.model.unlisted } else { 1.0 } * if k == 2 { f.muslims / (f.muslims + 100.0) } else { 1.0 }
}
fn gangs(w: &World, c: CountryId) -> f64 { w.gangs.iter().filter_map(|g| g.presence.iter().find(|p| p.0 == c).map(|p| p.1 * g.power)).sum::<f64>() }

pub fn pull(w: &World, d: &GameData, c: &Country, r: &Region, k: usize) -> f64 {
    let b = book(d);
    let n = r.pop.total().max(1.0).sqrt();
    let angry = r.groups.iter().map(|g| (g.radicalism + (0.4 - g.approval).max(0.0)) * g.size).sum::<f64>() / r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
    let far = if r.id == c.capital { 0.0 } else { 0.4 };
    let own = match k { 1 => 3.0 * drive(w, d, r.id) + if w.territory.crises.iter().any(|x| x.ended.is_none() && x.regions.contains(&r.id) && x.answer.as_deref() != Some("talks")) { 1.5 } else { 0.0 }, 2 => 1.5 * r.pop.faith.tension + r.pop.faith.share[SUNNI], _ => 0.0 };
    let n = if k == 2 { n * r.pop.faith.share[SUNNI..SUNNI + 3].iter().sum::<f64>().max(1e-4) } else { n };
    n * (1.5 * angry + 0.8 * r.unrest + 0.6 * b.rough(d, r.id) + far + own + 0.8 * w.conflict.scars.get(&r.id).copied().unwrap_or(0.0)).exp()
}
fn standing(w: &World, c: &Country, r: RegionId, k: usize) -> f64 {
    let same: f64 = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c.id && m.band == KINDS[k] && (c.regions.len() == 1 || m.base(r).is_some())).count() as f64;
    let all: f64 = w.conflict.of(c.id).filter(|m| m.home == c.id && m.phase.armed()).count() as f64;
    1.0 / (1.0 + 2.0 * same) / (1.0 + 0.3 * all)
}

pub fn paces(w: &World, d: &GameData, f: &Facts, c: CountryId, k: usize) -> Vec<(RegionId, f64)> {
    let co = w.country(c);
    if co.population() < 100.0 { return vec![]; }
    let crime = if k == 3 { (gangs(w, c) * 1.6).min(1.6) } else { 1.0 };
    let all = hazard(book(d), f, k) * crime / 12.0;
    let pulls: Vec<(RegionId, f64)> = co.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| (r.id, pull(w, d, co, r, k))).collect();
    let sum = pulls.iter().map(|x| x.1).sum::<f64>().max(1e-9);
    pulls.into_iter().map(|(r, x)| (r, all * x / sum * standing(w, co, r, k))).collect()
}
pub fn ferment(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let today = w.date;
    let mut born: Vec<(CountryId, RegionId, usize)> = vec![];
    for c in w.country_ids().collect::<Vec<_>>() {
        let f = &facts[c.i()];
        if w.country(c).population() < 100.0 { continue; }
        for k in 0..4 {
            for (r, pace) in paces(w, ctx.data, f, c, k) {
                let seed = w.seed;
                let x = w.conflict.ferment.entry(r).or_insert_with(|| { let mut x = Ferment::default(); for i in 0..4 { x.limit[i] = -(1.0 - Rng::derive(seed, 0, "conflict.cell", r.0 as u64 * 8 + i as u64).f()).ln(); } x });
                x.stock[k] += pace;
                x.pace[k] = pace * 12.0;
                if x.stock[k] >= x.limit[k] {
                    x.stock[k] = 0.0;
                    x.limit[k] = -(1.0 - Rng::derive(seed, today.0 as u64, "conflict.next", r.0 as u64 * 8 + k as u64).f()).ln();
                    born.push((c, r, k));
                }
            }
        }
    }
    for (c, r, k) in born {
        let f = &facts[c.i()];
        let mut why: Vec<(String, f64)> = terms(f, book(ctx.data).odds(k)).into_iter().chain(f.shocks.iter().copied()).map(|(k, v)| (k.to_string(), v)).filter(|x| x.1 > 0.05).collect();
        why.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut rng = ctx.rng("conflict.birth", r.0 as u64 * 8 + k as u64);
        let men = 60.0 + 240.0 * rng.f() * w.region(r).pop.total().max(1.0).log10() / 4.0;
        let cause = w.cause(None, &format!("cause.conflict.{}", KINDS[k].id()), args! {"country" => cref(c), "region" => E::Region(r)}, false);
        let id = found(w, ctx, KINDS[k], c, vec![r], men, 0.25, cause, &mut rng);
        w.conflict.get_mut(id).unwrap().why = why.into_iter().take(5).collect();
        let m = w.conflict.get(id).unwrap();
        let e = Event::new("conflict.formed", 34.0).country(c).entity(E::Region(r)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(c), "region" => E::Region(r), "leader" => m.leader.map(E::Person)}).secret(vec![c]);
        w.emit(e);
    }
}

pub fn name(w: &World, d: &GameData, band: Band, leader: Option<PersonId>, place: RegionId, rng: &mut Rng) -> String {
    let list = &book(d).names[band.id()];
    let last = |l: &str| leader.map_or(String::new(), |p| spelled(&w.person(p).last, l).to_string());
    let months = &book(d).names["months"];
    for _ in 0..12 {
        let raw = &list[rng.below(list.len())];
        let (day, month) = (1 + rng.below(28), &months[rng.below(12)]);
        let out = both(|l| spelled(raw, l).replace("{last}", &last(l)).replace("{day}", &day.to_string()).replace("{month}", spelled(month, l)));
        if !w.conflict.movements.iter().any(|m| m.name == out) { return out; }
    }
    let turn = w.conflict.next as usize;
    let branch = |k: usize| both(|l| format!("{} – {}", spelled(&list[(turn + k) % list.len()], l).replace("{day}", "1").replace("{month}", spelled(&months[4], l)).replace("{last}", &last(l)), w.name(d, E::Region(place), l)));
    (0..list.len()).map(branch).find(|x| !w.conflict.movements.iter().any(|m| m.name == *x)).unwrap_or_else(|| both(|l| format!("{} {}", spelled(&branch(0), l), turn)))
}
pub fn head(w: &mut World, ctx: &Ctx, band: Band, c: CountryId, r: RegionId, rng: &mut Rng) -> PersonId {
    let role = match band { Band::Cartel => Role::Criminal, Band::Jihadist => Role::Cleric, Band::Militia | Band::Mercenary => Role::Officer, _ => Role::Activist };
    let seed = Rng::derive(ctx.seed, ctx.tick, "conflict.leader", rng.next_u64());
    let p = Maker::new(w, ctx.data, c, seed).person(w, role, Spec { region: Some(r), influence: 0.35, wealth: 3.0, ..Default::default() });
    let home = E::Country(c);
    let x = w.person_mut(p);
    if !matches!(band, Band::Militia | Band::Mercenary) { x.opinion.insert(home, -0.8); x.traits.courage = x.traits.courage.max(0.5); x.traits.aggression = x.traits.aggression.max(0.45); }
    p
}
pub fn found(w: &mut World, ctx: &Ctx, band: Band, c: CountryId, regions: Vec<RegionId>, men: f64, arms: f64, cause: CauseId, rng: &mut Rng) -> u32 {
    let leader = head(w, ctx, band, c, regions[0], rng);
    let title = name(w, ctx.data, band, Some(leader), regions[0], rng);
    let acc = w.country_mut(c).econ.ledger.open(AccKind::Gang, false);
    let faith = (band == Band::Jihadist).then(|| { let s = &w.region(regions[0]).pop.faith.share; if s[SUNNI] + s[SUNNI + 2] >= s[SUNNI + 1] { SUNNI as u8 } else { SUNNI as u8 + 1 } });
    let state = (band == Band::Separatist).then(|| ni_nations::territory::known(ctx.data, regions[0]).map(|k| k.iso3.clone())).flatten();
    let gang = (band == Band::Cartel).then(|| w.gangs.iter().filter(|g| g.home == c).max_by(|a, b| a.power.total_cmp(&b.power).then(b.id.cmp(&a.id))).map(|g| g.id)).flatten();
    let appeal = APPEAL[slot(band)];
    let bases = regions.iter().map(|r| Base { region: *r, support: appeal.map(|x| 0.12 * x), hold: 0.0, cap: 0.0 }).collect();
    let (id, today) = (w.conflict.id(), w.date);
    let [t, p, l, q] = w.conflict.spread;
    let p = if band == Band::Cartel { q } else { p };
    let (tilt, room, lean) = ((t[0] + t[1] * rng.normal()).exp(), (p[0] - book(ctx.data).model.selection * p[1] + p[1] * rng.normal()).exp(), l[0]);
    w.conflict.movements.push(Movement { id, name: title, band, home: c, leader: Some(leader), founded: today, since: today, fighters: men, peak: men, arms, unity: 0.8, acc, faith, state, gang, bases, funded: 1.0, tilt, room, lean, grip: 0.35, tempo: fight::TEMPO * rng.normal(), cause, ..Default::default() });
    id
}
pub fn appeal(b: Band) -> [f64; 10] { APPEAL[slot(b)] }
