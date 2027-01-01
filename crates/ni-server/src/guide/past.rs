use crate::lab;
use ni_core::prelude::*;
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, Mutex}};

pub const WITHOUT: usize = 0;
pub const WITH: usize = 1;
const FIELD: &str = "politics.";

#[derive(Clone, Debug, PartialEq)]
pub enum Made { Order(usize), Bill(Vec<u32>) }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told { pub same: Option<bool>, pub orders: u32, pub lost: u32 }

pub struct Origin { pub saves: Vec<PathBuf>, pub whole: bool, pub seed: u64, pub lang: String, pub log: Vec<(Date, Command)>, pub law: Law, pub country: CountryId, pub laws: BTreeMap<u32, (String, Date)>, pub history: BTreeMap<String, Vec<f32>> }
pub struct Past { pub packed: Vec<u8>, pub law: Law, pub made: Made, pub told: Mutex<Told>, country: CountryId, orders: Vec<(Date, Command)>, laws: BTreeMap<u32, (String, Date)>, history: BTreeMap<String, Vec<f32>> }

fn begins(short: &[(Date, Command)], long: &[(Date, Command)]) -> bool { long.len() >= short.len() && short.iter().zip(long).all(|(a, b)| a == b) }
fn origin(data: &Arc<GameData>, o: &Origin) -> Result<Engine, String> {
    for at in &o.saves {
        let Ok(bytes) = std::fs::read(at) else { continue };
        let Ok(e) = Engine::load(data.clone(), crate::systems(), crate::brain(), &bytes) else { continue };
        if e.world.seed == o.seed && e.world.date <= o.law.date && begins(&e.log, &o.log) { return Ok(e); }
    }
    if !o.whole { return Err("the world from before this law cannot be rebuilt: no automatic save is as old, and a scenario set up its beginning".into()); }
    Ok(crate::new_engine(data.clone(), o.seed, &o.lang))
}

impl Past {
    pub fn rebuild(data: &Arc<GameData>, o: Origin, wait: lab::Wait, tell: &dyn Fn(u32)) -> Result<Option<Past>, String> {
        let mut e = origin(data, &o)?;
        let mut at = e.log.len();
        let from = e.world.date;
        loop {
            if e.world.date == o.law.date { break; }
            while let Some((_, c)) = o.log.get(at).filter(|x| x.0 == e.world.date) { e.redo(c).map_err(|x| format!("replay {}: {x}", c.action))?; at += 1; }
            while !e.step(&[]) { if !wait() { return Ok(None); } }
            tell((e.world.date.0 - from.0) as u32);
        }
        let packed = Engine::pack(&e.raw()?)?;
        let orders = o.log[at..].to_vec();
        let made = Self::maker(&mut e, &o, &orders)?;
        Ok(Some(Past { packed, law: o.law, made, told: Mutex::default(), country: o.country, orders, laws: o.laws, history: o.history }))
    }
    fn maker(e: &mut Engine, o: &Origin, orders: &[(Date, Command)]) -> Result<Made, String> {
        let stands = |e: &Engine| e.world.country(o.country).politics.laws.iter().any(|l| l.cause == o.law.cause && l.title == o.law.title && l.date == o.law.date);
        let apart = || "this law came with another event and cannot be taken out of the world alone".to_string();
        for (i, (_, c)) in orders.iter().enumerate().take_while(|(_, x)| x.0 == o.law.date) {
            e.redo(c).map_err(|x| format!("replay {}: {x}", c.action))?;
            if stands(e) { return if c.action.starts_with(FIELD) { Ok(Made::Order(i)) } else { Err(apart()) }; }
        }
        let bills: Vec<u32> = e.world.country(o.country).politics.bills.iter().filter(|b| b.stage == BillStage::Debate && b.title == o.law.title).map(|b| b.id).collect();
        e.step_month(&[]);
        if !stands(e) { return Err("the world from before this law was rebuilt, but the law did not come in it as it did in the game".into()); }
        if bills.is_empty() { Err(apart()) } else { Ok(Made::Bill(bills)) }
    }
    fn strike(&self, e: &mut Engine, first: bool) {
        let Made::Bill(ids) = &self.made else { return };
        e.world.country_mut(self.country).politics.bills.retain(|b| b.stage != BillStage::Debate || if first { !ids.contains(&b.id) } else { b.title != self.law.title });
    }
    fn translated(&self, e: &Engine, c: &Command) -> Option<Command> {
        let Some(id) = c.params["law"].as_u64().filter(|_| c.action.starts_with(FIELD)) else { return Some(c.clone()) };
        let Some((title, date)) = self.laws.get(&(id as u32)) else { return Some(c.clone()) };
        let here = e.world.country(c.actor).politics.laws.iter().find(|l| l.title == *title && l.date == *date)?;
        let mut c = c.clone();
        c.params["law"] = json!(here.cause);
        Some(c)
    }
    pub fn month(&self, e: &mut Engine, m: u32, branch: usize, copy: u32) {
        if m == 1 && copy > 0 { e.world.seed = lab::again(copy); }
        let now = e.world.date;
        let (mut orders, mut lost) = (0, 0);
        for (i, (_, c)) in self.orders.iter().enumerate().filter(|(_, x)| x.0 == now) {
            if branch == WITHOUT && m == 0 && self.made == Made::Order(i) { continue; }
            orders += u32::from(c.source == Source::Player);
            if self.translated(e, c).is_none_or(|c| e.redo(&c).is_err()) { lost += u32::from(c.source == Source::Player); }
        }
        if branch == WITHOUT { self.strike(e, m == 0); }
        let mut t = self.told.lock().unwrap_or_else(|x| x.into_inner());
        t.orders += orders;
        t.lost += lost;
    }
    pub fn ended(&self, e: &Engine, branch: usize, copy: u32) {
        if branch != WITH || copy != 0 { return; }
        let here = &e.world.country(self.country).history;
        let same = self.history.iter().all(|(k, v)| here.get(k).is_some_and(|x| v.len() >= x.len() && x.iter().zip(v).all(|(a, b)| a.to_bits() == b.to_bits())));
        self.told.lock().unwrap_or_else(|x| x.into_inner()).same = Some(same);
    }
}
