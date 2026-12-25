use ni_core::prelude::*;
use ni_llm::{Hub, Task, config::LOCAL_ID, config_dir};
use ni_server::scenario::draft;
use std::{path::PathBuf, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.first().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/premises.json"));
    let only = args.get(1).cloned();
    let hub = Hub::open(config_dir());
    if !hub.ready(Task::Scenario) { eprintln!("no model is set up; choose one in the settings of the game or point NI_CONFIG to a folder with its settings"); std::process::exit(1); }
    let small = hub.first(Task::Scenario).as_deref() == Some(LOCAL_ID);
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap_or_else(|e| { eprintln!("game data: {e}"); std::process::exit(1) }));
    let e = ni_server::new_engine(data.clone(), 1, "en");
    let cases: Vec<Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| { eprintln!("{}: not a list of premises", file.display()); std::process::exit(1) });
    let (mut tried, mut unaided, mut sound, mut faithful) = (0, 0, 0, 0);
    for c in cases.iter().filter(|c| only.as_ref().is_none_or(|k| c["id"] == *k)) {
        let premise = c["premise"].as_str().unwrap_or_default();
        tried += 1;
        println!("{} — {premise}", c["id"].as_str().unwrap_or_default());
        match draft::draft(&hub, data.clone(), draft::brief(&e, premise, small), premise, None, c["lang"].as_str().unwrap_or("en")) {
            Err(e) => println!("  no draft: {e}"),
            Ok(r) => {
                let lost = draft::missing(&r["scenario"], &c["expect"]["steps"]);
                let fits = r["sound"] == c["expect"].get("sound").cloned().unwrap_or(json!(true));
                unaided += usize::from(r["unaided"] == true);
                sound += usize::from(fits);
                faithful += usize::from(fits && lost.is_empty());
                println!("  rounds {}, sound {}, expected steps missing {}", r["rounds"], r["sound"], if lost.is_empty() { "none".into() } else { lost.join(" ") });
                println!("  reading: {}", r["reading"].as_str().unwrap_or_default());
                for x in r["impossible"].as_array().into_iter().flatten() { println!("  not possible: {} — {}", x["what"].as_str().unwrap_or_default(), x["why"].as_str().unwrap_or_default()); }
            }
        }
    }
    println!("{tried} premises: {unaided} drafts passed the checker unaided, {sound} ended as expected, {faithful} with every expected step");
}
