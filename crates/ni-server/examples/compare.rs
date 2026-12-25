use ni_core::prelude::*;
use ni_server::lab;
use std::{path::PathBuf, sync::Arc};

const WORLD: [&str; 7] = ["output", "trade", "trade_real", "inflation", "unemployment", "stock", "fear"];
const STATE: [&str; 7] = ["gdp_real", "inflation", "unemployment", "exports", "fx", "stock_index", "made.chip_ind"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "compare <family> [years] [runs] [folder] [scenario,scenario]";
    let base = GameData::load(&GameData::locate()).expect("data");
    let Some(id) = args.first() else { println!("{usage}"); for f in ni_server::scenario::shelf::families(&base) { println!("{}: {} ({})", f.id, f.name.en, f.scenarios.join(", ")); } return };
    let wanted: Option<Vec<String>> = args.get(4).map(|v| v.split(',').map(str::to_string).collect());
    let (mut plan, stories) = lab::family(&base, id, wanted.as_deref(), "en").expect("family");
    if let Some(n) = args.get(1) { plan.years = n.parse().expect("years"); }
    if let Some(n) = args.get(2) { plan.runs = n.parse().expect("runs"); }
    let start = plan.start.unwrap_or(base.start);
    let data = Arc::new(if start == base.start { base } else { GameData::load_start(&GameData::locate(), start).expect("start") });
    let folder = args.get(3).map_or_else(|| PathBuf::from("target/compare"), PathBuf::from);
    std::fs::create_dir_all(&folder).expect("folder");
    let began = std::time::Instant::now();
    let tell = |done: u32, total: u32, b: usize| if done % 12 == 0 { eprintln!("{done}/{total} months, {} ({:.0} s)", plan.branches[b].name, began.elapsed().as_secs_f64()); };
    let r = lab::compare(data, &stories, &plan, "en", || true, tell).expect("comparison");
    std::fs::write(folder.join(format!("{id}.csv")), lab::csv(&r)).expect("csv");
    std::fs::write(folder.join(format!("{id}.json")), serde_json::to_vec(&r).expect("json")).expect("report");
    for x in &r.runs { for why in &x.refused { println!("{} (seed {}): {why}", plan.branches[x.branch].name, x.seed); } }
    let s = lab::summary(&r);
    let names: Vec<&str> = plan.branches.iter().map(|b| b.name.as_str()).collect();
    println!("\n{} years, {} seeds; average over the period, change against “{}”\n", plan.years, plan.runs, names[0]);
    for (i, n) in names.iter().enumerate() { println!("{}. {n}", i + 1); }
    let row = |area: &str, key: &str| {
        let Some(v) = s["table"][area][key].as_array() else { return };
        let at = |b: usize, k: &str| v[b][k].as_f64().unwrap_or(0.0);
        let share = ["inflation", "unemployment", "growth", "fear"].contains(&key);
        let cells: Vec<String> = (0..v.len()).map(|b| match (b, share) { (0, true) => format!("{:.1}%", at(0, "average") * 100.0), (0, false) => format!("{:.4}", at(0, "average")), (_, true) => format!("{:+.1}", (at(b, "average") - at(0, "average")) * 100.0), _ => format!("{:+.1}%", (at(b, "average") / at(0, "average").abs().max(1e-12) - 1.0) * 100.0) }).collect();
        println!("{area:10} {key:26} {}", cells.iter().map(|c| format!("{c:>12}")).collect::<String>());
    };
    for k in WORLD { row("world", k); }
    for k in s["table"]["world"].as_object().into_iter().flatten().map(|x| x.0).filter(|k| k.starts_with("made.") || k.starts_with("price.")) { row("world", k); }
    for c in &plan.countries { for k in STATE { row(c, k); } for k in s["table"][c].as_object().into_iter().flatten().map(|x| x.0).filter(|k| k.starts_with("sector.")) { row(c, k); } }
    for k in s["table"][lab::EXCHANGES].as_object().into_iter().flatten().map(|x| x.0) { row(lab::EXCHANGES, k); }
}
