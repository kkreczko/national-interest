#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{env, fs, io::Write, path::{Path, PathBuf}, process::{Command, ExitCode}, time::{Duration, Instant}};

const RESTART: i32 = 75;
const TRIAL: Duration = Duration::from_secs(25);
const ROUNDS: usize = 6;

fn read(p: &Path) -> Option<String> { fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) }
fn write(p: &Path, s: &str) { let _ = fs::write(p, s); }
fn name() -> &'static str { if cfg!(windows) { "NationalInterest.exe" } else { "NationalInterest.x86_64" } }
fn home(root: &Path, build: &str) -> PathBuf { root.join("versions").join(build) }
fn present(root: &Path, build: &str) -> bool { !build.is_empty() && !build.contains(['/', '\\', '.']) && home(root, build).join(name()).is_file() }

fn log(root: &Path, line: &str) {
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(root.join("launcher.log")) { let _ = writeln!(f, "{line}"); }
    eprintln!("{line}");
}

fn renew(me: &Path) {
    let old = me.with_extension("old");
    let new = me.with_extension("new");
    let _ = fs::remove_file(&old);
    if new.is_file() && fs::rename(me, &old).is_ok() && fs::rename(&new, me).is_err() { let _ = fs::rename(&old, me); }
}

fn newest(root: &Path) -> Option<String> {
    let mut all: Vec<(u64, String)> = fs::read_dir(root.join("versions")).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| present(root, n)).map(|n| (n.parse().unwrap_or(0), n)).collect();
    all.sort();
    all.pop().map(|x| x.1)
}

fn adopt(root: &Path) {
    let Some(next) = read(&root.join("pending")) else { return };
    let _ = fs::remove_file(root.join("pending"));
    if !present(root, &next) { log(root, &format!("update {next} is incomplete, staying with the current version")); return; }
    let now = read(&root.join("current"));
    if now.as_deref() == Some(next.as_str()) { return; }
    if let Some(now) = now.filter(|n| present(root, n)) { write(&root.join("previous"), &now); }
    write(&root.join("current"), &next);
    write(&root.join("trial"), &next);
    log(root, &format!("switched to version {next}"));
}

fn prune(root: &Path, keep: &[Option<String>]) {
    let Ok(dir) = fs::read_dir(root.join("versions")) else { return };
    for e in dir.flatten() {
        let Ok(n) = e.file_name().into_string() else { continue };
        if n.starts_with('.') || keep.iter().flatten().any(|k| *k == n) || !e.path().is_dir() { continue; }
        let _ = fs::remove_dir_all(e.path());
    }
}

fn main() -> ExitCode {
    let Some((me, root)) = env::current_exe().ok().and_then(|e| e.parent().map(|d| (e.clone(), d.to_path_buf()))) else { return ExitCode::from(2) };
    renew(&me);
    for _ in 0..ROUNDS {
        adopt(&root);
        let Some(build) = read(&root.join("current")).filter(|b| present(&root, b)).or_else(|| newest(&root)) else { log(&root, "no version of the game is installed here"); return ExitCode::from(2) };
        write(&root.join("current"), &build);
        let before = read(&root.join("previous")).filter(|p| *p != build && present(&root, p));
        prune(&root, &[Some(build.clone()), before.clone()]);
        let dir = home(&root, &build);
        let started = Instant::now();
        let code = Command::new(dir.join(name())).args(env::args_os().skip(1)).env("NI_INSTALL", &root).env("NI_BUILD", &build).current_dir(&dir).status().map(|s| s.code().unwrap_or(1)).unwrap_or_else(|e| { log(&root, &format!("version {build} did not start: {e}")); 1 });
        if code == RESTART { continue; }
        let trial = read(&root.join("trial")).as_deref() == Some(build.as_str());
        if code != 0 && trial && started.elapsed() < TRIAL {
            if let Some(before) = before {
                log(&root, &format!("version {build} failed on its first start (code {code}), going back to {before}"));
                write(&root.join("failed"), &build);
                write(&root.join("current"), &before);
                let _ = fs::remove_file(root.join("trial"));
                let _ = fs::remove_file(root.join("previous"));
                continue;
            }
        }
        return ExitCode::from(code.clamp(0, 255) as u8);
    }
    ExitCode::from(1)
}
