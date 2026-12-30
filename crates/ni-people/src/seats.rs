use crate::rules::{Rules, rules};
use crate::make::*;
use ni_core::prelude::*;
use std::collections::BTreeMap;



fn weights(c: &Country, party: Option<u8>, rs: &'static Rules) -> Vec<(RegionId, f64)> {
    let rule = &rs.seats;
    c.regions.iter().map(|r| (r.id, r.groups.iter().map(|g| g.size * party.map_or(1.0, |i| g.party_support.get(i as usize).copied().unwrap_or(0.0) + rule.region_none)).sum::<f64>())).collect()
}
fn home(m: &mut Maker, v: &[(RegionId, f64)]) -> Option<RegionId> { m.rng.weighted(&v.iter().map(|x| x.1).collect::<Vec<_>>()).map(|i| v[i].0) }

pub fn target(co: &Country, seats: u32, total: u32, sample: f64) -> usize {
    if seats == 0 { return 0; }
    if co.politics.powers.staffed { return seats as usize; }
    sampled(seats, total, sample)
}
fn sampled(seats: u32, total: u32, sample: f64) -> usize {
    if seats == 0 { return 0; }
    ((sample * seats as f64 / total.max(1) as f64).round() as usize).clamp(1, seats as usize)
}

fn leave(w: &mut World, m: &mut Maker, c: CountryId, id: PersonId, role: Role) {
    let rule = &rules(m.d).seats;
    let date = w.date;
    let old = w.person(id).age(date) > rule.leave_age || m.rng.chance(rule.leave);
    w.country_mut(c).politics.roster.remove(&id);
    let x = w.person_mut(id);
    x.roles.retain(|r| *r != role);
    if x.roles.is_empty() { x.roles.push(Role::Politician); }
    if old && x.office.is_none() && x.roles[0] == Role::Politician { x.status = LifeStatus::Retired; }
    x.influence *= rule.leave_influence;
}

fn chamber(w: &mut World, m: &mut Maker, c: CountryId, role: Role, wanted: &[(Option<u8>, usize)], bench: &mut BTreeMap<Option<u8>, Vec<PersonId>>, new: &mut Vec<PersonId>) {
    let rs = rules(m.d);
    let rule = &rs.seats;
    let mut seated: BTreeMap<Option<u8>, Vec<PersonId>> = BTreeMap::new();
    for p in w.people.iter().filter(|p| p.country == c && p.active() && p.roles.contains(&role)) { seated.entry(p.party).or_default().push(p.id); }
    let staffed = w.country(c).politics.powers.staffed;
    for (party, target) in wanted {
        let mut have = seated.remove(party).unwrap_or_default();
        if have.len() > *target {
            let boss = party.and_then(|i| w.country(c).politics.parties.get(i as usize)).and_then(|q| q.leader);
            let mut rank: Vec<(f64, PersonId)> = have.iter().map(|p| { let x = w.person(*p); (x.influence + m.rng.range(0.0, rule.rank[0]) + if x.office.is_some() || boss == Some(*p) { rule.rank[1] } else { 0.0 }, *p) }).collect();
            rank.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, p) in rank.drain(*target..) { leave(w, m, c, p, role); }
            have.truncate(*target);
            continue;
        }
        let places = weights(w.country(c), *party, rs);
        let views = party.and_then(|i| w.country(c).politics.parties.get(i as usize)).map(|q| q.views);
        for k in have.len()..*target {
            let back = bench.get_mut(party).and_then(|v| { let i = v.iter().position(|p| { let x = w.person(*p); role == Role::Mp || x.office.is_none() })?; Some(v.remove(i)) });
            let back = back.filter(|p| w.person(*p).influence > rule.back_from[0] || m.rng.chance(rule.back_from[1]));
            let id = match back {
                Some(p) => { let x = w.person_mut(p); if x.roles == [Role::Politician] { x.roles.insert(0, role); } else { x.roles.push(role); } p }
                None => {
                    let place = home(m, &places);
                    let weight = if staffed { rule.member[0] + rule.member[1] * m.rng.f().powi(rule.member_power) + if k < rule.member_first { rule.member[2] } else { 0.0 } } else { rule.member[3] };
                    let p = m.person(w, role, Spec { party: *party, views, influence: weight, wealth: rule.member_wealth, region: place, ..Default::default() });
                    new.push(p);
                    p
                }
            };
            if let (Role::Mp, Some(i)) = (role, *party) { w.country_mut(c).politics.roster.insert(id, i); }
        }
    }
    for (_, rest) in seated { if role != Role::Mp { for p in rest { leave(w, m, c, p, role); } } }
}

pub fn settle(w: &mut World, m: &mut Maker) -> Vec<PersonId> {
    let rs = rules(m.d);
    let rule = &rs.seats;
    let c = m.c;
    let mut new = vec![];
    let co = w.country(c);
    if !co.full() { return new; }
    let p = &co.politics;
    let n = size(w, c, rs);
    let head = p.presidency.as_ref().and_then(|x| x.person);
    let ruler = p.ruler.as_ref().and_then(|x| x.person);
    let mut bench: BTreeMap<Option<u8>, Vec<PersonId>> = BTreeMap::new();
    let mut stars: Vec<(f64, PersonId)> = w.people.iter().filter(|x| x.country == c && x.active() && x.party.is_some() && x.roles[0] == Role::Politician && !x.roles.iter().any(|r| matches!(r, Role::Mp | Role::Senator | Role::Governor)) && Some(x.id) != head && Some(x.id) != ruler && x.age(w.date) < rule.star_age && !matches!(x.office, Some(Office::HeadOfState | Office::CentralBankGovernor | Office::ArmyChief | Office::IntelligenceChief))).map(|x| (x.influence, x.id)).collect();
    stars.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, id) in stars { bench.entry(w.person(id).party).or_default().push(id); }
    let total = p.seats_total.max(p.parties.iter().map(|q| q.seats).sum());
    let mut lower: Vec<(Option<u8>, usize)> = p.parties.iter().enumerate().map(|(i, q)| (Some(i as u8), target(co, q.seats, total, n * rule.law))).collect();
    let loose = total.saturating_sub(p.parties.iter().map(|q| q.seats).sum());
    if total > 0 { lower.push((None, if p.powers.staffed { loose as usize } else if loose > 0 { target(co, loose, total, n * rule.law) } else { w.people.iter().filter(|x| x.country == c && x.active() && x.party.is_none() && x.roles.contains(&Role::Mp)).count() })); }
    let upper: Vec<(Option<u8>, usize)> = p.powers.house.as_ref().filter(|h| h.basis != HouseBasis::Regions).map(|h| {
        let mut v: Vec<(Option<u8>, u32)> = h.shares.iter().enumerate().map(|(i, s)| (Some(i as u8), (s * h.seats as f64).round() as u32)).collect();
        let sum: u32 = v.iter().map(|x| x.1).sum();
        v.push((None, h.seats.saturating_sub(sum)));
        v.into_iter().map(|(i, s)| (i, target(co, s, h.seats, n * rule.law * rule.upper))).collect()
    }).unwrap_or_default();
    chamber(w, m, c, Role::Mp, &lower, &mut bench, &mut new);
    if !upper.is_empty() { chamber(w, m, c, Role::Senator, &upper, &mut bench, &mut new); }
    governors(w, m, c, &mut bench, &mut new);
    judges(w, m, c, &mut new);
    seen(w, c, n * rule.law, rs);
    new
}

fn seen(w: &mut World, c: CountryId, sample: f64, rs: &'static Rules) {
    let rule = &rs.seats;
    let p = &w.country(c).politics;
    if !p.powers.staffed { return; }
    let total = p.seats_total.max(p.parties.iter().map(|q| q.seats).sum());
    let leaders: Vec<PersonId> = p.parties.iter().filter_map(|q| q.leader).collect();
    let upper = p.powers.house.as_ref().filter(|h| h.basis != HouseBasis::Regions).map_or(0, |h| h.seats);
    let mut seats: BTreeMap<(Role, Option<u8>), Vec<(bool, u64, PersonId)>> = BTreeMap::new();
    let mut risen = vec![];
    for x in w.people.iter().filter(|x| x.country == c && x.active()) {
        let Some(role) = [Role::Mp, Role::Senator].into_iter().find(|r| x.roles.contains(r)) else { if x.backbench && (x.office.is_some() || leaders.contains(&x.id)) { risen.push(x.id); } continue };
        let known = x.office.is_some() || leaders.contains(&x.id) || x.roles.contains(&Role::Governor);
        seats.entry((role, x.party)).or_default().push((!known, ni_core::rng::mix(x.id.0 as u64), x.id));
    }
    for p in risen { w.person_mut(p).backbench = false; }
    for ((role, _), mut list) in seats {
        list.sort();
        let (all, share) = if role == Role::Mp { (total, sample) } else { (upper, sample * rule.upper) };
        let eye = sampled(list.len() as u32, all, share);
        for (k, (quiet, _, id)) in list.into_iter().enumerate() { w.person_mut(id).backbench = quiet && k >= eye; }
    }
}

fn governors(w: &mut World, m: &mut Maker, c: CountryId, bench: &mut BTreeMap<Option<u8>, Vec<PersonId>>, new: &mut Vec<PersonId>) {
    let rule = &rules(m.d).seats;
    let list: Vec<(usize, RegionId, u8, Option<PersonId>)> = w.country(c).politics.powers.governors.iter().enumerate().map(|(i, g)| (i, g.region, g.party, g.person)).collect();
    if list.is_empty() { return; }
    let keep: Vec<PersonId> = list.iter().filter(|x| x.3.is_some_and(|p| w.person(p).active() && w.person(p).party == Some(x.2))).filter_map(|x| x.3).collect();
    let gone: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.roles.contains(&Role::Governor) && !keep.contains(&x.id)).map(|x| x.id).collect();
    for p in gone { if w.person(p).active() { leave(w, m, c, p, Role::Governor); } else { w.person_mut(p).roles.retain(|r| *r != Role::Governor); if w.person(p).roles.is_empty() { w.person_mut(p).roles.push(Role::Politician); } } }
    let all = w.country(c).population().max(1e-9);
    for (i, region, party, person) in list {
        if person.is_some_and(|p| keep.contains(&p)) { continue; }
        let local = bench.get_mut(&Some(party)).and_then(|v| { let k = v.iter().position(|p| w.person(*p).office.is_none() && w.person(*p).region == Some(region))?; Some(v.remove(k)) });
        let share = w.country(c).regions.iter().find(|r| r.id == region).map_or(0.0, |r| r.pop.total() / all);
        let weight = (rule.governor[0] + rule.governor[1] * share.sqrt()).min(rule.governor[2]);
        let id = match local {
            Some(p) => { let x = w.person_mut(p); x.roles.insert(0, Role::Governor); x.influence = x.influence.max(weight); p }
            None => {
                let views = w.country(c).politics.parties.get(party as usize).map(|q| q.views);
                let p = m.person(w, Role::Governor, Spec { party: Some(party), views, influence: weight, wealth: rule.governor_wealth, region: Some(region), ..Default::default() });
                new.push(p);
                p
            }
        };
        w.country_mut(c).politics.powers.governors[i].person = Some(id);
    }
}

fn judges(w: &mut World, m: &mut Maker, c: CountryId, new: &mut Vec<PersonId>) {
    let rule = &rules(m.d).seats;
    let bench = w.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&Role::Judge)).count();
    let plain = w.country(c).politics.powers.court.as_ref().is_none_or(|k| k.doctrine);
    if plain { for _ in bench..rule.judges_plain { new.push(m.person(w, Role::Judge, Spec { influence: rule.judge[0], wealth: rule.judge[1], ..Default::default() })); } }
    let Some(k) = &w.country(c).politics.powers.court else { return };
    let open: Vec<(usize, Judge)> = k.judges.iter().cloned().enumerate().filter(|x| x.1.person.is_none() && x.1.vacant.is_none()).collect();
    let reach = k.reach;
    let role = if k.doctrine { Role::Cleric } else { Role::Judge };
    for (i, j) in open {
        let p = m.person(w, role, Spec { views: Some(j.views), influence: rule.high_judge[0] + rule.high_judge[1] * reach, wealth: rule.high_judge[2], ..Default::default() });
        w.country_mut(c).politics.powers.court.as_mut().expect("court").judges[i].person = Some(p);
        new.push(p);
    }
    let seated: Vec<PersonId> = w.country(c).politics.powers.court.iter().flat_map(|k| k.judges.iter().filter_map(|j| j.person)).collect();
    let free = w.people.iter().filter(|x| x.country == c && x.active() && x.roles[0] == role && !seated.contains(&x.id) && x.age(w.date) < rule.judge_age).count();
    for _ in free..rule.judges { new.push(m.person(w, role, Spec { influence: rule.judge[0], wealth: rule.judge[1], ..Default::default() })); }
}

pub fn refresh(w: &mut World, ctx: &Ctx, c: CountryId) {
    if !w.country(c).full() { return; }
    let mut m = Maker::new(w, ctx.data, c, ctx.rng("people.seats", (c.0 as u64) << 32 | w.date.0 as u64));
    let new = settle(w, &mut m);
    if new.is_empty() { return; }
    let pool: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    for p in &new { connect(w, &mut m, *p, &pool); }
}
pub fn month(w: &mut World, ctx: &Ctx) { for c in w.country_ids() { refresh(w, ctx, c); } }
pub fn control(w: &mut World, ctx: &Ctx, cmd: &Command) {
    let rs = rules(ctx.data);
    let Some(c) = cmd.params.get("country").and_then(|v| v.as_str()).and_then(|s| ctx.data.find_country(s).or_else(|| match s.parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None })) else { return };
    if c.i() >= w.countries.len() || !w.country(c).full() || !w.country(c).played() || w.country(c).politics.powers.staffed { return; }
    w.country_mut(c).politics.powers.staffed = true;
    refresh(w, ctx, c);
    let g: Vec<_> = w.slots().map(|c| crate::attitude::gov(w, c, rs)).collect();
    crate::attitude::refresh_all(w, &g, rs);
}
