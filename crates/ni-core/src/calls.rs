use crate::{data::GameData, ids::*, laws::LawOp, model::*, system::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Press { Tray, Notice, Stop }
impl Press {
    pub const ALL: [Press; 3] = [Press::Tray, Press::Notice, Press::Stop];
    pub fn id(self) -> &'static str { match self { Press::Tray => "tray", Press::Notice => "notice", Press::Stop => "stop" } }
    pub fn parse(s: &str) -> Option<Press> { Press::ALL.into_iter().find(|p| p.id() == s) }
}

pub const CLASSES: [(&str, &str, Press); 20] = [
    ("crisis", "interior", Press::Stop), ("threat", "foreign", Press::Notice), ("foreign", "foreign", Press::Notice), ("battle", "staff", Press::Notice), ("general", "defence", Press::Notice),
    ("minister", "", Press::Tray), ("coalition", "chamber", Press::Notice), ("congress", "chamber", Press::Tray), ("bill", "justice", Press::Notice), ("court", "justice", Press::Notice),
    ("strike", "interior", Press::Notice), ("offer", "", Press::Notice), ("press", "interior", Press::Tray),
    ("disaster", "interior", Press::Notice), ("health", "health", Press::Notice), ("refuge", "interior", Press::Notice), ("conflict", "interior", Press::Notice), ("business", "finance", Press::Notice), ("supply", "economy", Press::Notice), ("scandal", "justice", Press::Notice),
];
pub fn class_field(class: &str) -> &'static str { CLASSES.iter().find(|c| c.0 == class).map_or("", |c| c.1) }

#[derive(Deserialize)]
pub struct Choices { pub most: usize, pub less: f64, pub apart: f64 }
pub fn choices(d: &GameData) -> &'static Choices { d.table(|d| serde_json::from_value(d.extra("cabinet/choices.json").expect("missing data/cabinet/choices.json")).expect("data/cabinet/choices.json")) }
pub fn worth(c: &Country, value: &BTreeMap<String, f64>) -> f64 { value.iter().map(|(g, v)| c.ai.goals.get(g).copied().unwrap_or(0.4) * v).sum() }
pub fn seen(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Preview> { let s = ctx.systems.iter().find(|s| o.action.split('.').next() == Some(s.id()))?; s.preview(w, ctx, &Command::new(me, Source::Player, &o.action, o.params.clone())).ok() }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub id: String, pub key: String, pub args: Args,
    pub action: String, pub params: Value,
    pub value: BTreeMap<String, f64>,
    pub also: Vec<(String, Value)>,
    pub says: Vec<(String, Args)>,
}
impl Answer {
    pub fn new(id: &str, key: &str, action: &str, params: Value) -> Self { Answer { id: id.into(), key: key.into(), args: Args::new(), action: action.into(), params, ..Default::default() } }
    pub fn quiet(id: &str, key: &str) -> Self { Answer::new(id, key, "", Value::Null) }
    pub fn of(id: &str, key: &str, o: &Candidate) -> Self { let mut a = Answer::new(id, key, &o.action, o.params.clone()); a.value = o.value.clone(); a }
    pub fn with(mut self, o: &Candidate) -> Self {
        for (k, v) in &o.value { *self.value.entry(k.clone()).or_default() += v; }
        self.also.push((o.action.clone(), o.params.clone()));
        self
    }
    pub fn told(mut self, args: Args) -> Self { self.args = args; self }
    pub fn says(mut self, key: &str, args: Args) -> Self { self.says.push((key.into(), args)); self }
    pub fn orders(&self) -> impl Iterator<Item = (&str, &Value)> { (!self.action.is_empty()).then_some((self.action.as_str(), &self.params)).into_iter().chain(self.also.iter().map(|x| (x.0.as_str(), &x.1))) }
    pub fn worth(mut self, v: &[(&str, f64)]) -> Self { self.value = v.iter().map(|(k, x)| (k.to_string(), *x)).collect(); self }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    pub id: String, pub class: String,
    pub asks: Option<EntityRef>, pub who: Option<PersonId>,
    pub key: String, pub args: Args, pub why: Vec<(String, Args)>,
    pub now: Vec<(String, Args)>, pub stakes: Vec<(String, Args)>,
    pub title: String, pub name: String, pub ops: Vec<LawOp>,
    pub see: Vec<(String, Value)>,
    pub made: Date, pub due: Date,
    pub grave: bool, pub sole: bool,
    pub room: Option<(String, Value)>,
    pub replies: Vec<Answer>,
    pub lapse: String,
    pub situation: bool,
}
impl Call {
    pub fn new(id: String, class: &str, key: &str, args: Args, made: Date, due: Date) -> Self {
        Call { id, class: class.into(), asks: None, who: None, key: key.into(), args, why: vec![], now: vec![], stakes: vec![], title: String::new(), name: String::new(), ops: vec![], see: vec![], made, due, grave: false, sole: false, room: None, replies: vec![], lapse: String::new(), situation: false }
    }
    pub fn situation(id: String, class: &str, key: &str, args: Args, now: Date, until: Option<Date>) -> Self { Call { situation: true, ..Call::new(id, class, key, args, now, until.unwrap_or(Date(i32::MAX))) } }
    pub fn lasting(&self) -> bool { self.due.0 == i32::MAX }
    pub fn from(mut self, asks: EntityRef, who: Option<PersonId>) -> Self { self.asks = Some(asks); self.who = who; self }
    pub fn because(mut self, key: &str, args: Args) -> Self { self.why.push((key.into(), args)); self }
    pub fn now(mut self, key: &str, args: Args) -> Self { self.now.push((key.into(), args)); self }
    pub fn stake(mut self, key: &str, args: Args) -> Self { self.stakes.push((key.into(), args)); self }
    pub fn titled(mut self, key: &str) -> Self { self.title = key.into(); self }
    pub fn law(mut self, name: &str, ops: &[LawOp]) -> Self { (self.name, self.ops) = (name.into(), ops.to_vec()); self }
    pub fn see(mut self, panel: &str, args: Value) -> Self { self.see.push((panel.into(), args)); self }
    pub fn room(mut self, name: &str, args: Value) -> Self { self.room = Some((name.into(), args)); self }
    pub fn reply(mut self, r: Answer) -> Self { self.replies.push(r); self }
    pub fn lapses(mut self, key: &str) -> Self { self.lapse = key.into(); self }
    pub fn field(&self) -> &'static str { class_field(&self.class) }
}

pub fn accept(yes: bool, key: &str, action: &str, id: &str, n: u32) -> Answer { Answer::new(if yes { "yes" } else { "no" }, key, action, json!({id: n, "accept": yes})) }
