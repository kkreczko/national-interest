mod act;
mod ai;
pub mod disaster;
pub mod loss;
pub mod money;
mod query;
pub mod stat;
pub mod weather;
mod territory;

pub use ai::harvest;
use ni_core::{model::climate::*, prelude::*};
use stat::Stat;
use std::sync::OnceLock;
use DisasterKind::*;
use EntityRef as E;

pub struct ClimateSystem;
static STAT: OnceLock<Stat> = OnceLock::new();
static FARMS: OnceLock<Vec<(IndustryId, Vec<(GoodId, f64)>)>> = OnceLock::new();
pub fn stat(d: &GameData) -> &'static Stat {
    FARMS.get_or_init(|| disaster::FARMS.iter().filter_map(|k| d.find_industry(k)).map(|i| (i, d.industries[i.i()].outputs.clone())).collect());
    STAT.get_or_init(|| Stat::load(d))
}
pub(crate) fn farms() -> &'static [(IndustryId, Vec<(GoodId, f64)>)] { FARMS.get().map_or(&[], |v| v) }

pub fn setup(w: &mut World, ctx: &Ctx) {
    let st = stat(ctx.data);
    let d = ctx.data;
    let mut rng = Rng::derive(w.seed, 0, "climate.start", 0);
    let mut hazards = |n: usize| (0..n).map(|_| Hazard { built: 0.0, limit: -(1.0 - rng.f()).ln() }).collect::<Vec<_>>();
    let n = st.zones.len();
    let (quake, wear, germs) = (hazards(n), hazards(n), hazards(n));
    let mut start = Rng::derive(w.seed, 0, "climate.start", 1);
    let calm = w.climate.calm;
    w.climate = Climate { calm, quake, wear, germs, warming: 0.52, emissions: 0.0, modes: (0..stat::MODES).map(|_| start.normal() as f32).collect(), rest: vec![[0.0; 2]; n], past: vec![vec![]; n], traces: vec![vec![]; n], effects: vec![Effects::default(); n], ..Default::default() };
    for c in &w.countries {
        let mut care = Care { trust: 0.35 + 0.4 * c.society.trust, income0: c.econ.m.gdp_real / c.population().max(1e-9), ..Default::default() };
        let v = weather::dev(c, d, &care);
        let own = Rng::derive(w.seed, 0, "climate.care", c.id.0 as u64).normal() * 0.05;
        let flat = |x: f64| { let x = (x + own).clamp(0.03, 0.95); Level { level: x, base: x, goal: x, cause: None } };
        care.rescue = flat(0.08 + 0.75 * v * v.sqrt());
        care.warning = flat(0.05 + 0.85 * v);
        care.insurance = flat(if v > 0.55 { 0.35 * v } else { 0.05 * v });
        w.climate.care.push(care);
    }
    w.climate.works = st.zones.iter().enumerate().map(|(i, z)| {
        let c = w.region_loc[i].0;
        let v = weather::dev(w.country(c), d, &w.climate.care[c.i()]);
        let flat = |x: f64| { let x = x.clamp(0.02, 0.95); Level { level: x, base: x, goal: x, cause: None } };
        Works { levees: flat(0.06 + 0.5 * v * v + 0.12 * z.river * v + 0.3 * z.low * v), reservoirs: flat(0.05 + 0.4 * v + 0.15 * (1.0 - (z.p.iter().sum::<f64>() / 900.0).min(1.0)) * v) }
    }).collect();
    let mut now = st.start.clone();
    let warming = w.climate.warming;
    for back in (0..15).rev() { let c = &mut w.climate; now = weather::advance(st, w.seed, w.date.plus(-back), &mut c.modes, &mut c.rest, &now, warming); }
    w.climate.now = now;
    w.climate.effects = weather::effects(st, w, &w.climate.now, w.date.month());
    look_ahead(w, st);
    warn(w, ctx, st, w.date.plus(1));
}
fn look_ahead(w: &mut World, st: &Stat) {
    let (seed, date) = (w.seed, w.date.plus(1));
    let ahead = if w.climate.next.is_empty() { date } else { date.plus(1) };
    let c = &mut w.climate;
    let from = if c.next.is_empty() { c.now.clone() } else { c.next.clone() };
    let warming = c.warming;
    c.next = weather::advance(st, seed, ahead, &mut c.modes, &mut c.rest, &from, warming);
}
pub fn sigma(kind: DisasterKind, quality: f64) -> f64 { (match kind { Flood => 1.5, Hurricane => 1.3, HeatWave | ColdWave => 1.6, Wildfire => 1.4, _ => 0.6 }) * (1.05 - 0.75 * quality) }

fn warn(w: &mut World, ctx: &Ctx, st: &Stat, date: Date) {
    let mut out = vec![];
    for (i, z) in st.zones.iter().enumerate() {
        let r = RegionId(i as u16);
        let c = w.region_loc[i].0;
        let p = disaster::place(w, ctx.data, r, 0.0);
        let q = w.climate.care[c.i()].warning.level;
        for (n, k) in disaster::WEATHER.into_iter().enumerate() {
            if k == Hurricane && z.storm * z.season[date.month() as usize - 1] < 0.003 { continue; }
            let f = disaster::guess_force(k, &w.climate.next[i], z, &p);
            let s = sigma(k, q);
            if f < -4.0 * s { continue; }
            let base = if k == Hurricane { let odds = (z.storm * z.season[date.month() as usize - 1]).min(0.5); if f < 0.0 { -1.6 * (1.0 - odds) } else { f + 0.6 } } else { f };
            let seen = base + s * ctx.rng("climate.warning", (i * 8 + n) as u64).normal();
            let chance = weather::probability(-seen / s);
            if chance > 0.2 && !w.climate.active().any(|g| g.kind == k && g.site(r).is_some()) { out.push(Warning { region: r, kind: k, chance: chance as f32, force: seen.max(0.1) as f32, date }); }
        }
    }
    w.climate.warnings = out;
}
fn alarms(w: &mut World, date: Date) {
    let orders = w.climate.evacuations.clone();
    for e in orders.iter().filter(|e| date.months_since(e.date) == 1) {
        let c = w.region_loc[e.region.i()].0;
        let hit = w.climate.active().any(|g| matches!(g.kind, Flood | Hurricane | Wildfire | Accident | Earthquake) && g.site(e.region).is_some());
        let t = &mut w.climate.care[c.i()].trust;
        *t = if hit { (*t + 0.04).min(1.0) } else { (*t - 0.07 * e.share.sqrt()).max(0.05) };
        if !hit { w.emit(Event::new("climate.false_alarm", 26.0).country(c).region(e.region).cause(e.cause).args(args! {"region" => E::Region(e.region)})); w.impact(E::Region(e.region), -0.1, 0.0, e.cause); }
    }
    for c in 0..w.countries.len() { let goal = 0.35 + 0.4 * w.countries[c].society.trust; let t = &mut w.climate.care[c].trust; *t += (goal - *t) * 0.02; }
}

impl System for ClimateSystem {
    fn id(&self) -> &'static str { "climate" }
    fn init(&self, w: &mut World, ctx: &Ctx) { setup(w, ctx); }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        if w.climate.calm { return; }
        let st = stat(ctx.data);
        if w.climate.now.len() != st.zones.len() { setup(w, ctx); }
        let next = w.date.plus(1);
        weather::emissions(w, ctx.data);
        money::offers(w, ctx.data);
        disaster::ongoing(w, ctx, st);
        act::upkeep(w);
        money::repairs(w, ctx.data);
        money::programs(w, st);
        money::secrets(w, ctx);
        for i in 0..st.zones.len() {
            let (x, e) = (w.climate.now[i], w.climate.effects[i]);
            let v = &mut w.climate.past[i];
            v.push([x.temp - x.temp_norm, x.rain / x.rain_norm.max(1.0), x.dry, e.crops]);
            if v.len() > 24 { v.remove(0); }
        }
        w.climate.now = w.climate.next.clone();
        look_ahead(w, st);
        disaster::begin(w, ctx.data, st, next);
        disaster::ground(w, ctx, st, next);
        disaster::industry(w, ctx, next);
        disaster::germs(w, ctx, st, next);
        alarms(w, next);
        warn(w, ctx, st, next.plus(1));
        w.climate.effects = weather::effects(st, w, &w.climate.now, next.month());
        disaster::forget(w);
    }
    fn territory(&self, w: &mut World, _: &Ctx, change: &Change) { territory::change(w, change); }
    fn actions(&self) -> Vec<ActionDef> { act::actions() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(w, ctx, cmd) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { if w.climate.calm { vec![] } else { ai::candidates(w, ctx, actor) } }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { query::query(w, ctx, v, method, params) }
}
