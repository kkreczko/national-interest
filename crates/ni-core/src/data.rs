use crate::{genesis::START_YEAR, ids::*};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{any::{Any, TypeId}, collections::BTreeMap, fs, path::{Path, PathBuf}, sync::RwLock};

type Map<T> = BTreeMap<String, T>;

#[derive(Clone, Debug, Deserialize)]
pub struct GoodDef { pub id: String, pub name_pl: String, pub name_en: String, pub category: String, pub tonnes: f64, pub durability: f64, pub tradability: f64 }

#[derive(Clone, Debug, Deserialize)]
pub struct IndustryRaw { id: String, name_pl: String, name_en: String, sector: String, outputs: Map<f64>, inputs: Map<f64>, labor: f64, capital: f64, skills: [f64; 3] }

#[derive(Clone, Debug)]
pub struct IndustryDef {
    pub id: String, pub name_pl: String, pub name_en: String, pub sector: String,
    pub outputs: Vec<(GoodId, f64)>, pub inputs: Vec<(GoodId, f64)>,
    pub labor: f64, pub capital: f64, pub skills: [f64; 3],
}
impl IndustryDef {
    pub fn value_added(&self) -> f64 { 1.0 - self.inputs.iter().map(|x| x.1).sum::<f64>() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PolicyDef {
    pub id: String, pub name_pl: String, pub name_en: String, pub domain: String,
    pub unit: String, pub min: f64, pub max: f64, pub default: f64,
    pub axes: [f64; 4],
    pub basis: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CurrencyDef { pub code: String, pub name_pl: String, pub name_en: String, pub per_usd: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProductionDef { pub crude_oil_twh: f64, pub natural_gas_twh: f64, pub coal_twh: f64, pub electricity_twh: f64, pub mix: Map<f64> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CountryDef {
    pub iso3: String, #[serde(default)] pub iso2: String, pub name_pl: String, pub name_en: String, pub tier: String,
    #[serde(default)] pub continent: String, pub capital_region: String, pub currency: CurrencyDef,
    #[serde(default)] pub color: String, #[serde(default)] pub blocs: Vec<String>, #[serde(default)] pub nuclear: bool,
    pub ind: Map<f64>,
    #[serde(default)] pub production: ProductionDef,
    #[serde(default)] pub minerals: Map<f64>, #[serde(default)] pub crops: Map<f64>, #[serde(default)] pub specialties: Map<f64>,
    #[serde(default)] pub shadow: Map<f64>, #[serde(default)] pub estimated: Vec<String>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub guessed: Vec<String>, #[serde(default, skip_serializing_if = "Option::is_none")] pub kin: Option<String>,
}
impl CountryDef {
    pub fn ind(&self, k: &str) -> f64 { self.ind.get(k).copied().unwrap_or_else(|| panic!("missing indicator {k} for {}", self.iso3)) }
}

#[derive(Clone, Debug, Deserialize)]
pub struct RegionDef {
    pub id: String, pub iso3: String, pub name_pl: String, pub name_en: String, pub lat: f64, pub lon: f64, pub area_km2: f64,
    pub population: f64, pub gdp_share: f64, #[serde(default)] pub urban: f64,
    #[serde(default)] pub city_pl: String, #[serde(default)] pub city_en: String, #[serde(default)] pub city_pop: f64,
    #[serde(default)] pub coastal: bool, #[serde(default)] pub sea: Option<String>, #[serde(default)] pub arable: f64,
    #[serde(default)] pub plants_mw: Map<f64>, #[serde(default)] pub minerals: Map<f64>, #[serde(default)] pub specialties: Map<f64>,
    #[serde(default)] pub occupied_by: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BasinDef { pub id: String, pub name_pl: String, pub name_en: String, pub lat: f64, pub lon: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct EdgeDef { pub a: String, pub b: String, pub mode: String, pub km: f64, pub capacity: f64, #[serde(default)] pub name_pl: Option<String>, #[serde(default)] pub name_en: Option<String>, #[serde(default)] pub narrow: bool, #[serde(default)] pub dues: f64, #[serde(default)] pub keeper: Option<String>, #[serde(default)] pub draught: Option<f64> }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NetworkDef { #[serde(default)] pub gas_ship_draught: f64, pub basins: Vec<BasinDef>, pub edges: Vec<EdgeDef> }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DormantDef {
    pub iso3: String, pub iso2: String, pub name_pl: String, pub name_en: String, pub color: String, pub continent: String,
    pub regions: Vec<String>, pub capital: String, pub currency: Option<CurrencyDef>, pub drive: f64, pub parent: Option<String>, pub reserve: bool, pub autonomy: f64,
}

#[derive(Clone)]
pub struct GameData {
    pub root: PathBuf,
    pub start: i32,
    pub goods: Vec<GoodDef>, pub industries: Vec<IndustryDef>, pub policies: Vec<PolicyDef>,
    pub countries: Vec<CountryDef>, pub regions: Vec<RegionDef>, pub network: NetworkDef,
    pub book: crate::model::LawBook,
    pub dormant: Vec<DormantDef>,
    pub concepts: crate::card::Concepts,
    good_ix: BTreeMap<String, GoodId>, industry_ix: BTreeMap<String, IndustryId>, policy_ix: BTreeMap<String, PolicyId>,
    country_ix: BTreeMap<String, CountryId>, region_ix: BTreeMap<String, RegionId>,
    texts: Map<Map<String>>,
    stamp: u64,
}

type Table = &'static (dyn Any + Send + Sync);
static TABLES: RwLock<BTreeMap<(TypeId, u64), Table>> = RwLock::new(BTreeMap::new());

fn read<T: serde::de::DeserializeOwned>(p: PathBuf) -> Result<T, String> {
    let s = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}
fn scale(v: &mut Value, path: &[&str], k: f64) {
    let Some((head, rest)) = path.split_first() else { if let Some(x) = v.as_f64() { *v = Value::from(x * k); } return };
    match v {
        Value::Object(o) if *head == "*" => o.values_mut().for_each(|x| scale(x, rest, k)),
        Value::Array(a) if *head == "*" => a.iter_mut().for_each(|x| scale(x, rest, k)),
        Value::Object(o) => if let Some(x) = o.get_mut(*head) { scale(x, rest, k) },
        _ => {}
    }
}
fn overlay(base: &mut Value, over: Value) {
    let (Some(b), Value::Object(o)) = (base.as_object_mut(), over) else { return };
    for (k, v) in o { if v.is_null() { b.remove(&k); } else { b.insert(k, v); } }
}
fn scenario(root: &Path, year: i32, rel: &str) -> PathBuf { root.join("scenarios").join(year.to_string()).join(rel) }
fn read_era<T: serde::de::DeserializeOwned>(root: &Path, year: i32, rel: &str, id: impl Fn(&Value) -> String) -> Result<T, String> {
    let (base, over) = (root.join("world").join(rel), scenario(root, year, rel));
    if !over.exists() { return read(base); }
    let mut over: Map<Value> = read(over)?;
    let mut list: Vec<Value> = read(base)?;
    list.retain_mut(|x| match over.remove(&id(x)) { Some(Value::Null) => false, Some(o) => { overlay(x, o); true } None => true });
    if let Some(k) = over.keys().next() { return Err(format!("scenario {year}, {rel}: unknown entry {k}")); }
    serde_json::from_value(Value::Array(list)).map_err(|e| format!("scenario {year}, {rel}: {e}"))
}
fn index<T>(v: &[T], id: impl Fn(&T) -> &str) -> BTreeMap<String, usize> { v.iter().enumerate().map(|(i, x)| (id(x).to_string(), i)).collect() }

fn issuer_rates(countries: &mut [CountryDef]) {
    let mut rates: Map<(f64, f64)> = Map::new();
    for c in countries.iter() {
        let Some(rate) = c.ind.get("policy_rate") else { continue };
        let best = rates.entry(c.currency.code.clone()).or_insert((0.0, *rate));
        if c.ind("gdp_musd") > best.0 { *best = (c.ind("gdp_musd"), *rate); }
    }
    for c in countries.iter_mut() { if let Some((_, rate)) = rates.get(&c.currency.code) { c.ind.entry("policy_rate".into()).or_insert(*rate); } }
}

impl GameData {
    pub fn locate() -> PathBuf {
        if let Ok(p) = std::env::var("NI_DATA") { return p.into(); }
        let near_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("data")));
        near_exe.filter(|p| p.join("goods.json").exists()).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
    }
    pub fn starts(root: &Path) -> Vec<i32> {
        let mut v: Vec<i32> = fs::read_dir(root.join("scenarios")).into_iter().flatten().flatten().filter(|e| e.path().join("countries.json").exists()).filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
        v.push(START_YEAR);
        v.sort();
        v.dedup();
        v
    }
    pub fn load(root: &Path) -> Result<Self, String> { Self::load_start(root, START_YEAR) }
    pub fn load_start(root: &Path, start: i32) -> Result<Self, String> {
        if !Self::starts(root).contains(&start) { return Err(format!("there is no scenario for the year {start}")); }
        let goods: Vec<GoodDef> = read(root.join("goods.json"))?;
        let gi = index(&goods, |g| &g.id);
        let good = |k: &str| gi.get(k).map(|i| GoodId(*i as u16)).ok_or(format!("unknown good {k}"));
        let conv = |m: Map<f64>| m.into_iter().map(|(k, v)| Ok((good(&k)?, v))).collect::<Result<Vec<_>, String>>();
        let industries = read::<Vec<IndustryRaw>>(root.join("industries.json"))?.into_iter().map(|r| Ok(IndustryDef {
            outputs: conv(r.outputs)?, inputs: conv(r.inputs)?, id: r.id, name_pl: r.name_pl, name_en: r.name_en, sector: r.sector,
            labor: r.labor, capital: r.capital, skills: r.skills,
        })).collect::<Result<Vec<_>, String>>()?;
        let policies: Vec<PolicyDef> = read(root.join("policies.json"))?;
        let mut countries: Vec<CountryDef> = read_era(root, start, "countries.json", |x| x["iso3"].as_str().unwrap_or_default().into())?;
        issuer_rates(&mut countries);
        let mut regions: Vec<RegionDef> = read_era(root, start, "regions.json", |x| x["id"].as_str().unwrap_or_default().into())?;
        let towns = root.join("society/towns.json");
        if towns.exists() {
            let book: crate::model::TownBook = read(towns)?;
            for c in &mut countries { if let Some([town, ..]) = book.of(&c.iso3, start) { c.ind.insert("urban".into(), town); } }
            crate::model::TownBook::spread(&countries.iter().filter_map(|c| Some((c.iso3.clone(), *c.ind.get("urban")?))).collect(), &mut regions);
        }
        let mut network: NetworkDef = read(root.join("world/network.json"))?;
        if start != START_YEAR {
            for c in &countries {
                let k = c.ind("population") / regions.iter().filter(|r| r.iso3 == c.iso3).map(|r| r.population).sum::<f64>().max(1.0);
                for r in regions.iter_mut().filter(|r| r.iso3 == c.iso3) { r.population *= k; r.city_pop *= k; }
            }
            let links = scenario(root, start, "network.json");
            if links.exists() {
                let mut now: Map<f64> = read(links)?;
                for e in &mut network.edges { if let Some(v) = now.remove(&format!("{}|{}|{}|{}", e.a, e.b, e.mode, e.name_en.as_deref().unwrap_or_default())) { e.capacity = v; } }
                if let Some(k) = now.keys().next() { return Err(format!("scenario {start}, network.json: unknown link {k}")); }
            }
        }
        let guests = root.join("society/refugees.json");
        if guests.exists() { read::<crate::model::RefugeBook>(guests)?.admit(start, &mut countries, &mut regions); }
        let states = root.join("world/dormant.json");
        let mut dormant: Vec<DormantDef> = if states.exists() { read_era(root, start, "dormant.json", |x| x["iso3"].as_str().unwrap_or_default().into())? } else { vec![] };
        dormant.retain(|k| countries.iter().all(|c| c.iso3 != k.iso3));
        let book = crate::model::LawBook { institutions: read(root.join("politics/institutions.json"))?, matters: read(root.join("politics/matters.json"))? };
        let concepts = crate::card::Concepts::new(read(root.join("concepts.json"))?);
        let mut texts: Map<Map<String>> = BTreeMap::new();
        for lang in ["pl", "en"] {
            let mut all = BTreeMap::new();
            if let Ok(rd) = fs::read_dir(root.join("i18n").join(lang)) {
                let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
                files.sort();
                for f in files { all.extend(read::<Map<String>>(f)?); }
            }
            let pick = |pl: &str, en: &str| if lang == "pl" { pl.to_string() } else { en.to_string() };
            for x in &goods { all.insert(format!("good.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &industries { all.insert(format!("industry.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &policies { all.insert(format!("policy.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &book.institutions { all.insert(format!("institution.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &book.matters { all.insert(format!("matter.{}.{}", x.kind, x.id), pick(&x.name_pl, &x.name_en)); }
            texts.insert(lang.into(), all);
        }
        let names = countries.iter().map(|c| c.iso3.as_str()).chain(regions.iter().map(|r| r.id.as_str()));
        let whole = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let stamp = whole.to_string_lossy().bytes().chain(names.flat_map(|k| k.bytes().chain([0]))).fold(crate::rng::mix(start as u64), |h, b| crate::rng::mix(h ^ u64::from(b)));
        let d = GameData {
            good_ix: gi.iter().map(|(k, i)| (k.clone(), GoodId(*i as u16))).collect(),
            industry_ix: index(&industries, |x| &x.id).into_iter().map(|(k, i)| (k, IndustryId(i as u16))).collect(),
            policy_ix: index(&policies, |x| &x.id).into_iter().map(|(k, i)| (k, PolicyId(i as u16))).collect(),
            country_ix: index(&countries, |x| &x.iso3).into_iter().map(|(k, i)| (k, CountryId(i as u16))).collect(),
            region_ix: index(&regions, |x| &x.id).into_iter().map(|(k, i)| (k, RegionId(i as u16))).collect(),
            root: root.to_path_buf(), start, goods, industries, policies, countries, regions, network, book, dormant, concepts, texts, stamp,
        };
        for r in &d.regions { if d.find_country(&r.iso3).is_none() { return Err(format!("region {} belongs to an unknown country {}", r.id, r.iso3)); } }
        Ok(d)
    }
    pub fn income_classes(&self) -> &'static [f64; 3] {
        self.table(|d| d.extra("world/income.json").and_then(|v| serde_json::from_value(v["classes"].clone()).ok()).expect("data/world/income.json does not hold the classes of income"))
    }
    pub fn extra(&self, rel: &str) -> Option<Value> {
        let get = |p: PathBuf| fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
        match (get(self.root.join(rel)), get(scenario(&self.root, self.start, rel))) {
            (Some(mut base), Some(over)) => { overlay(&mut base, over); Some(base) }
            (base, over) => over.or(base),
        }.map(|v| self.dated(v))
    }
    fn dated(&self, mut v: Value) -> Value {
        let Some(list) = v.get("dollars").and_then(Value::as_object).cloned() else { return v };
        for (year, paths) in list {
            let k = self.dollars(self.start) / self.dollars(year.parse().unwrap_or(self.start));
            for p in paths.as_array().into_iter().flatten().filter_map(Value::as_str) { scale(&mut v, &p.split('.').collect::<Vec<_>>(), k); }
        }
        v
    }
    pub fn dollars(&self, year: i32) -> f64 {
        let index = self.table(|d| d.extra("economy/dollars.json").and_then(|v| Some(v["index"].as_object()?.iter().filter_map(|(k, v)| Some((k.parse::<i32>().ok()?, v.as_f64()?))).collect::<BTreeMap<i32, f64>>())).unwrap_or_default());
        index.iter().min_by_key(|x| (*x.0 - year).abs()).map_or(1.0, |x| *x.1)
    }

    pub fn table<T: Send + Sync + 'static, F: Fn(&GameData) -> T + 'static>(&self, load: F) -> &'static T {
        let key = (TypeId::of::<F>(), self.stamp);
        let known = || TABLES.read().unwrap_or_else(|e| e.into_inner()).get(&key).copied();
        let found = known().unwrap_or_else(|| {
            let made = Box::new(load(self));
            *TABLES.write().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert_with(|| Box::leak(made))
        });
        found.downcast_ref().expect("a table is kept under the type of its loader")
    }
    pub fn enlist(&mut self, def: CountryDef) -> CountryId {
        let id = CountryId(self.countries.len() as u16);
        self.country_ix.insert(def.iso3.clone(), id);
        self.countries.push(def);
        id
    }
    pub fn dormant(&self, k: &str) -> Option<&DormantDef> { self.dormant.iter().find(|d| d.iso3 == k) }

    pub fn find_good(&self, k: &str) -> Option<GoodId> { self.good_ix.get(k).copied() }
    pub fn find_industry(&self, k: &str) -> Option<IndustryId> { self.industry_ix.get(k).copied() }
    pub fn find_policy(&self, k: &str) -> Option<PolicyId> { self.policy_ix.get(k).copied() }
    pub fn find_country(&self, k: &str) -> Option<CountryId> { self.country_ix.get(k).copied() }
    pub fn find_region(&self, k: &str) -> Option<RegionId> { self.region_ix.get(k).copied() }
    pub fn good(&self, k: &str) -> GoodId { self.find_good(k).unwrap_or_else(|| panic!("unknown good {k}")) }
    pub fn industry(&self, k: &str) -> IndustryId { self.find_industry(k).unwrap_or_else(|| panic!("unknown industry {k}")) }
    pub fn policy(&self, k: &str) -> PolicyId { self.find_policy(k).unwrap_or_else(|| panic!("unknown policy {k}")) }

    pub fn text<'a>(&'a self, lang: &str, key: &'a str) -> &'a str {
        let get = |l: &str| self.texts.get(l).and_then(|m| m.get(key));
        get(lang).or_else(|| get("en")).or_else(|| get("pl")).map_or(key, String::as_str)
    }
    pub fn texts(&self) -> &Map<Map<String>> { &self.texts }
    pub fn has_text(&self, key: &str) -> bool { ["pl", "en"].iter().all(|l| self.texts.get(*l).is_some_and(|m| m.contains_key(key))) }
}
