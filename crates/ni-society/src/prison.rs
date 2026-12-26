use crate::P;
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

const POLITICAL: usize = 4;

struct Book { starts: BTreeMap<i32, BTreeMap<String, Vec<f64>>> }
fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        let v = d.extra("society/prisons.json").unwrap_or_default();
        Book { starts: v["starts"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, serde_json::from_value(t.clone()).ok()?))).collect() }
    })
}
fn facts(d: &GameData, iso: &str, year: i32) -> Vec<f64> {
    book(d).starts.iter().filter(|x| x.1.contains_key(iso)).min_by_key(|x| (x.0 - year).abs()).and_then(|x| x.1.get(iso)).cloned().unwrap_or_else(|| prison_rules(d).usual.to_vec())
}

fn solved(c: &Country, p: &P, r: &PrisonRules) -> f64 {
    let g = |k| p.get(c, k);
    let service = c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(r.solved_service_bound[0], r.solved_service_bound[1]) } else { 1.0 });
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    (g("spend_police").max(r.solved_floor) * funded).powf(r.solved_money) * (1.0 - r.solved_service + r.solved_service * service) * (r.solved_powers[0] + r.solved_powers[1] * g("police_powers")) * (r.solved_honesty[0] + r.solved_honesty[1] * g("anticorruption")) * (1.0 + r.solved_gangs * g("organized_crime_focus"))
}
fn repression(c: &Country, p: &P, r: &PrisonRules) -> f64 {
    let g = |k| p.get(c, k);
    let tight = r.political_weights[0] * (1.0 - g("assembly_rights")) + r.political_weights[1] * (1.0 - g("press_freedom")) + r.political_weights[2] * g("party_restrictions");
    let unrest = c.regions.iter().map(|x| x.unrest * x.pop.total()).sum::<f64>() / c.population().max(1e-9);
    r.political_most * ((tight - r.political_from) / (1.0 - r.political_from)).clamp(0.0, 1.0).powi(r.political_power) * (r.political_unrest[0] + r.political_unrest[1] * unrest)
}
fn young(c: &Country, r: &PrisonRules) -> f64 {
    let sum = |lo, hi| c.regions.iter().map(|x| x.pop.aged(lo, hi)).sum::<f64>();
    let (a, b, z) = (sum(15, 25), sum(25, 40), sum(40, 65));
    (r.again[0] * a + r.again[1] * b + r.again[2] * z) / (a + b + z).max(1e-9)
}
fn now_at(c: &Country, p: &P, r: &PrisonRules) -> [(&'static str, f64); 6] {
    [("crime", c.society.crime.max(r.crime_bound[0])), ("solved", solved(c, p, r)), ("harsh", p.get(c, "sentencing")), ("jobless", c.econ.m.unemployment), ("young", young(c, r)), ("drug_law", p.get(c, "drug_policy"))]
}

fn init(c: &mut Country, d: &GameData, p: &P, now: Date, luck: f64) {
    let r = prison_rules(d);
    let f = facts(d, &c.iso3, now.year());
    let (rate, remand, crowd, mix, months) = (f[0], f[1], f[2], &f[3..7], f[7]);
    let held: [f64; 4] = std::array::from_fn(|k| rate * (1.0 - remand) * mix[k]);
    let entered = rate / months;
    let scale = (0..4).map(|k| held[k] / r.weight[k]).sum::<f64>() / entered.max(1e-9);
    let mut x = Prisons { ready: true, price: f[8], bite: 1.0, room: rate / crowd, stay: rate * remand / entered.max(1e-9), entered, left: entered, ..Default::default() };
    let loose = entered / (1.0 / r.watched + r.caught);
    for k in 0..4 {
        x.held[k] = held[k];
        x.term[k] = (scale * r.weight[k]).max(0.2);
        let into = held[k] / x.term[k];
        x.wait[k] = into * x.stay;
        x.first[k] = into * (1.0 - r.caught * loose / entered.max(1e-9));
    }
    x.term0 = x.term;
    x.loose = loose;
    x.back = r.caught * loose;
    x.held[POLITICAL] = repression(c, p, r);
    x.start = now_at(c, p, r).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    for (k, v) in [("total", x.total()), ("dangerous", x.dangerous(r)), ("crowd", crowd), ("room", x.room), ("entered", entered), ("loose", loose), ("money", p.get(c, "spend_police")), ("term", x.term0.iter().sum())] { x.start.insert(k.into(), v); }
    x.strain = luck * x.tension(r).min(r.strain_start);
    c.society.prisons = x;
}

pub fn temptation(c: &Country, r: &PrisonRules) -> f64 {
    let x = &c.society.prisons;
    if !x.ready { return 1.0; }
    (r.jobs * (c.econ.m.unemployment - x.at("jobless"))).clamp(r.jobs_bound[0], r.jobs_bound[1]).exp() * (young(c, r) / x.at("young").max(1e-6)).clamp(r.again_bound[0], r.again_bound[1])
}
pub fn sentence(c: &Country, r: &PrisonRules, k: usize, harsh: f64) -> f64 { let x = &c.society.prisons; x.term0[k] * (r.longer * (harsh - x.at("harsh"))).exp() }
pub fn cost(x: &Prisons, r: &PrisonRules) -> f64 { x.price * x.at("total") * 1e-5 * ((1.0 - r.fixed) * x.total() / x.at("total").max(1e-9) + r.fixed * x.room / x.at("room").max(1e-9)) }
pub fn germs(c: &Country, r: &PrisonRules) -> f64 { let x = &c.society.prisons; if x.ready { (1.0 + r.germs * x.total() * 1e-5 * x.crowd()) / (1.0 + r.germs * x.at("total") * 1e-5 * x.at("crowd")) } else { 1.0 } }

pub fn restrain(crime: &mut f64, x: &mut Prisons, r: &PrisonRules, bite: f64) {
    let old = if x.bite > 0.0 { x.bite } else { 1.0 };
    *crime = (*crime / old * bite).clamp(r.crime_bound[0], r.crime_bound[1]);
    x.bite = bite;
}

fn book_costs(c: &mut Country, d: &GameData, more: f64) {
    let r = prison_rules(d);
    let base = c.society.prisons.price * c.society.prisons.at("total") * 1e-5;
    let x = &mut c.econ.x;
    let Some(i) = x.gov_keys.iter().position(|k| k.0 == "police") else { return };
    if x.gov_keys.iter().any(|k| k.0 == "prisons") { return; }
    let inside = base.min(r.budget_cap[0] * x.gov_keys[i].1);
    let more = more.max(-r.budget_cap[1] * inside);
    if !x.budget.spending.iter().any(|z| z.key == "prisons") {
        let part = inside / x.gov_keys[i].1.max(1e-12);
        if let Some(z) = x.budget.spending.iter_mut().find(|z| z.key == "police") { let year = z.year * part; z.year -= year; x.budget.spending.push(BudgetItem { key: "prisons".into(), month: 0.0, year }); }
    }
    x.gov_keys[i].1 -= inside;
    x.gov_keys.push(("prisons".into(), inside + more));
    let funded = if x.funding > 0.0 { x.funding * (1.0 - x.fiscal.held) } else { 1.0 };
    let year = if x.plan_gdp > 0.0 { x.plan_gdp } else { c.econ.m.gdp };
    if let Some(v) = d.find_good("public_admin").and_then(|g| x.gov_plan.get_mut(g.i())) { *v = (*v + more * year / WEEKS_PER_YEAR * funded).max(0.0); }
    c.society.prisons.extra = more;
}

pub(crate) fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date) -> Vec<Event> {
    let mut out = vec![];
    let r = prison_rules(ctx.data);
    if !c.society.prisons.ready { let luck = ctx.rng("society.prison", c.id.0 as u64).f(); init(c, ctx.data, p, now, luck); return out; }
    let state = now_at(c, p, r);
    let tempt = temptation(c, r);
    let goal = repression(c, p, r);
    let harsh = p.get(c, "sentencing");
    let terms: [f64; 4] = std::array::from_fn(|k| sentence(c, r, k, harsh));
    let (id, people, gdp) = (c.id, c.population().max(1e-9), c.econ.m.gdp);
    let work: f64 = c.regions.iter().map(|x| x.pop.aged(15, 65)).sum::<f64>().max(1e-9);
    let broke = c.econ.x.funding > 0.0 && c.econ.x.funding < r.broke[0];
    let money = p.get(c, "spend_police") * if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let full = c.full();
    let lack = c.institutions.list.get("prisons").map_or(0.0, |i| if i.base > 0.02 { ((r.failing_below - i.service / i.base) / r.failing_below).clamp(0.0, 1.0) } else { 0.0 });
    let x = &mut c.society.prisons;
    let up = |k: &str| { let v = state.iter().find(|s| s.0 == k).map_or(0.0, |s| s.1); v / x.at(k).max(1e-6) };
    let (crime, solved, drug) = (up("crime").clamp(r.ratio_crime[0], r.ratio_crime[1]), up("solved").clamp(r.ratio_solved[0], r.ratio_solved[1]), up("drug_law").clamp(r.ratio_drugs[0], r.ratio_drugs[1]));
    let sent = (r.oftener * (harsh - x.at("harsh"))).exp() * (1.0 - lack);
    x.back = r.caught * tempt * solved * x.loose;
    let all: f64 = x.first[..4].iter().sum::<f64>().max(1e-12);
    let (mut entered, mut left) = (0.0, 0.0);
    for k in 0..4 {
        let fresh = x.first[k] * crime * solved * sent * if k == 2 { drug } else { 1.0 } + x.back * x.first[k] / all;
        let judged = x.wait[k] / x.stay.max(1.0);
        let gone = (x.held[k] / x.term[k].max(1.0)).min(x.held[k]);
        x.wait[k] = (x.wait[k] + fresh - judged).max(0.0);
        x.term[k] += (terms[k] - x.term[k]) * (judged / (x.held[k] + judged).max(1e-9)).min(1.0);
        let open = (x.held[k] + judged - gone).max(0.0) * lack / r.failing_months;
        x.held[k] = (x.held[k] + judged - gone - open).max(0.0);
        entered += fresh;
        left += gone + open;
    }
    x.held[POLITICAL] += (goal - x.held[POLITICAL]) / if goal > x.held[POLITICAL] { r.political_months[0] } else { r.political_months[1] };
    x.loose = (x.loose + left - x.back - x.loose / r.watched).max(0.0);
    (x.entered, x.left) = (entered, left);

    let bear = x.at("crowd").max(1.0);
    let short = x.crowd() / bear - 1.0;
    let mut fresh_room = 0.0;
    if short > 0.0 { fresh_room = x.room * (r.build_year / 12.0) * (short / r.build_full).min(1.0) * if broke { r.broke[1] } else { 1.0 }; x.room += fresh_room; }
    else if x.crowd() < r.close_below * x.at("crowd").min(1.0) { x.room *= 1.0 - r.close_year / 12.0; }
    let starved = (1.0 - money / x.at("money").max(1e-6)).clamp(0.0, 1.0);
    x.due = cost(x, r) * gdp;
    let bill = (x.due - x.price * x.at("total") * 1e-5 * gdp) / 12.0 + fresh_room * 1e-5 * r.place_price * x.price * gdp;

    let push = x.tension(r) + r.unpaid_push * starved;
    x.strain += r.strain_pace * (push - x.strain);
    let mut riot = None;
    if x.strain > 1.0 && x.total() > 1.0 {
        let inside = x.total() * people / 1e5;
        let dead = inside * r.riot_dead * x.crowd().clamp(r.riot_crowd[0], r.riot_crowd[1]);
        let fled: f64 = x.held[..4].iter().sum::<f64>() * r.riot_fled;
        for k in 0..4 { x.held[k] *= 1.0 - r.riot_fled; }
        x.loose += fled;
        x.strain = r.strain_after;
        x.room *= 1.0 + r.riot_rooms;
        x.riots += 1;
        x.riot = Some(now);
        riot = Some((inside, dead, fled * people / 1e5));
    }
    let dangerous = x.dangerous(r) + lack * (x.at("dangerous") - x.dangerous(r)).max(0.0);
    let gap = dangerous - x.at("dangerous");
    let bite = (-(r.spared(dangerous) - r.spared(x.at("dangerous"))) * if gap < 0.0 { tempt } else { 1.0 }).exp();
    let mut crime_now = c.society.crime;
    restrain(&mut crime_now, x, r, bite);
    c.society.crime = crime_now;
    let away = (x.total() - x.at("total")) * 1e-5 * people / work * r.labour;
    c.econ.x.unfit = (c.econ.x.unfit + away).clamp(r.unfit_bound[0], r.unfit_bound[1]);

    book_costs(c, ctx.data, bill / gdp.max(1e-9) * 12.0);

    if let Some((inside, dead, fled)) = riot {
        c.society.trust = (c.society.trust - r.riot_trust).max(0.0);
        let place = c.regions.iter_mut().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total()));
        if let Some(x) = place { x.unrest = (x.unrest + r.riot_unrest).min(1.0); }
        out.push(Event::new("prison.riot", r.news_riot[usize::from(!full)]).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "inmates" => (inside * 1000.0).round(), "dead" => (dead * 1000.0).round().max(1.0), "fled" => (fled * 1000.0).round(), "crowd" => (c.society.prisons.crowd() * 100.0).round()}));
    }
    if !full { return out; }
    let x = &mut c.society.prisons;
    let (rate, crowd, before) = (x.total(), x.crowd(), x.at("total"));
    let mut say = |key: &str, months: i32, weight: f64| if x.told.get(key).is_none_or(|d| now.months_since(*d) >= months) { x.told.insert(key.into(), now); out.push(Event::new(key, weight).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "rate" => rate.round(), "crowd" => (crowd * 100.0).round(), "inmates" => (rate * people / 100.0).round()})); };
    if crowd > r.news_crowded[0] * bear { say("prison.crowded", r.news_crowded[1] as i32, r.news_crowded[2]); }
    if rate > r.news_boom[0] * before { say("prison.boom", r.news_boom[1] as i32, r.news_boom[2]); }
    out
}
