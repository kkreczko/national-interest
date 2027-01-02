use ni_core::prelude::*;
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().expect("the folder of saves"));
    let iso = args.get(1).cloned().unwrap_or("POL".into());
    let turn: usize = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(3);
    let months: usize = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(24);
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let shared = ni_server::game::Shared::new(data.clone(), dir.clone(), dir.join("llm"));
    shared.new_game(&json!({"mode": "play", "country": iso, "lang": "en", "turn_months": turn, "seed": 1, "name": "Turns"})).expect("game");
    let mut g = shared.write();
    let e = &mut g.as_mut().expect("game").engine;
    let c = data.find_country(&iso).expect("country");
    let mut known: BTreeSet<String> = BTreeSet::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let (mut turns, mut all, mut situations, mut bare, mut dry) = (0, 0, 0, 0, 0);
    let mut slow = 0;
    for _ in 0..months.div_ceil(turn) {
        let at = std::time::Instant::now();
        let list = e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": "en"})).expect("inbox")["calls"].as_array().unwrap().clone();
        slow = slow.max(at.elapsed().as_millis());
        let fresh: Vec<&Value> = list.iter().filter(|k| k["handled"] == json!(false) && !known.contains(k["id"].as_str().unwrap())).collect();
        let own = fresh.iter().filter(|k| k["situation"] == json!(true)).count();
        println!("\n{}-{:02}: {} waiting, {} new, {} of them situations, capital {:.0}", e.world.date.year(), e.world.date.month(), list.len(), fresh.len(), own, e.world.country(c).politics.capital);
        for k in &fresh {
            println!("  {:<24} {} | {}", k["id"].as_str().unwrap(), k["title"].as_str().unwrap(), k["brief"]["hangs"].as_str().unwrap_or_default());
            *kinds.entry(format!("{}{}", k["class"].as_str().unwrap(), if k["situation"] == json!(true) { format!(" ({})", k["id"].as_str().unwrap().split(':').next().unwrap()) } else { String::new() })).or_default() += 1;
        }
        turns += 1;
        all += fresh.len();
        situations += own;
        bare += usize::from(own == 0);
        dry += usize::from(fresh.is_empty());
        for k in &list {
            let id = k["id"].as_str().unwrap().to_string();
            known.insert(id.clone());
            let reply = k["advice"]["reply"].as_str().map(String::from);
            if let Some(r) = reply { if let Err(x) = e.execute(Command::new(c, Source::Player, "cabinet.decide", json!({"call": id, "reply": r}))) { println!("    {id} {r}: {x}"); } }
        }
        for _ in 0..turn { e.step_month(&[]); }
    }
    println!("\n{iso}: {turns} turns of {turn} months, {:.1} new matters a turn, {situations} situations, {bare} turns without a situation, {dry} turns without any matter, the slowest inbox {slow} ms\n{kinds:?}", all as f64 / turns as f64);
}
