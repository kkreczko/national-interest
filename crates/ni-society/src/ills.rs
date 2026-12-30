use crate::{P, rules::{IllsRules, ills_rules}};
use ni_core::prelude::*;
use EntityRef as E;

fn drugs(c: &Country, d: &GameData, r: &IllsRules) -> f64 {
    let x = &c.econ.x.shadow;
    let sum: f64 = r.goods.iter().filter_map(|k| d.find_good(k)).map(|g| c.econ.demand.get(g.i()).copied().unwrap_or(0.0) + x.black_market.get(g.i()).copied().unwrap_or(0.0)).sum();
    sum / c.population().max(1e-9)
}
fn care(c: &Country) -> f64 { c.institutions.list.get("social_care").map_or(1.0, |x| if x.base > 0.0 { x.service / x.base } else { 1.0 }) }
pub(crate) fn age(c: &Country, k: &IllsRules) -> f64 {
    let (mut old, mut work) = (0.0, 0.0);
    for r in &c.regions { old += r.pop.aged(k.elder_ages[0], k.elder_ages[1]); work += r.pop.aged(k.elder_ages[2], k.elder_ages[3]); }
    old / f64::max(work, 1e-9)
}
fn told(x: &mut Ills, key: &str, now: Date, months: i32) -> bool {
    if x.told.get(key).is_some_and(|d| now.months_since(*d) < months) { return false; }
    x.told.insert(key.into(), now);
    true
}

pub fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date, war: bool, germs: [f64; 2], sky: &ni_core::model::climate::Climate, help: &crate::hunger::Help) -> Vec<Event> {
    let mut out = vec![];
    let k = ills_rules(ctx.data);
    let (market, service, old, tech) = (drugs(c, ctx.data, k), care(c), age(c, k), c.tech.effect("health"));
    let (nurses, prevent) = (c.society.graduates[1], p.get(c, "public_health"));
    if !c.society.ills.ready {
        let r = (k.resist_start[0] + k.resist_start[1] * (now.year() as f64 - k.resist_start[2])).clamp(k.resist_start_bound[0], k.resist_start_bound[1]);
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
    let supply = if x.drugs0 > 1e-9 && market > 0.0 { (market / x.drugs0).clamp(k.market_bound[0], k.market_bound[1]).ln() * k.market } else { 0.0 };
    let despair = (k.slump * x.body.at("slump") + k.worn * x.body.at("worn")) * x.body.at("shield").max(k.shield_least) + k.mood[0] * (x.mood0 - mood).clamp(k.mood[1], k.mood[2]);
    let habit = (x.addiction - 1.0).clamp(0.0, k.habit[1]);
    let target = (supply + despair + k.habit[0] * habit - k.prevent[0] * (prevent - k.prevent[1]) * habit + k.punish[0] * (punish - k.punish[1]) * habit).exp().min(k.addiction_most);
    x.addiction += (target - x.addiction) / k.addiction_months;
    let growth = k.resist_growth / 12.0 * (k.resist_prevent - prevent) * (k.resist_farm[0] + k.resist_farm[1] * farm) * (k.resist_tools[0] - x.body.tools[5]).clamp(k.resist_tools[1], k.resist_tools[2]) * (1.0 + germ_rules).clamp(k.resist_law[0], k.resist_law[1]) * (1.0 - x.resistance);
    let fight = k.resist_fight[0] / 12.0 * (tech / x.tech0.max(0.1) - 1.0).clamp(0.0, k.resist_fight[1]);
    x.resistance = (x.resistance + growth - fight * x.resistance).clamp(k.resist_bound[0], k.resist_bound[1]);
    let need = old / x.age0.max(1e-9);
    let hands = (service / x.care0.max(1e-9)).clamp(k.elder_service[0], k.elder_service[1]) * (nurses / x.nurses0.max(1e-9)).clamp(k.elder_nurses[0], k.elder_nurses[1]).powf(k.elder_nurses[2]);
    x.elder += ((need / hands - 1.0).clamp(k.elder_bound[0], k.elder_bound[1]) - x.elder) / k.elder_months;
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
    if hooked > k.news_addiction[0] && told(x, "addiction", now, k.news_addiction[1] as i32) { out.push(Event::new("ills.addiction", k.news_addiction[2]).country(id).entity(me).args(args())); }
    if resist > k.news_resist[0] && told(x, "resistance", now, k.news_resist[1] as i32) { out.push(Event::new("ills.resistance", k.news_resist[2]).country(id).entity(me).args(args())); }
    if elder > k.news_elder[0] && told(x, "elder", now, k.news_elder[1] as i32) { out.push(Event::new("ills.elder", k.news_elder[2]).country(id).entity(me).args(args())); }
    out
}
pub fn burden(c: &Country, k: &IllsRules) -> f64 {
    let x = &c.society.ills;
    if !x.ready { return 0.0; }
    -k.burden_addiction[0] * (x.addiction - 1.0).clamp(k.burden_addiction[1], k.burden_addiction[2]) - k.burden_resist * (x.resistance - x.resistance0) - k.burden_elder * x.elder.max(0.0)
}
pub fn view(c: &Country, d: &GameData) -> Value {
    let x = &c.society.ills;
    json!({"addiction": x.addiction, "overdoses": x.overdoses, "resistance": x.resistance, "resistance_start": x.resistance0, "elder_care": x.elder, "old_per_worker": age(c, ills_rules(d))})
}
