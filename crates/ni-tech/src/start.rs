use crate::stat::*;
use ni_core::prelude::*;

fn unit(x: f64) -> f64 { x.clamp(0.0, 1.0) }
fn blend(v: &[(f64, f64)], year: f64) -> f64 {
    let Some(first) = v.first() else { return 0.0 };
    if year <= first.0 { return first.1; }
    v.windows(2).find(|p| year <= p[1].0).map_or(0.0, |p| p[0].1 + (p[1].1 - p[0].1) * (year - p[0].0) / (p[1].0 - p[0].0))
}
pub fn science(st: &Stat, c: &CountryDef) -> f64 { let rule = &st.r.start; c.ind("rnd_gdp").clamp(0.0, rule.science_most) }
pub fn price(st: &Stat, c: &CountryDef) -> f64 { let rule = &st.r.start; let nominal = c.ind("gdp_musd") * 1e6 / c.ind("population").max(1.0); rule.price[0] + rule.price[1] * (nominal / c.ind("gdp_pc_ppp").max(1.0)).clamp(rule.price[2], rule.price[3]) }

fn estimate(st: &Stat, d: &GameData, c: &CountryDef) -> [f64; N] {
    let rule = &st.r.start;
    let i = |k: &str| c.ind(k);
    let gdp = i("gdp_musd");
    let labs = (gdp * science(st, c) / price(st, c)).max(1.0);
    let depth = rule.depth[0] * unit((i("gdp_pc_ppp") / rule.depth_income[0]).max(rule.depth_income[1]).ln() / rule.depth_income[2].ln()) + rule.depth[1] * unit(i("secondary")) + rule.depth[2] * unit(i("tertiary")) + rule.depth[3] * i("gov_eff") + rule.depth[4] * i("reg_quality") + rule.depth[5] * unit(science(st, c) / rule.depth_science).sqrt() + rule.depth[6] * unit(labs.ln() / rule.depth_labs.ln());
    let arms = unit((gdp * i("mil_gdp") / price(st, c) / rule.arms_scale[0]).max(1.0).ln() / rule.arms_scale[1].ln());
    let civil = rule.civil[0] + rule.civil[1] * (1.0 - depth).max(0.0).powf(rule.civil[2]);
    let force = rule.force[0] + rule.force[1] * (1.0 - rule.force_from[0] * arms - rule.force_from[1] * depth).max(0.0).powf(rule.force[2]);
    let coastal = d.regions.iter().any(|r| r.iso3 == c.iso3 && r.coastal);
    let atom = unit(c.production.mix.get("nuclear").copied().unwrap_or(0.0) * rule.atom);
    std::array::from_fn(|f| {
        let (mut skill, mut sum) = (0.0, 0.0);
        for (x, t) in d.industries.iter().zip(&st.trades) { for (g, w) in &t.mix { if *g == f && t.research > rule.trade_least { let w = w * t.research; skill += w * c.specialties.get(&x.id).copied().unwrap_or(1.0).max(rule.trade_floor).ln(); sum += w; } } }
        let skill = if sum > 0.0 { (rule.skill * skill / sum).clamp(rule.skill_range[0], rule.skill_range[1]) } else { 0.0 };
        let gap = match TECH_FIELDS[f] {
            "space" => rule.gap_space[0] * civil + rule.gap_space[1] * force + rule.gap_space[2] + skill,
            "land" => force + skill, "air" => force + rule.gap_air + skill, "naval" => force + rule.gap_naval[0] + if coastal { 0.0 } else { rule.gap_naval[1] },
            "missiles" => force + rule.gap_missiles + skill, "nuclear" => rule.gap_nuclear[0] * civil + rule.gap_nuclear[1] * force + rule.gap_nuclear[2] - rule.gap_nuclear[3] * atom - if c.nuclear { rule.gap_nuclear[4] } else { 0.0 },
            "cyber" => rule.gap_cyber[0] * civil + rule.gap_cyber[1] * force + rule.gap_cyber[2] + rule.gap_cyber[3] * skill, "sensors" => rule.gap_sensors[0] * civil + rule.gap_sensors[1] * force + rule.gap_sensors[2] + rule.gap_sensors[3] * skill,
            _ => civil + skill,
        };
        gap.max(rule.gap_least)
    })
}

pub fn levels(d: &GameData, year: f64) -> Vec<[f64; N]> {
    let st = crate::stat(d);
    let rule = &st.r.start;
    let mut gaps: Vec<[f64; N]> = d.countries.iter().enumerate().map(|(i, c)| {
        let id = CountryId(i as u16);
        let known = st.gap.get(&id).copied();
        let shift = if known.is_some() || d.start == ni_core::genesis::START_YEAR { st.past.get(&id).map_or(0.0, |v| blend(v, year)) } else { 0.0 };
        known.unwrap_or_else(|| estimate(st, d, c)).map(|x| (x + shift).max(0.0))
    }).collect();
    for f in 0..N { let best = gaps.iter().map(|g| g[f]).fold(f64::MAX, f64::min); for g in &mut gaps { g[f] -= best; } }
    gaps.into_iter().map(|g| g.map(|x| (year - x).max(rule.year_least))).collect()
}

pub fn trend(st: &Stat, c: CountryId, year: f64) -> f64 {
    let rule = &st.r.start;
    let Some(v) = st.past.get(&c) else { return 0.0 };
    let slope = |p: &[(f64, f64)]| (p[0].1 - p[1].1) / (p[1].0 - p[0].0);
    match v.windows(2).find(|p| year < p[1].0) { Some(p) if year >= p[0].0 => slope(p), Some(_) => 0.0, None => v.windows(2).last().map_or(0.0, |p| rule.trend_after * slope(p)) }.clamp(rule.trend[0], rule.trend[1])
}

pub fn margin(level: &[f64; N], b: &Break) -> f64 { b.needs.iter().map(|(f, y)| level[*f] - y).fold(f64::MAX, f64::min) }
pub fn spreads(st: &Stat, b: &Break, margin: f64) -> bool { let rule = &st.r.start; match b.lag { Some(l) => margin >= if b.kind == "civil" { rule.lag_civil * l } else { l }, None => false } }

pub fn setup(w: &mut World, d: &GameData) {
    let st = crate::stat(d);
    let rule = &st.r.start;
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
            let when = held.or_else(|| (armed || spreads(st, b, m)).then(|| (from.year() - m.max(0.0) as i32 + b.lag.unwrap_or(0.0) as i32).clamp(b.year, from.year() - 1)));
            if let Some(y) = when { t.done.insert(b.id.clone(), Date::new(y, 1)); }
        }
        for b in &st.breaks { if b.first == Some(c.id) && b.year < from.year() { t.prestige += b.prestige * rule.fame_year.powi(from.year() - b.year); t.done.entry(b.id.clone()).or_insert(Date::new(b.year, 1)); } }
        t.focus = focus(st, d, c);
        c.tech = t;
    }
    crate::drive::survey(w, d);
    crate::drive::effects(w, st);
    for c in &mut w.countries { let v = average(c); c.history.insert("tech".into(), vec![v as f32]); }
}
pub fn average(c: &Country) -> f64 { c.tech.level.values().sum::<f64>() / c.tech.level.len().max(1) as f64 }

pub fn focus(st: &Stat, d: &GameData, c: &Country) -> std::collections::BTreeMap<String, f64> {
    let rule = &st.r.start;
    let def = &d.countries[c.id.i()];
    let mut v = rule.taste.0;
    for (x, t) in d.industries.iter().zip(&st.trades) { if t.research > rule.focus_trade { let s = def.specialties.get(&x.id).copied().unwrap_or(1.0); for (f, w) in &t.mix { v[*f] *= s.clamp(rule.focus_range[0], rule.focus_range[1]).powf(rule.focus_power * w); } } }
    let arms = (def.ind("mil_gdp") / rule.focus_arms[0]).clamp(rule.focus_arms[1], rule.focus_arms[2]).powf(rule.focus_arms[3]);
    for f in MILITARY { v[f] *= arms; }
    v[6] *= (def.ind("va_agr") / rule.focus_farm[0]).clamp(rule.focus_farm[1], rule.focus_farm[2]).sqrt();
    v[13] *= if c.military.nukes > 0 { rule.focus_atom } else { 1.0 };
    let sum: f64 = v.iter().sum();
    TECH_FIELDS.iter().zip(v).map(|(k, x)| (k.to_string(), x / sum)).collect()
}
