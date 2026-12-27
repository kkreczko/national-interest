use ni_core::prelude::*;
use std::{net::TcpListener, path::PathBuf, process::exit, sync::Arc};

const HELP: &str = "ni-server [serve] [--port 7777] [--host 127.0.0.1] [--token PASSWORD] [--saves DIRECTORY] [--alone SECONDS [--child]]
ni-server batch [--start 2027] [--years 10] [--seeds 1,2,3] [--llm POL,DEU] [--check] [--out report.json]
Variables: NI_DATA (game data), NI_CONFIG (model settings), NI_KEY_<PROVIDER> (API key)
Laboratory: NI_AWAKE=economy,society or NI_ASLEEP=military,nations puts the other systems to sleep, NI_BRAIN=idle stops the decisions of states";

fn main() {
    let owner = ni_server::net::parent();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--help" || a == "-h") { println!("{HELP}"); return; }
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap_or_else(|e| { eprintln!("game data: {e}"); exit(1) }));
    if args.first().is_some_and(|a| a == "batch") {
        let data = match opt("--start").and_then(|x| x.parse().ok()) { Some(y) => Arc::new(GameData::load_start(&data.root, y).unwrap_or_else(|e| { eprintln!("game data: {e}"); exit(1) })), None => data };
        let o = ni_server::batch::Options { years: opt("--years").and_then(|x| x.parse().ok()).unwrap_or(10), seeds: opt("--seeds").unwrap_or("1".into()).split(',').filter_map(|x| x.parse().ok()).collect(), llm: opt("--llm").map(|x| x.split(',').map(str::to_string).collect()).unwrap_or_default(), check: args.iter().any(|a| a == "--check") };
        let hub = (!o.llm.is_empty()).then(|| ni_llm::Hub::open(ni_llm::config_dir()));
        match ni_server::batch::report(&data, &o, hub.as_ref()) {
            Ok(r) => match opt("--out") { Some(f) => std::fs::write(&f, serde_json::to_string_pretty(&r).unwrap_or_default()).unwrap_or_else(|e| { eprintln!("{f}: {e}"); exit(1) }), None => println!("{r:#}") },
            Err(e) => { eprintln!("{e}"); exit(1) }
        }
        return;
    }
    let host = opt("--host").unwrap_or("127.0.0.1".into());
    let port: u16 = opt("--port").and_then(|x| x.parse().ok()).unwrap_or(7777);
    let token = opt("--token");
    if token.is_none() && !["127.0.0.1", "localhost", "::1"].contains(&host.as_str()) { eprintln!("A server reachable from the network needs --token"); exit(1); }
    let saves = opt("--saves").map(PathBuf::from).unwrap_or_else(|| ni_llm::config_dir().join("saves"));
    let l = TcpListener::bind((host.as_str(), port)).unwrap_or_else(|e| { eprintln!("port {port}: {e}"); exit(1) });
    let asleep = ni_server::asleep();
    if !asleep.is_empty() { eprintln!("laboratory: asleep {}", asleep.join(", ")); }
    println!("READY {}", l.local_addr().map(|a| a.port()).unwrap_or(port));
    let shared = ni_server::game::Shared::new(data, saves, ni_llm::config_dir());
    if let Some(n) = opt("--alone").and_then(|x| x.parse().ok()) { ni_server::net::leave_when_alone(shared.clone(), n, args.iter().any(|a| a == "--child").then_some(owner)); }
    ni_server::net::serve(shared, l, token);
}
