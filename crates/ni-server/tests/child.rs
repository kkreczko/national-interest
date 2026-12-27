#![cfg(unix)]
use std::{io::{BufRead, BufReader}, process::{Command, Stdio}, time::{Duration, Instant}};

fn alive(pid: &str) -> bool { std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z ")) }

#[test]
fn a_server_started_by_a_client_goes_when_the_client_dies() {
    if !std::path::Path::new("/proc/self/stat").exists() { return; }
    let room = std::env::temp_dir().join(format!("ni-child-{}", std::process::id()));
    std::fs::create_dir_all(&room).unwrap();
    let line = format!("'{}' serve --port 0 --alone 60 --child & echo \"PID $!\"; wait", env!("CARGO_BIN_EXE_ni-server"));
    let mut client = Command::new("sh").args(["-c", &line]).env("NI_CONFIG", &room).stdout(Stdio::piped()).spawn().unwrap();
    let mut pid = String::new();
    for l in BufReader::new(client.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(p) = l.strip_prefix("PID ") { pid = p.into(); }
        if l.starts_with("READY") { break; }
    }
    assert!(alive(&pid));
    client.kill().unwrap();
    client.wait().unwrap();
    let since = Instant::now();
    while alive(&pid) && since.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(50)); }
    let took = since.elapsed();
    let _ = std::fs::remove_dir_all(&room);
    assert!(took < Duration::from_secs(10), "the server lived on for {took:?}");
}
