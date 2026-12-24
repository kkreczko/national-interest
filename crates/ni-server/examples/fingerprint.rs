use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(1);
    let months: usize = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(6);
    let start: i32 = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    println!("{start} seed {seed} month 0: {:016x}", e.fingerprint());
    for m in 1..=months { e.step_month(&[]); println!("{start} seed {seed} month {m}: {:016x}", e.fingerprint()); }
}
