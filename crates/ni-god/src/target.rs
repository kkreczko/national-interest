use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Target {
    #[serde(skip_serializing_if = "Vec::is_empty")] pub regions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub states: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub groups: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub except: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub world: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub subject: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Aim { pub regions: Vec<RegionId>, pub states: Vec<CountryId>, pub subject: Option<EntityRef>, pub whole: bool }

pub const GROUPS: [&str; 10] = ["bloc", "continent", "regime", "income", "neighbours", "allies", "enemies", "nuclear", "at_war", "coast"];
const RICH: f64 = 14_005.0;
const POOR: f64 = 1_145.0;

pub fn income(c: &Country) -> f64 { c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0 }

pub fn state(w: &World, d: &GameData, s: &str) -> Result<CountryId, String> {
    let named = || { let s = s.trim(); d.countries.iter().position(|c| !s.is_empty() && [&c.name_pl, &c.name_en].iter().any(|n| n.eq_ignore_ascii_case(s))).map(|i| CountryId(i as u16)) };
    let c = d.find_country(s).or(match s.parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None }).or_else(named).filter(|c| c.i() < w.countries.len()).ok_or(format!("unknown country {s}"))?;
    if w.country(c).alive() { Ok(c) } else { Err("this state no longer exists".into()) }
}
pub fn region(w: &World, d: &GameData, s: &str) -> Result<RegionId, String> {
    d.find_region(s).or(match s.parse() { Ok(EntityRef::Region(r)) => Some(r), _ => None }).filter(|r| r.i() < w.region_loc.len()).ok_or(format!("unknown region {s}"))
}
fn party(c: &Country, s: &str) -> Result<u8, String> {
    let s = s.trim();
    c.politics.parties.iter().position(|p| p.live() && [&p.short, &p.name_en, &p.name_pl].iter().any(|n| n.eq_ignore_ascii_case(s))).map(|i| i as u8).ok_or("no such party there".into())
}
pub fn portable(w: &World, d: &GameData, e: EntityRef) -> String {
    let iso = |c: CountryId| d.countries[c.i()].iso3.clone();
    match e {
        EntityRef::Country(c) if c.i() < d.countries.len() => iso(c),
        EntityRef::Region(r) if r.i() < d.regions.len() => d.regions[r.i()].id.clone(),
        EntityRef::Party(c, i) => w.country(c).politics.parties.get(i as usize).map_or(e.to_string(), |p| format!("party:{}:{}", iso(c), p.short)),
        EntityRef::Group(c, i) => GroupKind::ALL.get(i as usize).map_or(e.to_string(), |g| format!("group:{}:{}", iso(c), g.id())),
        EntityRef::Person(x) if x.i() < w.people.len() => {
            let c = w.person(x).country;
            let p = &w.country(c).politics;
            if p.leader() == x { return format!("leader:{}", iso(c)); }
            if let Some(o) = p.offices.iter().find(|o| o.1 == x) { return format!("office:{}:{}", iso(c), o.0.id()); }
            if p.ruler.as_ref().and_then(|r| r.heir.as_ref()).is_some_and(|h| h.person == Some(x)) { return format!("heir:{}", iso(c)); }
            if let Some(q) = p.parties.iter().find(|q| q.live() && q.leader == Some(x)) { return format!("head:{}:{}", iso(c), q.short); }
            e.to_string()
        }
        EntityRef::Firm(f) => {
            let c = f.country();
            let top = |i: Option<IndustryId>| w.country(c).firms.iter().filter(|x| !x.bankrupt && i.is_none_or(|i| x.industry == i)).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y).then(b.id.cmp(&a.id))).map(|x| x.id);
            if top(None) == Some(f) { return format!("largest:{}", iso(c)); }
            let i = w.firm(f).industry;
            if top(Some(i)) == Some(f) { format!("largest:{}:{}", iso(c), d.industries[i.i()].id) } else { e.to_string() }
        }
        _ => e.to_string(),
    }
}
fn office(s: &str) -> Option<Office> { Office::ALL.iter().copied().find(|o| o.id() == s) }
pub fn subject(w: &World, d: &GameData, s: &str) -> Result<EntityRef, String> {
    if let Ok(e) = s.parse::<EntityRef>() {
        let known = match e { EntityRef::Person(p) => p.i() < w.people.len(), EntityRef::Firm(f) => w.countries.get(f.country().i()).is_some_and(|c| f.idx() < c.firms.len()), EntityRef::Country(c) => c.i() < w.countries.len(), EntityRef::Region(r) => r.i() < w.region_loc.len(), _ => true };
        return if known { Ok(e) } else { Err(format!("unknown target {s}")) };
    }
    if !s.contains(':') { return state(w, d, s).map(EntityRef::Country).or_else(|e| region(w, d, s).map(EntityRef::Region).map_err(|_| e)); }
    let mut it = s.splitn(3, ':');
    let (kind, land, more) = (it.next().unwrap_or_default(), it.next().unwrap_or_default(), it.next());
    let c = state(w, d, land)?;
    let co = w.country(c);
    let one = |p: Option<PersonId>| p.filter(|p| p.i() < w.people.len()).map(EntityRef::Person).ok_or("nobody holds this post".to_string());
    match kind {
        "leader" => one(Some(co.politics.leader())),
        "office" => one(co.politics.holder(more.and_then(office).ok_or("unknown office")?)),
        "heir" => one(co.politics.ruler.as_ref().and_then(|r| r.heir.as_ref()).and_then(|h| h.person)),
        "party" => party(co, more.unwrap_or_default()).map(|i| EntityRef::Party(c, i)),
        "head" => { let i = party(co, more.unwrap_or_default())?; one(co.politics.parties[i as usize].leader) }
        "group" => GroupKind::ALL.iter().position(|g| Some(g.id()) == more).map(|i| EntityRef::Group(c, i as u8)).ok_or(format!("unknown target {s}")),
        "governor" => one(co.politics.holder(Office::CentralBankGovernor)),
        "largest" => {
            let i = more.map(|k| d.find_industry(k).ok_or(format!("unknown industry {k}"))).transpose()?;
            co.firms.iter().filter(|f| !f.bankrupt && i.is_none_or(|i| f.industry == i)).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y).then(b.id.cmp(&a.id))).map(|f| EntityRef::Firm(f.id)).ok_or("this country has no such firm".into())
        }
        _ => Err(format!("unknown target {s}")),
    }
}
fn members(w: &World, d: &GameData, s: &str) -> Result<Vec<CountryId>, String> {
    let (kind, k) = s.split_once(':').unwrap_or((s, ""));
    let all = w.country_ids();
    let fighting = |c: CountryId| w.wars.iter().filter(move |x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)));
    Ok(match kind {
        "bloc" => all.filter(|c| w.country(*c).in_bloc(k)).collect(),
        "continent" => all.filter(|c| d.countries[c.i()].continent == k).collect(),
        "regime" => all.filter(|c| w.country(*c).politics.regime.democratic() == (k == "democratic")).collect(),
        "income" => all.filter(|c| { let y = income(w.country(*c)); match k { "low" => y < POOR, "high" => y > RICH, _ => (POOR..=RICH).contains(&y) } }).collect(),
        "nuclear" => all.filter(|c| w.country(*c).military.nukes > 0).collect(),
        "at_war" => all.filter(|c| fighting(*c).next().is_some()).collect(),
        "neighbours" => { let c = state(w, d, k)?; all.filter(|x| *x != c && w.crossings(c, *x).next().is_some()).collect() }
        "allies" => { let c = state(w, d, k)?; all.filter(|x| *x != c && (w.diplomacy.treaty(c, *x, TreatyKind::Alliance) || w.diplomacy.treaty(c, *x, TreatyKind::DefensePact))).collect() }
        "enemies" => { let c = state(w, d, k)?; all.filter(|x| fighting(c).any(|z| z.attackers.contains(&c) && z.defenders.contains(x) || z.defenders.contains(&c) && z.attackers.contains(x))).collect() }
        _ => return Err(format!("unknown group {s}")),
    })
}

impl Target {
    pub fn read(v: &Value) -> Result<Target, String> {
        match v {
            Value::Null => Ok(Target::default()),
            Value::String(s) if s == "world" => Ok(Target { world: true, ..Default::default() }),
            Value::String(s) if s.starts_with('{') => serde_json::from_str(s).map_err(|e| format!("the target cannot be read: {e}")),
            Value::String(s) => Ok(match s.split_once(':') { Some(("region", _)) => Target { regions: vec![s.clone()], ..Default::default() }, Some((k, _)) if GROUPS.contains(&k) => Target { groups: vec![s.clone()], ..Default::default() }, Some(("country", _)) | None => Target { states: vec![s.clone()], ..Default::default() }, _ => Target { subject: Some(s.clone()), ..Default::default() } }),
            Value::Array(l) => { let mut t = Target::default(); for x in l { let one = Target::read(x)?; t.regions.extend(one.regions); t.states.extend(one.states); t.groups.extend(one.groups); t.world |= one.world; t.subject = t.subject.or(one.subject); } Ok(t) }
            v => serde_json::from_value(v.clone()).map_err(|e| format!("the target cannot be read: {e}")),
        }
    }
    pub fn aim(&self, w: &World, d: &GameData) -> Result<Aim, String> {
        let mut land: BTreeSet<RegionId> = self.regions.iter().map(|s| region(w, d, s)).collect::<Result<_, _>>()?;
        let coast = self.groups.iter().any(|g| g == "coast");
        let mut states: BTreeSet<CountryId> = self.states.iter().map(|s| state(w, d, s)).collect::<Result<_, _>>()?;
        for g in self.groups.iter().filter(|g| *g != "coast") { states.extend(members(w, d, g)?); }
        if self.world || coast && states.is_empty() && land.is_empty() { states.extend(w.country_ids()); }
        for s in &self.except { if let Ok(r) = region(w, d, s) { land.remove(&r); } else { let gone = members(w, d, s).or_else(|_| state(w, d, s).map(|c| vec![c]))?; for c in gone { states.remove(&c); } } }
        let named = land.clone();
        for c in &states { land.extend(w.country(*c).regions.iter().map(|r| r.id)); }
        for s in &self.except { if let Ok(r) = region(w, d, s) { land.remove(&r); } }
        if coast { land.retain(|r| w.region(*r).coastal); states.retain(|c| w.country(*c).regions.iter().any(|r| r.coastal)); }
        for r in &named { states.insert(w.owner(*r)); }
        let subject = self.subject.as_deref().map(|s| subject(w, d, s)).transpose()?;
        if let Some(c) = match subject { Some(EntityRef::Person(p)) => Some(w.person(p).country), Some(EntityRef::Firm(f)) => Some(f.country()), _ => None } { states.insert(c); }
        Ok(Aim { regions: land.into_iter().collect(), states: states.into_iter().collect(), subject, whole: self.world })
    }
}
