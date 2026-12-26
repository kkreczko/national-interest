use ni_server::records::{self, Bench, Setting};
use std::path::Path;

const HELP: &str = "records run <folder> <all or cases separated by commas> [seconds] [asleep or whole] [threads] [any]: plays the pieces that are missing or were made by other code
records table <folder> [all or cases]: prints the model beside the record
records accept <folder> [all or cases]: writes the verdicts to crates/ni-server/records, and the table when all cases are named
records paths <folder> [all or cases]: prints the effects by quarter
records worlds <folder> [all or cases] [asleep or whole]: prints the fingerprint of every prepared world, to see whether two folders began alike
records sources: prints where every record comes from";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let all = records::cases(&records::home().join("cases")).unwrap_or_else(|e| stop(&e));
    let wanted = |names: Option<&str>| -> Vec<records::Case> {
        let Some(names) = names.filter(|x| *x != "all") else { return all.clone() };
        names.split(',').map(|n| all.iter().find(|c| c.id == n).cloned().unwrap_or_else(|| stop(&format!("there is no case {n}; known: {}", all.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "))))).collect()
    };
    let setting = args.iter().find_map(|x| match x.as_str() { "asleep" => Some(Setting::Asleep), "whole" => Some(Setting::Whole), _ => None });
    match (arg(0), arg(1)) {
        (Some("run"), Some(folder)) => {
            let mut b = Bench::new(wanted(arg(2)), Path::new(folder));
            b.any = args.iter().any(|x| x == "any");
            let seconds = arg(3).and_then(|x| x.parse().ok()).unwrap_or(270.0);
            let hands = args.iter().skip(4).find_map(|x| x.parse().ok()).unwrap_or(4);
            let starts = b.starts(setting);
            if starts.len() > 1 {
                let began = std::time::Instant::now();
                for start in starts {
                    let rest = seconds - began.elapsed().as_secs_f64();
                    if rest < 20.0 { println!("no time is left for the cases that start in {start}"); break; }
                    let names: Vec<&str> = b.cases.iter().filter(|c| c.start == start).map(|c| c.id.as_str()).collect();
                    let mut own: Vec<String> = vec!["run".into(), folder.into(), names.join(","), format!("{rest:.0}")];
                    own.extend(args.iter().skip(4).cloned());
                    let ended = std::env::current_exe().and_then(|p| std::process::Command::new(p).args(own).status()).unwrap_or_else(|e| stop(&e.to_string()));
                    if !ended.success() { std::process::exit(1); }
                }
                println!("{} pieces left in all", b.left(setting).len());
                return;
            }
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
        (Some("worlds"), Some(folder)) => for (c, s, f) in Bench::new(wanted(arg(2)), Path::new(folder)).worlds(setting).unwrap_or_else(|e| stop(&e)) { println!("{f:016x} {c} {}", s.id()); },
        (Some("sources"), _) => println!("{}", records::sources(&Bench::new(wanted(arg(1)), Path::new("."))).unwrap_or_else(|e| stop(&e))),
        _ => println!("{HELP}"),
    }
}
fn stop(x: &str) -> ! { eprintln!("{x}"); std::process::exit(2) }
