use crate::{act, start, stat::*, venture::*};
use ni_core::prelude::*;
use EntityRef as E;

pub struct Mood { pub war: bool, pub fear: f64, pub rich: f64, pub calm: f64, pub gdp: f64, pub rank: usize }
pub fn mood(w: &World, d: &GameData, me: CountryId) -> Mood {
    let c = w.country(me);
    let war = w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) || x.defenders.contains(&me)));
    let fear = w.country_ids().filter(|o| *o != me).map(|o| w.diplomacy.threat(me, o)).fold(0.0, f64::max).clamp(0.0, 1.0);
    let gdp = c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    let head = gdp * 1000.0 / c.population().max(1e-9) / dollars(d.start);
    let rich = ((head / 3000.0).max(0.1).ln() / 20f64.ln()).clamp(0.0, 1.0);
    let calm = if c.econ.x.funding > 0.0 { ((c.econ.x.funding - 0.7) / 0.3).clamp(0.0, 1.0) } else { 1.0 } * (1.0 - 0.5 * (c.econ.m.debt / c.econ.m.gdp.max(1e-9) - 1.0).clamp(0.0, 1.0));
    Mood { war, fear, rich, calm, gdp, rank: w.progress.ranking.iter().position(|r| r.0 == me).unwrap_or(999) }
}
type Add<'a> = dyn FnMut(&str, Value, Args, &[(&str, f64)]) + 'a;

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = vec![];
    if !w.progress.ready { return out; }
    let d = ctx.data;
    let st = crate::stat(d);
    let m = mood(w, d, me);
    let mut add = |action: &str, params: Value, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("tech.{action}"), params, key: format!("option.tech.{action}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let turn = (w.date.0 + me.0 as i32).rem_euclid(12);
    if turn == 3 || turn == 9 { plan(w, d, st, me, &m, &mut add); }
    if turn % 3 == 0 { programs(w, d, st, me, &m, &mut add); }
    if turn == 6 { if m.rank < 45 { projects(w, d, st, me, &m, &mut add); } deals(w, d, me, &m, &mut add); }
    if turn == 0 && m.rank < 25 { rivals(w, me, &m, &mut add); }
    drop(add);
    out
}

fn plan(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let c = w.country(me);
    let hungry = d.countries[me.i()].ind("va_agr") > 0.12;
    let digital = c.tech.pace.is_empty() || w.progress.frontier.get("computing").copied().unwrap_or(0.0) - c.tech.year("computing") < 5.0;
    let list: [(&str, f64); 7] = [
        ("military", if m.war { 1.0 } else { 1.1 * m.fear * m.fear }), ("industry", 0.45 * (1.0 - m.rich)), ("digital", if digital { 0.42 * m.rich } else { 0.15 }), ("balanced", 0.36),
        ("health", 0.25 * m.rich + if hungry { 0.3 * (1.0 - m.rich) } else { 0.0 }), ("green", 0.3 * m.rich * f64::from(c.politics.regime.democratic())), ("space", if m.rank < 8 { 0.12 } else { 0.0 }),
    ];
    let goals = &c.ai.goals;
    let taste = |k: &str| match k { "military" => goals.get("security").copied().unwrap_or(0.4) + 0.5 * goals.get("power").copied().unwrap_or(0.4), "industry" | "digital" => 0.5 + goals.get("growth").copied().unwrap_or(0.4), _ => 0.85 };
    let Some((s, x)) = list.into_iter().map(|(k, x)| (k, x * taste(k))).max_by(|a, b| a.1.total_cmp(&b.1)) else { return };
    let mut want = start::focus(st, d, c);
    for (f, k) in act::STRATEGIES.iter().find(|y| y.0 == s).map_or(&[][..], |y| y.1) { if let Some(v) = want.get_mut(TECH_FIELDS[*f]) { *v *= k; } }
    let sum: f64 = want.values().sum();
    let shift = want.iter().map(|(k, v)| (v / sum - c.tech.focus.get(k).copied().unwrap_or(0.0)).abs()).sum::<f64>() / 2.0;
    if shift > 0.12 { add("strategy", json!({"strategy": s}), args! {"strategy" => format!("#choice.strategy.strategy.{s}")}, &[(if s == "military" { "security" } else { "growth" }, 0.25 * x + 0.35 * shift), ("prestige", 0.05)]); }
}

fn programs(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let c = w.country(me);
    let gdp = c.econ.m.gdp_real.max(1e-9);
    let running = c.tech.ventures.iter().filter(|v| !v.mega).count();
    if m.calm < 0.25 && !m.war {
        if let Some(v) = c.tech.ventures.iter().min_by(|a, b| a.progress.total_cmp(&b.progress)).filter(|v| v.progress < 0.6) { add("stop", json!({"venture": v.what}), args! {"what" => title(&v.what, v.mega)}, &[("stability", 0.35), ("wealth", 0.3)]); }
        return;
    }
    let burden: f64 = c.tech.ventures.iter().map(|v| v.budget).sum();
    let ceiling = (0.0008 + 0.0022 * m.rich + 0.002 * m.fear + if m.war { 0.004 } else { 0.0 }) * if m.rank < 3 { 1.8 } else { 1.0 };
    let room = ceiling - burden;
    if running >= 1 + usize::from(m.rank < 12) + 2 * usize::from(m.rank < 3) || room < 0.0001 { return; }
    let mut list: Vec<(f64, &Break, f64)> = st.breaks.iter().filter_map(|b| {
        if c.tech.has(&b.id) || c.tech.ventures.iter().any(|v| v.what == b.id) || !b.after.iter().all(|a| c.tech.has(a)) { return None; }
        let margin = lead(c, &b.needs);
        let open = !w.progress.firsts.contains_key(&b.id);
        let race = st.race_of(&b.id).is_some();
        if margin < if race && open && m.rank < 6 { -4.0 } else { -1.5 } { return None; }
        let arms = b.effects.iter().any(|e| e.0.starts_with("military.") || e.0.starts_with("defense."));
        if b.kind == "civil" && !(open && m.rank < 10 && b.prestige >= 0.3) { return None; }
        if b.kind == "guarded" && m.rank >= 15 && m.fear < 0.6 { return None; }
        if b.id == "nuclear_submarine" && c.military.nukes == 0 && m.rank >= 5 { return None; }
        if b.id == "atomic_bomb" && !bomb(w, me, m) { return None; }
        if b.id == "hydrogen_bomb" && c.military.nukes == 0 { return None; }
        let (cost, months) = bill(w, d, me, &b.id, false)?;
        let yearly = cost * hurdle(margin) / months.max(12.0) * 12.0 / gdp;
        if yearly > 1.6 * room || yearly / 1.6 > MAX_SHARE { return None; }
        let gain = b.prestige * if open { 0.3 } else { 0.1 } * (0.5 + 0.5 * m.rich) + if arms { 0.1 + 0.45 * m.fear + if m.war { 0.3 } else { 0.0 } } else { 0.0 } + if race && open { 0.12 } else { 0.0 } + if b.id == "atomic_bomb" { 0.5 } else { 0.0 };
        Some((gain - 25.0 * yearly, b, yearly))
    }).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    for (gain, b, yearly) in list.into_iter().take(2) {
        if gain < 0.08 { continue; }
        let arms = b.effects.iter().any(|e| e.0.starts_with("military.") || e.0.starts_with("defense.")) || b.id.ends_with("_bomb");
        let v: &[(&str, f64)] = if arms { &[("security", 0.7), ("power", 0.5), ("prestige", 0.2)] } else { &[("prestige", 0.8), ("growth", 0.35), ("power", 0.2)] };
        add("program", json!({"breakthrough": b.id, "budget": (yearly * 1.05).clamp(0.00001, act::MAX_BUDGET)}), args! {"what" => title(&b.id, false)}, &v.iter().map(|(k, x)| (*k, x * gain.min(1.2))).collect::<Vec<_>>());
    }
}
const MAX_SHARE: f64 = 0.012;
fn bomb(w: &World, me: CountryId, m: &Mood) -> bool {
    if w.country(me).military.nukes > 0 { return true; }
    let powers = w.countries.iter().filter(|c| c.military.nukes > 0).count();
    let shield = w.country_ids().any(|o| o != me && w.country(o).military.nukes > 0 && act::allied(w, me, o));
    if w.date.year() < 1965 { return m.rank < 7 && (powers == 0 || !shield || m.gdp > 0.03 * w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-9)).sum::<f64>()); }
    m.fear > 0.6 && !shield && !w.country(me).politics.regime.democratic()
}

fn projects(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let c = w.country(me);
    if m.war || m.calm < 0.6 || c.tech.ventures.iter().filter(|v| v.mega).count() > usize::from(m.rank < 4) { return; }
    let gdp = c.econ.m.gdp_real.max(1e-9);
    let burden: f64 = c.tech.ventures.iter().map(|v| v.budget).sum();
    let year = w.date.year() as u64;
    let best = st.megas.iter().enumerate().filter_map(|(n, x)| {
        if blocked(w, d, me, &x.id, true).is_some() || lead(c, &x.needs) < 0.0 { return None; }
        let (cost, months) = bill(w, d, me, &x.id, true)?;
        let yearly = cost / months * 12.0 / gdp;
        if yearly + burden > 0.003 + 0.004 * m.rich { return None; }
        let taste = 0.7 + 0.6 * Rng::derive(w.seed, year / 3, "tech.taste", me.0 as u64 * 100 + n as u64).f();
        let gain = (0.18 + 0.2 * x.prestige + 1.5 * x.effects.iter().map(|e| e.1.abs()).sum::<f64>().min(0.15) + if x.effects.iter().any(|e| e.0.starts_with("military.")) { 0.4 * m.fear - 0.1 } else { 0.0 }) * taste - 45.0 * yearly;
        Some((gain, x, yearly))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.id.cmp(&a.1.id)));
    if let Some((gain, x, yearly)) = best && gain > 0.12 { add("project", json!({"megaproject": x.id, "budget": yearly * 1.1}), args! {"what" => title(&x.id, true)}, &[("growth", 0.7 * gain), ("prestige", 0.7 * gain)]); }
}

fn deals(w: &World, d: &GameData, me: CountryId, m: &Mood, add: &mut Add) {
    let c = w.country(me);
    let gap = |o: CountryId, k: &str| w.country(o).tech.year(k) - c.tech.year(k);
    if m.calm > 0.6 && c.tech.licences.iter().filter(|l| l.monthly > 0.0).count() < 1 + usize::from(c.full()) {
        let mut best: Option<(f64, CountryId, usize)> = None;
        for o in w.country_ids().filter(|o| *o != me && w.diplomacy.score(*o, me) > 0.0) {
            for (f, k) in TECH_FIELDS.iter().enumerate() {
                let g = gap(o, k) * c.tech.focus.get(*k).copied().unwrap_or(0.05) * if MILITARY.contains(&f) { 0.5 + m.fear } else { 1.0 };
                if gap(o, k) > 4.0 && best.is_none_or(|b| g > b.0) && !c.tech.licences.iter().any(|l| l.field == *k) && act::agrees_license(w, o, me, f) { best = Some((g, o, f)); }
            }
        }
        if let Some((g, o, f)) = best { add("license", json!({"country": w.country(o).iso3, "field": TECH_FIELDS[f], "months": 60.0}), args! {"country" => E::Country(o), "field" => format!("#tech.field.{}", TECH_FIELDS[f])}, &[(if MILITARY.contains(&f) { "security" } else { "growth" }, (0.15 + 0.15 * g).min(0.45))]); }
    }
    if m.rank < 20 {
        let friend = w.country_ids().filter(|o| *o != me && act::allied(w, me, *o) && w.diplomacy.score(me, *o) > 45.0).filter_map(|o| {
            let need = w.wars.iter().any(|x| x.until.is_none() && x.defenders.contains(&o));
            let (f, g) = MILITARY.filter(|f| *f != 13).map(|f| (f, -gap(o, TECH_FIELDS[f]))).max_by(|a, b| a.1.total_cmp(&b.1))?;
            (need && g > 3.0 && !w.country(o).tech.licences.iter().any(|l| l.from == me)).then_some((g, o, f))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, o, f)) = friend { add("share", json!({"country": w.country(o).iso3, "field": TECH_FIELDS[f], "months": 60.0}), args! {"country" => E::Country(o), "field" => format!("#tech.field.{}", TECH_FIELDS[f])}, &[("security", 0.3), ("ideology", 0.2), ("power", 0.15)]); }
    }
    for v in c.tech.ventures.iter().filter(|v| v.partners.is_empty() && v.progress < 0.5 && v.cost / m.gdp.max(1e-9) > 0.004) {
        let mate = w.country_ids().filter(|o| *o != me && act::agrees_partner(w, d, me, *o, v, 0.2)).max_by(|a, b| w.diplomacy.score(me, *a).total_cmp(&w.diplomacy.score(me, *b)).then(b.cmp(a)));
        if let Some(o) = mate { add("partner", json!({"venture": v.what, "country": w.country(o).iso3, "share": 0.2}), args! {"what" => title(&v.what, v.mega), "country" => E::Country(o)}, &[("wealth", 0.35), ("prestige", 0.2)]); break; }
    }
}

fn rivals(w: &World, me: CountryId, m: &Mood, add: &mut Add) {
    let c = w.country(me);
    let leads = |o: CountryId| ["electronics", "computing", "sensors", "air", "missiles", "space"].iter().map(|k| (c.tech.year(k) - w.country(o).tech.year(k)).max(0.0)).sum::<f64>() / 6.0;
    let level = |o: CountryId| c.tech.controls.iter().find(|k| k.country == o).map_or(0.0, |k| k.level);
    let worst = w.country_ids().filter(|o| *o != me && !act::allied(w, me, *o)).filter_map(|o| {
        let (s, t) = (w.diplomacy.score(me, o), w.diplomacy.threat(me, o));
        let big = w.progress.ranking.iter().position(|r| r.0 == o).unwrap_or(999) < 60;
        let want = if act::at_war(w, me, o) { 1.0 } else if s < -35.0 { (0.3 + 0.5 * t + (-s - 35.0) / 130.0).min(0.9) } else { 0.0 };
        (big && leads(o) > 1.0 && want > level(o) + 0.25).then_some((want * (1.0 + t), o, want))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    if let Some((x, o, want)) = worst { add("control", json!({"country": w.country(o).iso3, "level": (want * 20.0).round() / 20.0}), args! {"country" => E::Country(o)}, &[("security", 0.3 * x), ("power", 0.2 * x), ("wealth", -0.05), ("growth", -0.03 * m.rich)]); }
    if let Some(k) = c.tech.controls.iter().find(|k| w.diplomacy.score(me, k.country) > 5.0 && w.date.months_since(k.since) > 24) { add("control", json!({"country": w.country(k.country).iso3, "level": 0.0}), args! {"country" => E::Country(k.country)}, &[("wealth", 0.25), ("growth", 0.1)]); }
}
