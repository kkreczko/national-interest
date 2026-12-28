use crate::P;
use ni_core::prelude::*;
use EntityRef as E;

fn drugs(c: &Country, d: &GameData) -> f64 {
    let x = &c.econ.x.shadow;
    let sum: f64 = ["opiates", "synthetic_drugs", "cocaine"].iter().filter_map(|k| d.find_good(k)).map(|g| c.econ.demand.get(g.i()).copied().unwrap_or(0.0) + x.black_market.get(g.i()).copied().unwrap_or(0.0)).sum();
    sum / c.population().max(1e-9)
}
fn care(c: &Country) -> f64 { c.institutions.list.get("social_care").map_or(1.0, |x| if x.base > 0.0 { x.service / x.base } else { 1.0 }) }
pub(crate) fn age(c: &Country) -> f64 {
    let (mut old, mut work) = (0.0, 0.0);
    for r in &c.regions { old += r.pop.aged(75, 85); work += r.pop.aged(20, 65); }
    old / f64::max(work, 1e-9)
}
fn told(x: &mut Ills, key: &str, now: Date, months: i32) -> bool {
    if x.told.get(key).is_some_and(|d| now.months_since(*d) < months) { return false; }
    x.told.insert(key.into(), now);
    true
}

pub fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date, war: bool, germs: [f64; 2], sky: &ni_core::model::climate::Climate, help: &crate::hunger::Help) -> Vec<Event> {
    let mut out = vec![];
    let (market, service, old, tech) = (drugs(c, ctx.data), care(c), age(c), c.tech.effect("health"));
    let (nurses, prevent) = (c.society.graduates[1], p.get(c, "public_health"));
    if !c.society.ills.ready {
        let r = (0.1 + 0.005 * (now.year() - 2000) as f64).clamp(0.05, 0.6);
        c.society.ills = Ills { ready: true, addiction: 1.0, drugs0: market, jobs0: c.econ.m.unemployment, mood0: c.society.mood, care0: service, resistance: r, resistance0: r, nurses0: nurses, age0: old, tech0: tech, body: std::mem::take(&mut c.society.ills.body), known: std::mem::take(&mut c.society.ills.known), ..Default::default() };
        crate::body::month(c, ctx.data, p, now, war, germs);
        out.extend(crate::hunger::month(c, now, sky, help));
        return out;
    }
    let id = c.id;
    let me = E::Country(id);
    let mood = c.society.mood;
    let farm = c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() / c.population().max(1e-9);
    let (punish, germ_rules) = (p.get(c, "drug_policy"), c.institutions.effect("germs"));
    let x = &mut c.society.ills;
    let supply = if x.drugs0 > 1e-9 && market > 0.0 { (market / x.drugs0).clamp(0.2, 6.0).ln() * 0.45 } else { 0.0 };
    let despair = (1.0 * x.body.at("slump") + 1.8 * x.body.at("worn")) * x.body.at("shield").max(0.4) + 0.7 * (x.mood0 - mood).clamp(-0.1, 0.5);
    let habit = (x.addiction - 1.0).clamp(0.0, 2.0);
    let target = (supply + despair + 0.15 * habit - 0.35 * (prevent - 0.5) * habit + 0.12 * (punish - 0.6) * habit).exp().min(8.0);
    x.addiction += (target - x.addiction) / 36.0;
    let growth = 0.0045 / 12.0 * (1.5 - prevent) * (0.8 + 1.5 * farm) * (1.4 - x.body.tools[5]).clamp(0.3, 1.4) * (1.0 + germ_rules).clamp(0.2, 1.2) * (1.0 - x.resistance);
    let fight = 0.12 / 12.0 * (tech / x.tech0.max(0.1) - 1.0).clamp(0.0, 0.3);
    x.resistance = (x.resistance + growth - fight * x.resistance).clamp(0.02, 0.9);
    let need = old / x.age0.max(1e-9);
    let hands = (service / x.care0.max(1e-9)).clamp(0.1, 3.0) * (nurses / x.nurses0.max(1e-9)).clamp(0.3, 2.0).powf(0.4);
    x.elder += ((need / hands - 1.0).clamp(-0.5, 2.0) - x.elder) / 18.0;
    let (hooked, resist, elder) = (x.addiction - 1.0, x.resistance - x.resistance0, x.elder);
    crate::body::month(c, ctx.data, p, now, war, germs);
    out.extend(crate::hunger::month(c, now, sky, help));
    crate::body::bill(c, p);
    crate::hunger::feed(c);
    crate::body::remember(&mut c.society.ills.body);
    c.society.ills.overdoses = c.society.ills.body.dead[6];
    if !c.full() { return out; }
    let args = || args! {"country" => me};
    let x = &mut c.society.ills;
    if hooked > 0.45 && told(x, "addiction", now, 60) { out.push(Event::new("ills.addiction", 50.0).country(id).entity(me).args(args())); }
    if resist > 0.08 && told(x, "resistance", now, 120) { out.push(Event::new("ills.resistance", 40.0).country(id).entity(me).args(args())); }
    if elder > 0.4 && told(x, "elder", now, 96) { out.push(Event::new("ills.elder", 42.0).country(id).entity(me).args(args())); }
    out
}
pub fn burden(c: &Country) -> f64 {
    let x = &c.society.ills;
    if !x.ready { return 0.0; }
    -0.025 * (x.addiction - 1.0).clamp(-0.5, 2.0) - 0.08 * (x.resistance - x.resistance0) - 0.03 * x.elder.max(0.0)
}
pub fn view(c: &Country) -> Value {
    let x = &c.society.ills;
    json!({"addiction": x.addiction, "overdoses": x.overdoses, "resistance": x.resistance, "resistance_start": x.resistance0, "elder_care": x.elder, "old_per_worker": age(c)})
}
