use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { Claude,
    OpenAi }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Talk,
    Press,
    Law,
    Nation,
    Cabinet,
    Bank,
    Firm,
    Club,
    Person,
    Scenario }
impl Task {
    pub const ALL: [Task; 10] = [Task::Talk, Task::Press, Task::Law, Task::Nation, Task::Cabinet, Task::Bank, Task::Firm, Task::Club, Task::Person, Task::Scenario];
    pub const DECIDING: [Task; 6] = [Task::Nation, Task::Cabinet, Task::Bank, Task::Firm, Task::Club, Task::Person];
    pub fn kind(self) -> &'static str { match self { Task::Talk => "talk", Task::Press => "press", Task::Law => "law", Task::Nation => "state", Task::Cabinet => "cabinet", Task::Bank => "bank", Task::Firm => "firm", Task::Club => "club", Task::Person => "person", Task::Scenario => "scenario" } }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    #[serde(default)] pub base_url: String,
    #[serde(default)] pub model: String,
    #[serde(default)] pub price_in: f64,
    #[serde(default)] pub price_out: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub price_cached: Option<f64>,
    #[serde(default = "yes")] pub needs_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub at_once: Option<usize>,
}
fn yes() -> bool { true }
const WRITING: f64 = 1.25;
const RECALLED: [(&str, f64); 6] = [("fable-5-1", 0.025), ("fable-5-2", 0.025), ("opus-5-5", 0.05), ("opus-5-6", 0.05), ("sonnet-5-5", 0.05), ("sonnet-5-6", 0.05)];
pub const AT_ONCE: usize = 8;
impl Provider {
    pub fn at_once(&self) -> usize { self.at_once.unwrap_or(if self.id == LOCAL_ID { 1 } else { AT_ONCE }).max(1) }
    pub fn cached(&self) -> f64 {
        let usual = || if self.kind == Kind::Claude { RECALLED.iter().find(|m| self.model.contains(m.0)).map_or(0.1, |m| m.1) } else { 1.0 };
        self.price_cached.unwrap_or_else(|| self.price_in * usual())
    }
    pub fn cost(&self, t: &Tokens) -> f64 {
        let (read, written) = (t.read as f64, t.written as f64);
        ((t.input as f64 - read - written).max(0.0) * self.price_in + read * self.cached() + written * WRITING * self.price_in + t.output as f64 * self.price_out) / 1e6
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tokens { pub input: u64, pub output: u64, pub read: u64, pub written: u64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub providers: Vec<Provider>,
    pub assign: BTreeMap<Task, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub small: BTreeMap<Task, Vec<String>>,
    pub monthly_limit_usd: f64,
    pub local: LocalConfig,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalConfig { pub enabled: bool, pub model_file: String, pub port: u16, pub context: u32,
    pub gpu_layers: u32 }
impl Default for LocalConfig { fn default() -> Self { LocalConfig { enabled: false, model_file: String::new(), port: 8091, context: 24576, gpu_layers: 99 } } }

pub const LOCAL_ID: &str = "local";
pub fn presets() -> Vec<Provider> {
    let p = |id: &str, label: &str, url: &str| Provider { id: id.into(), label: label.into(), kind: Kind::OpenAi, base_url: url.into(), model: String::new(), price_in: 0.0, price_out: 0.0, price_cached: None, needs_key: true, at_once: None };
    vec![
        Provider { kind: Kind::Claude, model: "claude-opus-5-6".into(), price_in: 4.0, price_out: 20.0, ..p("claude", "Claude (Anthropic)", "") },
        p("deepseek", "DeepSeek", "https://api.deepseek.com"),
        p("openai", "OpenAI", "https://api.openai.com/v1"),
        p("gemini", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"),
        p("mistral", "Mistral", "https://api.mistral.ai/v1"),
        p("openrouter", "OpenRouter", "https://openrouter.ai/api/v1"),
    ]
}
impl Default for Config {
    fn default() -> Self { Config { providers: vec![], assign: BTreeMap::new(), small: BTreeMap::new(), monthly_limit_usd: 10.0, local: LocalConfig::default() } }
}

pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("NI_CONFIG") { return p.into(); }
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").filter(|_| cfg!(windows)).map(PathBuf::from)).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")));
    base.unwrap_or_else(|| ".".into()).join("national-interest")
}
fn write_private(p: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let tmp = p.with_extension("tmp");
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(&tmp)?.write_all(bytes)?;
    fs::rename(tmp, p)
}
fn load<T: serde::de::DeserializeOwned + Default>(p: &Path) -> T { fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Usage { pub month: String, pub usd: f64,
    pub by_provider: BTreeMap<String, (u64, u64, u64)>,
    #[serde(default)] pub by_task: BTreeMap<Task, (u64, u64, u64)>,
    #[serde(default)] pub took: BTreeMap<Task, (f64, u64)>,
    #[serde(default)] pub cached: BTreeMap<Task, (u64, u64)>,
    #[serde(default)] pub usd_by_task: BTreeMap<Task, f64> }

pub struct Store { dir: PathBuf }
impl Store {
    pub fn new(dir: PathBuf) -> Self { Store { dir } }
    pub fn dir(&self) -> &Path { &self.dir }
    pub fn config(&self) -> Config { load(&self.dir.join("models.json")) }
    pub fn save_config(&self, c: &Config) -> Result<(), String> { self.put("models.json", c) }
    pub fn key(&self, id: &str) -> Option<String> {
        let saved: BTreeMap<String, String> = load(&self.dir.join("keys.json"));
        saved.get(id).cloned().or_else(|| std::env::var(format!("NI_KEY_{}", id.to_uppercase())).ok()).filter(|k| !k.is_empty())
    }
    pub fn set_key(&self, id: &str, key: &str) -> Result<(), String> {
        let mut m: BTreeMap<String, String> = load(&self.dir.join("keys.json"));
        if key.trim().is_empty() { m.remove(id); } else { m.insert(id.into(), key.trim().into()); }
        self.put("keys.json", &m)
    }
    pub fn usage(&self) -> Usage { load(&self.dir.join("usage.json")) }
    pub fn save_usage(&self, u: &Usage) -> Result<(), String> { self.put("usage.json", u) }
    fn put<T: Serialize>(&self, name: &str, v: &T) -> Result<(), String> {
        write_private(&self.dir.join(name), &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?).map_err(|e| format!("cannot save {name}: {e}"))
    }
}
