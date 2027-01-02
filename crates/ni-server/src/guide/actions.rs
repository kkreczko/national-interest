use crate::{cards::Desk, game::{Game, Mode}};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize)]
pub struct Rules { pub pages: BTreeMap<String, Vec<String>>, pub own: Vec<String>, tried: usize }
impl Rules {
    pub fn of(d: &GameData) -> &Rules { d.table(|d| d.extra("guide/actions.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/guide/actions.json does not say where each order is given")) }
    pub fn page(&self, id: &str) -> Option<&str> { self.pages.iter().find(|x| x.1.iter().any(|a| a == id)).map(|x| x.0.as_str()) }
}

pub fn given<'a>(g: &'a Game) -> impl Iterator<Item = &'a ActionDef> {
    let rule = Rules::of(&g.engine.data);
    g.engine.actions().filter(move |a| !a.editor && !a.id.starts_with("god.") && !rule.own.contains(&a.id))
}

fn short(g: &Game, c: CountryId, x: &Preview) -> Option<String> {
    let co = g.engine.world.country(c);
    let (have, need) = (co.politics.capital, x.cost.capital);
    if have < need { return Some(format!("not enough political capital: {need:.0} needed, {have:.0} available")); }
    let (have, need) = (co.services.points, x.cost.covert);
    (have < need).then(|| format!("not enough covert points: {need:.0} needed, {have:.0} available"))
}

enum Found { Free, Shut(String), Open }

fn choices(g: &Game, c: CountryId, k: &ParamKind) -> Option<Vec<Value>> {
    let w = &g.engine.world;
    Some(match k {
        ParamKind::Bool => vec![json!(true), json!(false)],
        ParamKind::Choice { options } if !options.is_empty() => options.iter().map(|x| json!(x)).collect(),
        ParamKind::Number { min, max, unit } if min.is_finite() && !matches!(unit.as_str(), "id" | "index") => vec![json!(min + 0.1 * (max - min))],
        ParamKind::Country => { let near = w.neighbours(c); near.iter().copied().chain(w.countries.iter().map(|x| x.id).filter(|x| !near.contains(x))).filter(|x| *x != c && w.country(*x).alive()).map(|x| json!(g.engine.data.countries[x.i()].iso3)).collect() }
        ParamKind::Region => w.country(c).regions.iter().chain(w.countries.iter().filter(|x| x.id != c && x.alive()).flat_map(|x| &x.regions)).map(|r| json!(EntityRef::Region(r.id))).collect(),
        _ => return None,
    })
}

fn aimed(g: &Game, def: &ActionDef, at: Option<EntityRef>) -> Option<(String, Value)> {
    def.params.iter().find_map(|p| match (&p.kind, at?) {
        (ParamKind::Country, EntityRef::Country(x)) => Some((p.id.clone(), json!(g.engine.data.countries.get(x.i())?.iso3))),
        (ParamKind::Region, EntityRef::Region(_)) => Some((p.id.clone(), json!(at))),
        _ => None,
    })
}

fn seek(g: &Game, c: CountryId, def: &ActionDef, aim: Option<&(String, Value)>, most: usize) -> Found {
    let set = |p: &ParamDef| match aim.filter(|x| x.0 == p.id) { Some(x) => Some(vec![x.1.clone()]), None => choices(g, c, &p.kind) };
    let Some(sets) = def.params.iter().filter(|p| !p.optional).map(|p| Some((p.id.as_str(), set(p)?))).collect::<Option<Vec<_>>>() else { return Found::Open };
    let all = sets.iter().map(|s| s.1.len()).fold(1usize, usize::saturating_mul);
    if all == 0 { return Found::Open; }
    let mut why = String::new();
    for n in 0..all.min(most) {
        let mut rest = n;
        let params: serde_json::Map<String, Value> = sets.iter().rev().map(|(k, v)| { let x = v[rest % v.len()].clone(); rest /= v.len(); (k.to_string(), x) }).collect();
        let r = g.engine.preview(&Command::new(c, Source::Player, &def.id, Value::Object(params))).map_err(|e| e.to_string()).and_then(|x| short(g, c, &x).map_or(Ok(()), Err));
        match r { Ok(()) => return Found::Free, Err(e) => if why.is_empty() { why = e } }
    }
    if all > most { Found::Open } else { Found::Shut(why) }
}

pub fn shut(g: &Game, c: CountryId, id: &str) -> Option<String> {
    let def = g.engine.actions().find(|a| a.id == id)?;
    match seek(g, c, def, None, Rules::of(&g.engine.data).tried) { Found::Shut(e) => Some(e), Found::Free | Found::Open => None }
}

pub fn read(g: &Game, v: Viewer, c: CountryId, lang: &str, p: &Value) -> Value {
    let rule = Rules::of(&g.engine.data);
    let desk = Desk { g, v, lang, months: 12 };
    let page = p["page"].as_str().filter(|x| !x.is_empty());
    let item: Option<EntityRef> = p["item"].as_str().and_then(|x| x.parse().ok());
    let here = |id: &str| -> Option<&str> {
        let Some(page) = page else { return Some(rule.page(id).unwrap_or_default()) };
        rule.pages.iter().find(|(k, list)| (k.as_str() == page || k.split('/').next() == Some(page)) && list.iter().any(|a| a == id)).map(|x| x.0.as_str())
    };
    let known = page.is_none_or(|page| rule.pages.keys().any(|k| k == page || k.split('/').next() == Some(page)));
    let order = |id: &str| page.and_then(|k| rule.pages.get(k)).and_then(|l| l.iter().position(|a| a == id)).unwrap_or(0);
    let mut list: Vec<(usize, Value)> = if g.meta.mode != Mode::Play { vec![] } else { given(g).filter_map(|a| {
        let aim = aimed(g, a, item);
        if here(&a.id).is_none() && (known || aim.is_none()) { return None; }
        let blocked = match seek(g, c, a, aim.as_ref(), rule.tried) { Found::Shut(e) => json!(e), Found::Free | Found::Open => Value::Null };
        let needs: Vec<&str> = a.params.iter().filter(|p| !p.optional && aim.as_ref().is_none_or(|x| x.0 != p.id)).map(|p| p.id.as_str()).collect();
        let params: serde_json::Map<String, Value> = aim.iter().cloned().collect();
        Some((order(&a.id), json!({"id": a.id, "title": desk.t(&format!("action.{}", a.id)), "text": desk.t(&format!("action.{}.desc", a.id)), "blocked": blocked, "needs": needs, "page": rule.page(&a.id), "order": {"action": a.id, "params": params}})))
    }).collect() };
    list.sort_by_key(|x| x.0);
    json!({"page": page, "actions": list.into_iter().map(|x| x.1).collect::<Vec<_>>()})
}
