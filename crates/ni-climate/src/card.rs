use crate::{ai, heat, money::*, query::{Q, r1, r2, r3}};
use ni_core::{model::climate::*, prelude::*};

const TOLD: usize = 6;

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let name = ask.concept;
    let known = name.starts_with("disaster") || name.starts_with("heat.") || matches!(name, "forecast_quality" | "warning_chance" | "warning_force" | "region.temp_next" | "region.rain_next" | "region.drought" | "region.crop_weather" | "preparedness" | "harvest_outlook" | "climate_spending" | "protection" | "hazard_risk");
    if !known || w.climate.now.is_empty() { return None; }
    let st = crate::stat(ctx.data);
    let q = Q { w, ctx, v: ask.viewer, st };
    let c = ask.country;
    if let Some(what) = name.strip_prefix("disaster_") { if matches!(what, "force" | "dead" | "displaced" | "loss") { let (id, at) = ask.item.split_once(':').unwrap_or((ask.item, "")); return one(&q, what, w.climate.disasters.iter().find(|g| id.parse() == Ok(g.id))?, at); } }
    if let Some(what) = name.strip_prefix("heat.") { return hot(&q, what, c, ask.lang); }
    if let Some(r) = ask.region() { return place(&q, name, r); }
    match name {
        "disasters_active" | "disasters_year" | "disaster_deaths_year" | "disaster_losses_year" => Some(many(&q, name, (ask.item != "world").then_some(c))),
        "forecast_quality" => Some(Card::of(r2(w.climate.care[c.i()].warning.level)).fact("#card.climate.temp_error", 1.4 * (1.05 - 0.75 * w.climate.care[c.i()].warning.level), "number1", "").fact("#card.climate.warnings", q.warnings(None, Some(c)).len() as f64, "number", "")),
        "warning_chance" | "warning_force" => {
            let (r, kind) = ask.item.split_once(':')?;
            let r = RegionId(r.parse().ok().filter(|i| usize::from(*i) < w.region_loc.len())?);
            let x = w.climate.warnings.iter().find(|x| x.region == r && x.kind.id() == kind)?;
            let sure = r2(0.25 + 0.7 * w.climate.care[w.region_loc[r.i()].0.i()].warning.level);
            Some(Card::of(if name == "warning_chance" { r2(x.chance as f64) } else { r2((x.force as f64 / 3.0).min(1.0)) }).fact("#card.climate.sure", sure, "percent0", "forecast_quality"))
        }
        "preparedness" => { let v = q.preparedness(c); let kinds = v["kinds"].as_array()?; let n = kinds.len().max(1) as f64; let parts = kinds.iter().filter_map(|k| { let id = k["kind"].as_str()?; Some(CardPart::new(format!("#choice.prepare.kind.{id}"), k["level"].as_f64()? / n).topic(format!("protection/{id}"))) }); Some(Card::of(kinds.iter().filter_map(|k| k["level"].as_f64()).sum::<f64>() / n).parts(parts)) }
        "harvest_outlook" => {
            let mut list: Vec<(&Region, f64)> = w.country(c).regions.iter().map(|r| (r, w.climate.effects[r.id.i()].crops as f64)).filter(|x| st.zones[x.0.id.i()].arable > 0.0).collect();
            list.sort_by(|a, b| (b.1 - 1.0).abs().total_cmp(&(a.1 - 1.0).abs()));
            Some(list.iter().take(TOLD).fold(Card::of(r2(ai::harvest(w, st, c))), |x, (r, v)| x.fact(&w.name(ctx.data, EntityRef::Region(r.id), ask.lang), r2(*v), "percent0", &EntityRef::Region(r.id).to_string())))
        }
        "climate_spending" if ask.sees => { let care = &w.climate.care[c.i()]; Some(Card::of(care.spent).fact("#card.climate.insurance_paid", care.paid_out, "money", "protection/insurance")) }
        "disaster_trust" if ask.sees => Some(Card::of(r2(w.climate.care[c.i()].trust)).fact("#concept.trust", w.country(c).society.trust, "percent0", "trust").fact("#card.climate.trust_usual", 0.35 + 0.4 * w.country(c).society.trust, "percent0", "")),
        "protection" | "hazard_risk" => {
            let v = q.preparedness(c);
            let k = v["kinds"].as_array()?.iter().find(|k| k["kind"] == ask.item)?.clone();
            let local = kind(ask.item)?.local();
            let mut x = Card::of(k[if name == "protection" { "level" } else { "risk" }].as_f64()?);
            if name == "protection" {
                if let Some(g) = k["goal"].as_f64() { x = x.fact("#card.climate.goal", g, "percent0", ""); }
                if let Some(m) = k["monthly"].as_f64() { x = x.fact("#card.climate.monthly", m, "money", "climate_spending"); }
            }
            if local && let Some(list) = k["regions"].as_array() {
                let key = if name == "protection" { "level" } else { "risk" };
                let mut list: Vec<&Value> = list.iter().collect();
                list.sort_by(|a, b| b[key].as_f64().unwrap_or(0.0).total_cmp(&a[key].as_f64().unwrap_or(0.0)));
                x = list.iter().take(TOLD).fold(x, |x, r| x.fact(r["name"].as_str().unwrap_or_default(), r[key].as_f64().unwrap_or(0.0), "percent0", r["region"].as_str().unwrap_or_default()));
            }
            Some(x)
        }
        _ => None,
    }
}

fn hot(q: &Q, what: &str, c: CountryId, lang: &str) -> Option<Card> {
    let (w, v) = (q.w, q.heat(c));
    let now = v[what].as_f64()?;
    let t = heat::table(q.ctx.data);
    Some(match what {
        "days" => Card::of(now).fact("#card.climate.warming", r1(w.climate.warming), "degrees", "").fact("#card.climate.hot_line", t.death.line, "degrees", ""),
        "dead" => Card::of(now).fact("#concept.heat.days", v["days"].as_f64()?, "number1", "heat.days"),
        "hours" => Card::of(now).fact("#concept.heat.lost", v["lost"].as_f64()?, "signed", "heat.lost"),
        "lost" => Card::of(now).fact("#concept.heat.hours", v["hours"].as_f64()?, "percent", "heat.hours").fact("#card.climate.warming", r1(w.climate.warming), "degrees", ""),
        _ => {
            let part = |e: &Effects| f64::from(match what { "grain" => e.grain, "rice" => e.rice, _ => e.garden }) - 1.0;
            let effects = &w.late().climate.effects;
            let mut list: Vec<(RegionId, f64)> = w.country(c).regions.iter().filter(|r| q.st.zones[r.id.i()].arable > 0.0).map(|r| (r.id, part(&effects[r.id.i()]))).collect();
            list.sort_by(|a, b| a.1.total_cmp(&b.1));
            let x = Card::of(r3(now - 1.0)).fact("#card.climate.warming", r1(w.climate.warming), "degrees", "");
            list.iter().take(TOLD).fold(x, |x, (r, v)| { let at = EntityRef::Region(*r); x.fact(&w.name(q.ctx.data, at, lang), r3(*v), "signed", &at.to_string()) })
        }
    })
}

fn one(q: &Q, what: &str, g: &Disaster, at: &str) -> Option<Card> {
    let v = q.disaster(g);
    if !at.is_empty() {
        let s = v["sites"].as_array()?.iter().find(|s| s["region"] == format!("region:{at}"))?;
        let topic = format!("disaster_{what}/{}", g.id);
        return Some(Card::of(s[what].as_f64()?).fact("#card.climate.whole", v[what].as_f64()?, if what == "force" { "percent0" } else { "number" }, &topic).fact("#card.climate.evacuated", s["evacuated"].as_f64()?, "percent0", ""));
    }
    let mut x = Card::of(v[what].as_f64()?);
    let sites = v["sites"].as_array()?;
    match what {
        "force" => { if let Some(m) = v["magnitude"].as_f64() { x = x.fact("#card.climate.magnitude", m, "number1", ""); } x = x.fact("#card.climate.regions", sites.len() as f64, "number", ""); }
        "dead" => { if let Some(n) = v["announced"].as_f64().filter(|n| Some(*n) != v["dead"].as_f64()) { x = x.fact("#card.climate.announced", n, "number", ""); } }
        "loss" => x = x.fact("#card.climate.loss_crops", v["loss_crops"].as_f64().unwrap_or(0.0), "money", ""),
        _ => {}
    }
    if let Some(m) = v["response"]["met"].as_f64().filter(|_| what == "dead" && g.active()) { x = x.fact("#card.climate.met", m, "percent0", ""); }
    if sites.len() > 1 && what != "loss" {
        let unit = if what == "force" { "percent0" } else { "number" };
        x = sites.iter().take(TOLD).fold(x, |x, s| x.fact(s["name"].as_str().unwrap_or_default(), s[what].as_f64().unwrap_or(0.0), unit, s["region"].as_str().unwrap_or_default()));
    }
    Some(x)
}

fn many(q: &Q, name: &str, only: Option<CountryId>) -> Card {
    let (w, v) = (q.w, q.disasters(&Value::Null, only));
    let value = match name { "disasters_active" => &v["count"]["active"], "disasters_year" => &v["year"]["disasters"], "disaster_deaths_year" => &v["year"]["dead"], _ => &v["year"]["loss_usd"] }.as_f64().unwrap_or(0.0);
    let size = |g: &Disaster| match name {
        "disaster_deaths_year" => if q.v.sees(g.country) { g.dead } else { g.official() },
        "disaster_losses_year" => (g.loss + g.loss_crops) / w.country(g.country).econ.m.fx.max(1e-9),
        _ => 1.0,
    };
    let mut by = [0.0; DisasterKind::ALL.len()];
    for g in w.climate.disasters.iter().filter(|g| only.is_none_or(|c| g.country == c) && if name == "disasters_active" { g.active() } else { w.date.months_since(g.started) < 12 }) { if let Some(i) = DisasterKind::ALL.iter().position(|k| *k == g.kind) { by[i] += size(g); } }
    let mut parts: Vec<(DisasterKind, f64)> = DisasterKind::ALL.into_iter().zip(by).filter(|x| x.1 > 0.0).collect();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    Card::of(value).parts(parts.into_iter().map(|(k, n)| CardPart::new(format!("#disaster.{}", k.id()), n)))
}

fn place(q: &Q, name: &str, r: RegionId) -> Option<Card> {
    let w = q.w;
    let v = q.forecast(w.region_loc[r.i()].0);
    let x = v["regions"].as_array()?.iter().find(|x| x["region"] == json!(EntityRef::Region(r)))?;
    let m = &x["months"][0];
    let past = |i: usize| w.climate.past[r.i()].iter().map(move |p| p[i] as f64);
    Some(match name {
        "region.temp_next" => Card::of(m["temp"].as_f64()?).fact("#card.climate.usual", m["temp_norm"].as_f64()?, "degrees", "").fact("#card.climate.temp_error", m["temp_error"].as_f64()?, "degrees", "forecast_quality").fact("#card.climate.warming", r1(w.climate.warming), "degrees", ""),
        "region.rain_next" => Card::of(m["rain"].as_f64()?).fact("#card.climate.rain_error", m["rain_error"].as_f64()?, "percent0", "forecast_quality"),
        "region.drought" => Card::of(x["drought"].as_f64()?).past(past(2)).fact("#card.climate.soil", w.climate.now[r.i()].soil as f64, "percent0", ""),
        "region.crop_weather" => Card::of(x["crops"].as_f64()?).past(past(3)),
        _ => return None,
    })
}
