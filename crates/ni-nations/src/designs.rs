use crate::{menace::{self, Field}, power::*};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Rules { pub aid: f64, pub trade: f64, pub ally: f64, pub grave: f64, pub months: i32 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/designs.json").expect("nations/designs.json")).expect("nations/designs.json")) }

fn closed(w: &World, u: &Unmasked) -> bool {
    let sides = |x: &War| x.attackers.contains(&u.by) && x.defenders.contains(&u.against) || x.defenders.contains(&u.by) && x.attackers.contains(&u.against);
    let begun = w.ops.iter().rev().find(|o| o.cause == u.cause).map_or(u.date, |o| o.started.min(u.date));
    w.wars.iter().any(|x| x.until.is_some_and(|t| begun <= t) && sides(x))
}
pub fn grievance(w: &World, d: &GameData, of: CountryId, on: CountryId) -> f64 {
    let k = rules(d);
    1.0 - w.info.unmasked.iter().filter(|u| u.against == of && u.by == on && w.date.months_since(u.date) < k.months && !closed(w, u)).map(|u| 1.0 - u.weight).product::<f64>()
}
pub fn solidarity(w: &World, d: &GameData, of: CountryId, on: CountryId) -> f64 {
    let k = rules(d);
    w.info.unmasked.iter().filter(|u| u.by == on && u.against != of && u.weight > k.grave && w.date.months_since(u.date) < k.months && allied(w, of, u.against) && !closed(w, u)).map(|u| k.ally * u.weight).fold(0.0, f64::max)
}

pub fn settle(w: &mut World, d: &GameData) {
    let k = rules(d);
    let f = Field::new(w, d);
    let n = w.countries.len();
    let ids: Vec<CountryId> = w.country_ids().collect();
    let friends: BTreeMap<CountryId, Vec<CountryId>> = ids.iter().map(|a| (*a, ids.iter().copied().filter(|b| b != a && allied(w, *a, *b)).collect())).collect();
    let force: BTreeMap<CountryId, f64> = ids.iter().map(|a| (*a, ni_people::crew::size(w, d, *a))).collect();
    let foes: BTreeMap<CountryId, Vec<CountryId>> = ids.iter().map(|a| (*a, wars_of(w, *a).flat_map(|x| if x.attackers.contains(a) { x.defenders.clone() } else { x.attackers.clone() }).collect())).collect();
    let shut = ni_economy::held::Shut::new(w, d);
    let mut out = vec![[0.0f32; 3]; n * n];
    for a in &ids {
        let temper = aggression(w, *a);
        for x in ids.iter().filter(|x| *x != a) {
            let dislike = menace::book(d).dislike(w.diplomacy.score(*a, *x));
            let guard = friends[a].iter().filter(|y| *y != x).map(|y| w.diplomacy.threat(*y, *x) * force[a] / (force[a] + friends[y].iter().filter(|z| *z != a).map(|z| force[z]).sum::<f64>()).max(1e-9)).fold(0.0, f64::max);
            let war = f64::from(u8::from(foes[a].contains(x)));
            let aid = if foes[a].iter().any(|z| z != x && supplies(w, *x, *z)) { k.aid } else { 0.0 };
            let want = w.diplomacy.threat(*a, *x) + guard + f.claim(*a, *x) + war + aid + dislike * temper + grievance(w, d, *a, *x);
            let calm = 1.0 - dislike;
            let weighs = menace::reached(w, d, &f, *a, *x);
            let lose = calm * weighs + k.trade * (trade_share(w, *a, *x) + if shut.between(*a, *x) { 0.0 } else { crate::bond::worth(w, d, *a, ni_economy::held::earned(w, *a, *x)) } + crate::bond::need(w, d, *a, *x)) + (w.diplomacy.score(*a, *x) / 100.0).max(0.0) + f64::from(u8::from(friends[a].contains(x)));
            out[a.i() * n + x.i()] = [want as f32, lose as f32, weighs as f32];
        }
    }
    w.diplomacy.designs = out;
    crate::answers::foresee(w, d);
}
