use crate::{book::*, front};
use ni_core::prelude::*;
use serde::Deserialize;

pub struct Month { pub heat: f64, pub aid: f64, pub men: f64, pub hurt: f64, pub approval: f64, pub home: bool }

pub fn month(k: &Wear, m: &Month) -> f64 {
    let all = k.cost * m.heat * (1.0 - m.aid) + k.losses * m.hurt.min(k.most) * m.heat * (1.0 - m.men) + k.disliked * (k.liked - m.approval).max(0.0);
    if m.home { all * k.home } else { all }
}
pub fn struck(k: &Wear, target: Target, x: f64) -> f64 {
    let s = &k.struck;
    x * match target { Target::Energy => s.energy, Target::Cities => s.cities, Target::Firms => s.firms, Target::Fuel => s.fuel, _ => s.other }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Before { pub men: Option<[f64; 2]>, pub aid: [f64; 2], pub energy: [Vec<f64>; 2] }
#[derive(Deserialize)]
struct Fought { #[serde(default)] before: Before }
#[derive(Default, Deserialize)]
struct Known { #[serde(default)] wars: Vec<Fought> }
fn known(d: &GameData) -> &'static Known { d.table(|d| d.extra("nations/setup.json").map(|x| serde_json::from_value(x).expect("nations/setup.json: wars")).unwrap_or_default()) }

pub fn strikes(waves: &[f64], wreck: f64, months: usize) -> Vec<f64> {
    let force = |part: &f64| -(1.0 - part).ln() / wreck;
    let Some((last, old)) = waves.split_last() else { return vec![0.0; months] };
    let span = if old.is_empty() { months } else { months.min(12) };
    let early = old.iter().map(force).sum::<f64>();
    let (early, late) = if span == months { (0.0, (early + force(last)) / months.max(1) as f64) } else { (early / (months - span) as f64, force(last) / span as f64) };
    (0..months).map(|m| if m + span < months { early } else { late }).collect()
}

pub fn past(w: &mut World, d: &GameData, b: &Book) {
    let spend = d.policy("spend_military").i();
    for i in 0..w.wars.len() {
        let x = &w.wars[i];
        let n = w.date.months_since(x.since);
        if x.until.is_some() || n < 1 { continue; }
        let before = known(d).wars.get(i).map(|f| f.before.clone()).unwrap_or_default();
        let heat = front::scale(w, b, i).heat;
        let months = f64::from(n);
        let mut hits = [0.0; 2];
        let mut waves = [vec![], vec![]];
        for s in 0..2 {
            let c = members(&w.wars[i], s)[0];
            let co = w.country(c);
            let lost = w.wars[i].losses[s] / months;
            let grown = before.men.map_or(0.0, |m| co.military.personnel - m[s]) / months;
            let joined = (lost + grown).max(0.0);
            let men = if lost > 0.0 { (joined / lost).min(b.home.rest) } else { 1.0 };
            let aid = (before.aid[s] * co.econ.m.fx / months / front::bill(co, spend).max(1e-9)).min(b.home.rest);
            waves[s] = strikes(&before.energy[s], b.kit.targets[Target::Energy.i()].wreck, n.max(0) as usize);
            hits[s] = waves[s].iter().sum::<f64>() / months;
            let hit = struck(&b.home.wear, Target::Energy, hits[s]);
            let (people, approval) = (co.population().max(1.0) * 1000.0, co.politics.approval);
            let worn = (1..=n).fold(0.0, |e, k| (e + hit + month(&b.home.wear, &Month { heat, aid, men, hurt: lost * f64::from(k) / people, approval, home: s == 1 })).clamp(0.0, 1.0));
            w.wars[i].exhaustion[s] = worn;
            crate::upkeep::intake(&mut w.country_mut(c).forces, lost, joined);
        }
        crate::strategic::scars(w, b, i, &waves);
    }
}
