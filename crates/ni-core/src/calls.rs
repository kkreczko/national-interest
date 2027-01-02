use crate::{ids::*, laws::LawOp, model::*};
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

pub const CLASSES: [(&str, &str, Press); 13] = [
    ("crisis", "interior", Press::Stop), ("threat", "foreign", Press::Notice), ("foreign", "foreign", Press::Notice), ("battle", "staff", Press::Notice), ("general", "defence", Press::Notice),
    ("minister", "", Press::Tray), ("coalition", "chamber", Press::Notice), ("congress", "chamber", Press::Tray), ("bill", "justice", Press::Notice), ("court", "justice", Press::Notice),
    ("strike", "interior", Press::Notice), ("offer", "", Press::Notice), ("press", "interior", Press::Tray),
];
pub fn class_field(class: &str) -> &'static str { CLASSES.iter().find(|c| c.0 == class).map_or("", |c| c.1) }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub id: String, pub key: String, pub args: Args,
    pub action: String, pub params: Value,
    pub value: BTreeMap<String, f64>,
}
impl Answer {
    pub fn new(id: &str, key: &str, action: &str, params: Value) -> Self { Answer { id: id.into(), key: key.into(), args: Args::new(), action: action.into(), params, value: BTreeMap::new() } }
    pub fn quiet(id: &str, key: &str) -> Self { Answer::new(id, key, "", Value::Null) }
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
}
impl Call {
    pub fn new(id: String, class: &str, key: &str, args: Args, made: Date, due: Date) -> Self {
        Call { id, class: class.into(), asks: None, who: None, key: key.into(), args, why: vec![], now: vec![], stakes: vec![], title: String::new(), name: String::new(), ops: vec![], see: vec![], made, due, grave: false, sole: false, room: None, replies: vec![], lapse: String::new() }
    }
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
