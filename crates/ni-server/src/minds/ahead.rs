use super::{Question, Range, Seat, Tape, due, due_on, question, recall, recorded, room::{Lane, Place, Time, Wish, admit}, seats, settle, task};
use crate::game::*;
use ni_core::{prelude::*, rayon::prelude::*};
use ni_llm::{Answers, Ask, LlmError, Reply};
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, sync::{Arc, Condvar, Mutex, MutexGuard}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tally { pub date: Date, pub ready: u32, pub model: u32, pub other: u32, pub missed: u32, pub late: u32, pub held: u32, pub sent: u32, pub unused: u32, pub room: u32, pub failed: u32, pub before: u32, pub open: u32 }

type Key = (Seat, Date);
type Got = Result<Reply, LlmError>;
struct Slot { number: u64, question: Question, orders: Value, got: Option<Got>, sent: bool, late: bool, paid: bool }
struct Job { number: u64, key: Key, ask: Ask, by: Arc<dyn Answers>, lane: Option<String>, order: usize, epoch: u64 }

#[derive(Default)]
struct Inner { epoch: u64, rested: Option<Instant>, pauses: VecDeque<f64>, fixed: Option<f64>, run: Option<u32>, flying: BTreeMap<String, BTreeMap<u64, Instant>>, lanes: BTreeMap<String, (usize, f64)>, spare: f64, shut: BTreeMap<String, (Instant, LlmError)>, until: Option<(Date, Instant)>, skipped: BTreeSet<Key>, again: Option<Instant>, hurry: bool, sent: u32, unused: u32, failed: u32, air: u32, open: u32, asked: u64, slots: BTreeMap<Key, Slot>, queue: VecDeque<Job>, busy: usize, told: Option<String>, took: f64 }
#[derive(Default)]
pub struct Plans { planning: Mutex<()>, inner: Arc<(Mutex<Inner>, Condvar)>, tape: Mutex<Option<(Arc<dyn Answers>, Arc<Tape>)>> }

fn lock(x: &(Mutex<Inner>, Condvar)) -> MutexGuard<'_, Inner> { x.0.lock().unwrap_or_else(|e| e.into_inner()) }

impl Plans {
    pub fn clear(&self) { let mut i = lock(&self.inner); i.slots.clear(); i.queue.clear(); i.skipped.clear(); i.until = None; i.shut.clear(); i.epoch += 1; i.told = None; (i.sent, i.unused, i.failed, i.air, i.open) = (0, 0, 0, 0, 0); }
    pub fn start_over(&self) {
        let mut i = lock(&self.inner);
        for s in std::mem::take(&mut i.slots).into_values().filter(|s| s.paid) { if let Some(g) = &s.got { i.wasted(g); } }
        i.queue.clear();
        i.skipped.clear();
        i.shut.clear();
        (i.until, i.told) = (None, None);
        if let Some(t) = &mut i.rested { *t = Instant::now(); }
    }
    pub fn rest(&self) { let mut i = lock(&self.inner); i.rested = Some(Instant::now()); i.run = None; }
    pub fn run(&self, months: u32) { lock(&self.inner).run = Some(months); }
    pub fn expect_pause(&self, seconds: Option<f64>) { lock(&self.inner).fixed = seconds; }
    pub fn month(&self) -> f64 { lock(&self.inner).took }
    pub fn month_seconds(&self, rules: &MindRules, s: &MindSettings, months: u32) -> Option<f64> { let i = lock(&self.inner); i.wait(rules, s).map(|w| i.pause(rules) / f64::from(months.max(1)) + i.took + w) }
    fn idle(&self) -> bool {
        let i = lock(&self.inner);
        !i.skipped.is_empty() && i.queue.is_empty() && i.again.is_none_or(|t| Instant::now() >= t) && i.lanes.iter().any(|(l, x)| i.flying.get(l).map_or(0, BTreeMap::len) < x.0)
    }
    pub fn answered_by(&self, a: Option<(Arc<dyn Answers>, Arc<Tape>)>) { *self.tape.lock().unwrap_or_else(|e| e.into_inner()) = a; self.clear(); }
    pub fn taped(&self) -> bool { self.tape.lock().unwrap_or_else(|e| e.into_inner()).is_some() }
}

fn orders(e: &Engine, s: &Seat) -> Value {
    if s.kind != MindKind::Cabinet { return Value::Null; }
    let c = &e.world.country(s.country).politics.cabinet;
    json!([c.rein(&s.field), c.pins, c.priorities, c.orders, ni_cabinet::holder(&e.world, s.country, &s.field)])
}

impl Inner {
    fn close(&mut self, lane: &str, why: LlmError) {
        let (out, keep): (VecDeque<Job>, VecDeque<Job>) = std::mem::take(&mut self.queue).into_iter().partition(|j| j.lane.as_deref() == Some(lane));
        self.queue = keep;
        for j in out { if let Some(s) = self.slots.get_mut(&j.key).filter(|s| s.number == j.number) { s.got = Some(Err(why.clone())); } }
        self.shut.insert(lane.into(), (Instant::now(), why));
    }
    fn wasted(&mut self, got: &Got) { if got.is_ok() { self.unused += 1; } else { self.failed += 1; } }
    fn pause(&self, rules: &MindRules) -> f64 {
        let mut v: Vec<f64> = self.pauses.iter().copied().collect();
        v.sort_by(f64::total_cmp);
        self.fixed.or(v.get(v.len().saturating_sub(1) / 2).copied()).unwrap_or(rules.turn_seconds)
    }
    fn wait(&self, rules: &MindRules, s: &MindSettings) -> Option<f64> {
        let short = rules.patience_seconds.min(rules.wait_share * self.took);
        match s.wait { Wait::Short => Some(short), Wait::Some => Some(short.max(f64::from(s.wait_seconds.unwrap_or(rules.wait_choices[0])))), Wait::All => None }
    }
    fn time(&self, rules: &MindRules, s: &MindSettings, turn: u32) -> Option<Time> {
        let (wait, pause, turn) = (self.wait(rules, s)?, self.pause(rules), turn.max(1));
        let spent = self.rested.map_or(0.0, |t| t.elapsed().as_secs_f64());
        let first = if self.run.is_some() { 0.0 } else { (pause - spent).abs() };
        let rest = |m: u32| match self.run { None => m.is_multiple_of(turn), Some(k) => m >= k && (m - k).is_multiple_of(turn) };
        Some(Time { quiet: (0..=rules.ahead_months as u32).map(|m| if m == 0 { first } else { self.took + if rest(m) { pause } else { 0.0 } }).collect(), wait })
    }
    fn next(&mut self) -> Option<Job> {
        let now = Instant::now();
        let mut n = 0;
        while n < self.queue.len() {
            let j = &self.queue[n];
            let Some(late) = self.slots.get(&j.key).filter(|s| s.number == j.number).map(|s| s.late) else { self.queue.remove(n); continue };
            let (most, slow) = j.lane.as_ref().and_then(|l| self.lanes.get(l)).copied().unwrap_or((usize::MAX, 0.0));
            if !late && self.until.is_some_and(|(d, t)| j.key.1 <= d && now + Duration::from_secs_f64(slow) > t) {
                let j = self.queue.remove(n).expect("job");
                self.slots.remove(&j.key);
                self.skipped.insert(j.key);
                continue;
            }
            let flying = self.flying.entry(j.lane.clone().unwrap_or_default()).or_default();
            if flying.len() >= most { n += 1; continue; }
            flying.insert(self.queue[n].number, now);
            self.sent += 1;
            self.air += 1;
            let j = self.queue.remove(n).expect("job");
            if let Some(s) = self.slots.get_mut(&j.key) { (s.sent, s.paid) = (true, true); }
            return Some(j);
        }
        None
    }
}

fn work(inner: Arc<(Mutex<Inner>, Condvar)>) {
    loop {
        let job = {
            let mut i = lock(&inner);
            let next = i.next();
            inner.1.notify_all();
            match next { Some(j) => j, None => { i.busy -= 1; return; } }
        };
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.by.answer(&job.ask)));
        let closed = done.as_ref().ok().and_then(|g| g.as_ref().err()).filter(|x| matches!(x, LlmError::BadKey | LlmError::NoCredit | LlmError::Network(_))).cloned();
        let got = done.unwrap_or(Err(LlmError::Network("the question broke down".into())));
        let speed = job.by.speed(job.ask.task, job.ask.small, job.ask.prefer.as_deref(), 0.0).filter(|v| v.answers > 0);
        let mut i = lock(&inner);
        let spare = i.spare;
        if let Some(v) = speed && let Some(l) = i.lanes.get_mut(&v.provider) { *l = (v.at_once, v.slow.max(v.mean * (1.0 + spare))); }
        if let Some(n) = i.flying.get_mut(job.lane.as_deref().unwrap_or_default()) { n.remove(&job.number); }
        if job.epoch == i.epoch {
            i.air -= 1;
            if let (Some(x), Some(l)) = (closed, &job.lane) { i.close(l, x); }
            let back = matches!(got, Err(LlmError::None | LlmError::NoKey | LlmError::BadKey | LlmError::NoCredit | LlmError::Budget)) && i.sent > 0;
            if back { i.sent -= 1; }
            match i.slots.get_mut(&job.key).filter(|s| s.number == job.number) { Some(s) => { s.paid = !back; s.got = Some(got); } None if back => {} None => i.wasted(&got) }
        }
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
        let _one = self.plans.planning.lock().unwrap_or_else(|e| e.into_inner());
        let e = &g.engine;
        let by = self.answers();
        if let Some(lines) = by.dated(e.world.date.0) {
            let mut i = lock(&self.plans.inner);
            if i.slots.keys().any(|k| k.1 == e.world.date) { return; }
            for (n, mut question) in recorded(e, &lines).into_iter().enumerate() {
                recall(&mut question, by.as_ref());
                let got = Some(by.answer(&question.ask));
                i.slots.insert((question.seat.clone(), e.world.date), Slot { number: n as u64, question, orders: Value::Null, got, sent: true, late: false, paid: false });
            }
            return;
        }
        let (rules, s) = (MindRules::of(&e.data), &e.world.settings.minds);
        let now = e.world.date;
        let turn = g.meta.players.iter().filter(|p| p.online).map(|p| p.turn_months).min().unwrap_or(1).max(1);
        let left = lock(&self.plans.inner).run.unwrap_or(turn);
        let mut seats: Vec<Key> = (0..=rules.ahead_months.min(left as i32 - 1)).flat_map(|m| { let date = now.plus(m); due_on(e, &[], date).into_iter().map(move |s| (s, date)) }).collect();
        let mut met = BTreeSet::new();
        seats.retain(|(s, _)| !s.kind.paced() || met.insert(s.clone()));
        if seats.is_empty() { return; }
        let range = Range::new(e, s);
        seats.sort_by_cached_key(|(s, date)| {
            let c = e.world.country(s.country);
            (!c.human(), range.rank(c), rules.importance.iter().position(|k| *k == s.kind), *date, std::cmp::Reverse((c.econ.m.gdp / c.econ.m.fx.max(1e-12) * 1e3) as u64), s.clone())
        });
        let mut speeds: BTreeMap<(MindKind, bool, String), Option<(String, usize, f64, f64)>> = BTreeMap::new();
        let lane: Vec<Option<(String, usize, f64, f64)>> = seats.iter().map(|(x, _)| {
            let (small, own) = (range.rank(e.world.country(x.country)) == Rank::Last, x.profile.clone().unwrap_or_default());
            speeds.entry((x.kind, small, own)).or_insert_with_key(|(k, small, own)| {
                by.open(task(*k)).ok()?;
                by.speed(task(*k), *small, Some(own.as_str()).filter(|p| !p.is_empty()), rules.answer_seconds).map(|v| (v.provider, v.at_once, v.mean, v.slow.max(v.mean * (1.0 + rules.spare_share))))
            }).clone()
        }).collect();
        let shut: BTreeMap<String, LlmError>;
        let fresh: Vec<(usize, Key, Option<String>, bool)> = {
            let mut i = lock(&self.plans.inner);
            let mut lost = vec![];
            i.slots.retain(|k, s| { let keep = s.orders == orders(e, &k.0); if !keep && s.paid && let Some(g) = s.got.take() { lost.push(g); } keep });
            for g in &lost { i.wasted(g); }
            i.shut.retain(|_, x| x.0.elapsed().as_secs_f64() < rules.shut_seconds);
            for (k, l) in seats.iter().zip(&lane) {
                if l.as_ref().is_some_and(|l| !i.shut.contains_key(&l.0)) && i.slots.get(k).is_some_and(|s| !s.paid && matches!(s.got, Some(Err(_)))) { i.slots.remove(k); }
            }
            shut = i.shut.iter().map(|(l, x)| (l.clone(), x.1.clone())).collect();
            let overdue: BTreeSet<Seat> = i.slots.iter().filter(|(k, s)| k.1 < now && s.got.is_none()).map(|(k, _)| k.0.clone()).collect();
            let wanted: Vec<(usize, &Key, Option<String>)> = seats.iter().enumerate().filter(|(_, k)| i.slots.get(*k).is_none_or(|s| !s.sent && s.got.is_none()) && !overdue.contains(&k.0)).map(|(n, k)| (n, k, lane[n].as_ref().map(|l| l.0.clone()))).collect();
            let lanes: BTreeMap<String, Lane> = lane.iter().flatten().map(|(id, hands, mean, slow)| {
                let mut l = Lane { hands: *hands, flying: vec![], mean: *mean, slow: *slow };
                l.flying = i.flying.get(id).into_iter().flat_map(|x| x.values()).map(|t| l.left(t.elapsed().as_secs_f64())).collect();
                (id.clone(), l)
            }).collect();
            i.lanes = lanes.iter().map(|(id, l)| (id.clone(), (l.hands, l.slow))).collect();
            i.spare = rules.spare_share;
            let wishes: Vec<Wish> = wanted.iter().map(|(_, k, l)| Wish { lane: l.clone(), month: k.1.months_since(now) as usize, late: k.0.kind.paced().then_some(rules.late_months as usize) }).collect();
            let time = i.time(rules, s, turn);
            let mut places = admit(&lanes, time.as_ref(), &wishes);
            for (x, place) in wishes.iter().zip(&mut places) { if x.lane.as_ref().is_some_and(|l| i.shut.contains_key(l)) { *place = Place::InTime; } }
            i.until = time.map(|t| (now, Instant::now() + Duration::from_secs_f64(t.quiet[0] + t.wait)));
            i.skipped.clear();
            let mut fresh = vec![];
            for ((n, key, lane), place) in wanted.into_iter().zip(places) {
                if place == Place::None {
                    i.slots.remove(key);
                    i.skipped.insert(key.clone());
                } else if let Some(s) = i.slots.get_mut(key) {
                    s.late = place == Place::Late;
                    let number = s.number;
                    if let Some(j) = i.queue.iter_mut().find(|j| j.number == number) { j.order = n; }
                } else { fresh.push((n, key.clone(), lane, place == Place::Late)); }
            }
            i.again = Some(Instant::now() + Duration::from_secs(if fresh.is_empty() { 10 } else { 2 }));
            fresh
        };
        let new: Vec<_> = fresh.into_par_iter().filter_map(|(n, (s, date), lane, late)| { let mut q = question(e, &s)?; q.ask.date = date.0; if date > now { let say = |d: Date| format!("{}-{:02}", d.year(), d.month()); ni_llm::prompts::ahead(&mut q.ask.request, &say(now), &say(date)); } Some((n, lane, late, q)) }).map(|(n, lane, late, mut q)| { recall(&mut q, by.as_ref()); let closed = by.open(q.ask.task).err().or_else(|| lane.as_ref().and_then(|l| shut.get(l)).cloned()).map(Err); (n, lane, late, q, closed) }).collect();
        let mut i = lock(&self.plans.inner);
        for (order, lane, late, question, got) in new {
            let key = (question.seat.clone(), Date(question.ask.date));
            i.asked += 1;
            let (number, epoch) = (i.asked, i.epoch);
            if got.is_none() { i.queue.push_back(Job { number, key: key.clone(), ask: question.ask.clone(), by: by.clone(), lane, order, epoch }); }
            let orders = orders(e, &key.0);
            i.slots.insert(key, Slot { number, question, orders, sent: got.is_some(), got, late, paid: false });
        }
        i.queue.make_contiguous().sort_by_key(|j| (j.key.1, j.key.0.kind.paced(), j.order));
        for _ in i.busy..by.hands().unwrap_or(rules.workers).min(i.busy + i.queue.len()) { i.busy += 1; let inner = self.plans.inner.clone(); std::thread::spawn(move || work(inner)); }
    }
    pub fn fill_room(&self) {
        if !self.plans.idle() || self.busy() { return; }
        if let Some(g) = self.read().as_ref().filter(|g| g.engine.at_rest()) { self.plan_ahead(g); }
    }
    pub fn await_plans(&self) {
        { let mut i = lock(&self.plans.inner); if let Some(t) = i.rested.take() { i.pauses.push_back(t.elapsed().as_secs_f64()); if i.pauses.len() > 5 { i.pauses.pop_front(); } } if i.run.is_none() { i.run = Some(1); } }
        let Ok((date, rules, settings, wait)) = self.with(|g| { self.plan_ahead(g); let (r, s) = (MindRules::of(&g.engine.data), &g.engine.world.settings.minds); Ok((g.engine.world.date, r, s.clone(), s.wait)) }) else { return };
        let taped = self.plans.taped();
        let mut i = lock(&self.plans.inner);
        i.hurry = false;
        let began = Instant::now();
        let until = if taped { Some(rules.patience_seconds) } else { i.wait(rules, &settings) }.map(|s| began + Duration::from_secs_f64(s));
        i.until = until.filter(|_| !taped).map(|t| (date, t));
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
    pub fn queued(&self) -> usize { lock(&self.plans.inner).queue.len() }
    pub fn waiting(&self) -> usize { lock(&self.plans.inner).slots.values().filter(|s| s.got.is_none()).count() }
    pub fn apply_plans(&self, g: &mut Game) {
        let date = g.engine.world.date;
        let patience = MindRules::of(&g.engine.data).late_months;
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        let mut tally = Tally { date, ..Default::default() };
        let taped = self.plans.taped();
        let now = {
            let mut i = lock(&self.plans.inner);
            let order: Vec<Seat> = if taped { let mut v: Vec<(u64, Seat)> = i.slots.iter().map(|(k, s)| (s.number, k.0.clone())).collect(); v.sort(); v.into_iter().map(|x| x.1).collect() } else {
                let mut v = due(&g.engine, &[]);
                let known: BTreeSet<Seat> = v.iter().cloned().collect();
                v.extend(i.slots.iter().filter(|(k, s)| k.1 == date && s.sent && !known.contains(&k.0) && super::firm::stands(&g.engine, &k.0)).map(|(k, _)| k.0.clone()));
                v
            };
            let mut now: Vec<(Question, Got, bool)> = vec![];
            for seat in order {
                let key = (seat, date);
                let lost = !key.0.kind.paced();
                if i.slots.get(&key).is_some_and(|s| s.got.is_none() && !s.sent && !s.late) { i.slots.remove(&key); i.skipped.insert(key.clone()); }
                match i.slots.get(&key) {
                    Some(s) => { tally.ready += 1; if s.got.is_none() { tally.missed += 1; } }
                    None if i.skipped.contains(&key) => { tally.ready += 1; tally.room += 1; }
                    None if i.slots.iter().any(|(k, s)| k.0 == key.0 && k.1 < date && s.got.is_none()) => tally.held += 1,
                    None => {}
                }
                if i.slots.get(&key).is_some_and(|s| s.got.is_some() || lost) { let s = i.slots.remove(&key).expect("slot"); let paid = s.paid && s.got.is_some(); now.push((s.question, s.got.unwrap_or(Err(LlmError::Timeout)), paid)); }
            }
            let fresh: BTreeSet<Seat> = now.iter().map(|x| x.0.seat.clone()).collect();
            let old: Vec<Key> = i.slots.keys().filter(|k| k.1 < date).cloned().collect();
            let held: BTreeSet<Seat> = if old.is_empty() { BTreeSet::new() } else { seats(&g.engine, &g.engine.world.settings.minds, &[]).into_iter().collect() };
            for key in old.into_iter().rev() {
                let gone = fresh.contains(&key.0) || !held.contains(&key.0) && !super::firm::stands(&g.engine, &key.0) || now.iter().any(|x| x.0.seat == key.0);
                let over = date.months_since(key.1) >= patience;
                if !gone && !over && i.slots[&key].got.is_none() { continue; }
                let s = i.slots.remove(&key).expect("slot");
                if gone && s.paid && let Some(g) = &s.got { i.wasted(g); }
                if gone || s.got.is_none() && !s.sent { continue; }
                if s.got.is_some() { *counts.entry("late").or_default() += 1; }
                let paid = s.paid && s.got.is_some();
                now.push((s.question, s.got.unwrap_or(Err(LlmError::Timeout)), paid));
            }
            i.until = None;
            tally.sent = std::mem::take(&mut i.sent);
            tally.unused = std::mem::take(&mut i.unused);
            tally.failed = std::mem::take(&mut i.failed);
            tally.open = i.air + i.slots.values().filter(|s| s.paid && s.got.is_some()).count() as u32;
            tally.before = std::mem::replace(&mut i.open, tally.open);
            now
        };
        for (question, got, paid) in &now {
            let by = settle(&mut g.engine, question, got);
            *counts.entry(by.id()).or_default() += 1;
            if *paid && by != Decider::Model { if got.is_ok() && by == Decider::Silent { tally.unused += 1; } else { tally.failed += 1; } }
            if by == Decider::Model { if question.ask.date == date.0 { tally.model += 1; } else { tally.late += 1; } }
        }
        tally.other = tally.ready.saturating_sub(tally.model + tally.missed + tally.room);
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
