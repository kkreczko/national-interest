use crate::{power::*, rules::rules};
use ni_core::prelude::*;
use ni_nations::territory;
use std::collections::BTreeMap;

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("cede", MAP, Regions, vec![ask("to", Kind::State)], |w, a| { let to = a.state(w, "to").ok_or("name the states")?; if a.aim.regions.iter().all(|r| w.owner(*r) == to) { return Err("these regions already belong to this state".into()); } still(w, a)?; Ok(guess(&[("people", a.aim.regions.iter().filter(|r| w.owner(**r) != to).map(|r| w.region(*r).pop.total()).sum::<f64>() * 1000.0)])) }, |w, a| { let to = a.state(w, "to").unwrap_or_default(); let list = a.aim.regions.clone(); hand(w, a, list, to); Ok(()) }),
        power("found", MAP, Regions, vec![maybe("name_pl", Kind::Text), maybe("name_en", Kind::Text), maybe("regime", Kind::Choice(crate::politics::regimes().iter().map(|s| s.to_string()).collect()))], |w, a| { still(w, a)?; let m = by_state(w, &a.aim.regions); if m.len() > 1 { return Err("a new state must come out of one state; merge the lands first".into()); } if m.iter().any(|(c, v)| v.len() >= w.country(*c).regions.len()) { return Err("the old state must keep at least one region".into()); } Ok(guess(&[("people", a.aim.regions.iter().map(|r| w.region(*r).pop.total()).sum::<f64>() * 1000.0)])) }, found),
        power("merge", MAP, States, vec![ask("into", Kind::State)], |w, a| { let to = a.state(w, "into").ok_or("name the states")?; if a.aim.states.iter().all(|c| *c == to) { return Err("choose another country".into()); } still(w, a)?; Ok(Guess::new()) }, |w, a| { let to = a.state(w, "into").unwrap_or_default(); let list = a.aim.states.iter().filter(|c| **c != to).flat_map(|c| w.country(*c).regions.iter().map(|r| r.id)).collect(); hand(w, a, list, to); Ok(()) }),
        power("partition", MAP, States, vec![], |w, a| { still(w, a)?; let n = split(w, a); if n.is_empty() { Err("this state has no land neighbours to divide it".into()) } else { Ok(guess(&[("states", n.len() as f64)])) } }, |w, a| { for (to, list) in split(w, a) { hand(w, a, list, to); } Ok(()) }),
    ]
}
fn still(w: &World, a: &Cast) -> Result<(), String> { if a.aim.regions.iter().any(|r| w.territory.moving(*r)) { Err("these regions are already changing hands".into()) } else { Ok(()) } }
fn hand(w: &mut World, a: &mut Cast, list: Vec<RegionId>, to: CountryId) {
    for (from, regions) in by_state(w, &list) {
        if from == to { continue; }
        let whole = regions.len() >= w.country(from).regions.len();
        let cause = natural(w, "redrawn", args! {"country" => EntityRef::Country(from), "to" => EntityRef::Country(to)});
        territory::queue(w, Handover { kind: if whole { Passing::Union } else { Passing::Cession }, basis: Basis::Treaty, from, to: Some(to), regions, by: Some(to), cause, ..Default::default() });
    }
    a.until = Some(w.date.plus(1));
}
fn found(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let list = a.aim.regions.clone();
    let from = w.owner(list[0]);
    let main = largest(w, &list);
    let known = territory::known(a.ctx.data, main).filter(|k| a.ctx.data.find_country(&k.iso3).is_none_or(|c| !w.country(c).alive()));
    let (pl, en) = (a.s("name_pl").trim().replace('|', " "), a.s("name_en").trim().replace('|', " "));
    let (pl, en) = (if pl.is_empty() { en.clone() } else { pl.clone() }, if en.is_empty() { pl } else { en });
    let state = if en.is_empty() { known.map(|k| k.iso3.clone()) } else { Some(format!("{pl}|{en}")) };
    let regime = crate::politics::regime_of(a.s("regime")).or(Some(w.country(from).politics.regime));
    let share = list.iter().map(|r| w.region(*r).pop.total()).sum::<f64>() / w.country(from).population().max(1e-9);
    let cause = natural(w, "independence", args! {"region" => EntityRef::Region(main), "country" => EntityRef::Country(from)});
    territory::queue(w, Handover { kind: Passing::Secession, basis: Basis::Consent, from, to: None, state, regions: list, debt: rule.land.debt, army: rule.land.army * share.min(1.0), regime, support: rule.land.support, cause, ..Default::default() });
    a.until = Some(w.date.plus(1));
    Ok(())
}
fn split(w: &World, a: &Cast) -> BTreeMap<CountryId, Vec<RegionId>> {
    let mut home: BTreeMap<RegionId, CountryId> = BTreeMap::new();
    let mine: Vec<RegionId> = a.aim.states.iter().flat_map(|c| w.country(*c).regions.iter().map(|r| r.id)).collect();
    let lands = |e: &&Edge| matches!(e.mode, Mode::Road | Mode::Rail);
    loop {
        let mut new: Vec<(RegionId, CountryId)> = vec![];
        for r in mine.iter().filter(|r| !home.contains_key(r)) {
            let mut votes: BTreeMap<CountryId, u32> = BTreeMap::new();
            for e in w.network.edges.iter().filter(lands) {
                let o = if e.a == r.0 { RegionId(e.b) } else if e.b == r.0 { RegionId(e.a) } else { continue };
                let c = home.get(&o).copied().or_else(|| Some(w.owner(o)).filter(|c| !a.aim.states.contains(c)));
                if let Some(c) = c { *votes.entry(c).or_default() += 1; }
            }
            if let Some((c, _)) = votes.into_iter().max_by_key(|(c, n)| (*n, std::cmp::Reverse(*c))) { new.push((*r, c)); }
        }
        if new.is_empty() { break; }
        home.extend(new);
    }
    if let Some(c) = home.values().next().copied() { for r in mine { home.entry(r).or_insert(c); } }
    let mut out: BTreeMap<CountryId, Vec<RegionId>> = BTreeMap::new();
    for (r, c) in home { out.entry(c).or_default().push(r); }
    out
}
