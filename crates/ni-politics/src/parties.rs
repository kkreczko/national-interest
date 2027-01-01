use crate::{appeal::{self, Unmet}, brand, elections, government, parliament, rules::rules, support};
use ni_core::prelude::*;
use std::collections::BTreeSet;
use EntityRef as E;

pub const KINDS: [&str; 13] = ["civic", "protest", "issue", "regional", "oligarch", "religious", "green", "union", "officer", "left", "right", "centre", "puppet"];

pub fn count(p: &Politics) -> usize { p.parties.iter().filter(|q| q.live() || q.pending.is_some() && q.dissolved.is_none()).count() }
pub fn room(p: &Politics, data: &GameData) -> bool { let set = &rules(data).parties; count(p) < set.live_most && p.parties.len() < set.ever_most }
pub fn prune(p: &mut Politics) {
    let lists: Vec<Option<u8>> = p.parties.iter().map(|q| q.list.filter(|_| q.live())).collect();
    for q in &mut p.parties { if q.list.is_some() && lists.iter().filter(|l| **l == q.list).count() < 2 || !q.live() { q.list = None; } }
}
pub fn closed(co: &Country, data: &GameData) -> bool { matches!(co.politics.regime, Regime::OneParty | Regime::AbsoluteMonarchy | Regime::Theocracy | Regime::Junta) || co.policy(data.policy("party_restrictions")) > rules(data).parties.closed_from }

pub fn members(w: &World) -> Vec<Vec<PersonId>> {
    let mut v = vec![vec![]; w.countries.len()];
    for x in w.people.iter().filter(|x| x.active()) { v[x.country.i()].push(x.id); }
    v
}
fn political(x: &Person) -> bool { x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Minister)) }
fn chief(p: &Politics, x: PersonId) -> bool { x == p.government.leader || p.parties.iter().any(|q| q.dissolved.is_none() && q.leader == Some(x)) || p.presidency.as_ref().is_some_and(|z| z.person == Some(x)) || p.ruler.as_ref().is_some_and(|z| z.person == Some(x)) }
pub fn bond(w: &World, data: &GameData, a: Option<PersonId>, b: Option<PersonId>) -> f64 {
    let set = &rules(data).parties;
    let (Some(a), Some(b)) = (a, b) else { return 0.0 };
    if a.i() >= w.people.len() || b.i() >= w.people.len() { return 0.0; }
    let ties: f64 = w.ties.of(E::Person(a)).filter(|t| t.to == E::Person(b)).map(|t| match t.kind { TieKind::Friend | TieKind::Family | TieKind::Patron => set.tie[0], TieKind::Rival => set.tie[1], _ => 0.0 } * t.strength).sum();
    (set.opinion * (w.person(a).opinion_of(E::Person(b)) + w.person(b).opinion_of(E::Person(a))) + ties).clamp(-1.0, 1.0)
}

pub fn rehome(w: &mut World, data: &GameData, c: CountryId, who: &[PersonId], to: Option<u8>) {
    if who.is_empty() { return; }
    let date = w.date;
    let ours = |t: &Tie| t.kind == TieKind::Member && matches!(t.to, E::Party(k, _) if k == c);
    let mut had = BTreeSet::new();
    match to {
        Some(i) => for x in who { if w.ties.retarget(E::Person(*x), E::Party(c, i), ours) { had.insert(E::Person(*x)); } },
        None => for x in who { w.ties.cut(E::Person(*x), ours); },
    }
    for x in who {
        w.person_mut(*x).party = to;
        if let (Some(i), false) = (to, had.contains(&E::Person(*x))) { w.ties.add(Tie { from: E::Person(*x), to: E::Party(c, i), kind: TieKind::Member, strength: rules(data).parties.member, since: date, hidden: false, known_to: vec![] }); }
    }
    let p = &mut w.country_mut(c).politics;
    for x in who { match to { Some(i) => { p.roster.insert(*x, i); } None => { p.roster.remove(x); } } }
}

pub fn enter(w: &mut World, ctx: &Ctx, c: CountryId, i: usize, share: f64) {
    let q = &mut w.country_mut(c).politics.parties[i];
    q.banned = false;
    q.pending = None;
    q.cells = 0.0;
    q.fading = 0;
    let d = appeal::drivers(w, ctx, c, i);
    let co = w.country_mut(c);
    co.politics.parties[i].drivers = d;
    support::fit(co, &[(i, share.clamp(rules(ctx.data).parties.share[0], rules(ctx.data).parties.share[1]))]);
}

#[derive(Clone, Debug, Default)]
pub struct Seed { pub kind: String, pub views: Views, pub founder: Option<PersonId>, pub issue: Option<String>, pub region: Option<RegionId>, pub group: Option<u8>, pub from: Vec<u8>, pub name: Option<String>, pub money: f64, pub front: Option<OpId>, pub cause: Option<CauseId>, pub buzz: f64 }

pub fn create(w: &mut World, ctx: &Ctx, c: CountryId, s: &Seed) -> u8 {
    let set = &rules(ctx.data).parties;
    let date = w.date;
    let co = w.country(c);
    let i = co.politics.parties.len();
    let wing = brand::wing(&s.views, &co.politics.center);
    let mut b = brand::create(ctx.data, co, &s.kind, s.issue.as_deref(), s.region, wing, &mut ctx.rng("politics.brand", (c.0 as u64) << 16 | i as u64));
    if let Some(n) = s.name.as_ref().map(|n| n.trim()).filter(|n| !n.is_empty()) { b.pl = n.chars().take(60).collect(); b.en = b.pl.clone(); b.short = brand::short(&co.politics, n); }
    let (name, female, base) = s.founder.map_or((String::new(), false, 0.0), |x| { let x = w.person(x); (x.name(), x.female, set.founder_money[0] * x.influence + if x.roles.iter().any(|r| matches!(r, Role::Owner | Role::Ceo | Role::Banker)) { set.founder_money[1] } else { 0.0 }) });
    let mut q = Party { name_pl: b.pl, name_en: b.en, short: b.short, color: b.color, views: s.views.map(|x| x.clamp(-1.0, 1.0)), core: s.views, leader: s.founder, leader_name: name.clone(), leader_female: female, cohesion: set.new[0], relation: set.new[1], funds: base + s.money, organisation: set.new[2], buzz: s.buzz, founded: Some(date),
        origin: Origin { kind: s.kind.clone(), founder: s.founder, founder_name: name, from: s.from.clone(), issue: s.issue.clone(), region: s.region, group: s.group, cause: s.cause, front: s.front }, ..Default::default() };
    q.issues = appeal::ISSUES.iter().map(|x| (x.0.to_string(), appeal::natural(&q, x.0))).collect();
    if let Some(r) = s.region.filter(|_| s.kind == "regional") { q.strongholds = co.regions.iter().map(|x| (x.id, if x.id == r { set.strongholds[0] } else { set.strongholds[1] })).collect(); }
    if let Some(g) = s.group { q.courted[g as usize % 10] = set.courted; }
    let co = w.country_mut(c);
    co.politics.parties.push(q);
    let n = co.politics.parties.len();
    for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { g.party_support.resize(n, 0.0); }
    if let Some(f) = s.founder {
        rehome(w, ctx.data, c, &[f], Some(i as u8));
        let x = w.person_mut(f);
        if !x.roles.contains(&Role::Politician) { x.roles.push(Role::Politician); }
        x.influence = (x.influence + set.founder_influence).min(1.0);
        let mut m = Memory::new(date, E::Party(c, i as u8), set.founder_memory, "memory.founded_party");
        m.args = args! {"party" => E::Party(c, i as u8)};
        x.memories.push(m);
    }
    i as u8
}
fn back(w: &mut World, data: &GameData, c: CountryId, i: u8, founder: PersonId, kind: &str) {
    let set = &rules(data).parties;
    let date = w.date;
    let mut to: Vec<(E, f64)> = w.ties.of(E::Person(founder)).filter(|t| matches!(t.kind, TieKind::Owns | TieKind::Friend | TieKind::Patron | TieKind::Funds)).filter_map(|t| match t.to { E::Firm(_) => Some((t.to, t.strength)), E::Person(x) if w.person(x).active() && w.person(x).roles.iter().any(|r| matches!(r, Role::Owner | Role::Banker | Role::Ceo)) => Some((t.to, t.strength * set.patron[0])), _ => None }).collect();
    to.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    to.dedup_by_key(|x| x.0);
    let open = kind == "oligarch";
    for (e, s) in to.into_iter().take(set.backers_most) { w.ties.add(Tie { from: E::Party(c, i), to: e, kind: TieKind::Funds, strength: (set.patron[1] + set.patron[2] * s).min(set.patron[3]), since: date, hidden: !open, known_to: vec![] }); }
}
fn recruits(w: &World, data: &GameData, c: CountryId, crowd: &[PersonId], views: &Views, not: Option<PersonId>, max: usize) -> Vec<PersonId> {
    let set = &rules(data).parties.recruit;
    let p = &w.country(c).politics;
    let mut v: Vec<(f64, PersonId)> = crowd.iter().filter(|x| Some(**x) != not && !chief(p, **x)).filter_map(|id| {
        let x = w.person(*id);
        if x.office.is_some() || !x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Activist | Role::UnionLeader | Role::Scientist | Role::Mp)) { return None; }
        let now = x.party.and_then(|i| p.parties.get(i as usize)).map_or(set[0], |q| view_distance(&q.views, &x.views) + set[1] * q.taint - set[2] * x.traits.loyalty);
        let s = now - view_distance(views, &x.views) + set[3] * x.traits.ambition - set[4];
        (s > 0.0 && (x.party.is_none() || !x.roles.contains(&Role::Mp))).then_some((s, *id))
    }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(max).map(|x| x.1).collect()
}

pub fn founder(w: &World, data: &GameData, c: CountryId, crowd: &[PersonId], u: &Unmet) -> Vec<(f64, PersonId)> {
    let set = &rules(data).founding;
    let p = &w.country(c).politics;
    let home = E::Country(c);
    let issue = u.issue.as_ref().map_or("", |x| x.0.trim_start_matches("issue."));
    let mut v: Vec<(f64, PersonId)> = crowd.iter().filter_map(|id| {
        let x = w.person(*id);
        let age = x.age(w.date);
        if !(set.age[0]..=set.age[1]).contains(&age) || chief(p, *id) || x.roles.iter().any(|r| matches!(r, Role::Royal | Role::Criminal | Role::Spy)) { return None; }
        let t = &x.traits;
        let grudge = -x.opinion_of(home);
        if x.office.is_some() && grudge < set.grudge_in_office { return None; }
        let party = x.party.and_then(|i| p.parties.get(i as usize)).map_or(0.0, |q| set.tied[0] * t.loyalty + set.tied[1] - set.tied[2] * q.taint - set.tied[3] * view_distance(&q.views, &x.views));
        let fit = x.roles.iter().map(|r| match (r, issue) { (Role::UnionLeader, "jobs" | "incomes" | "inequality" | "prices") | (Role::Judge | Role::Journalist | Role::Activist, "corruption" | "freedom") | (Role::Officer, "crime" | "war") | (Role::Activist | Role::Scientist, "energy" | "health" | "schools" | "housing") | (Role::Cleric, "schools" | "migration") => set.fits[0], (Role::Activist | Role::UnionLeader | Role::Owner, _) => set.fits[1], _ => 0.0 }).fold(0.0, f64::max);
        Some((set.resolve_by[0] * t.ambition + set.resolve_by[1] * x.influence + set.resolve_by[2] * t.courage + set.resolve_by[3] * grudge.max(0.0) - set.resolve_by[4] * x.fear - set.resolve_by[5] * view_distance(&x.views, &u.views) - party + fit, *id))
    }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    v
}
fn kind_of(w: &World, data: &GameData, u: &Unmet, f: PersonId) -> (&'static str, Option<RegionId>) {
    let set = &rules(data).founding;
    let x = w.person(f);
    let r = |k: Role| x.roles.contains(&k);
    let issue = u.issue.as_ref().map_or("", |x| x.0.trim_start_matches("issue."));
    let hot = u.issue.as_ref().map_or(0.0, |x| x.1);
    let place = u.region.filter(|z| z.1 > set.place_from);
    let near = place.is_some_and(|z| x.region == Some(z.0));
    let mut s = [
        ("civic", set.kind_civic), ("issue", set.kind_issue[0] + set.kind_issue[1] * hot), ("protest", set.kind_protest[0] + set.kind_protest[1] * u.anger),
        ("regional", place.map_or(0.0, |z| (z.1 - 1.0) * set.kind_regional[0] + if near { set.kind_regional[1] } else { 0.0 })),
        ("union", if r(Role::UnionLeader) { set.kind_union[0] } else { 0.0 } + if matches!(issue, "jobs" | "incomes" | "inequality") { set.kind_union[1] } else { 0.0 }),
        ("officer", if r(Role::Officer) { set.kind_officer } else { 0.0 }), ("religious", if r(Role::Cleric) { set.kind_religious[0] } else { 0.0 } + set.kind_religious[1] * u.views[1].max(0.0)),
        ("oligarch", if r(Role::Owner) || r(Role::Ceo) || r(Role::Banker) { set.kind_oligarch } else { 0.0 }),
        ("green", if u.views[1] < set.kind_green[0] && x.views[1] < 0.0 { set.kind_green[1] - set.kind_green[2] * u.views[1] + if r(Role::Scientist) || r(Role::Activist) { set.kind_green[3] } else { 0.0 } + if matches!(issue, "energy" | "health") { set.kind_green[4] } else { 0.0 } } else { 0.0 }),
    ];
    s.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    (s[0].0, place.map(|z| z.0).filter(|_| s[0].0 == "regional"))
}
pub fn platform(data: &GameData, gap: &Views, own: &Views, kind: &str) -> Views { let set = &rules(data).founding; let (t, k) = (set.tilt.get(kind).copied().unwrap_or_default(), set.platform); std::array::from_fn(|a| (k[0] * gap[a] + k[1] * own[a] + k[2] * t[a]).clamp(-k[3], k[3])) }

fn pressure(w: &mut World, ctx: &Ctx, c: CountryId, u: &Unmet, crowd: &[PersonId]) {
    let set = &rules(ctx.data).founding;
    let date = w.date;
    let co = w.country(c);
    let p = &co.politics;
    let k = government::weight(co);
    let was = p.unmet;
    let step = ((u.level - u.barrier) * set.step[0]).clamp(set.step[1], set.step[2]);
    let room = room(p, ctx.data);
    let now = (was + step).clamp(0.0, 1.0);
    w.country_mut(c).politics.unmet = now;
    if was < set.vacuum && now >= set.vacuum {
        let g = u.groups.first().map_or(0, |g| g.0);
        w.emit(Event::new("politics.party_vacuum", set.loud_vacuum * k).country(c).args(args! {"country" => E::Country(c), "group" => E::Group(c, g)}));
    }
    if now < 1.0 || !room { return; }
    let Some((_, f)) = founder(w, ctx.data, c, crowd, u).first().copied().filter(|x| x.0 > set.resolve) else { return };
    let (kind, region) = kind_of(w, ctx.data, u, f);
    let views = platform(ctx.data, &u.views, &w.person(f).views, kind);
    let issue = u.issue.as_ref().filter(|x| x.1 > set.issue_from).map(|x| x.0.clone());
    let cause = w.cause(None, "cause.party_founded", args! {"who" => E::Person(f), "country" => E::Country(c), "group" => E::Group(c, u.groups.first().map_or(0, |g| g.0))}, false);
    let seed = Seed { kind: kind.into(), views, founder: Some(f), issue: issue.clone(), region, group: u.groups.first().map(|g| g.0), cause: Some(cause), buzz: set.buzz[0] + set.buzz[1] * u.anger, ..Default::default() };
    let old = w.person(f).party;
    let i = create(w, ctx, c, &seed);
    back(w, ctx.data, c, i, f, kind);
    let friends = recruits(w, ctx.data, c, crowd, &views, Some(f), set.friends);
    rehome(w, ctx.data, c, &friends, Some(i));
    let x = w.person(f);
    let share = (set.share[0] + set.share[1] * (u.level - u.barrier).max(0.0) + set.share[2] * x.influence).clamp(set.share[3], set.share[4]);
    let me = E::Party(c, i);
    let shut = closed(w.country(c), ctx.data);
    let p = &mut w.country_mut(c).politics;
    p.unmet = 0.0;
    if shut {
        let q = &mut p.parties[i as usize];
        q.banned = true;
        q.cells = share;
        w.emit(Event::new("politics.party_underground", set.loud_hidden * k).country(c).entity(me).entity(E::Person(f)).cause(cause).args(args! {"country" => E::Country(c), "party" => me, "who" => E::Person(f)}));
        return;
    }
    p.parties[i as usize].pending = Some(date.plus(1));
    p.anchors.insert(format!("launch/{i}"), share);
    let key = if old.is_some() { "politics.party_founded_defector" } else { "politics.party_founded" };
    let mut a = args! {"country" => E::Country(c), "party" => me, "who" => E::Person(f), "kind" => format!("#party.kind.{kind}"), "issue" => issue.map_or("#issue.change".to_string(), |x| format!("#{x}"))};
    if let Some(o) = old { a.insert("old".into(), json!(E::Party(c, o))); }
    w.emit(Event::new(key, set.loud * k).country(c).entity(me).entity(E::Person(f)).cause(cause).args(a));
}

fn registration(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).parties;
    let date = w.date;
    for i in 0..w.country(c).politics.parties.len() {
        let co = w.country(c);
        let q = &co.politics.parties[i];
        if q.dissolved.is_some() { continue; }
        let shut = closed(co, ctx.data) && !q.origin.kind.eq("puppet");
        if q.pending.is_some_and(|d| d <= date) {
            if shut { refuse(w, ctx, c, i as u8); continue; }
            let share = w.country_mut(c).politics.anchors.remove(&format!("launch/{i}")).unwrap_or(set.launched);
            enter(w, ctx, c, i, share);
        } else if q.banned {
            let u = set.hidden[0] * co.politics.unmet + set.hidden[1] * (set.hidden[2] - co.politics.approval).max(0.0) + co.politics.revolt * set.hidden[3];
            let hunted = set.hidden[4] * co.politics.pillars[1] * if co.politics.regime.democratic() { set.hidden[5] } else { 1.0 };
            let q = &mut w.country_mut(c).politics.parties[i];
            if q.cells <= 0.0 { continue; }
            q.cells = (q.cells + q.cells * (u - hunted) * set.hidden[6]).clamp(0.0, set.hidden_bounds[0]);
            if q.cells < set.hidden_bounds[1] { retire(w, ctx.data, c, i as u8, None); }
        }
    }
}
pub fn refuse(w: &mut World, ctx: &Ctx, c: CountryId, i: u8) {
    let set = &rules(ctx.data).parties;
    let (me, home) = (E::Party(c, i), E::Country(c));
    let k = government::weight(w.country(c));
    let cause = w.cause(Some(c), "cause.party_refused", args! {"party" => me, "country" => home}, false);
    let co = w.country_mut(c);
    let share = co.politics.anchors.remove(&format!("launch/{i}")).unwrap_or(set.launched);
    let q = &mut co.politics.parties[i as usize];
    q.pending = None;
    q.banned = true;
    q.cells = share;
    let founder = q.origin.founder;
    outcry(w, ctx, c, i, share, cause);
    if let Some(f) = government::valid(w, c, founder) { let m = Memory { cause: Some(cause), args: args! {"party" => me}, ..Memory::new(w.date, home, set.refused_memory, "memory.party_refused") }; w.person_mut(f).memories.push(m); }
    w.emit(Event::new("politics.party_refused", (set.loud_refused[0] + set.loud_refused[1] * share).min(set.loud_refused[2]) * k).country(c).entity(me).cause(cause).args(args! {"country" => home, "party" => me}));
}
pub fn outcry(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, voters: f64, cause: CauseId) {
    let set = &rules(ctx.data).parties;
    let co = w.country_mut(c);
    let free = co.politics.regime.democratic();
    let hit = if free { set.outcry_free[0] + voters * set.outcry_free[1] } else { voters * set.outcry_other };
    co.politics.legitimacy = (co.politics.legitimacy - hit).max(0.0);
    co.politics.revolt = (co.politics.revolt + voters * set.outcry_revolt[0]).min(set.outcry_revolt[1]);
    co.explain.add("legitimacy", "why.legitimacy.ban", -hit, Some(cause));
    let v = co.politics.parties[i as usize].views;
    let near: Vec<(u8, f64)> = (0..10u8).map(|k| { let (mut d, mut n) = (0.0, 0.0); for g in co.regions.iter().filter_map(|r| r.groups.get(k as usize)) { d += view_distance(&g.views, &v) * g.size; n += g.size; } (k, d / f64::max(n, 1e-9)) }).collect();
    for (k, d) in near { let m = -(set.outcry_groups[0] - d).max(0.0) * (set.outcry_groups[1] + set.outcry_groups[2] * voters); if m < set.outcry_groups[3] { w.impact(E::Group(c, k), m, 0.0, cause); } }
    for o in w.country_ids().filter(|o| *o != c).collect::<Vec<_>>() {
        if !w.country(o).politics.regime.democratic() { continue; }
        let care = ctx.data.countries[o.i()].ind("voice");
        w.diplomacy.add_score(c, o, -(set.outcry_abroad[0] + set.outcry_abroad[1] * voters) * care);
    }
}

pub fn retire(w: &mut World, data: &GameData, c: CountryId, i: u8, heir: Option<u8>) {
    let date = w.date;
    let crowd: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.party == Some(i)).map(|x| x.id).collect();
    rehome(w, data, c, &crowd, heir);
    let me = E::Party(c, i);
    match heir {
        Some(h) => { for t in w.ties.list.iter_mut() { if t.from == me { t.from = E::Party(c, h); } if t.to == me { t.to = E::Party(c, h); } } w.ties.reindex(); }
        None => w.ties.retain(|t| t.from != me && t.to != me),
    }
    let co = w.country_mut(c);
    let p = &mut co.politics;
    let swap = |x: &mut Vec<u8>| { let at = x.iter().position(|y| *y == i); if let Some(at) = at { match heir { Some(h) if !x.contains(&h) => x[at] = h, _ => { x.remove(at); } } } };
    swap(&mut p.government.coalition);
    match heir { Some(h) => p.portfolio.iter_mut().filter(|x| x.1 == i).for_each(|x| x.1 = h), None => p.portfolio.retain(|x| x.1 != i) }
    if let Some(x) = &mut p.presidency { if x.party == Some(i) { x.party = heir; } }
    match heir { Some(h) => p.pledges.iter_mut().filter(|x| x.to == Some(i)).for_each(|x| x.to = Some(h)), None => p.pledges.retain(|x| x.to != Some(i)) }
    for b in p.bills.iter_mut().filter(|b| b.stage == BillStage::Debate) {
        if b.proposer == me { match heir { Some(h) => b.proposer = E::Party(c, h), None => b.stage = BillStage::Withdrawn } }
        b.support.retain(|x| x.0 != i);
    }
    p.anchors.remove(&format!("launch/{i}"));
    let q = &mut p.parties[i as usize];
    (q.dissolved, q.heir, q.banned, q.pending, q.list, q.leader) = (Some(date), heir, true, None, None, None);
    (q.seats, q.vote, q.polls, q.funds, q.cells) = (0, 0.0, 0.0, 0.0, 0.0);
    q.leader_name.clear();
    q.drivers.clear();
    for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { if let Some(x) = g.party_support.get_mut(i as usize) { *x = 0.0; } }
    prune(&mut co.politics);
}

pub fn merge(w: &mut World, ctx: &Ctx, c: CountryId, into: u8, from: u8, weak: Option<(f64, f64)>) -> f64 {
    let set = &rules(ctx.data).parties;
    let co = w.country(c);
    let p = &co.politics;
    let (a, b) = (&p.parties[into as usize], &p.parties[from as usize]);
    let keep = (set.merge_keep[0] - set.merge_keep[1] * view_distance(&a.views, &b.views) + set.merge_keep[2] * bond(w, ctx.data, a.leader, b.leader)).clamp(set.merge_keep[3], set.merge_keep[4]);
    let (sa, sb) = (support::national(co, into as usize), support::national(co, from as usize));
    let n = b.seats;
    let (pa, pb) = (a.polls.max(1e-4), b.polls.max(0.0));
    let views: Views = std::array::from_fn(|k| (a.views[k] * pa + b.views[k] * pb) / (pa + pb));
    let old = b.leader;
    let (vote, funds, local, issues, chest) = (b.vote, b.funds, b.local.clone(), b.issues.clone(), b.chest.clone());
    let k = government::weight(co);
    let (me, gone) = (E::Party(c, into), E::Party(c, from));
    let cause = match weak {
        Some((polls, hurdle)) => w.cause(None, "cause.party_merged_weak", args! {"party" => me, "old" => gone, "polls" => percent(polls), "hurdle" => percent(hurdle)}, false),
        None => w.cause(None, "cause.party_merged", args! {"party" => me, "old" => gone}, false),
    };
    let co = w.country_mut(c);
    let q = &mut co.politics.parties[into as usize];
    q.seats += n;
    q.vote += vote;
    q.funds += funds * set.merge_funds;
    q.chest.extend(chest);
    q.views = views;
    q.buzz = (q.buzz + set.merge_after[0]).min(set.buzz_most);
    q.strain += set.merge_after[1];
    q.origin.from.push(from);
    q.cohesion = (q.cohesion - set.merge_after[2] * view_distance(&views, &q.core) - set.merge_after[3]).max(set.merge_after[4]);
    for (r, x) in local { match q.local.iter_mut().find(|z| z.0 == r) { Some(z) => z.1 = z.1.max(x), None => q.local.push((r, x)) } }
    for (k, x) in issues { let z = q.issues.entry(k).or_insert(set.merge_issue[0]); *z = z.max(x * set.merge_issue[1]); }
    for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { let x = g.party_support.get(from as usize).copied().unwrap_or(0.0) * keep; if let Some(y) = g.party_support.get_mut(into as usize) { *y += x; } }
    retire(w, ctx.data, c, from, Some(into));
    enter(w, ctx, c, into as usize, sa + keep * sb);
    support::polls(w.country_mut(c));
    crate::ballot::moved(w.country_mut(c), cause);
    if let Some(x) = government::valid(w, c, old) { let m = Memory { cause: Some(cause), args: args! {"party" => me, "old" => gone}, ..Memory::new(w.date, me, set.merge_memory, "memory.party_merged") }; w.person_mut(x).memories.push(m); }
    w.emit(Event::new("politics.party_merged", (set.loud_merged[0] + set.loud_merged[1] * (pa.min(pb))).min(set.loud_merged[2]) * k).country(c).entity(me).cause(cause).args(args! {"country" => E::Country(c), "party" => me, "old" => gone}));
    keep
}

pub struct Faction { pub head: PersonId, pub score: f64, pub band: Vec<PersonId>, pub share: f64 }
pub fn faction(w: &World, data: &GameData, c: CountryId, i: u8, crowd: &[PersonId], pick: Option<PersonId>) -> Option<Faction> {
    let set = &rules(data).splits;
    let p = &w.country(c).politics;
    let q = &p.parties[i as usize];
    let ours: Vec<PersonId> = crowd.iter().copied().filter(|x| w.person(*x).party == Some(i) && political(w.person(*x)) && Some(*x) != q.leader && *x != p.government.leader && p.presidency.as_ref().is_none_or(|z| z.person != Some(*x))).collect();
    let rate = |id: PersonId| { let x = w.person(id); let t = &x.traits; set.rate[0] * t.ambition + set.rate[1] * x.influence + set.rate[2] * t.courage - set.rate[3] * t.loyalty + set.rate[4] * view_distance(&x.views, &q.views) - set.rate[5] * bond(w, data, Some(id), q.leader) - if x.office.is_some() { set.rate[6] } else { 0.0 } };
    let head = pick.filter(|x| ours.contains(x)).or_else(|| ours.iter().copied().max_by(|a, b| rate(*a).total_cmp(&rate(*b)).then(b.cmp(a))))?;
    let v = w.person(head).views;
    let band: Vec<PersonId> = ours.iter().copied().filter(|x| *x != head).filter(|id| { let x = w.person(*id); view_distance(&x.views, &q.views) - view_distance(&x.views, &v) + set.band[0] * bond(w, data, Some(*id), Some(head)) + set.band[1] * q.taint - set.band[2] * x.traits.loyalty + set.band[3] > 0.0 }).collect();
    let weight = |x: &PersonId| set.weight[0] + w.person(*x).influence;
    let all: f64 = ours.iter().map(weight).sum::<f64>() + q.leader.filter(|x| x.i() < w.people.len()).map_or(set.weight[1], |x| weight(&x) * set.weight[2]);
    let share = ((weight(&head) + band.iter().map(weight).sum::<f64>()) / all.max(1e-9) * set.share[0]).clamp(set.share[1], set.share[2]);
    Some(Faction { head, score: rate(head), band, share })
}
fn slump(q: &Party, data: &GameData) -> f64 { if q.vote < rules(data).parties.slump_from { 0.0 } else { ((q.vote - q.polls) / q.vote).clamp(0.0, 1.0) } }

pub fn split(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, f: &Faction, front: Option<OpId>) -> Option<u8> {
    let set = &rules(ctx.data).splits;
    let p = &w.country(c).politics;
    if !room(p, ctx.data) { return None; }
    let q = &p.parties[i as usize];
    let governed = p.governing(i);
    let had = p.coalition_seats() >= government::majority(p);
    let seats = ((q.seats as f64 * f.share).round() as u32).max(u32::from(q.seats > 1)).min(q.seats.saturating_sub(1));
    let (vote, funds, nation) = (q.vote, q.funds, support::national(w.country(c), i as usize));
    let head = w.person(f.head);
    let views: Views = std::array::from_fn(|a| (set.views[0] * head.views[a] + set.views[1] * q.views[a]).clamp(-set.views[2], set.views[2]));
    let k = government::weight(w.country(c));
    let old = E::Party(c, i);
    let why = if q.taint > set.why[0] { "scandal" } else if slump(q, ctx.data) > set.why[1] { "defeat" } else if view_distance(&head.views, &q.views) > set.why[2] { "views" } else { "ambition" };
    let cause = w.cause(None, "cause.party_split", args! {"party" => old, "who" => E::Person(f.head)}, false);
    let j = create(w, ctx, c, &Seed { kind: "split".into(), views, founder: Some(f.head), from: vec![i], front, cause: Some(cause), buzz: set.buzz, money: funds * f.share * set.funds, ..Default::default() });
    let me = E::Party(c, j);
    rehome(w, ctx.data, c, &f.band, Some(j));
    let taken = set.voters * f.share * nation;
    let co = w.country_mut(c);
    let n = co.politics.seats_total;
    {
        let q = &mut co.politics.parties[i as usize];
        q.seats -= seats;
        q.vote = vote * (1.0 - f.share);
        q.funds -= funds * f.share * set.funds;
        q.rift = 0.0;
        q.strain *= set.left[0];
        q.cohesion = (q.cohesion + set.left[1]).min(set.left[2]);
        q.organisation *= 1.0 - set.left[3] * f.share;
    }
    let q = &mut co.politics.parties[j as usize];
    q.seats = seats;
    q.vote = vote * f.share;
    q.organisation = set.organisation;
    q.relation = if governed { set.relation[0] } else { set.relation[1] };
    let part = set.voters * f.share;
    for g in co.regions.iter_mut().flat_map(|r| &mut r.groups) { let x = g.party_support[i as usize] * part; g.party_support[i as usize] -= x; g.party_support[j as usize] += x; }
    enter(w, ctx, c, j as usize, taken);
    let co = w.country_mut(c);
    support::fit(co, &[(i as usize, (nation - taken).max(rules(ctx.data).parties.share[0])), (j as usize, taken.max(rules(ctx.data).parties.share[0]))]);
    support::polls(co);
    crate::ballot::moved(co, cause);
    let lost = governed && had && co.politics.coalition_seats() < government::majority(&co.politics);
    let date = w.date;
    let crowd: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.active() && x.party == Some(i)).map(|x| x.id).collect();
    for x in crowd { let m = Memory { cause: Some(cause), args: args! {"party" => old, "who" => E::Person(f.head)}, ..Memory::new(date, E::Person(f.head), set.memory, "memory.party_split") }; w.person_mut(x).memories.push(m); }
    let office: Vec<PersonId> = f.band.iter().copied().chain([f.head]).filter(|x| w.person(*x).office.is_some()).collect();
    if governed && !office.is_empty() { for x in &office { w.person_mut(*x).office = None; } w.country_mut(c).politics.offices.retain(|o| !office.contains(&o.1)); government::staff(w, c); }
    let key = if lost { "politics.party_split_majority" } else { "politics.party_split" };
    w.emit(Event::new(key, if lost { set.loud[0] } else { (set.loud[1] + set.loud[2] * taken + set.loud[3] * seats as f64 / n.max(1) as f64).min(set.loud[4]) } * k).country(c).entity(me).entity(old).entity(E::Person(f.head)).cause(cause).args(args! {"country" => E::Country(c), "party" => old, "new" => me, "who" => E::Person(f.head), "seats" => seats, "reason" => format!("#why.split.{why}")}));
    Some(j)
}
fn factions(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId]) {
    let set = &rules(ctx.data).splits;
    let date = w.date;
    let free = w.country(c).politics.regime.democratic();
    for i in 0..w.country(c).politics.parties.len() {
        let co = w.country_mut(c);
        let governs = co.politics.governing(i as u8);
        let q = &mut co.politics.parties[i];
        if !q.live() { continue; }
        let s = slump(q, ctx.data);
        q.strain = (q.strain + set.strain[0] * (s - set.strain[1]).max(0.0) + set.strain[2] * q.taint).min(rules(ctx.data).parties.strain_most);
        let rest = set.cohesion[0] + if q.outcast { set.cohesion[1] } else { 0.0 } - set.cohesion[2] * (s - set.cohesion[3]).max(0.0) - set.cohesion[4] * q.taint - set.cohesion[5] * q.strain.min(1.0) - set.cohesion[6] * (view_distance(&q.views, &q.core) - set.cohesion[7]).max(0.0);
        q.cohesion += (rest.clamp(set.cohesion_bounds[0], set.cohesion_bounds[1]) - q.cohesion) * set.cohesion_bounds[2];
        if !free || q.seats < set.small.0 && q.polls < set.small.1 { q.rift = (q.rift - set.small.2).max(0.0); continue; }
        let q = &co.politics.parties[i];
        let young = q.founded.is_some_and(|f| date.months_since(f) < set.young);
        let glue = set.glue[0] + if governs { set.glue[1] } else { 0.0 } + if young { set.glue[2] } else { 0.0 };
        let heat = set.heat[0] * (set.heat[1] - q.cohesion).max(0.0) + set.heat[2] * s + set.heat[3] * q.taint + set.heat[4] * q.strain;
        let Some(f) = faction(w, ctx.data, c, i as u8, crowd, None) else { continue };
        let step = ((heat + set.step[0] * f.score - glue) * set.step[1]).clamp(set.step[2], set.step[3]);
        let q = &mut w.country_mut(c).politics.parties[i];
        q.rift = (q.rift + step).max(0.0);
        if q.rift < 1.0 { continue; }
        if split(w, ctx, c, i as u8, &f, None).is_none() { w.country_mut(c).politics.parties[i].rift = set.rift_left; }
        return;
    }
}

fn prospects(q: &Party, data: &GameData, need: f64) -> f64 { let k = &rules(data).parties.prospects; (q.polls / need.max(0.01) - k[0]).clamp(-k[0], k[1]) * k[2] - k[3] * slump(q, data) - k[4] * q.taint }
pub fn temptation(w: &World, data: &GameData, c: CountryId, x: PersonId, to: u8) -> f64 {
    let set = &rules(data).crossing;
    let co = w.country(c);
    let p = &co.politics;
    let a = w.person(x);
    let need = appeal::hurdle(co);
    let new = &p.parties[to as usize];
    let (d0, hope, tie) = a.party.and_then(|i| p.parties.get(i as usize)).map_or((set.nobody[0], set.nobody[1], 0.0), |q| (view_distance(&q.views, &a.views), prospects(q, data, need), set.held[0] * bond(w, data, Some(x), q.leader) + set.held[1] * q.strain.min(1.0) * -1.0));
    let power = if p.governing(to) { set.power } else { 0.0 } - a.party.filter(|i| p.governing(*i)).map_or(0.0, |_| set.power);
    set.weight[0] * (d0 - view_distance(&new.views, &a.views)) + a.traits.ambition * (prospects(new, data, need) - hope + power) + set.weight[1] * bond(w, data, Some(x), new.leader) - tie - set.weight[2] * a.traits.loyalty - set.weight[3] * a.traits.integrity - set.weight[4] - if new.outcast { set.weight[5] } else { 0.0 }
}
pub fn cross(w: &mut World, data: &GameData, c: CountryId, x: PersonId, to: u8, bought: bool) {
    let set = &rules(data).crossing;
    let date = w.date;
    let old = w.person(x).party;
    let mp = w.person(x).roles.contains(&Role::Mp);
    let infl = w.person(x).influence;
    let p = &mut w.country_mut(c).politics;
    if let (true, Some(o)) = (mp, old) { let z = &mut p.parties[o as usize]; if z.seats > 0 { z.seats -= 1; p.parties[to as usize].seats += 1; } }
    p.anchors.insert("switched".into(), date.0 as f64);
    if let Some(o) = old { let z = &mut p.parties[o as usize]; z.strain += set.strain[0] + set.strain[1] * infl; }
    rehome(w, data, c, &[x], Some(to));
    let new = E::Party(c, to);
    let k = government::weight(w.country(c));
    let cause = w.cause(bought.then_some(c), "cause.party_switch", args! {"who" => E::Person(x), "party" => new}, false);
    if let Some(l) = old.and_then(|o| government::valid(w, c, w.country(c).politics.parties[o as usize].leader)) { let m = Memory { cause: Some(cause), args: args! {"who" => E::Person(x)}, ..Memory::new(date, E::Person(x), set.memory, "memory.party_betrayed") }; w.person_mut(l).memories.push(m); }
    w.emit(Event::new("politics.party_switch", (set.loud[0] + set.loud[1] * infl) * k).country(c).entity(E::Person(x)).entity(new).cause(cause).args(args! {"country" => E::Country(c), "who" => E::Person(x), "party" => new, "old" => old.map_or(json!("#why.no_party"), |o| json!(E::Party(c, o)))}));
}
fn switching(w: &mut World, data: &GameData, c: CountryId, crowd: &[PersonId]) {
    let set = &rules(data).crossing;
    let date = w.date;
    let total = w.country(c).politics.seats_total;
    let mps: Vec<PersonId> = crowd.iter().copied().filter(|x| w.person(*x).roles.contains(&Role::Mp)).collect();
    for x in &mps {
        let now = w.person(*x).party;
        let p = &mut w.country_mut(c).politics;
        let was = p.roster.get(x).copied();
        if was == now { continue; }
        let seated: u32 = p.parties.iter().map(|q| q.seats).sum();
        if let Some(q) = was.and_then(|o| p.parties.get_mut(o as usize)) { q.seats = q.seats.saturating_sub(1); }
        if let Some(q) = now.and_then(|n| p.parties.get_mut(n as usize)).filter(|q| q.live()) { if was.is_some() || seated < total { q.seats += u32::from(was.is_some()); } }
        match now { Some(n) => { p.roster.insert(*x, n); } None => { p.roster.remove(x); } }
    }
    let p = &w.country(c).politics;
    if !p.regime.democratic() || p.anchors.get("switched").is_some_and(|d| date.0 as f64 - d < set.pause as f64) { return; }
    let live: Vec<u8> = (0..p.parties.len()).filter(|i| p.parties[*i].live() && (p.parties[*i].seats > 0 || p.parties[*i].polls > set.polls_least)).map(|i| i as u8).collect();
    let best = mps.iter().filter(|x| !chief(p, **x) && w.person(**x).office.is_none()).flat_map(|x| live.iter().map(move |i| (*x, *i))).filter(|(x, i)| w.person(*x).party != Some(*i)).map(|(x, i)| (temptation(w, data, c, x, i), x, i)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)));
    if let Some((s, x, i)) = best { if s > set.will { cross(w, data, c, x, i, false); } }
}

pub fn homeland(q: &Party) -> Option<RegionId> { if q.strongholds.iter().any(|s| s.1 < -1.0) { q.strongholds.iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|s| s.0) } else { None } }
pub fn affinity(w: &World, data: &GameData, c: CountryId, a: u8, b: u8, form: &str) -> f64 {
    let set = &rules(data).alliance;
    let co = w.country(c);
    let p = &co.politics;
    let (x, y) = (&p.parties[a as usize], &p.parties[b as usize]);
    let small = if x.polls <= y.polls { x } else { y };
    let need = appeal::hurdle(co);
    let (h, i) = (homeland(x), homeland(y));
    let local = if h == i { 0.0 } else if form == "list" { set.local[0] } else { set.local[1] };
    let safe = if homeland(small).is_some() { 0.0 } else { 1.0 };
    let plight = safe * (1.0 - small.polls / need.max(0.01)).clamp(0.0, 1.0);
    let near = p.next_election.map_or(0.0, |n| (1.0 - n.months_since(w.date) as f64 / set.soon as f64).clamp(0.0, 1.0));
    let camp = if p.governing(a) == p.governing(b) { set.camp[0] } else { set.camp[1] };
    let pride = set.pride[0] * (small.polls * set.pride[1]).min(1.0) + set.pride[2] * government::valid(w, c, small.leader).map_or(set.pride[3], |z| w.person(z).traits.ambition);
    let base = -local + set.base[0] * plight + set.base[1] * bond(w, data, x.leader, y.leader) + camp - if x.outcast != y.outcast { set.base[2] } else { 0.0 } - pride;
    if form == "list" { base + set.list[0] + set.list[1] * near - set.list[2] * view_distance(&x.views, &y.views) } else { base + set.merger[0] + set.merger[1] * small.fading as f64 + set.merger[2] * small.strain.min(1.0) - set.merger[3] * view_distance(&x.views, &y.views) }
}
pub fn join_list(w: &mut World, data: &GameData, c: CountryId, a: u8, b: u8) {
    let p = &mut w.country_mut(c).politics;
    let head = p.parties[a as usize].list.or(p.parties[b as usize].list).unwrap_or(a);
    p.parties[a as usize].list = Some(head);
    p.parties[b as usize].list = Some(head);
    let k = government::weight(w.country(c));
    w.emit(Event::new("politics.party_list", rules(data).alliance.loud_list * k).country(c).entity(E::Party(c, a)).entity(E::Party(c, b)).args(args! {"country" => E::Country(c), "party" => E::Party(c, a), "other" => E::Party(c, b)}));
}
fn percent(x: f64) -> f64 { (x * 1000.0).round() / 10.0 }
fn alliances(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).alliance;
    let co = w.country(c);
    let p = &co.politics;
    if !p.regime.democratic() { return; }
    let need = appeal::hurdle(co);
    let soon = p.next_election.is_some_and(|n| (set.list_months[0]..=set.list_months[1]).contains(&n.months_since(w.date)));
    let live: Vec<u8> = (0..p.parties.len()).filter(|i| p.parties[*i].live()).map(|i| i as u8).collect();
    let mut best: Option<(f64, u8, u8, &str)> = None;
    for a in live.iter().copied().filter(|a| p.parties[*a as usize].polls < need * set.in_need.0 || p.parties[*a as usize].fading > set.in_need.1) {
        for b in live.iter().copied().filter(|b| *b != a) {
            let (x, y) = (&p.parties[a as usize], &p.parties[b as usize]);
            let mut consider = |form: &'static str, s: f64| if s > 0.0 && best.is_none_or(|z| s > z.0) { best = Some((s, a, b, form)); };
            if x.founded.is_none_or(|f| w.date.months_since(f) > set.old_from) && x.polls < y.polls && live.len() > set.live_least { consider("merger", affinity(w, ctx.data, c, a, b, "merger") - set.threshold[0]); }
            if soon && x.list.is_none() && x.polls > set.threshold[2] { consider("list", affinity(w, ctx.data, c, a, b, "list") - set.threshold[1]); }
        }
    }
    let union = best.filter(|x| x.3 == "merger").map(|x| (x.1, x.2));
    let key = union.map(|(a, b)| format!("union/{a}/{b}"));
    let now = w.date;
    w.country_mut(c).politics.anchors.retain(|k, _| !k.starts_with("union/") || Some(k) == key.as_ref());
    match best { Some((_, a, b, "merger")) => {
        let polls = w.country(c).politics.parties[a as usize].polls;
        let since = w.country(c).politics.anchors.get(key.as_deref().unwrap_or_default()).copied();
        match since {
            None => {
                w.country_mut(c).politics.anchors.insert(key.unwrap_or_default(), now.0 as f64);
                let k = government::weight(w.country(c));
                w.emit(Event::new("politics.merger_talks", set.loud_talks * k).country(c).entity(E::Party(c, a)).entity(E::Party(c, b)).args(args! {"country" => E::Country(c), "party" => E::Party(c, b), "old" => E::Party(c, a), "polls" => percent(polls), "hurdle" => percent(need)}));
            }
            Some(d) if now.0 as f64 - d >= crate::tenure::book(ctx.data).w.union as f64 => { w.country_mut(c).politics.anchors.remove(key.as_deref().unwrap_or_default()); merge(w, ctx, c, b, a, Some((polls, need))); }
            Some(_) => {}
        }
    } Some((_, a, b, _)) => { let (a, b) = if w.country(c).politics.parties[a as usize].polls > w.country(c).politics.parties[b as usize].polls { (a, b) } else { (b, a) }; join_list(w, ctx.data, c, a, b); } None => {} }
}

pub fn crown(w: &mut World, data: &GameData, c: CountryId, i: u8, who: PersonId, reason: &str) {
    let set = &rules(data).parties;
    let date = w.date;
    let (name, female) = (w.person(who).name(), w.person(who).female);
    let me = E::Party(c, i);
    let q = &mut w.country_mut(c).politics.parties[i as usize];
    let old = q.leader.replace(who);
    q.leader_name = name;
    q.leader_female = female;
    q.strain *= set.crown[0];
    q.rift = (q.rift - set.crown[1]).max(0.0);
    q.buzz = (q.buzz + set.crown[2]).min(set.buzz_most);
    let k = government::weight(w.country(c)) * (set.crown_size[0] + w.country(c).politics.parties[i as usize].polls * set.crown_size[1]).min(1.0);
    let cause = w.cause(None, "cause.party_leader", args! {"party" => me, "who" => E::Person(who)}, false);
    if let Some(o) = old.filter(|o| o.i() < w.people.len() && *o != who) {
        let m = Memory { cause: Some(cause), args: args! {"party" => me, "who" => E::Person(who)}, ..Memory::new(date, E::Person(who), set.crown_memory, "memory.party_ousted") };
        w.person_mut(o).memories.push(m);
        w.ties.add(Tie { from: E::Person(o), to: E::Person(who), kind: TieKind::Rival, strength: set.crown_rival, since: date, hidden: false, known_to: vec![] });
    }
    w.emit(Event::new("politics.party_leader", set.loud_crown * k).country(c).entity(me).entity(E::Person(who)).cause(cause).args(args! {"country" => E::Country(c), "party" => me, "who" => E::Person(who), "reason" => format!("#why.party_leader.{reason}")}));
}
fn renewal(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId]) {
    let set = &rules(ctx.data).parties;
    let date = w.date;
    let free = w.country(c).politics.regime.democratic();
    for i in 0..w.country(c).politics.parties.len() {
        let p = &w.country(c).politics;
        let q = &p.parties[i];
        if !q.live() { continue; }
        if free && q.strain > set.renewal_strain[0] && government::lead(p) != Some(i as u8) {
            let next = crowd.iter().copied().filter(|x| { let z = w.person(*x); z.party == Some(i as u8) && Some(*x) != q.leader && political(z) }).max_by(|a, b| { let f = |x: &PersonId| { let z = w.person(*x); z.influence + set.renewal_weight[0] * z.traits.ambition + set.renewal_weight[1] * z.skill(Skill::Organisation) - view_distance(&z.views, &q.views) }; f(a).total_cmp(&f(b)).then(b.cmp(a)) });
            let why = if q.taint > set.scandal_from { "scandal" } else { "defeat" };
            if let Some(n) = next { crown(w, ctx.data, c, i as u8, n, why); } else { w.country_mut(c).politics.parties[i].strain = set.renewal_strain[1]; }
        }
        let p = &w.country(c).politics;
        let q = &p.parties[i];
        let last = q.former.last().map(|f| f.0).or(q.founded);
        if free && (q.taint > set.rename_from[0] || slump(q, ctx.data) > set.rename_from[1] && q.vote > set.rename_from[2]) && last.is_none_or(|d| date.months_since(d) > set.rename_pause) { rename(w, ctx, c, i as u8, None); }
        let p = &mut w.country_mut(c).politics;
        let alive = p.parties.iter().filter(|q| q.live()).count();
        let governs = p.governing(i as u8);
        let q = &mut p.parties[i];
        if q.polls < set.fade.0 && q.seats == 0 && !governs { q.fading += 1; } else { q.fading = (q.fading - set.fade_back).max(0); }
        if q.fading < if q.founded.is_some() { set.fade.1 } else { set.fade.2 } || alive <= set.fade_left { continue; }
        let k = government::weight(w.country(c));
        let me = E::Party(c, i as u8);
        w.emit(Event::new("politics.party_dissolved", set.loud_dissolved * k).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me}));
        retire(w, ctx.data, c, i as u8, None);
    }
}
pub fn rename(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, name: Option<String>) {
    let set = &rules(ctx.data).parties;
    let date = w.date;
    let co = w.country(c);
    let q = &co.politics.parties[i as usize];
    let old = w.name(ctx.data, E::Party(c, i), "pl");
    let old_en = w.name(ctx.data, E::Party(c, i), "en");
    let b = brand::create(ctx.data, co, brand::wing(&q.views, &co.politics.center), None, None, brand::wing(&q.views, &co.politics.center), &mut ctx.rng("politics.rebrand", (c.0 as u64) << 16 | i as u64));
    let color = q.color.clone();
    let (pl, en) = name.filter(|n| !n.trim().is_empty()).map_or((b.pl, b.en), |n| (n.clone(), n));
    let short = brand::short(&co.politics, &pl);
    let k = government::weight(co);
    let shown = if w.settings.lang == "pl" { old.clone() } else { old_en.clone() };
    let q = &mut w.country_mut(c).politics.parties[i as usize];
    q.former.push((date, old, old_en));
    (q.name_pl, q.name_en, q.short, q.color) = (pl, en, short, color);
    q.taint *= set.renamed[0];
    q.strain *= set.renamed[1];
    q.buzz = (q.buzz + set.renamed[2]).min(set.buzz_most);
    let me = E::Party(c, i);
    w.emit(Event::new("politics.party_renamed", set.loud_renamed * k).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "old" => shown}));
}

fn fronts(w: &mut World, data: &GameData, c: CountryId) {
    let set = &rules(data).parties;
    for i in 0..w.country(c).politics.parties.len() {
        let Some(o) = w.country(c).politics.parties[i].origin.front else { continue };
        if w.ops.get(o.i()).is_none_or(|x| x.published.is_none()) { continue; }
        let (cause, actor) = { let x = &w.ops[o.i()]; (x.cause, x.actor) };
        let k = government::weight(w.country(c));
        let me = E::Party(c, i as u8);
        let co = w.country_mut(c);
        let l = government::lead(&co.politics);
        co.politics.parties[i].origin.front = None;
        co.politics.parties[i].taint += set.front[0];
        if actor == c {
            if let Some(l) = l { co.politics.parties[l as usize].taint += set.front[1]; }
            co.politics.legitimacy = (co.politics.legitimacy - set.front[2]).max(0.0);
            co.explain.add("legitimacy", "why.legitimacy.front", -set.front[2], Some(cause));
        }
        w.emit(Event::new("politics.front_exposed", set.loud_front * k).country(c).entity(me).cause(cause).args(args! {"country" => E::Country(actor), "party" => me}));
    }
}
fn stains(w: &mut World) {
    let hits: Vec<(CountryId, u8, f64)> = w.impacts.iter().filter(|x| x.magnitude < 0.0 && x.money == 0.0).filter_map(|x| match x.target { E::Party(c, i) if w.causes.get(x.cause.i()).is_some_and(|z| z.key == "cause.people.scandal") => Some((c, i, -x.magnitude)), _ => None }).collect();
    for (c, i, m) in hits { if let Some(q) = w.country_mut(c).politics.parties.get_mut(i as usize) { q.taint = (q.taint + m).min(1.0); } }
}

pub fn sync(w: &mut World, ctx: &Ctx) {
    let t = ctx.data.policy("election_threshold");
    let s = ctx.data.policy("district_seats");
    for c in &mut w.countries {
        if let Some(x) = c.policies.get(t.i()) { c.politics.chamber.threshold = *x; }
        let ch = &mut c.politics.chamber;
        if ch.districts.is_none() { c.policies[s.i()] = ch.district_part(); }
        ch.districts = Some(c.policies[s.i()]);
        ch.door = doors(ctx.data).of(&c.iso3);
        ch.voting = match c.policies[s.i()] { x if x <= 0.0 => Voting::Proportional, x if x >= 1.0 => Voting::Majoritarian, _ => Voting::Mixed };
    }
}
pub fn start(w: &mut World, ctx: &Ctx) { sync(w, ctx); stains(w); appeal::refresh(w, ctx); }
pub fn month(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId]) {
    if w.country(c).politics.parties.is_empty() { return; }
    let u = appeal::unmet(w, ctx, c);
    appeal::live(w, ctx, c, &u);
    fronts(w, ctx.data, c);
    registration(w, ctx, c);
    switching(w, ctx.data, c, crowd);
    factions(w, ctx, c, crowd);
    alliances(w, ctx, c);
    renewal(w, ctx, c, crowd);
    pressure(w, ctx, c, &u, crowd);
}

pub fn lists(p: &Politics) -> Vec<Option<u8>> { p.parties.iter().map(|q| q.list).collect() }
pub fn pooled(p: &Politics, data: &GameData, regions: &[Vec<f64>]) -> Vec<Vec<f64>> { pooled_by(&lists(p), rules(data).parties.pooled, regions) }
pub fn pooled_by(lists: &[Option<u8>], kept: f64, regions: &[Vec<f64>]) -> Vec<Vec<f64>> {
    regions.iter().map(|r| {
        let mut v = r.clone();
        for i in 0..lists.len().min(v.len()) { if let Some(h) = lists[i].filter(|h| *h as usize != i && lists[*h as usize] == Some(*h)) { v[h as usize] += v[i] * kept; v[i] = 0.0; } }
        v
    }).collect()
}
pub fn share_out(p: &Politics, votes: &[f64], seats: &mut [u32]) { share_out_by(&lists(p), votes, seats); }
pub fn share_out_by(lists: &[Option<u8>], votes: &[f64], seats: &mut [u32]) {
    for h in 0..lists.len() {
        if lists[h] != Some(h as u8) { continue; }
        let crew: Vec<usize> = (0..lists.len()).filter(|i| lists[*i] == Some(h as u8)).collect();
        let own: Vec<f64> = crew.iter().map(|i| votes[*i]).collect();
        let part = elections::dhondt(&own, seats[h]);
        for (i, s) in crew.into_iter().zip(part) { seats[i] = s; }
    }
}
pub fn counted(w: &mut World, data: &GameData, c: CountryId, before: &[(f64, bool)]) {
    let set = &rules(data).parties;
    let p = &mut w.country_mut(c).politics;
    for (q, (old, governed)) in p.parties.iter_mut().zip(before) {
        if !q.live() { continue; }
        if *old > set.counted[0] { let fall = ((old - q.vote) / old).clamp(-0.5, 1.0); q.strain = (q.strain + if fall > 0.0 { set.counted[1] * fall } else { set.counted[2] * fall } + if *governed && fall > set.counted[3] { set.counted[4] } else { 0.0 }).clamp(0.0, set.strain_most); }
        else if q.vote > set.entered[0] { q.buzz = (q.buzz + set.entered[1]).min(set.buzz_most); }
        q.list = None;
    }
    p.roster.clear();
}
pub fn revive(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).parties;
    for i in 0..w.country(c).politics.parties.len() {
        let q = &w.country(c).politics.parties[i];
        if q.dissolved.is_some() || !q.banned { continue; }
        let share = q.cells.max(set.revived[0]);
        w.country_mut(c).politics.parties[i].buzz += set.revived[1];
        enter(w, ctx, c, i, share);
        let k = government::weight(w.country(c));
        let me = E::Party(c, i as u8);
        w.emit(Event::new("politics.party_legal", set.loud_revived * k).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me}));
    }
}
pub fn ban(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, on: bool) {
    let title = ctx.data.text(&w.settings.lang, if on { "law.title.ban" } else { "law.title.unban" }).replace("{party}", &w.name(ctx.data, E::Party(c, i), &w.settings.lang));
    parliament::enact(w, ctx, c, &title, vec![LawOp::BanParty { party: i, on }], E::Country(c), vec![], true, 0.0);
}
