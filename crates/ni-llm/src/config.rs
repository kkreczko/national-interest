use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { Claude, /// Chat Completions: DeepSeek, OpenAI, Gemini, Mistral, OpenRouter, serwery lokalne.
    OpenAi }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task { /// Rozmowy z postaciami.
    Talk, /// Gazeta.
    Press, /// Tłumaczenie ustaw na zmiany w grze.
    Law, /// Decyzje państw.
    Nation }
impl Task { pub const ALL: [Task; 4] = [Task::Talk, Task::Press, Task::Law, Task::Nation]; }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// Pusty = domyślny adres SDK (tylko Claude).
    #[serde(default)] pub base_url: String,
    #[serde(default)] pub model: String,
    /// USD za milion tokenów; 0 = nieznana, wtedy limit wydatków liczy tylko tokeny.
    #[serde(default)] pub price_in: f64,
    #[serde(default)] pub price_out: f64,
    #[serde(default = "yes")] pub needs_key: bool,
}
fn yes() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub providers: Vec<Provider>,
    /// Kolejność prób dla zadania. Puste = wszyscy skonfigurowani po kolei.
    pub assign: BTreeMap<Task, Vec<String>>,
    pub monthly_limit_usd: f64,
    pub local: LocalConfig,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalConfig { pub enabled: bool, pub model_file: String, pub port: u16, pub context: u32, /// Warstwy na karcie; 99 = wszystkie, 0 = procesor.
    pub gpu_layers: u32 }
impl Default for LocalConfig { fn default() -> Self { LocalConfig { enabled: false, model_file: String::new(), port: 8091, context: 8192, gpu_layers: 99 } } }

pub const LOCAL_ID: &str = "local";
/// Dostawcy do wyboru z listy. Modele pobieramy z ich API po wklejeniu klucza, więc nazwy się nie starzeją.
pub fn presets() -> Vec<Provider> {
    let p = |id: &str, label: &str, url: &str| Provider { id: id.into(), label: label.into(), kind: Kind::OpenAi, base_url: url.into(), model: String::new(), price_in: 0.0, price_out: 0.0, needs_key: true };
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
    fn default() -> Self { Config { providers: vec![], assign: BTreeMap::new(), monthly_limit_usd: 10.0, local: LocalConfig::default() } }
}

/// Katalog ustawień poza repozytorium i zapisami gry.
pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("NI_CONFIG") { return p.into(); }
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")));
    base.unwrap_or_else(|| ".".into()).join("national-interest")
}
/// Zapis przez plik tymczasowy, z prawami tylko dla właściciela.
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
pub struct Usage { pub month: String, pub usd: f64, /// Dostawca -> (tokeny wejścia, wyjścia, zapytania).
    pub by_provider: BTreeMap<String, (u64, u64, u64)> }

pub struct Store { dir: PathBuf }
impl Store {
    pub fn new(dir: PathBuf) -> Self { Store { dir } }
    pub fn dir(&self) -> &Path { &self.dir }
    pub fn config(&self) -> Config { load(&self.dir.join("models.json")) }
    pub fn save_config(&self, c: &Config) -> Result<(), String> { self.put("models.json", c) }
    /// Klucz: zapisany przez gracza albo zmienna `NI_KEY_<ID>`.
    pub fn key(&self, id: &str) -> Option<String> {
        let saved: BTreeMap<String, String> = load(&self.dir.join("keys.json"));
        saved.get(id).cloned().or_else(|| std::env::var(format!("NI_KEY_{}", id.to_uppercase())).ok()).filter(|k| !k.is_empty())
    }
    /// Pusty klucz usuwa wpis.
    pub fn set_key(&self, id: &str, key: &str) -> Result<(), String> {
        let mut m: BTreeMap<String, String> = load(&self.dir.join("keys.json"));
        if key.trim().is_empty() { m.remove(id); } else { m.insert(id.into(), key.trim().into()); }
        self.put("keys.json", &m)
    }
    pub fn usage(&self) -> Usage { load(&self.dir.join("usage.json")) }
    pub fn save_usage(&self, u: &Usage) -> Result<(), String> { self.put("usage.json", u) }
    fn put<T: Serialize>(&self, name: &str, v: &T) -> Result<(), String> {
        write_private(&self.dir.join(name), &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?).map_err(|e| format!("nie można zapisać {name}: {e}"))
    }
}
