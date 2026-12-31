use crate::{rules::{Rules, rules}, book::*, facts::*};
use ni_core::prelude::*;
use ni_people::make::{Maker, Spec};
use EntityRef as E;

pub const KINDS: [Band; 4] = [Band::Insurgency, Band::Separatist, Band::Jihadist, Band::Cartel];
pub fn slot(b: Band) -> usize { match b { Band::Insurgency | Band::Militia => 0, Band::Separatist => 1, Band::Jihadist => 2, Band::Cartel | Band::Mercenary => 3 } }

pub fn drive(w: &World, d: &GameData, r: RegionId) -> f64 {
    let rule = rules(d);
    let known = ni_nations::territory::known(d, r).map_or(0.0, |k| if d.find_country(&k.iso3).is_some_and(|c| w.country(c).alive()) { 0.0 } else { k.drive });
    let ruled = w.territory.rule.get(&r);
    (known + rule.onset.drive_ruled * ruled.map_or(0.0, |x| x.drive)) * (1.0 - rule.onset.drive_autonomy * w.territory.autonomy(r))
}
pub fn terms(f: &Facts, o: &Odds) -> Vec<(&'static str, f64)> {
    vec![("why.conflict.weak", o.weak * f.weak), ("why.conflict.poor", o.poor * f.poor), ("why.conflict.excluded", o.excluded * f.excluded), ("why.conflict.people", o.people * f.people), ("why.conflict.faith", o.sunni * f.sunni)]
}
pub fn risk(d: &GameData, f: &Facts, band: Band) -> f64 { let o = book(d).odds(slot(band)); o.weak * f.weak + o.poor * f.poor }
pub fn hazard(rule: &Rules, b: &Book, f: &Facts, k: usize) -> f64 {
    let o = b.odds(k);
    (o.constant + terms(f, o).iter().map(|x| x.1).sum::<f64>() + f.shock).min(rule.onset.hazard_most).exp() * if k < 3 { b.model.unlisted } else { 1.0 } * if k == 2 { f.muslims / (f.muslims + rule.onset.muslims_half) } else { 1.0 }
}
fn gangs(w: &World, c: CountryId) -> f64 { w.gangs.iter().filter_map(|g| g.presence.iter().find(|p| p.0 == c).map(|p| p.1 * g.power)).sum::<f64>() }

pub fn pull(w: &World, d: &GameData, c: &Country, r: &Region, k: usize) -> f64 {
    let rule = rules(d);
    let b = book(d);
    let n = r.pop.total().max(1.0).sqrt();
    let angry = r.groups.iter().map(|g| (g.radicalism + (rule.facts.content - g.approval).max(0.0)) * g.size).sum::<f64>() / r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
    let far = if r.id == c.capital { 0.0 } else { rule.onset.far };
    let own = match k { 1 => rule.onset.pull_drive * drive(w, d, r.id) + if disputed(w, r.id) { rule.onset.pull_crisis } else { 0.0 }, 2 => rule.onset.pull_tension * r.pop.faith.tension + r.pop.faith.share[SUNNI], _ => 0.0 };
    let n = if k == 2 { n * r.pop.faith.share[SUNNI..SUNNI + 3].iter().sum::<f64>().max(1e-4) } else { n };
    n * (rule.onset.pull[0] * angry + rule.onset.pull[1] * r.unrest + rule.onset.pull[2] * b.rough(d, r.id) + far + own + rule.onset.pull[3] * w.conflict.scars.get(&r.id).copied().unwrap_or(0.0)).exp()
}
fn disputed(w: &World, r: RegionId) -> bool { w.territory.crises.iter().any(|x| x.ended.is_none() && x.regions.contains(&r) && x.answer.as_deref() != Some("talks")) }
pub fn cause(w: &World, d: &GameData, f: &Facts, c: &Country, r: RegionId, k: usize) -> bool {
    let wish = |r: RegionId| drive(w, d, r) > 0.0;
    let shut_out = f.excluded > 0.0 && (wish(r) || !c.regions.iter().any(|x| wish(x.id)));
    match k {
        0 => !c.politics.regime.democratic() || shut_out || w.conflict.scars.contains_key(&r),
        1 => wish(r) || disputed(w, r) || shut_out && (r != c.capital || c.regions.len() == 1),
        _ => true,
    }
}
fn standing(rule: &Rules, w: &World, c: &Country, r: RegionId, k: usize) -> f64 {
    let same: f64 = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c.id && m.band == KINDS[k] && (c.regions.len() == 1 || m.base(r).is_some())).count() as f64;
    let all: f64 = w.conflict.of(c.id).filter(|m| m.home == c.id && m.phase.armed()).count() as f64;
    1.0 / (1.0 + rule.onset.rivals[0] * same) / (1.0 + rule.onset.rivals[1] * all)
}

pub fn paces(w: &World, d: &GameData, f: &Facts, c: CountryId, k: usize) -> Vec<(RegionId, f64)> {
    let rule = rules(d);
    let co = w.country(c);
    if co.population() < rule.onset.people_least { return vec![]; }
    let crime = if k == 3 { (gangs(w, c) * rule.onset.gangs[0]).min(rule.onset.gangs[1]) } else { 1.0 };
    let all = hazard(rule, book(d), f, k) * crime / 12.0;
    let pulls: Vec<(RegionId, f64)> = co.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| (r.id, pull(w, d, co, r, k))).collect();
    let sum = pulls.iter().map(|x| x.1).sum::<f64>().max(1e-9);
    pulls.into_iter().filter(|(r, _)| cause(w, d, f, co, *r, k)).map(|(r, x)| (r, all * x / sum * standing(rule, w, co, r, k))).collect()
}
pub fn ferment(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    let today = w.date;
    let mut born: Vec<(CountryId, RegionId, usize)> = vec![];
    for c in w.country_ids().collect::<Vec<_>>() {
        let f = &facts[c.i()];
        if w.country(c).population() < rule.onset.people_least { continue; }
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
        let mut why: Vec<(String, f64)> = terms(f, book(ctx.data).odds(k)).into_iter().chain(f.shocks.iter().copied()).map(|(k, v)| (k.to_string(), v)).filter(|x| x.1 > rule.onset.why_from).collect();
        why.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut rng = ctx.rng("conflict.birth", r.0 as u64 * 8 + k as u64);
        let men = rule.onset.born[0] + rule.onset.born[1] * rng.f() * w.region(r).pop.total().max(1.0).log10() / rule.onset.born[2];
        let cause = w.cause(None, &format!("cause.conflict.{}", KINDS[k].id()), args! {"country" => cref(c), "region" => E::Region(r)}, false);
        let id = found(w, ctx, KINDS[k], c, vec![r], men, rule.onset.born_arms, cause, &mut rng);
        w.conflict.get_mut(id).unwrap().why = why.into_iter().take(5).collect();
        let m = w.conflict.get(id).unwrap();
        let e = Event::new("conflict.formed", rule.onset.loud_formed).country(c).entity(E::Region(r)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(c), "region" => E::Region(r), "leader" => m.leader.map(E::Person)}).secret(vec![c]);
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
    let rule = rules(ctx.data);
    let role = match band { Band::Cartel => Role::Criminal, Band::Jihadist => Role::Cleric, Band::Militia | Band::Mercenary => Role::Officer, _ => Role::Activist };
    let seed = Rng::derive(ctx.seed, ctx.tick, "conflict.leader", rng.next_u64());
    let p = Maker::new(w, ctx.data, c, seed).person(w, role, Spec { region: Some(r), influence: rule.onset.leader_influence, wealth: rule.onset.leader_wealth, ..Default::default() });
    let home = E::Country(c);
    let x = w.person_mut(p);
    if !matches!(band, Band::Militia | Band::Mercenary) { x.opinion.insert(home, rule.onset.leader_opinion); x.traits.courage = x.traits.courage.max(rule.onset.leader_courage); x.traits.aggression = x.traits.aggression.max(rule.onset.leader_aggression); }
    p
}
pub fn found(w: &mut World, ctx: &Ctx, band: Band, c: CountryId, regions: Vec<RegionId>, men: f64, arms: f64, cause: CauseId, rng: &mut Rng) -> u32 {
    let rule = rules(ctx.data);
    let leader = head(w, ctx, band, c, regions[0], rng);
    let title = name(w, ctx.data, band, Some(leader), regions[0], rng);
    let acc = w.country_mut(c).econ.ledger.open(AccKind::Gang, false);
    let faith = (band == Band::Jihadist).then(|| { let s = &w.region(regions[0]).pop.faith.share; if s[SUNNI] + s[SUNNI + 2] >= s[SUNNI + 1] { SUNNI as u8 } else { SUNNI as u8 + 1 } });
    let state = (band == Band::Separatist).then(|| ni_nations::territory::known(ctx.data, regions[0]).map(|k| k.iso3.clone())).flatten();
    let gang = (band == Band::Cartel).then(|| w.gangs.iter().filter(|g| g.home == c).max_by(|a, b| a.power.total_cmp(&b.power).then(b.id.cmp(&a.id))).map(|g| g.id)).flatten();
    let appeal = rule.onset.appeal[slot(band)];
    let bases = regions.iter().map(|r| Base { region: *r, support: appeal.map(|x| rule.onset.born_support * x), hold: 0.0, cap: 0.0 }).collect();
    let (id, today) = (w.conflict.id(), w.date);
    let [t, p, l, q] = w.conflict.spread;
    let p = if band == Band::Cartel { q } else { p };
    let (tilt, room, lean) = ((t[0] + t[1] * rng.normal()).exp(), (p[0] - book(ctx.data).model.selection * p[1] + p[1] * rng.normal()).exp(), l[0]);
    w.conflict.movements.push(Movement { id, name: title, band, home: c, leader: Some(leader), founded: today, since: today, fighters: men, peak: men, arms, unity: rule.onset.unity, acc, faith, state, gang, bases, funded: 1.0, tilt, room, lean, grip: rule.fight.grip_none, tempo: rule.fight.tempo * rng.normal(), cause, ..Default::default() });
    id
}
pub fn appeal(rule: &Rules, b: Band) -> [f64; 10] { rule.onset.appeal[slot(b)] }
