use crate::{agenda::{self, Idea}, elections, government, laws, parliament};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Check { pub policy: String, pub by: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Weights {
    pub spread: f64, pub horizon: f64, pub soon: f64, pub taint: f64, pub scandal: f64, pub rents: f64, pub ambition: f64, pub conscience: f64, pub guards: f64, pub plot: f64, pub package: usize, pub partners: f64,
    pub worth: f64, pub press: f64, pub rivals: f64, pub closed: f64, pub unity: f64,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Book { pub checks: Vec<Check>, pub weights: Weights, pub coup: Coup }
#[derive(Clone, Debug, Deserialize)]
pub struct Coup { pub fog: f64, pub officers: f64, pub units: f64, pub follow: f64, pub firm: f64, pub garrison: f64, pub distance: f64, pub shield: [f64; 2], pub cornered: f64, pub ready: f64, pub despair: f64, pub burst: f64, pub street: f64, pub rally: f64 }
pub fn book(d: &GameData) -> &Book {
    d.table(|d| serde_json::from_value(d.extra("politics/grip.json").expect("missing data/politics/grip.json")).unwrap_or_else(|e| panic!("data/politics/grip.json: {e}")))
}

pub struct Stake { pub value: f64, pub danger: f64, pub parts: Vec<(&'static str, f64)> }
pub fn danger(p: &Politics, k: &Weights, now: Date) -> f64 {
    let Some(l) = government::lead(p) else { return 0.0 };
    let polls = |i: &u8| p.parties.get(*i as usize).map_or(0.0, |q| q.polls);
    let gap = if p.regime.needs_majority() { 0.5 - p.government.coalition.iter().chain(p.tenure.backers.keys()).map(polls).sum::<f64>() }
        else { (0..p.parties.len() as u8).filter(|i| *i != l).map(|i| polls(&i)).fold(0.0, f64::max) - polls(&l) };
    let vote = [p.next_election, p.presidency.as_ref().filter(|_| !p.regime.needs_majority()).map(|x| x.next)].into_iter().flatten().map(|d| d.months_since(now)).filter(|m| *m >= 0).min().unwrap_or(48) as f64;
    (gap / k.spread + 0.5).clamp(0.0, 1.0) * (1.0 - (1.0 - k.soon) * (vote / k.horizon).min(1.0))
}
pub fn stake(w: &World, data: &GameData, c: CountryId) -> Stake {
    let co = w.country(c);
    let p = &co.politics;
    let k = &book(data).weights;
    let Some(l) = government::lead(p).filter(|_| p.regime.democratic() && p.forming.is_none()) else { return Stake { value: 0.0, danger: 0.0, parts: vec![] } };
    let traits = government::valid(w, c, Some(p.leader())).map(|x| w.person(x).traits).unwrap_or_default();
    let v = |x: &str| data.find_policy(x).map_or(0.5, |i| co.policy(i));
    let danger = danger(p, k, w.date);
    let parts = vec![
        ("trial", danger * k.taint * p.parties[l as usize].taint),
        ("scandal", danger * k.scandal * co.services.pressure.scandal),
        ("rents", danger * k.rents * (1.0 - v("anticorruption"))),
        ("ambition", k.ambition * traits.ambition.max(0.0)),
        ("plot", k.plot * p.anchors.get("grip/plot").copied().unwrap_or(0.0)),
        ("conscience", -k.conscience * traits.integrity),
        ("guards", -k.guards * v("judicial_independence") * v("press_freedom")),
    ];
    Stake { value: parts.iter().map(|x| x.1).sum::<f64>().max(0.0), danger, parts }
}
pub fn moved(b: &Book, l: &Law) -> f64 {
    let level = |ops: &[LawOp], id: &str| ops.iter().find_map(|o| match o { LawOp::SetPolicy { policy, value } if policy == id => Some(*value), _ => None });
    b.checks.iter().filter_map(|x| level(&l.ops, &x.policy).zip(level(&l.previous, &x.policy)).map(|(new, old)| (new - old) * x.by.signum())).sum()
}
pub fn chance(w: &World, data: &GameData, c: CountryId) -> Option<f64> {
    let p = &w.country(c).politics;
    let x = idea(w, data, c, &government::lead_views(p), government::lead(p))?;
    Some(parliament::forecast(w, data, c, &x.ops, parliament::Sponsor::GOVERNMENT, &[], &[]).chance(p.seats_total))
}
pub fn erodes(data: &GameData, co: &Country, ops: &[LawOp]) -> f64 {
    let b = book(data);
    laws::changes(co, data, ops).iter().map(|(p, _, _, d)| b.checks.iter().find(|x| x.policy == data.policies[p.i()].id).map_or(0.0, |x| d * x.by.signum())).sum()
}
pub fn idea(w: &World, data: &GameData, c: CountryId, views: &Views, party: Option<u8>) -> Option<Idea> {
    let s = stake(w, data, c);
    if s.value <= 0.0 { return None; }
    let b = book(data);
    let co = w.country(c);
    let n = b.checks.len();
    let (from, many) = if co.full() { (w.date.0 as usize + c.i(), 1) } else { ((w.date.0 as usize + c.i()) / 12 * b.weights.package, b.weights.package) };
    let ops: Vec<LawOp> = (0..many).filter_map(|j| { let x = &b.checks[(from + j) % n]; agenda::step(data, co, data.find_policy(&x.policy)?, x.by) }).collect();
    let policy = laws::changes(co, data, &ops).first()?.0;
    let ideology = parliament::ideology(w, data, c, &ops, views, party);
    Some(Idea { ops, score: s.value, issue: Some("grip".into()), weight: 0.0, ideology, policy })
}

pub fn tilt(co: &Country, data: &GameData) -> f64 {
    let k = &book(data).weights;
    let v = |x: &str| data.find_policy(x).map_or(0.5, |i| co.policy(i));
    elections::room(co, data, 0.0) + k.press * (0.5 - v("press_freedom")).max(0.0) + k.rivals * v("party_restrictions")
}
pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    if let Some(x) = w.country_mut(c).politics.anchors.get_mut("grip/plot") { *x *= 0.92; }
    w.country_mut(c).politics.anchors.insert("grip/street".into(), book(ctx.data).coup.street);
    let co = w.country(c);
    let p = &co.politics;
    if !p.regime.democratic() { if p.anchors.contains_key("grip/start") { w.country_mut(c).politics.anchors.remove("grip/start"); } return; }
    let now = tilt(co, ctx.data);
    let g = &book(ctx.data).coup;
    let v = |x: &str| ctx.data.find_policy(x).map_or(0.5, |i| co.policy(i));
    let shield = g.shield[0] + g.shield[1] * v("judicial_independence") * v("press_freedom");
    w.country_mut(c).politics.anchors.insert("grip/shield".into(), shield);
    let k = &book(ctx.data).weights;
    let start = *w.country_mut(c).politics.anchors.entry("grip/start".into()).or_insert(now);
    if now < k.closed.max(start + 0.5 * k.closed) { return; }
    let co = w.country(c);
    let b = book(ctx.data);
    let steps: Vec<String> = co.politics.laws.iter().rev().filter(|l| !l.repealed && w.date.months_since(l.date) <= 120 && moved(b, l) > 0.0).take(4).map(|l| l.title.clone()).collect();
    if steps.is_empty() { return; }
    let f = government::weight(co);
    let leader = government::leader_name(w, c);
    let home = EntityRef::Country(c);
    let cause = w.cause(Some(c), "cause.grip", args! {"country" => home, "leader" => leader.clone()}, false);
    let title = ctx.data.text(&w.settings.lang, "law.title.grip").to_string();
    w.emit(Event::new("politics.democracy_ends", 86.0 * f).country(c).cause(cause).args(args! {"country" => home, "leader" => leader, "steps" => steps.join("; ")}));
    parliament::enact(w, ctx, c, &title, vec![LawOp::ChangeRegime { regime: Regime::Autocracy }], home, vec![], true, 0.0);
}

pub fn resent(p: &Politics, data: &GameData, voter: u8, candidate: u8) -> f64 {
    if p.regime.democratic() || p.governing(voter) || p.presidency.as_ref().and_then(|x| x.party) != Some(candidate) { return 0.0; }
    book(data).weights.unity * (1.0 - p.parties[voter as usize].relation.max(0.0))
}

pub fn voted_out(w: &mut World, ctx: &Ctx, c: CountryId, winner: Option<u8>) {
    let p = &w.country(c).politics;
    let Some(i) = winner.filter(|i| p.regime == Regime::Autocracy && p.presidency.is_none() && !p.governing(*i)) else { return };
    let rest: u32 = p.parties.iter().enumerate().filter(|(j, _)| !p.governing(*j as u8)).map(|x| x.1.seats).sum();
    if rest < government::majority(p) { return; }
    let q = &p.parties[i as usize];
    let who = (q.leader, q.leader_name.clone());
    let title = ctx.data.text(&w.settings.lang, "law.title.transition").to_string();
    let ops = vec![LawOp::ChangeRegime { regime: Regime::Parliamentary }, LawOp::SetPolicy { policy: "election_fairness".into(), value: 0.6 }];
    let next = p.next_election;
    parliament::enact(w, ctx, c, &title, ops, EntityRef::Country(c), vec![], true, 0.0);
    w.country_mut(c).politics.next_election = next;
    government::change(w, ctx, c, vec![i], Some(who), "election", None);
}
