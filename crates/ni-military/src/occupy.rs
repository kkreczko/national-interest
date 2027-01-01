use crate::{book::*, front};
use ni_core::prelude::*;

pub fn start(w: &mut World, d: &GameData) {
    let known = d.extra("military/orders.json").map(|x| x["occupations"].clone()).unwrap_or_default();
    let date = |v: &Value, or: Date| v.as_str().and_then(|s| { let (y, m) = s.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok()?)) }).unwrap_or(or);
    let list: Vec<(RegionId, CountryId)> = w.countries.iter().flat_map(|c| &c.regions).filter_map(|r| r.occupied_by.map(|o| (r.id, o))).collect();
    for (r, by) in list {
        let k = &known[&d.regions[r.i()].id];
        let since = date(&k["since"], w.date);
        let fit = since <= w.date;
        let o = Occupation {
            region: r, by, since: if fit { since } else { w.date }, rule: serde_json::from_value(k["rule"].clone()).unwrap_or_default(),
            annexed: k["annexed"].is_string().then(|| date(&k["annexed"], w.date)).filter(|x| *x <= w.date), resistance: k["resistance"].as_f64().unwrap_or(0.35), collaboration: k["collaboration"].as_f64().unwrap_or(0.2), ..Default::default()
        };
        w.warfare.occupations.push(o);
    }
}

pub fn causes(w: &World, o: &Occupation) -> Vec<(&'static str, f64)> {
    let owner = w.region_loc[o.region.i()].0;
    let hate = (-w.diplomacy.score(owner, o.by) / 100.0).clamp(0.0, 1.0);
    let years = w.date.months_since(o.since) as f64 / 12.0;
    let cover = (o.garrison / o.wanted.max(1.0)).min(1.5);
    let pride = w.country(owner).society.cohesion;
    vec![
        ("why.occupation.hostility", 0.12 + 0.4 * hate), ("why.occupation.cohesion", 0.25 * (pride - 0.3)),
        ("why.occupation.policy", match o.rule { Grip::Mild => -0.18, Grip::Firm => 0.03, Grip::Harsh => 0.3 }),
        ("why.occupation.war", if fights(w, owner).next().is_some() { 0.08 } else { -0.05 }),
        ("why.occupation.garrison", -0.16 * cover), ("why.occupation.collaboration", -0.35 * o.collaboration),
        ("why.occupation.time", -0.025 * years.min(10.0)), ("why.occupation.annexed", if o.annexed.is_some() { 0.04 } else { 0.0 }),
        ("why.occupation.damage", 0.12 * w.region(o.region).damage),
    ].into_iter().filter(|x| x.1.abs() > 0.004).collect()
}
pub fn wanted(w: &World, o: &Occupation) -> f64 { w.region(o.region).pop.total() * (1.2 + 9.0 * o.resistance) * match o.rule { Grip::Mild => 0.8, Grip::Firm => 1.0, Grip::Harsh => 1.35 } }

pub fn month(w: &mut World, ctx: &Ctx) {
    let held: Vec<(RegionId, CountryId)> = w.countries.iter().flat_map(|c| &c.regions).filter_map(|r| r.occupied_by.map(|o| (r.id, o))).collect();
    w.warfare.occupations.retain(|o| held.contains(&(o.region, o.by)));
    let today = w.date;
    for (region, by) in held { if !w.warfare.occupations.iter().any(|o| o.region == region) { w.warfare.occupations.push(Occupation { region, by, since: today, resistance: 0.2, collaboration: 0.05, ..Default::default() }); } }
    let mut freed = vec![];
    for i in 0..w.warfare.occupations.len() {
        let mut o = w.warfare.occupations[i].clone();
        let owner = w.region_loc[o.region.i()].0;
        o.wanted = wanted(w, &o);
        o.garrison = w.country(o.by).forces.units.iter().filter(|u| u.region == o.region).map(|u| u.men * match u.duty { Duty::Garrison => 1.0, Duty::Front => 0.2, _ => 0.4 }).sum();
        let why = causes(w, &o);
        let goal: f64 = why.iter().map(|x| x.1).sum::<f64>().clamp(0.02, 1.0);
        o.why = why.into_iter().map(|(k, x)| (k.to_string(), (x * 100.0).round() / 100.0)).collect();
        o.resistance += (goal - o.resistance) * 0.07;
        let hate = (-w.diplomacy.score(owner, o.by) / 100.0).clamp(0.0, 1.0);
        let friends = (match o.rule { Grip::Mild => 0.42, Grip::Firm => 0.26, Grip::Harsh => 0.1 } * (1.15 - 0.6 * hate) + 0.015 * (today.months_since(o.since) as f64 / 12.0).min(10.0)).clamp(0.0, 0.8);
        o.collaboration += (friends - o.collaboration) * 0.04;
        let cover = (o.garrison / o.wanted.max(1.0)).min(1.5);
        let press = match o.rule { Grip::Mild => 0.45, Grip::Firm => 0.6, Grip::Harsh => 0.78 };
        o.attacks = o.resistance * (1.0 - press * cover.min(1.0));
        let mut rng = ctx.rng("military.resistance", o.region.0 as u64);
        let people = w.region(o.region).pop.total();
        let lost = people * 0.045 * o.attacks * rng.range(0.5, 1.5);
        let men: f64 = w.country(o.by).forces.units.iter().filter(|u| u.region == o.region && matches!(u.duty, Duty::Garrison | Duty::Front)).map(|u| u.men).sum();
        if men > 0.0 {
            let k = (lost / men).min(0.05);
            for u in w.country_mut(o.by).forces.units.iter_mut().filter(|u| u.region == o.region && matches!(u.duty, Duty::Garrison | Duty::Front)) { u.men *= 1.0 - k; u.morale = (u.morale - 0.01 * o.attacks).max(0.05); }
            w.country_mut(o.by).mourn(home_rules(ctx.data), 0.35 * men * k);
        }
        let toll = match o.rule { Grip::Mild => 0.0, Grip::Firm => 1e-6, Grip::Harsh => 1.2e-5 } * (0.3 + o.resistance);
        if toll > 0.0 { let n = people * 1000.0 * toll * (1.0 + w.region(o.region).damage); let dead = front::kill(w, o.region, n); w.region_mut(o.region).ward.admit(0, dead); }
        let cause = w.wars.iter().rev().find(|x| side_of(x, o.by).is_some() && side_of(x, owner).is_some()).map(|x| x.cause);
        if o.rule == Grip::Harsh {
            for x in w.country_ids().collect::<Vec<_>>() { if x != o.by && w.diplomacy.score(x, o.by) < 60.0 { w.diplomacy.add_score(x, o.by, -0.12); } }
            if rng.chance(0.05) {
                let mut e = Event::new("military.repression", 55.0).country(o.by).country(owner).region(o.region).args(args! {"by" => cref(o.by), "region" => EntityRef::Region(o.region)});
                e.cause = cause;
                w.emit(e);
                for x in w.country_ids().collect::<Vec<_>>() { if x != o.by { w.diplomacy.add_score(x, o.by, -1.5); } }
            }
        }
        if rng.chance(0.16 * o.attacks) {
            let n = w.network.regions;
            for e in &mut w.network.edges { if e.a < n && e.b < n && (e.a == o.region.0 || e.b == o.region.0) { e.damage = (e.damage + 0.12 * rng.f()).min(0.8); } }
            let mut e = Event::new("military.sabotage", 36.0 + 20.0 * o.attacks).country(o.by).country(owner).region(o.region).args(args! {"by" => cref(o.by), "region" => EntityRef::Region(o.region), "lost" => lost.round()});
            e.cause = cause;
            w.emit(e);
        }
        if o.resistance > 0.6 && cover < 0.3 && rng.chance(0.25 * (o.resistance - 0.45)) { freed.push((o.region, o.by, owner, cause)); }
        w.warfare.occupations[i] = o;
    }
    for (r, by, owner, cause) in freed {
        w.region_mut(r).occupied_by = None;
        w.warfare.occupations.retain(|o| o.region != r);
        w.warfare.gains.remove(&r);
        let mut e = Event::new("military.uprising", 80.0).country(owner).country(by).region(r).args(args! {"region" => EntityRef::Region(r), "country" => cref(owner), "by" => cref(by)});
        e.cause = cause;
        w.emit(e);
    }
}
