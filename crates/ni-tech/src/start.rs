use crate::stat::*;
use ni_core::prelude::*;

fn unit(x: f64) -> f64 { x.clamp(0.0, 1.0) }
fn blend(v: &[(f64, f64)], year: f64) -> f64 {
    let Some(first) = v.first() else { return 0.0 };
    if year <= first.0 { return first.1; }
    v.windows(2).find(|p| year <= p[1].0).map_or(0.0, |p| p[0].1 + (p[1].1 - p[0].1) * (year - p[0].0) / (p[1].0 - p[0].0))
}
pub fn science(c: &CountryDef) -> f64 { c.ind("rnd_gdp").clamp(0.0, 0.07) }
pub fn price(c: &CountryDef) -> f64 { let nominal = c.ind("gdp_musd") * 1e6 / c.ind("population").max(1.0); 0.35 + 0.65 * (nominal / c.ind("gdp_pc_ppp").max(1.0)).clamp(0.1, 1.2) }

fn estimate(st: &Stat, d: &GameData, c: &CountryDef) -> [f64; N] {
    let i = |k: &str| c.ind(k);
    let gdp = i("gdp_musd");
    let labs = (gdp * science(c) / price(c)).max(1.0);
    let depth = 0.26 * unit((i("gdp_pc_ppp") / 2000.0).max(0.1).ln() / 45f64.ln()) + 0.1 * unit(i("secondary")) + 0.1 * unit(i("tertiary")) + 0.1 * i("gov_eff") + 0.1 * i("reg_quality") + 0.17 * unit(science(c) / 0.035).sqrt() + 0.17 * unit(labs.ln() / 1.1e6f64.ln());
    let arms = unit((gdp * i("mil_gdp") / price(c) / 100.0).max(1.0).ln() / 1e4f64.ln());
    let civil = 1.0 + 44.0 * (1.0 - depth).max(0.0).powf(1.35);
    let force = 1.0 + 38.0 * (1.0 - 0.5 * arms - 0.5 * depth).max(0.0).powf(1.25);
    let coastal = d.regions.iter().any(|r| r.iso3 == c.iso3 && r.coastal);
    let atom = unit(c.production.mix.get("nuclear").copied().unwrap_or(0.0) * 5.0);
    std::array::from_fn(|f| {
        let (mut skill, mut sum) = (0.0, 0.0);
        for (x, t) in d.industries.iter().zip(&st.trades) { for (g, w) in &t.mix { if *g == f && t.research > 0.015 { let w = w * t.research; skill += w * c.specialties.get(&x.id).copied().unwrap_or(1.0).max(0.02).ln(); sum += w; } } }
        let skill = if sum > 0.0 { (-1.8 * skill / sum).clamp(-3.0, 5.0) } else { 0.0 };
        let gap = match TECH_FIELDS[f] {
            "space" => 0.7 * civil + 0.3 * force + 6.0 + skill,
            "land" => force + skill, "air" => force + 3.0 + skill, "naval" => force + 1.0 + if coastal { 0.0 } else { 7.0 },
            "missiles" => force + 4.0 + skill, "nuclear" => 0.5 * civil + 0.5 * force + 7.0 - 8.0 * atom - if c.nuclear { 7.0 } else { 0.0 },
            "cyber" => 0.35 * civil + 0.35 * force + 1.0 + 0.5 * skill, "sensors" => 0.5 * civil + 0.5 * force + 1.0 + 0.5 * skill,
            _ => civil + skill,
        };
        gap.max(1.0)
    })
}

pub fn levels(d: &GameData, year: f64) -> Vec<[f64; N]> {
    let st = crate::stat(d);
    let mut gaps: Vec<[f64; N]> = d.countries.iter().enumerate().map(|(i, c)| {
        let id = CountryId(i as u16);
        let known = st.gap.get(&id).copied();
        let shift = if known.is_some() || d.start == ni_core::genesis::START_YEAR { st.past.get(&id).map_or(0.0, |v| blend(v, year)) } else { 0.0 };
        known.unwrap_or_else(|| estimate(st, d, c)).map(|x| (x + shift).max(0.0))
    }).collect();
    for f in 0..N { let best = gaps.iter().map(|g| g[f]).fold(f64::MAX, f64::min); for g in &mut gaps { g[f] -= best; } }
    gaps.into_iter().map(|g| g.map(|x| (year - x).max(1800.0))).collect()
}

pub fn trend(st: &Stat, c: CountryId, year: f64) -> f64 {
    let Some(v) = st.past.get(&c) else { return 0.0 };
    let slope = |p: &[(f64, f64)]| (p[0].1 - p[1].1) / (p[1].0 - p[0].0);
    match v.windows(2).find(|p| year < p[1].0) { Some(p) if year >= p[0].0 => slope(p), Some(_) => 0.0, None => v.windows(2).last().map_or(0.0, |p| 0.5 * slope(p)) }.clamp(-0.5, 1.2)
}

pub fn margin(level: &[f64; N], b: &Break) -> f64 { b.needs.iter().map(|(f, y)| level[*f] - y).fold(f64::MAX, f64::min) }
pub fn spreads(b: &Break, margin: f64) -> bool { match b.lag { Some(l) => margin >= if b.kind == "civil" { 0.5 * l } else { l }, None => false } }

pub fn setup(w: &mut World, d: &GameData) {
    let st = crate::stat(d);
    let from = w.settings.start;
    let year = from.year() as f64 + (from.month() - 1) as f64 / 12.0;
    let all = levels(d, year);
    w.progress = Progress::default();
    for b in &st.breaks { if let Some(c) = b.first.filter(|_| b.year < from.year()) { w.progress.firsts.insert(b.id.clone(), First { country: c, date: Date::new(b.year, 1) }); } }
    for r in &st.races { if let Some(x) = r.stages.last().and_then(|s| w.progress.firsts.get(s)).cloned() { w.progress.races.insert(r.id.clone(), x); } }
    for c in &mut w.countries {
        let l = &all[c.id.i()];
        let mut t = Tech::default();
        for (f, k) in TECH_FIELDS.iter().enumerate() { t.level.insert(k.to_string(), l[f]); t.start.insert(k.to_string(), l[f]); }
        for b in &st.breaks {
            if !w.progress.firsts.contains_key(&b.id) { continue; }
            let held = b.holders.iter().find(|h| h.0 == c.id).filter(|h| h.1 < from.year()).map(|h| h.1);
            let m = margin(l, b);
            let armed = b.id == "atomic_bomb" && c.military.nukes > 0;
            let when = held.or_else(|| (armed || spreads(b, m)).then(|| (from.year() - m.max(0.0) as i32 + b.lag.unwrap_or(0.0) as i32).clamp(b.year, from.year() - 1)));
            if let Some(y) = when { t.done.insert(b.id.clone(), Date::new(y, 1)); }
        }
        for b in &st.breaks { if b.first == Some(c.id) && b.year < from.year() { t.prestige += b.prestige * 0.97f64.powi(from.year() - b.year); t.done.entry(b.id.clone()).or_insert(Date::new(b.year, 1)); } }
        t.focus = focus(st, d, c);
        c.tech = t;
    }
    crate::drive::survey(w);
    crate::drive::effects(w, st);
    for c in &mut w.countries { let v = average(c); c.history.insert("tech".into(), vec![v as f32]); }
}
pub fn average(c: &Country) -> f64 { c.tech.level.values().sum::<f64>() / c.tech.level.len().max(1) as f64 }

const TASTE: [f64; N] = [0.1, 0.08, 0.08, 0.1, 0.13, 0.19, 0.07, 0.07, 0.05, 0.02, 0.025, 0.015, 0.015, 0.015, 0.02, 0.02];
pub fn focus(st: &Stat, d: &GameData, c: &Country) -> std::collections::BTreeMap<String, f64> {
    let def = &d.countries[c.id.i()];
    let mut v = TASTE;
    for (x, t) in d.industries.iter().zip(&st.trades) { if t.research > 0.03 { let s = def.specialties.get(&x.id).copied().unwrap_or(1.0); for (f, w) in &t.mix { v[*f] *= s.clamp(0.4, 3.0).powf(0.35 * w); } } }
    let arms = (def.ind("mil_gdp") / 0.02).clamp(0.3, 5.0).powf(0.6);
    for f in MILITARY { v[f] *= arms; }
    v[6] *= (def.ind("va_agr") / 0.04).clamp(0.5, 5.0).powf(0.5);
    v[13] *= if c.military.nukes > 0 { 2.0 } else { 1.0 };
    let sum: f64 = v.iter().sum();
    TECH_FIELDS.iter().zip(v).map(|(k, x)| (k.to_string(), x / sum)).collect()
}
