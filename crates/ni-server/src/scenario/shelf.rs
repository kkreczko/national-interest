use super::{format::{self, *}, run, step};
use crate::game::*;
use ni_core::prelude::*;
use std::{fs, io::Read, panic::{AssertUnwindSafe, catch_unwind}, path::{Path, PathBuf}, sync::{Arc, Mutex}};

const SIGN: &str = "NI1-";
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const MAX_FILES: usize = 500;
const MAX_CODE: usize = 1 << 20;
const PIECE: usize = 6 << 20;
const MAX_SAVE: u64 = 512 << 20;
const MAX_WORLD: u64 = 3 << 30;
const SAVE_MARK: &[u8; 8] = b"NISAVE1\n";
static ONE: Mutex<()> = Mutex::new(());

pub fn encode(raw: &[u8]) -> String {
    let mut out = String::with_capacity(raw.len() * 4 / 3 + 4);
    for c in raw.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() { out.push(LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char); }
    }
    out
}
pub fn decode(s: &str) -> Option<Vec<u8>> {
    let v: Vec<u32> = s.bytes().map(|b| LETTERS.iter().position(|x| *x == b).map(|x| x as u32)).collect::<Option<_>>()?;
    let mut out = Vec::with_capacity(v.len() * 3 / 4);
    for c in v.chunks(4) {
        if c.len() < 2 { return None; }
        let n = c.iter().enumerate().fold(0, |n, (i, x)| n | x << (18 - 6 * i));
        out.extend([16, 8, 0].iter().take(c.len() - 1).map(|k| (n >> k) as u8));
    }
    Some(out)
}
pub fn code(s: &Scenario) -> Result<String, String> { zstd::encode_all(json!(s).to_string().as_bytes(), 19).map(|z| format!("{SIGN}{}", encode(&z))).map_err(|e| e.to_string()) }
pub fn receive(text: &str) -> Result<Scenario, String> {
    let t = text.trim();
    if t.starts_with('{') || t.starts_with('\u{feff}') { return format::read(t); }
    if t.len() > MAX_CODE { return Err("this code is too long for a scenario".into()); }
    let flat: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let z = flat.strip_prefix(SIGN).and_then(decode).ok_or("this is neither a scenario file nor a share code")?;
    let mut raw = String::new();
    zstd::Decoder::new(&z[..]).map_err(|_| "the share code is damaged")?.take(MAX_BYTES as u64 + 1).read_to_string(&mut raw).map_err(|_| "the share code is damaged")?;
    format::read(&raw)
}

pub fn library(d: &GameData) -> Vec<Scenario> {
    let dir = d.root.join("library");
    let order: Vec<String> = fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    order.iter().filter_map(|id| { let t = fs::read_to_string(dir.join(format!("{id}.json"))).ok()?; format::read(&t).map(|s| Scenario { id: id.clone(), ..s }).map_err(|e| eprintln!("data/library/{id}.json: {e}")).ok() }).collect()
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family { pub id: String, pub name: Words, pub about: Words, pub limits: Words, pub plain: Words, pub placebo: Words, pub start: i32, pub seed: u64, pub years: u32, pub runs: u32, pub countries: Vec<String>, pub scenarios: Vec<String> }
pub fn families(d: &GameData) -> Vec<Family> { fs::read(d.root.join("library/families.json")).ok().and_then(|b| serde_json::from_slice(&b).map_err(|e| eprintln!("data/library/families.json: {e}")).ok()).unwrap_or_default() }
fn folder(s: &Shared) -> PathBuf { s.saves.with_file_name("scenarios") }
fn file(s: &Shared, id: &str) -> Result<PathBuf, String> { let k = slug(id); if k.is_empty() { Err("give the scenario a name".into()) } else { Ok(folder(s).join(format!("{k}.json"))) } }
fn mine(s: &Shared) -> Vec<Result<Scenario, (String, String)>> {
    let mut v: Vec<PathBuf> = fs::read_dir(folder(s)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && p.is_file()).collect();
    v.sort();
    v.into_iter().take(MAX_FILES).map(|p| {
        let id = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        load(&p).map(|x| Scenario { id: id.clone(), ..x }).map_err(|e| (id, e))
    }).collect()
}
fn load(p: &Path) -> Result<Scenario, String> {
    let mut t = String::new();
    fs::File::open(p).and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_string(&mut t)).map_err(|_| "there is no such scenario")?;
    format::read(&t)
}
pub fn find(s: &Shared, v: &Value) -> Result<Scenario, String> {
    if v.is_object() && v.get("format").is_some() { return format::take(v.clone()); }
    let (id, own) = match v { Value::String(x) => (x.as_str(), None), v => (v["id"].as_str().unwrap_or_default(), v["mine"].as_bool()) };
    if own != Some(true) && let Some(x) = library(&s.data).into_iter().find(|x| x.id == id) { return Ok(x); }
    if own == Some(false) { return Err("there is no such scenario".into()); }
    load(&file(s, id)?).map(|x| Scenario { id: slug(id), ..x })
}
fn card(x: &Scenario, own: bool) -> Value {
    json!({"id": x.id, "mine": own, "kind": x.kind, "name": x.name, "about": x.about, "limits": x.limits, "author": x.author, "sources": x.sources, "start": x.start, "seed": x.seed, "country": x.country, "steps": x.steps.len(), "moments": x.timeline.len(), "points": if x.kind == Kind::Programme { json!(x.steps.iter().map(|s| &s.law).collect::<Vec<_>>()) } else { Value::Null }})
}
fn put(p: &Path, text: &str) -> Result<(), String> {
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, p)).map_err(|e| format!("saving failed: {e}"))
}

pub fn trial(data: Arc<GameData>, s: &Scenario, seed: u64, lang: &str) -> Result<(Engine, run::Report, run::Running), String> {
    catch_unwind(AssertUnwindSafe(|| run::prepare(data, s, seed, lang))).unwrap_or_else(|_| Err("these steps break the simulation; change or remove some of them".into()))
}

fn saved(s: &Shared, name: &str) -> Result<(PathBuf, PathBuf), String> {
    let known = s.list_saves().as_array().into_iter().flatten().any(|x| x["file"] == name);
    if !known || name.contains(['/', '\\']) { return Err(format!("there is no save “{name}”")); }
    Ok((s.saves.join(format!("{name}.json")), s.saves.join(format!("{name}.nis"))))
}
fn bundle(s: &Shared, name: &str) -> Result<Vec<u8>, String> {
    let (head, nis) = saved(s, name)?;
    let (h, n) = (fs::read(head).map_err(|e| e.to_string())?, fs::read(nis).map_err(|e| e.to_string())?);
    let mut out = SAVE_MARK.to_vec();
    out.extend((h.len() as u32).to_be_bytes());
    out.extend(h);
    out.extend(n);
    Ok(out)
}
fn unbundle(s: &Shared, raw: &[u8]) -> Result<Value, String> {
    let bad = || "this is not a saved game".to_string();
    let rest = raw.strip_prefix(&SAVE_MARK[..]).ok_or_else(bad)?;
    let n = u32::from_be_bytes(rest.get(..4).ok_or_else(bad)?.try_into().map_err(|_| bad())?) as usize;
    if n > 8 << 20 { return Err(bad()); }
    let (head, nis) = (rest.get(4..4 + n).ok_or_else(bad)?, &rest[4 + n..]);
    let mut h: Value = serde_json::from_slice(head).map_err(|_| bad())?;
    let meta: Meta = serde_json::from_value(h["meta"].clone()).map_err(|e| format!("damaged save: {e}"))?;
    let size = std::io::copy(&mut zstd::Decoder::new(nis).map_err(|_| bad())?.take(MAX_WORLD + 1), &mut std::io::sink()).map_err(|_| bad())?;
    if size > MAX_WORLD { return Err("this saved game is too large".into()); }
    let data = s.era(meta.start)?;
    catch_unwind(AssertUnwindSafe(|| Engine::load(data, crate::systems(), crate::brain(), nis).and_then(|e| e.check().and_then(|()| e.world.borders())))).unwrap_or_else(|_| Err(bad()))?;
    let base: String = meta.name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(44).collect::<String>().trim().to_string();
    let base = if base.is_empty() || base.starts_with("auto-") { "shared".to_string() } else { base };
    let name = (1..1000).map(|i| if i == 1 { base.clone() } else { format!("{base} {i}") }).find(|n| !s.saves.join(format!("{n}.nis")).exists()).ok_or("too many saves of this name")?;
    fs::create_dir_all(&s.saves).map_err(|e| e.to_string())?;
    h["meta"] = json!(meta);
    fs::write(s.saves.join(format!("{name}.nis")), nis).and_then(|_| fs::write(s.saves.join(format!("{name}.json")), h.to_string())).map_err(|e| format!("saving failed: {e}"))?;
    Ok(json!({"file": name}))
}

pub fn handle(s: &Arc<Shared>, method: &str, p: &Value) -> Result<Value, String> {
    let one = |k: &str| p.get(k).filter(|v| !v.is_null()).ok_or(format!("missing “{k}”"));
    match method {
        "scenario.list" => {
            let own = mine(s);
            Ok(json!({"library": library(&s.data).iter().map(|x| card(x, false)).collect::<Vec<_>>(), "mine": own.iter().filter_map(|x| x.as_ref().ok()).map(|x| card(x, true)).collect::<Vec<_>>(), "broken": own.iter().filter_map(|x| x.as_ref().err()).map(|(id, e)| json!({"id": id, "error": e})).collect::<Vec<_>>(), "families": families(&s.data), "folder": folder(s).to_string_lossy()}))
        }
        "scenario.actions" => { let all = crate::systems(); Ok(json!({"actions": all.iter().flat_map(|x| x.actions(&s.data)).filter(step::allowed).map(|a| a.id).collect::<Vec<_>>(), "figures": run::FIGURES, "regimes": run::regimes(), "drafting": s.hub.ready(ni_llm::Task::Scenario)})) }
        "scenario.draft" => { let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); super::draft::handle(s, p) }
        "scenario.step" => s.with(|g| {
            let x = step::compose(&g.engine, one("step")?, p["country"].as_u64().map(|c| CountryId(c as u16)).filter(|c| c.i() < g.engine.world.countries.len()))?;
            let lead = p["lead"].as_str().and_then(|k| ni_god::target::state(&g.engine.world, &g.engine.data, k).ok());
            Ok(match step::check(&g.engine, &x, lead) { Ok(warnings) => json!({"step": x, "error": null, "warnings": warnings}), Err(why) => json!({"step": x, "error": why, "warnings": []}) })
        }),
        "scenario.get" => Ok(json!({"scenario": find(s, one("scenario")?)?})),
        "scenario.receive" => Ok(json!({"scenario": receive(one("text")?.as_str().ok_or("“text” must be text")?)?})),
        "scenario.share" => { let x = find(s, one("scenario")?)?; Ok(json!({"text": write(&x), "code": code(&x)?, "file": format!("{}.json", if x.id.is_empty() { slug(x.name.get("en")) } else { x.id.clone() })})) }
        "scenario.save" => {
            let mut x = find(s, one("scenario")?)?;
            let taken = |k: &str| library(&s.data).iter().any(|y| y.id == k) || folder(s).join(format!("{k}.json")).exists();
            let old = p["replace"].as_str().map(slug).filter(|k| !k.is_empty());
            let base = Some(slug(x.name.get("en"))).filter(|k| !k.is_empty()).unwrap_or("scenario".into());
            x.id = match old { Some(k) if folder(s).join(format!("{k}.json")).exists() => k, _ => (1..1000).map(|i| if i == 1 { base.clone() } else { format!("{base}-{i}") }).find(|k| !taken(k)).ok_or("give the scenario another name")? };
            fs::create_dir_all(folder(s)).map_err(|e| e.to_string())?;
            if mine(s).len() >= MAX_FILES { return Err("the scenario folder is full".into()); }
            put(&file(s, &x.id)?, &write(&x))?;
            s.recorded(|r| { r.scenarios.entry(x.id.clone()).or_insert_with(crate::annals::now); });
            Ok(json!({"id": x.id}))
        }
        "scenario.remove" => { fs::remove_file(file(s, one("id")?.as_str().unwrap_or_default())?).map_err(|_| "there is no such scenario")?; Ok(json!({})) }
        "scenario.check" => {
            let x = find(s, one("scenario")?)?;
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let (_, r, _) = trial(s.era(x.start)?, &x, p["seed"].as_u64().or(x.seed).unwrap_or(1), p["lang"].as_str().unwrap_or("en"))?;
            Ok(json!(r))
        }
        "save.code" => {
            let (head, nis) = saved(s, one("file")?.as_str().unwrap_or_default())?;
            let size = [head, nis].iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum::<u64>();
            if size as usize > MAX_CODE { return Err(format!("this save takes {} MB, too much for a share code; export it to a file", size.div_ceil(1 << 20))); }
            Ok(json!({"code": format!("NISAVE-{}", encode(&bundle(s, one("file")?.as_str().unwrap_or_default())?))}))
        }
        "save.read" => {
            let raw = bundle(s, one("file")?.as_str().unwrap_or_default())?;
            let from = (p["from"].as_u64().unwrap_or(0) as usize).min(raw.len());
            let to = (from + PIECE).min(raw.len());
            Ok(json!({"size": raw.len(), "from": from, "to": to, "piece": encode(&raw[from..to])}))
        }
        "save.write" => {
            let mut g = s.upload.lock().unwrap_or_else(|e| e.into_inner());
            let from = p["from"].as_u64().unwrap_or(0) as usize;
            if from == 0 { g.clear(); }
            if g.len() != from { return Err("the pieces of this save do not fit together".into()); }
            let part = decode(one("piece")?.as_str().unwrap_or_default()).ok_or("this is not a saved game")?;
            if (g.len() + part.len()) as u64 > MAX_SAVE { g.clear(); return Err("this saved game is too large".into()); }
            g.extend(part);
            if p["last"] != true { return Ok(json!({"to": g.len()})); }
            let raw = std::mem::take(&mut *g);
            drop(g);
            unbundle(s, &raw)
        }
        _ => Err(format!("unknown method {method}")),
    }
}
