use crate::{act, ai, disaster::*, loss::tidy, money::*, stat::*, weather::*};
use ni_core::{model::climate::*, prelude::*};
use DisasterKind::*;
use EntityRef as E;

pub(crate) fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
pub(crate) fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
pub(crate) struct Q<'a> { pub w: &'a World, pub ctx: &'a Ctx<'a>, pub v: Viewer, pub st: &'static Stat }
pub(crate) fn r3(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    if !matches!(method, "map" | "region" | "disasters" | "preparedness" | "forecast") { return None; }
    if w.climate.now.is_empty() { return Some(Err("no weather data".into())); }
    let q = Q { w, ctx, v, st: crate::stat(ctx.data) };
    let country = params["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| params["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16))).or(v.country);
    Some(match method {
        "map" => q.map(params["layer"].as_str()),
        "region" => { let s = params["region"].as_str().unwrap_or(""); match ctx.data.find_region(s).or_else(|| match s.parse() { Ok(E::Region(r)) if r.i() < w.region_loc.len() => Some(r), _ => None }) { Some(r) => Ok(q.region(r)), None => Err("name a region".into()) } }
        "disasters" => Ok(q.disasters(params, if params["country"].is_null() { None } else { country })),
        "preparedness" => country.map(|c| q.preparedness(c)).ok_or("choose a country".into()),
        _ => country.map(|c| q.forecast(c)).ok_or("choose a country".into()),
    })
}

const LAYERS: [&str; 11] = ["temp", "temp_anomaly", "rain", "rain_anomaly", "soil", "drought", "crops", "river", "hazard", "warning", "damage"];
impl Q<'_> {
    fn t(&self, k: &str) -> String { self.ctx.data.text(&self.w.settings.lang, k).to_string() }
    fn name(&self, e: E) -> String { self.w.name(self.ctx.data, e, &self.w.settings.lang) }
    fn why(&self, c: Option<CauseId>) -> Value { c.and_then(|c| self.w.causes.get(c.i())).map_or(Value::Null, |c| json!(self.w.render(self.ctx.data, &self.w.settings.lang, &c.key, &c.args))) }
    fn layer(&self, k: &str, i: usize) -> f64 {
        let (x, z, e) = (&self.w.climate.now[i], &self.st.zones[i], &self.w.climate.effects[i]);
        match k {
            "temp" => r1(x.temp as f64), "temp_anomaly" => r1((x.temp - x.temp_norm) as f64), "rain" => x.rain.round() as f64, "rain_anomaly" => r2((x.rain / x.rain_norm.max(5.0)) as f64), "soil" => r2(x.soil as f64), "drought" => r2((x.dry as f64 / 2.5).clamp(0.0, 1.0)),
            "crops" => r2((e.crops * e.grain) as f64), "river" => r2(((x.flow as f64 + 2.0) / (z.flow[self.w.date.month() as usize - 1] + 2.0)).min(9.0)), "damage" => r2(self.w.region(RegionId(i as u16)).damage),
            "hazard" => r2(self.hazards(i).iter().map(|h| h.1).fold(0.0, f64::max)),
            _ => self.w.climate.warnings.iter().filter(|x| x.region.i() == i).map(|x| r2(x.chance as f64)).fold(0.0, f64::max),
        }
    }
    fn map(&self, only: Option<&str>) -> Result<Value, String> {
        let list: Vec<&str> = match only { Some(k) => vec![*LAYERS.iter().find(|x| **x == k).ok_or("unknown layer")?], None => LAYERS.to_vec() };
        let layers: serde_json::Map<String, Value> = list.into_iter().map(|k| (k.to_string(), json!((0..self.st.zones.len()).map(|i| self.layer(k, i)).collect::<Vec<_>>()))).collect();
        let marks: Vec<Value> = self.w.climate.active().flat_map(|g| g.sites.iter().filter(move |s| s.force > 0.0 || s.displaced > 0.5).map(move |s| json!({"disaster": g.id, "kind": g.kind.id(), "region": E::Region(s.region), "force": r2(self.strength(g, s.force)), "country": E::Country(g.country)}))).collect();
        let c = &self.w.climate;
        Ok(json!({"date": self.w.date, "regions": "region index", "layers": layers, "marks": marks, "warming": r2(c.warming), "warming_preindustrial": r2(c.warming + crate::weather::table(self.ctx.data).norm), "emissions_gt": r1(self.w.late().climate.emissions)}))
    }
    fn strength(&self, g: &Disaster, f: f64) -> f64 { match g.kind { Earthquake => ((f - 5.5) / 3.0).clamp(0.05, 1.0), Epidemic => (f / 60.0).min(1.0), _ => (f / 3.0).clamp(0.0, 1.0) } }
    fn hazards(&self, i: usize) -> [(&'static str, f64); 6] {
        let z = &self.st.zones[i];
        let wet = z.sigma.iter().sum::<f64>() / 12.0;
        [("flood", ((0.3 * wet + 0.35 * z.river + 0.8 * z.low) * if z.peak > 8.0 { 1.0 } else { 0.1 }).min(1.0)), ("hurricane", (z.storm * 1.2).min(1.0).sqrt() * if z.storm > 0.0 { 1.0 } else { 0.0 }), ("earthquake", (z.quake / (z.area / 100000.0).max(0.3) * 4.0).min(1.0).powf(0.4)), ("wildfire", (z.fuel * ((z.hot - 14.0) / 14.0).clamp(0.0, 1.0) * (0.3 + 1.2 * wet)).min(1.0)), ("drought", (wet * if z.p.iter().sum::<f64>() < 120.0 { 0.2 } else { 1.0 }).min(1.0)), ("heat_wave", ((z.hot - 22.0) / 14.0).clamp(0.0, 1.0))]
    }
    fn region(&self, r: RegionId) -> Value {
        let (i, w) = (r.i(), self.w);
        let (x, z, e) = (&w.climate.now[i], &self.st.zones[i], &w.climate.effects[i]);
        let c = w.region_loc[i].0;
        let past: Vec<Value> = w.climate.past[i].iter().enumerate().map(|(n, p)| json!({"date": w.date.plus(n as i32 - w.climate.past[i].len() as i32), "temp_anomaly": r1(p[0] as f64), "rain": r2(p[1] as f64), "drought": r2(p[2] as f64), "crops": r2(p[3] as f64)})).collect();
        let effects: serde_json::Map<String, Value> = e.items().iter().map(|(k, v)| (k.to_string(), json!(r2(*v as f64)))).collect();
        let causes: Vec<Value> = [("temp", (x.temp - x.temp_norm) as f64, "why.climate.warm", "why.climate.cold"), ("rain", (x.rain / x.rain_norm.max(5.0)) as f64 - 1.0, "why.climate.wet", "why.climate.dry"), ("soil", (x.soil as f64 - z.soil[w.date.month() as usize - 1]) * 3.0, "why.climate.soil_wet", "why.climate.soil_dry")].into_iter().filter(|t| t.1.abs() > 0.25).map(|(k, v, a, b)| json!({"id": k, "value": r2(v), "text": self.t(if v > 0.0 { a } else { b })})).collect();
        json!({"region": E::Region(r), "name": self.name(E::Region(r)), "country": E::Country(c), "date": w.date,
            "weather": {"temp": r1(x.temp as f64), "temp_norm": r1(x.temp_norm as f64), "rain_mm": x.rain.round(), "rain_norm_mm": x.rain_norm.round(), "soil": r2(x.soil as f64), "soil_norm": r2(z.soil[w.date.month() as usize - 1]), "snow_mm": x.snow.round(), "river": self.layer("river", i), "wind_kt": if x.storm > 0.0 { json!(x.storm.round()) } else { Value::Null }, "drought": r2(x.dry as f64)},
            "normal": {"temp": z.t, "rain_mm": z.p.map(|v| v.round()), "elevation_m": z.elev},
            "effects": effects, "reasons": causes, "past": past, "damage": r2(w.region(r).damage),
            "hazards": self.hazards(i).iter().map(|(k, v)| json!({"kind": k, "name": self.t(&format!("disaster.{k}")), "value": r2(*v), "estimated": matches!(*k, "flood" | "wildfire" | "drought") || (*k == "hurricane" && z.storm_est)})).collect::<Vec<_>>(),
            "warnings": self.warnings(Some(r), None),
            "disasters": w.climate.active().filter(|g| g.site(r).is_some()).map(|g| self.disaster(g)).collect::<Vec<_>>(),
            "memory": w.climate.traces[i].iter().rev().map(|t| json!({"date": t.date, "kind": t.kind.id(), "name": self.t(&format!("disaster.{}", t.kind.id())), "dead": tidy(t.dead), "displaced": tidy(t.displaced * 1000.0), "grade": if self.v.sees(c) { json!(r2(t.grade)) } else { Value::Null }, "leader": E::Person(t.leader), "leader_name": self.name(E::Person(t.leader))})).collect::<Vec<_>>(),
            "works": self.works(c, r), "repairs": w.climate.repairs.iter().filter(|x| x.region == r).map(|x| json!({"left": x.left, "monthly": x.monthly, "total": x.total})).collect::<Vec<_>>(),
            "evacuation": w.climate.evacuations.iter().find(|x| x.region == r).map(|x| json!({"share": x.share, "date": x.date}))})
    }
    fn works(&self, c: CountryId, r: RegionId) -> Value {
        let own = self.v.sees(c);
        let one = |k: Kind| { let l = level(self.w, c, k, Some(r)); if own { json!({"level": r2(l.level), "goal": r2(l.goal), "cause": self.why(l.cause)}) } else { json!({"level": (l.level * 5.0).round() / 5.0}) } };
        json!({"levees": one(Kind::Levees), "reservoirs": one(Kind::Reservoirs)})
    }
    pub fn disaster(&self, g: &Disaster) -> Value {
        let w = self.w;
        let own = self.v.sees(g.country);
        let real = own || g.revealed;
        let k = if real || g.dead <= 0.0 { 1.0 } else { g.official() / g.dead };
        let thief = g.thief.filter(|t| self.v.omniscient || w.person(t.0).secrets.get(t.1 as usize).is_some_and(|s| s.public || self.v.country.is_some_and(|c| s.known_by.contains(&E::Country(c)))));
        let sites: Vec<Value> = g.sites.iter().map(|s| json!({"region": E::Region(s.region), "name": self.name(E::Region(s.region)), "force": r2(self.strength(g, s.force)), "dead": tidy(s.dead * k), "displaced": tidy(s.displaced * 1000.0), "damage": r2(s.damage), "evacuated": r2(s.evacuated), "sick": if g.kind == Epidemic { json!(tidy(s.sick * 1000.0 * k)) } else { Value::Null }, "host": host(w, self.st, g.country, s.region).filter(|_| s.displaced > 1.0).map(E::Region)})).collect();
        let a = facts(g);
        let mut out = json!({"id": g.id, "kind": g.kind.id(), "name": self.t(&format!("disaster.{}", g.kind.id())), "title": w.render(self.ctx.data, &w.settings.lang, &format!("event.climate.start.{}.title", g.kind.id()), &a), "country": E::Country(g.country), "country_name": self.name(E::Country(g.country)), "started": g.started, "ended": g.ended, "active": g.active(),
            "force": r2(self.strength(g, g.force)), "magnitude": a.get("magnitude"), "industry": g.source.map(|i| self.name(E::Industry(g.country, i))), "sites": sites, "warned": g.warned,
            "dead": tidy(g.dead * k), "displaced": tidy(g.displaced * 1000.0), "loss": tidy(g.loss), "loss_crops": tidy(g.loss_crops), "currency": self.ctx.data.countries[g.country.i()].currency.code,
            "importance": r1(importance(w, g)), "appeal": g.appeal, "aid": g.offers.iter().map(|o| json!({"from": E::Country(o.from), "name": self.name(E::Country(o.from)), "amount": o.amount, "currency": self.ctx.data.countries[o.from.i()].currency.code, "ours": ni_people::ops::fx(w, o.from, g.country, o.amount), "accepted": o.accepted, "date": o.date})).collect::<Vec<_>>(),
            "measures": r2(g.measures), "revealed": g.revealed});
        if let Some((_, catch, lethal)) = g.strain { out["strain"] = json!({"spread": r2(catch), "lethality": (lethal * 10000.0).round() / 10000.0, "sick": tidy(g.sites.iter().map(|s| s.sick).sum::<f64>() * 1000.0 * k)}); }
        if own {
            out["announced"] = json!(tidy(g.official()));
            out["tone"] = json!(g.tone.map(Tone::id));
            out["response"] = json!({"need": need(w, g), "stock": g.stock, "months": r1(g.stock / need(w, g).max(1e-9)), "met": r2(g.met), "care": r2(care(w, g, self.ctx.data)), "troops": g.troops, "food": r2(g.food), "spent": g.spent, "foreign": g.foreign, "acted": g.acted, "grade": r2(g.grade), "probed": g.probed});
            out["blame"] = self.why(g.blame);
            out["praise"] = self.why(g.praise);
            if self.v.country == Some(g.country) { out["decisions"] = self.decisions(g); }
        } else if g.active() && self.v.country.is_some() { out["decisions"] = json!([self.option(g, "aid", json!({"disaster": g.id, "budget": 0.0001}))]); }
        if self.v.omniscient { out["stolen"] = json!(g.stolen); }
        if let Some((p, _)) = thief { out["thief"] = json!({"person": E::Person(p), "name": self.name(E::Person(p)), "amount": tidy(g.stolen)}); }
        out
    }
    fn option(&self, g: &Disaster, a: &str, params: Value) -> Value {
        let action = format!("climate.{a}");
        let me = self.v.country.unwrap_or(g.country);
        let p = act::preview(self.w, self.ctx, &Command::new(me, Source::Player, &action, params.clone()));
        json!({"action": action, "name": self.t(&format!("action.{action}")), "params": params, "preview": p.as_ref().ok(), "blocked": p.err()})
    }
    fn decisions(&self, g: &Disaster) -> Value {
        let gdp = self.w.country(g.country).econ.m.gdp.max(1e-9);
        let id = g.id;
        let mut v = vec![];
        if g.active() {
            v.push(self.option(g, "relief", json!({"disaster": id, "budget": (3.0 * need(self.w, g) / gdp).clamp(0.00001, 0.02)})));
            if !matches!(g.kind, HeatWave | ColdWave) { v.push(self.option(g, "army", json!({"disaster": id, "troops": (0.4 + 0.004 * g.sites.iter().map(|s| s.exposed).sum::<f64>()).min(60.0)}))); }
            if matches!(g.kind, Flood | Hurricane | Wildfire | Accident) && let Some(s) = worst(g) { v.push(self.option(g, "evacuate", json!({"region": E::Region(s.region), "share": 0.5}))); }
            v.push(self.option(g, "reserves", json!({"disaster": id, "weeks": 2.0})));
            v.push(self.option(g, "appeal", json!({"disaster": id})));
            for o in g.offers.iter().filter(|o| o.accepted.is_none()) { for yes in [true, false] { v.push(self.option(g, "answer", json!({"disaster": id, "country": self.w.country(o.from).iso3, "accept": yes}))); } }
            for t in ["truth", "calm", "silence"] { v.push(self.option(g, "message", json!({"disaster": id, "tone": t}))); }
            if g.strain.is_some() { for l in [0.0, 0.3, 0.7] { v.push(self.option(g, "quarantine", json!({"disaster": id, "level": l}))); } }
        }
        if let Some(s) = g.sites.iter().max_by(|a, b| a.damage.total_cmp(&b.damage)).filter(|s| s.damage > 0.0) { let r = self.w.region(s.region); v.push(self.option(g, "rebuild", json!({"region": E::Region(s.region), "budget": (r.damage * 2.8 * r.econ.gdp_y / gdp).clamp(0.00005, 0.05), "months": 12}))); }
        v.push(self.option(g, "investigate", json!({"disaster": id})));
        json!(v)
    }
    pub fn disasters(&self, p: &Value, only: Option<CountryId>) -> Value {
        let id = p["id"].as_u64();
        let list = |on: bool| -> Vec<&Disaster> { let mut v: Vec<&Disaster> = self.w.climate.disasters.iter().filter(|g| g.active() == on && only.is_none_or(|c| g.country == c) && id.is_none_or(|x| x == g.id as u64)).collect(); v.sort_by(|a, b| importance(self.w, b).total_cmp(&importance(self.w, a)).then(a.id.cmp(&b.id))); v };
        let (on, off) = (list(true), list(false));
        let year = |g: &&&Disaster| self.w.date.months_since(g.started) < 12;
        let dead: f64 = on.iter().chain(&off).filter(year).map(|g| if self.v.sees(g.country) { g.dead } else { g.official() }).sum();
        let loss: f64 = on.iter().chain(&off).filter(year).map(|g| (g.loss + g.loss_crops) / self.w.country(g.country).econ.m.fx.max(1e-9)).sum();
        json!({"date": self.w.date, "active": on.iter().take(60).map(|g| self.disaster(g)).collect::<Vec<_>>(), "ended": off.iter().take(40).map(|g| self.disaster(g)).collect::<Vec<_>>(), "count": {"active": on.len(), "ended": off.len()}, "year": {"disasters": on.iter().chain(&off).filter(year).count(), "dead": tidy(dead), "loss_usd": tidy(loss)}})
    }
    pub fn preparedness(&self, c: CountryId) -> Value {
        let (w, d) = (self.w, self.ctx.data);
        let own = self.v.sees(c);
        let co = w.country(c);
        let care = &w.climate.care[c.i()];
        let kinds: Vec<Value> = KINDS.iter().map(|(id, k)| {
            let regions: Vec<(&Region, Level)> = if k.local() { co.regions.iter().map(|r| (r, level(w, c, *k, Some(r.id)))).collect() } else { vec![] };
            let all: f64 = regions.iter().map(|x| x.0.econ.gdp_y).sum::<f64>().max(1e-9);
            let mean = |f: &dyn Fn(&Level) -> f64| if k.local() { regions.iter().map(|x| f(&x.1) * x.0.econ.gdp_y).sum::<f64>() / all } else { f(&level(w, c, *k, None)) };
            let danger = co.regions.iter().map(|r| ai::risk(w, &self.st.zones[r.id.i()], r.id.i(), *k) * r.pop.total()).sum::<f64>() / co.population().max(1e-9);
            let l = mean(&|l| l.level);
            let mut o = json!({"kind": id, "name": self.t(&format!("choice.prepare.kind.{id}")), "about": self.t(&format!("climate.prepare.{id}")), "level": if own { r2(l) } else { (l * 5.0).round() / 5.0 }, "risk": r2(danger), "local": k.local()});
            if own {
                o["goal"] = json!(r2(mean(&|l| l.goal)));
                o["monthly"] = json!(if k.local() { regions.iter().map(|x| bill(&x.1, *k, Some(&self.st.zones[x.0.id.i()]), x.0.econ.gdp_y).0).sum::<f64>() } else { bill(&level(w, c, *k, None), *k, None, co.econ.m.gdp).0 });
                o["regions"] = json!(regions.iter().map(|(r, l)| json!({"region": E::Region(r.id), "name": self.name(E::Region(r.id)), "level": r2(l.level), "goal": r2(l.goal), "risk": r2(ai::risk(w, &self.st.zones[r.id.i()], r.id.i(), *k))})).collect::<Vec<_>>());
            }
            o
        }).collect();
        let mut out = json!({"country": E::Country(c), "name": self.name(E::Country(c)), "development": r2(dev(co, d, care)), "kinds": kinds, "harvest": r2(ai::harvest(w, self.st, c))});
        if own {
            out["trust"] = json!(r2(care.trust));
            out["yearly_cost"] = json!(care.spent);
            out["insurance_paid"] = json!(care.paid_out);
            out["food_reserves"] = json!(act::FOOD.iter().filter_map(|k| d.find_good(k)).map(|g| json!({"id": d.goods[g.i()].id, "name": self.t(&format!("good.{}", d.goods[g.i()].id)), "weeks": r1(co.econ.reserves[g.i()] / co.econ.x.dem.get(g.i()).copied().unwrap_or(1.0).max(1e-9))})).collect::<Vec<_>>());
            out["repairs"] = json!(w.climate.repairs.iter().filter(|x| w.region_loc[x.region.i()].0 == c).map(|x| json!({"region": E::Region(x.region), "name": self.name(E::Region(x.region)), "left": x.left, "monthly": x.monthly, "total": x.total, "damage": r2(w.region(x.region).damage)})).collect::<Vec<_>>());
        }
        out
    }
    pub fn warnings(&self, r: Option<RegionId>, c: Option<CountryId>) -> Vec<Value> {
        let mut v: Vec<&Warning> = self.w.climate.warnings.iter().filter(|x| r.is_none_or(|r| x.region == r) && c.is_none_or(|c| self.w.region_loc[x.region.i()].0 == c)).collect();
        v.sort_by(|a, b| b.chance.total_cmp(&a.chance).then(a.region.cmp(&b.region)));
        v.into_iter().take(40).map(|x| {
            let q = self.w.climate.care[self.w.region_loc[x.region.i()].0.i()].warning.level;
            json!({"region": E::Region(x.region), "name": self.name(E::Region(x.region)), "kind": x.kind.id(), "kind_name": self.t(&format!("disaster.{}", x.kind.id())), "date": x.date, "chance": r2(x.chance as f64), "force": r2((x.force as f64 / 3.0).min(1.0)), "sure": r2(0.25 + 0.7 * q),
                "decisions": if self.v.country == Some(self.w.region_loc[x.region.i()].0) && matches!(x.kind, Flood | Hurricane | Wildfire) { let p = json!({"region": E::Region(x.region), "share": 0.5}); let a = act::preview(self.w, self.ctx, &Command::new(self.w.region_loc[x.region.i()].0, Source::Player, "climate.evacuate", p.clone())); json!([{"action": "climate.evacuate", "name": self.t("action.climate.evacuate"), "params": p, "preview": a.as_ref().ok(), "blocked": a.err()}]) } else { json!([]) }})
        }).collect()
    }
    pub fn forecast(&self, c: CountryId) -> Value {
        let w = self.w;
        let q = w.climate.care[c.i()].warning.level;
        let m = w.date.month() as usize - 1;
        let regions: Vec<Value> = w.country(c).regions.iter().map(|r| {
            let i = r.id.i();
            let (z, n, x) = (&self.st.zones[i], &w.climate.next[i], &w.climate.now[i]);
            let (sd_t, sd_r) = (1.4 * (1.05 - 0.75 * q), 0.45 * (1.05 - 0.75 * q));
            let mut g = self.ctx.rng("climate.forecast", i as u64);
            let k = (m + 1) % 12;
            let months: Vec<Value> = (0..3).map(|a| {
                let at = (k + a) % 12;
                let warm = z.shift(w.climate.warming);
                if a == 0 { let t = n.temp as f64 + sd_t * g.normal(); let p = (n.rain as f64 / z.p[at].max(5.0) * (sd_r * g.normal()).exp()).min(6.0); json!({"date": w.date.plus(1), "temp": r1(t), "temp_norm": r1(z.t[at]), "temp_error": r1(sd_t), "rain": r2(p), "rain_error": r2(sd_r)}) }
                else { let e = z.ts[at]; let left = x.dry as f64 * 0.72f64.powi(a as i32 + 1); json!({"date": w.date.plus(a as i32 + 1), "temp": r1(z.t[at] + warm), "temp_norm": r1(z.t[at]), "temp_error": r1(e), "rain": 1.0, "rain_error": r2(z.sigma[at]), "drought": r2((left / 2.5).clamp(0.0, 1.0))}) }
            }).collect();
            json!({"region": E::Region(r.id), "name": self.name(E::Region(r.id)), "months": months, "drought": self.layer("drought", i), "crops": r2(w.climate.effects[i].crops as f64)})
        }).collect();
        json!({"country": E::Country(c), "date": w.date, "quality": r2(q), "warnings": self.warnings(None, Some(c)), "regions": regions, "warming": r2(w.climate.warming), "emissions_gt": r1(w.late().climate.emissions), "heat": self.heat(c)})
    }
    pub(crate) fn heat(&self, c: CountryId) -> Value {
        let late = &self.w.late().climate;
        let v = late.heat.get(c.i()).copied().unwrap_or_default();
        let x = &late.effects;
        let (mut a, mut b) = ([0.0; 3], 1e-9);
        for r in &self.w.country(c).regions { let n = crate::disaster::farm(self.w, self.st, r.id).max(1e-12); let e = x[r.id.i()]; b += n; for (s, k) in a.iter_mut().zip([e.grain, e.rice, e.garden]) { *s += n * k as f64; } }
        json!({"days": r1(v.days), "hours": r3(v.hours), "lost": r3(v.lost), "dead": crate::loss::tidy(v.dead), "grain": r3(a[0] / b), "rice": r3(a[1] / b), "garden": r3(a[2] / b)})
    }
}
