use crate::{government, laws, parliament, powers::{rules::rules, title_of}, tenure};
use ni_core::prelude::*;

pub fn init(w: &mut World, ctx: &Ctx, c: CountryId, mut k: Court, bench: &[(u8, u32)], start: Date) {
    let set = &rules(ctx.data).court;
    let mut rng = ctx.rng("powers.court", c.0 as u64);
    let p = &w.country(c).politics;
    let mut list: Vec<Option<u8>> = bench.iter().flat_map(|(i, n)| vec![Some(*i); *n as usize]).collect();
    while list.len() < k.size as usize { list.push(None); }
    let center = p.center;
    let ruler = government::lead_views(p);
    k.judges = list.into_iter().take(k.size as usize).map(|party| {
        let base = if k.doctrine { ruler } else { party.and_then(|i| p.parties.get(i as usize)).map_or(center, |q| q.views) };
        let views = std::array::from_fn(|a| (base[a] * set.bench[0] + rng.normal() * set.bench[1]).clamp(-1.0, 1.0));
        Judge { person: None, views, party, until: (k.term_months > 0).then(|| start.plus(1 + rng.below(k.term_months as usize) as i32)), vacant: None }
    }).collect();
    w.country_mut(c).politics.powers.court = Some(k);
}

pub fn merit(co: &Country, data: &GameData, date: Date, ops: &[LawOp], bypass: bool) -> (f64, Vec<String>) {
    let set = &rules(data).court;
    let p = &co.politics;
    let mut g: Vec<(f64, &str)> = vec![];
    for o in ops {
        match o {
            LawOp::SetPolicy { policy, value } => if let Some(i) = data.find_policy(policy) {
                let d = &data.policies[i.i()];
                let k = set.harsh.get(policy).copied().unwrap_or(0.0);
                let move_ = (value - co.policy(i)) / (d.max - d.min).max(1e-9) * k.signum();
                let level = if k < 0.0 { 1.0 - value } else { *value };
                if k != 0.0 && move_ > set.move_from { g.push((k.abs() * (move_ * set.rights[0] + set.rights[1] * level).min(1.0), "rights")); }
                if matches!(policy.as_str(), "election_threshold" | "district_seats") {
                    let r = ballot_rules(data);
                    let near = p.next_election.is_some_and(|n| n.months_since(date) < r.settled_months);
                    let size = ((value - co.policy(i)).abs() / (d.max - d.min).max(1e-9)).min(1.0);
                    if size > set.move_from { g.push(((r.ballot_grounds[0] + r.ballot_grounds[1] * size + if near { r.ballot_grounds[2] } else { 0.0 }).min(1.0), "democracy")); }
                }
                if d.domain == "tax" && *value > set.tax_from && move_ >= 0.0 { g.push((set.tax[0] + (value - set.tax_from) * set.tax[1], "property")); }
            },
            LawOp::Nationalize { compensation, .. } => g.push(((1.0 - compensation) * set.seized, "property")),
            LawOp::IndustryRule { rule, compensation, .. } => g.push(match rule { Rule::State | Rule::Monopoly => ((1.0 - compensation) * set.state_rule[0] + set.state_rule[1], "property"), Rule::Closed => (set.closed[0] + set.closed[1] * (1.0 - compensation), "enterprise"), _ => (set.other_rule, "enterprise") }),
            LawOp::Institution { institution, compensation, months, .. } => if let (Some(i), Some(d)) = (co.institutions.list.get(institution), data.book.institution(institution)) {
                let new = ni_core::statute::change(i.now, o);
                if i.vested > set.vested_from && new != i.now { g.push(((i.vested * (1.0 - compensation) * (1.0 - (*months as f64 / set.vested_ease[0]).min(set.vested_ease[1]))).min(1.0), "vested")); }
                if d.guaranteed { g.push((set.guarantee, "guarantee")); }
            },
            LawOp::Ban { subject, on: true, penalty, .. } => {
                let hard = data.book.matter("ban", subject).is_some_and(|m| m.constitutional);
                g.push((if *penalty == Penalty::Death { set.ban_death } else if hard { set.ban_right } else { set.ban_other[0] + set.ban_other[1] * penalty.weight() }, if hard { "rights" } else { "liberty" }));
            }
            LawOp::Limit { matter, on: true, .. } => g.push((if data.book.matter("limit", matter).is_some_and(|m| m.constitutional) { set.limit_right } else { set.limit_other }, "liberty")),
            LawOp::GoodLegality { legal: false, .. } => g.push((set.good, "liberty")),
            LawOp::BanParty { on: true, .. } => g.push((set.ban_party, "democracy")),
            LawOp::Embargo { country, on: true, .. } if data.find_country(country).is_some_and(|x| x == co.id) => {}
            _ => {}
        }
    }
    if bypass { g.push((set.decree[0] + set.decree[1] * if p.emergency.is_some() { 0.0 } else { 1.0 }, "decree")); }
    let calm = 1.0 - g.iter().fold(1.0, |a, x| a * (1.0 - x.0.clamp(0.0, 1.0)));
    g.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut names: Vec<String> = vec![];
    for (v, k) in g { if v > set.named && !names.iter().any(|n| n == k) { names.push(k.into()); } }
    names.truncate(set.named_most);
    (calm.clamp(0.0, 1.0), names)
}

pub fn hold(co: &Country, data: &GameData) -> f64 {
    let p = &co.politics;
    let camp = government::lead(p).map_or(0, |i| p.parties[i as usize].seats) as f64;
    let master = !p.regime.democratic() || laws::strong(co, data) || p.seats_total > 0 && camp >= p.seats_total as f64 * p.chamber.constitutional.max(0.5);
    if master { data.find_policy("judicial_independence").map_or(0.0, |i| 1.0 - co.policy(i)).clamp(0.0, 1.0) } else { 0.0 }
}
fn wish(w: &World, data: &GameData, c: CountryId, law: CauseId) -> f64 {
    let p = &w.country(c).politics;
    let Some(l) = p.laws.iter().rev().find(|l| l.cause == law) else { return 0.0 };
    let by = w.causes.get(law.0 as usize).and_then(|x| x.args.get("by")).and_then(|x| serde_json::from_value::<EntityRef>(x.clone()).ok());
    let own = l.date >= p.government.since && match by { Some(EntityRef::Party(_, i)) => p.governing(i), _ => true };
    if own { return 1.0; }
    let liking = -parliament::ideology(w, data, c, &l.previous, &government::lead_views(p), None);
    if liking > 0.0 { 1.0 } else if liking < 0.0 { -1.0 } else { 0.0 }
}

pub struct Opinion { pub strikes: f64, pub why: Vec<(f64, &'static str)> }
pub fn opinion(w: &World, data: &GameData, c: CountryId, case: &Case, j: &Judge) -> Option<Opinion> {
    let p = &w.country(c).politics;
    let k = p.powers.court.as_ref()?;
    let set = &rules(data).court;
    let x = w.person(j.person?);
    let t = &x.traits;
    let bias = 1.0 - set.bias * t.integrity;
    let likes = case.lean.iter().find(|l| l.0 == x.id).map(|l| l.1).unwrap_or_else(|| p.laws.iter().rev().find(|l| l.cause == case.law).map_or(0.0, |l| -parliament::ideology(w, data, c, &l.previous, &x.views, None)));
    let mut why = vec![
        (((case.merit - set.constitution[0]) * set.constitution[1]) * (set.constitution[2] + set.constitution[3] * t.integrity), "why.court.constitution"),
        (set.reading * x.misjudges(x.skill(Skill::Law), case.id as u64), "why.court.reading"),
        (-likes * if k.doctrine { set.views_doctrine } else { set.views[0] * bias + set.views[1] }, "why.court.views"),
        (-x.opinion_of(EntityRef::Country(c)) * set.government * bias, "why.court.government"),
        (-x.fear * set.fear[0] * (1.0 - set.fear[1] * t.courage), "why.court.fear"),
        (-wish(w, data, c, case.law) * hold(w.country(c), data) * (1.0 - x.fear) * set.fear[0] * (1.0 - set.fear[1] * t.courage), "why.court.hold"),
        (case.pressure * (t.courage + t.integrity - set.pressure[0]) * set.pressure[1], "why.court.pressure"),
    ];
    if let Some(i) = j.party { why.push((if p.governing(i) { set.appointed[0] } else { set.appointed[1] } * bias, "why.court.appointed")); }
    for (who, v) in &case.promises { if Some(*who) == j.person { why.push((*v, "why.court.promise")); } }
    why.retain(|x| x.0.abs() > set.reason_shown);
    why.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    Some(Opinion { strikes: why.iter().map(|x| x.0).sum(), why })
}
pub fn case_ops(w: &World, c: CountryId, law: CauseId) -> Vec<LawOp> { w.country(c).politics.laws.iter().rev().find(|l| l.cause == law).map(|l| l.ops.clone()).unwrap_or_default() }
pub fn sitting(k: &Court, w: &World) -> usize { k.judges.iter().filter(|j| j.person.is_some_and(|p| w.person(p).active())).count() }
pub fn paralysed(k: &Court, w: &World, data: &GameData) -> bool { (sitting(k, w) as f64) < k.size as f64 * rules(data).court.quorum }

pub fn reserved(co: &Country, data: &GameData, date: Date, ops: &[LawOp]) -> bool { laws::decree_cost(co, data, date, ops).is_none_or(|x| x > 0.0) }
pub fn risk(co: &Country, data: &GameData, date: Date, ops: &[LawOp], bypass: bool) -> Option<Vec<String>> {
    let k = co.politics.powers.court.as_ref()?;
    if !bypass && !k.doctrine && parliament::constitutional(co, data, ops) { return None; }
    let (m, grounds) = merit(co, data, date, ops, bypass);
    (m * k.reach >= rules(data).court.floor).then_some(grounds)
}
pub struct Reading { pub merit: f64, pub grounds: Vec<String>, pub lean: Vec<(PersonId, f64)> }
pub fn read(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], bypass: bool) -> Option<Reading> {
    let co = w.country(c);
    let k = co.politics.powers.court.as_ref()?;
    if parliament::constitutional(co, data, ops) && !bypass && !k.doctrine { return None; }
    let set = &rules(data).court;
    let (mut m, grounds) = merit(co, data, w.date, ops, bypass);
    if k.doctrine { m = (m * set.doctrine[0] - parliament::ideology(w, data, c, ops, &government::lead_views(&co.politics), None).min(0.0) * set.doctrine[1]).min(1.0); }
    if m * k.reach < set.floor { return None; }
    Some(Reading { merit: m, grounds, lean: k.judges.iter().filter_map(|j| j.person).map(|j| (j, parliament::ideology(w, data, c, ops, &w.person(j).views, None))).collect() })
}
pub fn consider(w: &mut World, ctx: &Ctx, c: CountryId, reading: Reading, mood: &[f64], law: CauseId, exposures: &[Exposure]) {
    let Reading { merit: m, grounds, lean } = reading;
    let p = &w.country(c).politics;
    let Some(k) = &p.powers.court else { return };
    let t = &tenure::book(ctx.data).w.court;
    let set = &rules(ctx.data).court;
    let sues = |liking: f64| -liking * m > t.bring;
    let previous = p.laws.iter().rev().find(|l| l.cause == law).map(|l| l.previous.clone()).unwrap_or_default();
    let president = p.presidency.as_ref().filter(|x| !x.party.is_some_and(|i| p.governing(i))).and_then(|_| crate::powers::president::holder(w, c)).filter(|_| sues(-parliament::ideology(w, ctx.data, c, &previous, &crate::powers::president::views(w, c), None)));
    let against: Vec<(f64, u8)> = p.parties.iter().enumerate().filter(|(i, q)| q.live() && q.seats > 0 && !p.governing(*i as u8)).map(|(i, _)| (mood.get(i).copied().unwrap_or(0.0), i as u8)).filter(|x| sues(x.0)).collect();
    let signed: u32 = against.iter().map(|x| p.parties[x.1 as usize].seats as u32).sum();
    let party = against.into_iter().filter(|_| signed as f64 >= p.seats_total as f64 * t.petition).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let region = p.powers.governors.iter().find(|g| g.refuses.contains(&law)).map(|g| EntityRef::Region(g.region));
    let harmed = exposures.iter().filter(|x| x.magnitude < set.harmed && matches!(x.target, EntityRef::Firm(_) | EntityRef::Media(..))).min_by(|a, b| a.magnitude.total_cmp(&b.magnitude)).map(|x| x.target);
    let Some(by) = region.or(president.map(EntityRef::Person)).or(party.map(|x| EntityRef::Party(c, x.1))).or(harmed) else { return };
    let title = title_of(w, c, law);
    let mut rng = ctx.rng("powers.case", (c.0 as u64) << 32 | law.0 as u64);
    let wise: Vec<f64> = k.judges.iter().filter_map(|j| j.person).map(|x| w.person(x).skill(Skill::Law)).collect();
    let slow = (set.slow[0] * (set.slow[1] - wise.iter().sum::<f64>() / wise.len().max(1) as f64)).clamp(0.0, set.slow[2]).round() as i32;
    let due = w.date.plus(if k.doctrine { set.doctrine_due } else { set.due[0] + rng.below(set.due[1] as usize) as i32 + slow });
    let date = w.date;
    let k = w.country_mut(c).politics.powers.court.as_mut().expect("court");
    let id = k.next;
    k.next += 1;
    k.cases.push(Case { id, law, title: title.clone(), by, grounds: grounds.clone(), merit: m * k.reach, filed: date, due, state: CaseState::Pending, ruled: None, votes: vec![], promises: vec![], pressure: 0.0, lean });
    if k.cases.len() > set.cases_kept { if let Some(i) = k.cases.iter().position(|x| !matches!(x.state, CaseState::Pending | CaseState::Struck)) { k.cases.remove(i); } }
    let g = government::weight(w.country(c));
    w.emit(Event::new("politics.court_case", set.loud_case * g).country(c).entity(by).cause(law).args(args! {"country" => EntityRef::Country(c), "who" => by, "title" => title, "why" => grounds.first().map_or(String::new(), |x| format!("#ground.{x}"))}));
}

fn rule(w: &mut World, ctx: &Ctx, c: CountryId, id: u32) {
    let Some(k) = &w.country(c).politics.powers.court else { return };
    let Some(case) = k.cases.iter().find(|x| x.id == id).cloned() else { return };
    let set = &rules(ctx.data).court;
    let date = w.date;
    let alive = w.country(c).politics.laws.iter().any(|l| l.cause == case.law && !l.repealed);
    if !alive || paralysed(k, w, ctx.data) {
        let stuck = alive;
        if let Some(x) = find(w, c, id) { if stuck { x.due = date.plus(set.stuck); } else { x.state = CaseState::Dropped; } }
        if stuck { w.emit(Event::new("politics.court_paralysed", set.loud_stuck).country(c).args(args! {"country" => EntityRef::Country(c), "title" => case.title})); }
        return;
    }
    let votes: Vec<(PersonId, bool, String)> = k.judges.iter().filter(|j| j.person.is_some_and(|p| w.person(p).active())).filter_map(|j| { let o = opinion(w, ctx.data, c, &case, j)?; let yes = o.strikes > 0.0; let why = o.why.iter().find(|x| (x.0 > 0.0) == yes).map_or("why.court.constitution", |x| x.1); Some((j.person?, yes, why.to_string())) }).collect();
    let against = votes.iter().filter(|v| v.1).count();
    let struck = against * 2 > votes.len();
    let (n, m) = (against, votes.len() - against);
    if let Some(x) = find(w, c, id) { x.votes = votes; x.ruled = Some(date); x.state = if struck { CaseState::Struck } else { CaseState::Upheld }; x.due = date.plus(set.obey_by); }
    let g = government::weight(w.country(c));
    let a = args! {"country" => EntityRef::Country(c), "title" => case.title.clone(), "yes" => n, "no" => m, "why" => case.grounds.first().map_or(String::new(), |x| format!("#ground.{x}"))};
    if struck {
        let p = &mut w.country_mut(c).politics;
        p.capital = (p.capital - set.struck_capital).max(0.0);
        w.emit(Event::new("politics.court_struck", set.loud_struck * g).country(c).cause(case.law).args(a));
    } else { w.emit(Event::new("politics.court_upheld", set.loud_upheld * g).country(c).cause(case.law).args(a)); }
}
fn find(w: &mut World, c: CountryId, id: u32) -> Option<&mut Case> { w.country_mut(c).politics.powers.court.as_mut()?.cases.iter_mut().find(|x| x.id == id) }

pub fn comply(w: &mut World, ctx: &Ctx, c: CountryId, id: u32) -> Result<CauseId, String> {
    let case = find(w, c, id).filter(|x| matches!(x.state, CaseState::Struck | CaseState::Defied)).cloned().ok_or("there is no such ruling")?;
    let cause = w.cause(None, "cause.court", args! {"title" => case.title.clone(), "country" => EntityRef::Country(c)}, false);
    let previous = w.country(c).politics.laws.iter().rev().find(|l| l.cause == case.law && !l.repealed).map(|l| l.previous.clone());
    if let Some(ops) = previous {
        ni_core::laws::enact(w, ctx.data, c, &ops, cause);
        if let Some(l) = w.country_mut(c).politics.laws.iter_mut().find(|l| l.cause == case.law) { l.repealed = true; }
    }
    let set = &rules(ctx.data).court;
    let k = w.country_mut(c).politics.powers.court.as_mut().ok_or("there is no court")?;
    k.authority = (k.authority + set.obeyed).min(1.0);
    if let Some(x) = find(w, c, id) { x.state = CaseState::Obeyed; }
    w.emit(Event::new("politics.court_obeyed", set.loud_obeyed).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "title" => case.title}));
    Ok(cause)
}
pub fn defy_cost(co: &Country, data: &GameData) -> (f64, f64) {
    let set = &rules(data).court;
    let a = co.politics.powers.court.as_ref().map_or(0.0, |k| k.authority);
    (set.defy_legitimacy[0] + set.defy_legitimacy[1] * a, set.defy_mood[0] + set.defy_mood[1] * a)
}
pub fn defy(w: &mut World, ctx: &Ctx, c: CountryId, id: u32) -> Result<CauseId, String> {
    let case = find(w, c, id).filter(|x| x.state == CaseState::Struck).cloned().ok_or("there is no such ruling")?;
    let set = &rules(ctx.data).court;
    let (legit, mood) = defy_cost(w.country(c), ctx.data);
    let cause = w.cause(Some(c), "cause.defy_court", args! {"title" => case.title.clone(), "country" => EntityRef::Country(c)}, false);
    let authority = w.country(c).politics.powers.court.as_ref().map_or(0.0, |k| k.authority);
    if let Some(x) = find(w, c, id) { x.state = CaseState::Defied; }
    let date = w.date;
    let co = w.country_mut(c);
    if let Some(i) = ctx.data.find_policy("judicial_independence") { co.policies[i.i()] = (co.policies[i.i()] - set.defy_independence * authority).max(0.0); }
    let p = &mut co.politics;
    if let Some(k) = &mut p.powers.court { k.authority = (k.authority - set.defy_authority).max(set.authority_least); }
    p.legitimacy = (p.legitimacy - legit).max(0.0);
    co.explain.add("legitimacy", "why.legitimacy.defied_court", -legit, Some(cause));
    let views: Vec<Views> = w.country(c).group_views();
    for (i, v) in views.iter().enumerate() { w.impact(EntityRef::Group(c, i as u8), -mood * (set.defy_views[0] - set.defy_views[1] * v[2]).clamp(set.defy_views_bounds[0], set.defy_views_bounds[1]), 0.0, cause); }
    let judges: Vec<PersonId> = w.country(c).politics.powers.court.iter().flat_map(|k| k.judges.iter().filter_map(|j| j.person)).collect();
    for j in judges { let x = w.person_mut(j); let v = set.defy_judges * x.traits.integrity; x.memories.push(Memory { cause: Some(cause), args: args! {"title" => case.title.clone()}, ..Memory::new(date, EntityRef::Country(c), v, "memory.court_defied") }); }
    let g = government::weight(w.country(c));
    w.emit(Event::new("politics.court_defied", set.loud_defied * g).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "title" => case.title}));
    Ok(cause)
}
fn defiant(w: &World, data: &GameData, c: CountryId) -> bool {
    let set = &rules(data).court;
    let p = &w.country(c).politics;
    let v = government::lead_views(p);
    let k = p.powers.court.as_ref().map_or(1.0, |k| k.authority);
    let person = w.people.get(p.leader().i()).map_or(0.5, |x| x.traits.integrity);
    v[2] * set.defiant[0] - k * set.defiant[1] - person * set.defiant[2] + set.defiant[3] + if p.regime.democratic() { 0.0 } else { set.defiant_autocrat } > 0.0
}

pub fn candidates(w: &World, data: &GameData, c: CountryId) -> Vec<PersonId> {
    let p = &w.country(c).politics;
    let Some(k) = &p.powers.court else { return vec![] };
    let role = if k.doctrine { Role::Cleric } else { Role::Judge };
    let mut v: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.active() && x.roles[0] == role && !k.judges.iter().any(|j| j.person == Some(x.id)) && x.age(w.date) < rules(data).court.named_age).map(|x| x.id).collect();
    v.sort_by(|a, b| w.person(*b).skill(Skill::Law).total_cmp(&w.person(*a).skill(Skill::Law)).then(a.cmp(b)));
    v
}
pub fn consent(w: &World, data: &GameData, c: CountryId, who: PersonId) -> f64 {
    let set = &rules(data).court;
    let p = &w.country(c).politics;
    let x = w.person(who);
    let Some(k) = &p.powers.court else { return 0.0 };
    let fit = |v: &Views| set.fit[0] - view_distance(&x.views, v) + set.fit[1] * (x.skill(Skill::Law) - set.fit[2]) + set.fit[3] * (x.traits.integrity - set.fit[4]);
    let seats = |need: f64| {
        let total = p.seats_total.max(1) as f64;
        let mut own = p.coalition_seats() as f64 / total;
        let mut rest: Vec<(f64, f64)> = p.parties.iter().enumerate().filter(|(i, q)| q.seats > 0 && !p.governing(*i as u8)).map(|(_, q)| (fit(&q.views) + set.fit_relation * q.relation, q.seats as f64 / total)).collect();
        rest.sort_by(|a, b| b.0.total_cmp(&a.0));
        if own >= need { return set.assured; }
        for (s, n) in rest { own += n; if own >= need { return s; } }
        -1.0
    };
    match k.appoint {
        Appoint::Government | Appoint::Ruler => set.assured,
        Appoint::Commission => set.commission[0] * (x.skill(Skill::Law) + x.traits.integrity) - set.commission[1],
        Appoint::Parliament => seats(set.named_by[0]),
        Appoint::Supermajority => seats(set.named_by[1]),
        Appoint::President => if p.regime == Regime::Presidential {
            match &p.powers.house { Some(h) => { let own: f64 = h.shares.iter().enumerate().filter(|(i, _)| p.governing(*i as u8)).map(|x| x.1).sum(); if own >= rules(data).president.senate_own { set.assured } else { p.parties.iter().enumerate().filter(|(i, _)| !p.governing(*i as u8)).max_by(|a, b| h.shares.get(a.0).unwrap_or(&0.0).total_cmp(h.shares.get(b.0).unwrap_or(&0.0))).map_or(0.0, |(_, q)| fit(&q.views)) } } None => set.assured }
        } else if crate::powers::president::own_camp(p) { set.assured } else { fit(&crate::powers::president::views(w, c)) + set.fit_relation * crate::powers::president::trust(w, data, c) },
    }
}
pub fn seat(w: &mut World, data: &GameData, c: CountryId, who: PersonId) -> Result<(), String> {
    let set = &rules(data).court;
    let date = w.date;
    let views = w.person(who).views;
    let lead = government::lead(&w.country(c).politics);
    let v = government::lead_views(&w.country(c).politics);
    let k = w.country_mut(c).politics.powers.court.as_mut().ok_or("no court reviews laws in this country")?;
    let term = k.term_months;
    let j = k.judges.iter_mut().find(|j| j.vacant.is_some()).ok_or("there is no vacancy on the court")?;
    *j = Judge { person: Some(who), views, party: lead.filter(|_| view_distance(&views, &v) < set.own_camp), until: (term > 0).then(|| date.plus(term)), vacant: None };
    let x = w.person_mut(who);
    x.influence = x.influence.max(set.judge_influence);
    x.memories.push(Memory::new(date, EntityRef::Country(c), set.grateful[0] * (1.0 - set.grateful[1] * x.traits.integrity), "memory.court_named"));
    w.emit(Event::new("politics.judge_named", set.loud_named).country(c).entity(EntityRef::Person(who)).args(args! {"country" => EntityRef::Country(c), "who" => EntityRef::Person(who)}));
    Ok(())
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).court;
    let date = w.date;
    let co = w.country(c);
    let Some(k) = &co.politics.powers.court else { return };
    let gone: Vec<usize> = k.judges.iter().enumerate().filter(|(_, j)| j.vacant.is_none() && (j.until.is_some_and(|d| d <= date) || j.person.is_some_and(|p| !w.person(p).active() || w.person(p).age(date) > set.leaves_at))).map(|x| x.0).collect();
    let manual = co.played() && k.appoint != Appoint::Commission && !co.steered("justice");
    let independence = ctx.data.find_policy("judicial_independence").map_or(0.5, |i| co.policy(i));
    for i in &gone {
        let old = w.country(c).politics.powers.court.as_ref().and_then(|k| k.judges[*i].person);
        if let Some(j) = w.country_mut(c).politics.powers.court.as_mut().and_then(|k| k.judges.get_mut(*i)) { j.person = None; j.vacant = Some(date); }
        if let (true, Some(p)) = (manual, old) { w.emit(Event::new("politics.judge_left", set.loud_left).country(c).entity(EntityRef::Person(p)).args(args! {"country" => EntityRef::Country(c), "who" => EntityRef::Person(p)})); }
    }
    if let Some(k) = &mut w.country_mut(c).politics.powers.court { k.authority += ((set.authority_to[0] + set.authority_to[1] * independence) - k.authority) * set.authority_pace; }
    let open: Vec<Date> = w.country(c).politics.powers.court.iter().flat_map(|k| k.judges.iter().filter_map(|j| j.vacant)).collect();
    if let Some(since) = open.iter().min() {
        if !manual || date.months_since(*since) >= set.vacancy {
            let mine = government::lead_views(&w.country(c).politics);
            let own = w.country(c).politics.powers.court.as_ref().is_some_and(|k| k.appoint != Appoint::Commission);
            let best = candidates(w, ctx.data, c).into_iter().filter(|p| consent(w, ctx.data, c, *p) > set.consent_least).map(|p| { let x = w.person(p); (x.skill(Skill::Law) + x.traits.integrity * set.pick[0] - if own { set.pick[1] * view_distance(&x.views, &mine) } else { 0.0 }, p) }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((_, p)) = best { let _ = seat(w, ctx.data, c, p); }
        }
    }
    let due: Vec<(u32, CaseState)> = w.country(c).politics.powers.court.iter().flat_map(|k| k.cases.iter().filter(|x| x.due <= date).map(|x| (x.id, x.state))).collect();
    for (id, s) in due {
        match s {
            CaseState::Pending => rule(w, ctx, c, id),
            CaseState::Struck => { let player = w.country(c).played(); let _ = if !player && defiant(w, ctx.data, c) { defy(w, ctx, c, id) } else { comply(w, ctx, c, id) }; }
            _ => {}
        }
    }
}
