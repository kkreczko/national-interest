use crate::rules::Rules;
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

#[derive(Clone, Debug)]
pub struct Gov { pub country: CountryId, pub leader: Option<PersonId>, pub views: Views, pub since: Date,
    pub fresh: bool }

pub fn gov(w: &World, c: CountryId, rs: &'static Rules) -> Gov {
    let rule = &rs.attitude;
    let po = &w.country(c).politics;
    let leader = w.people.get(po.government.leader.i()).filter(|x| x.country == c);
    let mut views = [0.0; 4];
    let mut sum = 0.0;
    let mut add = |v: &Views, k: f64| { for i in 0..4 { views[i] += v[i] * k; } sum += k; };
    if let Some(l) = leader { add(&l.views, 1.0); }
    let parties = || po.government.coalition.iter().filter_map(|i| po.parties.get(*i as usize));
    let seats: u32 = parties().map(|p| p.seats.max(1)).sum();
    for p in parties() { add(&p.views, rule.seats_weight * p.seats.max(1) as f64 / seats.max(1) as f64); }
    if sum > 0.0 { views.iter_mut().for_each(|x| *x /= sum); }
    let fresh = po.past.last().is_some_and(|g| g.leader != po.government.leader && g.coalition != po.government.coalition);
    Gov { country: c, leader: leader.map(|l| l.id), views, since: po.government.since, fresh }
}

#[derive(Clone, Copy, Debug)]
pub enum Src<'a> { Views, Coalition, Opposition, Banned, Head, Office, Duty, Conditions, Fear, War, Outlook, Tie(&'a Tie), Memory(&'a Memory) }
impl Src<'_> {
    pub fn compliance(&self, own: CountryId) -> bool {
        match self { Src::Fear => true, Src::Tie(t) => t.to == E::Country(own) && matches!(t.kind, TieKind::Leverage | TieKind::Funds), _ => false }
    }
}

pub fn strength(m: &Memory, now: Date, rs: &'static Rules) -> f64 {
    let rule = &rs.attitude;
    let a = m.weight.abs();
    if a >= rule.lasting { return m.weight; }
    m.weight * 0.5f64.powf(now.months_since(m.date).max(0) as f64 / (rule.half_life[0] + rule.half_life[1] * a))
}

pub fn at_war(w: &World, a: CountryId, b: CountryId) -> bool {
    w.wars.iter().any(|x| x.until.is_none() && ((x.attackers.contains(&a) && x.defenders.contains(&b)) || (x.attackers.contains(&b) && x.defenders.contains(&a))))
}

pub fn terms<'a>(w: &'a World, p: &'a Person, about: E, g: &Gov, mut f: impl FnMut(Src<'a>, f64), rs: &'static Rules) {
    let rule = &rs.attitude;
    let own = E::Country(p.country);
    let mut put = |s: Src<'a>, v: f64| if v.abs() > rule.least { f(s, v) };
    if about == own {
        let co = w.country(p.country);
        if g.leader == Some(p.id) { put(Src::Head, rule.own_head); }
        put(Src::Views, ((rule.views_same - view_distance(&p.views, &g.views)) * rule.views_scale).clamp(rule.views_range[0], rule.views_range[1]));
        if let Some((i, party)) = p.party.and_then(|i| co.politics.parties.get(i as usize).map(|x| (i, x))) {
            if party.banned { put(Src::Banned, rule.banned); }
            else if co.politics.governing(i) { put(Src::Coalition, rule.coalition); }
            else { put(Src::Opposition, rule.opposition[0] + rule.opposition[1] * party.relation.clamp(-1.0, 1.0)); }
        }
        if p.office.is_some_and(|o| !matches!(o, Office::OppositionLeader | Office::Speaker)) { put(Src::Office, rule.office); }
        if p.roles.iter().any(|r| matches!(r, Role::Officer | Role::Spy | Role::Diplomat)) { put(Src::Duty, (p.traits.loyalty - rule.duty[0]) * rule.duty[1]); }
        put(Src::Conditions, (co.society.mood - rule.conditions[0]) * rule.conditions[1] * (rule.conditions[2] + p.traits.empathy));
        put(Src::Fear, p.fear * rule.fear);
        for t in w.ties.of(E::Person(p.id)) {
            let v = match (t.kind, t.to) {
                (TieKind::Leverage, x) if x == own => rule.held * t.strength,
                (TieKind::Funds, x) if x == own => rule.paid * t.strength,
                (k, E::Person(q)) if Some(q) == g.leader => match k { TieKind::Rival => -rule.leader[0] * t.strength.abs(), TieKind::Friend | TieKind::Family | TieKind::Patron => rule.leader[1] * t.strength, _ => 0.0 },
                (k, E::Person(q)) => {
                    let pull = match k { TieKind::Funds | TieKind::Patron => rule.pull[0], TieKind::WorksFor | TieKind::Owes | TieKind::Leverage => rule.pull[1], TieKind::Family => rule.pull[2], TieKind::Friend => rule.pull[3], _ => 0.0 };
                    let q = &w.people[q.i()];
                    if pull > 0.0 && q.country == p.country && q.active() { pull * t.strength * q.opinion_of(own) } else { 0.0 }
                }
                (TieKind::Agent | TieKind::Leverage, E::Country(_)) => rule.foreign_hand * t.strength,
                _ => 0.0,
            };
            put(Src::Tie(t), v);
        }
    } else {
        match about {
            E::Country(x) => {
                put(Src::Outlook, -rule.outlook_nation * p.views[3]);
                if at_war(w, p.country, x) { put(Src::War, rule.war); }
            }
            E::Person(q) => put(Src::Outlook, (rule.outlook_person[0] - view_distance(&p.views, &w.people[q.i()].views)) * rule.outlook_person[1]),
            _ => {}
        }
        for t in w.ties.of(E::Person(p.id)).filter(|t| t.to == about) {
            let k = match t.kind {
                TieKind::Rival => { put(Src::Tie(t), -rule.tie_rival * t.strength.abs()); continue }
                TieKind::Leverage => if matches!(about, E::Country(_)) { rule.tie_hold[0] } else { rule.tie_hold[1] },
                TieKind::Family => rule.tie[0], TieKind::Friend | TieKind::Sympathy | TieKind::Owns => rule.tie[1], TieKind::Patron | TieKind::Member | TieKind::Agent => rule.tie[2], TieKind::Funds => rule.tie[3], TieKind::WorksFor => rule.tie[4], TieKind::Influences | TieKind::Owes => rule.tie[5],
            };
            put(Src::Tie(t), k * t.strength);
        }
    }
    for m in p.memories.iter().filter(|m| m.about == about) {
        let old = about == own && g.fresh && m.date < g.since;
        put(Src::Memory(m), strength(m, w.date, rs) * if old { rule.old_memory } else { 1.0 });
    }
}

pub fn attitude_with(w: &World, p: &Person, about: E, g: &Gov, rs: &'static Rules) -> f64 {
    let mut s = 0.0;
    terms(w, p, about, g, |_, v| s += v, rs);
    s.clamp(-1.0, 1.0)
}
pub fn attitude(w: &World, p: PersonId, about: E, rs: &'static Rules) -> f64 { let p = w.person(p); attitude_with(w, p, about, &gov(w, p.country, rs), rs) }
pub fn feeling_with(w: &World, p: &Person, g: &Gov, rs: &'static Rules) -> f64 {
    let mut s = 0.0;
    terms(w, p, E::Country(p.country), g, |src, v| if !src.compliance(p.country) { s += v }, rs);
    s.clamp(-1.0, 1.0)
}
pub fn feeling(w: &World, p: PersonId, rs: &'static Rules) -> f64 { let p = w.person(p); feeling_with(w, p, &gov(w, p.country, rs), rs) }

pub fn vote_inclination(w: &World, p: PersonId, party_line: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.attitude;
    let x = w.person(p);
    let own = x.opinion_of(E::Country(x.country));
    (own * (rule.vote_own[0] + rule.vote_own[1] * x.traits.courage) + party_line * (rule.vote_party[0] + rule.vote_party[1] * x.traits.loyalty)).clamp(-1.0, 1.0)
}

fn opinions(w: &World, p: &Person, g: &Gov, rs: &'static Rules) -> BTreeMap<E, f64> {
    let rule = &rs.attitude;
    let me = E::Person(p.id);
    let mut about: Vec<E> = vec![E::Country(p.country)];
    about.extend(g.leader.map(E::Person));
    about.extend(p.memories.iter().map(|m| m.about));
    about.extend(w.ties.of(me).filter(|t| matches!(t.to, E::Person(_) | E::Country(_)) && t.kind != TieKind::Leverage).map(|t| t.to));
    about.sort_unstable();
    about.dedup();
    about.into_iter().filter(|a| *a != me).map(|a| (a, attitude_with(w, p, a, g, rs))).filter(|(a, v)| v.abs() > rule.kept || *a == E::Country(p.country)).collect()
}
pub fn refresh_all(w: &mut World, govs: &[Gov], rs: &'static Rules) {
    let new: Vec<_> = w.people.par_iter().map(|p| matches!(p.status, LifeStatus::Active | LifeStatus::Arrested).then(|| opinions(w, p, &govs[p.country.i()], rs))).collect();
    for (p, o) in w.people.iter_mut().zip(new) { if let Some(o) = o { p.opinion = o; } }
}
pub fn refresh(w: &mut World, id: PersonId, rs: &'static Rules) {
    let g = gov(w, w.person(id).country, rs);
    let o = opinions(w, w.person(id), &g, rs);
    w.person_mut(id).opinion = o;
}

pub fn remember(p: &mut Person, m: Memory, rs: &'static Rules) {
    let rule = &rs.attitude;
    if m.weight.abs() < rule.remembered { return; }
    let same = |o: &&mut Memory| o.about == m.about && o.key == m.key && if m.cause.is_some() { o.cause == m.cause } else { o.cause.is_none() && o.args == m.args };
    if let Some(o) = p.memories.iter_mut().find(same) {
        let (a, b) = (o.weight.abs().min(1.0), m.weight.abs().min(1.0));
        o.weight = if o.weight * m.weight >= 0.0 { (1.0 - (1.0 - a) * (1.0 - b)).min((rule.repeat_most * b).max(a)) * m.weight.signum() } else { o.weight + m.weight };
        o.date = m.date;
        if o.via.is_empty() { o.via = m.via; }
        return;
    }
    p.memories.push(Memory { weight: m.weight.clamp(-1.0, 1.0), ..m });
    if p.memories.len() > rule.memories {
        let now = p.memories.iter().map(|x| x.date).max().unwrap_or_default();
        if let Some(i) = (0..p.memories.len()).min_by(|a, b| strength(&p.memories[*a], now, rs).abs().total_cmp(&strength(&p.memories[*b], now, rs).abs())) { p.memories.remove(i); }
    }
}

pub fn tie_known(t: &Tie, v: Viewer) -> bool { !t.hidden || v.omniscient || v.country.is_some_and(|c| t.known_to.contains(&c)) }
pub fn dossier(w: &World, v: Viewer, p: PersonId) -> f64 {
    if v.omniscient { return 1.0; }
    v.country.map_or(0.0, |c| w.country(c).services.dossiers.get(&p).copied().unwrap_or(0.0) as f64)
}
pub fn cause_known(w: &World, v: Viewer, c: CauseId) -> bool { w.causes.get(c.i()).is_some_and(|x| !x.secret || v.omniscient || (x.actor.is_some() && x.actor == v.country)) }
fn link_known(w: &World, v: Viewer, a: E, b: E) -> bool {
    if v.omniscient || matches!((a, b), (E::Firm(_), E::Industry(..)) | (E::Industry(..), E::Firm(_))) { return true; }
    w.ties.of(a).filter(|t| t.to == b).chain(w.ties.of(b).filter(|t| t.to == a)).any(|t| tie_known(t, v))
}
pub fn memory_known(w: &World, v: Viewer, p: PersonId, m: &Memory, rs: &'static Rules) -> bool {
    let rule = &rs.attitude;
    if v.omniscient { return true; }
    if !m.cause.is_none_or(|c| cause_known(w, v, c)) { return false; }
    if m.cause.is_none() && dossier(w, v, p) < rule.private_known && v.country.map(E::Country) != Some(m.about) { return false; }
    let mut at = E::Person(p);
    m.via.iter().rev().all(|x| { let ok = link_known(w, v, at, *x); at = *x; ok })
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Reason { pub key: String, pub args: Args, pub value: f64, pub known: bool, pub date: Option<Date>, pub cause: Option<CauseId> }

pub fn reasons(w: &World, viewer: Viewer, person: PersonId, rs: &'static Rules) -> Vec<Reason> { reasons_about(w, viewer, person, E::Country(w.person(person).country), rs) }
pub fn reasons_about(w: &World, v: Viewer, person: PersonId, about: E, rs: &'static Rules) -> Vec<Reason> {
    let rule = &rs.attitude;
    let p = w.person(person);
    let g = gov(w, p.country, rs);
    let mut out: Vec<Reason> = vec![];
    let (mut hidden, mut any_hidden) = (0.0, false);
    let file = dossier(w, v, person);
    terms(w, p, about, &g, |s, value| {
        let sign = if value >= 0.0 { "good" } else { "bad" };
        let plain = |k: String, known: bool| (k, args! {}, known, None, None);
        let (key, args, known, date, cause) = match s {
            Src::Views => plain(format!("reason.views_{sign}"), p.influence > rule.views_known[0] || file > rule.views_known[1]),
            Src::Coalition => plain("reason.coalition".into(), true),
            Src::Opposition => plain(format!("reason.opposition_{sign}"), true),
            Src::Banned => plain("reason.banned".into(), true),
            Src::Head => plain("reason.head".into(), true),
            Src::Office => plain("reason.office".into(), true),
            Src::Duty => plain(format!("reason.duty_{sign}"), file > rule.duty_known),
            Src::Conditions => plain(format!("reason.conditions_{sign}"), true),
            Src::Fear => plain("reason.fear".into(), file > rule.fear_known || v.sees(p.country)),
            Src::War => plain("reason.war".into(), true),
            Src::Outlook => plain(format!("reason.outlook_{sign}"), file > rule.outlook_known[0] || p.influence > rule.outlook_known[1]),
            Src::Tie(t) => (format!("reason.tie_{}{}", tie_id(t.kind), if value < 0.0 && t.kind != TieKind::Rival { "_bad" } else { "" }), args! {"who" => t.to}, tie_known(t, v), Some(t.since), None),
            Src::Memory(m) => {
                let mut a = m.args.clone();
                let key = match (m.key.as_str(), m.via.last()) {
                    ("memory.impact", Some(x)) => { a.insert("via".into(), json!(x)); format!("reason.impact_via_{sign}") }
                    ("memory.impact", None) => format!("reason.impact_self_{sign}"),
                    (k, _) => k.to_string(),
                };
                (key, a, memory_known(w, v, person, m, rs), Some(m.date), m.cause)
            }
        };
        if known { out.push(Reason { key, args, value, known: true, date, cause }); } else { hidden += value; any_hidden = true; }
    }, rs);
    out.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
    if any_hidden { out.push(Reason { key: format!("reason.unknown_{}", if hidden >= 0.0 { "good" } else { "bad" }), args: args! {}, value: hidden, known: false, date: None, cause: None }); }
    out
}
pub fn tie_id(k: TieKind) -> &'static str {
    match k { TieKind::Owns => "owns", TieKind::WorksFor => "works_for", TieKind::Funds => "funds", TieKind::Owes => "owes", TieKind::Family => "family", TieKind::Friend => "friend", TieKind::Rival => "rival", TieKind::Leverage => "leverage", TieKind::Member => "member", TieKind::Patron => "patron", TieKind::Agent => "agent", TieKind::Influences => "influences", TieKind::Sympathy => "sympathy" }
}
