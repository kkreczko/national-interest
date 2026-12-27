use ni_core::prelude::*;
use ni_server::lab;
use std::{path::PathBuf, sync::Arc};

const WORLD: [&str; 7] = ["output", "trade", "trade_real", "inflation", "unemployment", "stock", "fear"];
const STATE: [&str; 7] = ["gdp_real", "inflation", "unemployment", "exports", "fx", "stock_index", "made.chip_ind"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "compare <family> [years] [runs] [folder] [scenario,scenario]; a file named “stop” in the folder ends the run and keeps what is ready\ncompare minds <answers.json> [years] [runs] [folder]; the same world with the rules alone and with recorded answers of models";
    let base = GameData::load(&GameData::locate()).expect("data");
    let Some(id) = args.first() else { println!("{usage}"); for f in ni_server::scenario::shelf::families(&base) { println!("{}: {} ({})", f.id, f.name.en, f.scenarios.join(", ")); } return };
    let tape: Option<ni_server::minds::Tape> = (id == "minds").then(|| serde_json::from_slice(&std::fs::read(args.get(1).expect("a file with answers")).expect("answers")).expect("answers"));
    let args: Vec<String> = if tape.is_some() { args.iter().skip(1).cloned().collect() } else { args.clone() };
    let id = if tape.is_some() { "minds" } else { args[0].as_str() };
    let wanted: Option<Vec<String>> = args.get(4).map(|v| v.split(',').map(str::to_string).collect());
    let (mut plan, stories) = match &tape { Some(t) => (lab::minds_plan(t), vec![]), None => lab::family(&base, id, wanted.as_deref(), "en").expect("family") };
    if let Some(n) = args.get(1) { plan.years = n.parse().expect("years"); }
    if let Some(n) = args.get(2) { plan.runs = n.parse().expect("runs"); }
    let start = plan.start.unwrap_or(base.start);
    let data = Arc::new(if start == base.start { base } else { GameData::load_start(&GameData::locate(), start).expect("start") });
    let folder = args.get(3).map_or_else(|| PathBuf::from("target/compare"), PathBuf::from);
    std::fs::create_dir_all(&folder).expect("folder");
    let began = std::time::Instant::now();
    let tell = |done: u32, total: u32, b: usize| if done % 12 == 0 { eprintln!("{done}/{total} months, {} ({:.0} s)", plan.branches[b].name, began.elapsed().as_secs_f64()); };
    let wait = || !folder.join("stop").exists();
    let r = match &tape { Some(t) => lab::answered(data, t, &plan, "en", wait, tell), None => lab::compare(data, &stories, &plan, "en", wait, tell) }.expect("comparison");
    std::fs::write(folder.join(format!("{id}.csv")), lab::csv(&r)).expect("csv");
    std::fs::write(folder.join(format!("{id}.json")), serde_json::to_vec(&r).expect("json")).expect("report");
    for x in &r.runs { for why in &x.refused { println!("{} (seed {}): {why}", plan.branches[x.branch].name, x.seed); } }
    if tape.is_some() { decided(&r); }
    let s = lab::summary(&r);
    let names: Vec<&str> = plan.branches.iter().map(|b| b.name.as_str()).collect();
    println!("\n{} years, {} seeds; average over the period, change against “{}”\n", plan.years, plan.runs, names[0]);
    for (i, n) in names.iter().enumerate() { println!("{}. {n}", i + 1); }
    let sure = plan.runs >= 3 && !r.cancelled;
    println!("“·” = within the noise of the placebo, or not the same sign on every seed{}\n", if sure { "" } else { "; fewer than three full repetitions, so nothing can be told from the noise" });
    let row = |area: &str, key: &str| {
        let Some(v) = s["table"][area][key].as_array() else { return };
        let points = v[0]["effect"]["points"] == true;
        let say = |x: f64| if points { format!("{:+.2}", x * 100.0) } else { format!("{:+.1}%", x * 100.0) };
        let base = v[0]["average"].as_f64().unwrap_or(0.0);
        let mut line = if points { format!("{:>12.2}%", base * 100.0) } else { format!("{base:>13.3}") };
        for (b, x) in v.iter().enumerate().skip(1) {
            let e = &x["effect"]["average"];
            let cell = if plan.branches[b].placebo { format!("±{}", say(e["noise"].as_f64().unwrap_or(0.0)).trim_start_matches('+')) } else if e["real"] == true { say(e["value"].as_f64().unwrap_or(0.0)) } else if sure { "·".into() } else { format!("({})", say(e["value"].as_f64().unwrap_or(0.0))) };
            line += &format!("{cell:>12}");
        }
        println!("{area:10} {key:26} {line}");
    };
    for k in WORLD { row("world", k); }
    for k in s["table"]["world"].as_object().into_iter().flatten().map(|x| x.0).filter(|k| k.starts_with("made.") || k.starts_with("price.")) { row("world", k); }
    for c in &plan.countries { for k in STATE { row(c, k); } for k in s["table"][c].as_object().into_iter().flatten().map(|x| x.0).filter(|k| k.starts_with("sector.")) { row(c, k); } }
    for k in s["table"][lab::EXCHANGES].as_object().into_iter().flatten().map(|x| x.0) { row(lab::EXCHANGES, k); }
}

fn decided(r: &lab::Report) {
    for x in r.runs.iter().filter(|x| x.branch == lab::ANSWERS) {
        let count = |k: &str| x.decisions.iter().filter(|d| d["by"] == k).count();
        let other: Vec<&Value> = x.decisions.iter().filter(|d| d["differs"] == true).collect();
        println!("\nseed {}: {} decisions, {} taken by a model, {} of them other than the rules; no answer {}, not valid {}, out of budget {}, no model {}", x.seed, x.decisions.len(), count("model"), other.len(), count("silent"), count("invalid"), count("budget"), count("off"));
        let list = |v: &Value| { let s = v.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("; "); if s.is_empty() { "nothing".to_string() } else { s } };
        for d in other { println!("{} {} {} {}: {} | rules: {} | {}", d["date"].as_str().unwrap_or_default(), d["country"].as_str().unwrap_or_default(), d["kind"].as_str().unwrap_or_default(), d["field"].as_str().unwrap_or_default(), list(&d["chosen"]), list(&d["rules"]), list(&d["reasons"])); }
    }
}
