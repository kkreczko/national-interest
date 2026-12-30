use crate::{rules::rules, target::{Aim, Target}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { Regions, States, World, Person, Firm }
impl Scope { pub fn id(self) -> &'static str { match self { Scope::Regions => "regions", Scope::States => "states", Scope::World => "world", Scope::Person => "person", Scope::Firm => "firm" } } }

#[derive(Clone, Debug)]
pub enum Kind { Number { min: f64, max: f64, unit: &'static str }, Choice(Vec<String>), Good, Tech, Place, State, Person, Policy, Bloc, Flag, Text }
#[derive(Clone, Debug)]
pub struct Field { pub id: &'static str, pub kind: Kind, pub given: Value, pub optional: bool }

pub type Guess = BTreeMap<String, f64>;
pub type Check = fn(&World, &Cast) -> Result<Guess, String>;
pub type Run = fn(&mut World, &mut Cast) -> Result<(), String>;
pub struct Power { pub id: &'static str, pub group: &'static str, pub scope: Scope, pub fields: Vec<Field>, pub check: Check, pub run: Run }

pub const PEOPLE: &str = "people";
pub const DISEASE: &str = "disease";
pub const NATURE: &str = "nature";
pub const RESOURCES: &str = "resources";
pub const MONEY: &str = "money";
pub const TECH: &str = "tech";
pub const POLITICS: &str = "politics";
pub const WAR: &str = "war";
pub const NEWS: &str = "news";
pub const MAP: &str = "map";
pub const GROUPS: [&str; 10] = [PEOPLE, DISEASE, NATURE, RESOURCES, MONEY, TECH, POLITICS, WAR, NEWS, MAP];

pub fn num(id: &'static str, unit: &'static str) -> Field { Field { id, kind: Kind::Number { min: f64::NAN, max: f64::NAN, unit }, given: Value::Null, optional: false } }
pub fn share(id: &'static str) -> Field { num(id, "share") }
pub fn months() -> Field { num("months", "months") }
pub fn pick(id: &'static str, of: &[&str]) -> Field { Field { id, kind: Kind::Choice(of.iter().map(|s| s.to_string()).collect()), given: json!(of.first()), optional: false } }
pub fn ask(id: &'static str, kind: Kind) -> Field { Field { id, kind, given: Value::Null, optional: false } }
pub fn maybe(id: &'static str, kind: Kind) -> Field { Field { id, kind, given: Value::Null, optional: true } }
pub fn flag(id: &'static str, on: bool) -> Field { Field { id, kind: Kind::Flag, given: json!(on), optional: true } }
pub fn power(id: &'static str, group: &'static str, scope: Scope, fields: Vec<Field>, check: Check, run: Run) -> Power { Power { id, group, scope, fields, check, run } }

pub fn all(d: &GameData) -> &'static [Power] { d.table(load) }
fn load(d: &GameData) -> Vec<Power> {
    let forms = &rules(d).forms;
    let mut v: Vec<Power> = [crate::people::powers(), crate::disease::powers(), crate::nature::powers(), crate::goods::powers(), crate::lanes::powers(), crate::money::powers(), crate::tech::powers(), crate::politics::powers(), crate::order::powers(), crate::war::powers(), crate::conflict::powers(), crate::news::powers(), crate::land::powers()].into_iter().flatten().collect();
    for p in &mut v {
        for f in &mut p.fields {
            let Kind::Number { min, max, .. } = &mut f.kind else { continue };
            [*min, *max] = forms.bounds(p.id, f.id);
            if let Some(x) = forms.given(p.id, f.id) { f.given = json!(x); }
        }
    }
    forms.only(|a, k| a == "stop" || v.iter().any(|p| p.id == a && p.fields.iter().any(|f| f.id == k && matches!(f.kind, Kind::Number { .. }))));
    v
}
pub fn find(d: &GameData, id: &str) -> Option<&'static Power> { let id = id.strip_prefix("god.").unwrap_or(id); all(d).iter().find(|p| p.id == id) }

pub struct Cast<'a> { pub ctx: &'a Ctx<'a>, pub power: &'static Power, pub params: &'a Value, pub aim: Aim, pub id: u32, pub cause: CauseId, pub until: Option<Date>, pub out: Args, pub spells: Vec<Spell> }
impl<'a> Cast<'a> {
    pub fn new(w: &World, ctx: &'a Ctx<'a>, cmd: &'a Command) -> Result<Cast<'a>, String> {
        let power = find(ctx.data, &cmd.action).ok_or(format!("unknown power {}", cmd.action))?;
        let aim = Target::read(cmd.params.get("target").unwrap_or(&Value::Null))?.aim(w, ctx.data)?;
        let a = Cast { ctx, power, params: &cmd.params, aim, id: 0, cause: CauseId(0), until: None, out: Args::new(), spells: vec![] };
        match power.scope {
            Scope::Regions if a.aim.regions.is_empty() => return Err("name the regions".into()),
            Scope::States if a.aim.states.is_empty() => return Err("name the states".into()),
            Scope::Person if !matches!(a.aim.subject, Some(EntityRef::Person(_))) => return Err("name the person".into()),
            Scope::Firm if !matches!(a.aim.subject, Some(EntityRef::Firm(_))) => return Err("name the firm".into()),
            _ => {}
        }
        for f in &power.fields { a.valid(w, f)?; }
        for k in cmd.params.as_object().into_iter().flat_map(|m| m.keys()) { if k != "target" && !power.fields.iter().any(|f| f.id == k) { return Err(format!("this power has no parameter “{k}”")); } }
        Ok(a)
    }
    pub fn get(&self, id: &str) -> &Value {
        match self.params.get(id).filter(|v| !v.is_null() && *v != "") { Some(v) => v, None => self.power.fields.iter().find(|f| f.id == id).map_or(&Value::Null, |f| &f.given) }
    }
    fn valid(&self, w: &World, f: &Field) -> Result<(), String> {
        let v = self.get(f.id);
        if v.is_null() { return if f.optional { Ok(()) } else { Err(format!("missing parameter “{}”", f.id)) }; }
        match &f.kind {
            Kind::Number { min, max, .. } => { let x = v.as_f64().filter(|x| x.is_finite()).ok_or(format!("“{}” must be a number", f.id))?; if x < min - 1e-9 || x > max + 1e-9 { return Err(format!("“{}” must lie between {min} and {max}", f.id)); } }
            Kind::Choice(o) => { let s = v.as_str().unwrap_or_default(); if !o.iter().any(|x| x == s) { return Err(format!("“{}” has no option {s}", f.id)); } }
            Kind::Good => { let s = v.as_str().unwrap_or_default(); self.ctx.data.find_good(s).ok_or(format!("unknown good {s}"))?; }
            Kind::Tech => { let s = v.as_str().unwrap_or_default(); if ni_tech::stat(self.ctx.data).find(s).is_none() { return Err(format!("unknown technology {s}")); } }
            Kind::Place => { let a = Target::read(v)?.aim(w, self.ctx.data)?; if a.regions.is_empty() { return Err("name the regions".into()); } }
            Kind::State => { crate::target::state(w, self.ctx.data, v.as_str().unwrap_or_default())?; }
            Kind::Person => { if !matches!(crate::target::subject(w, self.ctx.data, v.as_str().unwrap_or_default())?, EntityRef::Person(_)) { return Err("name the person".into()); } }
            Kind::Flag => { v.as_bool().ok_or(format!("“{}” must be yes or no", f.id))?; }
            Kind::Policy => { let s = v.as_str().unwrap_or_default(); self.ctx.data.find_policy(s).ok_or(format!("unknown parameter {s}"))?; }
            Kind::Bloc | Kind::Text => { v.as_str().ok_or(format!("“{}” must be text", f.id))?; }
        }
        Ok(())
    }
    pub fn n(&self, id: &str) -> f64 { self.get(id).as_f64().unwrap_or(0.0) }
    pub fn s(&self, id: &str) -> &str { self.get(id).as_str().unwrap_or_default() }
    pub fn on(&self, id: &str) -> bool { self.get(id).as_bool().unwrap_or(false) }
    pub fn good(&self, id: &str) -> usize { self.ctx.data.find_good(self.s(id)).map_or(0, |g| g.i()) }
    pub fn policy(&self, id: &str) -> PolicyId { self.ctx.data.policy(self.s(id)) }
    pub fn state(&self, w: &World, id: &str) -> Option<CountryId> { crate::target::state(w, self.ctx.data, self.s(id)).ok() }
    pub fn person(&self, w: &World, id: &str) -> Option<PersonId> { match crate::target::subject(w, self.ctx.data, self.s(id)).ok()? { EntityRef::Person(p) => Some(p), _ => None } }
    pub fn place(&self, w: &World, id: &str) -> Aim { Target::read(self.get(id)).and_then(|t| t.aim(w, self.ctx.data)).unwrap_or_default() }
    pub fn who(&self) -> PersonId { match self.aim.subject { Some(EntityRef::Person(p)) => p, _ => PersonId(0) } }
    pub fn firm(&self) -> FirmId { match self.aim.subject { Some(EntityRef::Firm(f)) => f, _ => FirmId::new(CountryId(0), 0) } }
    pub fn last(&self, w: &World) -> Option<Date> { let m = self.n("months").round() as i32; (m > 0).then(|| w.date.plus(m)) }
    pub fn note(&mut self, k: &str, v: impl Into<Value>) { self.out.insert(k.into(), v.into()); }
    pub fn add(&mut self, k: &str, v: f64) { let x = self.out.get(k).and_then(Value::as_f64).unwrap_or(0.0) + v; self.out.insert(k.into(), json!(x)); }
    pub fn spell(&mut self, w: &World, kind: &str, what: &str, values: &[(&str, f64)]) {
        let until = self.last(w);
        self.until = until;
        self.spells.push(Spell { deed: self.id, kind: kind.into(), until, regions: self.aim.regions.clone(), states: self.aim.states.clone(), values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(), what: what.into() });
    }
}

pub fn natural(w: &mut World, key: &str, args: Args) -> CauseId { w.cause(None, &format!("cause.god.{key}"), args, false) }
pub fn seen(w: &mut World, key: &str, weight: f64, c: Option<CountryId>, r: Option<RegionId>, cause: CauseId, args: Args) {
    let mut e = Event::new(&format!("god.{key}"), weight).cause(cause).args(args);
    if let Some(c) = c { e = e.country(c); }
    if let Some(r) = r { e = e.region(r).entity(EntityRef::Region(r)); }
    w.emit(e);
}
pub fn guess(v: &[(&str, f64)]) -> Guess { v.iter().map(|(k, x)| (k.to_string(), *x)).collect() }
pub fn plain(_: &World, _: &Cast) -> Result<Guess, String> { Ok(Guess::new()) }
pub fn by_state(w: &World, regions: &[RegionId]) -> BTreeMap<CountryId, Vec<RegionId>> { let mut m: BTreeMap<CountryId, Vec<RegionId>> = BTreeMap::new(); for r in regions { m.entry(w.owner(*r)).or_default().push(*r); } m }
pub fn largest(w: &World, v: &[RegionId]) -> RegionId { v.iter().copied().max_by(|a, b| w.region(*a).pop.total().total_cmp(&w.region(*b).pop.total()).then(b.cmp(a))).unwrap_or_default() }
