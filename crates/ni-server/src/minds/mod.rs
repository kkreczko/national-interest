mod about;
mod ahead;
mod bank;
mod cabinet;
mod club;
pub mod cost;
mod firm;
mod person;
pub mod room;
mod state;
pub mod view;

pub use ahead::{Plans, Tally};

use ni_core::prelude::*;
use ni_llm::{Answers, Ask, Line, LlmError, Move, Reply, Request, Script, Task, place};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seat { pub country: CountryId, pub kind: MindKind, pub field: String, pub profile: Option<String> }

pub struct Question { pub seat: Seat, pub actor: EntityRef, pub options: Vec<Candidate>, pub ask: Ask }

pub fn task(k: MindKind) -> Task { match k { MindKind::State => Task::Nation, MindKind::Cabinet => Task::Cabinet, MindKind::Bank => Task::Bank, MindKind::Firm => Task::Firm, MindKind::Club => Task::Club, MindKind::Person => Task::Person } }

const GOVERNOR: &str = "bank";

pub struct Range<'a> { played: Vec<CountryId>, near: Vec<bool>, great: f64, s: &'a MindSettings }
impl<'a> Range<'a> {
    pub fn new(e: &Engine, s: &'a MindSettings) -> Self {
        let w = &e.world;
        let played: Vec<CountryId> = w.countries.iter().filter(|c| c.alive() && c.played()).map(|c| c.id).collect();
        let mut near = vec![false; w.countries.len()];
        { let all = ni_nations::power::neighbors(w); for p in &played { for x in &all[p.i()] { near[x.i()] = true; } } }
        let output: f64 = w.countries.iter().filter(|c| c.alive()).map(share).sum();
        Range { played, near, great: output * MindRules::of(&e.data).pace.great, s }
    }
    fn covers(&self, c: &Country) -> bool { !self.played.contains(&c.id) && match self.s.reach { Reach::None => false, Reach::Named => self.s.states.contains(&c.iso3), Reach::Powers => c.full(), Reach::Neighbours => self.near[c.id.i()], Reach::All => true } }
    pub fn rank(&self, c: &Country) -> Rank {
        if self.played.contains(&c.id) || self.near[c.id.i()] || share(c) >= self.great { Rank::First } else if c.full() || matches!(c.controller, Controller::Llm { .. }) || self.s.reach == Reach::Named && self.s.states.contains(&c.iso3) { Rank::Middle } else { Rank::Last }
    }
}
fn share(c: &Country) -> f64 { c.econ.m.gdp / c.econ.m.fx.max(1e-12) }
pub fn months(e: &Engine, seat: &Seat) -> i32 { let s = &e.world.settings.minds; let usual = s.every(&e.data, seat.kind); if s.pace.is_even() { usual } else { s.stride(&e.data, seat.kind, Range::new(e, s).rank(e.world.country(seat.country))).unwrap_or(usual) } }

pub fn seats(e: &Engine, s: &MindSettings, extra: &[CountryId]) -> Vec<Seat> { seats_on(e, s, extra, e.world.date) }
fn seats_on(e: &Engine, s: &MindSettings, extra: &[CountryId], date: Date) -> Vec<Seat> {
    let w = &e.world;
    let range = Range::new(e, s);
    let mut out = vec![];
    for c in w.countries.iter().filter(|c| c.alive()) {
        let profile = match &c.controller { Controller::Llm { profile } => Some(profile.clone()), Controller::Algorithm if extra.contains(&c.id) => Some(String::new()), _ => None };
        if profile.is_some() || c.controller == Controller::Algorithm && s.asks(MindKind::State) && range.covers(c) { out.push(Seat { country: c.id, kind: MindKind::State, field: String::new(), profile }); }
    }
    let banks = if s.asks(MindKind::Bank) { bank::seats(w, |c| range.covers(c) || range.played.contains(&c.id)) } else { vec![] };
    let joint = |c: CountryId| s.asks(MindKind::Cabinet) && range.played.contains(&c) && cabinet::fields(w, c).contains(&GOVERNOR);
    if s.asks(MindKind::Cabinet) { for c in &range.played { out.extend(cabinet::fields(w, *c).into_iter().filter(|f| *f != GOVERNOR || !banks.contains(c)).map(|f| Seat { country: *c, kind: MindKind::Cabinet, field: f.into(), profile: None })); } }
    out.extend(banks.into_iter().map(|c| Seat { country: c, kind: MindKind::Bank, field: if joint(c) { GOVERNOR.into() } else { String::new() }, profile: None }));
    if s.asks(MindKind::Firm) { out.extend(firm::seats(e, |c| range.covers(c) || range.played.contains(&c.id)).into_iter().map(|f| Seat { country: f.country(), kind: MindKind::Firm, field: EntityRef::Firm(f).to_string(), profile: None })); }
    if s.asks(MindKind::Club) { out.extend(club::seats(e, date, |c| range.covers(c) || range.played.contains(&c.id)).into_iter().map(|(country, field)| Seat { country, kind: MindKind::Club, field, profile: None })); }
    if s.asks(MindKind::Person) { out.extend(person::seats(e, date, |c| range.covers(c) || range.played.contains(&c.id)).into_iter().map(|(country, field)| Seat { country, kind: MindKind::Person, field, profile: None })); }
    out
}

pub fn occasions(e: &Engine, s: &MindSettings, k: MindKind, rank: Rank) -> usize {
    let range = Range::new(e, s);
    let covers = |c: &Country| range.rank(c) == rank && (range.covers(c) || range.played.contains(&c.id));
    if k == MindKind::Club { club::parliaments(e, covers) } else { person::states(e, covers) }
}

pub fn due(e: &Engine, extra: &[CountryId]) -> Vec<Seat> { due_on(e, extra, e.world.date) }
pub fn due_on(e: &Engine, extra: &[CountryId], date: Date) -> Vec<Seat> {
    let (w, s) = (&e.world, &e.world.settings.minds);
    if !s.on && extra.is_empty() && w.countries.iter().all(|c| !matches!(c.controller, Controller::Llm { .. })) { return vec![]; }
    let shift = |x: &Seat| if let Some(f) = firm::of(x) { f.idx() as i32 } else { FIELDS.iter().position(|f| f.0 == x.field).unwrap_or(0) as i32 };
    let range = Range::new(e, s);
    seats_on(e, s, extra, date).into_iter().filter(|x| s.stride(&e.data, x.kind, range.rank(w.country(x.country))).is_some_and(|n| (date.0 + i32::from(x.country.0) + shift(x)) % n == 0)).collect()
}

pub fn question(e: &Engine, seat: &Seat) -> Option<Question> {
    let (actor, options, request) = match seat.kind { MindKind::State => state::question(e, seat), MindKind::Cabinet => cabinet::question(e, seat), MindKind::Bank => bank::question(e, seat), MindKind::Firm => firm::question(e, seat), MindKind::Club => club::question(e, seat), MindKind::Person => person::question(e, seat) }?;
    let ask = Ask { task: task(seat.kind), country: e.world.country(seat.country).iso3.clone(), field: seat.field.clone(), date: e.world.date.0, prefer: seat.profile.clone().filter(|p| !p.is_empty()), small: Range::new(e, &e.world.settings.minds).rank(e.world.country(seat.country)) == Rank::Last, moves: options.iter().map(|o| (o.action.clone(), o.params.clone())).collect(), request };
    Some(Question { seat: seat.clone(), actor, options, ask })
}

pub fn recorded(e: &Engine, lines: &[&Line]) -> Vec<Question> {
    let seats = due(e, &[]);
    let same = |s: &Seat, l: &Line| s.kind.id() == l.kind && e.world.country(s.country).iso3 == l.country && (s.kind == MindKind::Bank || s.field == l.field);
    lines.iter().filter_map(|l| {
        let seat = match seats.iter().find(|s| same(s, l)) { Some(s) => s.clone(), None => Seat { country: e.data.find_country(&l.country)?, kind: MindKind::ALL.into_iter().find(|k| k.id() == l.kind)?, field: l.field.clone(), profile: None } };
        question(e, &seat).or_else(|| {
            let ask = Ask { task: task(seat.kind), country: l.country.clone(), field: l.field.clone(), date: e.world.date.0, prefer: None, small: false, moves: vec![], request: Request { system: String::new(), turns: vec![], schema: None, max_tokens: 0, hard: false } };
            Some(Question { actor: holder(e, &seat), seat, options: vec![], ask })
        })
    }).collect()
}

pub fn recall(q: &mut Question, a: &dyn Answers) {
    for m in a.moves(&q.ask) {
        let (key, args) = (if m.key.is_empty() { format!("action.{}", m.action) } else { m.key.clone() }, serde_json::from_value(m.args.clone()).unwrap_or_default());
        match place(&q.ask, &m) {
            Some(i) if m.key.is_empty() || i as usize >= q.options.len() => {}
            Some(i) => { let o = &mut q.options[i as usize]; (o.key, o.args) = (key, args); }
            None => {
                q.options.push(Candidate { key, action: m.action.clone(), params: m.params.clone(), value: Default::default(), args });
                q.ask.moves.push((m.action, m.params));
            }
        }
    }
}

fn holder(e: &Engine, seat: &Seat) -> EntityRef {
    let w = &e.world;
    if let Some(f) = firm::of(seat) { return firm::actor(w, f); }
    if seat.kind == MindKind::Club { return club::actor(seat); }
    let person = match seat.kind { MindKind::Firm | MindKind::Club => None, MindKind::State => state::leader(w, seat.country), MindKind::Person => person::holder(e, seat), MindKind::Cabinet => ni_cabinet::holder(w, seat.country, &seat.field), MindKind::Bank => ni_economy::money::governor(w, seat.country) };
    person.map_or(EntityRef::Country(seat.country), EntityRef::Person)
}

pub fn shown(e: &Engine, me: CountryId, options: &[Candidate]) -> Value {
    let (w, lang, named) = (&e.world, &e.world.settings.lang, MindRules::of(&e.data).named);
    json!(options.iter().enumerate().map(|(i, o)| {
        let p = e.preview(&Command::new(me, Source::Llm, &o.action, o.params.clone())).unwrap_or_default();
        let round = |x: f64, k: f64| (x * k).round() / k;
        let mut v = json!({"option": i, "act": e.data.text(lang, &format!("action.{}", o.action)), "move": w.render(&e.data, lang, &o.key, &o.args), "rules_score": round(ni_nations::worth(w.country(me), o), 100.0)});
        for (k, x) in [("capital", p.cost.capital), ("covert", p.cost.covert)] { if x.round() != 0.0 { v[k] = json!(x.round()); } }
        if p.cost.money.abs() > 0.0 { let part = round(100.0 * p.cost.money / w.country(me).econ.m.gdp.max(1e-9), 1e3); v["money"] = json!(if part == 0.0 { "under 0.001% of GDP".to_string() } else { format!("{part}% of GDP") }); }
        let ops = ni_cabinet::fields::ops_in(&o.params);
        if !ops.is_empty() { v["changes"] = json!(ni_politics::laws::describe_ops_for(w, &e.data, Some(me), lang, &ops)); }
        let serves: BTreeMap<String, f64> = o.value.iter().filter(|x| x.1.abs() >= 0.005).map(|(k, x)| (e.data.text(lang, &format!("goalname.{k}")).to_string(), round(*x, 100.0))).collect();
        if !serves.is_empty() { v["serves"] = json!(serves); }
        let expected: Vec<Value> = ni_cabinet::effects(w, &e.ctx(), me, &o.params, &p);
        if !expected.is_empty() { v["expected"] = json!(expected); }
        for (k, list) in [("gains", &p.winners), ("loses", &p.losers)] {
            let mut list: Vec<&(EntityRef, f64, String)> = list.iter().collect();
            list.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            if !list.is_empty() { v[k] = json!(list.into_iter().take(named).map(|x| format!("{} ({})", w.name(&e.data, x.0, lang), e.data.text(lang, &x.2))).collect::<Vec<_>>()); }
        }
        if !p.warnings.is_empty() { v["risks"] = json!(p.warnings.iter().take(named).map(|x| e.data.text(lang, x)).collect::<Vec<_>>()); }
        for (k, x) in about::facts(e, me, o) { v[k] = tidy(x); }
        if let Some(s) = p.success { v["chance"] = json!((s * 100.0).round() / 100.0); }
        if let [Some(x), Some(a), Some(b)] = ["press", "price_low", "price_high"].map(|k| p.effects.get(k)) { (v["pressure"], v["price_between"]) = (json!(round(*x, 100.0)), json!([round(*a, 100.0), round(*b, 100.0)])); }
        v
    }).collect::<Vec<_>>())
}

pub fn open(e: &Engine, me: CountryId, list: Vec<Candidate>, kept: f64, most: usize) -> Vec<Candidate> {
    let c = e.world.country(me);
    let (capital, covert) = (c.politics.capital - kept, c.services.points);
    list.into_iter().filter(|o| e.preview(&Command::new(me, Source::Llm, &o.action, o.params.clone())).is_ok_and(|p| (p.cost.capital <= 0.0 || p.cost.capital <= capital) && (p.cost.covert <= 0.0 || p.cost.covert <= covert))).take(most).collect()
}
pub fn tidy(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => json!(n.as_f64().map(|x| if x.abs() < 100.0 { (x * 1e4).round() / 1e4 } else { x.round() })),
        Value::Array(a) => Value::Array(a.into_iter().map(tidy).collect()),
        Value::Object(o) => Value::Object(o.into_iter().filter(|x| !x.1.is_null()).map(|(k, x)| (k, tidy(x))).collect()),
        v => v,
    }
}

pub fn past(e: &Engine, seat: &Seat) -> Value {
    let (w, lang) = (&e.world, &e.world.settings.lang);
    let open = matches!(seat.kind, MindKind::Firm | MindKind::Club);
    json!(w.minds.record.iter().rev().filter(|d| d.by == Decider::Model && d.kind == seat.kind && d.country == seat.country && d.field == seat.field).take(MindRules::of(&e.data).news.past).map(|d| json!({
        "date": format!("{}-{:02}", d.date.year(), d.date.month()), "line": d.line,
        "moves": d.chosen.iter().map(|o| w.render(&e.data, lang, &o.key, &o.args) + if o.refused.is_some() { " (did not come about)" } else { "" }).collect::<Vec<_>>(),
        "what_came_of_it": about::outcome(e, seat.country, open, d.id),
    })).collect::<Vec<_>>())
}

fn short(s: &str, n: usize) -> String {
    let s = s.trim();
    let Some((end, _)) = s.char_indices().nth(n) else { return s.into() };
    let cut = &s[..end];
    match cut.rfind(['.', '!', '?']) {
        Some(i) if 2 * i > end => cut[..=i].into(),
        _ => format!("{}…", cut.rsplit_once(' ').map_or(cut, |c| c.0).trim_end_matches([',', ';', ':', ' '])),
    }
}

fn read<'a>(q: &'a Question, r: &Reply, rules: &MindRules) -> Result<Vec<(&'a Candidate, String)>, String> {
    let mut seen: Vec<usize> = vec![];
    let mut out = vec![];
    for x in r.json["choices"].as_array().ok_or("no list of choices")? {
        let i = x["option"].as_u64().ok_or("a choice without a number")? as usize;
        let o = q.options.get(i).ok_or(format!("option {i} is not on the list"))?;
        let group = |o: &Candidate| if q.seat.kind != MindKind::Bank || bank::names_rate(&o.action) { q.seat.kind } else { MindKind::Cabinet };
        if seen.contains(&i) || q.seat.kind == MindKind::Firm && out.iter().any(|x: &(&Candidate, String)| x.0.action == o.action) || out.iter().filter(|x: &&(&Candidate, String)| group(x.0) == group(o)).count() >= if q.seat.kind == MindKind::Person { person::most(&q.seat.field, rules) } else { rules.moves[&group(o)] } { continue; }
        seen.push(i);
        out.push((o, short(x["reason"].as_str().unwrap_or_default(), rules.words)));
    }
    if q.seat.kind == MindKind::Bank && !out.iter().any(|x| bank::names_rate(&x.0.action)) { return Err("the bank did not name a rate".into()); }
    if q.seat.kind == MindKind::Club && out.is_empty() { return Err("the club did not name a line".into()); }
    if q.seat.kind == MindKind::Person { return person::pick(&q.seat.field, out); }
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
    let usual: Vec<Choice> = match q.seat.kind { MindKind::State => state::rules(e, q.seat.country), MindKind::Cabinet => cabinet::rules(e, &q.seat), MindKind::Bank => bank::rules(e, &q.seat), MindKind::Firm => firm::rules(e, &q.seat), MindKind::Club => club::rules(e, &q.seat), MindKind::Person => person::rules(e, &q.seat) }.iter().map(|o| choice(o, String::new(), None)).collect();
    let actor = holder(e, &q.seat);
    let mut d = Decision { id: 0, date: e.world.date, country: q.seat.country, actor, kind: q.seat.kind, field: q.seat.field.clone(), by: Decider::Model, note: String::new(), provider: String::new(), line: String::new(), chosen: usual.clone(), rules: usual, hold: Some(months(e, &q.seat)).filter(|n| *n != e.world.settings.minds.every(&e.data, q.seat.kind)) };
    let picked = match got { Ok(r) => read(q, r, rules).map(|v| (v, r)).map_err(|x| (Decider::Invalid, x)), Err(x) => Err(failure(x)) };
    match picked {
        _ if actor != q.actor => (d.by, d.note) = (Decider::Silent, "the post changed hands".into()),
        Err(x) => (d.by, d.note) = x,
        Ok((picked, r)) => {
            d.provider = r.provider.clone();
            d.line = short(r.json["strategy"].as_str().unwrap_or_default(), rules.words);
            d.chosen = picked.into_iter().map(|(o, why)| {
                let refused = match q.seat.kind { MindKind::State => state::carry(e, q.seat.country, o, &why), MindKind::Cabinet => cabinet::carry(e, &q.seat, o, &why), MindKind::Bank => bank::carry(e, &q.seat, o, &why), MindKind::Firm => firm::check(e, &q.seat, o), MindKind::Club => club::check(e, &q.seat, o), MindKind::Person => person::carry(e, &q.seat, o, &why) }.err();
                choice(o, why, refused)
            }).collect();
        }
    }
    let by = d.by;
    e.file(d);
    by
}

pub fn month(e: &mut Engine, a: &dyn Answers, extra: &[CountryId]) {
    let asked: Vec<Question> = match a.dated(e.world.date.0) { Some(lines) => recorded(e, &lines), None => due(e, extra).iter().filter_map(|s| question(e, s)).collect() };
    let all: Vec<(Question, Result<Reply, LlmError>)> = asked.into_iter().map(|mut q| { recall(&mut q, a); let got = a.open(q.ask.task).and_then(|()| a.answer(&q.ask)); (q, got) }).collect();
    for (q, got) in &all { settle(e, q, got); }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn { Settings(MindSettings), Model(String), Rules(String) }
fn turns(e: &Engine) -> impl Iterator<Item = (Date, Turn)> + '_ {
    e.log.iter().filter_map(|(date, cmd)| Some((*date, match cmd.action.as_str() {
        "editor.minds" => Turn::Settings(serde_json::from_value(cmd.params["settings"].clone()).ok()?),
        "editor.control" => {
            let state = e.data.countries[cmd.country(&e.data, "country").ok()?.i()].iso3.clone();
            match serde_json::from_value(cmd.params["controller"].clone()).ok()? { Controller::Llm { .. } => Turn::Model(state), Controller::Algorithm => Turn::Rules(state), Controller::Player { .. } => return None }
        }
        _ => return None,
    })))
}
fn hand(e: &mut Engine, state: &str, to: Controller) -> Result<(), String> {
    let c = e.data.find_country(state).ok_or(format!("unknown country {state}"))?;
    if e.world.country(c).played() { return Ok(()); }
    let cmd = crate::game::control(&e.data, c, &to);
    e.execute(cmd).map(|_| ())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tape { pub start: i32, pub seed: u64, pub player: String, pub settings: MindSettings, pub states: Vec<String>, #[serde(skip_serializing_if = "Vec::is_empty")] pub changes: Vec<(i32, Turn)>, pub lines: Vec<Line> }
impl Tape {
    pub fn of(e: &Engine) -> Tape {
        let w = &e.world;
        let mut t = Tape { start: e.data.start, seed: w.seed, player: w.countries.iter().find(|c| c.played()).map(|c| c.iso3.clone()).unwrap_or_default(), lines: w.minds.record.iter().map(|d| line(w, d)).collect(), ..Default::default() };
        for (date, x) in turns(e) {
            if date > w.settings.start { t.changes.push((date.0, x)); continue; }
            match x { Turn::Settings(s) => t.settings = s, Turn::Model(k) => { t.states.retain(|x| *x != k); t.states.push(k); } Turn::Rules(k) => t.states.retain(|x| *x != k) }
        }
        t
    }
    pub fn script(&self) -> Result<Script, String> { Script::new(self.lines.clone()) }
    pub fn apply(&self, e: &mut Engine) -> Result<(), String> {
        for k in &self.states { hand(e, k, Controller::Llm { profile: String::new() })?; }
        adopt(e, &self.settings)
    }
    pub fn turn(&self, e: &mut Engine) -> Result<bool, String> {
        let due: Vec<&Turn> = self.changes.iter().filter(|x| x.0 == e.world.date.0).map(|x| &x.1).collect();
        for x in &due { match x { Turn::Settings(s) => adopt(e, s)?, Turn::Model(k) => hand(e, k, Controller::Llm { profile: String::new() })?, Turn::Rules(k) => hand(e, k, Controller::Algorithm)? } }
        Ok(!due.is_empty())
    }
}
fn line(w: &World, d: &Decision) -> Line {
    let model = d.by == Decider::Model;
    let choices = if model { d.chosen.iter().map(|c| Move { action: c.action.clone(), params: if c.action == STAFF { Value::Null } else { c.params.clone() }, option: None, reason: c.reason.clone(), key: if c.action == STAFF { String::new() } else { c.key.clone() }, args: if c.action == STAFF || c.args.is_empty() { Value::Null } else { json!(c.args) } }).collect() } else { vec![] };
    Line { country: w.country(d.country).iso3.clone(), kind: d.kind.id().into(), field: d.field.clone(), date: d.date.0, provider: d.provider.clone(), strategy: d.line.clone(), choices, failed: if model { String::new() } else { d.by.id().into() }, note: d.note.clone() }
}
pub fn adopt(e: &mut Engine, s: &MindSettings) -> Result<(), String> {
    let who = e.world.country_ids().next().ok_or("choose a country")?;
    e.execute(Command::new(who, Source::Player, "editor.minds", json!({"settings": s}))).map(|_| ())
}
