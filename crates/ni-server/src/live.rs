use crate::game::Shared;
use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};

#[derive(Default)]
pub struct Running(Mutex<BTreeMap<(u8, String), Arc<AtomicBool>>>);
impl Running {
    fn all(&self) -> std::sync::MutexGuard<'_, BTreeMap<(u8, String), Arc<AtomicBool>>> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn begin(&self, player: u8, of: &str) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        if let Some(old) = self.all().insert((player, of.into()), stop.clone()) { old.store(true, Ordering::SeqCst); }
        stop
    }
    pub fn stop(&self, player: u8, of: &str) -> bool { self.all().remove(&(player, of.into())).is_some_and(|x| !x.swap(true, Ordering::SeqCst)) }
    pub fn stop_all(&self) { for x in std::mem::take(&mut *self.all()).into_values() { x.store(true, Ordering::SeqCst); } }
}

pub struct Tell<'a> { pub say: &'a (dyn Fn(&str, Value) + Sync), pub stop: Arc<AtomicBool> }
impl Tell<'_> {
    pub fn nobody() -> Tell<'static> { Tell { say: &|_, _| {}, stop: Arc::default() } }
    pub fn stopped(&self) -> bool { self.stop.load(Ordering::SeqCst) }
}

const LOOK: std::time::Duration = std::time::Duration::from_millis(50);
impl Shared {
    pub fn carry_out(&self, cmd: Command, tell: &Tell) -> Result<Outcome, String> {
        loop {
            if tell.stopped() { return Err("stopped by the player".into()); }
            let done = self.with_idle(|g| Ok(if tell.stopped() { Err("stopped by the player".into()) } else { g.engine.execute(cmd.clone()) }));
            match done { Ok(r) => return r, Err(_) if self.read().is_some() => std::thread::sleep(LOOK), Err(e) => return Err(e) }
        }
    }
}
