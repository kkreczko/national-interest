use crate::{agenda, government, hangs, parliament, parties, rollout};
use EntityRef as E;
use ni_core::prelude::*;

const NERVE: f64 = 0.9;
const CALM: i32 = 12;
const SWAY: f64 = 0.3;

pub fn owns(a: &str) -> bool { a == "politics.hear" }
pub fn defs() -> Vec<ActionDef> { vec![action("politics.hear", "power", false, vec![param("petition", ParamKind::Number { min: 0.0, max: 1e9, unit: "index".into() }), param("reply", ParamKind::Text)])] }

pub fn wait(co: &Country) -> i32 { if co.human() { co.politics.cabinet.pace.clamp(1, 12) + 1 } else { 1 } }
fn told(w: &World, data: &GameData, c: CountryId, p: &Petition) -> Args {
    let mut a = p.args.clone();
    if !p.ops.is_empty() { a.insert("title".into(), json!(crate::laws::gist(w, data, c, &w.settings.lang, "", &p.ops))); }
    a
}
pub fn call_in(w: &mut World, ctx: &Ctx, c: CountryId, p: Petition) {
    let now = w.date;
    let (kind, by, who) = (p.kind.clone(), p.by, p.who);
    let mut a = told(w, ctx.data, c, &p);
    a.insert("country".into(), json!(E::Country(c)));
    let co = w.country_mut(c);
    let n = wait(co);
    co.politics.audience.raise(now, n, p);
    if !matches!(kind.as_str(), "coalition" | "strike" | "congress") { return; }
    let k = government::weight(w.country(c));
    let mut e = Event::new(&format!("politics.asks_{kind}"), 24.0 * k).country(c).entity(by).args(a);
    if let Some(x) = who { e = e.entity(E::Person(x)); }
    w.emit(e);
}
fn feels(w: &mut World, x: PersonId, c: CountryId, weight: f64, key: &str) { let m = Memory::new(w.date, E::Country(c), weight, key); w.person_mut(x).memories.push(m); }
fn nudge(p: &mut Politics, i: u8, by: f64) { if let Some(q) = p.parties.get_mut(i as usize) { q.relation = (q.relation + by).clamp(-1.0, 1.0); } }
fn pressed(p: &mut Politics, by: f64) { let x = p.anchors.entry("leader_pressure".into()).or_insert(0.0); *x = (*x + by).max(0.0); }

fn partners(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Petition> {
    let p = &w.country(c).politics;
    if !p.regime.democratic() || p.forming.is_some() || p.government.coalition.len() < 2 { return vec![]; }
    let need = government::majority(p);
    let year = w.date.plus(-CALM);
    let mut out = vec![];
    for i in p.government.coalition.iter().skip(1).copied() {
        let q = &p.parties[i as usize];
        let me = E::Party(c, i);
        let pivotal = p.coalition_seats() >= need && p.coalition_seats() - q.seats < need;
        let lost = slump(q);
        let pull = 0.3 - q.relation + if pivotal { 0.1 } else { 0.0 } + 0.3 * lost;
        let case = crate::tenure::case(w, ctx.data, c, i, None);
        let going = p.regime.needs_majority() && case.value > 0.0;
        if pull < 0.15 && !going || p.audience.heard("coalition", Some(me), year) || p.pledges.iter().any(|x| x.to == Some(i) && x.kept.is_none()) { continue; }
        let Some(idea) = agenda::wishes(w, ctx.data, c, i).into_iter().next() else { continue };
        let mut x = Petition::new("coalition", me, government::valid(w, c, q.leader), args! {"party" => me, "title" => agenda::title(w, ctx.data, &idea.ops)});
        x.ops = idea.ops;
        x.amount = if going { case.value } else { 0.0 };
        if going { x = x.because("call.why.leaves", args! {"reason" => format!("#why.tenure.{}", case.top())}); }
        let mut causes = vec![(0.3 * lost, lost > 0.1, "call.why.slump", lost * 100.0), (0.3 - q.relation, q.relation < 0.2, "call.why.sour", q.relation * 100.0), (0.1, pivotal, "call.why.pivotal", q.seats as f64)];
        causes.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, _, key, n) in causes.into_iter().filter(|x| x.1) { x = x.because(key, args! {"n" => n.round()}); }
        out.push(x);
    }
    out
}

fn suitor(w: &World, ctx: &Ctx, c: CountryId) -> Option<Petition> {
    let p = &w.country(c).politics;
    let need = government::majority(p);
    let have = p.coalition_seats();
    if !w.country(c).played() || !p.regime.needs_majority() || p.forming.is_some() || have >= need || p.audience.heard("enter", None, w.date.plus(-6)) { return None; }
    let will = |i: u8| agenda::join_will(w, ctx.data, c, i);
    let i = (0..p.parties.len() as u8).filter(|i| { let q = &p.parties[*i as usize]; !p.governing(*i) && !q.outcast && !q.banned && have + q.seats >= need && will(*i) > 0.0 }).max_by(|a, b| will(*a).total_cmp(&will(*b)).then(b.cmp(a)))?;
    let q = &p.parties[i as usize];
    Some(Petition::new("enter", E::Party(c, i), government::valid(w, c, q.leader), args! {"party" => E::Party(c, i)}).because("call.why.enter", args! {"n" => q.seats, "short" => need - have}))
}

fn short(w: &World, ctx: &Ctx, c: CountryId, heads: &[Option<PersonId>; 8]) -> Option<Petition> {
    let co = w.country(c);
    let p = &co.politics;
    if p.audience.heard("money", None, w.date.plus(-3)) { return None; }
    let now = w.date;
    let mut best: Option<(f64, Petition)> = None;
    for r in p.delivery.list.iter().filter(|r| r.done < 0.8 && r.weight > 0.12 && r.cost > 0.0 && r.extra < 0.2 * r.cost && now.months_since(r.since) >= 1) {
        let Some(h) = government::valid(w, c, p.holder(r.office.unwrap_or(Office::Interior))).filter(|h| *h != p.leader()) else { continue };
        if p.audience.list.iter().any(|x| x.kind == "money" && x.number == r.law.0) { continue; }
        let left = crate::drive::months_left(r, r.speed, r.ceiling);
        let more = Rollout { extra: r.extra + 0.8 * r.cost, ..r.clone() };
        let (fast, _, _) = rollout::pace(w, ctx.data, c, &more, heads);
        let gain = left - crate::drive::months_left(&more, fast, r.ceiling);
        let t = &w.person(h).traits;
        let push = r.weight * (gain / 4.0).min(2.0) * (0.4 + 0.6 * t.competence) * (0.5 + 0.5 * t.ambition + 0.3 * t.courage);
        if gain < 1.0 || push < 0.1 { continue; }
        let money = (0.8 * r.cost).clamp(1e-5 * co.econ.m.gdp, 0.005 * co.econ.m.gdp);
        let mut x = Petition::new("money", E::Person(h), Some(h), args! {"who" => E::Person(h), "title" => r.title.clone(), "office" => format!("#office.{}", r.office.unwrap_or(Office::Interior).id())})
            .because("call.why.stuck", args! {"n" => (100.0 * r.done).round(), "months" => now.months_since(r.since)}).because("call.why.sooner", args! {"n" => gain.min(120.0).round()});
        (x.number, x.amount) = (r.law.0, money);
        if best.as_ref().is_none_or(|b| push > b.0) { best = Some((push, x)); }
    }
    best.map(|x| x.1)
}

fn sour(w: &World, c: CountryId, x: PersonId) -> f64 {
    let p = &w.country(c).politics;
    let a = w.person(x);
    -0.55 * a.opinion_of(E::Person(p.leader())) - 0.45 * a.opinion_of(E::Country(c)) + 0.8 * (view_distance(&a.views, &government::lead_views(p)) - 0.2).max(0.0) - 0.15 * a.traits.loyalty
}
fn leaving(w: &World, c: CountryId) -> Option<Petition> {
    let p = &w.country(c).politics;
    if !p.regime.democratic() { return None; }
    let x = p.offices.iter().filter(|o| Office::CABINET.contains(&o.0) && o.1 != p.leader()).filter_map(|o| government::valid(w, c, Some(o.1)).map(|h| (o.0, h, sour(w, c, h)))).filter(|(_, h, s)| {
        let t = &w.person(*h).traits;
        *s > SWAY && t.courage + t.ambition > NERVE && !p.audience.heard("resign", Some(E::Person(*h)), w.date.plus(-CALM))
    }).max_by(|a, b| a.2.total_cmp(&b.2).then(b.1.cmp(&a.1)))?;
    let who = E::Person(x.1);
    let mut out = Petition::new("resign", who, Some(x.1), args! {"who" => who, "office" => format!("#office.{}", x.0.id())});
    let a = w.person(x.1);
    let far = view_distance(&a.views, &government::lead_views(p));
    if a.opinion_of(E::Person(p.leader())) < -0.1 { out = out.because("call.why.no_trust", args! {"who" => E::Person(p.leader())}); }
    if a.opinion_of(E::Country(c)) < -0.1 { out = out.because("call.why.against_course", args! {}); }
    if far > 0.2 { out = out.because("call.why.far_views", args! {}); }
    Some(out)
}

fn motion(w: &World, ctx: &Ctx, c: CountryId, crowd: &[PersonId]) -> Option<Petition> {
    let p = &w.country(c).politics;
    if !p.regime.democratic() || p.forming.is_some() || p.audience.heard("congress", None, w.date.plus(-CALM)) { return None; }
    let l = government::lead(p)?;
    let q = &p.parties[l as usize];
    let heat = q.rift + 0.6 * p.anchors.get("leader_pressure").copied().unwrap_or(0.0);
    if heat < 0.3 || q.seats < 4 { return None; }
    let f = parties::faction(w, ctx.data, c, l, crowd, None)?;
    let h = w.person(f.head);
    let axis = (0..4).max_by(|a, b| (h.views[*a] - q.views[*a]).abs().total_cmp(&(h.views[*b] - q.views[*b]).abs()).then(b.cmp(a)))?;
    let up = h.views[axis] > q.views[axis];
    let mut x = Petition::new("congress", E::Party(c, l), Some(f.head), args! {"party" => E::Party(c, l), "who" => E::Person(f.head), "course" => format!("#call.course.{axis}.{}", if up { "up" } else { "down" })})
        .because("call.why.faction", args! {"n" => (100.0 * f.share).round()});
    if q.polls < 0.9 * q.vote { x = x.because("call.why.slump", args! {"n" => (100.0 * slump(q)).round()}); }
    if q.taint > 0.1 { x = x.because("call.why.scandal", args! {}); }
    x.amount = f.share;
    Some(x)
}

const WORKERS: [GroupKind; 3] = [GroupKind::Workers, GroupKind::ServiceWorkers, GroupKind::PublicServants];
fn delegation(w: &World, ctx: &Ctx, c: CountryId) -> Option<Petition> {
    let co = w.country(c);
    if co.society.strikes < 0.05 || co.politics.audience.heard("strike", None, w.date.plus(-9)) { return None; }
    let anger = |k: GroupKind| { let v = co.regions.iter().map(|r| &r.groups[k.i()]).fold((0.0, 0.0), |a, g| (a.0 + g.size * (2.0 * g.radicalism + (0.4 - g.approval).max(0.0) + 1.5 * (-g.shock).max(0.0)), a.1 + g.size)); v.0 / f64::max(v.1, 1e-9) };
    let sore = WORKERS.into_iter().max_by(|a, b| anger(*a).total_cmp(&anger(*b)).then(b.i().cmp(&a.i())))?;
    let list: &[&str] = if sore == GroupKind::PublicServants { &["public_wages", "labor_protection"] } else { &["minimum_wage", "labor_protection", "unemployment_benefit"] };
    let op = list.iter().find_map(|k| agenda::raise(ctx.data, co, k, 0.08))?;
    let who = w.people.iter().filter(|p| p.country == c && p.active() && p.roles.contains(&Role::UnionLeader)).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| p.id);
    let group = E::Group(c, sore.i() as u8);
    let mut x = Petition::new("strike", group, who, args! {"group" => group, "title" => agenda::title(w, ctx.data, std::slice::from_ref(&op))}).because("call.why.strikes", args! {"n" => (100.0 * co.society.strikes).round()});
    if co.econ.m.inflation > 0.05 { x = x.because("call.why.prices", args! {"n" => (100.0 * co.econ.m.inflation).round()}); }
    x.ops = vec![op];
    Some(x)
}

fn guard(w: &World, c: CountryId) -> Option<Petition> {
    let co = w.country(c);
    let p = &co.politics;
    if co.military.readiness > 0.75 || p.audience.heard("guard", None, w.date.plus(-CALM)) || w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))) { return None; }
    let chief = government::valid(w, c, p.holder(Office::ArmyChief).or(p.holder(Office::Defense)))?;
    let t = &w.person(chief).traits;
    let own = co.military.strength().max(1e-9);
    let (danger, x) = w.neighbours(c).into_iter().filter(|x| w.country(*x).full()).map(|x| {
        let o = w.country(x);
        let ratio = (o.military.strength() / own).min(3.0);
        ((-w.diplomacy.score(c, x) / 100.0 - 0.25).max(0.0) * (0.4 + 0.6 * ratio) * (1.0 + 0.5 * f64::from(o.military.mobilization)), x)
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
    if danger * (0.6 + 0.8 * t.aggression) < 0.25 { return None; }
    let to = E::Country(x);
    let mut out = Petition::new("guard", E::Person(chief), Some(chief), args! {"who" => E::Person(chief), "rival" => to})
        .because("call.why.relations", args! {"from" => to, "n" => w.diplomacy.score(c, x).round()}).because("call.why.ready", args! {"n" => (100.0 * co.military.readiness).round()});
    out.about = Some(to);
    Some(out)
}

fn reporters(w: &World, c: CountryId) -> Option<Petition> {
    let co = w.country(c);
    let p = &co.politics;
    let ours = |x: PersonId| x == p.leader() || w.person(x).office.is_some_and(|o| o != Office::OppositionLeader) && w.person(x).country == c;
    for (m, q) in co.media.iter().enumerate().flat_map(|(m, x)| x.inquiries.iter().map(move |q| (m, q))) {
        if q.killed || q.evidence < 0.7 || q.evidence >= 1.0 || !w.person(q.journalist).active() { continue; }
        let (E::Person(x), Some(n), None) = (q.about, q.secret, q.op) else { continue };
        let Some(s) = w.person(x).secrets.get(n as usize).filter(|s| !s.public && s.severity > 0.2) else { continue };
        let j = E::Person(q.journalist);
        if !ours(x) || p.audience.list.iter().any(|y| y.kind == "press" && y.about == Some(q.about) && y.number == n as u32) { continue; }
        let mut out = Petition::new("press", j, Some(q.journalist), args! {"who" => j, "about" => q.about, "media" => E::Media(c, m as u8), "secret" => format!("#secret.{}", s.key)})
            .because("call.why.evidence", args! {"n" => (100.0 * q.evidence).round()});
        out.about = Some(q.about);
        out.number = n as u32;
        return Some(out);
    }
    None
}

fn story<'a>(co: &'a mut Country, p: &Petition) -> Option<&'a mut Inquiry> { co.media.iter_mut().flat_map(|m| m.inquiries.iter_mut()).find(|q| Some(q.about) == p.about && q.secret == Some(p.number as u16) && !q.killed) }
pub fn story_in<'a>(co: &'a Country, p: &Petition) -> Option<(&'a MediaOutlet, &'a Inquiry)> { co.media.iter().flat_map(|m| m.inquiries.iter().map(move |q| (m, q))).find(|(_, q)| Some(q.about) == p.about && q.secret == Some(p.number as u16) && !q.killed) }

fn stands(w: &World, ctx: &Ctx, c: CountryId, x: &Petition) -> bool {
    let co = w.country(c);
    let p = &co.politics;
    match (x.kind.as_str(), x.by) {
        ("coalition", E::Party(_, i)) => p.governing(i) && p.parties.get(i as usize).is_some_and(|q| q.live()) && !x.ops.iter().all(|o| parliament::in_force(co, ctx.data, o)),
        ("money", _) => p.delivery.list.iter().any(|r| r.law.0 == x.number && r.done < 0.9) && x.who.is_some_and(|h| p.offices.iter().any(|o| o.1 == h)),
        ("resign", _) => x.who.is_some_and(|h| p.offices.iter().any(|o| o.1 == h) && w.person(h).active()),
        ("congress", E::Party(_, i)) => government::lead(p) == Some(i) && x.who.is_some_and(|h| w.person(h).party == Some(i) && w.person(h).active()),
        ("strike", _) => co.society.strikes > 0.025,
        ("press", _) => story_in(co, x).is_some(),
        ("motion", _) => p.tenure.motion.is_some(),
        ("enter", E::Party(_, i)) => p.forming.is_none() && !p.governing(i) && p.coalition_seats() < government::majority(p),
        ("join" | "lost", _) => false,
        ("front", _) => w.warfare.sector(x.number).is_some_and(|s| w.wars[s.war as usize].until.is_none()),
        _ => true,
    }
}

pub fn odds(w: &World, c: CountryId, x: &Petition, led: bool) -> f64 {
    let p = &w.country(c).politics;
    let Some(q) = government::lead(p).and_then(|l| p.parties.get(l as usize)) else { return 0.5 };
    let (a, b) = (government::valid(w, c, Some(p.leader())).map_or(0.4, |l| w.person(l).influence), x.who.map_or(0.4, |h| w.person(h).influence));
    let slump = ((q.vote - q.polls) / q.vote.max(0.02)).clamp(0.0, 1.0);
    let v = 1.6 * (0.42 - x.amount) + 1.2 * (p.approval - 0.42) + 0.8 * (a - b) - 0.9 * slump + 0.6 * (q.cohesion - 0.75) + if led { 0.3 } else { -0.15 };
    1.0 / (1.0 + (-2.0 * v).exp())
}
pub fn persuade(w: &World, c: CountryId, x: &Petition) -> f64 {
    let l = government::valid(w, c, Some(w.country(c).politics.leader())).map(|l| w.person(l));
    let charm = l.map_or(0.45, |l| 0.4 * l.influence + 0.35 * l.traits.empathy + 0.25 * l.traits.cunning);
    x.who.map_or(0.5, |h| (0.45 + 0.6 * charm + 0.25 * w.person(h).traits.loyalty - 0.9 * sour(w, c, h)).clamp(0.05, 0.95))
}
fn hush(w: &World, c: CountryId, x: &Petition) -> f64 {
    let Some((m, _)) = story_in(w.country(c), x) else { return 0.0 };
    let t = x.who.map_or(0.5, |j| w.person(j).traits.integrity);
    let kind = x.who.map_or(0.0, |j| w.person(j).opinion_of(E::Country(c)));
    (0.75 - 0.5 * t - 0.5 * m.independence + 0.3 * kind).clamp(0.02, 0.9)
}

pub fn replies(w: &World, ctx: &Ctx, c: CountryId, x: &Petition) -> Vec<Answer> {
    let co = w.country(c);
    let p = &co.politics;
    let to = |id: &str, key: &str, v: &[(&str, f64)]| Answer::new(id, &format!("reply.{}.{key}", x.kind), "politics.hear", json!({"petition": x.id, "reply": id})).worth(v);
    let taste = || if x.ops.is_empty() { 0.0 } else { parliament::ideology(w, ctx.data, c, &x.ops, &government::lead_views(p), government::lead(p)) };
    let cost = laws_cost(co, ctx.data, &x.ops);
    match x.kind.as_str() {
        "coalition" => {
            let i = if let E::Party(_, i) = x.by { i } else { 0 };
            let q = &p.parties[i as usize];
            let need = government::majority(p);
            let risk = (0.45 - q.relation).clamp(0.0, 1.0) * if p.coalition_seats() >= need && p.coalition_seats() - q.seats < need { 1.0 } else { 0.3 };
            vec![to("yes", "yes", &[("power", 0.7 * risk), ("stability", 0.4 * risk), ("ideology", taste()), ("wealth", -4.0 * cost.max(0.0))]), to("part", "part", &[("power", 0.3 * risk), ("stability", 0.2 * risk)]), to("no", "no", &[("power", -0.45 * risk), ("stability", -0.3 * risk)])]
        }
        "motion" => {
            let Some(m) = &p.tenure.motion else { return vec![] };
            let next = (!m.next.is_empty()).then_some(m.next.as_slice());
            let t = crate::tenure::tally(w, ctx.data, c, m.kind, next);
            let bad = f64::from(t.falls);
            let mut v = vec![to("stand", "stand", &[("power", 0.1 - 0.7 * bad), ("survival", 0.05 - 0.5 * bad), ("stability", -0.2 * bad)])];
            if let Some((_, ease)) = crate::tenure::persuade(w, ctx.data, c, m.kind, next).filter(|x| x.1 > 0.0) { v.push(to("bargain", "bargain", &[("power", 0.35 * bad * ease), ("survival", 0.3 * bad * ease), ("ideology", -0.08)])); }
            if crate::tenure::dissolves(w, ctx.data, c).is_ok() || t.falls && matches!(crate::tenure::rules(ctx.data, co).dissolve.as_str(), "lost") && next.is_none() { let g = government::lead(p).map_or(0.0, |l| crate::tenure::gain(p, l)); v.push(to("dissolve", "dissolve", &[("power", 0.2 * bad + 1.2 * g - 0.1), ("survival", 0.1 * bad + 0.6 * g), ("stability", -0.1)])); }
            v.push(to("resign", "resign", &[("power", -0.65), ("survival", -0.45), ("stability", -0.15)]));
            v
        }
        "enter" => vec![to("yes", "yes", &[("stability", 0.3), ("power", 0.1)]), to("no", "no", &[])],
        "money" => {
            let share = x.amount / co.econ.m.gdp.max(1e-9);
            let weight = p.delivery.list.iter().find(|r| r.law.0 == x.number).map_or(0.3, |r| r.weight);
            let mut v = vec![to("yes", "yes", &[("ideology", 0.25 * weight), ("survival", 0.2 * weight), ("wealth", -40.0 * share * (1.0 + 4.0 * strain(co)))])];
            if !p.delivery.list.iter().any(|r| r.law.0 == x.number && r.priority) { v.push(to("part", "part", &[("ideology", 0.12 * weight)])); }
            v.push(to("no", "no", &[("survival", -0.03)]));
            v
        }
        "resign" => {
            let able = x.who.and_then(|h| p.offices.iter().find(|o| o.1 == h).map(|o| w.first_impression(Viewer { country: Some(c), omniscient: false }, h, o.0))).unwrap_or(0.5);
            let win = persuade(w, c, x);
            vec![to("part", "part", &[("stability", 0.3 * able * win), ("power", 0.1 * win)]), to("yes", "yes", &[("power", 0.12 * (1.0 - able)), ("stability", -0.08)])]
        }
        "congress" => {
            let far = x.who.map_or(0.0, |h| view_distance(&w.person(h).views, &government::lead_views(p)));
            let win = odds(w, c, x, true);
            vec![to("yes", "yes", &[("power", 0.25), ("survival", 0.1), ("ideology", -1.2 * far)]), to("part", "part", &[("power", 0.15), ("stability", 0.05)]), to("no", "no", &[("power", 0.7 * (win - 0.5)), ("ideology", 0.3 * win * far)])]
        }
        "strike" => {
            let heat = co.society.strikes;
            vec![to("yes", "yes", &[("stability", 0.8 * heat), ("survival", 0.4 * heat), ("ideology", taste()), ("wealth", -4.0 * cost.max(0.0) * (1.0 + 3.0 * strain(co)))]), to("part", "part", &[("stability", 0.35 * heat), ("survival", 0.15 * heat), ("ideology", 0.5 * taste()), ("wealth", -2.0 * cost.max(0.0) * (1.0 + 3.0 * strain(co)))]), to("no", "no", &[("stability", -0.3 * heat), ("power", 0.1)])]
        }
        "guard" => {
            let t = x.about.and_then(|e| if let E::Country(r) = e { Some((-w.diplomacy.score(c, r) / 100.0).max(0.0)) } else { None }).unwrap_or(0.3);
            vec![to("yes", "yes", &[("security", 0.4 * t), ("prestige", 0.05), ("wealth", -0.03)]), to("no", "no", &[("security", -0.1 * t), ("stability", 0.08)])]
        }
        "front" => vec![to("yes", "yes", &[("power", 0.3), ("security", 0.2)]), to("no", "no", &[("survival", 0.1)])],
        "press" => {
            let sev = x.about.and_then(|e| if let E::Person(y) = e { w.person(y).secrets.get(x.number as usize).map(|s| s.severity) } else { None }).unwrap_or(0.3);
            let q = story_in(co, x).map_or(0.5, |(m, _)| m.quality);
            let free = co.policy(ctx.data.policy("press_freedom"));
            let t = government::valid(w, c, Some(p.leader())).map(|l| w.person(l).traits).unwrap_or_default();
            let mut v = vec![to("yes", "yes", &[("survival", 0.12 * sev), ("prestige", 0.4 * (t.integrity - 0.6))]), to("no", "no", &[("survival", 0.3 * sev * (0.9 - q)), ("prestige", 0.3 * (t.cunning - 0.5))]), to("hold", "hold", &[("survival", 0.6 * sev * hush(w, c, x) - 0.35 * sev * free), ("power", 0.05 * (1.0 - free) + 0.1 * (t.aggression - 0.5))])];
            if x.about != Some(E::Person(p.leader())) { v.push(to("part", "part", &[("survival", 0.2 * (sev - 0.4)), ("stability", -0.06)])); }
            v
        }
        _ => vec![],
    }
}
fn laws_cost(co: &Country, data: &GameData, ops: &[LawOp]) -> f64 { if ops.is_empty() { 0.0 } else { crate::laws::fiscal(co, data, ops) } }
fn strain(co: &Country) -> f64 { let m = &co.econ.m; (((m.spending - m.revenue) / m.gdp.max(1.0) - 0.03).max(0.0) * 10.0 + (m.debt / m.gdp.max(1.0) - 0.9).max(0.0) * 0.6).min(1.0) }

fn deed(w: &World, c: CountryId, x: &Petition, reply: &str) -> Option<(&'static str, Value)> {
    let gdp = w.country(c).econ.m.gdp.max(1e-9);
    match (x.kind.as_str(), reply) {
        ("money", "yes") => Some(("politics.rollout_money", json!({"law": x.number, "budget": (x.amount / gdp).clamp(1e-5, 0.005)}))),
        ("money", "part") => Some(("politics.expedite", json!({"law": x.number, "on": true}))),
        ("guard", "yes") => Some(("nations.exercise", json!({"country": x.about, "share": 0.0004}))),
        ("front", "yes") => Some(("military.sector", json!({"sector": x.number, "posture": "attack"}))),
        ("press", "part") => { let E::Person(y) = x.about? else { return None }; let o = w.country(c).politics.offices.iter().find(|o| o.1 == y)?.0; Some(("politics.dismiss", json!({"office": o.id()}))) }
        _ => None,
    }
}
fn price(w: &World, ctx: &Ctx, c: CountryId, x: &Petition, reply: &str) -> f64 {
    let co = w.country(c);
    let bill = || 0.5 * agenda::bill_cost(co, ctx.data, &x.ops);
    match (x.kind.as_str(), reply) {
        ("coalition" | "strike", "yes") => bill().round(),
        ("strike", "part") => (0.7 * bill()).round(),
        ("coalition", "part") => 6.0, ("motion", "bargain") => crate::tenure::book(ctx.data).w.bargain, ("motion", "dissolve") => 12.0, ("resign", "part") => 8.0, ("congress", "part") => 7.0, ("congress", "no") => 4.0, ("press", "hold") => 5.0,
        _ => 0.0,
    }
}

fn find<'a>(w: &'a World, cmd: &Command) -> Result<&'a Petition, String> { let id = cmd.num("petition")? as u32; w.country(cmd.actor).politics.audience.open().find(|p| p.id == id).ok_or("this matter is already closed".into()) }
fn run(ctx: &Ctx, action: &str) -> Result<usize, String> { ctx.systems.iter().position(|s| action.split('.').next() == Some(s.id())).ok_or(format!("unknown action {action}")) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let x = find(w, cmd)?;
    let how = cmd.str("reply")?;
    if !replies(w, ctx, c, x).iter().any(|r| r.id == how) { return Err("there is no such answer to this matter".into()); }
    let mut p = match deed(w, c, x, how) { Some((a, v)) => ctx.systems[run(ctx, a)?].preview(w, ctx, &Command::new(c, cmd.source, a, v))?, None => Preview::default() };
    p.cost.capital += price(w, ctx, c, x, how);
    let mut side = |good: f64, who: E| { let k = format!("why.hear.{}_{how}", x.kind); if good > 0.0 { p.winners.push((who, good, k)); } else { p.losers.push((who, good, k)); } };
    match (x.kind.as_str(), how) {
        ("coalition", "yes") => { side(0.4, x.by); for e in ctx.exposure(w, c, &x.ops).into_iter().filter(|e| e.target != x.by && e.magnitude.abs() > 0.05).take(6) { if e.magnitude > 0.0 { p.winners.push((e.target, e.magnitude, e.key)); } else { p.losers.push((e.target, e.magnitude, e.key)); } } }
        ("strike", "yes" | "part") => for e in ctx.exposure(w, c, &x.ops).into_iter().filter(|e| e.magnitude.abs() > 0.05).take(6) { if e.magnitude > 0.0 { p.winners.push((e.target, e.magnitude, e.key)); } else { p.losers.push((e.target, e.magnitude, e.key)); } },
        ("coalition", "part") => { side(0.1, x.by); p.warnings.push("warn.politics.promise_recorded".into()); }
        ("coalition" | "strike", "no") => { side(-0.3, x.by); if x.kind == "coalition" && walks(w, ctx, c, x) { p.warnings.push("warn.politics.partner_leaves".into()); } }
        ("motion", "bargain") => if let Some(m) = &w.country(c).politics.tenure.motion { if let Some((i, ease)) = crate::tenure::persuade(w, ctx.data, c, m.kind, (!m.next.is_empty()).then_some(m.next.as_slice())) { side(ease.max(0.05), E::Party(c, i)); } },
        ("money" | "guard" | "front", "no") => side(-0.2, x.by),
        ("resign", "part") => { side(0.3, x.by); p.success = Some(persuade(w, c, x)); }
        ("congress", _) => { if let Some(h) = x.who { side(match how { "yes" => 0.5, "part" => 0.2, _ => -0.3 }, E::Person(h)); } if how == "no" { p.success = Some(odds(w, c, x, true)); p.warnings.push("warn.congress".into()); } }
        ("press", "hold") => { p.success = Some(hush(w, c, x)); p.warnings.push("warn.hush".into()); }
        ("press", "no") => p.warnings.push("warn.lie".into()),
        _ => {}
    }
    Ok(p)
}

pub fn tabled(w: &World, data: &GameData, c: CountryId, petition: u32, reply: &str) -> Vec<LawOp> {
    let Some(x) = w.country(c).politics.audience.open().find(|p| p.id == petition) else { return vec![] };
    match (x.kind.as_str(), reply) { ("coalition" | "strike", "yes") => x.ops.clone(), ("strike", "part") => half(w.country(c), data, &x.ops), _ => vec![] }
}
fn table(w: &mut World, ctx: &Ctx, c: CountryId, ops: &[LawOp], to: Option<u8>) {
    let title = agenda::title(w, ctx.data, ops);
    let now = w.date;
    if !crate::once::pending(w.country(c), ctx.data, ops) { parliament::introduce(w, ctx.data, c, title, String::new(), ops.to_vec(), vec![], E::Country(c), 1.0, false); }
    w.country_mut(c).politics.pledges.push(Pledge { to, who: None, what: PledgeKind::Law { ops: ops.to_vec() }, made: now, due: now.plus(12), kept: None });
}
fn half(co: &Country, data: &GameData, ops: &[LawOp]) -> Vec<LawOp> {
    ops.iter().map(|o| match o { LawOp::SetPolicy { policy, value } => { let old = data.find_policy(policy).map_or(*value, |p| co.enacted(data, p)); LawOp::SetPolicy { policy: policy.clone(), value: crate::laws::round(0.5 * (old + value), 4) } } o => o.clone() }).collect()
}
pub fn walks(w: &World, ctx: &Ctx, c: CountryId, x: &Petition) -> bool { let E::Party(_, i) = x.by else { return false }; x.amount > 0.0 && w.country(c).politics.governing(i) && crate::tenure::case(w, ctx.data, c, i, None).value > 0.0 }
fn bargain(w: &mut World, ctx: &Ctx, c: CountryId) {
    let Some(m) = w.country(c).politics.tenure.motion.clone() else { return };
    let next = (!m.next.is_empty()).then_some(m.next.as_slice());
    let Some((i, _)) = crate::tenure::persuade(w, ctx.data, c, m.kind, next) else { return };
    let k = &crate::tenure::book(ctx.data).w;
    let me = E::Party(c, i);
    let inside = w.country(c).politics.governing(i);
    let wish = crate::tenure::wish(w, ctx.data, c, i);
    let now = w.date;
    let p = &mut w.country_mut(c).politics;
    let a = p.tenure.accords.entry(i).or_insert(0.0);
    *a = (*a - k.deal / k.accord).max(-1.0);
    let spare = p.portfolio.iter().find(|o| Some(o.1) == government::lead(p) && Office::CABINET[4..].contains(&o.0)).map(|o| o.0);
    let price = match (inside, spare, wish) {
        (true, Some(o), _) => {
            for x in p.portfolio.iter_mut().filter(|x| x.0 == o) { x.1 = i; }
            if let Some(h) = p.holder(o) { p.offices.retain(|x| x.0 != o); if h.i() < w.people.len() { w.person_mut(h).office = None; } }
            government::staff(w, c);
            "office"
        }
        (_, _, Some(ops)) => { p.pledges.push(Pledge { to: Some(i), who: None, what: PledgeKind::Law { ops }, made: now, due: now.plus(k.promise_months), kept: None }); "law" }
        _ => return,
    };
    let f = government::weight(w.country(c));
    w.emit(Event::new("politics.motion_deal", 36.0 * f).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "price" => format!("#politics.price.{price}")}));
}
pub fn cooled(how: &str) -> f64 { if how == "no" { -0.12 } else { -0.16 } }
pub fn spread(strikes: f64, how: &str) -> f64 { (strikes * match how { "yes" => 0.4, "part" => 0.65, "no" => 1.1, _ => 1.05 }).min(1.0) }
fn workers(co: &mut Country, shock: f64, rage: f64) { for r in &mut co.regions { for k in WORKERS { let g = &mut r.groups[k.i()]; g.shock = (g.shock + shock).clamp(-0.6, 0.4); g.radicalism = (g.radicalism + rage).clamp(0.0, 1.0); } } }

fn settle(w: &mut World, ctx: &Ctx, c: CountryId, x: &Petition, how: &str, source: Source) -> Result<(), String> {
    if let Some((a, v)) = deed(w, c, x, how) { ctx.systems[run(ctx, a)?].apply(w, ctx, &Command::new(c, source, a, v))?; }
    let k = government::weight(w.country(c));
    let home = E::Country(c);
    let mut news: Option<(&str, f64)> = None;
    match (x.kind.as_str(), how) {
        ("motion", "bargain") => bargain(w, ctx, c),
        ("motion", "dissolve") => {
            if crate::tenure::rules(ctx.data, w.country(c)).dissolve == "lost" && w.country(c).politics.forming.is_none() { if let Some(m) = w.country(c).politics.tenure.motion.clone() { crate::tenure::resolve(w, ctx, c, &Motion { kind: MotionKind::Trust, ..m }); } }
            crate::tenure::call_vote(w, c, 2);
            let leader = government::leader_name(w, c);
            w.emit(Event::new("politics.early_election", 58.0 * k).country(c).args(args! {"country" => home, "leader" => leader}));
        }
        ("motion", "resign") => { w.country_mut(c).politics.tenure.motion = None; government::fall(w, c, "no_confidence", None); }
        ("motion", _) => {}
        ("enter", "yes") => if let E::Party(_, i) = x.by { crate::tenure::enter(w, c, i); },
        ("enter", _) => if let E::Party(_, i) = x.by { nudge(&mut w.country_mut(c).politics, i, -0.05); },
        ("coalition", _) => {
            let E::Party(_, i) = x.by else { return Ok(()) };
            match how {
                "yes" => { table(w, ctx, c, &x.ops, Some(i)); nudge(&mut w.country_mut(c).politics, i, 0.12); }
                "part" => {
                    nudge(&mut w.country_mut(c).politics, i, 0.05);
                    let ops = half(w.country(c), ctx.data, &x.ops);
                    let (now, months) = (w.date, crate::tenure::book(ctx.data).w.promise_months);
                    let ops = if ops.iter().all(|o| parliament::in_force(w.country(c), ctx.data, o)) { x.ops.clone() } else { ops };
                    if !ops.iter().all(|o| parliament::in_force(w.country(c), ctx.data, o)) { w.country_mut(c).politics.pledges.push(Pledge { to: Some(i), who: None, what: PledgeKind::Law { ops }, made: now, due: now.plus(months), kept: None }); }
                }
                _ => nudge(&mut w.country_mut(c).politics, i, cooled(how)),
            }
            if !matches!(how, "yes" | "part") && walks(w, ctx, c, x) { let top = crate::tenure::case(w, ctx.data, c, i, None).top(); crate::tenure::leave(w, c, i, top); }
            news = Some((match how { "yes" => "politics.partner_heard", "part" => "politics.partner_soothed", _ => "politics.partner_refused" }, 34.0));
        }
        ("money" | "guard" | "front", _) => if let Some(h) = x.who { feels(w, h, c, match how { "yes" => 0.12, "part" => 0.06, "no" => -0.1, _ => -0.14 }, if matches!(how, "yes" | "part") { "memory.heard" } else { "memory.not_heard" }); },
        ("resign", "part") if ctx.rng("politics.stay", (c.0 as u64) << 32 | x.id as u64).chance(persuade(w, c, x)) => if let Some(h) = x.who { feels(w, h, c, 0.3, "memory.heard"); let l = w.country(c).politics.leader(); let m = Memory::new(w.date, E::Person(l), 0.3, "memory.heard"); w.person_mut(h).memories.push(m); },
        ("resign", _) => {
            let o = x.who.and_then(|h| w.country(c).politics.offices.iter().find(|o| o.1 == h).map(|o| o.0));
            if let Some(o) = o { government::step_down(w, c, o); }
            let b = &mut w.country_mut(c).politics;
            pressed(b, 0.04);
            news = Some(("politics.minister_left", 42.0));
        }
        ("congress", "part") => { if let E::Party(_, l) = x.by { let q = &mut w.country_mut(c).politics.parties[l as usize]; q.rift = (q.rift - 0.35).max(0.0); } if let Some(h) = x.who { feels(w, h, c, 0.15, "memory.heard"); } news = Some(("politics.motion_settled", 30.0)); }
        ("congress", _) => {
            let E::Party(_, l) = x.by else { return Ok(()) };
            let holds = how != "yes" && ctx.rng("politics.motion", (c.0 as u64) << 32 | x.id as u64).chance(odds(w, c, x, how == "no"));
            let v = x.who.map(|h| w.person(h).views);
            let p = &mut w.country_mut(c).politics;
            let q = &mut p.parties[l as usize];
            q.rift = (q.rift - if holds { 0.25 } else { 0.5 }).max(0.0);
            if !holds { if let Some(v) = v { for (a, b) in q.views.iter_mut().zip(v) { *a += 0.3 * (b - *a); } } }
            if holds { let z = p.anchors.entry("leader_pressure".into()).or_insert(0.0); *z *= 0.5; } else if how != "yes" { pressed(p, 0.35); }
            if let Some(h) = x.who { feels(w, h, c, if holds { -0.15 } else { 0.2 }, if holds { "memory.not_heard" } else { "memory.heard" }); }
            news = Some((if holds { "politics.motion_beaten" } else if how == "yes" { "politics.motion_taken" } else { "politics.motion_lost" }, if holds || how == "yes" { 40.0 } else { 56.0 }));
        }
        ("strike", _) => {
            match how {
                "yes" => table(w, ctx, c, &x.ops, None),
                "part" => { let ops = half(w.country(c), ctx.data, &x.ops); table(w, ctx, c, &ops, None); }
                _ => {}
            }
            let co = w.country_mut(c);
            let (shock, rage) = match how { "yes" => (0.08, -0.015), "part" => (0.04, -0.006), "no" => (-0.03, 0.01), _ => (-0.02, 0.006) };
            co.society.strikes = spread(co.society.strikes, how);
            workers(co, shock, rage);
            news = Some((match how { "yes" => "politics.strikers_heard", "part" => "politics.strikers_half", _ => "politics.strikers_refused" }, 40.0));
        }
        ("press", _) => {
            let Some(E::Person(y)) = x.about else { return Ok(()) };
            let n = x.number as usize;
            match how {
                "yes" => { if let Some(q) = story(w.country_mut(c), x) { q.evidence = q.evidence.max(0.99); } if let Some(s) = w.person_mut(y).secrets.get_mut(n) { s.severity *= 0.75; } }
                "no" => { if let Some(q) = story(w.country_mut(c), x) { q.evidence -= 0.12; } if let Some(s) = w.person_mut(y).secrets.get_mut(n) { s.severity = (s.severity * 1.2).min(1.0); } }
                "part" => { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = (pr.scandal - 0.05).max(0.0); if let Some(s) = w.person_mut(y).secrets.get_mut(n) { s.severity *= 0.85; } }
                "hold" => {
                    let done = ctx.rng("politics.hush", (c.0 as u64) << 32 | x.id as u64).chance(hush(w, c, x));
                    if let Some(q) = story(w.country_mut(c), x) { if done { q.killed = true; } else { q.evidence += 0.15; } }
                    if !done { if let Some(j) = x.who { feels(w, j, c, -0.25, "memory.hushed"); } if let Some(s) = w.person_mut(y).secrets.get_mut(n) { s.severity = (s.severity * 1.1).min(1.0); } news = Some(("politics.hush_failed", 44.0)); }
                }
                _ => {}
            }
        }
        _ => {}
    }
    if let Some((key, weight)) = news {
        let mut a = told(w, ctx.data, c, x);
        a.insert("country".into(), json!(home));
        let mut e = Event::new(key, weight * k).country(c).entity(x.by).args(a);
        if let Some(h) = x.who { e = e.entity(E::Person(h)); }
        w.emit(e);
    }
    let now = w.date;
    if let Some(p) = w.country_mut(c).politics.audience.list.iter_mut().find(|p| p.id == x.id) { p.answer = Some(how.into()); p.closed = Some(now); }
    Ok(())
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let x = find(w, cmd)?.clone();
    let how = cmd.str("reply")?.to_string();
    if !replies(w, ctx, cmd.actor, &x).iter().any(|r| r.id == how) { return Err("there is no such answer to this matter".into()); }
    settle(w, ctx, cmd.actor, &x, &how, cmd.source)?;
    let cause = w.cause(Some(cmd.actor), "cause.politics", args! {"country" => E::Country(cmd.actor)}, false);
    let key = if x.kind == "press" && how == "hold" { if story_in(w.country(cmd.actor), &x).is_some() { "result.politics.hush_failed" } else { "result.politics.hushed" } } else { "result.politics.hear" };
    Ok(Outcome { cause: Some(cause), key: key.into(), args: args! {"answer" => format!("#reply.{}.{how}", x.kind)}, data: Value::Null })
}

pub fn choose(w: &World, ctx: &Ctx, c: CountryId, x: &Petition) -> Option<(String, f64)> {
    let co = w.country(c);
    replies(w, ctx, c, x).into_iter().filter_map(|r| {
        let p = preview(w, ctx, &Command::new(c, Source::Algorithm, "politics.hear", json!({"petition": x.id, "reply": r.id}))).ok()?;
        if p.cost.capital > co.politics.capital { return None; }
        let v: f64 = r.value.iter().map(|(g, v)| co.ai.goals.get(g).copied().unwrap_or(0.4) * v).sum();
        Some((v - 0.006 * p.cost.capital, r.id, p.cost.capital))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).filter(|b| x.kind != "press" || b.0 > 0.02).map(|x| (x.1, x.2))
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId, crowd: &[PersonId], heads: &[Option<PersonId>; 8]) {
    if !w.country(c).full() { return; }
    let now = w.date;
    let open: Vec<Petition> = w.country(c).politics.audience.open().cloned().collect();
    for x in open {
        if !stands(w, ctx, c, &x) { if let Some(p) = w.country_mut(c).politics.audience.list.iter_mut().find(|p| p.id == x.id) { p.closed = Some(now); } continue; }
        if x.due > now { continue; }
        let pick = if w.country(c).played() { None } else { choose(w, ctx, c, &x) };
        let (how, cost) = pick.unwrap_or((SILENCE.into(), 0.0));
        if settle(w, ctx, c, &x, &how, Source::Algorithm).is_ok() { w.country_mut(c).politics.capital -= cost; }
        else if settle(w, ctx, c, &x, SILENCE, Source::Algorithm).is_err() { continue; }
    }
    w.country_mut(c).politics.audience.trim(now);
    let mut list = partners(w, ctx, c);
    list.extend(suitor(w, ctx, c));
    list.extend(short(w, ctx, c, heads));
    list.extend(leaving(w, c));
    list.extend(motion(w, ctx, c, crowd));
    list.extend(delegation(w, ctx, c));
    list.extend(guard(w, c));
    list.extend(reporters(w, c));
    for x in list { call_in(w, ctx, c, x); }
}

fn slump(q: &Party) -> f64 { ((q.vote - q.polls) / q.vote.max(0.02)).clamp(0.0, 1.0) }
fn today(w: &World, c: CountryId, x: &Petition) -> Vec<(String, Args)> {
    let co = w.country(c);
    let p = &co.politics;
    let party = if let E::Party(_, i) = x.by { p.parties.get(i as usize) } else { None };
    let law = || p.delivery.list.iter().find(|r| r.law.0 == x.number);
    let figure = |key: &str| match key {
        "call.why.sour" => party.map(|q| q.relation * 100.0),
        "call.why.pivotal" => party.map(|q| q.seats as f64),
        "call.why.slump" => party.map(|q| 100.0 * slump(q)),
        "call.why.strikes" => Some(100.0 * co.society.strikes),
        "call.why.prices" => Some(100.0 * co.econ.m.inflation),
        "call.why.ready" => Some(100.0 * co.military.readiness),
        "call.why.relations" => if let Some(E::Country(r)) = x.about { Some(w.diplomacy.score(c, r)) } else { None },
        "call.why.evidence" => story_in(co, x).map(|(_, q)| 100.0 * q.evidence),
        "call.why.stuck" => law().map(|r| 100.0 * r.done),
        _ => None,
    };
    x.why.iter().map(|(key, a)| {
        let mut a = a.clone();
        if let Some(n) = figure(key) { a.insert("n".into(), json!(n.round())); }
        if let Some(r) = law().filter(|_| key == "call.why.stuck") { a.insert("months".into(), json!(w.date.months_since(r.since))); }
        (key.clone(), a)
    }).collect()
}

pub fn calls(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let p = &w.country(c).politics;
    p.audience.open().filter(|x| stands(w, ctx, c, x)).map(|x| {
        let mut k = Call::new(format!("ask:{}", x.id), x.class(), &format!("call.ask.{}", x.kind), x.args.clone(), x.made, x.due).from(x.by, x.who).lapses(&format!("lapse.ask.{}", x.kind));
        k.why = today(w, c, x);
        if !x.ops.is_empty() { k = k.law("", &x.ops); }
        k = hangs::on(w, ctx, c, x, k);
        k.replies = replies(w, ctx, c, x);
        k.sole = matches!(x.kind.as_str(), "resign" | "congress" | "press" | "motion");
        k.grave = matches!(x.kind.as_str(), "resign" | "front") || x.kind == "motion" && p.tenure.motion.as_ref().is_some_and(|m| !m.hopeless);
        if matches!(x.kind.as_str(), "motion" | "coalition" | "enter") { k = k.room("cabinet", json!({"tab": "majority"})); }
        if x.kind == "front" { k = k.room("military", json!({"tab": "military_fronts"})); }
        k
    }).collect()
}
