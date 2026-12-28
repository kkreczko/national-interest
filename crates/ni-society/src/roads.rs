use crate::P;
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

struct Book { starts: BTreeMap<i32, BTreeMap<String, f64>> }
fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        let v = d.extra("society/roads.json").unwrap_or_default();
        Book { starts: v["starts"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, serde_json::from_value(t.clone()).ok()?))).collect() }
    })
}
fn recorded(d: &GameData, iso: &str, year: i32) -> f64 {
    book(d).starts.iter().filter_map(|(y, x)| Some((*y, *x.get(iso)?))).min_by_key(|x| (x.0 - year).abs()).map_or(road_rules(d).usual, |x| x.1)
}
fn bought(c: &Country, d: &GameData, k: &str) -> f64 { d.find_good(k).map_or(0.0, |g| c.econ.x.dem.get(g.i()).copied().unwrap_or(0.0) * c.econ.x.fill.get(g.i()).copied().unwrap_or(1.0).clamp(0.0, 1.0)) / c.population().max(1e-9) }
fn up(now: f64, start: f64, lo: f64, hi: f64) -> f64 { if start > 1e-12 && now.is_finite() { (now / start).clamp(lo, hi) } else { 1.0 } }

fn hours(c: &Country, d: &GameData, p: &P) -> f64 { let usual = d.policies[d.policy("road_policing").i()].default; (1.0 - road_rules(d).hours * (p.get(c, "road_policing") - usual)).max(0.1) }

fn obeyed(c: &Country, p: &P, r: &RoadRules) -> f64 {
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let service = c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.1, 1.5) } else { 1.0 });
    let able = (p.get(c, "spend_police") * funded * service / r.money[0]).max(0.0).powf(r.money[1]) * (r.honest[0] + r.honest[1] * p.get(c, "anticorruption"));
    r.obeyed[0] + r.obeyed[1] * (1.0 - (-r.checks * p.get(c, "road_policing") * able).exp())
}

fn drunk(c: &Country, r: &RoadRules) -> f64 { c.society.ills.body.fact("alcohol") * c.society.ills.body.now[1] / r.litres }
fn law(c: &Country, p: &P, r: &RoadRules, k: &str) -> f64 { r.law[0] + r.law[1] * p.get(c, k) }
fn sober(c: &Country, p: &P, r: &RoadRules) -> f64 { r.sober * law(c, p, r, "drink_driving") * obeyed(c, p, r) }

fn factors(c: &Country, d: &GameData, p: &P, r: &RoadRules) -> [f64; 7] {
    let x = &c.society.roads;
    let people = c.population().max(1e-9);
    let mean = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(|z| f(z) * z.pop.total()).sum::<f64>() / people;
    let kept = obeyed(c, p, r);
    let drunk = drunk(c, r);
    [
        up(bought(c, d, "motor_fuels"), x.fuel, 0.05, 8.0).powf(r.traffic) * (up(x.fuel, x.at("fuel"), 0.05, 8.0) * (r.thrift * x.years).exp()).powf(r.traffic_long),
        (1.0 - r.slower * law(c, p, r, "speed_limits") * kept).powf(r.speed_power),
        1.0 + r.drink * drunk * (1.0 - sober(c, p, r)),
        1.0 - r.safety * law(c, p, r, "vehicle_standards") * kept,
        x.fleet,
        up(mean(&|z| z.econ.transport), x.at("transport"), 0.2, 4.0).powf(-r.roads) * (1.0 + r.ruin * mean(&|z| z.damage)),
        up(c.econ.m.gdp_real / people, x.at("income"), 0.2, 6.0).powf(-r.walkers),
    ]
}

pub(crate) fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date) -> Vec<Event> {
    let (d, r) = (ctx.data, road_rules(ctx.data));
    if !c.society.ills.body.ready || !c.alive() || c.population() < 1.0 { return vec![]; }
    let people = c.population().max(1e-9);
    if !c.society.roads.ready {
        let base = recorded(d, &c.iso3, now.year());
        let deaths = c.society.ills.body.dead[7] / people * 1e5;
        let start = BTreeMap::from([("fuel".to_string(), bought(c, d, "motor_fuels")), ("income".to_string(), c.econ.m.gdp_real / people), ("transport".to_string(), c.regions.iter().map(|z| z.econ.transport * z.pop.total()).sum::<f64>() / people)]);
        c.society.roads = Roads { ready: true, base, share: (base / deaths.max(1e-6)).clamp(r.share[0], r.share[1]), fleet: 1.0, bought: bought(c, d, "cars"), fuel: bought(c, d, "motor_fuels"), ratio: 1.0, rate: base, start, ..Default::default() };
        let first = factors(c, d, p, r);
        let held = sober(c, p, r);
        c.society.roads.start.insert("sober".into(), held);
        for (k, v) in ROAD_RISKS.iter().zip(first) { c.society.roads.start.insert(format!("risk_{k}"), v); }
    }
    let standards = p.get(c, "vehicle_standards");
    let (cars, fuel) = (bought(c, d, "cars"), bought(c, d, "motor_fuels"));
    let rich = (c.econ.m.gdp_real / people * 1000.0 / r.renewal_income).max(1e-3).ln();
    let x = &mut c.society.roads;
    let new = up(cars, x.bought, 0.05, 4.0);
    x.bought += (cars - x.bought) / r.renewal_usual;
    x.fuel += (fuel - x.fuel) / r.renewal_usual;
    x.years += 1.0 / 12.0;
    let pace = (r.renewal[0] + r.renewal[1] * rich).clamp(r.renewal_bound[0], r.renewal_bound[1]);
    x.fleet *= (-pace / 12.0 * new.powf(r.renewal_cars) * (r.renewal_rules[0] + r.renewal_rules[1] * standards)).exp();
    let all = factors(c, d, p, r);
    let left = hours(c, d, p);
    let drinking = up(1.0 + r.drink * drunk(c, r) * (1.0 - c.society.roads.at("sober")), c.society.roads.at("risk_drink"), 0.02, 50.0);
    let x = &mut c.society.roads;
    x.hours = left;
    x.parts = std::array::from_fn(|i| up(all[i], x.start.get(&format!("risk_{}", ROAD_RISKS[i])).copied().unwrap_or(1.0), 0.02, 50.0));
    x.ratio = x.parts.iter().product::<f64>().clamp(r.bound[0], r.bound[1]);
    let b = &mut c.society.ills.body;
    b.start.insert("road".into(), (1.0 + x.share * (x.ratio / drinking - 1.0)).max(0.05).ln());
    x.rate = x.base * x.ratio * b.care[7].exp();
    x.killed = x.rate * people / 1e5;
    x.injured = x.killed * r.injured;
    crash(c, ctx, r, now)
}

fn crash(c: &mut Country, ctx: &Ctx, r: &RoadRules, now: Date) -> Vec<Event> {
    let mut rng = ctx.rng("society.roads", c.id.0 as u64);
    let likely = 1.0 - (-c.society.roads.killed * 1000.0 / 12.0 / r.crash).exp();
    if !rng.chance(likely) { return vec![]; }
    let total: f64 = c.regions.iter().map(|z| z.pop.total() / z.econ.transport.max(0.2)).sum();
    let mut at = rng.f() * total;
    let Some(i) = c.regions.iter().position(|z| { at -= z.pop.total() / z.econ.transport.max(0.2); at <= 0.0 }) else { return vec![] };
    let dead = (r.crash_dead[0] * (r.crash_dead[1] * rng.normal().abs()).exp()).round();
    let hurt = (dead * r.crash_hurt).round();
    let z = &mut c.regions[i];
    z.ward.admit(2, hurt);
    let id = z.id;
    c.society.roads.crash = Some(now);
    if !c.full() { return vec![]; }
    vec![Event::new("roads.crash", (r.news[0] + r.news[1] * dead).min(60.0)).country(c.id).region(id).entity(E::Region(id)).args(args! {"country" => E::Country(c.id), "region" => E::Region(id), "dead" => dead, "hurt" => hurt})]
}

pub fn view(c: &Country) -> Value {
    let x = &c.society.roads;
    if !x.ready { return Value::Null; }
    json!({"rate": x.rate, "rate_start": x.base, "killed": x.killed, "injured": x.injured, "share": x.share, "parts": ROAD_RISKS.iter().zip(x.parts).map(|(k, v)| json!({"risk": k, "change": v - 1.0})).collect::<Vec<_>>()})
}

pub fn card(w: &World, ask: &CardAsk) -> Option<Card> {
    let x = &w.country(ask.country).society.roads;
    if ask.concept != "road_deaths" || !x.ready { return None; }
    Some(ROAD_RISKS.iter().zip(x.parts).filter(|p| (p.1 - 1.0).abs() > 0.002).fold(Card::of(x.rate).fact("#card.care_start", x.base, "number1", "").fact("#card.lost_year", x.killed, "people", "").fact("#card.road_injured", x.injured, "people", ""), |card, (k, v)| card.fact(&format!("#road_risk.{k}"), v - 1.0, "signed", "")))
}
