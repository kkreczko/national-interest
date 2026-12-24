use crate::power::*;
use ni_climate::{disaster::{self, FARMS}, loss::{kill, toll}, stat::{Push, Stat}, weather};
use ni_core::{model::climate::*, prelude::*};
use DisasterKind::*;

const SKY: [&str; 4] = ["drought", "rain", "heat", "frost"];
const VEIL: [(f64, f64); 6] = [(3.0, 0.0), (4.0, 0.02), (5.0, 0.1), (6.0, 0.5), (7.0, 1.0), (8.0, 4.0)];
const VEIL_MONTHS: f64 = 12.0;

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("weather", NATURE, Regions, vec![pick("sky", &SKY), num("strength", 0.5, 4.0, "sigma", 2.5), num("months", 1.0, 120.0, "months", 4.0)], calm, shape),
        power("strike", NATURE, Regions, vec![pick("disaster", &["flood", "hurricane", "wildfire", "accident"]), num("force", 0.2, 6.0, "force", 2.0)], harm, strike),
        power("quake", NATURE, Regions, vec![num("magnitude", 5.0, 9.5, "magnitude", 7.0), num("aim", 0.05, 3.0, "times", 1.0)], harm, quake),
        power("eruption", NATURE, Regions, vec![num("size", 3.0, 8.0, "vei", 6.0)], |w, a| { calm(w, a)?; Ok(guess(&[("cooling", veil(a.n("size")))])) }, erupt),
        power("climate", NATURE, World, vec![num("degrees", -6.0, 6.0, "degrees", 1.0), months(120.0)], calm, drift),
        power("harvest", NATURE, Regions, vec![share("change", -0.95, 1.0, -0.4), num("months", 1.0, 120.0, "months", 12.0)], farms, |w, a| crate::goods::choke(w, a, &FARMS, 1.0 + a.n("change"))),
        power("soil", NATURE, Regions, vec![share("change", -0.95, 1.0, -0.3)], farms, |w, a| crate::goods::choke(w, a, &FARMS, 1.0 + a.n("change"))),
        power("river", NATURE, Regions, vec![share("change", -0.95, 1.0, -0.6), num("months", 1.0, 240.0, "months", 12.0)], calm, river),
    ]
}

fn calm(w: &World, _: &Cast) -> Result<Guess, String> { if w.climate.calm || w.climate.now.is_empty() { Err("the weather is switched off in this world".into()) } else { Ok(Guess::new()) } }
fn farms(w: &World, a: &Cast) -> Result<Guess, String> { crate::goods::output(w, a, &FARMS).map(|v| guess(&[("output_share", v)])) }
fn veil(size: f64) -> f64 { VEIL.windows(2).find(|p| size <= p[1].0).map_or(VEIL[5].1, |p| p[0].1 + (p[1].1 - p[0].1) * ((size - p[0].0) / (p[1].0 - p[0].0)).clamp(0.0, 1.0)) }

fn push(sky: &str, k: f64, warming: f64) -> Push {
    let (temp, rain, sun) = match sky { "drought" => (0.5 * k, -k, 0.6 * k), "rain" => (0.0, k, -0.6 * k), "heat" => (k, -0.4 * k, 0.5 * k), "frost" => (-k, 0.0, 0.0), _ => (-0.4 * k, 0.0, -k) };
    Push { temp, rain, wind: 0.0, sun, storm: 0.0, warming }
}
fn mould(w: &mut World, st: &Stat, regions: &[RegionId], p: &Push, next: bool) {
    let m = w.date.plus(i32::from(next)).month() as usize - 1;
    for r in regions {
        let was = w.climate.now[r.i()];
        let new = st.zones[r.i()].step(&was, m, p);
        if next { w.climate.next[r.i()] = new; } else { w.climate.now[r.i()] = new; }
    }
}
fn dam(w: &mut World, regions: &[RegionId], k: f64, next: bool) { for r in regions { let x = if next { &mut w.climate.next[r.i()] } else { &mut w.climate.now[r.i()] }; x.flow *= k as f32; x.hydro *= k as f32; } }
fn feel(w: &mut World, st: &Stat) { w.climate.effects = weather::effects(st, w, &w.climate.now, w.date.month()); }

fn shape(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let st = ni_climate::stat(a.ctx.data);
    let (sky, k) = (a.s("sky").to_string(), a.n("strength"));
    let before = w.climate.next_id;
    let p = push(&sky, k, w.climate.warming);
    mould(w, st, &a.aim.regions, &p, false);
    let now = w.date;
    disaster::begin(w, a.ctx.data, st, now);
    feel(w, st);
    a.spell(w, "weather", &sky, &[("strength", k)]);
    a.note("disasters", w.climate.next_id - before);
    Ok(())
}
fn river(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let k = 1.0 + a.n("change");
    dam(w, &a.aim.regions, k, false);
    feel(w, ni_climate::stat(a.ctx.data));
    a.spell(w, "river", "", &[("factor", k)]);
    Ok(())
}
fn harm(w: &World, a: &Cast) -> Result<Guess, String> {
    calm(w, a)?;
    let kind = kind(a);
    if kind == Hurricane && !a.aim.regions.iter().any(|r| w.region(*r).coastal) { return Err("a hurricane needs a coast".into()); }
    let st = ni_climate::stat(a.ctx.data);
    let (mut dead, mut lost, mut damage) = (0.0, 0.0, 0.0);
    for r in &a.aim.regions { let t = toll(kind, force(a), aim(a), &st.zones[r.i()], &disaster::place(w, a.ctx.data, *r, 0.0)); dead += t.dead; lost += t.displaced * 1000.0; damage += t.damage / a.aim.regions.len() as f64; }
    Ok(guess(&[("dead", dead), ("homeless", lost), ("damage", damage)]))
}
fn kind(a: &Cast) -> DisasterKind { if a.power.id == "quake" { return Earthquake; } DisasterKind::ALL.into_iter().find(|k| k.id() == a.s("disaster")).unwrap_or(Flood) }
fn force(a: &Cast) -> f64 { if a.power.id == "quake" { a.n("magnitude") } else { a.n("force") } }
fn aim(a: &Cast) -> f64 { if a.power.id == "quake" { a.n("aim") } else { 1.0 } }

fn strike(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let list = a.aim.regions.clone();
    blow(w, a, kind(a), &list.into_iter().map(|r| (r, force(a), aim(a))).collect::<Vec<_>>());
    Ok(())
}
fn quake(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let st = ni_climate::stat(a.ctx.data);
    let (m, k) = (a.n("magnitude"), a.n("aim"));
    let mut hits: Vec<(RegionId, f64, f64)> = a.aim.regions.iter().map(|r| (*r, m, k)).collect();
    for r in a.aim.regions.clone() { for n in st.zones[r.i()].near.iter().filter(|n| n.1 < 10f64.powf(0.5 * m - 1.85) * 1.6) { let q = RegionId(n.0 as u16); if !hits.iter().any(|h| h.0 == q) { hits.push((q, m - 0.5, 0.35 * k)); } } }
    blow(w, a, Earthquake, &hits);
    Ok(())
}
fn blow(w: &mut World, a: &mut Cast, kind: DisasterKind, hits: &[(RegionId, f64, f64)]) {
    let st = ni_climate::stat(a.ctx.data);
    let now = w.date;
    let mut open: Vec<(CountryId, usize)> = vec![];
    for (r, force, aim) in hits {
        let c = w.owner(*r);
        let share = disaster::evacuated(w, *r, kind, now);
        let t = toll(kind, *force, *aim, &st.zones[r.i()], &disaster::place(w, a.ctx.data, *r, share));
        let i = match open.iter().find(|o| o.0 == c) { Some(o) => o.1, None => { let i = disaster::open(w, c, kind, *r, now, None); open.push((c, i)); i } };
        a.add("dead", t.dead.round());
        a.add("homeless", (t.displaced * 1000.0).round());
        disaster::strike(w, i, *r, *force, t, share);
    }
    let ids: Vec<u32> = open.iter().map(|o| w.climate.disasters[o.1].id).collect();
    if kind == Accident { for o in &open { let r = w.climate.disasters[o.1].sites[0].region; let (c, n) = w.region_loc[r.i()]; w.climate.disasters[o.1].source = w.country(c).econ.plants.iter().filter(|p| p.region == n).max_by(|x, y| x.workers.total_cmp(&y.workers)).map(|p| p.industry); } }
    disaster::announce(w, a.ctx.data, &ids);
    feel(w, st);
}
fn erupt(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let st = ni_climate::stat(a.ctx.data);
    let size = a.n("size");
    let r = largest(w, &a.aim.regions);
    let c = w.owner(r);
    let reach = 60.0 * 2.2f64.powf(size - 4.0);
    let mut near: Vec<RegionId> = vec![r];
    near.extend(st.zones[r.i()].near.iter().filter(|n| n.1 < reach * 2.0).map(|n| RegionId(n.0 as u16)));
    let share = (std::f64::consts::PI * (reach * 0.35).powi(2) / st.zones[r.i()].area).min(0.8);
    let hit = share * (0.05 + 0.12 * (size - 3.0)).min(0.7);
    let place = disaster::place(w, a.ctx.data, r, 0.0);
    let dead = place.pop * 1000.0 * share * 0.004 * 1.9f64.powf(size - 4.0) * (1.0 - 0.5 * place.care());
    let x = w.region_mut(r);
    x.damage += hit * (1.0 - x.damage);
    kill(x, dead, false);
    let cause = natural(w, "eruption", args! {"region" => EntityRef::Region(r)});
    w.impact(EntityRef::Region(r), -(0.2 + hit).min(0.9), 0.0, cause);
    seen(w, "eruption", (40.0 + 7.0 * size).min(96.0), Some(c), Some(r), cause, args! {"region" => EntityRef::Region(r), "country" => EntityRef::Country(c), "size" => size.round(), "dead" => dead.round()});
    let months = (1.0 + 2.5 * (size - 4.0).max(0.0)).round() as i32;
    let ash = Spell { deed: a.id, kind: "weather".into(), until: Some(w.date.plus(months)), regions: near.clone(), states: vec![], values: [("strength".to_string(), (0.8 * (size - 3.0)).min(3.5))].into(), what: "ash".into() };
    let p = push("ash", ash.value("strength"), w.climate.warming);
    mould(w, st, &near, &p, false);
    feel(w, st);
    a.spells.push(ash);
    let cool = veil(size);
    if cool > 0.0 { a.spells.push(Spell { deed: a.id, kind: "veil".into(), until: None, regions: vec![], states: vec![], values: [("peak".to_string(), cool), ("applied".to_string(), 0.0), ("age".to_string(), 0.0)].into(), what: String::new() }); }
    a.until = Some(w.date.plus((VEIL_MONTHS * (cool / 0.02).max(1.0).ln()).ceil() as i32 + months));
    a.note("dead", dead.round());
    a.note("cooling", cool);
    Ok(())
}
fn drift(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (d, m) = (a.n("degrees"), a.n("months").round());
    if m < 1.0 { w.climate.warming += d; return Ok(()); }
    a.spell(w, "drift", "", &[("step", d / m)]);
    Ok(())
}

pub fn month(w: &mut World, ctx: &Ctx) {
    if w.climate.calm || w.climate.next.is_empty() { return; }
    let st = ni_climate::stat(ctx.data);
    let next = w.date.plus(1);
    let mut list = std::mem::take(&mut w.god.spells);
    for s in &mut list {
        match s.kind.as_str() {
            "drift" => w.climate.warming += s.value("step"),
            "veil" => {
                let age = s.value("age") + 1.0;
                let now = s.value("peak") * (age / 3.0).min(1.0) * (-(age - 3.0).max(0.0) / VEIL_MONTHS).exp();
                w.climate.warming += s.value("applied") - now;
                if age > 12.0 && now < 0.01 { w.climate.warming += now; s.until = Some(w.date); }
                s.values.insert("age".into(), age);
                s.values.insert("applied".into(), now);
            }
            _ => {}
        }
    }
    let warming = w.climate.warming;
    for s in list.iter().filter(|s| s.kind == "weather" && s.until.is_none_or(|u| u > next)) { mould(w, st, &s.regions, &push(&s.what, s.value("strength"), warming), true); }
    for s in list.iter().filter(|s| s.kind == "river" && s.until.is_none_or(|u| u > next)) { dam(w, &s.regions, s.value("factor"), true); }
    w.god.spells = list;
}
pub fn undo(w: &mut World, s: &Spell) { if s.kind == "veil" { w.climate.warming += s.value("applied"); } }
