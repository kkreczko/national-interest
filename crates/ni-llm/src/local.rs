//! Model lokalny: uruchamia `llama-server` z llama.cpp i pilnuje jego życia.
use crate::config::LocalConfig;
use serde_json::{Value, json};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Mutex, atomic::{AtomicU64, Ordering}}};

pub struct LocalServer { dir: PathBuf, child: Mutex<Option<Child>>, done: AtomicU64, total: AtomicU64 }
impl LocalServer {
    pub fn new(dir: PathBuf) -> Self { LocalServer { dir, child: Mutex::new(None), done: AtomicU64::new(0), total: AtomicU64::new(0) } }
    /// `NI_LLAMA_SERVER`, potem katalog gry, potem PATH.
    fn binary(&self) -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("NI_LLAMA_SERVER") { return Some(p.into()); }
        fn find(d: &Path, depth: u8) -> Option<PathBuf> {
            let mut dirs = vec![];
            for e in fs::read_dir(d).ok()?.flatten() { let p = e.path(); if p.is_file() && p.file_stem().is_some_and(|n| n == "llama-server") { return Some(p); } if p.is_dir() { dirs.push(p); } }
            if depth == 0 { None } else { dirs.iter().find_map(|d| find(d, depth - 1)) }
        }
        find(&self.dir.join("runtime"), 3).or_else(|| std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("llama-server")).find(|p| p.is_file())))
    }
    fn models(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(self.dir.join("models")).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".gguf")).collect();
        v.sort();
        v
    }
    pub fn running(&self) -> bool { self.child.lock().unwrap().as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) }
    pub fn describe(&self, c: &LocalConfig) -> Value {
        json!({"binary": self.binary(), "models": self.models(), "models_dir": self.dir.join("models"), "running": self.running(), "enabled": c.enabled, "download": [self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed)]})
    }
    pub fn start(&self, c: &LocalConfig) -> Result<(), String> {
        self.stop();
        let bin = self.binary().ok_or("brak programu llama-server")?;
        // Tylko nazwa pliku z katalogu modeli, nigdy dowolna ścieżka z sieci.
        if !self.models().contains(&c.model_file) { return Err("nie ma takiego modelu w katalogu modeli".into()); }
        let log = fs::File::create(self.dir.join("llama-server.log")).map_err(|e| e.to_string())?;
        let child = Command::new(bin).arg("-m").arg(self.dir.join("models").join(&c.model_file))
            .args(["--host", "127.0.0.1", "--port", &c.port.to_string(), "-c", &c.context.to_string(), "-ngl", &c.gpu_layers.to_string(), "--jinja"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(log).spawn().map_err(|e| format!("nie można uruchomić llama-server: {e}"))?;
        *self.child.lock().unwrap() = Some(child);
        Ok(())
    }
    pub fn stop(&self) { if let Some(mut c) = self.child.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); } }
    /// Pobiera plik GGUF wskazany przez gracza; wznawia się od zera, gotowy plik pojawia się dopiero po całości.
    pub fn download(&self, url: &str) -> Result<String, String> {
        if !url.starts_with("https://") { return Err("adres musi zaczynać się od https://".into()); }
        let name = url.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()).filter(|n| n.ends_with(".gguf") && !n.contains("..")).ok_or("adres musi wskazywać plik .gguf")?.to_string();
        let dir = self.dir.join("models");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut r = ureq::get(url).call().map_err(|e| e.to_string())?;
        self.done.store(0, Ordering::Relaxed);
        self.total.store(r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0), Ordering::Relaxed);
        let part = dir.join(format!("{name}.part"));
        let mut f = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut body = r.body_mut().as_reader();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = body.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            self.done.fetch_add(n as u64, Ordering::Relaxed);
        }
        let (d, t) = (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed));
        if t > 0 && d != t { return Err("pobieranie przerwane".into()); }
        fs::rename(part, dir.join(&name)).map_err(|e| e.to_string())?;
        Ok(name)
    }
}
impl Drop for LocalServer { fn drop(&mut self) { self.stop(); } }
