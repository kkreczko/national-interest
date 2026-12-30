use crate::rules::{Rules, rules};
use crate::{attitude::*, intel, leak, make::*, ops::*, press};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Act { Lobby, Finance, Capital, Strike, Expose, Resign, Defect, Conspire, Speak, Support }
impl Act {
    fn id(self) -> &'static str { match self { Act::Lobby => "lobby", Act::Finance => "finance", Act::Capital => "capital", Act::Strike => "strike", Act::Expose => "expose", Act::Resign => "resign", Act::Defect => "defect", Act::Conspire => "conspire", Act::Speak => "speak", Act::Support => "support" } }

}

fn will(p: &Person, feel: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.react;
    let servant = p.roles.iter().any(|r| matches!(r, Role::Officer | Role::Spy | Role::Minister | Role::Diplomat));
    let held = (p.opinion_of(E::Country(p.country)) - feel).max(0.0);
    rule.will[0] * (-feel).max(0.0) - rule.will[1] * p.traits.loyalty * if servant { 1.0 } else { rule.will_free } - rule.will[2] * p.fear - rule.will[3] * (1.0 - p.traits.courage) - rule.will[4] * held
}

fn plotting(co: &Country, d: &GameData, p: &Person, x: f64) -> f64 {
    let rule = &rules(d).react;
    let t = &p.traits;
    let armed = matches!(p.roles[0], Role::Officer | Role::Spy);
    let free = co.politics.regime.democratic();
    let ballot = if free && !armed && p.party.and_then(|i| co.politics.parties.get(i as usize)).is_some_and(|q| !q.banned) { 1.0 - co.policy(d.policy("election_fairness")) } else { 1.0 };
    x * if armed { 1.0 } else { rule.plot_unarmed } * ballot * (rule.plot[0] + rule.plot[1] * t.ambition) * (rule.plot[2] - t.loyalty) - rule.plot[3] - rule.plot[4] * co.politics.legitimacy * if free { 1.0 } else { rule.plot_closed }
}

const COMPANY: [Act; 3] = [Act::Lobby, Act::Finance, Act::Capital];

fn choose(w: &World, d: &GameData, p: &Person, g: &Gov, unit: f64) -> Option<(Act, f64)> { best(moves(w, d, p, g, unit)) }
fn best(list: Vec<(Act, f64)>) -> Option<(Act, f64)> { list.into_iter().fold(None, |b, x| if b.is_none_or(|b| x.1 > b.1) { Some(x) } else { b }) }
fn moves(w: &World, d: &GameData, p: &Person, g: &Gov, unit: f64) -> Vec<(Act, f64)> {
    let rs = rules(d);
    let rule = &rs.react;
    let mut out = vec![];
    if g.leader == Some(p.id) { return out; }
    let co = w.country(p.country);
    let feel = feeling_with(w, p, g, rs);
    let t = &p.traits;
    let r = |x: Role| p.roles.contains(&x);
    let mut offer = |a: Act, u: f64| {
        let ready = p.last_act.as_ref().is_none_or(|(when, what)| { let m = w.date.months_since(*when); if what == a.id() { m >= rule.rest[a.id()] } else { m >= rule.rest_any } });
        if u > 0.0 && ready { out.push((a, u)); }
    };
    if feel > rule.support_from[0] && p.influence > rule.support_from[1] { offer(Act::Support, (feel - rule.support[0]) * (rule.support[1] + rule.support[2] * t.loyalty)); }
    let x = will(p, feel, rs);
    if x <= rule.act_from { return out; }
    let rich = clamp01((p.wealth / unit / rule.rich[0]).max(1.0).log10() / rule.rich[1]);
    let free = co.policy(d.policy("assembly_rights"));
    if r(Role::Ceo) || r(Role::Owner) || r(Role::Banker) {
        offer(Act::Lobby, x.min(rule.lobby[0]) * (rule.lobby[1] + rule.lobby[2] * p.influence) - rule.lobby[3]);
        if co.politics.parties.len() > 1 { offer(Act::Finance, x * (rule.finance[0] + rule.finance[1] * rich) - rule.finance[2]); }
        offer(Act::Capital, x * (rule.capital[0] + rule.capital[1] * t.greed + rule.capital[2] * rich) * (1.0 - rule.capital[3] * co.policy(d.policy("capital_controls"))) - rule.capital[4]);
    }
    if r(Role::UnionLeader) { offer(Act::Strike, x * (rule.strike[0] + rule.strike[1] * t.aggression) * (rule.strike[2] + rule.strike[3] * co.policy(d.policy("union_rights"))) - rule.strike[4]); offer(Act::Lobby, x.min(rule.lobby_union[0]) * rule.lobby_union[1] - rule.lobby_union[2]); }
    if r(Role::Cleric) || r(Role::Judge) { offer(Act::Lobby, x.min(rule.lobby_moral[0]) * rule.lobby_moral[1] - rule.lobby_moral[2]); }
    if matches!(p.roles[0], Role::Activist | Role::Cleric | Role::Scientist | Role::Politician | Role::Mp | Role::Senator | Role::Governor | Role::UnionLeader | Role::Journalist) { offer(Act::Speak, x * (rule.speak[0] + rule.speak[1] * t.courage) - rule.speak[2] - rule.speak[3] * (1.0 - free)); }
    if t.cunning > rule.expose_from[0] && x > rule.expose_from[1] && knows_dirt(w, p).is_some() { offer(Act::Expose, x * (rule.expose[0] + rule.expose[1] * t.cunning) - rule.expose[2]); }
    if p.office.is_some_and(|o| o != Office::OppositionLeader && o != Office::HeadOfState) { offer(Act::Resign, x * (rule.resign[0] + rule.resign[1] * t.integrity) - rule.resign[2]); }
    if p.party.is_some_and(|i| co.politics.governing(i)) && r(Role::Mp) { offer(Act::Defect, x * (rule.leave_party[0] + rule.leave_party[1] * t.courage) - rule.leave_party[2] - rule.leave_party[3] * t.loyalty); }
    if matches!(p.roles[0], Role::Scientist | Role::Diplomat | Role::Spy) { offer(Act::Defect, x * (rule.flee[0] + rule.flee[1] * t.ambition) - rule.flee[2]); }
    if matches!(p.roles[0], Role::Officer | Role::Spy) || p.office.is_some() || (r(Role::Owner) && p.influence > rule.plot_owner) {
        offer(Act::Conspire, plotting(co, d, p, x));
    }
    out
}

pub fn company(w: &World, d: &GameData, id: PersonId, firm: FirmId) -> (Vec<(&'static str, Option<E>)>, Option<&'static str>) {
    let rs = rules(d);
    let p = w.person(id);
    if !p.active() || p.backbench || !w.country(p.country).full() || firm.country() != p.country || own_firm(w, id) != Some(firm) { return (vec![], None); }
    let list = moves(w, d, p, &gov(w, p.country, rs), income_unit(w, p.country));
    let open = |a: Act| match a { Act::Finance => rival(w, p).map(Some), Act::Capital => shelter(w, d, p.country).map(|h| Some(E::Country(h))), _ => Some(None) };
    let can: Vec<(&'static str, Option<E>)> = list.iter().filter(|x| COMPANY.contains(&x.0)).filter_map(|x| open(x.0).map(|to| (x.0.id(), to))).collect();
    let usual = best(list).map(|x| x.0.id()).filter(|a| can.iter().any(|c| c.0 == *a));
    (can, usual)
}
pub fn faces(w: &World, c: CountryId) -> Vec<PersonId> {
    let co = w.country(c);
    let po = &co.politics;
    let posts = [Office::HeadOfState, Office::ArmyChief, Office::CentralBankGovernor].into_iter().filter_map(|o| po.holder(o));
    let mut v: Vec<PersonId> = posts.chain(po.presidency.as_ref().and_then(|x| x.person)).chain(co.forces.corps.iter().filter_map(|q| q.commander)).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active() && !x.backbench && x.country == c) && po.government.leader != *p).collect();
    v.sort_by(|a, b| w.person(*b).influence.total_cmp(&w.person(*a).influence).then(a.cmp(b)));
    v.dedup();
    v
}
pub fn urges(w: &World, d: &GameData, id: PersonId) -> (Vec<(&'static str, Args)>, Option<&'static str>) {
    let rs = rules(d);
    let p = w.person(id);
    if !p.active() || p.backbench || !w.country(p.country).full() { return (vec![], None); }
    let list = moves(w, d, p, &gov(w, p.country, rs), income_unit(w, p.country));
    let open = |a: Act| match a {
        Act::Finance => rival(w, p).map(|x| args! {"party" => x}),
        Act::Capital => shelter(w, d, p.country).map(|h| args! {"haven" => E::Country(h)}),
        Act::Expose => knows_dirt(w, p).map(|x| args! {"about" => E::Person(x.0)}),
        _ => Some(args! {}),
    };
    let can: Vec<(&'static str, Args)> = list.iter().filter_map(|x| open(x.0).map(|a| (x.0.id(), a))).collect();
    let usual = best(list).map(|x| x.0.id()).filter(|a| can.iter().any(|c| c.0 == *a));
    (can, usual)
}
fn rival(w: &World, p: &Person) -> Option<E> {
    let po = &w.country(p.country).politics;
    (0..po.parties.len() as u8).filter(|i| !po.governing(*i) && !po.parties[*i as usize].banned && p.party != Some(*i)).min_by(|a, b| view_distance(&po.parties[*a as usize].views, &p.views).total_cmp(&view_distance(&po.parties[*b as usize].views, &p.views))).map(|i| E::Party(p.country, i))
}
fn shelter(w: &World, d: &GameData, c: CountryId) -> Option<CountryId> { let rule = &rules(d).react; HAVENS.iter().filter_map(|k| d.find_country(k)).find(|h| *h != c && w.diplomacy.score(c, *h) > rule.haven_least) }

fn knows_dirt(w: &World, p: &Person) -> Option<(PersonId, usize)> {
    let me = E::Person(p.id);
    let ruling = |q: &PersonId| { let q = w.person(*q); q.country == p.country && q.active() && !q.backbench && (q.office.is_some_and(|o| o != Office::OppositionLeader) || q.party.is_some_and(|i| w.country(p.country).politics.governing(i))) };
    w.ties.of(me).map(|t| t.to).chain(w.ties.dependents(me).map(|t| t.from)).filter_map(|e| if let E::Person(q) = e { Some(q) } else { None }).filter(ruling)
        .flat_map(|q| w.person(q).secrets.iter().enumerate().filter(|(_, s)| !s.public && s.known_by.contains(&me)).map(move |(i, s)| (q, i, s.severity))).max_by(|a, b| a.2.total_cmp(&b.2)).map(|x| (x.0, x.1))
}

pub fn dirt(w: &World, id: PersonId) -> Option<(PersonId, usize)> { knows_dirt(w, w.person(id)) }
pub fn grievances(w: &World, id: PersonId, most: usize, rs: &'static Rules) -> Vec<CauseId> {
    let p = w.person(id);
    let mut v: Vec<(CauseId, f64)> = p.memories.iter().filter(|m| m.about == E::Country(p.country) && m.weight < 0.0).filter_map(|m| m.cause.map(|c| (c, strength(m, w.date, rs)))).filter(|x| w.causes.get(x.0.i()).is_some_and(|c| !c.secret)).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    v.dedup_by_key(|x| x.0);
    v.into_iter().take(most).map(|x| x.0).collect()
}
fn trigger(w: &World, p: &Person, rs: &'static Rules) -> Option<CauseId> {
    let rule = &rs.react;
    p.memories.iter().filter(|m| m.about == E::Country(p.country) && m.weight < rule.cause_least).filter_map(|m| m.cause.map(|c| (c, strength(m, w.date, rs)))).filter(|(c, _)| w.causes.get(c.i()).is_some_and(|x| !x.secret)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

const HAVENS: [&str; 7] = ["CHE", "LUX", "ARE", "CYP", "MLT", "NLD", "GBR"];

pub fn month(w: &mut World, ctx: &Ctx, govs: &[Gov]) {
    let rs = rules(ctx.data);
    let rule = &rs.react;
    let units: Vec<f64> = w.slots().map(|c| income_unit(w, c)).collect();
    let heads: BTreeMap<PersonId, FirmId> = w.minds.boards.iter().filter(|b| w.date < b.1.until).filter_map(|b| b.1.head.map(|p| (p, *b.0))).collect();
    let mut told_by: BTreeMap<PersonId, u32> = BTreeMap::new();
    let stood: BTreeMap<PersonId, u32> = w.minds.stands.iter().filter(|s| w.date < s.1.until && s.1.act.is_some()).map(|s| (*s.0, s.1.decision)).collect();
    let acts: Vec<(PersonId, Act, f64)> = w.people.par_iter().filter(|p| p.active() && w.country(p.country).full()).filter_map(|p| led(w, ctx.data, p, &govs[p.country.i()], units[p.country.i()], heads.get(&p.id).copied()).filter(|(a, _)| !p.backbench || matches!(a, Act::Resign | Act::Defect)).map(|(a, u)| (p.id, a, u))).collect();
    let mut sums: BTreeMap<CountryId, [f64; 4]> = BTreeMap::new();
    let mut loud: BTreeMap<CountryId, Vec<(f64, PersonId, Act, Args, Vec<E>)>> = BTreeMap::new();
    for (id, act, u) in acts {
        let c = w.person(id).country;
        if !w.person(id).active() { continue; }
        w.person_mut(id).last_act = Some((w.date, act.id().into()));
        let order = heads.get(&id).filter(|_| COMPANY.contains(&act)).copied();
        let from = w.told();
        let done = perform(w, ctx, id, act, u);
        if let Some(f) = order {
            let by = w.minds.boards[&f].decision;
            w.mark(by, from);
            w.minds.came(f, PRESS);
            told_by.insert(id, by);
        }
        if let Some(by) = stood.get(&id) {
            w.mark(*by, from);
            if let Some(s) = w.minds.stands.get_mut(&id) { s.act = None; }
            told_by.insert(id, *by);
        }
        let infl = if w.person(id).backbench { 0.0 } else { w.person(id).influence };
        let s = sums.entry(c).or_default();
        match act { Act::Strike => s[0] += infl * u / rule.pressure[0], Act::Support => s[2] += infl * u / rule.pressure[1], Act::Capital => s[3] += infl * u / rule.pressure[2], _ => s[1] += infl * u / rule.pressure[3] }
        if let Some((args, ents, weight)) = done { loud.entry(c).or_default().push((infl * (rule.loud + u) * weight, id, act, args, ents)); }
    }
    for c in w.country_ids() {
        let s = sums.get(&c).copied().unwrap_or_default().map(|x| 1.0 - (-x).exp());
        let p = &mut w.country_mut(c).services.pressure;
        for (v, x) in [&mut p.strike, &mut p.protest, &mut p.support, &mut p.capital_flight].into_iter().zip(s) { *v = *v * rule.pressure_keep + rule.pressure_new * x; }
        p.scandal *= rule.scandal_keep;
    }
    let since = w.date.plus(rule.news_months);
    let told: std::collections::BTreeSet<(String, PersonId)> = w.events.iter().rev().take_while(|e| e.date >= since).filter(|e| e.key.starts_with("people.act_")).filter_map(|e| e.entities.first().and_then(|x| if let E::Person(p) = x { Some((e.key.clone(), *p)) } else { None })).collect();
    for (c, mut v) in loud {
        v.retain(|x| !told.contains(&(format!("people.act_{}", x.2.id()), x.1)));
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (n, (weight, id, act, mut args, ents)) in v.into_iter().enumerate() {
            if (n >= rule.news_many && weight < rule.news_from[0]) || weight < rule.news_from[1] { continue; }
            args.insert("person".into(), json!(E::Person(id)));
            let cause = trigger(w, w.person(id), rs);
            let mut why = if act == Act::Support { "#why.people.support" } else { "#why.people.general" }.to_string();
            if let Some(x) = cause.filter(|_| act != Act::Support).map(|c| w.causes[c.i()].clone()) {
                if x.args.keys().all(|k| !args.contains_key(k)) { why = format!("#{}", x.key); args.extend(x.args); }
            }
            args.insert("a_why".into(), json!(why));
            let mut es = vec![E::Person(id)];
            es.extend(ents);
            let key = if act == Act::Defect && w.person(id).status == LifeStatus::Exiled { "people.act_flee".to_string() } else { format!("people.act_{}", act.id()) };
            let from = w.told();
            public_event(w, &[c], &key, (rule.news[0] + rule.news[1] * weight).min(rule.news[2]), args, &es, cause);
            if let Some(by) = told_by.get(&id) { w.mark(*by, from); }
        }
    }
    if !w.minds.stands.is_empty() { settled(w); }
    plots(w, ctx);
}
fn settled(w: &mut World) {
    let next = w.date.plus(1);
    let lost: Vec<u32> = w.minds.stands.values().filter(|s| next >= s.until && s.act.is_some()).map(|s| s.decision).collect();
    w.minds.stands.retain(|_, s| next < s.until);
    for id in lost { w.minds.refuse(id, PASSED); }
}

fn led(w: &World, d: &GameData, p: &Person, g: &Gov, unit: f64, firm: Option<FirmId>) -> Option<(Act, f64)> {
    if let Some(s) = w.minds.stand(p.id, w.date) { return s.act.as_deref().and_then(|a| moves(w, d, p, g, unit).into_iter().find(|x| x.0.id() == a)); }
    let Some(board) = firm.and_then(|f| w.minds.board(f, w.date)) else { return choose(w, d, p, g, unit) };
    let mut list = moves(w, d, p, g, unit);
    if let Some(x) = list.iter().find(|x| COMPANY.contains(&x.0) && board.act() == Some(x.0.id())) { return Some(*x); }
    list.retain(|x| !COMPANY.contains(&x.0));
    best(list)
}

fn own_firm(w: &World, id: PersonId) -> Option<FirmId> { w.ties.of(E::Person(id)).filter(|t| matches!(t.kind, TieKind::Owns | TieKind::WorksFor)).find_map(|t| if let E::Firm(f) = t.to { Some(f) } else { None }) }

fn perform(w: &mut World, ctx: &Ctx, id: PersonId, act: Act, u: f64) -> Option<(Args, Vec<E>, f64)> {
    let rs = rules(ctx.data);
    let rule = &rs.react;
    let me = E::Person(id);
    let p = w.person(id).clone();
    let c = p.country;
    let own = E::Country(c);
    let date = w.date;
    match act {
        Act::Lobby | Act::Support => {
            let sign = if act == Act::Support { 1.0 } else { -1.0 };
            let mut ears: Vec<(PersonId, f64)> = w.ties.dependents(me).chain(p.employer.iter().flat_map(|e| w.ties.dependents(*e))).filter_map(|t| if let E::Person(q) = t.from { Some((q, t.strength)) } else { None })
                .filter(|(q, s)| *q != id && *s > rule.lobby_tie && w.person(*q).active() && (w.person(*q).office.is_some() || w.person(*q).roles.contains(&Role::Mp))).collect();
            ears.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut told: Vec<PersonId> = vec![];
            for (q, s) in ears {
                if told.contains(&q) || told.len() == rule.lobby_most { continue; }
                told.push(q);
                remember(w.person_mut(q), Memory { args: args! {"who" => me}, via: vec![me], ..Memory::new(date, own, sign * (rule.lobby_effect[0] + rule.lobby_effect[1] * p.influence * u) * s, if sign < 0.0 { "memory.lobbied" } else { "memory.encouraged" }) }, rs);
            }
            Some((args! {}, vec![], if act == Act::Support { rule.lobby_loud[0] } else { rule.lobby_loud[1] }))
        }
        Act::Finance => {
            let target = rival(w, &p)?;
            let gift = p.wealth * rule.gift[0] * (rule.gift[1] + u);
            let capital = w.country(c).capital;
            let paid = own_firm(w, id).filter(|f| f.country() == c).and_then(|f| { let acc = w.firm(f).acc; let co = w.country_mut(c); let to = co.regions.iter().find(|r| r.id == capital)?.groups[GroupKind::Professionals.i()].acc; Some(co.econ.ledger.pay(acc, to, gift, Flow::Other)) }).unwrap_or(0.0);
            let hidden = p.traits.cunning > policy(w, ctx.data, c, "lobbying_transparency");
            tie_between(w, target, me, TieKind::Funds, rule.gift_tie[0] + rule.gift_tie[1] * u, hidden, vec![]);
            let cause = w.cause(None, "cause.people.donation", args! {"party" => target}, hidden);
            w.impact(target, rule.gift_feel * (p.influence + u).min(1.0), paid.max(gift), cause);
            if hidden { return None; }
            Some((args! {"party" => target}, vec![target], rule.gift_loud))
        }
        Act::Capital => {
            let f = own_firm(w, id).filter(|f| f.country() == c)?;
            let acc = w.firm(f).acc;
            let haven = shelter(w, ctx.data, c)?;
            let co = w.country_mut(c);
            let dealer = co.econ.fx_dealer;
            let amount = co.econ.ledger.balance(acc).max(0.0) * (rule.flight[0] + rule.flight[1] * u);
            let sent = co.econ.ledger.pay(acc, dealer, amount, Flow::Other);
            let there = fx(w, c, haven, sent);
            let h = w.country_mut(haven);
            let (from, to) = (h.econ.fx_dealer, h.econ.bank);
            h.econ.ledger.pay(from, to, there, Flow::Other);
            Some((args! {"firm" => E::Firm(f), "haven" => E::Country(haven)}, vec![E::Firm(f)], rule.flight_loud))
        }
        Act::Strike => {
            let group = w.ties.of(me).find_map(|t| if let (TieKind::Member, E::Group(..)) = (t.kind, t.to) { Some(t.to) } else { None }).unwrap_or(E::Group(c, 0));
            let firm = w.ties.of(me).find_map(|t| if let (TieKind::WorksFor, E::Firm(_)) = (t.kind, t.to) { Some(t.to) } else { None });
            let cause = w.cause(None, "cause.people.strike", args! {"leader" => me, "group" => group}, false);
            if let Some(f) = firm { w.impact(f, -rule.strike_firm * (p.influence + u).min(1.0), 0.0, cause); }
            Some((args! {"group" => group}, vec![group], rule.strike_loud))
        }
        Act::Expose => {
            let (q, n) = knows_dirt(w, &p)?;
            let (mc, m, j) = leak::journalist_for(w, id, rs).or_else(|| leak::any_journalist(w, id, rs))?;
            press::open(w, mc, m, j, E::Person(q), Some(n as u16), None, rule.expose_proof, Some(id), rs);
            None
        }
        Act::Resign => { let t = trigger(w, &p, rs); resign(w, id, t, false, rs); None }
        Act::Defect if p.roles.contains(&Role::Mp) => {
            let old = E::Party(c, p.party?);
            w.person_mut(id).party = None;
            w.ties.cut(me, |t| t.to == old);
            Some((args! {"party" => old}, vec![old], rule.leave_loud))
        }
        Act::Defect => {
            let f = |x: CountryId| rule.refuge[0] * w.country(x).services.foreign + w.country(x).society.health * rule.refuge[1] - w.diplomacy.score(c, x) / rule.refuge[2] - view_distance(&p.views, &gov(w, x, rs).views);
            let to = w.country_ids().filter(|x| *x != c && w.country(*x).full()).map(|x| (x, f(x))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?.0;
            w.person_mut(id).status = LifeStatus::Exiled;
            let s = &mut w.country_mut(to).services.intel[c.i()];
            *s = (*s + rule.brings[0] + rule.brings[1] * p.influence as f32).min(1.0);
            intel::tell(w, to, id, rs);
            Some((args! {"haven" => E::Country(to)}, vec![E::Country(to)], rule.flee_loud))
        }
        Act::Conspire => {
            let v = &mut w.country_mut(c).services.pressure.conspirators;
            if !v.contains(&id) { v.push(id); }
            None
        }
        Act::Speak => {
            let cause = w.cause(None, "cause.people.criticism", args! {"leader" => me}, false);
            for g in w.ties.of(me).filter(|t| matches!(t.to, E::Group(..))).map(|t| (t.to, t.strength)).collect::<Vec<_>>() { w.impact(g.0, -rule.speak_groups * p.influence * g.1, 0.0, cause); }
            Some((args! {}, vec![], rule.speak_loud))
        }
    }
}

pub fn recruit_plotters(w: &mut World, c: CountryId, n: usize, backer: Option<CountryId>, rs: &'static Rules) {
    let rule = &rs.react;
    let g = gov(w, c, rs);
    let inside = w.country(c).services.pressure.conspirators.clone();
    let mut v: Vec<(PersonId, f64)> = w.people.iter().filter(|p| p.country == c && p.active() && !inside.contains(&p.id) && g.leader != Some(p.id) && (matches!(p.roles[0], Role::Officer | Role::Spy) || p.office.is_some_and(|o| o != Office::OppositionLeader)))
        .map(|p| (p.id, will(p, feeling_with(w, p, &g, rs), rs) + rule.plotter[0] * p.traits.ambition - rule.plotter[1] * p.traits.loyalty + rule.plotter[2] * p.influence + if backer.is_some() { rule.plotter[3] + rule.plotter[4] * p.traits.greed } else { 0.0 })).filter(|x| x.1 > rule.plotter_from).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    for (p, _) in v.into_iter().take(n) {
        w.country_mut(c).services.pressure.conspirators.push(p);
        if let Some(b) = backer { tie_between(w, E::Person(p), E::Country(b), TieKind::Funds, rule.backer_tie, true, vec![b]); }
    }
}

fn plots(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.react;
    for c in w.country_ids() {
        if w.country(c).services.pressure.conspirators.is_empty() {
            let p = &mut w.country_mut(c).services.pressure;
            p.conspiracy *= rule.plot_keep;
            if p.conspiracy < rule.plot_least { p.conspiracy = 0.0; p.backer = None; }
            continue;
        }
        let g = gov(w, c, rs);
        let now = w.date;
        let backer = w.country(c).services.pressure.backer;
        let paid = |p: PersonId| backer.is_some_and(|b| w.ties.of(E::Person(p)).any(|t| t.to == E::Country(b)));
        let keep: Vec<PersonId> = w.country(c).services.pressure.conspirators.iter().copied().filter(|p| { let x = w.person(*p); x.active() && g.leader != Some(*p) && ({ let v = will(x, feeling_with(w, x, &g, rs), rs); v > 0.0 && plotting(w.country(c), ctx.data, x, v) > 0.0 } || paid(*p)) }).collect();
        let force: f64 = keep.iter().map(|p| { let x = w.person(*p); x.influence * (rule.force[0] + rule.force[1] * x.skill(if x.roles[0] == Role::Officer { Skill::Command } else { Skill::Organisation })) * if x.roles[0] == Role::Officer { rule.force[2] } else { 1.0 } }).sum();
        let approach = keep.iter().flat_map(|p| w.ties.of(E::Person(*p))).filter(|t| matches!(t.kind, TieKind::Friend | TieKind::Family | TieKind::Patron) && t.strength > rule.approach_tie).filter_map(|t| if let E::Person(q) = t.to { Some((q, t.strength)) } else { None })
            .filter(|(q, _)| { let x = w.person(*q); x.country == c && x.active() && !keep.contains(q) && g.leader != Some(*q) && x.influence > rule.approach_influence && !x.memories.iter().any(|m| m.key == "memory.plot_offer") })
            .map(|(q, s)| (q, will(w.person(q), feeling_with(w, w.person(q), &g, rs), rs) + rule.approach_pull * s)).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        let s = &w.country(c).services;
        let mut seen = ctx.rng("people.plot", c.0 as u64).chance(rule.plot_seen[0] * s.counter * (keep.len() as f64).min(rule.plot_seen[1]) + keep.iter().filter(|p| s.watched.iter().any(|y| y.0 == **p)).count() as f64 * rule.plot_seen[2]);
        let mut informer = None;
        let mut members = keep;
        if let Some((q, _)) = approach {
            let x = w.person(q);
            let feel = feeling_with(w, x, &g, rs);
            let v = will(x, feel, rs);
            if v + rule.join[0] * x.traits.ambition - rule.join[1] * x.traits.loyalty > 0.0 && plotting(w.country(c), ctx.data, x, v) > 0.0 { members.push(q); } else if x.traits.loyalty > rule.inform_from && feel > 0.0 { informer = Some(q); seen = true; }
            remember(w.person_mut(q), Memory::new(now, E::Person(q), rule.offer_feel, "memory.plot_offer"), rs);
        }
        if seen {
            let known: Vec<PersonId> = members.iter().copied().take(if informer.is_some() { rule.plot_named[0] } else { rule.plot_named[1] }).collect();
            for q in &known { intel::finding(w, c, E::Person(*q), "finding.people.conspirator", args! {"who" => E::Person(*q), "country" => E::Country(c)}, rule.plot_sure, true, rs); }
            if let Some(q) = known.first() { secret_event(w, c, "people.plot_uncovered", rule.plot_loud, args! {"who" => E::Person(*q), "source" => informer.map_or("#plot.source_service".to_string(), |x| E::Person(x).to_string())}, &[E::Person(*q)]); }
        }
        let p = &mut w.country_mut(c).services.pressure;
        let aim = clamp01(force / rule.plot_force[0] + if p.backer.is_some() { rule.plot_force[1] } else { 0.0 });
        p.conspiracy += (aim - p.conspiracy) * rule.plot_speed;
        p.conspirators = members;
    }
}

pub fn year(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.react;
    let now = w.date;
    let mut gone: Vec<(PersonId, bool)> = vec![];
    let watched: std::collections::HashSet<PersonId> = crate::vitals::notables(w).into_iter().collect();
    for p in &mut w.people {
        if !matches!(p.status, LifeStatus::Active | LifeStatus::Arrested | LifeStatus::Exiled | LifeStatus::Retired) { continue; }
        let age = p.age(now) as f64;
        let mut rng = ctx.rng("people.year", p.id.0 as u64);
        p.health = (p.health - rule.aging[0] - rule.aging[1] * (age - rule.aging[2]).max(0.0) - rule.aging[3] * p.stress + rule.aging[4] * rng.f()).clamp(0.02, 1.0);
        let risk = rule.death[0] * ((age - rule.death[1]) * rule.death[2]).exp() * (rule.death[3] - p.health);
        let lifelong = p.roles.iter().any(|r| matches!(r, Role::Owner | Role::Cleric | Role::Royal | Role::Criminal));
        if rng.chance(risk.min(rule.death_most)) && !watched.contains(&p.id) { gone.push((p.id, true)); }
        else if p.active() && age > rule.retire[0] && p.office.is_none() && !lifelong && rng.chance((age - rule.retire[1]) * rule.retire[2]) { gone.push((p.id, false)); }
        if !p.fortune.ready { p.wealth *= 1.0 + rule.wealth_growth * p.skill(Skill::Economy); }
    }
    for (id, dead) in gone {
        let c = w.person(id).country;
        if dead {
            let infl = w.person(id).influence;
            let was = w.person(id).active();
            die(w, id, None, rs);
            if was && infl > rule.died_from { let age = w.person(id).age(now); public_event(w, &[c], "people.died", rule.died_loud[0] + rule.died_loud[1] * infl, args! {"who" => E::Person(id), "age" => age}, &[E::Person(id)], None); }
        } else if !w.country(c).politics.parties.iter().any(|p| p.leader == Some(id)) { w.person_mut(id).status = LifeStatus::Retired; }
    }
    let feel: Vec<f64> = w.ties.list.par_iter().map(|t| match (t.kind, t.from) { (TieKind::Friend | TieKind::Patron, E::Person(p)) => w.person(p).opinion_of(t.to), _ => 0.0 }).collect();
    let dead: Vec<bool> = w.people.iter().map(|p| p.status == LifeStatus::Dead).collect();
    let mut feel = feel.into_iter();
    w.ties.list.retain_mut(|t| {
        let o = feel.next().unwrap_or(0.0);
        if [t.from, t.to].iter().any(|e| matches!(e, E::Person(p) if dead[p.i()])) { return false; }
        match (t.kind, t.to) {
            (TieKind::Friend, _) => t.strength = (t.strength * rule.friend_year[0] + rule.friend_year[1] * o).min(rule.friend_year[2]),
            (TieKind::Patron, _) if o < rule.patron_from => t.strength *= rule.patron_keep,
            (TieKind::Funds, E::Country(_)) => t.strength *= rule.funds_keep,
            (TieKind::Leverage, E::Country(_)) => t.strength *= rule.hold_keep,
            _ => {}
        }
        t.strength.abs() > rule.tie_least
    });
    w.ties.reindex();
    let feuds: Vec<(PersonId, PersonId, f64)> = w.people.iter().filter(|p| p.active()).flat_map(|p| p.opinion.iter().filter_map(move |(e, v)| if let (E::Person(q), true) = (e, *v < rule.feud_from) { Some((p.id, *q, *v)) } else { None })).filter(|(a, b, _)| w.person(*b).active() && !w.ties.of(E::Person(*a)).any(|t| t.to == E::Person(*b) && t.kind == TieKind::Rival)).collect();
    for (a, b, v) in feuds { w.ties.add(Tie { from: E::Person(a), to: E::Person(b), kind: TieKind::Rival, strength: rule.feud * v, since: now, hidden: v > rule.feud_open, known_to: vec![] }); }
}
