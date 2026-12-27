use super::{Args, Date};
use crate::{ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};

pub const PETITIONS: [(&str, &str); 12] = [("enter", "coalition"), ("motion", "coalition"), ("join", "opposition"), ("lost", "opposition"), ("coalition", "coalition"), ("money", "minister"), ("resign", "minister"), ("congress", "congress"), ("strike", "strike"), ("guard", "general"), ("front", "general"), ("press", "press")];
pub const SILENCE: &str = "silence";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Petition {
    pub id: u32, pub kind: String, pub by: EntityRef, pub who: Option<PersonId>, pub about: Option<EntityRef>,
    #[serde(default)] pub ops: Vec<LawOp>, #[serde(default)] pub number: u32, #[serde(default)] pub amount: f64,
    pub args: Args, pub why: Vec<(String, Args)>, pub made: Date, pub due: Date,
    #[serde(default)] pub answer: Option<String>, #[serde(default)] pub closed: Option<Date>,
}
impl Petition {
    pub fn new(kind: &str, by: EntityRef, who: Option<PersonId>, args: Args) -> Self {
        Petition { id: 0, kind: kind.into(), by, who, about: None, ops: vec![], number: 0, amount: 0.0, args, why: vec![], made: Date(0), due: Date(0), answer: None, closed: None }
    }
    pub fn because(mut self, key: &str, args: Args) -> Self { self.why.push((key.into(), args)); self }
    pub fn class(&self) -> &'static str { PETITIONS.iter().find(|x| x.0 == self.kind).map_or("minister", |x| x.1) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Audience { pub next: u32, pub list: Vec<Petition> }
impl Audience {
    pub fn open(&self) -> impl Iterator<Item = &Petition> { self.list.iter().filter(|p| p.closed.is_none()) }
    pub fn waits(&self, kind: &str, by: Option<EntityRef>) -> bool { self.open().any(|p| p.kind == kind && by.is_none_or(|b| b == p.by)) }
    pub fn heard(&self, kind: &str, by: Option<EntityRef>, since: Date) -> bool { self.list.iter().any(|p| p.kind == kind && by.is_none_or(|b| b == p.by) && p.closed.is_none_or(|d| d >= since)) }
    pub fn raise(&mut self, now: Date, wait: i32, mut p: Petition) -> u32 {
        self.next += 1;
        (p.id, p.made, p.due) = (self.next, now, now.plus(wait));
        self.list.push(p);
        self.next
    }
    pub fn trim(&mut self, now: Date) { self.list.retain(|p| p.closed.is_none_or(|d| now.months_since(d) < 60)); }
}
