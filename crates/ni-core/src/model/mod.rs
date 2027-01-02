pub mod borders;
mod bureaus;
mod upkeep;
pub mod climate;
pub mod committee;
pub mod conflict;
pub mod crisis;
pub mod economy;
pub mod events;
mod audience;
mod tenure;
mod ballot;
mod cabinet;
mod skills;
mod cohorts;
mod faith;
mod god;
mod health;
mod info;
mod interest;
mod refuge;
mod homefront;
mod prisons;
pub mod folk;
mod hospitals;
pub mod crime;
pub mod towns;
mod roads;
mod schools;
pub mod forces;
pub mod infra;
mod lanes;
mod minds;
pub mod market;
pub mod institutions;
pub mod nations;
pub mod night;
pub mod trail;
pub mod orgs;
pub mod people;
pub mod politics;
pub mod powers;
pub mod rollout;
pub mod society;
pub mod tech;
pub mod vitals;
pub mod territory;
pub use borders::*;
pub use bureaus::*;
pub use upkeep::*;
pub use climate::Climate;
pub use committee::*;
pub use conflict::*;
pub use crisis::*;
pub use economy::*;
pub use events::*;
pub use audience::*;
pub use tenure::*;
pub use ballot::*;
pub use cabinet::*;
pub use skills::{Skill, Skills, SCHOOLS, SUBJECTS, matter};
pub use cohorts::*;
pub use faith::*;
pub use god::*;
pub use health::*;
pub use info::*;
pub use interest::*;
pub use refuge::*;
pub use homefront::*;
pub use prisons::*;
pub use folk::*;
pub use hospitals::*;
pub use crime::{Offence, crime_rules};
pub use towns::{TownBook, Towns};
pub use roads::*;
pub use schools::*;
pub use forces::*;
pub use infra::*;
pub use lanes::*;
pub use minds::*;
pub use institutions::*;
pub use market::{Floor, Market};
pub use nations::*;
pub use night::*;
pub use trail::*;
pub use orgs::Orgs;
pub use people::*;
pub use politics::*;
pub use powers::*;
pub use rollout::*;
pub use society::*;
pub use tech::*;
pub use vitals::*;
pub use territory::*;

use crate::{data::*, ids::*, laws::Measure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const WEEKS_PER_MONTH: u32 = 4;
pub const WEEKS_PER_YEAR: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Date(pub i32);
impl Date {
    pub fn new(year: i32, month: u32) -> Self { Date(year * 12 + month as i32 - 1) }
    pub fn year(self) -> i32 { self.0.div_euclid(12) }
    pub fn month(self) -> u32 { self.0.rem_euclid(12) as u32 + 1 }
    pub fn plus(self, months: i32) -> Self { Date(self.0 + months) }
    pub fn months_since(self, o: Date) -> i32 { self.0 - o.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tier { Full, Simple }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Controller {
    Algorithm,
    Llm { profile: String },
    Player { player: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub lang: String,
    pub edited: bool,
    pub start: Date,
    #[serde(default, skip_serializing_if = "MindSettings::is_default")]
    pub minds: MindSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Country {
    pub id: CountryId,
    pub iso3: String,
    pub tier: Tier,
    pub color: String,
    pub capital: RegionId,
    pub currency: CurrencyDef,
    pub blocs: Vec<String>,
    pub controller: Controller,
    pub policies: Vec<f64>,
    pub measures: Vec<Measure>,
    pub pending_ops: Vec<(crate::laws::LawOp, CauseId)>,
    #[serde(default)]
    pub institutions: Institutions,
    pub regions: Vec<Region>,
    pub firms: Vec<Firm>,
    pub econ: Econ,
    pub society: Society,
    pub politics: Politics,
    pub services: Services,
    pub military: Military,
    #[serde(default)]
    pub forces: Forces,
    #[serde(default)]
    pub tech: Tech,
    pub media: Vec<MediaOutlet>,
    pub ai: AiState,
    pub history: BTreeMap<String, Vec<f32>>,
    pub explain: crate::explain::Explain,
    #[serde(default)]
    pub why: crate::why::Why,
    #[serde(default)]
    pub market: Floor,
    #[serde(default)]
    pub bureaus: Bureaus,
}
pub fn portions(regions: &[Region], size: impl Fn(&Region) -> f64) -> Vec<f64> {
    let free = regions.iter().any(|r| r.occupied_by.is_none());
    let raw: Vec<f64> = regions.iter().map(|r| if free && r.occupied_by.is_some() { 0.0 } else { size(r).max(0.0) }).collect();
    let sum: f64 = raw.iter().sum();
    if sum > 0.0 { raw.iter().map(|x| x / sum).collect() } else { vec![1.0 / regions.len().max(1) as f64; regions.len()] }
}
impl Country {
    pub fn give(&mut self, from: crate::ledger::Acc, group: GroupKind, sum: f64, flow: crate::ledger::Flow) -> f64 {
        let k = group.i();
        let parts = portions(&self.regions, |r| r.groups[k].size);
        self.regions.iter().zip(parts).map(|(r, p)| self.econ.ledger.pay(from, r.groups[k].acc, sum * p, flow)).sum()
    }
    pub fn group_views(&self) -> Vec<Views> {
        let n = self.regions.first().map_or(0, |r| r.groups.len());
        (0..n).map(|g| {
            let all: f64 = self.regions.iter().map(|r| r.groups[g].size.max(0.0)).sum();
            let part = |r: &Region| if all > 0.0 { r.groups[g].size.max(0.0) / all } else { 1.0 / self.regions.len() as f64 };
            std::array::from_fn(|v| self.regions.iter().map(|r| r.groups[g].views[v] * part(r)).sum())
        }).collect()
    }
    pub fn full(&self) -> bool { self.tier == Tier::Full }
    pub fn alive(&self) -> bool { !self.regions.is_empty() }
    pub fn policy(&self, p: PolicyId) -> f64 { self.policies[p.i()] }
    pub fn population(&self) -> f64 { self.regions.iter().map(|r| r.pop.total()).sum() }
    pub fn unrest(&self) -> f64 { self.regions.iter().map(|r| r.unrest).sum::<f64>() / self.regions.len().max(1) as f64 }
    pub fn blame_unrest(&mut self, key: &str, was: f64, cause: Option<CauseId>) {
        let d = self.unrest() - was;
        self.explain.add("unrest", key, d, cause);
        self.society.causes.unrest += d;
        tell(&mut self.society.causes.unrest_told, key, d, cause);
    }
    pub fn blame_trust(&mut self, key: &str, was: f64, cause: Option<CauseId>) {
        let d = self.society.trust - was;
        self.explain.add("trust", key, d, cause);
        if self.why.trails.contains_key("trust") { self.why.add("trust", key, cause, d); }
        self.society.causes.trust += d;
        tell(&mut self.society.causes.trust_told, key, d, cause);
    }
    pub fn in_bloc(&self, b: &str) -> bool { self.blocs.iter().any(|x| x == b) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub lat: f64,
    pub lon: f64,
    pub area: f64,
    pub coastal: bool,
    pub occupied_by: Option<CountryId>,
    pub pop: Population,
    pub groups: Vec<Group>,
    pub econ: RegionEcon,
    pub damage: f64,
    pub unrest: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sparks: Vec<f64>,
    #[serde(default)]
    pub ward: Ward,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub date: Date,
    pub week: u32,
    pub settings: Settings,
    pub countries: Vec<Country>,
    pub region_loc: Vec<(CountryId, u16)>,
    pub people: Vec<Person>,
    pub ties: Ties,
    pub network: Network,
    pub trade: Trade,
    pub diplomacy: Diplomacy,
    pub crypto: Vec<Crypto>,
    pub gangs: Vec<Gang>,
    pub ops: Vec<Operation>,
    pub wars: Vec<War>,
    pub causes: Vec<Cause>,
    pub events: Vec<Event>,
    pub impacts: Vec<Impact>,
    pub talks: Vec<Conversation>,
    #[serde(default)]
    pub climate: Climate,
    #[serde(default)]
    pub progress: Progress,
    #[serde(default)]
    pub warfare: Warfare,
    #[serde(default)]
    pub orgs: Orgs,
    #[serde(default)]
    pub plagues: Plagues,
    #[serde(default, skip_serializing_if = "Territory::is_empty")]
    pub territory: Territory,
    #[serde(default)]
    pub info: Info,
    #[serde(default)]
    pub borders: Borders,
    #[serde(default)]
    pub interest: Interest,
    #[serde(default, skip_serializing_if = "God::is_empty")]
    pub god: God,
    #[serde(default, skip_serializing_if = "Conflicts::is_empty")]
    pub conflict: Conflicts,
    #[serde(default)]
    pub market: Market,
    #[serde(default)]
    pub lanes: Lanes,
    #[serde(default, skip_serializing_if = "Minds::is_empty")]
    pub minds: Minds,
    #[serde(skip)]
    pub opening: Option<std::sync::Arc<World>>,
}

impl World {
    pub fn late(&self) -> &World { self.opening.as_deref().unwrap_or(self) }
    pub fn fresh(&self) -> bool { self.date <= self.settings.start }
    pub fn country(&self, id: CountryId) -> &Country { &self.countries[id.i()] }
    pub fn country_mut(&mut self, id: CountryId) -> &mut Country { &mut self.countries[id.i()] }
    pub fn region(&self, id: RegionId) -> &Region { let (c, i) = self.region_loc[id.i()]; &self.countries[c.i()].regions[i as usize] }
    pub fn region_mut(&mut self, id: RegionId) -> &mut Region { let (c, i) = self.region_loc[id.i()]; &mut self.countries[c.i()].regions[i as usize] }
    pub fn person(&self, id: PersonId) -> &Person { &self.people[id.i()] }
    pub fn chief(&self, c: CountryId) -> Option<PersonId> {
        let p = &self.country(c).politics;
        let own = |x: &PersonId| self.people.get(x.i()).is_some_and(|q| q.country == c);
        let ruler = p.ruler.as_ref().filter(|_| p.regime != Regime::ConstitutionalMonarchy).and_then(|r| r.person).filter(own);
        ruler.or(Some(p.government.leader).filter(own)).or_else(|| p.presidency.as_ref().filter(|_| p.regime == Regime::Presidential).and_then(|r| r.person).filter(own))
    }
    pub fn person_mut(&mut self, id: PersonId) -> &mut Person { &mut self.people[id.i()] }
    pub fn firm(&self, id: FirmId) -> &Firm { &self.countries[id.country().i()].firms[id.idx()] }
    pub fn firm_mut(&mut self, id: FirmId) -> &mut Firm { &mut self.countries[id.country().i()].firms[id.idx()] }
    pub fn slots(&self) -> impl Iterator<Item = CountryId> + use<> { (0..self.countries.len() as u16).map(CountryId) }
    pub fn country_ids(&self) -> impl Iterator<Item = CountryId> + use<> { let gone: Vec<CountryId> = self.countries.iter().filter(|c| !c.alive()).map(|c| c.id).collect(); self.slots().filter(move |c| !gone.contains(c)) }
    pub fn stir(&mut self, r: RegionId, to: f64, key: &str, cause: Option<CauseId>) {
        let (c, i) = self.region_loc[r.i()];
        let c = &mut self.countries[c.i()];
        let was = c.unrest();
        c.regions[i as usize].unrest = to;
        c.blame_unrest(key, was, cause);
    }
    pub fn owner(&self, r: RegionId) -> CountryId { self.region_loc[r.i()].0 }

    pub fn told(&self) -> (u32, u32) { (self.causes.len() as u32, self.events.len() as u32) }
    pub fn credit(&mut self, params: &serde_json::Value, from: (u32, u32)) {
        if let Some(id) = params[MIND].as_u64() { self.mark(id as u32, from); }
    }
    pub fn mark(&mut self, decision: u32, from: (u32, u32)) {
        let to = self.told();
        if to != from { self.minds.marks.push(MindMark { decision, causes: (from.0, to.0), events: (from.1, to.1) }); }
    }
    pub fn cause(&mut self, actor: Option<CountryId>, key: &str, args: Args, secret: bool) -> CauseId {
        self.causes.push(Cause { date: self.date, actor, key: key.into(), args, secret });
        CauseId(self.causes.len() as u32 - 1)
    }
    pub fn emit(&mut self, mut e: Event) -> u32 {
        if e.region.is_none() { e.region = e.entities.iter().find_map(|x| match x { EntityRef::Region(r) => Some(*r), _ => None }); }
        e.id = self.events.len() as u32;
        e.date = self.date;
        self.events.push(e);
        self.events.len() as u32 - 1
    }
    pub fn impact(&mut self, target: EntityRef, magnitude: f64, money: f64, cause: CauseId) {
        if let EntityRef::Firm(f) = target && magnitude.abs() > 1e-3 && self.countries.get(f.country().i()).is_some_and(|c| c.market.at(f.idx()).is_some()) { self.market.news.push((f, magnitude, cause)); }
        if magnitude.abs() > 1e-4 || money.abs() > 1e-6 { self.impacts.push(Impact { target, magnitude, money, cause }); }
    }
    pub fn reindex_regions(&mut self) {
        for (ci, c) in self.countries.iter().enumerate() {
            for (ri, r) in c.regions.iter().enumerate() { self.region_loc[r.id.i()] = (CountryId(ci as u16), ri as u16); }
        }
    }
    pub fn name(&self, data: &GameData, e: EntityRef, lang: &str) -> String {
        let pl = lang == "pl";
        let pick = |a: &str, b: &str| if pl { a.to_string() } else { b.to_string() };
        match e {
            EntityRef::Country(c) => data.countries.get(c.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Region(r) => data.regions.get(r.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Firm(f) => self.countries.get(f.country().i()).and_then(|c| c.firms.get(f.idx())).map(|f| f.name.clone()),
            EntityRef::Person(p) => self.people.get(p.i()).map(|p| p.called(lang)),
            EntityRef::Party(c, i) => self.countries.get(c.i()).and_then(|c| c.politics.parties.get(i as usize)).map(|p| pick(&p.name_pl, &p.name_en)),
            EntityRef::Media(c, i) => self.countries.get(c.i()).and_then(|c| c.media.get(i as usize)).map(|m| m.name.clone()),
            EntityRef::Agency(_, i) => Some(data.text(lang, &format!("agency.{i}")).to_string()),
            EntityRef::Group(_, i) => GroupKind::ALL.get(i as usize).map(|g| data.text(lang, &format!("group.{}", g.id())).to_string()),
            EntityRef::Industry(_, i) => data.industries.get(i.i()).map(|d| pick(&d.name_pl, &d.name_en)),
            EntityRef::Gang(g) => self.gangs.get(g.i()).map(|g| g.name.strip_prefix('#').map_or_else(|| g.name.clone(), |k| data.text(lang, k).to_string())),
        }.unwrap_or_else(|| e.to_string())
    }
    fn part(&self, data: &GameData, lang: &str, x: &serde_json::Value, linked: bool) -> String {
        let args: Args = match x { serde_json::Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(), v => [("part".to_string(), v.clone())].into() };
        let key = args.get("text").and_then(|t| t.as_str()).unwrap_or("list.part").to_string();
        self.render_as(data, lang, &key, &args, linked)
    }
    pub fn render(&self, data: &GameData, lang: &str, key: &str, args: &Args) -> String { self.render_as(data, lang, key, args, false) }
    pub fn render_linked(&self, data: &GameData, lang: &str, key: &str, args: &Args) -> String { self.render_as(data, lang, key, args, true) }
    fn render_as(&self, data: &GameData, lang: &str, key: &str, args: &Args, linked: bool) -> String {
        let mut out = data.text(lang, key).to_string();
        for (k, v) in args {
            let s = match v {
                serde_json::Value::String(s) => match s.parse::<EntityRef>() {
                    Ok(e) if linked && !matches!(e, EntityRef::Group(..) | EntityRef::Industry(..) | EntityRef::Agency(..)) => format!("[[{e}|{}]]", self.name(data, e, lang).replace(['[', ']', '|'], "")),
                    Ok(e) => self.name(data, e, lang),
                    Err(_) => s.strip_prefix('#').map_or_else(|| spelled(s, lang).to_string(), |key| data.text(lang, key).to_string()),
                },
                serde_json::Value::Array(list) => list.iter().map(|x| self.part(data, lang, x, linked)).collect::<Vec<_>>().join(", "),
                v => v.to_string(),
            };
            let shown = match v { serde_json::Value::Number(n) => figure(n, lang), _ => s.clone() };
            out = out.replace(&format!("{{{k}}}"), &shown).replace(&format!("{{{k}:money}}"), &format!("¤{s}¤"));
        }
        out
    }
}

pub fn figure(n: &serde_json::Number, lang: &str) -> String {
    let Some(x) = n.as_f64() else { return n.to_string() };
    if !x.is_finite() || x.abs() >= 1e15 { return n.to_string(); }
    let (comma, gap) = if lang == "pl" { (",", "\u{a0}") } else { (".", ",") };
    let places = if x.fract() == 0.0 { 0 } else if x.abs() >= 1.0 { 2 } else { 3 };
    let plain = format!("{:.*}", places, x.abs());
    let (whole, part) = plain.split_once('.').unwrap_or((&plain, ""));
    let part = part.trim_end_matches('0');
    let mut out = String::new();
    if x < 0.0 && (whole != "0" || !part.is_empty()) { out.push('-'); }
    if whole.len() > 4 { for (i, c) in whole.chars().enumerate() { if i > 0 && (whole.len() - i) % 3 == 0 { out.push_str(gap); } out.push(c); } } else { out.push_str(whole); }
    if !part.is_empty() { out.push_str(comma); out.push_str(part); }
    out
}
