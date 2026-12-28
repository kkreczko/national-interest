use super::{Question, Seat, Tape, due, due_on, question, recall, recorded, seats, settle};
use crate::game::*;
use ni_core::{prelude::*, rayon::prelude::*};
use ni_llm::{Answers, Ask, LlmError, Reply};
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, sync::{Arc, Condvar, Mutex, MutexGuard}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tally { pub date: Date, pub ready: u32, pub model: u32, pub other: u32, pub missed: u32, pub late: u32, pub held: u32, pub sent: u32, pub unused: u32 }

type Key = (Seat, Date);
type Got = Result<Reply, LlmError>;
struct Slot { number: u64, question: Question, orders: Value, got: Option<Got> }
struct Job { number: u64, key: Key, ask: Ask, by: Arc<dyn Answers> }

#[derive(Default)]
struct Inner { hurry: bool, sent: u32, unused: u32, asked: u64, slots: BTreeMap<Key, Slot>, queue: VecDeque<Job>, busy: usize, told: Option<String>, took: f64 }
#[derive(Default)]
pub struct Plans { inner: Arc<(Mutex<Inner>, Condvar)>, tape: Mutex<Option<(Arc<dyn Answers>, Arc<Tape>)>> }

fn lock(x: &(Mutex<Inner>, Condvar)) -> MutexGuard<'_, Inner> { x.0.lock().unwrap_or_else(|e| e.into_inner()) }

impl Plans {
    pub fn clear(&self) { let mut i = lock(&self.inner); i.slots.clear(); i.queue.clear(); i.told = None; (i.sent, i.unused) = (0, 0); }
    pub fn answered_by(&self, a: Option<(Arc<dyn Answers>, Arc<Tape>)>) { *self.tape.lock().unwrap_or_else(|e| e.into_inner()) = a; self.clear(); }
    pub fn taped(&self) -> bool { self.tape.lock().unwrap_or_else(|e| e.into_inner()).is_some() }
}

fn orders(e: &Engine, s: &Seat) -> Value {
    if s.kind != MindKind::Cabinet { return Value::Null; }
    let c = &e.world.country(s.country).politics.cabinet;
    json!([c.rein(&s.field), c.pins, c.priorities, c.orders, ni_cabinet::holder(&e.world, s.country, &s.field)])
}

fn work(inner: Arc<(Mutex<Inner>, Condvar)>) {
    loop {
        let job = {
            let mut i = lock(&inner);
            let next = loop { match i.queue.pop_front() { Some(j) if i.slots.get(&j.key).is_none_or(|s| s.number != j.number) => {} other => break other } };
            match next { Some(j) => { i.sent += 1; j } None => { i.busy -= 1; return; } }
        };
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.by.answer(&job.ask))).unwrap_or(Err(LlmError::Network("the question broke down".into())));
        let mut i = lock(&inner);
        if matches!(got, Err(LlmError::None | LlmError::NoKey | LlmError::Budget)) { i.sent = i.sent.saturating_sub(1); }
        match i.slots.get_mut(&job.key).filter(|s| s.number == job.number) { Some(s) => s.got = Some(got), None => i.unused += u32::from(got.is_ok()) }
        inner.1.notify_all();
    }
}

impl Shared {
    fn answers(&self) -> Arc<dyn Answers> { self.plans.tape.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or_else(|| self.hub.clone() as Arc<dyn Answers>, |t| t.0.clone()) }
    pub fn follow_tape(&self, g: &mut Game) {
        let Some(t) = self.plans.tape.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|t| t.1.clone()) else { return };
        match t.turn(&mut g.engine) { Ok(false) => {} Ok(true) => self.plans.clear(), Err(x) => self.push("error", json!(x)) }
    }
    pub fn simulated(&self, seconds: f64) { lock(&self.plans.inner).took = seconds; }
    pub fn plan_ahead(&self, g: &Game) {
        let e = &g.engine;
        let by = self.answers();
        if let Some(lines) = by.dated(e.world.date.0) {
            let mut i = lock(&self.plans.inner);
            if i.slots.keys().any(|k| k.1 == e.world.date) { return; }
            for (n, mut question) in recorded(e, &lines).into_iter().enumerate() {
                recall(&mut question, by.as_ref());
                let got = Some(by.answer(&question.ask));
                i.slots.insert((question.seat.clone(), e.world.date), Slot { number: n as u64, question, orders: Value::Null, got });
            }
            return;
        }
        let mut seats: Vec<Key> = (0..=MindRules::of(&e.data).ahead_months).flat_map(|m| { let date = e.world.date.plus(m); due_on(e, &[], date).into_iter().map(move |s| (s, date)) }).collect();
        if seats.is_empty() { return; }
        {
            let mut i = lock(&self.plans.inner);
            let mut lost = 0;
            i.slots.retain(|k, s| { let keep = s.orders == orders(e, &k.0); if !keep && s.got.as_ref().is_some_and(|g| g.is_ok()) { lost += 1; } keep });
            i.unused += lost;
            let overdue: BTreeSet<&Seat> = i.slots.iter().filter(|(k, s)| k.1 < e.world.date && s.got.is_none()).map(|(k, _)| &k.0).collect();
            seats.retain(|k| !i.slots.contains_key(k) && !overdue.contains(&k.0));
        }
        let new: Vec<(Question, Option<Got>)> = seats.par_iter().filter_map(|(s, date)| { let mut q = question(e, s)?; q.ask.date = date.0; Some(q) }).map(|mut q| { recall(&mut q, by.as_ref()); let shut = by.open(q.ask.task).err().map(Err); (q, shut) }).collect();
        let mut new = new;
        let weight = |q: &Question| { let c = e.world.country(q.seat.country); (c.played(), c.econ.m.gdp / c.econ.m.fx.max(1e-12)) };
        new.sort_by(|a, b| { let (a, b) = (weight(&a.0), weight(&b.0)); b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)) });
        let mut i = lock(&self.plans.inner);
        for (question, got) in new {
            let key = (question.seat.clone(), Date(question.ask.date));
            i.asked += 1;
            let number = i.asked;
            if got.is_none() { i.queue.push_back(Job { number, key: key.clone(), ask: question.ask.clone(), by: by.clone() }); }
            let orders = orders(e, &key.0);
            i.slots.insert(key, Slot { number, question, orders, got });
        }
        i.queue.make_contiguous().sort_by_key(|j| { let later = j.key.0.kind.paced(); (j.key.1.plus(later as i32), later) });
        for _ in i.busy..by.hands().unwrap_or(MindRules::of(&e.data).workers).min(i.busy + i.queue.len()) { i.busy += 1; let inner = self.plans.inner.clone(); std::thread::spawn(move || work(inner)); }
    }
    pub fn await_plans(&self) {
        let Ok((date, rules, wait, some)) = self.with(|g| { self.plan_ahead(g); let (r, s) = (MindRules::of(&g.engine.data), &g.engine.world.settings.minds); Ok((g.engine.world.date, r, s.wait, s.wait_seconds.unwrap_or(r.wait_choices[0]))) }) else { return };
        let taped = self.plans.taped();
        let mut i = lock(&self.plans.inner);
        i.hurry = false;
        let short = rules.patience_seconds.min(rules.wait_share * i.took);
        let began = Instant::now();
        let until = if taped { Some(rules.patience_seconds) } else { match wait { Wait::Short => Some(short), Wait::Some => Some(short.max(f64::from(some))), Wait::All => None } }.map(|s| began + Duration::from_secs_f64(s));
        let second = Duration::from_secs(1);
        let mut told = None;
        while !i.hurry {
            let open = i.slots.iter().filter(|(k, s)| k.1 == date && s.got.is_none()).count();
            if open == 0 { break; }
            let left = until.map_or(second, |u| u.saturating_duration_since(Instant::now()));
            if left.is_zero() { break; }
            if wait != Wait::Short && !taped && told != Some((open, began.elapsed().as_secs())) {
                told = Some((open, began.elapsed().as_secs()));
                drop(i);
                self.push("minds_wait", json!({"open": open, "seconds": began.elapsed().as_secs(), "most": until.map(|u| (u - began).as_secs())}));
                i = lock(&self.plans.inner);
                if i.slots.iter().all(|(k, s)| k.1 != date || s.got.is_some()) { break; }
            }
            i = self.plans.inner.1.wait_timeout(i, left.min(second)).unwrap_or_else(|e| e.into_inner()).0;
        }
        drop(i);
        if told.is_some() { self.push("minds_wait", json!({"open": 0})); }
    }
    pub fn hurry(&self) { lock(&self.plans.inner).hurry = true; self.plans.inner.1.notify_all(); }
    pub fn waiting(&self) -> usize { lock(&self.plans.inner).slots.values().filter(|s| s.got.is_none()).count() }
    pub fn apply_plans(&self, g: &mut Game) {
        let date = g.engine.world.date;
        let patience = MindRules::of(&g.engine.data).late_months;
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        let mut tally = Tally { date, ..Default::default() };
        let taped = self.plans.taped();
        let now = {
            let mut i = lock(&self.plans.inner);
            let order: Vec<Seat> = if taped { let mut v: Vec<(u64, Seat)> = i.slots.iter().map(|(k, s)| (s.number, k.0.clone())).collect(); v.sort(); v.into_iter().map(|x| x.1).collect() } else { due(&g.engine, &[]) };
            let mut now: Vec<(Question, Got)> = vec![];
            for seat in order {
                let key = (seat, date);
                let lost = !key.0.kind.paced();
                match i.slots.get(&key) {
                    Some(s) => { tally.ready += 1; if s.got.is_none() { tally.missed += 1; } }
                    None if i.slots.iter().any(|(k, s)| k.0 == key.0 && k.1 < date && s.got.is_none()) => tally.held += 1,
                    None => {}
                }
                if i.slots.get(&key).is_some_and(|s| s.got.is_some() || lost) { let s = i.slots.remove(&key).expect("slot"); now.push((s.question, s.got.unwrap_or(Err(LlmError::Timeout)))); }
            }
            let fresh: BTreeSet<Seat> = now.iter().map(|x| x.0.seat.clone()).collect();
            let old: Vec<Key> = i.slots.keys().filter(|k| k.1 < date).cloned().collect();
            let held: BTreeSet<Seat> = if old.is_empty() { BTreeSet::new() } else { seats(&g.engine, &g.engine.world.settings.minds, &[]).into_iter().collect() };
            for key in old.into_iter().rev() {
                let gone = fresh.contains(&key.0) || !held.contains(&key.0) || now.iter().any(|x| x.0.seat == key.0);
                let over = date.months_since(key.1) >= patience;
                if !gone && !over && i.slots[&key].got.is_none() { continue; }
                let s = i.slots.remove(&key).expect("slot");
                if gone && s.got.as_ref().is_some_and(|g| g.is_ok()) { tally.unused += 1; }
                if gone { continue; }
                if s.got.is_some() { *counts.entry("late").or_default() += 1; }
                now.push((s.question, s.got.unwrap_or(Err(LlmError::Timeout))));
            }
            tally.sent = std::mem::take(&mut i.sent);
            tally.unused += std::mem::take(&mut i.unused);
            now
        };
        for (question, got) in &now {
            let by = settle(&mut g.engine, question, got);
            *counts.entry(by.id()).or_default() += 1;
            if by == Decider::Model { if question.ask.date == date.0 { tally.model += 1; } else { tally.late += 1; } }
        }
        tally.other = tally.ready.saturating_sub(tally.model + tally.missed);
        if !taped && tally != (Tally { date, ..Default::default() }) {
            g.meta.answers.retain(|t| t.date < date);
            g.meta.answers.push(tally);
            let extra = g.meta.answers.len().saturating_sub(MindRules::of(&g.engine.data).tallies);
            g.meta.answers.drain(..extra);
        }
        let broke = counts.contains_key(Decider::Budget.id());
        let mark = self.hub.cap_mark();
        let (tell, waits) = { let mut i = lock(&self.plans.inner); if taped { i.slots.clear(); } let tell = broke && i.told.as_ref() != Some(&mark); if tell { i.told = Some(mark); } (tell, i.slots.iter().filter(|(k, s)| k.1 <= date && s.got.is_none()).count()) };
        if !counts.is_empty() || waits > 0 { self.push("minds", json!({"date": date, "counts": counts, "tally": tally, "waiting": waits, "budget": tell})); }
    }
}
