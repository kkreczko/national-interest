pub mod calls;
pub mod acts;
pub mod court;
pub mod gate;
pub mod house;
pub mod inquiry;
pub mod panels;
pub mod pens;
pub mod president;
pub mod regions;
pub mod rules;
pub mod view;

use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct RawHouse { name_pl: String, name_en: String, seats: u32, power: HousePower, basis: HouseBasis, needed: f64, exempt_budget: bool, overturn: f64, delay: i32, shares: BTreeMap<String, f64>, next: Option<String>, cycle: i32, part: f64 }
#[derive(Deserialize)]
struct RawCourt { name_pl: String, name_en: String, size: u32, term_months: i32, appoint: Appoint, reach: f64, authority: f64, bench: BTreeMap<String, u32>, doctrine: bool }
#[derive(Deserialize)]
struct Raw { houses: BTreeMap<String, RawHouse>, courts: BTreeMap<String, RawCourt>, federal: BTreeMap<String, f64> }

fn date(s: &str) -> Option<Date> { let (y, m) = s.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok()?)) }

pub fn init(w: &mut World, ctx: &Ctx) {
    let Some(raw) = ctx.data.extra("politics/powers.json") else { return };
    let mut raw: Raw = serde_json::from_value(raw).unwrap_or_else(|e| panic!("politics/powers.json: {e}"));
    let start = w.date;
    for i in 0..w.countries.len() {
        let id = CountryId(i as u16);
        let iso = w.country(id).iso3.clone();
        if !w.country(id).full() { continue; }
        let parties = w.country(id).politics.parties.iter().map(|q| q.short.clone()).collect::<Vec<_>>();
        let find = |s: &str| parties.iter().position(|x| x == s);
        let mut p = Powers { federal: raw.federal.get(&iso).copied().unwrap_or(0.0), ..Default::default() };
        if let Some(h) = raw.houses.remove(&iso) {
            let mut shares = vec![0.0; parties.len()];
            for (k, v) in &h.shares { shares[find(k).unwrap_or_else(|| panic!("powers.json: {iso} {k}"))] = *v; }
            p.house = Some(House { name_pl: h.name_pl, name_en: h.name_en, seats: h.seats, power: h.power, basis: h.basis, needed: h.needed, exempt_budget: h.exempt_budget, overturn: h.overturn, delay: h.delay, shares, next: h.next.as_deref().and_then(date), cycle: h.cycle, part: h.part });
        }
        w.country_mut(id).politics.powers = p;
        if w.country(id).politics.powers.federal > 0.0 { regions::init(w, ctx, id); }
        if let Some(k) = raw.courts.remove(&iso) {
            let bench: Vec<(u8, u32)> = k.bench.iter().map(|(s, n)| (find(s).unwrap_or_else(|| panic!("powers.json: {iso} {s}")) as u8, *n)).collect();
            let c = Court { name_pl: k.name_pl, name_en: k.name_en, size: k.size, term_months: k.term_months, appoint: k.appoint, reach: k.reach, authority: k.authority, doctrine: k.doctrine, ..Default::default() };
            court::init(w, ctx, id, c, &bench, start);
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    if !co.full() { return; }
    panels::month(w, ctx.data, c);
    let co = w.country(c);
    let (has_president, has_court, has_regions, has_house) = (co.politics.presidency.is_some(), co.politics.powers.court.is_some(), !co.politics.powers.governors.is_empty(), co.politics.powers.house.is_some());
    if has_president { president::month(w, ctx, c); }
    if has_house { house::month(w, ctx.data, c); }
    if has_regions { regions::month(w, ctx.data, c); }
    if has_court { court::month(w, ctx, c); }
}

pub fn enacted(w: &mut World, ctx: &Ctx, c: CountryId, ops: &[LawOp], reading: Option<court::Reading>, mood: &[f64], cause: CauseId, exposures: &[Exposure]) {
    if !w.country(c).full() { return; }
    if !w.country(c).politics.powers.governors.is_empty() { regions::enacted(w, ctx, c, ops, mood, cause); }
    if let Some(r) = reading { court::consider(w, ctx, c, r, mood, cause, exposures); }
}

pub fn budgetary(data: &GameData, ops: &[LawOp]) -> bool {
    ops.iter().all(|o| match o {
        LawOp::SetPolicy { policy, .. } => data.find_policy(policy).is_some_and(|p| matches!(data.policies[p.i()].domain.as_str(), "tax" | "spending" | "welfare") || data.policies[p.i()].unit == "gdp"),
        LawOp::Subsidy { .. } | LawOp::Program { .. } | LawOp::CancelProgram { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. } => true,
        _ => false,
    })
}
pub fn title_of(w: &World, c: CountryId, cause: CauseId) -> String { w.country(c).politics.laws.iter().rev().find(|l| l.cause == cause).map_or(String::new(), |l| l.title.clone()) }
