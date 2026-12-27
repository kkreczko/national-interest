use super::{Question, Seat, Tape, due, question, settle};
use crate::game::*;
use ni_core::{prelude::*, rayon::prelude::*};
use ni_llm::{Answers, Ask, LlmError, Reply};
use std::{collections::{BTreeMap, VecDeque}, sync::{Arc, Condvar, Mutex, MutexGuard}, time::{Duration, Instant}};

type Key = (Seat, Date);
type Got = Result<Reply, LlmError>;
struct Slot { question: Question, got: Option<Got> }
struct Job { epoch: u64, key: Key, ask: Ask, by: Arc<dyn Answers> }

#[derive(Default)]
struct Inner { epoch: u64, slots: BTreeMap<Key, Slot>, queue: VecDeque<Job>, busy: usize, told: Option<String> }
#[derive(Default)]
pub struct Plans { inner: Arc<(Mutex<Inner>, Condvar)>, tape: Mutex<Option<(Arc<dyn Answers>, Arc<Tape>)>> }

fn lock(x: &(Mutex<Inner>, Condvar)) -> MutexGuard<'_, Inner> { x.0.lock().unwrap_or_else(|e| e.into_inner()) }

impl Plans {
    pub fn clear(&self) { let mut i = lock(&self.inner); i.epoch += 1; i.slots.clear(); i.queue.clear(); i.told = None; }
    pub fn answered_by(&self, a: Option<(Arc<dyn Answers>, Arc<Tape>)>) { *self.tape.lock().unwrap_or_else(|e| e.into_inner()) = a; self.clear(); }
    pub fn taped(&self) -> bool { self.tape.lock().unwrap_or_else(|e| e.into_inner()).is_some() }
}

fn work(inner: Arc<(Mutex<Inner>, Condvar)>) {
    loop {
        let job = {
            let mut i = lock(&inner);
            let next = loop { match i.queue.pop_front() { Some(j) if j.epoch != i.epoch || !i.slots.contains_key(&j.key) => {} other => break other } };
            match next { Some(j) => j, None => { i.busy -= 1; return; } }
        };
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.by.answer(&job.ask))).unwrap_or(Err(LlmError::Network("the question broke down".into())));
        let mut i = lock(&inner);
        if i.epoch == job.epoch { if let Some(s) = i.slots.get_mut(&job.key) { s.got = Some(got); } }
        inner.1.notify_all();
    }
}

impl Shared {
    fn answers(&self) -> Arc<dyn Answers> { self.plans.tape.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or_else(|| self.hub.clone() as Arc<dyn Answers>, |t| t.0.clone()) }
    pub fn follow_tape(&self, g: &mut Game) {
        let Some(t) = self.plans.tape.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|t| t.1.clone()) else { return };
        match t.turn(&mut g.engine) { Ok(false) => {} Ok(true) => self.plans.clear(), Err(x) => self.push("error", json!(x)) }
    }
    pub fn plan_ahead(&self, g: &Game) {
        let e = &g.engine;
        let mut seats = due(e, &[]);
        if seats.is_empty() { return; }
        let date = e.world.date;
        { let i = lock(&self.plans.inner); seats.retain(|s| !i.slots.contains_key(&(s.clone(), date))); }
        let by = self.answers();
        let new: Vec<(Question, Option<Got>)> = seats.par_iter().filter_map(|s| question(e, s)).map(|q| { let shut = by.open(q.ask.task).err().map(Err); (q, shut) }).collect();
        let mut new = new;
        let weight = |q: &Question| { let c = e.world.country(q.seat.country); (c.played(), c.econ.m.gdp / c.econ.m.fx.max(1e-12)) };
        new.sort_by(|a, b| { let (a, b) = (weight(&a.0), weight(&b.0)); b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)) });
        let mut i = lock(&self.plans.inner);
        let epoch = i.epoch;
        for (question, got) in new {
            let key = (question.seat.clone(), date);
            if got.is_none() { i.queue.push_back(Job { epoch, key: key.clone(), ask: question.ask.clone(), by: by.clone() }); }
            i.slots.insert(key, Slot { question, got });
        }
        for _ in i.busy..MindRules::of(&e.data).workers.min(i.busy + i.queue.len()) { i.busy += 1; let inner = self.plans.inner.clone(); std::thread::spawn(move || work(inner)); }
    }
    pub fn await_plans(&self) {
        let Ok((date, patience)) = self.with(|g| { self.plan_ahead(g); Ok((g.engine.world.date, MindRules::of(&g.engine.data).patience_seconds)) }) else { return };
        let until = Instant::now() + Duration::from_secs_f64(patience);
        let mut i = lock(&self.plans.inner);
        while i.slots.iter().any(|(k, s)| k.1 == date && s.got.is_none()) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            i = self.plans.inner.1.wait_timeout(i, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
    pub fn apply_plans(&self, g: &mut Game) {
        let date = g.engine.world.date;
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        for seat in due(&g.engine, &[]) {
            let Some(slot) = lock(&self.plans.inner).slots.remove(&(seat, date)) else { continue };
            let by = settle(&mut g.engine, &slot.question, &slot.got.unwrap_or(Err(LlmError::Timeout)));
            *counts.entry(by.id()).or_default() += 1;
        }
        let broke = counts.contains_key(Decider::Budget.id());
        let mark = self.hub.cap_mark();
        let tell = { let mut i = lock(&self.plans.inner); i.slots.retain(|k, _| k.1 >= date); let tell = broke && i.told.as_ref() != Some(&mark); if tell { i.told = Some(mark); } tell };
        if !counts.is_empty() { self.push("minds", json!({"date": date, "counts": counts, "budget": tell})); }
    }
}
