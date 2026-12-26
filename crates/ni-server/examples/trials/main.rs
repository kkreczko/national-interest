use ni_core::prelude::*;
use ni_server::lab;
use serde::Deserialize;
use std::{path::Path, sync::Arc};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Trial { start: i32, seed: u64, warm: u32, setup: Vec<lab::Step>, plan: lab::Plan }
impl Default for Trial { fn default() -> Self { Trial { start: ni_core::genesis::START_YEAR, seed: 1, warm: 3, setup: vec![], plan: lab::Plan::default() } } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, folder, ..] = &args[..] else { println!("trials <file.json> <folder> [years] [runs]: prepares one world, forks it by branch and seed, writes the report of the lab"); return };
    let mut t: Trial = serde_json::from_slice(&std::fs::read(file).expect("trial file")).expect("trial");
    if let Some(n) = args.get(2) { t.plan.years = n.parse().expect("years"); }
    if let Some(n) = args.get(3) { t.plan.runs = n.parse().expect("runs"); }
    let data = Arc::new(GameData::load_start(&GameData::locate(), t.start).expect("start"));
    let began = std::time::Instant::now();
    let (systems, brain) = ni_server::chosen(&t.plan.awake).expect("systems");
    let mut e = Engine::new(data.clone(), systems, brain, t.seed, "en");
    let run = |e: &mut Engine, s: &lab::Step| if let Err(x) = lab::perform(e, s) { println!("setup {} in {}: {x}", s.action, s.country.as_deref().unwrap_or_default()); };
    for m in 0..t.warm {
        for s in t.setup.iter().filter(|s| s.after == m) { run(&mut e, s); }
        e.step_month(&[]);
    }
    for s in t.setup.iter().filter(|s| s.after >= t.warm) { run(&mut e, s); }
    let packed = Engine::pack(&e.raw().expect("raw")).expect("pack");
    eprintln!("world ready in {:.0} s, {} KB", began.elapsed().as_secs_f64(), packed.len() >> 10);
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder).expect("folder");
    let tell = |done: u32, total: u32, b: usize| if done % 12 == 0 { eprintln!("{done}/{total} months, {} ({:.0} s)", t.plan.branches[b].name, began.elapsed().as_secs_f64()); };
    let r = lab::execute(data.clone(), &packed, e.world.date, &t.plan, || !folder.join("stop").exists(), tell).expect("experiment");
    for x in &r.runs { for why in &x.refused { println!("{} (seed {}): {why}", t.plan.branches[x.branch].name, x.seed); } }
    let name = Path::new(file).file_stem().and_then(|x| x.to_str()).unwrap_or("trial");
    std::fs::write(folder.join(format!("{name}.json")), serde_json::to_vec(&r).expect("json")).expect("report");
}
