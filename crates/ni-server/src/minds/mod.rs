mod ahead;
mod bank;
mod cabinet;
pub mod cost;
mod state;
pub mod view;

pub use ahead::Plans;

use ni_core::prelude::*;
use ni_llm::{Answers, Ask, Line, LlmError, Move, Reply, Script, Task};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seat { pub country: CountryId, pub kind: MindKind, pub field: String, pub profile: Option<String> }

pub struct Question { pub seat: Seat, pub actor: EntityRef, pub options: Vec<Candidate>, pub ask: Ask }

pub fn task(k: MindKind) -> Task { match k { MindKind::State => Task::Nation, MindKind::Cabinet => Task::Cabinet, MindKind::Bank => Task::Bank } }

struct Range { played: Vec<CountryId>, near: Vec<bool>, reach: Reach }
impl Range {
    fn new(w: &World, reach: Reach) -> Self {
        let played: Vec<CountryId> = w.countries.iter().filter(|c| c.alive() && c.played()).map(|c| c.id).collect();
        let mut near = vec![false; w.countries.len()];
        if reach == Reach::Neighbours { let all = ni_nations::power::neighbors(w); for p in &played { for x in &all[p.i()] { near[x.i()] = true; } } }
        Range { played, near, reach }
    }
    fn covers(&self, c: &Country) -> bool { !self.played.contains(&c.id) && match self.reach { Reach::None => false, Reach::Powers => c.full(), Reach::Neighbours => self.near[c.id.i()], Reach::All => true } }
}

pub fn seats(e: &Engine, s: &MindSettings, extra: &[CountryId]) -> Vec<Seat> {
    let w = &e.world;
    let range = Range::new(w, s.reach);
    let mut out = vec![];
    for c in w.countries.iter().filter(|c| c.alive()) {
        let profile = match &c.controller { Controller::Llm { profile } => Some(profile.clone()), Controller::Algorithm if extra.contains(&c.id) => Some(String::new()), _ => None };
        if profile.is_some() || c.controller == Controller::Algorithm && s.asks(MindKind::State) && range.covers(c) { out.push(Seat { country: c.id, kind: MindKind::State, field: String::new(), profile }); }
    }
    if s.asks(MindKind::Cabinet) { for c in &range.played { out.extend(cabinet::fields(w, *c).into_iter().map(|f| Seat { country: *c, kind: MindKind::Cabinet, field: f.into(), profile: None })); } }
    if s.asks(MindKind::Bank) { out.extend(bank::seats(w, |c| range.covers(c) || range.played.contains(&c.id)).into_iter().map(|c| Seat { country: c, kind: MindKind::Bank, field: String::new(), profile: None })); }
    out
}

pub fn due(e: &Engine, extra: &[CountryId]) -> Vec<Seat> {
    let (w, s) = (&e.world, &e.world.settings.minds);
    if !s.on && extra.is_empty() && w.countries.iter().all(|c| !matches!(c.controller, Controller::Llm { .. })) { return vec![]; }
    let shift = |x: &Seat| FIELDS.iter().position(|f| f.0 == x.field).unwrap_or(0) as i32;
    seats(e, s, extra).into_iter().filter(|x| (w.date.0 + i32::from(x.country.0) + shift(x)) % s.every(&e.data, x.kind) == 0).collect()
}

pub fn question(e: &Engine, seat: &Seat) -> Option<Question> {
    let (actor, options, request) = match seat.kind { MindKind::State => state::question(e, seat), MindKind::Cabinet => cabinet::question(e, seat), MindKind::Bank => bank::question(e, seat) }?;
    let ask = Ask { task: task(seat.kind), country: e.world.country(seat.country).iso3.clone(), field: seat.field.clone(), date: e.world.date.0, prefer: seat.profile.clone().filter(|p| !p.is_empty()), moves: options.iter().map(|o| (o.action.clone(), o.params.clone())).collect(), request };
    Some(Question { seat: seat.clone(), actor, options, ask })
}

fn holder(e: &Engine, seat: &Seat) -> EntityRef {
    let w = &e.world;
    let person = match seat.kind { MindKind::State => None, MindKind::Cabinet => ni_cabinet::holder(w, seat.country, &seat.field), MindKind::Bank => ni_economy::money::governor(w, seat.country) };
    person.map_or(EntityRef::Country(seat.country), EntityRef::Person)
}

pub fn shown(e: &Engine, me: CountryId, options: &[Candidate]) -> Value {
    let (w, lang) = (&e.world, &e.world.settings.lang);
    json!(options.iter().enumerate().map(|(i, o)| {
        let p = e.preview(&Command::new(me, Source::Llm, &o.action, o.params.clone())).unwrap_or_default();
        let mut v = json!({"option": i, "act": e.data.text(lang, &format!("action.{}", o.action)), "move": w.render(&e.data, lang, &o.key, &o.args), "rules_score": (ni_nations::worth(w.country(me), o) * 100.0).round() / 100.0, "capital": p.cost.capital.round(), "money_m": p.cost.money.round(), "covert": p.cost.covert.round()});
        let ops = ni_cabinet::fields::ops_in(&o.params);
        if !ops.is_empty() { v["changes"] = json!(ni_politics::describe_ops(w, &e.data, lang, &ops)); }
        if let Some(s) = p.success { v["chance"] = json!((s * 100.0).round() / 100.0); }
        v
    }).collect::<Vec<_>>())
}

fn short(s: &str, n: usize) -> String { s.trim().chars().take(n).collect() }

fn read<'a>(q: &'a Question, r: &Reply, rules: &MindRules) -> Result<Vec<(&'a Candidate, String)>, String> {
    let mut seen: Vec<usize> = vec![];
    let mut out = vec![];
    for x in r.json["choices"].as_array().ok_or("no list of choices")? {
        let i = x["option"].as_u64().ok_or("a choice without a number")? as usize;
        let o = q.options.get(i).ok_or(format!("option {i} is not on the list"))?;
        if seen.contains(&i) { continue; }
        if out.len() >= rules.moves[&q.seat.kind] { break; }
        seen.push(i);
        out.push((o, short(x["reason"].as_str().unwrap_or_default(), rules.words)));
    }
    if q.seat.kind == MindKind::Bank && out.is_empty() { return Err("the bank did not name a rate".into()); }
    Ok(out)
}

fn failure(x: &LlmError) -> (Decider, String) {
    match x {
        LlmError::None | LlmError::NoKey => (Decider::Off, x.to_string()),
        LlmError::Budget => (Decider::Budget, x.to_string()),
        LlmError::BadOutput(_) => (Decider::Invalid, x.to_string()),
        LlmError::Http(code, _) => (Decider::Silent, format!("error {code}")),
        LlmError::Network(_) => (Decider::Silent, "network".into()),
        LlmError::Recorded(why, note) => ([Decider::Off, Decider::Budget, Decider::Invalid].into_iter().find(|d| d.id() == why).unwrap_or(Decider::Silent), note.clone()),
        _ => (Decider::Silent, x.to_string()),
    }
}

pub fn settle(e: &mut Engine, q: &Question, got: &Result<Reply, LlmError>) -> Decider {
    let rules = MindRules::of(&e.data);
    let choice = |o: &Candidate, reason: String, refused: Option<String>| Choice { action: o.action.clone(), params: o.params.clone(), key: o.key.clone(), args: o.args.clone(), reason, refused };
    let usual: Vec<Choice> = match q.seat.kind { MindKind::State => state::rules(e, q.seat.country), MindKind::Cabinet => cabinet::rules(e, &q.seat), MindKind::Bank => bank::rules(e, q.seat.country) }.iter().map(|o| choice(o, String::new(), None)).collect();
    let actor = holder(e, &q.seat);
    let mut d = Decision { id: 0, date: e.world.date, country: q.seat.country, actor, kind: q.seat.kind, field: q.seat.field.clone(), by: Decider::Model, note: String::new(), provider: String::new(), line: String::new(), chosen: usual.clone(), rules: usual };
    let picked = match got { Ok(r) => read(q, r, rules).map(|v| (v, r)).map_err(|x| (Decider::Invalid, x)), Err(x) => Err(failure(x)) };
    match picked {
        _ if actor != q.actor => (d.by, d.note) = (Decider::Silent, "the post changed hands".into()),
        Err(x) => (d.by, d.note) = x,
        Ok((picked, r)) => {
            d.provider = r.provider.clone();
            d.line = short(r.json["strategy"].as_str().unwrap_or_default(), rules.words);
            d.chosen = picked.into_iter().map(|(o, why)| {
                let refused = match q.seat.kind { MindKind::State => state::carry(e, q.seat.country, o, &why), MindKind::Cabinet => cabinet::carry(e, &q.seat, o, &why), MindKind::Bank => bank::carry(e, q.seat.country) }.err();
                choice(o, why, refused)
            }).collect();
        }
    }
    let by = d.by;
    e.file(d);
    by
}

pub fn month(e: &mut Engine, a: &dyn Answers, extra: &[CountryId]) -> Vec<CountryId> {
    let all: Vec<(Question, Result<Reply, LlmError>)> = due(e, extra).iter().filter_map(|s| question(e, s)).map(|q| { let got = a.open(q.ask.task).and_then(|()| a.answer(&q.ask)); (q, got) }).collect();
    all.iter().filter_map(|(q, got)| (settle(e, q, got) != Decider::Model && stands_idle(e, &q.seat)).then_some(q.seat.country)).collect()
}
fn stands_idle(e: &Engine, seat: &Seat) -> bool { seat.kind == MindKind::State && matches!(e.world.country(seat.country).controller, Controller::Llm { .. }) }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tape { pub start: i32, pub seed: u64, pub player: String, pub settings: MindSettings, pub states: Vec<String>, pub lines: Vec<Line> }
impl Tape {
    pub fn of(e: &Engine) -> Tape {
        let w = &e.world;
        Tape { start: e.data.start, seed: w.seed, player: w.countries.iter().find(|c| c.played()).map(|c| c.iso3.clone()).unwrap_or_default(), settings: w.settings.minds.clone(), states: w.countries.iter().filter(|c| matches!(c.controller, Controller::Llm { .. })).map(|c| c.iso3.clone()).collect(), lines: w.minds.record.iter().map(|d| line(w, d)).collect() }
    }
    pub fn script(&self) -> Result<Script, String> { Script::new(self.lines.clone()) }
    pub fn apply(&self, e: &mut Engine) -> Result<(), String> {
        for k in &self.states {
            let c = e.data.find_country(k).ok_or(format!("unknown country {k}"))?;
            if !e.world.country(c).played() { let cmd = crate::game::control(&e.data, c, &Controller::Llm { profile: String::new() }); e.execute(cmd)?; }
        }
        adopt(e, &self.settings)
    }
}
fn line(w: &World, d: &Decision) -> Line {
    let model = d.by == Decider::Model;
    let choices = if model { d.chosen.iter().map(|c| Move { action: c.action.clone(), params: c.params.clone(), option: None, reason: c.reason.clone() }).collect() } else { vec![] };
    Line { country: w.country(d.country).iso3.clone(), kind: d.kind.id().into(), field: d.field.clone(), date: d.date.0, provider: d.provider.clone(), strategy: d.line.clone(), choices, failed: if model { String::new() } else { d.by.id().into() }, note: d.note.clone() }
}
pub fn adopt(e: &mut Engine, s: &MindSettings) -> Result<(), String> {
    let who = e.world.country_ids().next().ok_or("choose a country")?;
    e.execute(Command::new(who, Source::Player, "editor.minds", json!({"settings": s}))).map(|_| ())
}
