//! Dane gry z `data/` (tylko do odczytu w trakcie partii).
use crate::ids::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

type Map<T> = BTreeMap<String, T>;

#[derive(Clone, Debug, Deserialize)]
pub struct GoodDef { pub id: String, pub name_pl: String, pub name_en: String, pub category: String, pub tonnes: f64, pub durability: f64, pub tradability: f64 }

#[derive(Clone, Debug, Deserialize)]
pub struct IndustryRaw { id: String, name_pl: String, name_en: String, sector: String, outputs: Map<f64>, inputs: Map<f64>, labor: f64, capital: f64, skills: [f64; 3] }

/// Branża: na jednostkę wartości produkcji (ceny bazowe) zużywa `inputs`, płaci `labor`, wymaga `capital` lat produkcji w kapitale.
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
    /// rate | gdp | level | bool | years | wage
    pub unit: String, pub min: f64, pub max: f64, pub default: f64,
    /// Kierunek na osiach poglądów przy wzroście wartości: econ, social, auth, foreign.
    pub axes: [f64; 4],
    /// law = wymaga ustawy, decree = decyzja rządu.
    pub basis: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CurrencyDef { pub code: String, pub name_pl: String, pub name_en: String, pub per_usd: f64 }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProductionDef { pub crude_oil_twh: f64, pub natural_gas_twh: f64, pub coal_twh: f64, pub electricity_twh: f64, pub mix: Map<f64> }

#[derive(Clone, Debug, Deserialize)]
pub struct CountryDef {
    pub iso3: String, #[serde(default)] pub iso2: String, pub name_pl: String, pub name_en: String, pub tier: String,
    #[serde(default)] pub continent: String, pub capital_region: String, pub currency: CurrencyDef,
    #[serde(default)] pub color: String, #[serde(default)] pub blocs: Vec<String>, #[serde(default)] pub nuclear: bool,
    pub ind: Map<f64>,
    #[serde(default)] pub production: ProductionDef,
    #[serde(default)] pub minerals: Map<f64>, #[serde(default)] pub crops: Map<f64>, #[serde(default)] pub specialties: Map<f64>,
    #[serde(default)] pub shadow: Map<f64>, #[serde(default)] pub estimated: Vec<String>,
}
impl CountryDef {
    /// Wskaźnik startowy; kompletność pilnuje `tools/validate_world.py`.
    pub fn ind(&self, k: &str) -> f64 { self.ind.get(k).copied().unwrap_or_else(|| panic!("brak wskaźnika {k} dla {}", self.iso3)) }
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
pub struct EdgeDef { pub a: String, pub b: String, pub mode: String, pub km: f64, pub capacity: f64, #[serde(default)] pub name_pl: Option<String>, #[serde(default)] pub name_en: Option<String> }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NetworkDef { pub basins: Vec<BasinDef>, pub edges: Vec<EdgeDef> }

pub struct GameData {
    pub root: PathBuf,
    pub goods: Vec<GoodDef>, pub industries: Vec<IndustryDef>, pub policies: Vec<PolicyDef>,
    pub countries: Vec<CountryDef>, pub regions: Vec<RegionDef>, pub network: NetworkDef,
    good_ix: BTreeMap<String, GoodId>, industry_ix: BTreeMap<String, IndustryId>, policy_ix: BTreeMap<String, PolicyId>,
    country_ix: BTreeMap<String, CountryId>, region_ix: BTreeMap<String, RegionId>,
    /// lang -> klucz -> tekst
    texts: Map<Map<String>>,
}

fn read<T: serde::de::DeserializeOwned>(p: PathBuf) -> Result<T, String> {
    let s = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}
fn index<T>(v: &[T], id: impl Fn(&T) -> &str) -> BTreeMap<String, usize> { v.iter().enumerate().map(|(i, x)| (id(x).to_string(), i)).collect() }

impl GameData {
    /// Katalog danych: `NI_DATA`, potem `data/` obok programu lub w katalogu projektu.
    pub fn locate() -> PathBuf {
        if let Ok(p) = std::env::var("NI_DATA") { return p.into(); }
        let near_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("data")));
        near_exe.filter(|p| p.join("goods.json").exists()).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
    }
    pub fn load(root: &Path) -> Result<Self, String> {
        let goods: Vec<GoodDef> = read(root.join("goods.json"))?;
        let gi = index(&goods, |g| &g.id);
        let good = |k: &str| gi.get(k).map(|i| GoodId(*i as u16)).ok_or(format!("nieznany towar {k}"));
        let conv = |m: Map<f64>| m.into_iter().map(|(k, v)| Ok((good(&k)?, v))).collect::<Result<Vec<_>, String>>();
        let industries = read::<Vec<IndustryRaw>>(root.join("industries.json"))?.into_iter().map(|r| Ok(IndustryDef {
            outputs: conv(r.outputs)?, inputs: conv(r.inputs)?, id: r.id, name_pl: r.name_pl, name_en: r.name_en, sector: r.sector,
            labor: r.labor, capital: r.capital, skills: r.skills,
        })).collect::<Result<Vec<_>, String>>()?;
        let policies: Vec<PolicyDef> = read(root.join("policies.json"))?;
        let countries: Vec<CountryDef> = read(root.join("world/countries.json"))?;
        let regions: Vec<RegionDef> = read(root.join("world/regions.json"))?;
        let network: NetworkDef = read(root.join("world/network.json"))?;
        let mut texts: Map<Map<String>> = BTreeMap::new();
        for lang in ["pl", "en"] {
            let mut all = BTreeMap::new();
            if let Ok(rd) = fs::read_dir(root.join("i18n").join(lang)) {
                let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
                files.sort();
                for f in files { all.extend(read::<Map<String>>(f)?); }
            }
            // Nazwy z definicji danych pod stałymi kluczami, do użycia w parametrach zdarzeń jako "#good.steel".
            let pick = |pl: &str, en: &str| if lang == "pl" { pl.to_string() } else { en.to_string() };
            for x in &goods { all.insert(format!("good.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &industries { all.insert(format!("industry.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            for x in &policies { all.insert(format!("policy.{}", x.id), pick(&x.name_pl, &x.name_en)); }
            texts.insert(lang.into(), all);
        }
        let d = GameData {
            good_ix: gi.iter().map(|(k, i)| (k.clone(), GoodId(*i as u16))).collect(),
            industry_ix: index(&industries, |x| &x.id).into_iter().map(|(k, i)| (k, IndustryId(i as u16))).collect(),
            policy_ix: index(&policies, |x| &x.id).into_iter().map(|(k, i)| (k, PolicyId(i as u16))).collect(),
            country_ix: index(&countries, |x| &x.iso3).into_iter().map(|(k, i)| (k, CountryId(i as u16))).collect(),
            region_ix: index(&regions, |x| &x.id).into_iter().map(|(k, i)| (k, RegionId(i as u16))).collect(),
            root: root.to_path_buf(), goods, industries, policies, countries, regions, network, texts,
        };
        for r in &d.regions { if d.find_country(&r.iso3).is_none() { return Err(format!("region {} ma nieznane państwo {}", r.id, r.iso3)); } }
        Ok(d)
    }
    /// Dodatkowy plik danych modułu, np. `politics/POL.json`.
    pub fn extra(&self, rel: &str) -> Option<Value> { fs::read_to_string(self.root.join(rel)).ok().and_then(|s| serde_json::from_str(&s).ok()) }

    pub fn find_good(&self, k: &str) -> Option<GoodId> { self.good_ix.get(k).copied() }
    pub fn find_industry(&self, k: &str) -> Option<IndustryId> { self.industry_ix.get(k).copied() }
    pub fn find_policy(&self, k: &str) -> Option<PolicyId> { self.policy_ix.get(k).copied() }
    pub fn find_country(&self, k: &str) -> Option<CountryId> { self.country_ix.get(k).copied() }
    pub fn find_region(&self, k: &str) -> Option<RegionId> { self.region_ix.get(k).copied() }
    /// Dla stałych identyfikatorów w kodzie. Literówka = panika przy pierwszym użyciu.
    pub fn good(&self, k: &str) -> GoodId { self.find_good(k).unwrap_or_else(|| panic!("nieznany towar {k}")) }
    pub fn industry(&self, k: &str) -> IndustryId { self.find_industry(k).unwrap_or_else(|| panic!("nieznana branża {k}")) }
    pub fn policy(&self, k: &str) -> PolicyId { self.find_policy(k).unwrap_or_else(|| panic!("nieznana polityka {k}")) }

    pub fn text<'a>(&'a self, lang: &str, key: &'a str) -> &'a str {
        let get = |l: &str| self.texts.get(l).and_then(|m| m.get(key));
        get(lang).or_else(|| get("en")).or_else(|| get("pl")).map_or(key, String::as_str)
    }
    /// Czy klucz istnieje w obu językach (do testów kompletności).
    pub fn has_text(&self, key: &str) -> bool { ["pl", "en"].iter().all(|l| self.texts.get(*l).is_some_and(|m| m.contains_key(key))) }
}
