use super::{Args, Date, Event};
use super::Posture;
use crate::{args, data::GameData, ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MindKind { State, Cabinet, Bank, Firm, Club, Person }
impl MindKind {
    pub const ALL: [MindKind; 6] = [MindKind::State, MindKind::Cabinet, MindKind::Bank, MindKind::Firm, MindKind::Club, MindKind::Person];
    pub fn id(self) -> &'static str { match self { MindKind::State => "state", MindKind::Cabinet => "cabinet", MindKind::Bank => "bank", MindKind::Firm => "firm", MindKind::Club => "club", MindKind::Person => "person" } }
    pub fn paced(self) -> bool { !matches!(self, MindKind::Club | MindKind::Person) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach { #[default] None, Powers, Neighbours, Named, All }
impl Reach { pub const ALL: [Reach; 5] = [Reach::None, Reach::Named, Reach::Neighbours, Reach::Powers, Reach::All]; }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pace { #[default] Even, Weighted, Near }
impl Pace { pub const ALL: [Pace; 3] = [Pace::Even, Pace::Weighted, Pace::Near]; pub fn is_even(&self) -> bool { *self == Pace::Even } }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rank { First, Middle, Last }
impl Rank { pub const ALL: [Rank; 3] = [Rank::First, Rank::Middle, Rank::Last]; }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wait { #[default] Short, Some, All }
impl Wait { pub const ALL: [Wait; 3] = [Wait::Short, Wait::Some, Wait::All]; pub fn is_short(&self) -> bool { *self == Wait::Short } }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MindSettings { pub on: bool, pub kinds: BTreeSet<MindKind>, pub reach: Reach, #[serde(skip_serializing_if = "Pace::is_even")] pub pace: Pace, #[serde(skip_serializing_if = "Wait::is_short")] pub wait: Wait, #[serde(skip_serializing_if = "Option::is_none")] pub wait_seconds: Option<u32>, #[serde(skip_serializing_if = "BTreeSet::is_empty")] pub states: BTreeSet<String>, pub every: BTreeMap<MindKind, i32> }
impl MindSettings {
    pub fn is_default(&self) -> bool { *self == MindSettings::default() }
    pub fn asks(&self, k: MindKind) -> bool { self.on && self.kinds.contains(&k) }
    pub fn every(&self, data: &GameData, k: MindKind) -> i32 { if !k.paced() { return 1; } self.every.get(&k).copied().unwrap_or(MindRules::of(data).every[&k]).max(1) }
    pub fn stride(&self, data: &GameData, k: MindKind, rank: Rank) -> Option<i32> {
        let (every, r) = (self.every(data, k), &MindRules::of(data).pace);
        if self.pace.is_even() || !k.paced() || k == MindKind::Cabinet { return Some(every); }
        match rank { Rank::First => Some(every.min(r.first[&k])), Rank::Middle => Some(every), Rank::Last => (self.pace == Pace::Weighted).then(|| (every * r.last).min(r.most.max(every))) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decider { #[default] Model, Off, Budget, Silent, Invalid }
impl Decider { pub fn id(self) -> &'static str { match self { Decider::Model => "model", Decider::Off => "off", Decider::Budget => "budget", Decider::Silent => "silent", Decider::Invalid => "invalid" } } }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice { pub action: String, pub params: Value, pub key: String, pub args: Args, pub reason: String, #[serde(skip_serializing_if = "Option::is_none")] pub refused: Option<String> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    #[serde(default)] pub id: u32, pub date: Date, pub country: CountryId, pub actor: EntityRef, pub kind: MindKind, #[serde(default)] pub field: String,
    pub by: Decider, #[serde(default)] pub note: String, #[serde(default)] pub provider: String, #[serde(default)] pub line: String,
    #[serde(default)] pub chosen: Vec<Choice>, #[serde(default)] pub rules: Vec<Choice>, #[serde(default, skip_serializing_if = "Option::is_none")] pub hold: Option<i32>,
}
impl Decision {
    pub fn differs(&self) -> bool {
        let bank = self.kind == MindKind::Bank;
        let words = |v: &[Choice]| v.iter().map(|c| if bank && [STAFF, RATE].contains(&c.action.as_str()) { (RATE.to_string(), BTreeSet::from([format!("rate={}", c.args.get("rate").cloned().unwrap_or_default())])) } else { (c.action.clone(), c.params.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('_')).map(|(k, x)| format!("{k}={x}")).collect::<BTreeSet<_>>()) }).collect::<BTreeSet<_>>();
        self.by == Decider::Model && words(&self.chosen) != words(&self.rules)
    }
}

pub const STAFF: &str = "minds.staff";
pub const RATE: &str = "minds.rate";
pub const MIND: &str = "_mind";
pub const INVEST: &str = "firm.invest";
pub const LIST: &str = "firm.list";
pub const ISSUE: &str = "firm.issue";
pub const TAKEOVER: &str = "firm.bid";
pub const PRESS: &str = "firm.act";
pub const PASSED: &str = "the occasion passed";
pub const AMENDED: &str = "the bill was changed before the vote";
pub const WHIP: &str = "club.line";
pub const SIGN: &str = "person.sign";
pub const ORDER: &str = "person.order";
pub const PLAN: &str = "person.plan";
pub const ACT: &str = "person.act";
pub const REPLY: &str = "nations.reply";
pub const ANSWER: &str = "nations.answer";
pub const QUIET: &str = "person.quiet";
pub const BOUGHT: &str = "the government met the terms of the president";
pub const FOUGHT: &str = "the front changed before the order was carried out";
pub fn tidy_rate(r: f64) -> f64 { (r.max(0.0) * 1e4).round() / 1e4 }
pub fn rate_args(r: f64) -> Args { args! {"rate" => (r * 1e4).round() / 1e2} }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindMark { pub decision: u32, pub causes: (u32, u32), pub events: (u32, u32) }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board { pub decision: u32, pub since: Date, pub until: Date, pub head: Option<PersonId>, pub pace: f64, pub asks: Vec<(String, Value)> }
impl Board {
    pub fn ask(&self, what: &str) -> Option<&Value> { self.asks.iter().find(|a| a.0 == what).map(|a| &a.1) }
    pub fn share(&self) -> Option<f64> { self.ask(ISSUE)?["share"].as_f64() }
    pub fn prey(&self) -> Option<FirmId> { match self.ask(TAKEOVER)?["firm"].as_str()?.parse() { Ok(EntityRef::Firm(f)) => Some(f), _ => None } }
    pub fn act(&self) -> Option<&str> { self.ask(PRESS)?["act"].as_str() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whip { For, Against, Free }
impl Whip { pub const ALL: [Whip; 3] = [Whip::For, Whip::Against, Whip::Free]; pub fn id(self) -> &'static str { match self { Whip::For => "for", Whip::Against => "against", Whip::Free => "free" } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Club { pub country: CountryId, pub bill: u32, pub party: u8, pub ops: Vec<LawOp>, pub line: Whip, pub turned: bool, pub decision: u32, #[serde(default)] pub used: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pen { pub country: CountryId, pub bill: u32, pub person: PersonId, pub ops: Vec<LawOp>, pub signs: bool, pub turned: bool, pub decision: u32, #[serde(default)] pub used: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Directive { pub sector: u32, pub side: u8, pub posture: Posture, pub decision: u32 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resolve { pub act: Option<String>, pub until: Date, pub decision: u32 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Minds {
    pub next: u32, pub record: Vec<Decision>, pub lost: u32,
    pub rates: BTreeMap<CountryId, (f64, Date)>,
    pub held: BTreeMap<CountryId, Date>,
    pub marks: Vec<MindMark>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub boards: BTreeMap<FirmId, Board>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub clubs: Vec<Club>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub pens: Vec<Pen>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub orders: Vec<Directive>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub stands: BTreeMap<PersonId, Resolve>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub tolls: BTreeMap<u32, (Date, [f64; 2])>,
    #[serde(skip)] pub taken: BTreeSet<(CountryId, String)>,
}
impl Minds {
    pub fn is_empty(&self) -> bool { self.next == 0 && self.record.is_empty() }
    pub fn rate(&self, c: CountryId, now: Date) -> Option<f64> { self.rates.get(&c).filter(|r| now < r.1).map(|r| r.0) }
    pub fn holds(&self, c: CountryId, now: Date) -> bool { self.held.get(&c).is_some_and(|d| now < *d) }
    pub fn took(&self, c: CountryId, field: &str) -> bool { !self.taken.is_empty() && self.taken.contains(&(c, field.to_string())) }
    pub fn board(&self, f: FirmId, now: Date) -> Option<&Board> { if self.boards.is_empty() { None } else { self.boards.get(&f).filter(|b| now < b.until) } }
    pub fn paces(&self, c: CountryId, now: Date) -> Vec<(usize, f64)> { self.boards.iter().filter(|(f, b)| f.country() == c && now < b.until && b.pace != 1.0).map(|(f, b)| (f.idx(), b.pace)).collect() }
    pub fn came(&mut self, f: FirmId, what: &str) { if let Some(b) = self.boards.get_mut(&f) { b.asks.retain(|a| a.0 != what); } }
    pub fn whip(&self, c: CountryId, party: u8, ops: &[LawOp]) -> Option<&Club> { self.clubs.iter().find(|x| x.country == c && x.party == party && x.ops == ops) }
    pub fn pen(&self, c: CountryId, ops: &[LawOp]) -> Option<&Pen> { self.pens.iter().find(|x| x.country == c && x.ops == ops) }
    pub fn stand(&self, p: PersonId, now: Date) -> Option<&Resolve> { if self.stands.is_empty() { None } else { self.stands.get(&p).filter(|s| now < s.until) } }
    pub fn refuse(&mut self, decision: u32, why: &str) { self.refuse_where(decision, why, |_| true); }
    pub fn refuse_where(&mut self, decision: u32, why: &str, which: impl Fn(&Choice) -> bool) {
        let Ok(i) = self.record.binary_search_by_key(&decision, |d| d.id) else { return };
        for c in self.record[i].chosen.iter_mut().filter(|c| c.refused.is_none() && which(c)) { c.refused = Some(why.into()); }
    }
    pub fn lapse(&mut self) {
        for b in self.boards.values_mut().filter(|b| !b.asks.is_empty()) {
            let left = std::mem::take(&mut b.asks);
            let Ok(i) = self.record.binary_search_by_key(&b.decision, |d| d.id) else { continue };
            for c in self.record[i].chosen.iter_mut().filter(|c| c.refused.is_none() && left.iter().any(|a| a.0 == c.action)) { c.refused = Some(PASSED.into()); }
        }
    }
    pub fn ruled(&mut self, c: CountryId, now: Date, rate: f64) {
        let Some(d) = self.record.iter_mut().rev().take_while(|d| d.date == now).find(|d| d.kind == MindKind::Bank && d.country == c) else { return };
        let rate = tidy_rate(rate);
        for x in d.chosen.iter_mut().chain(&mut d.rules).filter(|x| x.action == STAFF) { x.params = json!({"rate": rate}); x.args = rate_args(rate); }
    }
    fn behind(&self, i: u32, span: impl Fn(&MindMark) -> (u32, u32)) -> Option<u32> {
        let m = self.marks[..self.marks.partition_point(|m| span(m).0 <= i)].last()?;
        (i < span(m).1).then_some(m.decision)
    }
    pub fn behind_cause(&self, c: CauseId) -> Option<u32> { self.behind(c.0, |m| m.causes) }
    pub fn behind_event(&self, e: &Event) -> Option<u32> { e.cause.and_then(|c| self.behind_cause(c)).or_else(|| self.behind(e.id, |m| m.events)) }
    pub fn release(&mut self) { self.boards.clear(); self.clubs.clear(); self.pens.clear(); self.orders.clear(); self.stands.clear(); self.rates.clear(); self.held.clear(); self.taken.clear(); }
    pub fn file(&mut self, mut d: Decision, every: i32, kept: usize) {
        d.id = self.next;
        self.next += 1;
        let until = d.date.plus(every);
        let model = d.by == Decider::Model;
        match d.kind {
            MindKind::State => { self.held.remove(&d.country); if model { self.held.insert(d.country, until); self.taken.insert((d.country, String::new())); } }
            MindKind::Cabinet => if model { self.taken.insert((d.country, d.field.clone())); },
            MindKind::Bank => { if model && !d.field.is_empty() { self.taken.insert((d.country, d.field.clone())); } self.rates.remove(&d.country); if let Some(r) = d.chosen.iter().find(|c| model && c.action == RATE && c.refused.is_none()).and_then(|c| c.params["rate"].as_f64()) { self.rates.insert(d.country, (r, until)); } }
            MindKind::Firm => if let Ok(EntityRef::Firm(f)) = d.field.parse() {
                self.boards.retain(|_, b| d.date < b.until);
                self.boards.remove(&f);
                let mut asks: Vec<(String, Value)> = d.chosen.iter().filter(|c| c.refused.is_none()).map(|c| (c.action.clone(), c.params.clone())).collect();
                let pace = asks.iter().find(|a| a.0 == INVEST).and_then(|a| a.1["pace"].as_f64()).unwrap_or(1.0);
                asks.retain(|a| a.0 != INVEST);
                if model { self.boards.insert(f, Board { decision: d.id, since: d.date, until, head: if let EntityRef::Person(p) = d.actor { Some(p) } else { None }, pace, asks }); }
            },
            MindKind::Club | MindKind::Person => {}
        }
        self.record.push(d);
        let extra = self.record.len().saturating_sub(kept);
        self.record.drain(..extra);
        self.lost += extra as u32;
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct NewsRules { pub own: f64, pub other: f64, pub most: usize, pub months: i32, pub past: usize, pub refused_months: i32 }
#[derive(Clone, Debug, Deserialize)]
pub struct BankRules { pub steps: Vec<f64>, pub wide: f64, pub shares: Vec<f64>, pub zone: usize }
#[derive(Clone, Debug, Deserialize)]
pub struct FirmRules { pub most: usize, pub least: f64, pub paces: Vec<f64>, pub issues: Vec<f64>, pub preys: usize }
#[derive(Clone, Debug, Deserialize)]
pub struct PaceRules { pub great: f64, pub first: BTreeMap<MindKind, i32>, pub last: i32, pub most: i32 }
#[derive(Clone, Debug, Deserialize)]
pub struct ClubRules { pub bills: usize, pub clubs: usize, pub least: f64, pub near: f64, pub size: f64, pub whip: f64, pub wavering: usize, pub votes: usize, pub rate: f64, pub letters: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct PersonRules { pub bills: usize, pub near: f64, pub least: f64, pub firm: f64, pub sectors: usize, pub orders: usize, pub actors: usize, pub stand: i32, pub rate: f64, pub letters: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct CostRules { pub letters_per_token: f64, pub answer_tokens: BTreeMap<MindKind, f64>, pub sample: usize, pub measured_after: u64 }
#[derive(Clone, Debug, Deserialize)]
pub struct MindRules {
    pub every: BTreeMap<MindKind, i32>, pub every_choices: Vec<i32>, pub moves: BTreeMap<MindKind, usize>, pub options: BTreeMap<MindKind, usize>,
    pub patience_seconds: f64, pub turn_seconds: f64, pub answer_seconds: f64, pub shut_seconds: f64, pub spare_share: f64, pub importance: Vec<MindKind>, pub ahead_months: i32, pub late_months: i32, pub pace: PaceRules, pub wait_share: f64, pub wait_choices: Vec<u32>, pub tallies: usize, pub workers: usize, pub kept: usize, pub words: usize, pub named: usize, pub outcomes: usize, pub answer_limit: BTreeMap<MindKind, u32>, pub news: NewsRules, pub bank: BankRules, pub firm: FirmRules, pub club: ClubRules, pub person: PersonRules, pub cost: CostRules,
}
impl MindRules {
    pub fn of(data: &GameData) -> &'static MindRules { data.table(|d| serde_json::from_value(d.extra("llm/minds.json").expect("data/llm/minds.json")).expect("data/llm/minds.json")) }
}
