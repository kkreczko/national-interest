use crate::{act, disaster::*, money::*, stat::*, weather::*};
use ni_core::{model::climate::*, prelude::*};
use DisasterKind::*;
use EntityRef as E;

pub fn risk(w: &World, z: &Zone, i: usize, k: Kind) -> f64 {
    let x = &w.climate;
    let seen = |f: &dyn Fn(DisasterKind) -> bool| x.traces[i].iter().filter(|t| f(t.kind) && w.date.months_since(t.date) < 84).map(|t| (0.12 + 0.05 * (1.0 + t.dead).log10()).min(0.4)).sum::<f64>().min(0.6);
    match k {
        Kind::Levees => (0.22 * z.river + 0.5 * z.low + 0.12 * z.sigma.iter().sum::<f64>() / 12.0 + seen(&|k| matches!(k, Flood | Hurricane))).min(1.0),
        Kind::Reservoirs => (0.25 * (1.0 - (z.p.iter().sum::<f64>() / 900.0).min(1.0)) + 0.4 * z.arable.min(0.6) + seen(&|k| k == Drought)).min(1.0),
        Kind::Rescue => (0.15 + (z.quake * 2.0).min(0.4) + seen(&|_| true)).min(1.0),
        Kind::Warning => (0.12 + (z.storm * 0.8).min(0.5) + seen(&|k| matches!(k, Flood | Hurricane | HeatWave | ColdWave | Wildfire))).min(1.0),
        Kind::Insurance => (0.1 + seen(&|k| matches!(k, Drought | Flood))).min(1.0),
    }
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    if w.climate.now.is_empty() { return vec![]; }
    let d = ctx.data;
    let st = crate::stat(d);
    let c = w.country(me);
    let gdp = c.econ.m.gdp.max(1e-9);
    let people = c.population().max(1e-9);
    let free = c.policy(d.policy("press_freedom"));
    let open = c.politics.regime.democratic();
    let v = dev(c, d, &w.climate.care[me.i()]);
    let mut out: Vec<Candidate> = vec![];
    let mut add = |action: &str, params: Value, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("climate.{action}"), params, key: format!("option.climate.{action}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let mut mine: Vec<(f64, &Disaster)> = w.climate.active().filter(|g| g.country == me).map(|g| (importance(w, g), g)).collect();
    mine.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    for (how, g) in mine.into_iter().take(3) {
        let hot = ((how - 12.0) / 45.0).clamp(0.05, 1.0);
        let a = args! {"disaster" => format!("#disaster.{}", g.kind.id()), "region" => worst(g).map_or(E::Country(me), |s| E::Region(s.region))};
        let id = json!(g.id.to_string());
        let n = need(w, g);
        if g.stock < 1.5 * n && n > gdp * 2e-7 {
            let budget = ((4.0 * n - g.stock) / gdp * (0.4 + 0.6 * v)).clamp(0.00001, 0.0025);
            add("relief", json!({"disaster": id, "budget": budget, "_turn": (w.date.0 / 2).to_string()}), a.clone(), &[("stability", 0.35 * hot), ("survival", 0.45 * hot), ("prestige", 0.05)]);
        }
        let harsh = !matches!(g.kind, HeatWave | ColdWave | Drought);
        if harsh && g.troops <= 0.0 && c.military.personnel > 2000.0 && g.force > 0.4 { add("army", json!({"disaster": id, "troops": (0.4 + 0.004 * g.sites.iter().map(|s| s.exposed).sum::<f64>()).min(c.military.personnel / 1000.0 * 0.2).min(60.0)}), a.clone(), &[("stability", 0.25 * hot), ("survival", 0.35 * hot)]); }
        if g.troops > 0.0 && g.force < 0.35 { add("army", json!({"disaster": id, "troops": 0.0, "_turn": "back"}), a.clone(), &[("security", 0.25)]); }
        if (g.kind == Drought || how > 45.0) && !act::FOOD.iter().all(|k| d.find_good(k).is_none_or(|x| c.econ.reserves[x.i()] <= 1e-9)) && g.food < 0.2 { add("reserves", json!({"disaster": id, "weeks": 3.0}), a.clone(), &[("stability", 0.3 * hot), ("survival", 0.25 * hot)]); }
        if n * 6.0 + 0.03 * g.loss > gdp * 0.0025 && g.appeal.is_none_or(|x| w.date.months_since(x) > 5) && (g.dead >= 50.0 || g.displaced >= 10.0 || g.kind == Drought) { add("appeal", json!({"disaster": id, "_turn": (w.date.0 / 6).to_string()}), a.clone(), &[("survival", 0.45 * hot), ("stability", 0.3 * hot), ("prestige", if open { -0.05 } else { -0.3 })]); }
        for o in g.offers.iter().filter(|o| o.accepted.is_none()).take(6) {
            let s = w.diplomacy.score(me, o.from) / 100.0;
            let yes = s > if open { -0.5 } else { -0.15 };
            let b = args! {"country" => E::Country(o.from)};
            if yes { add("answer", json!({"disaster": id, "country": w.country(o.from).iso3, "accept": true}), b, &[("survival", 0.4 + 0.2 * hot), ("stability", 0.3)]); } else { add("answer", json!({"disaster": id, "country": w.country(o.from).iso3, "accept": false}), b, &[("prestige", 0.25), ("ideology", 0.3 * -s)]); }
        }
        if let Some((_, catch, lethal)) = g.strain {
            let sick: f64 = g.sites.iter().map(|s| s.sick).sum::<f64>() / people;
            let want = ((sick * 60.0).min(0.6) + (lethal * 12.0).min(0.4) * (catch / 2.0).min(1.5)).clamp(0.0, 0.85);
            if sick > 0.0003 && want > g.measures + 0.2 { add("quarantine", json!({"disaster": id, "level": (want * 10.0).round() / 10.0, "_turn": format!("{:.0}", want * 4.0)}), a.clone(), &[("survival", 0.35 * want + 0.15), ("stability", 0.35 * want), ("growth", -0.15 * want)]); }
            if g.measures > 0.1 && (sick < 0.0001 || want < g.measures - 0.35) { add("quarantine", json!({"disaster": id, "level": 0.0, "_turn": format!("off{}", w.date.0 / 2)}), a.clone(), &[("growth", 0.4), ("survival", 0.2)]); }
        }
        if g.tone.is_none() && g.dead >= 100.0 {
            let shame = (0.55 - g.grade).max(0.0) + 0.15;
            if open || free > 0.45 { add("message", json!({"disaster": id, "tone": "truth"}), a.clone(), &[("stability", 0.12), ("survival", 0.08)]); } else {
                add("message", json!({"disaster": id, "tone": if free < 0.2 && shame > 0.25 { "silence" } else { "calm" }}), a.clone(), &[("survival", (0.12 + 1.2 * (0.45 - free) * shame) * (0.5 + hot)), ("prestige", 0.2 * hot), ("stability", 0.08)]);
            }
        }
    }
    if open && let Some(g) = w.climate.disasters.iter().filter(|g| g.country == me && g.probed.is_none() && g.dead > 100.0 && (3..18).contains(&w.date.months_since(g.started))).max_by(|a, b| a.dead.total_cmp(&b.dead).then(b.id.cmp(&a.id))) {
        add("investigate", json!({"disaster": g.id.to_string()}), args! {"disaster" => format!("#disaster.{}", g.kind.id()), "region" => worst(g).map_or(E::Country(me), |s| E::Region(s.region))}, &[("ideology", 0.12), ("survival", 0.1 + 0.4 * (0.55 - g.grade).max(0.0)), ("stability", 0.08)]);
    }
    let mut alarm: Vec<&Warning> = w.climate.warnings.iter().filter(|x| matches!(x.kind, Flood | Hurricane | Wildfire) && w.region_loc[x.region.i()].0 == me && x.chance > 0.55).collect();
    alarm.sort_by(|a, b| (b.chance * b.force).total_cmp(&(a.chance * a.force)).then(a.region.cmp(&b.region)));
    if let Some(x) = alarm.first() && w.region(x.region).occupied_by.is_none() && !w.climate.evacuations.iter().any(|e| e.region == x.region) {
        let share = (0.3 + 0.25 * x.force as f64).min(0.9);
        let (saved, exposed) = act::at_risk(w, d, x.region, share);
        if saved > 8.0 { add("evacuate", json!({"region": E::Region(x.region), "share": share, "_turn": (w.date.0 / 2).to_string()}), args! {"region" => E::Region(x.region)}, &[("survival", (0.12 + 0.1 * (1.0 + saved).log10()) * x.chance as f64), ("stability", 0.12), ("wealth", -0.2 * exposed / people)]); }
    }
    let ruined = c.regions.iter().filter(|r| r.occupied_by.is_none() && r.damage > 0.006 && !w.climate.repairs.iter().any(|x| x.region == r.id) && w.climate.disasters.iter().any(|g| g.site(r.id).is_some_and(|s| s.damage > 0.004))).max_by(|a, b| (a.damage * a.econ.gdp_y).total_cmp(&(b.damage * b.econ.gdp_y)).then(b.id.cmp(&a.id)));
    if let Some(r) = ruined {
        let budget = (r.damage * 2.8 * r.econ.gdp_y / gdp * (0.3 + 0.5 * v)).clamp(0.00005, 0.02);
        add("rebuild", json!({"region": E::Region(r.id), "budget": budget, "months": 18.0, "_turn": (w.date.0 / 6).to_string()}), args! {"region" => E::Region(r.id)}, &[("growth", 0.15 + 3.0 * (r.damage * r.econ.gdp_y / gdp).min(0.1)), ("stability", 0.2), ("survival", 0.15)]);
    }
    if (w.date.0 + me.0 as i32) % 4 == 0 { plans(w, st, me, v, &mut add); }
    if v > 0.35 && c.econ.x.funding > 0.9 { gifts(w, me, v, &mut add); }
    drop(add);
    if let Some(x) = food_ban(w, d, me) { out.push(x); }
    out
}
type Add<'a> = dyn FnMut(&str, Value, Args, &[(&str, f64)]) + 'a;
fn plans(w: &World, st: &Stat, me: CountryId, v: f64, add: &mut Add) {
    let c = w.country(me);
    let calm = c.econ.x.funding.min(1.0) * (1.0 - 0.6 * (c.econ.m.debt / c.econ.m.gdp.max(1e-9) - 0.6).clamp(0.0, 1.0));
    let far = if c.politics.regime.democratic() { 1.0 } else { 0.75 };
    let mut best: Option<(f64, Kind, &str, Option<RegionId>, f64)> = None;
    for (id, k) in KINDS {
        let list: Vec<Option<RegionId>> = if k.local() { c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| Some(r.id)).collect() } else { vec![None] };
        for r in list {
            let l = level(w, me, k, r);
            if l.goal > l.level + 0.02 { continue; }
            let danger = match r { Some(r) => risk(w, &st.zones[r.i()], r.i(), k), None => { let all = c.population().max(1e-9); c.regions.iter().map(|x| risk(w, &st.zones[x.id.i()], x.id.i(), k) * x.pop.total() / all).sum() } };
            let aim = ((0.2 + 0.75 * v) * (0.45 + danger)).min(0.95);
            let gain = (aim - l.level) * danger * calm * far;
            if gain > 0.015 && best.as_ref().is_none_or(|b| gain > b.0) { best = Some((gain, k, id, r, (l.level + 0.12).min(aim))); }
        }
    }
    if let Some((gain, _, id, r, goal)) = best {
        let mut p = json!({"kind": id, "level": (goal * 100.0).round() / 100.0, "_turn": format!("{:.0}", goal * 20.0)});
        if let Some(r) = r { p["region"] = json!(E::Region(r)); }
        let a = args! {"what" => format!("#choice.prepare.kind.{id}"), "where" => r.map_or(E::Country(me), E::Region)};
        add("prepare", p, a, &[("stability", 0.12 + 0.9 * gain), ("growth", 0.1 + 0.8 * gain), ("survival", 0.08 + 0.5 * gain)]);
    }
}
fn gifts(w: &World, me: CountryId, v: f64, add: &mut Add) {
    let best = w.climate.active().filter(|g| g.country != me && !g.offers.iter().any(|o| o.from == me) && w.date.months_since(g.started) <= 4).map(|g| (g, importance(w, g))).filter(|x| x.1 > 46.0 && x.0.offers.len() < 14)
        .map(|(g, how)| (g, how, w.diplomacy.score(me, g.country) / 100.0)).filter(|x| x.2 > -0.2).max_by(|a, b| (a.1 / 60.0 + a.2).total_cmp(&(b.1 / 60.0 + b.2)).then(b.0.id.cmp(&a.0.id)));
    let Some((g, how, s)) = best else { return };
    let need = ni_people::ops::fx(w, g.country, me, need(w, g) * 3.0) / w.country(me).econ.m.gdp.max(1e-9);
    let budget = need.min(0.0002 * v).max(0.00001);
    let hot = ((how - 30.0) / 40.0).clamp(0.0, 1.0);
    add("aid", json!({"disaster": g.id.to_string(), "budget": budget}), args! {"country" => E::Country(g.country), "disaster" => format!("#disaster.{}", g.kind.id())}, &[("prestige", 0.04 + 0.3 * hot), ("ideology", 0.25 * s.max(0.0) * hot), ("security", 0.2 * s.max(0.0) * hot)]);
}
pub fn harvest(w: &World, st: &Stat, c: CountryId) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for r in &w.country(c).regions { let x = farm(w, st, r.id).max(1e-12); let e = w.climate.effects[r.id.i()]; a += x * (e.crops * e.grain) as f64; b += x; }
    a / b.max(1e-12)
}
fn food_ban(w: &World, d: &GameData, me: CountryId) -> Option<Candidate> {
    let c = w.country(me);
    let good = d.find_good("cereals")?;
    let on = c.measures.iter().any(|m| matches!(&m.op, LawOp::ExportBan { good, on: true } if good == "cereals"));
    let crop = harvest(w, crate::stat(d), me);
    let sells = c.econ.exports.get(good.i()).copied().unwrap_or(0.0) > 0.0;
    let bill = |on: bool, v: &[(&str, f64)]| Candidate { action: "politics.bill".into(), params: json!({"title": d.text(&w.settings.lang, if on { "climate.law.ban" } else { "climate.law.free" }), "text": "", "ops": [LawOp::ExportBan { good: "cereals".into(), on }]}), key: if on { "option.climate.food_ban" } else { "option.climate.food_free" }.into(), args: args! {}, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    let hungry = w.climate.active().any(|g| g.country == me && g.kind == Drought && g.force > 0.3);
    let t = &crate::heat::table(d).fear;
    let rise = c.econ.x.lift.get(good.i()).copied().unwrap_or(0.0).exp() - 1.0;
    let fear = rise * ni_society::bread::plate(d, c);
    if !on && sells && fear > t.line && c.full() { return Some(bill(true, &[("survival", t.weight * fear), ("stability", t.weight * fear), ("growth", -0.05), ("prestige", -0.05)])); }
    if !on && sells && hungry && crop < 0.84 && c.full() { return Some(bill(true, &[("survival", 1.6 * (0.95 - crop)), ("stability", 1.8 * (0.95 - crop)), ("growth", -0.05), ("prestige", -0.05)])); }
    if on && crop > 0.9 && fear < 0.3 * t.line && c.measures.iter().any(|m| matches!(&m.op, LawOp::ExportBan { good, on: true } if good == "cereals")) && c.full() { return Some(bill(false, &[("growth", 0.25), ("prestige", 0.1)])); }
    None
}
