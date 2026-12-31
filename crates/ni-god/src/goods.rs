use crate::{power::*, rules::{Rules, rules}};
use ni_core::prelude::*;
use std::collections::BTreeSet;

const ORES: [&str; 13] = ["oil_extraction", "gas_extraction", "coal_mining", "uranium_mining", "iron_mining", "nonferrous_mining", "bauxite_mining", "critical_minerals", "gold_mining", "salts_quarrying", "forestry", "fishing", "cash_crops"];

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("discover", RESOURCES, Regions, vec![pick("deposit", &ORES), share("size"), num("months", "months")], |w, a| Ok(guess(&[("world_output", world(w, a)?), ("states", a.aim.states.len() as f64)])), discover),
        power("exhaust", RESOURCES, Regions, vec![pick("deposit", &ORES), share("share")], |w, a| output(w, a, &[a.s("deposit")]).map(|v| guess(&[("output_share", v)])), |w, a| { let k = 1.0 - a.n("share"); let i = a.s("deposit").to_string(); told(w, a, "exhausted", &i); choke(w, a, &[&i], k) }),
        power("supply", MONEY, States, vec![ask("good", Kind::Good), share("change"), num("months", "months")], makers, |w, a| { let k = 1.0 + a.n("change"); flood(w, a, k) }),
        power("price", MONEY, States, vec![ask("good", Kind::Good), share("change"), num("months", "months")], |w, a| { let mut g = makers(w, a)?; g.insert("supply_change".into(), dear(rules(a.ctx.data), a.n("change")) - 1.0); Ok(g) }, dearer),
        power("stock", MONEY, Regions, vec![ask("good", Kind::Good), share("change")], stored, heap),
    ]
}

fn dear(rule: &Rules, x: f64) -> f64 { (1.0 + x).powf(-rule.goods.elasticity) }
fn cost(w: &World, states: &[CountryId], g: usize) -> f64 {
    let (sum, all) = states.iter().map(|c| w.country(*c)).filter(|c| c.alive()).fold((0.0, 0.0), |s, c| { let v = c.econ.m.gdp / c.econ.m.fx.max(1e-9); (s.0 + v * c.econ.price[g] / c.econ.m.cpi.max(1e-9), s.1 + v) });
    sum / all.max(1e-9)
}
fn dearer(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (g, k) = (a.good("good"), dear(rule, a.n("change")));
    let want = cost(w, &a.aim.states, g) * (1.0 + a.n("change"));
    flood(w, a, k)?;
    if let Some(s) = a.spells.last_mut() { s.values.insert("want".into(), want); s.values.insert("good".into(), g as f64); }
    Ok(())
}
pub fn steer(w: &mut World, d: &GameData, s: &mut Spell) {
    let rule = rules(d);
    let Some(want) = s.values.get("want").copied() else { return };
    let (was, now) = (s.value("factor"), cost(w, &s.states, s.value("good") as usize).max(1e-9));
    let seen = s.values.get("aim").copied().unwrap_or(now);
    let aim = seen * ((want / seen).ln() / rule.goods.reach).exp();
    s.values.insert("aim".into(), aim);
    let speed = s.values.insert("seen".into(), now).map_or(0.0, |x| (now / x).ln());
    let miss = (want / now).ln() / rule.goods.reach;
    let owed = s.value("owed") + (aim / now).ln() / rule.goods.reach.powi(2);
    s.values.insert("owed".into(), owed);
    let push = miss + owed - speed;
    let next = (was * (-rule.goods.pull * push).exp().clamp(1.0 / rule.goods.stride, rule.goods.stride)).clamp(rule.goods.held[0], rule.goods.held[1]);
    scale(w, d, &s.regions, &s.what, next / was);
    s.values.insert("factor".into(), next);
    let g = s.value("good") as usize;
    if d.goods[g].tonnes > 0.0 { let k = (-rule.goods.heap * push).exp().clamp(rule.goods.heap_span[0], rule.goods.heap_span[1]); for r in &s.regions { pile(w, *r, g, k); } }
}
fn makers_of(a: &Cast) -> Vec<String> { let rule = rules(a.ctx.data); let d = a.ctx.data; let g = a.good("good"); d.industries.iter().filter(|i| i.outputs.iter().any(|(o, k)| o.i() == g && *k > rule.goods.trace)).map(|i| i.id.clone()).collect() }
fn sum(w: &World, list: &BTreeSet<RegionId>, ids: &[usize]) -> f64 { w.countries.iter().map(|c| c.econ.plants.iter().filter(|p| ids.contains(&p.industry.i()) && list.contains(&c.regions[p.region as usize].id)).map(|p| p.capacity * p.tfp).sum::<f64>()).sum() }
fn all(w: &World, ids: &[usize]) -> f64 { w.countries.iter().flat_map(|c| &c.econ.plants).filter(|p| ids.contains(&p.industry.i())).map(|p| p.capacity * p.tfp).sum() }
fn index(d: &GameData, ids: &[&str]) -> Vec<usize> { ids.iter().filter_map(|i| d.find_industry(i)).map(|i| i.i()).collect() }

pub fn output(w: &World, a: &Cast, ids: &[&str]) -> Result<f64, String> {
    let ids = index(a.ctx.data, ids);
    let here = sum(w, &a.aim.regions.iter().copied().collect(), &ids);
    if here <= 0.0 { return Err("nothing of this kind is produced there".into()); }
    Ok(here / all(w, &ids).max(1e-12))
}
fn world(w: &World, a: &Cast) -> Result<f64, String> { let ids = index(a.ctx.data, &[a.s("deposit")]); let v = all(w, &ids); if v <= 0.0 { Err("nothing of this kind is produced in the world".into()) } else { Ok(a.n("size")) } }
fn makers(w: &World, a: &Cast) -> Result<Guess, String> { let ids = makers_of(a); output(w, a, &ids.iter().map(String::as_str).collect::<Vec<_>>()).map(|v| guess(&[("output_share", v)])) }
fn stored(w: &World, a: &Cast) -> Result<Guess, String> {
    let g = a.good("good");
    let v: f64 = a.aim.regions.iter().map(|r| w.region(*r).econ.stock[g]).sum();
    if v <= 0.0 { return Err("there is no stock of this good there".into()); }
    Ok(guess(&[("stock_change", v * a.n("change"))]))
}

pub fn scale(w: &mut World, d: &GameData, regions: &[RegionId], what: &str, k: f64) {
    let ids = index(d, &what.split(',').collect::<Vec<_>>());
    let list: BTreeSet<RegionId> = regions.iter().copied().collect();
    let k = k.max(1e-4);
    let own: Vec<usize> = ni_economy::own::list(d).map(|v| v.1).filter(|i| ids.contains(i)).collect();
    for r in regions { for i in &own { *w.region_mut(*r).econ.own.scaled.entry(*i as u16).or_insert(1.0) *= k; } }
    for c in &mut w.countries {
        let here: Vec<bool> = c.regions.iter().map(|r| list.contains(&r.id)).collect();
        for p in c.econ.plants.iter_mut().filter(|p| here[p.region as usize] && ids.contains(&p.industry.i())) { p.capacity *= k; }
    }
}
pub fn choke(w: &mut World, a: &mut Cast, ids: &[&str], k: f64) -> Result<(), String> {
    let what = ids.join(",");
    a.note("output_share", output(w, a, ids)?);
    scale(w, a.ctx.data, &a.aim.regions, &what, k);
    if a.last(w).is_some() { a.spell(w, "capacity", &what, &[("factor", k)]); }
    Ok(())
}
pub fn undo(w: &mut World, d: &GameData, s: &Spell) { scale(w, d, &s.regions, &s.what, 1.0 / s.value("factor").max(1e-4)); }

fn told(w: &mut World, a: &mut Cast, key: &str, i: &str) {
    let rule = rules(a.ctx.data);
    let list = a.aim.regions.clone();
    for (c, v) in by_state(w, &list) {
        let r = largest(w, &v);
        let args = args! {"region" => EntityRef::Region(r), "country" => EntityRef::Country(c), "deposit" => format!("#god.deposit.{i}")};
        let cause = natural(w, key, args.clone());
        seen(w, key, rule.goods.news, Some(c), Some(r), cause, args);
    }
}
fn discover(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let i = a.s("deposit").to_string();
    let k = index(a.ctx.data, &[&i])[0];
    let new = all(w, &[k]) * a.n("size") / a.aim.regions.len().max(1) as f64;
    told(w, a, "found", &i);
    let m = a.n("months").round().max(1.0);
    if m < 2.0 { let list = a.aim.regions.clone(); open(w, &list, k, new); } else { a.spell(w, "digging", &i, &[("step", new / m)]); }
    Ok(())
}
pub fn dig(w: &mut World, d: &GameData, s: &Spell) { if let Some(i) = d.find_industry(&s.what) { open(w, &s.regions, i.i(), s.value("step")); } }
fn open(w: &mut World, regions: &[RegionId], i: usize, n: f64) {
    for r in regions {
        let (c, slot) = w.region_loc[r.i()];
        let co = w.country_mut(c);
        let id = IndustryId(i as _);
        let (a, b) = co.econ.plants.iter().filter(|p| p.industry == id).fold((0.0, 0.0), |s, p| (s.0 + p.tfp * p.capacity, s.1 + p.capacity));
        let tfp = if b > 0.0 { a / b } else { co.econ.x.tfp_index.max(1.0) };
        let owner = co.firms.iter().filter(|f| !f.bankrupt && f.industry == id).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y).then(b.id.cmp(&a.id))).map(|f| f.id);
        let add = n / tfp.max(1e-9);
        match co.econ.plants.iter_mut().find(|p| p.region == slot && p.industry == id) { Some(p) => p.capacity += add * tfp / p.tfp.max(1e-9), None => co.econ.plants.push(Plant { region: slot, industry: id, owner, capacity: add, tfp, workers: 0.0, utilization: 0.0, profit: 0.0, building: 0.0, fitting: 0.0, broken: 0.0 }) }
    }
}
fn pile(w: &mut World, r: RegionId, g: usize, k: f64) -> f64 {
    let c = w.owner(r);
    let s = &mut w.region_mut(r).econ.stock[g];
    let d = *s * (k - 1.0);
    *s += d;
    if let Some(b) = w.country_mut(c).econ.x.book.stock.get_mut(g) { *b += d; }
    d
}
fn heap(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (g, k) = (a.good("good"), 1.0 + a.n("change"));
    for r in a.aim.regions.clone() { let d = pile(w, r, g, k); a.add("change", d); }
    Ok(())
}
fn flood(w: &mut World, a: &mut Cast, k: f64) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let ids = makers_of(a);
    let g = a.good("good");
    if a.ctx.data.goods[g].tonnes > 0.0 { for r in a.aim.regions.clone() { pile(w, r, g, k.min(rule.goods.flood)); } }
    if a.last(w).is_none() { return Ok(()); }
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    choke(w, a, &ids, k)
}
