use crate::{laws, parliament, tenure};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub fn lead(p: &Politics) -> Option<u8> { p.government.coalition.first().copied() }
pub fn majority(p: &Politics) -> u32 { p.seats_total / 2 + 1 }
pub fn lead_views(p: &Politics) -> Views { lead(p).and_then(|i| p.parties.get(i as usize)).map_or(p.center, |q| q.views) }
pub fn valid(w: &World, c: CountryId, id: Option<PersonId>) -> Option<PersonId> { id.filter(|p| w.people.get(p.i()).is_some_and(|x| x.country == c && x.active())) }
pub fn stand_in(w: &World, c: CountryId, coalition: &[u8]) -> Option<PersonId> {
    w.people.iter().filter(|x| x.country == c && x.active() && !w.country(c).politics.quit.contains(&x.id)).max_by(|a, b| {
        let rank = |x: &Person| (f64::from(x.party.is_some_and(|k| coalition.contains(&k))) * 2.0 + f64::from(x.office.is_some()), x.influence);
        let (ra, rb) = (rank(a), rank(b));
        ra.0.total_cmp(&rb.0).then(ra.1.total_cmp(&rb.1)).then(b.id.0.cmp(&a.id.0))
    }).map(|x| x.id)
}
pub fn leader_name(w: &World, c: CountryId) -> String {
    let g = &w.country(c).politics.government;
    let n = valid(w, c, Some(g.leader)).map_or_else(|| g.leader_name.clone(), |p| w.person(p).name());
    if n.is_empty() { "#politics.unnamed".into() } else { n }
}

pub fn metrics(c: &Country) -> BTreeMap<String, f64> {
    let (m, s, p) = (&c.econ.m, &c.society, &c.politics);
    let pop = c.population().max(1.0);
    [("gdp_pc", m.gdp_real / pop), ("unemployment", m.unemployment), ("inflation", m.inflation), ("debt", m.debt / m.gdp.max(1.0)), ("mood", s.mood), ("health", s.health), ("education", s.education), ("crime", s.crime), ("trust", s.trust),
        ("stability", p.stability), ("legitimacy", p.legitimacy), ("approval", p.approval), ("shadow", m.shadow_share), ("population", pop)].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
pub fn grades(c: &Country, start: &BTreeMap<String, f64>, months: i32, trend: f64, kept: Option<f64>) -> Vec<(String, f64)> {
    let now = metrics(c);
    let years = (months as f64 / 12.0).max(1.0);
    let d = |k: &str| match (now.get(k), start.get(k)) { (Some(a), Some(b)) => a - b, _ => 0.0 };
    let growth = match (now.get("gdp_pc"), start.get("gdp_pc")) { (Some(a), Some(b)) if *a > 0.0 && *b > 0.0 => (a / b).ln() / years, _ => trend };
    let g = |x: f64| (50.0 + 50.0 * x.tanh()).clamp(0.0, 100.0);
    let infl = |x: f64| (x - 0.02).abs();
    let inflation = infl(start.get("inflation").copied().unwrap_or(0.02)) - infl(now.get("inflation").copied().unwrap_or(0.02));
    let mut v = vec![
        ("economy".to_string(), g((growth - trend.clamp(0.0, 0.05) * 0.7) * 28.0 - d("unemployment") * 14.0)),
        ("finance".to_string(), g(-d("debt") * 2.2 + inflation * 9.0)),
        ("people".to_string(), g(d("mood") * 3.0 + d("health") * 6.0 + d("education") * 6.0)),
        ("security".to_string(), g(-d("crime") * 5.0 + d("stability") * 3.0 - d("shadow") * 4.0)),
        ("state".to_string(), g(d("legitimacy") * 3.0 + d("trust") * 3.0)),
        ("support".to_string(), g((now["approval"] - 0.42) * 3.0 + d("approval") * 1.5)),
    ];
    if let Some(x) = c.politics.anchors.get("legacy").filter(|x| **x > 0.0) { v.push(("legacy".into(), (50.0 + 110.0 * x).clamp(0.0, 100.0))); }
    if let Some(k) = kept { v.push(("promises".into(), (k * 100.0).clamp(0.0, 100.0))); }
    v
}
pub fn total(grades: &[(String, f64)]) -> f64 {
    let weight = |k: &str| match k { "economy" => 1.5, "people" => 1.5, "finance" => 1.0, "security" => 1.0, "promises" => 0.7, _ => 0.8 };
    let s: f64 = grades.iter().map(|x| weight(&x.0)).sum();
    grades.iter().map(|(k, v)| v * weight(k)).sum::<f64>() / s.max(1e-9)
}
pub fn kept_share(p: &Politics, closing: bool) -> Option<f64> {
    let done: Vec<bool> = p.pledges.iter().filter_map(|x| if closing { Some(x.kept.unwrap_or(false)) } else { x.kept }).collect();
    (!done.is_empty()).then(|| done.iter().filter(|x| **x).count() as f64 / done.len() as f64)
}
fn close_term(c: &mut Country, trend: f64, date: Date, fall: &str) {
    let months = date.months_since(c.politics.government.since);
    let g = grades(c, &c.politics.government.start, months, trend, kept_share(&c.politics, true));
    let gov = &mut c.politics.government;
    gov.score = Some(total(&g));
    gov.grades = g;
    gov.until = Some(date);
    gov.fall = Some(fall.into());
    let old = gov.clone();
    c.politics.past.push(old);
}
pub fn open_term(c: &mut Country, data: &GameData, date: Date) {
    c.politics.pledges.clear();
    let prog = programme(c, data, date);
    let p = &mut c.politics;
    p.government.since = date;
    let start = metrics(c);
    c.politics.government.start = start;
    let p = &mut c.politics;
    if p.government.leader_name.is_empty() {
        p.government.leader_name = match (p.regime, &p.presidency, &p.ruler) {
            (Regime::Presidential, Some(x), _) => x.name.clone(),
            (r, _, Some(x)) if !r.democratic() => x.name.clone(),
            _ => p.government.coalition.first().map_or(String::new(), |i| p.parties[*i as usize].leader_name.clone()),
        };
    }
    p.government.promises = prog.iter().filter_map(|x| match &x.what { PledgeKind::Law { ops } => Some(ops.iter().filter_map(|o| match o { LawOp::SetPolicy { policy, value } => Some(format!("{policy}:{}", laws::round(*value, 4))), _ => None }).collect::<Vec<_>>().join(",")), _ => None }).collect();
    p.pledges = prog;
}

pub fn ideal(p: &Politics, d: &PolicyDef, i: usize, v: &Views) -> f64 {
    let norm = p.norms.get(i).copied().unwrap_or(d.default);
    let pull: f64 = (0..4).map(|k| d.axes[k] * (v[k] - p.center[k])).sum();
    let x = norm + pull * laws::span(d) * 0.65;
    if d.unit == "bool" { if x > 0.5 { 1.0 } else { 0.0 } } else { x.clamp(d.min, d.max) }
}
fn programme(c: &Country, data: &GameData, date: Date) -> Vec<Pledge> {
    let p = &c.politics;
    let Some(l) = lead(p) else { return vec![] };
    let due = crate::goals::ends(p, date);
    points(c, data, date, l).into_iter().map(|op| Pledge { to: None, who: None, what: PledgeKind::Law { ops: vec![op] }, made: date, due, kept: None }).collect()
}
pub fn points(c: &Country, data: &GameData, date: Date, l: u8) -> Vec<LawOp> {
    let p = &c.politics;
    let v = &p.parties[l as usize].views;
    let mut best: Vec<(f64, usize, f64)> = data.policies.iter().enumerate().filter(|(_, d)| d.domain != "system" && d.unit != "bool").map(|(i, d)| {
        let gap = (crate::manifesto::wanted(c, data, i, v, Some(l)) - c.policies[i]) / laws::span(d);
        (gap.abs() * laws::axis_norm(&d.axes), i, gap)
    }).filter(|x| x.0 > 0.04).collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut domains: Vec<&str> = p.pledges.iter().filter(|x| x.to.is_none() && x.kept.is_none()).filter_map(|x| match &x.what { PledgeKind::Law { ops } => Some(ops), _ => None }).flatten().filter_map(|o| match o { LawOp::SetPolicy { policy, .. } => data.find_policy(policy).map(|i| data.policies[i.i()].domain.as_str()), _ => None }).collect();
    best.into_iter().map(|(_, i, gap)| {
        let d = &data.policies[i];
        let mut value = c.policies[i] + gap * laws::span(d) * 0.6;
        value = if d.unit == "years" { value.round() } else { laws::round(value, 3) }.clamp(d.min, d.max);
        (d, LawOp::SetPolicy { policy: d.id.clone(), value })
    }).filter(|(d, op)| { let new = !parliament::in_force(c, data, op) && ni_core::treaty::bar(data, c, date, op).is_none() && !domains.contains(&d.domain.as_str()); if new { domains.push(d.domain.as_str()); } new }).take(3).map(|(_, op)| op).collect()
}

pub fn share_portfolio(p: &mut Politics) {
    let co = p.government.coalition.clone();
    p.portfolio.clear();
    let Some(l) = co.first().copied() else { return };
    p.portfolio.push((Office::HeadOfGovernment, l));
    let mut got = vec![0.0; co.len()];
    got[0] = 1.0;
    for o in Office::CABINET {
        let k = (0..co.len()).max_by(|a, b| { let q = |k: usize| p.parties[co[k] as usize].seats.max(1) as f64 / (got[k] + 1.0); q(*a).total_cmp(&q(*b)).then(b.cmp(a)) }).unwrap_or(0);
        got[k] += 1.0;
        p.portfolio.push((o, co[k]));
    }
}

pub fn signature(set: impl Iterator<Item = u8>) -> f64 { (set.map(|i| ni_core::rng::mix(i as u64 + 1)).fold(0u64, u64::wrapping_add) >> 12) as f64 }
pub struct Deal { pub set: Vec<u8>, pub laws: Vec<(u8, Vec<usize>)>, pub help: Vec<(u8, u32)> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault { Fallen, Refused, Vote, Early }
pub fn asked(p: &Politics) -> Vec<u8> {
    let mut ids: Vec<u8> = (0..p.parties.len() as u8).filter(|i| { let q = &p.parties[*i as usize]; q.seats > 0 && !q.banned }).collect();
    ids.sort_by_key(|i| (std::cmp::Reverse(p.parties[*i as usize].seats), *i));
    ids.truncate(12);
    ids
}
pub fn mixed(p: &Politics, set: &[u8]) -> bool { let n = set.iter().filter(|i| p.parties[**i as usize].outcast).count(); n > 0 && n < set.len() }
pub fn fallen(p: &Politics, set: &[u8]) -> bool { p.anchors.get("fallen").is_some_and(|x| *x == signature(set.iter().copied())) }
pub fn weigh(p: &Politics, r: &tenure::Rules, k: &tenure::Weights, x: &tenure::Round, set: Vec<u8>, largest: u8) -> Result<(f64, Deal), Fault> {
    if fallen(p, &set) { return Err(Fault::Fallen); }
    let need = majority(p);
    let seats: u32 = set.iter().map(|i| p.parties[*i as usize].seats).sum();
    let head = set[0];
    let n = set.len() as f64;
    let mine = tenure::line(p, &set);
    let (mut laws, mut help) = (vec![], vec![]);
    for i in set.iter().skip(1) {
        let y = tenure::answer(p, k, x, &set, *i, &mine);
        if y.refusal.is_some() { return Err(Fault::Refused); }
        laws.push((*i, y.laws));
    }
    let mut spread: f64 = 0.0;
    for a in &set { for b in &set { spread = spread.max(view_distance(&p.parties[*a as usize].views, &p.parties[*b as usize].views)); } }
    let outcasts = set.iter().filter(|i| p.parties[**i as usize].outcast).count() as f64;
    let pariah = if set.len() == 1 && seats >= need { 0.0 } else if mixed(p, &set) { 0.7 } else { outcasts * 0.15 };
    let feud = set.iter().filter(|i| **i != head).map(|i| (-p.parties[*i as usize].relation - 0.3).max(0.0) * if p.governing(head) { 0.5 } else { 0.0 }).sum::<f64>();
    let score = if seats >= need { 1.0 } else {
        let b = tenure::backers(p, r, k, &set, &[], x.terms);
        if !b.holds && r.investiture != "none" { return Err(Fault::Vote); }
        help = b.list;
        0.08 - k.bare.get(&r.investiture).copied().unwrap_or(0.0) + 0.4 * (seats as f64 / need as f64) + if b.holds { 0.15 } else { -0.3 }
    } - spread * 1.35 - 0.05 * (n - 1.0) - 0.35 * (seats as f64 - need as f64).max(0.0) / p.seats_total.max(1) as f64 - pariah - feud + if set.contains(&largest) { 0.12 } else { 0.0 } + 0.25 * p.parties[head as usize].seats as f64 / p.seats_total.max(1) as f64;
    if !(seats >= need && !mixed(p, &set)) && score <= k.talk - x.patience { return Err(Fault::Early); }
    Ok((score, Deal { set, laws, help }))
}
pub fn best_coalition(p: &Politics, r: &tenure::Rules, k: &tenure::Weights, x: &tenure::Round) -> Option<Deal> {
    let ids = asked(p);
    let largest = *ids.first()?;
    let mut best: Option<(f64, Deal)> = None;
    for mask in 1u32..(1 << ids.len()) {
        let set: Vec<u8> = ids.iter().enumerate().filter(|(k, _)| mask >> k & 1 == 1).map(|x| *x.1).collect();
        if p.tenure.passed.contains(&set[0]) { continue; }
        let Ok((score, deal)) = weigh(p, r, k, x, set, largest) else { continue };
        if best.as_ref().is_none_or(|b| score > b.0 + 1e-12) { best = Some((score, deal)); }
    }
    best.map(|b| b.1)
}

pub struct Attempt { pub set: Vec<u8>, pub refused: Vec<No> }
pub fn attempt(p: &Politics, k: &tenure::Weights, x: &tenure::Round) -> Option<Attempt> {
    let ids: Vec<u8> = asked(p).into_iter().filter(|i| !p.tenure.passed.contains(i)).collect();
    let need = majority(p);
    let mut best: Option<((usize, f64, f64), Attempt)> = None;
    for mask in (1u32..(1 << ids.len())).step_by(2) {
        let set: Vec<u8> = ids.iter().enumerate().filter(|(k, _)| mask >> k & 1 == 1).map(|x| *x.1).collect();
        if set.iter().map(|i| p.parties[*i as usize].seats).sum::<u32>() < need || fallen(p, &set) { continue; }
        let mine = tenure::line(p, &set);
        let mixed = mixed(p, &set);
        let (mut refused, mut short, mut shunned) = (vec![], 0.0, 0);
        for i in set.iter().copied() {
            if mixed && p.parties[i as usize].outcast { shunned += 1; refused.push(No::new(i, "shunned", None)); continue; }
            if i == set[0] { continue; }
            let y = tenure::answer(p, k, x, &set, i, &mine);
            short += y.short;
            if let Some(y) = y.refusal { refused.push(No::new(i, y.why, y.of)); }
        }
        let wide = set.iter().map(|i| view_distance(&p.parties[*i as usize].views, &mine)).fold(0.0, f64::max);
        let rank = (shunned, short, wide);
        if best.as_ref().is_none_or(|b| (rank.0, rank.1, rank.2) < b.0) { best = Some((rank, Attempt { set, refused })); }
    }
    best.map(|b| b.1)
}
pub fn refusals(c: CountryId, list: &[No]) -> Vec<Value> {
    list.iter().map(|r| json!({"text": "why.talks.party", "party": EntityRef::Party(c, r.party), "why": match r.of { Some(i) => json!([{"text": format!("why.talks.{}", r.why), "of": EntityRef::Party(c, i)}]), None => json!(format!("#why.talks.{}", r.why)) }})).collect()
}
fn tell(w: &mut World, c: CountryId, key: &str, months: i32, x: &Attempt) {
    let p = &w.country(c).politics;
    let who = |i: u8| EntityRef::Party(c, i);
    let nobody = |v: Vec<Value>| if v.is_empty() { json!("#why.talks.nobody") } else { json!(v) };
    let joins: Vec<u8> = x.set.iter().copied().filter(|i| x.refused.iter().all(|r| r.party != *i)).collect();
    let agreed = nobody(joins.iter().filter(|i| **i != x.set[0]).map(|i| json!(who(*i))).collect());
    let refused = nobody(refusals(c, &x.refused));
    let seats: u32 = joins.iter().chain(Some(&x.set[0]).filter(|i| !joins.contains(i))).map(|i| p.parties[*i as usize].seats).sum();
    let args = args! {"country" => EntityRef::Country(c), "party" => who(x.set[0]), "agreed" => agreed, "refused" => refused, "months" => months, "seats" => seats, "total" => p.seats_total, "need" => majority(p)};
    let e = Event::new(key, 50.0 * weight(w.country(c))).country(c).entity(who(x.set[0])).args(args);
    w.emit(e);
}

pub fn staff(w: &mut World, c: CountryId) { fill(w, c, None) }
pub fn clear_out(w: &mut World, c: CountryId, goes: impl Fn(&Politics, u8) -> bool) {
    let p = &w.country(c).politics;
    let gone: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.office.is_some_and(|o| Office::CABINET.contains(&o)) && x.party.is_some_and(|i| goes(p, i))).map(|x| x.id).collect();
    for x in &gone { w.person_mut(*x).office = None; }
    w.country_mut(c).politics.offices.retain(|x| !gone.contains(&x.1));
}
pub fn step_down(w: &mut World, c: CountryId, o: Office) -> Option<PersonId> {
    let x = w.country(c).politics.holder(o)?;
    if x.i() < w.people.len() { w.person_mut(x).office = None; }
    w.country_mut(c).politics.offices.retain(|y| y.0 != o);
    staff_except(w, c, x);
    Some(x)
}
pub fn staff_except(w: &mut World, c: CountryId, not: PersonId) { fill(w, c, Some(not)) }
fn fill(w: &mut World, c: CountryId, not: Option<PersonId>) {
    let p = &mut w.country_mut(c).politics;
    let fresh = std::mem::take(&mut p.resigned);
    for x in fresh.into_iter().chain(not) { if !p.left.contains(&x) { p.left.push(x); } }
    let pol = &w.country(c).politics;
    let gov: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.age(w.date) >= 25 && !pol.left.contains(&p.id) && !pol.quit.contains(&p.id)).map(|p| p.id).collect();
    if gov.is_empty() { return; }
    let lead_party = lead(pol);
    let politician = |p: &Person| p.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Minister));
    let eye = Viewer { country: Some(c), omniscient: false };
    let climb = |p: &Person| (p.skill(Skill::Speech) + p.skill(Skill::Organisation)) * 0.35 + p.influence * 0.5 + p.traits.ambition * 0.2;
    let best = |f: &dyn Fn(&Person) -> bool, taken: &[PersonId]| gov.iter().filter(|i| !taken.contains(i) && f(w.person(**i))).map(|i| (climb(w.person(*i)), *i)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1);
    let mut leaders: Vec<Option<PersonId>> = vec![];
    for (i, q) in pol.parties.iter().enumerate() {
        let named = || gov.iter().find(|x| { let x = w.person(**x); !q.leader_name.is_empty() && x.name() == q.leader_name }).copied();
        leaders.push(valid(w, c, q.leader).or_else(named).or_else(|| best(&|x| x.party == Some(i as u8) && politician(x), &[])));
    }
    let by_name = |n: &str| gov.iter().find(|x| !n.is_empty() && w.person(**x).name() == n).copied();
    let president = pol.presidency.as_ref().and_then(|x| valid(w, c, x.person).or_else(|| by_name(&x.name)));
    let ruler = pol.ruler.as_ref().and_then(|x| valid(w, c, x.person).or_else(|| by_name(&x.name)));
    let head = match pol.regime {
        Regime::Presidential => president,
        r if !r.democratic() => ruler.or(president),
        _ => None,
    }.or_else(|| valid(w, c, Some(pol.government.leader))).or_else(|| by_name(&pol.government.leader_name)).or(lead_party.and_then(|l| leaders[l as usize]));
    let boss = head.or(president).or(ruler);
    let merit = taste(w, c, boss);
    let suits = |p: &Person, o: Office| merit * w.first_impression(eye, p.id, o) + (1.0 - merit) * faith(p, boss, c) + 0.25 * p.influence;
    let pick = |o: Office, f: &dyn Fn(&Person) -> bool, taken: &[PersonId]| gov.iter().filter(|i| !taken.contains(i) && f(w.person(**i))).map(|i| (suits(w.person(*i), o), *i)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1);
    let mut offices: Vec<(Office, PersonId)> = vec![];
    let mut taken: Vec<PersonId> = leaders.iter().flatten().copied().collect();
    taken.extend(head); taken.extend(president); taken.extend(ruler);
    let mut seat = |o: Office, who: Option<PersonId>, taken: &mut Vec<PersonId>| if let Some(x) = who { offices.push((o, x)); taken.push(x); };
    if let Some(h) = head { seat(Office::HeadOfGovernment, Some(h), &mut taken); }
    seat(Office::HeadOfState, if pol.regime == Regime::Presidential { head } else { president.or(ruler).or_else(|| valid(w, c, pol.holder(Office::HeadOfState))).or(head) }, &mut taken);
    let mut in_office: Vec<PersonId> = taken.clone();
    for o in Office::ALL.into_iter().filter(|o| !matches!(o, Office::HeadOfGovernment | Office::HeadOfState)) {
        let party = pol.portfolio.iter().find(|x| x.0 == o).map(|x| x.1);
        let keep = valid(w, c, pol.holder(o)).filter(|x| party.is_none() || w.person(*x).party == party || w.person(*x).party.is_none());
        let who = match o {
            Office::OppositionLeader => pol.parties.iter().enumerate().filter(|(i, q)| !pol.governing(*i as u8) && q.live()).max_by(|a, b| (a.1.seats, a.1.polls).partial_cmp(&(b.1.seats, b.1.polls)).unwrap()).and_then(|(i, _)| leaders[i]),
            Office::ArmyChief => keep.or_else(|| pick(o, &|x| x.roles.contains(&Role::Officer), &in_office)),
            Office::IntelligenceChief => keep.or_else(|| pick(o, &|x| x.roles.contains(&Role::Spy), &in_office)),
            Office::CentralBankGovernor => keep.or_else(|| pick(o, &|x| x.roles.contains(&Role::Banker), &in_office)),
            Office::Speaker => keep.or_else(|| pick(o, &|x| x.party.is_some_and(|q| pol.governing(q)) && politician(x), &in_office)),
            _ => keep.or_else(|| pick(o, &|x| x.office == Some(o), &in_office)).or_else(|| pick(o, &|x| x.party == party && party.is_some() && politician(x), &in_office)).or_else(|| pick(o, &|x| politician(x) && x.party.is_none_or(|q| pol.governing(q)), &in_office)),
        };
        if let Some(x) = who { offices.push((o, x)); in_office.push(x); }
    }
    let old = std::mem::take(&mut w.country_mut(c).politics.offices);
    for (_, x) in &old { if !offices.iter().any(|y| y.1 == *x) && x.i() < w.people.len() { w.person_mut(*x).office = None; } }
    for (o, x) in offices.iter().rev() { w.person_mut(*x).office = Some(*o); }
    let names: Vec<Option<(String, bool)>> = leaders.iter().map(|l| l.map(|x| (w.person(x).name(), w.person(x).female))).collect();
    let info = |x: Option<PersonId>| x.map(|x| (x, w.person(x).name(), w.person(x).female, w.person(x).born));
    let (h, pr, ru) = (info(head), info(president), info(ruler));
    let p = &mut w.country_mut(c).politics;
    for (q, (l, n)) in p.parties.iter_mut().zip(leaders.into_iter().zip(names)) { if let (Some(l), Some((n, f))) = (l, n) { q.leader = Some(l); q.leader_name = n; q.leader_female = f; } }
    p.offices = offices;
    if let Some((x, n, ..)) = h { p.government.leader = x; p.government.leader_name = n; }
    if let (Some(q), Some((x, n, f, _))) = (&mut p.presidency, pr) { q.person = Some(x); q.name = n; q.female = f; }
    if let (Some(q), Some((x, n, f, b))) = (&mut p.ruler, ru) { q.person = Some(x); q.name = n; q.female = f; q.born = b; }
}

pub fn nominees(w: &World, c: CountryId, v: Viewer, o: Office) -> Vec<PersonId> {
    let now = w.country(c).politics.holder(o);
    let fits = |x: &Person| match o {
        Office::ArmyChief => x.roles.contains(&Role::Officer),
        Office::IntelligenceChief => x.roles.iter().any(|r| matches!(r, Role::Spy | Role::Officer)),
        Office::CentralBankGovernor => x.roles.iter().any(|r| matches!(r, Role::Banker | Role::Scientist | Role::Ceo)),
        _ => x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Senator | Role::Minister | Role::Governor | Role::Judge | Role::Scientist | Role::Diplomat | Role::Banker)),
    };
    let mut list: Vec<(f64, PersonId)> = w.people.iter().filter(|x| x.country == c && x.active() && Some(x.id) != now && x.age(w.date) < 75 && fits(x)).map(|x| (w.shown_ability(v, x.id, o) + 0.2 * x.influence, x.id)).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    list.into_iter().map(|x| x.1).collect()
}
pub fn taste(w: &World, c: CountryId, boss: Option<PersonId>) -> f64 {
    let base = match w.country(c).politics.regime { r if r.democratic() => 0.65, Regime::OneParty => 0.5, Regime::Junta => 0.42, Regime::Theocracy | Regime::AbsoluteMonarchy => 0.38, _ => 0.35 };
    boss.map_or(base, |b| { let t = &w.person(b).traits; base + 0.35 * (t.integrity - 0.5) + 0.25 * (t.courage - 0.5) - 0.25 * (t.cunning - 0.5) }).clamp(0.1, 0.9)
}
pub fn faith(p: &Person, boss: Option<PersonId>, c: CountryId) -> f64 {
    let love = boss.map_or(p.opinion_of(EntityRef::Country(c)), |b| p.opinion_of(EntityRef::Person(b)) + 0.5 * p.opinion_of(EntityRef::Country(c)));
    (0.6 * p.traits.loyalty + 0.2 + 0.35 * love - 0.15 * p.traits.ambition).clamp(0.0, 1.0)
}
fn office_base(w: &World, c: CountryId) -> f64 { 0.25 + 0.5 * w.country(c).able() }
pub fn shown_competence(w: &World, _: &GameData, v: Viewer, c: CountryId, o: Office) -> f64 {
    let base = office_base(w, c);
    valid(w, c, w.country(c).politics.holder(o)).map_or(base, |p| w.shown_ability(v, p, o) * 0.65 + base * 0.35)
}
pub fn competence(w: &World, _: &GameData, c: CountryId, o: Office) -> f64 {
    let base = office_base(w, c);
    valid(w, c, w.country(c).politics.holder(o)).map_or(base, |p| w.person(p).ability(o) * 0.65 + base * 0.35)
}
pub fn cabinet_competence(w: &World, data: &GameData, c: CountryId) -> f64 { Office::CABINET.iter().map(|o| competence(w, data, c, *o)).sum::<f64>() / Office::CABINET.len() as f64 }

pub fn weight(c: &Country) -> f64 { if c.full() { 1.0 } else { 0.55 } }

pub fn change(w: &mut World, ctx: &Ctx, c: CountryId, coalition: Vec<u8>, leader: Option<(Option<PersonId>, String)>, reason: &str, cause: Option<CauseId>) {
    let date = w.date;
    let trend = ctx.data.countries[c.i()].ind("growth");
    let old_leader = leader_name(w, c);
    let spare = stand_in(w, c, &coalition).map(|x| (x, w.person(x).name()));
    let co = w.country_mut(c);
    let orderly = matches!(reason, "election" | "term" | "succession");
    close_term(co, trend, date, reason);
    let p = &mut co.politics;
    let head = coalition.first().copied();
    let (person, name) = leader.unwrap_or_else(|| match (&p.presidency, p.regime) {
        (Some(x), Regime::Presidential) => (x.person, x.name.clone()),
        _ => head.map_or((None, String::new()), |i| (p.parties[i as usize].leader, p.parties[i as usize].leader_name.clone())),
    });
    let (person, name) = match (person, spare) { (None, Some((x, n))) => (Some(x), n), (q, _) => (q, name) };
    p.government = Government { since: date, coalition, leader: person.unwrap_or_default(), leader_name: name, ..Default::default() };
    p.forming = None;
    p.delegated.clear();
    p.offices.retain(|o| !p.quit.contains(&o.1));
    p.left = std::mem::take(&mut p.quit);
    p.tenure.books.clear();
    p.tenure.backers.clear();
    p.tenure.motion = None;
    p.tenure.failed = 0;
    p.tenure.refused = 0;
    p.tenure.passed.clear();
    p.tenure.bid = None;
    if p.tenure.rolled { p.tenure.budget = Some(date.plus(2)); }
    for b in p.bills.iter_mut().filter(|b| b.stage == BillStage::Debate && b.government >= 1.0) { b.stage = BillStage::Withdrawn; }
    let seats = p.coalition_seats();
    p.capital = 35.0 + 25.0 * (seats as f64 / majority(p) as f64).min(1.3) + if orderly { 10.0 } else { 0.0 };
    p.anchors.remove("leader_pressure");
    for q in &mut p.parties { q.relation = q.relation.min(0.0) * 0.3; }
    crate::setup::relations(p);
    share_portfolio(p);
    let ceremonial = p.regime.democratic() && p.regime != Regime::Presidential && p.holder(Office::HeadOfState) != p.holder(Office::HeadOfGovernment);
    p.offices.retain(|x| matches!(x.0, Office::ArmyChief | Office::IntelligenceChief | Office::CentralBankGovernor) || x.0 == Office::HeadOfState && ceremonial);
    open_term(co, ctx.data, date);
    clear_out(w, c, |p, i| !p.governing(i));
    staff(w, c);
    let co = w.country(c);
    let mut e = Event::new("politics.government_new", (if orderly { 60.0 } else { 80.0 }) * weight(co)).country(c).args(args! {
        "country" => EntityRef::Country(c), "leader" => leader_name(w, c), "old" => old_leader, "reason" => format!("#why.fall.{reason}"),
        "party" => match head { Some(i) => json!(EntityRef::Party(c, i)), None => json!("#why.no_party") }, "seats" => seats, "total" => co.politics.seats_total });
    if let Some(i) = head { e = e.entity(EntityRef::Party(c, i)); }
    if let Some(x) = cause { e = e.cause(x); }
    w.emit(e);
}

pub enum Phase { Quiet, Vote, Snap, Early, Open(i32) }
pub fn phase(w: &World, data: &GameData, c: CountryId) -> Phase {
    let p = &w.country(c).politics;
    let Some(since) = p.forming else { return Phase::Quiet };
    let months = w.date.months_since(since);
    if p.next_election.is_some_and(|n| n.months_since(w.date) <= 2) { return Phase::Vote; }
    let alone = p.parties.iter().any(|q| q.seats >= majority(p) && !q.banned);
    if p.anchors.contains_key("fall") && months <= 1 && !alone && tenure::snap(w, data, c) { return Phase::Snap; }
    if months < 1 && !alone { Phase::Early } else { Phase::Open(months) }
}
pub fn negotiate(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let months = match phase(w, ctx.data, c) {
        Phase::Quiet | Phase::Vote | Phase::Early => return,
        Phase::Snap => {
            tenure::call_vote(w, c, 2);
            let f = weight(w.country(c));
            w.emit(Event::new("politics.snap_election", 56.0 * f).country(c).args(args! {"country" => EntityRef::Country(c)}));
            return;
        }
        Phase::Open(n) => n,
    };
    let (k, r) = (&tenure::book(ctx.data).w, tenure::rules(ctx.data, w.country(c)));
    let limit = r.talks;
    let wishes = tenure::wishes(w, ctx.data, c);
    let p = &w.country(c).politics;
    let round = tenure::round(p, k, &wishes, months);
    let held = crate::formateur::held(w, c);
    let found = best_coalition(p, r, k, &round).filter(|x| held.as_ref().is_none_or(|h| !x.set.contains(&h.set[0])));
    let tried = held.or_else(|| attempt(p, k, &round));
    if let (None, Some(x)) = (&found, &tried) { tell(w, c, "politics.talks", months, x); }
    match found {
        Some(x) => {
            if let Some(y) = tried.as_ref().filter(|y| y.set[0] != x.set[0] && !y.refused.is_empty()) { tell(w, c, "politics.talks_passed", months, y); }
            let laws = x.laws.iter().map(|(i, n)| (*i, n.iter().map(|n| wishes[*i as usize][*n].ops.clone()).collect())).collect();
            conclude(w, ctx, c, months, x.set, laws, &x.help, &BTreeMap::new(), tried);
        }
        None if limit > 0 && months >= limit && !w.country(c).politics.emergency.is_some_and(|e| e >= date) => {
            let p = &mut w.country_mut(c).politics;
            p.tenure.failed += 1;
            p.tenure.passed.clear();
            p.tenure.bid = None;
            p.forming = None;
            p.next_election = Some(date.plus(2));
            let k = weight(w.country(c));
            w.emit(Event::new("politics.talks_failed", 55.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "months" => months}));
        }
        None => {}
    }
}
pub fn conclude(w: &mut World, ctx: &Ctx, c: CountryId, months: i32, set: Vec<u8>, laws: Vec<(u8, Vec<Vec<LawOp>>)>, help: &[(u8, u32)], chosen: &BTreeMap<u8, Vec<Vec<LawOp>>>, tried: Option<Attempt>) {
    let p = &w.country(c).politics;
    let short = set.iter().map(|i| p.parties[*i as usize].seats).sum::<u32>() < majority(p);
    if set.len() > 1 || short {
        let refused = tried.filter(|x| short && x.set[0] == set[0]).map_or(vec![], |x| x.refused.into_iter().filter(|r| !set.contains(&r.party)).collect());
        tell(w, c, if short { "politics.talks_minority" } else { "politics.talks_done" }, months, &Attempt { set: set.clone(), refused });
    }
    let a = &mut w.country_mut(c).politics.anchors;
    let reason = a.remove("fall").map_or("election", |x| FALLS[(x as usize).min(FALLS.len() - 1)]);
    a.remove("fallen");
    change(w, ctx, c, set, None, reason, None);
    for (i, list) in laws { tenure::agree(w, ctx, c, i, list); }
    tenure::sign(w, ctx, c, help, chosen);
}
pub const FALLS: [&str; 6] = ["election", "no_confidence", "coalition", "leader_lost", "protests", "budget"];

pub fn fall(w: &mut World, c: CountryId, reason: &str, cause: Option<CauseId>) {
    let date = w.date;
    let old = leader_name(w, c);
    let k = weight(w.country(c));
    let p = &mut w.country_mut(c).politics;
    if p.forming.is_some() { return; }
    p.forming = Some(date);
    if reason != "protests" { let mark = signature(p.government.coalition.iter().copied()); p.anchors.insert("fallen".into(), mark); }
    p.anchors.insert("fall".into(), FALLS.iter().position(|x| *x == reason).unwrap_or(1) as f64);
    for b in p.bills.iter_mut().filter(|b| b.stage == BillStage::Debate && b.government >= 1.0) { b.stage = BillStage::Withdrawn; }
    let mut e = Event::new("politics.government_fall", 80.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "leader" => old, "reason" => format!("#why.fall.{reason}")});
    if let Some(x) = cause { e = e.cause(x); }
    w.emit(e);
}

pub fn monthly(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let p = &w.country(c).politics;
    if !p.regime.democratic() || p.forming.is_some() || p.parties.is_empty() { return; }
    let lv = lead_views(p);
    let n = p.parties.len();
    let to_vote = p.next_election.map_or(24, |d| d.months_since(date));
    let approval = p.approval;
    let aid = tenure::book(ctx.data).w.aid;
    {
        let co = w.country_mut(c);
        let p = &mut co.politics;
        for i in 0..n {
            let gov = p.governing(i as u8);
            let q = &mut p.parties[i];
            let d = view_distance(&q.views, &lv);
            let rest = if gov { 0.7 - 1.0 * d + (approval - 0.45).min(0.1) * 0.8 } else if p.tenure.backers.contains_key(&(i as u8)) { aid - d } else { 0.0 - 1.0 * d };
            let losing = if gov { ((q.vote - q.polls) / q.vote.max(0.02)).clamp(0.0, 1.0) * if to_vote < 12 { 0.35 } else { 0.2 } } else { 0.0 };
            q.relation = (q.relation + (rest - losing - q.relation) * 0.06).clamp(-1.0, 1.0);
        }
    }
    let p = &w.country(c).politics;
    let Some(l) = lead(p) else { return };
    let q = &p.parties[l as usize];
    let slump = ((q.vote - q.polls) / q.vote.max(0.05)).max(0.0);
    let push = (0.33 - p.approval).max(0.0) * 0.5 + (slump - 0.3).max(0.0) * 0.12 - 0.025;
    let pressure = (p.anchors.get("leader_pressure").copied().unwrap_or(0.0) + push).max(0.0);
    let single = p.regime.needs_majority();
    w.country_mut(c).politics.anchors.insert("leader_pressure".into(), pressure);
    if pressure > 1.0 && single { replace_leader(w, ctx, c, "party_ouster"); return; }
    if !single { impeachment(w, ctx, c); }
}

fn impeachment(w: &mut World, ctx: &Ctx, c: CountryId) {
    let p = &w.country(c).politics;
    if p.regime != Regime::Presidential { return; }
    let hostile: u32 = p.parties.iter().filter(|q| q.relation < -0.45).map(|q| q.seats).sum();
    let scandal = w.country(c).services.pressure.scandal;
    let push = (0.3 - p.approval).max(0.0) * 0.4 + (scandal - 0.35).max(0.0) * 0.5 + (0.45 - p.legitimacy).max(0.0) * 0.3 - 0.03;
    let x = (p.anchors.get("impeachment").copied().unwrap_or(0.0) + push).max(0.0);
    let two_thirds = hostile as f64 > p.seats_total as f64 * 0.6;
    w.country_mut(c).politics.anchors.insert("impeachment".into(), x);
    if x > 1.0 && two_thirds { w.country_mut(c).politics.anchors.remove("impeachment"); replace_leader(w, ctx, c, "impeachment"); }
}

pub fn replace_leader(w: &mut World, ctx: &Ctx, c: CountryId, reason: &str) {
    let old = w.country(c).politics.government.leader;
    let l = lead(&w.country(c).politics);
    let next = w.people.iter().filter(|x| x.country == c && x.active() && x.id != old && x.party == l && l.is_some() && x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Minister)))
        .max_by(|a, b| { let k = |x: &Person| x.influence + 0.5 * x.traits.ambition + 0.3 * x.skill(Skill::Organisation); k(a).total_cmp(&k(b)).then(b.id.cmp(&a.id)) }).map(|x| x.id);
    install(w, ctx, c, next, reason);
}
pub fn install(w: &mut World, ctx: &Ctx, c: CountryId, id: Option<PersonId>, reason: &str) {
    let (name, female) = id.map_or((String::new(), false), |x| (w.person(x).name(), w.person(x).female));
    let pol = &mut w.country_mut(c).politics;
    let co = pol.government.coalition.clone();
    if let Some(l) = lead(pol) { let q = &mut pol.parties[l as usize]; q.leader = id; q.leader_name = name.clone(); q.leader_female = female; q.appeal += 0.12; }
    if let (Some(pr), Regime::Presidential) = (&mut pol.presidency, pol.regime) { pr.person = id; pr.name = name.clone(); pr.female = female; }
    change(w, ctx, c, co, Some((id, name)), reason, None);
}

pub fn pledge_text(w: &World, data: &GameData, lang: &str, c: CountryId, what: &PledgeKind) -> String {
    match what {
        PledgeKind::Law { ops } => laws::sentences(laws::describe_ops_for(w, data, None, lang, ops)),
        PledgeKind::Office { office } => data.text(lang, "pledge.office").replace("{office}", data.text(lang, &format!("office.{}", office.id()))),
        PledgeKind::Region { region, money } => data.text(lang, "pledge.region").replace("{region}", &w.name(data, EntityRef::Region(*region), lang)).replace("{money}", &format!("{money:.0}")),
        PledgeKind::Figure { figure, value, .. } => data.text(lang, if crate::goals::falls(data, figure) { "pledge.figure.most" } else { "pledge.figure.least" }).replace("{figure}", data.text(lang, &format!("concept.{figure}"))).replace("{value}", &laws::share(data, lang, *value)),
        PledgeKind::Bill { bill } => data.text(lang, "pledge.bill").replace("{title}", w.country(c).politics.bills.iter().find(|b| b.id == *bill).map_or("", |b| &b.title)),
    }
}
#[derive(serde::Deserialize)]
pub struct Vow { pub months: i32, pub kept: f64, pub broken: f64, pub open: usize }
#[derive(serde::Deserialize)]
pub struct Address { pub months: i32, pub line: f64, pub open: usize }
impl Vow { pub fn nation(data: &GameData) -> &'static Address { data.table(|d| serde_json::from_value(d.extra("politics/promises.json").expect("data/politics/promises.json")["to_the_nation"].clone()).expect("data/politics/promises.json")) } }
impl Vow { pub fn of(data: &GameData) -> &'static Vow { data.table(|d| serde_json::from_value(d.extra("politics/promises.json").expect("data/politics/promises.json")["to_a_person"].clone()).expect("data/politics/promises.json")) } }
pub fn pledges(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let mut news = vec![];
    let seen: BTreeMap<String, f64> = w.country(c).politics.pledges.iter().filter(|x| x.kept.is_none() && date >= x.due).filter_map(|x| match &x.what { PledgeKind::Figure { figure, .. } => Some((figure.clone(), crate::goals::figure(w, ctx, c, figure)?)), _ => None }).collect();
    let co = w.country_mut(c);
    let mut list = std::mem::take(&mut co.politics.pledges);
    for x in list.iter_mut().filter(|x| x.kept.is_none()) {
        let done = match &x.what {
            PledgeKind::Law { ops } => ops.iter().all(|o| parliament::in_force(co, ctx.data, o)),
            PledgeKind::Office { office } => co.politics.portfolio.iter().any(|(o, p)| o == office && Some(*p) == x.to),
            PledgeKind::Region { .. } => false,
            PledgeKind::Figure { figure, value, .. } => seen.get(figure).is_some_and(|now| crate::goals::met(ctx.data, figure, *now, *value)),
            PledgeKind::Bill { bill } => co.politics.bills.iter().any(|b| b.id == *bill && b.stage != BillStage::Debate && b.stage != BillStage::Draft && b.government > 0.0),
        };
        let kept = if done { true } else if date >= x.due { false } else { continue };
        x.kept = Some(kept);
        news.push((x.to, x.who, kept, x.what.clone()));
    }
    co.politics.pledges = list;
    settle(w, ctx, c, news);
}
pub type Settled = (Option<u8>, Option<PersonId>, bool, PledgeKind);
pub fn stake(kept: bool) -> f64 { if kept { 0.01 } else { -0.02 } }
pub fn settle(w: &mut World, ctx: &Ctx, c: CountryId, news: Vec<Settled>) {
    let date = w.date;
    let mut broken: BTreeMap<Option<u8>, Vec<PledgeKind>> = BTreeMap::new();
    let word = tenure::book(ctx.data).w.word;
    for (to, who, kept, what) in news {
        if let Some(q) = who {
            let v = Vow::of(ctx.data);
            let text = pledge_text(w, ctx.data, &w.settings.lang, c, &what);
            if let Some(x) = w.people.get_mut(q.i()) { x.memories.push(Memory { args: args! {"what" => text}, ..Memory::new(date, EntityRef::Country(c), if kept { v.kept } else { -v.broken }, if kept { "memory.promise_kept" } else { "memory.promise_broken" }) }); }
            if !kept && to.is_none() { w.emit(Event::new("politics.pledge_broken", 30.0 * weight(w.country(c))).country(c).entity(EntityRef::Person(q)).args(args! {"country" => EntityRef::Country(c), "leader" => leader_name(w, c), "what" => pledge_text(w, ctx.data, &w.settings.lang, c, &what), "who" => EntityRef::Person(q)})); }
            if to.is_none() { continue; }
        }
        if let Some(i) = to { tenure::pledge(&mut w.country_mut(c).politics, &tenure::book(ctx.data).w, i, kept); }
        if let Some(i) = to.filter(|_| kept) {
            let words = pledge_text(w, ctx.data, &w.settings.lang, c, &what);
            let e = Event::new("politics.pledge_kept_partner", 24.0 * weight(w.country(c))).country(c).entity(EntityRef::Party(c, i)).args(args! {"country" => EntityRef::Country(c), "who" => EntityRef::Party(c, i), "what" => words});
            w.emit(e);
        }
        let p = &mut w.country_mut(c).politics;
        match to {
            Some(i) => { if let Some(q) = p.parties.get_mut(i as usize) { q.relation = (q.relation + word[usize::from(!kept)]).clamp(-1.0, 1.0); } }
            None => {
                let heavy = match &what { PledgeKind::Figure { weight, .. } => *weight, _ => 1.0 };
                let d = stake(kept) * heavy;
                p.legitimacy = (p.legitimacy + d).clamp(0.0, 1.0);
                if let Some(l) = lead(p) { let q = &mut p.parties[l as usize]; q.appeal += d * 4.0; q.word[usize::from(!kept)] += heavy; }
            }
        }
        if kept && to.is_none() && w.country(c).played() {
            let words = pledge_text(w, ctx.data, &w.settings.lang, c, &what);
            w.emit(Event::new("politics.pledge_kept", 24.0 * weight(w.country(c))).country(c).args(args! {"country" => EntityRef::Country(c), "what" => words}));
        }
        if !kept { broken.entry(to).or_default().push(what); }
    }
    for (to, kinds) in broken {
        let what = kinds.iter().map(|k| pledge_text(w, ctx.data, &w.settings.lang, c, k)).collect::<Vec<_>>().join(" ");
        w.emit(Event::new("politics.pledge_broken", if to.is_some() { 38.0 } else { 34.0 } * weight(w.country(c))).country(c).args(args! {"country" => EntityRef::Country(c), "leader" => leader_name(w, c), "what" => what, "who" => match to { Some(i) => json!(EntityRef::Party(c, i)), None => json!("#why.voters") }}));
    }
}

pub fn needs_staff(w: &World, c: CountryId) -> bool {
    let p = &w.country(c).politics;
    let has = |x: Option<PersonId>| valid(w, c, x).is_some();
    p.offices.is_empty() || !p.resigned.is_empty() || [Office::HeadOfGovernment, Office::HeadOfState].iter().any(|o| p.holder(*o).is_none()) || p.offices.iter().any(|o| !has(Some(o.1))) || !has(Some(p.government.leader)) || p.parties.iter().any(|q| q.leader.is_some() && !has(q.leader))
}
