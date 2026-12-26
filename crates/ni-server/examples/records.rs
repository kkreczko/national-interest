use ni_server::records::{self, Bench, Setting};
use std::path::Path;

const HELP: &str = "records run <folder> <all or cases separated by commas> [seconds] [asleep or whole] [threads] [any]: plays the pieces that are missing or were made by other code
records table <folder> [all or cases]: prints the model beside the record
records accept <folder> [all or cases]: writes the verdicts to crates/ni-server/records, and the table when all cases are named
records paths <folder> [all or cases]: prints the effects by quarter
records sources: prints where every record comes from";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let all = records::cases(&records::home().join("cases")).unwrap_or_else(|e| stop(&e));
    let wanted = |names: Option<&str>| -> Vec<records::Case> {
        let Some(names) = names.filter(|x| *x != "all") else { return all.clone() };
        names.split(',').map(|n| all.iter().find(|c| c.id == n).cloned().unwrap_or_else(|| stop(&format!("there is no case {n}; known: {}", all.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "))))).collect()
    };
    match (arg(0), arg(1)) {
        (Some("run"), Some(folder)) => {
            let mut b = Bench::new(wanted(arg(2)), Path::new(folder));
            b.any = args.iter().any(|x| x == "any");
            let setting = args.iter().find_map(|x| match x.as_str() { "asleep" => Some(Setting::Asleep), "whole" => Some(Setting::Whole), _ => None });
            let seconds = arg(3).and_then(|x| x.parse().ok()).unwrap_or(270.0);
            let hands = args.iter().skip(4).find_map(|x| x.parse().ok()).unwrap_or(4);
            let left = b.run(setting, seconds, hands, |x| println!("{x}")).unwrap_or_else(|e| stop(&e));
            println!("{left} pieces left{}", if left > 0 { ", run the same command again" } else { "" });
        }
        (Some("table" | "accept"), Some(folder)) => {
            let b = Bench::new(wanted(arg(2)), Path::new(folder));
            let rows = b.rows().unwrap_or_else(|e| stop(&e));
            let mut kept = records::verdicts();
            println!("{}", records::table(&b, &rows, &kept));
            let mixed: std::collections::BTreeSet<&String> = rows.iter().flat_map(|r| &r.code).collect();
            if mixed.len() > 1 { println!("The pieces were made by {} different builds.", mixed.len()); }
            if arg(0) == Some("accept") {
                if arg(2).is_none_or(|x| x == "all") { kept.clear(); }
                for r in &rows { match &r.result { Ok(j) => { kept.insert(r.key.clone(), records::Entry { verdict: j.verdict, model: (j.model * 1e4).round() / 1e4 }); } Err(x) => stop(&format!("{}: {x}", r.key)) } }
                records::keep(&kept).unwrap_or_else(|e| stop(&e));
                if arg(2).is_none_or(|x| x == "all") { std::fs::write(records::home().join("table.md"), format!("{}\n", records::table(&b, &rows, &kept).trim_end())).unwrap_or_else(|e| stop(&e.to_string())); }
            }
        }
        (Some("paths"), Some(folder)) => println!("{}", records::paths(&Bench::new(wanted(arg(2)), Path::new(folder))).unwrap_or_else(|e| stop(&e))),
        (Some("sources"), _) => println!("{}", records::sources(&Bench::new(wanted(arg(1)), Path::new("."))).unwrap_or_else(|e| stop(&e))),
        _ => println!("{HELP}"),
    }
}
fn stop(x: &str) -> ! { eprintln!("{x}"); std::process::exit(2) }
