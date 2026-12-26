use crate::P;
use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::OnceLock};
use EntityRef as E;

const WEIGHT: [f64; 4] = [2.74, 1.0, 1.0, 1.0];
pub const LONGER: f64 = 2.3;
const OFTENER: f64 = 1.3;
const CAUGHT: f64 = 0.0179;
const WATCHED: f64 = 24.0;
const POLITICAL: usize = 4;
const FIXED: f64 = 0.6;
const BUILD: f64 = 3.0;

struct Book { starts: BTreeMap<i32, BTreeMap<String, Vec<f64>>> }
fn book(d: &GameData) -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| {
        let v = d.extra("society/prisons.json").unwrap_or_default();
        Book { starts: v["starts"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, serde_json::from_value(t.clone()).ok()?))).collect() }
    })
}
fn facts(d: &GameData, iso: &str, year: i32) -> Vec<f64> {
    book(d).starts.iter().filter(|x| x.1.contains_key(iso)).min_by_key(|x| (x.0 - year).abs()).and_then(|x| x.1.get(iso)).cloned().unwrap_or_else(|| vec![140.0, 0.3, 1.1, 0.43, 0.17, 0.22, 0.18, 9.5, 1.0])
}

fn solved(c: &Country, p: &P) -> f64 {
    let g = |k| p.get(c, k);
    let service = c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.3) } else { 1.0 });
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    (g("spend_police").max(0.0005) * funded).powf(0.3) * (0.4 + 0.6 * service) * (0.85 + 0.3 * g("police_powers")) * (0.8 + 0.3 * g("anticorruption")) * (1.0 + 0.25 * g("organized_crime_focus"))
}
fn repression(c: &Country, p: &P) -> f64 {
    let g = |k| p.get(c, k);
    let tight = 0.35 * (1.0 - g("assembly_rights")) + 0.25 * (1.0 - g("press_freedom")) + 0.4 * g("party_restrictions");
    let unrest = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / c.population().max(1e-9);
    30.0 * ((tight - 0.5) / 0.5).clamp(0.0, 1.0).powi(2) * (0.8 + 2.0 * unrest)
}
fn young(c: &Country) -> f64 {
    let sum = |lo, hi| c.regions.iter().map(|r| r.pop.aged(lo, hi)).sum::<f64>();
    let (a, b, z) = (sum(15, 25), sum(25, 40), sum(40, 65));
    (0.841 * a + 0.786 * b + 0.692 * z) / (a + b + z).max(1e-9)
}
fn now_at(c: &Country, p: &P) -> [(&'static str, f64); 6] {
    [("crime", c.society.crime.max(0.02)), ("solved", solved(c, p)), ("harsh", p.get(c, "sentencing")), ("jobless", c.econ.m.unemployment), ("young", young(c)), ("drug_law", p.get(c, "drug_policy"))]
}

fn init(c: &mut Country, d: &GameData, p: &P, now: Date, luck: f64) {
    let f = facts(d, &c.iso3, now.year());
    let (rate, remand, crowd, mix, months) = (f[0], f[1], f[2], &f[3..7], f[7]);
    let held: [f64; 4] = std::array::from_fn(|k| rate * (1.0 - remand) * mix[k]);
    let entered = rate / months;
    let scale = (0..4).map(|k| held[k] / WEIGHT[k]).sum::<f64>() / entered.max(1e-9);
    let mut x = Prisons { ready: true, price: f[8], bite: 1.0, room: rate / crowd, stay: rate * remand / entered.max(1e-9), entered, left: entered, ..Default::default() };
    let loose = entered / (1.0 / WATCHED + CAUGHT);
    for k in 0..4 {
        x.held[k] = held[k];
        x.term[k] = (scale * WEIGHT[k]).max(0.2);
        let into = held[k] / x.term[k];
        x.wait[k] = into * x.stay;
        x.first[k] = into * (1.0 - CAUGHT * loose / entered.max(1e-9));
    }
    x.term0 = x.term;
    x.loose = loose;
    x.back = CAUGHT * loose;
    x.held[POLITICAL] = repression(c, p);
    x.start = now_at(c, p).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    for (k, v) in [("total", x.total()), ("dangerous", x.dangerous()), ("crowd", crowd), ("room", x.room), ("entered", entered), ("loose", loose), ("money", p.get(c, "spend_police")), ("term", x.term0.iter().sum())] { x.start.insert(k.into(), v); }
    x.strain = luck * strained(&x, 0.0).min(0.95);
    c.society.prisons = x;
}
fn strained(x: &Prisons, starved: f64) -> f64 { 2.0 * (x.crowd() - 1.0).max(0.0) + 4.0 * (x.crowd() - x.at("crowd").max(1.0)).max(0.0) + 5.0 * starved }

pub fn temptation(c: &Country) -> f64 {
    let x = &c.society.prisons;
    if !x.ready { return 1.0; }
    (2.2 * (c.econ.m.unemployment - x.at("jobless"))).clamp(-0.3, 0.6).exp() * (young(c) / x.at("young").max(1e-6)).clamp(0.85, 1.15)
}
pub fn sentence(c: &Country, k: usize, harsh: f64) -> f64 { let x = &c.society.prisons; x.term0[k] * (LONGER * (harsh - x.at("harsh"))).exp() }
pub fn cost(x: &Prisons) -> f64 { x.price * x.at("total") * 1e-5 * ((1.0 - FIXED) * x.total() / x.at("total").max(1e-9) + FIXED * x.room / x.at("room").max(1e-9)) }
pub fn germs(c: &Country) -> f64 { let x = &c.society.prisons; if x.ready { (1.0 + 9.0 * x.total() * 1e-5 * x.crowd()) / (1.0 + 9.0 * x.at("total") * 1e-5 * x.at("crowd")) } else { 1.0 } }

pub fn restrain(crime: &mut f64, x: &mut Prisons, bite: f64) {
    let old = if x.bite > 0.0 { x.bite } else { 1.0 };
    *crime = (*crime / old * bite).clamp(0.02, 1.0);
    x.bite = bite;
}

fn book_costs(c: &mut Country, d: &GameData, more: f64) {
    let base = c.society.prisons.price * c.society.prisons.at("total") * 1e-5;
    let x = &mut c.econ.x;
    let Some(i) = x.gov_keys.iter().position(|k| k.0 == "police") else { return };
    if x.gov_keys.iter().any(|k| k.0 == "prisons") { return; }
    let inside = base.min(0.6 * x.gov_keys[i].1);
    let more = more.max(-0.9 * inside);
    x.gov_keys[i].1 -= inside;
    x.gov_keys.push(("prisons".into(), inside + more));
    let funded = if x.funding > 0.0 { x.funding * (1.0 - x.fiscal.held) } else { 1.0 };
    let year = if x.plan_gdp > 0.0 { x.plan_gdp } else { c.econ.m.gdp };
    if let Some(v) = d.find_good("public_admin").and_then(|g| x.gov_plan.get_mut(g.i())) { *v = (*v + more * year / WEEKS_PER_YEAR * funded).max(0.0); }
    c.society.prisons.extra = more;
}

pub(crate) fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date) -> Vec<Event> {
    let mut out = vec![];
    if !c.society.prisons.ready { let luck = ctx.rng("society.prison", c.id.0 as u64).f(); init(c, ctx.data, p, now, luck); return out; }
    let state = now_at(c, p);
    let tempt = temptation(c);
    let goal = repression(c, p);
    let harsh = p.get(c, "sentencing");
    let terms: [f64; 4] = std::array::from_fn(|k| sentence(c, k, harsh));
    let (id, people, gdp) = (c.id, c.population().max(1e-9), c.econ.m.gdp);
    let work: f64 = c.regions.iter().map(|r| r.pop.aged(15, 65)).sum::<f64>().max(1e-9);
    let broke = c.econ.x.funding > 0.0 && c.econ.x.funding < 0.9;
    let money = p.get(c, "spend_police") * if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let full = c.full();
    let lack = c.institutions.list.get("prisons").map_or(0.0, |i| if i.base > 0.02 { ((0.8 - i.service / i.base) / 0.8).clamp(0.0, 1.0) } else { 0.0 });
    let x = &mut c.society.prisons;
    let up = |k: &str| { let v = state.iter().find(|s| s.0 == k).map_or(0.0, |s| s.1); v / x.at(k).max(1e-6) };
    let (crime, solved, drug) = (up("crime").clamp(0.1, 6.0), up("solved").clamp(0.1, 4.0), up("drug_law").clamp(0.1, 3.0));
    let sent = (OFTENER * (harsh - x.at("harsh"))).exp() * (1.0 - lack);
    x.back = CAUGHT * tempt * solved * x.loose;
    let all: f64 = x.first[..4].iter().sum::<f64>().max(1e-12);
    let (mut entered, mut left) = (0.0, 0.0);
    for k in 0..4 {
        let fresh = x.first[k] * crime * solved * sent * if k == 2 { drug } else { 1.0 } + x.back * x.first[k] / all;
        let judged = x.wait[k] / x.stay.max(1.0);
        let gone = (x.held[k] / x.term[k].max(1.0)).min(x.held[k]);
        x.wait[k] = (x.wait[k] + fresh - judged).max(0.0);
        x.term[k] += (terms[k] - x.term[k]) * (judged / (x.held[k] + judged).max(1e-9)).min(1.0);
        let open = (x.held[k] + judged - gone).max(0.0) * lack / 6.0;
        x.held[k] = (x.held[k] + judged - gone - open).max(0.0);
        entered += fresh;
        left += gone + open;
    }
    x.held[POLITICAL] += (goal - x.held[POLITICAL]) / if goal > x.held[POLITICAL] { 12.0 } else { 36.0 };
    x.loose = (x.loose + left - x.back - x.loose / WATCHED).max(0.0);
    (x.entered, x.left) = (entered, left);
    x.freed *= 1.0 - 1.0 / 12.0;

    let bear = x.at("crowd").max(1.0);
    let short = x.crowd() / bear - 1.0;
    let mut fresh_room = 0.0;
    if short > 0.0 { fresh_room = x.room * (0.07 / 12.0) * (short / 0.15).min(1.0) * if broke { 0.3 } else { 1.0 }; x.room += fresh_room; }
    else if x.crowd() < 0.8 * x.at("crowd").min(1.0) { x.room *= 1.0 - 0.03 / 12.0; }
    let starved = (1.0 - money / x.at("money").max(1e-6)).clamp(0.0, 1.0);
    x.due = cost(x) * gdp;
    let bill = (x.due - x.price * x.at("total") * 1e-5 * gdp) / 12.0 + fresh_room * 1e-5 * BUILD * x.price * gdp;

    let push = strained(x, starved);
    x.strain += 0.01 * (push - x.strain);
    let mut riot = None;
    if x.strain > 1.0 && x.total() > 1.0 {
        let inside = x.total() * people / 1e5;
        let dead = inside * 0.0015 * x.crowd().clamp(0.7, 3.0);
        let fled: f64 = x.held[..4].iter().sum::<f64>() * 0.004;
        for k in 0..4 { x.held[k] *= 0.996; }
        x.loose += fled;
        x.strain = 0.15;
        x.room *= 1.02;
        x.riots += 1;
        x.riot = Some(now);
        riot = Some((inside, dead, fled * people / 1e5));
    }
    let dangerous = x.dangerous() + lack * (x.at("dangerous") - x.dangerous()).max(0.0);
    let gap = dangerous - x.at("dangerous");
    let bite = (-(spared(dangerous) - spared(x.at("dangerous"))) * if gap < 0.0 { tempt } else { 1.0 }).exp();
    let mut crime_now = c.society.crime;
    restrain(&mut crime_now, x, bite);
    c.society.crime = crime_now;
    let away = (x.total() - x.at("total")) * 1e-5 * people / work * 0.7;
    c.econ.x.unfit = (c.econ.x.unfit + away).clamp(-0.05, 0.45);

    book_costs(c, ctx.data, bill / gdp.max(1e-9) * 12.0);

    if let Some((inside, dead, fled)) = riot {
        c.society.trust = (c.society.trust - 0.006).max(0.0);
        let r = c.regions.iter_mut().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total()));
        if let Some(r) = r { r.unrest = (r.unrest + 0.02).min(1.0); }
        out.push(Event::new("prison.riot", if full { 46.0 } else { 34.0 }).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "inmates" => (inside * 1000.0).round(), "dead" => (dead * 1000.0).round().max(1.0), "fled" => (fled * 1000.0).round(), "crowd" => (c.society.prisons.crowd() * 100.0).round()}));
    }
    if !full { return out; }
    let x = &mut c.society.prisons;
    let (rate, crowd, before) = (x.total(), x.crowd(), x.at("total"));
    let mut say = |key: &str, months: i32, weight: f64| if x.told.get(key).is_none_or(|d| now.months_since(*d) >= months) { x.told.insert(key.into(), now); out.push(Event::new(key, weight).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "rate" => rate.round(), "crowd" => (crowd * 100.0).round(), "inmates" => (rate * people / 100.0).round()})); };
    if crowd > 1.2 * bear { say("prison.crowded", 60, 38.0); }
    if rate > 1.5 * before { say("prison.boom", 96, 34.0); }
    out
}
