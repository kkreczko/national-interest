use crate::P;
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

const POLITICAL: usize = 4;

struct Book { fields: Vec<String>, starts: BTreeMap<i32, BTreeMap<String, Vec<f64>>>, notes: BTreeMap<i32, Value> }
fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        let v = d.extra("society/prisons.json").unwrap_or_default();
        let years = |k: &str| v[k].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse::<i32>().ok()?, t.clone()))).collect::<Vec<_>>();
        Book { fields: serde_json::from_value(v["fields"].clone()).unwrap_or_default(), starts: years("starts").into_iter().filter_map(|(y, t)| Some((y, serde_json::from_value(t).ok()?))).collect(), notes: years("notes").into_iter().collect() }
    })
}
struct Facts { row: BTreeMap<String, f64>, filled: Vec<String> }
impl Facts { fn at(&self, k: &str) -> f64 { self.row.get(k).copied().unwrap_or(0.0) } }
fn facts(d: &GameData, iso: &str, year: i32) -> Facts {
    let b = book(d);
    let best = b.starts.iter().filter(|x| x.1.contains_key(iso)).min_by_key(|x| (x.0 - year).abs());
    let Some((y, t)) = best else { return Facts { row: prison_rules(d).usual.clone(), filled: vec!["mix".into(), "months".into(), "staff".into(), "backlog".into(), "women".into(), "young".into(), "foreign".into(), "short".into(), "work".into()] } };
    let has = |list: &Value| list.as_array().is_some_and(|l| l.iter().any(|x| x == iso));
    let n = b.notes.get(y).unwrap_or(&Value::Null);
    let mut filled: Vec<String> = n["filled"].as_object().into_iter().flatten().filter(|x| has(x.1)).map(|x| x.0.clone()).collect();
    filled.extend(n["read"].as_object().into_iter().flatten().filter(|x| !has(x.1)).map(|x| x.0.clone()));
    filled.extend(n["far"].as_object().into_iter().flatten().filter(|x| x.0 != "mix" && has(x.1)).map(|x| x.0.clone()));
    Facts { row: b.fields.iter().cloned().zip(t[iso].iter().copied()).collect(), filled }
}

fn solved(c: &Country, p: &P, r: &PrisonRules) -> f64 {
    let g = |k| p.get(c, k);
    let service = c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(r.solved_service_bound[0], r.solved_service_bound[1]) } else { 1.0 });
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    (g("spend_police").max(r.solved_floor) * funded).powf(r.solved_money) * (1.0 - r.solved_service + r.solved_service * service) * (r.solved_powers[0] + r.solved_powers[1] * g("police_powers")) * (r.solved_honesty[0] + r.solved_honesty[1] * USUAL * c.bureaus.honest(POLICE)) * (1.0 + r.solved_gangs * g("organized_crime_focus"))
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
    [("crime", c.society.crime.max(r.crime_bound[0])), ("solved", solved(c, p, r) * c.society.roads.detection()), ("harsh", p.get(c, "sentencing")), ("jobless", c.econ.m.unemployment), ("young", young(c, r)), ("drug_law", p.get(c, "drug_policy"))]
}

fn init(c: &mut Country, d: &GameData, p: &P, now: Date, luck: f64) {
    let r = prison_rules(d);
    let f = facts(d, &c.iso3, now.year());
    let (rate, remand, crowd, months) = (f.at("rate"), f.at("remand"), f.at("crowd"), f.at("months"));
    let held: [f64; 4] = std::array::from_fn(|k| rate * (1.0 - remand) * f.at(HELD[k]));
    let entered = rate / months;
    let scale = (0..4).map(|k| held[k] / r.weight[k]).sum::<f64>() / entered.max(1e-9);
    let mut x = Prisons { ready: true, price: r.staff_pay * f.at("staff") + r.keep, bite: 1.0, room: rate / crowd, stay: rate * remand / entered.max(1e-9), entered, left: entered, crew: f.at("staff") * rate, queue: f.at("backlog"), judged: 1.0, filled: f.filled.clone(), ..Default::default() };
    for k in 0..4 {
        x.held[k] = held[k];
        x.long[k] = held[k] * r.long_share;
        x.term[k] = (scale * r.weight[k]).max(0.2);
        x.term0[k] = x.term[k];
        let into = held[k] / x.term[k];
        x.wait[k] = into * x.stay;
        let back = x.returning(r, k);
        x.out[k] = into / (1.0 / r.watched + back);
        x.first[k] = into - back * x.out[k];
        x.back += back * x.out[k];
    }
    x.loose = x.out.iter().sum();
    x.held[POLITICAL] = repression(c, p, r);
    x.start = now_at(c, p, r).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    for k in ["women", "young", "foreign", "short", "work", "judges"] { x.start.insert(format!("made.{k}"), f.at(k)); }
    for (k, v) in [("total", x.total()), ("dangerous", x.dangerous(r)), ("crowd", crowd), ("room", x.room), ("entered", entered), ("loose", x.loose), ("money", p.get(c, "spend_police")), ("term", x.term0.iter().sum()), ("crew", x.crew), ("backlog", x.queue), ("stay", x.stay)] { x.start.insert(k.into(), v); }
    let cost = x.cost(r);
    x.start.insert("cost".into(), cost);
    x.strain = luck * x.tension(r).min(r.strain_start);
    x.cramped = luck * r.ruling_months;
    c.society.prisons = x;
}

pub fn temptation(c: &Country, r: &PrisonRules) -> f64 {
    let x = &c.society.prisons;
    if !x.ready { return 1.0; }
    (r.jobs * (c.econ.m.unemployment - x.at("jobless"))).clamp(r.jobs_bound[0], r.jobs_bound[1]).exp() * (young(c, r) / x.at("young").max(1e-6)).clamp(r.again_bound[0], r.again_bound[1])
}
pub fn sentence(c: &Country, r: &PrisonRules, k: usize, harsh: f64) -> f64 { let x = &c.society.prisons; x.term0[k] * (r.longer * (harsh - x.at("harsh"))).exp() }
pub fn work(x: &Prisons) -> f64 { (x.at("made.work") * (x.crew / x.total().max(1e-9)) / (x.at("crew") / x.at("total").max(1e-9)).max(1e-9)).clamp(0.0, 1.0) }
fn courts(c: &Country, p: &P, r: &PrisonRules) -> f64 {
    let service = c.institutions.list.get("courts").map_or(1.0, |i| if i.base > 0.02 { (i.service / i.base).clamp(0.0, r.solved_service_bound[1]) } else { 1.0 });
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    (p.get(c, "spend_police") * funded / c.society.prisons.at("money").max(1e-6)).max(1e-3).powf(r.court_money) * c.bureaus.bench.exp() * (1.0 - r.court_service + r.court_service * service)
}
pub fn germs(c: &Country, r: &PrisonRules) -> f64 { let x = &c.society.prisons; if x.ready { (1.0 + r.germs * x.total() * 1e-5 * x.crowd()) / (1.0 + r.germs * x.at("total") * 1e-5 * x.at("crowd")) } else { 1.0 } }

pub fn restrain(crime: &mut f64, x: &mut Prisons, r: &PrisonRules, bite: f64) {
    let old = if x.bite > 0.0 { x.bite } else { 1.0 };
    *crime = (*crime / old * bite).clamp(r.crime_bound[0], r.crime_bound[1]);
    x.bite = bite;
}

fn book_costs(c: &mut Country, d: &GameData, more: f64) {
    let r = prison_rules(d);
    let base = c.society.prisons.at("cost");
    let x = &mut c.econ.x;
    let Some(i) = x.gov_keys.iter().position(|k| k.0 == "police") else { return };
    if x.gov_keys.iter().any(|k| k.0 == "prisons") { return; }
    let inside = base.min(r.budget_cap[0] * x.gov_keys[i].1);
    let more = more.max(-r.budget_cap[1] * inside);
    if !x.budget.spending.iter().any(|z| z.key == "prisons") {
        let part = inside / x.gov_keys[i].1.max(1e-12);
        if let Some(z) = x.budget.spending.iter_mut().find(|z| z.key == "police") { let month = z.month; z.month = 0.0; let inside = z.cede("prisons", part); z.month = month; x.budget.spending.push(inside); }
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
    let adults: f64 = c.regions.iter().map(|x| x.pop.aged(15, 65)).sum::<f64>().max(1e-9);
    let broke = c.econ.x.funding > 0.0 && c.econ.x.funding < r.broke[0];
    let money = p.get(c, "spend_police") * if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let full = c.full();
    let able = courts(c, p, r);
    let law = p.get(c, "judicial_independence");
    let lack = c.institutions.list.get("prisons").map_or(0.0, |i| if i.base > 0.02 { ((r.failing_below - i.service / i.base) / r.failing_below).clamp(0.0, 1.0) } else { 0.0 });
    let x = &mut c.society.prisons;
    let up = |k: &str| { let v = state.iter().find(|s| s.0 == k).map_or(0.0, |s| s.1); v / x.at(k).max(1e-6) };
    let (crime, solved, drug) = (up("crime").clamp(r.ratio_crime[0], r.ratio_crime[1]), up("solved").clamp(r.ratio_solved[0], r.ratio_solved[1]), up("drug_law").clamp(r.ratio_drugs[0], r.ratio_drugs[1]));
    let sent = (r.oftener * (harsh - x.at("harsh"))).exp() * (1.0 - lack);
    if x.queue <= 0.0 { x.queue = x.at("backlog").max(0.1); x.judged = 1.0; }
    if x.crew <= 0.0 { x.crew = x.at("crew"); }
    if x.long.iter().sum::<f64>() <= 0.0 { for k in 0..4 { x.long[k] = x.held[k] * r.long_share; } }
    let known: f64 = x.out.iter().sum();
    if known <= 0.0 && x.loose > 0.0 { let all: f64 = x.first.iter().sum::<f64>().max(1e-12); for k in 0..4 { x.out[k] = x.loose * x.first[k] / all; } }
    let brought = (crime * solved).max(1e-3);
    let sued = x.queue / x.at("backlog").max(0.1);
    x.judged = (able * brought.powf(r.court_brought) * sued.max(1e-3).powf(r.court_pending)).min(x.queue + brought);
    x.queue = (x.queue + brought - x.judged).max(0.05);
    let slow = (x.backlog() / x.at("backlog").max(0.1)).clamp(r.court_bound[0], r.court_bound[1]);
    x.stay = x.at("stay") * slow.powf(r.remand_backlog);
    let decided = x.judged / brought;
    let relief = if x.ruling.is_some() && x.crowd() > 1.0 { 1.0 + r.ruling_cut } else { 1.0 };
    let dead = r.deaths / 12.0 * (1.0 + r.deaths_crowded * (x.crowd() - 1.0)).clamp(r.deaths_bound[0], r.deaths_bound[1]);
    let back: [f64; 4] = std::array::from_fn(|k| x.returning(r, k) * tempt * solved * x.out[k]);
    x.back = back.iter().sum();
    x.died = dead * x.total();
    let (mut entered, mut left) = (0.0, 0.0);
    let (held_before, political) = (x.total(), x.held[POLITICAL]);
    let mut pushed = [0.0; 5];
    for k in 0..4 {
        let fresh = x.first[k] * crime * solved * decided * sent * if k == 2 { drug } else { 1.0 } + back[k];
        let forces = [crime, solved, decided, sent, if k == 2 { drug } else { 1.0 }].map(|f: f64| f.max(1e-9).ln());
        let force: f64 = forces.iter().sum();
        let more = x.first[k] * if force.abs() > 1e-9 { force.exp_m1() / force } else { 1.0 };
        for (p, f) in pushed.iter_mut().zip(forces) { *p += more * f; }
        let judged = x.wait[k] / x.stay.max(1.0);
        let [brief, long] = x.leaving(r, k).map(|v| v * relief);
        let gone = (brief + long).min(x.held[k]);
        x.wait[k] = ((x.wait[k] + fresh - judged) * (1.0 - dead)).max(0.0);
        x.term[k] += (terms[k] - x.term[k]) * (judged / (x.held[k] + judged).max(1e-9)).min(1.0);
        let open = (x.held[k] + judged - gone).max(0.0) * lack / r.failing_months;
        let stay = (1.0 - open / (x.held[k] + judged - gone).max(1e-9)) * (1.0 - dead);
        x.held[k] = ((x.held[k] + judged - gone) * stay).max(0.0);
        x.long[k] = ((x.long[k] + judged * r.long_entries() - long) * stay).clamp(0.0, x.held[k]);
        entered += fresh;
        left += gone + open;
        x.out[k] = (x.out[k] + gone + open - back[k] - x.out[k] / r.watched).max(0.0);
    }
    x.held[POLITICAL] += (goal - x.held[POLITICAL]) / if goal > x.held[POLITICAL] { r.political_months[0] } else { r.political_months[1] };
    x.loose = x.out.iter().sum();
    (x.entered, x.left) = (entered, left);
    if x.at("total") > 0.0 && held_before > 0.0 {
        let went = (held_before + entered + x.held[POLITICAL] - political - x.total()) / held_before;
        let usual = x.at("entered") / x.at("total");
        let returned = x.back - (x.at("entered") - x.first.iter().sum::<f64>());
        let list = [("why.prison.crime", pushed[0]), ("why.prison.police", pushed[1]), ("why.prison.courts", pushed[2]), ("why.prison.sentences", pushed[3] - (went - usual) * x.at("total")), ("why.prison.drug_law", pushed[4]), ("why.prison.returns", returned)];
        c.why.stock("prisoners", list, went);
        c.why.add("prisoners", "why.prison.political", None, x.held[POLITICAL] - political);
    }

    let bear = x.at("crowd").max(1.0);
    let short = x.crowd() / bear - 1.0;
    let mut fresh_room = 0.0;
    if short > 0.0 { fresh_room = x.room * (r.build_year / 12.0) * if x.ruling.is_some() { r.ruling_build } else { 1.0 } * (short / r.build_full).min(1.0) * if broke { r.broke[1] } else { 1.0 }; x.room += fresh_room; }
    else if x.crowd() < r.close_below * x.at("crowd").min(1.0) { x.room *= 1.0 - r.close_year / 12.0; }
    let starved = (1.0 - money / x.at("money").max(1e-6)).clamp(0.0, 1.0);
    x.crew += (x.crew_needed() * (1.0 - starved) - x.crew) * r.crew_pace;
    if law >= r.ruling_law && x.crowd() > r.ruling_crowd { x.cramped += 1.0; } else { x.cramped = (x.cramped - 1.0).max(0.0); }
    let mut ruling = false;
    if x.cramped >= r.ruling_months && x.ruling.is_none_or(|d| now.months_since(d) >= r.ruling_pause) { x.ruling = Some(now); x.rulings += 1; ruling = true; }
    if x.crowd() <= 1.0 || law < r.ruling_law { x.ruling = None; }
    x.redress = if x.ruling.is_some() { (x.total() - x.room).max(0.0) * r.ruling_pay * 1e-5 } else { 0.0 };
    x.due = x.cost(r) * gdp;
    c.why.levels("prison_cost", [("why.prison_cost.staff", r.staff_pay * x.crew * 1e-5), ("why.prison_cost.keep", r.keep * x.total() * 1e-5)]);
    let bill = (x.due - x.at("cost") * gdp) / 12.0 + (x.redress / 12.0 + fresh_room * 1e-5 * r.place_price * x.price) * gdp;

    let push = x.tension(r) + r.unpaid_push * starved + r.crew_push * x.short_of_staff();
    x.strain += r.strain_pace * (push - x.strain);
    let mut riot = None;
    if x.strain > 1.0 && x.total() > 1.0 {
        let inside = x.total() * people / 1e5;
        let dead = inside * r.riot_dead * x.crowd().clamp(r.riot_crowd[0], r.riot_crowd[1]);
        let fled: f64 = x.held[..4].iter().sum::<f64>() * r.riot_fled;
        for k in 0..4 { x.out[k] += x.held[k] * r.riot_fled; x.held[k] *= 1.0 - r.riot_fled; x.long[k] *= 1.0 - r.riot_fled; }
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
    c.why.add("crime", "why.crime.prisons", None, crime_now - c.society.crime);
    c.society.crime = crime_now;
    let idle = |rate: f64, busy: f64| rate * (r.labour - r.work_worth * busy);
    let away = (idle(x.total(), work(x)) - idle(x.at("total"), x.at("made.work"))) * 1e-5 * people / adults;
    c.econ.x.unfit = (c.econ.x.unfit + away).clamp(r.unfit_bound[0], r.unfit_bound[1]);

    book_costs(c, ctx.data, bill / gdp.max(1e-9) * 12.0);

    if let Some((inside, dead, fled)) = riot {
        let (faith, before) = (c.society.trust, c.unrest());
        c.society.trust = (c.society.trust - r.riot_trust).max(0.0);
        c.blame_trust("why.trust.prison_riot", faith, None);
        let place = c.regions.iter_mut().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total()));
        if let Some(x) = place { x.unrest = (x.unrest + r.riot_unrest).min(1.0); }
        c.blame_unrest("why.unrest.prison_riot", before, None);
        out.push(Event::new("prison.riot", r.news_riot[usize::from(!full)]).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "inmates" => (inside * 1000.0).round(), "dead" => (dead * 1000.0).round().max(1.0), "fled" => (fled * 1000.0).round(), "crowd" => (c.society.prisons.crowd() * 100.0).round()}));
    }
    if !full { return out; }
    if ruling {
        let faith = c.society.trust;
        c.society.trust = (c.society.trust - r.ruling_trust).max(0.0);
        c.blame_trust("why.trust.prison_ruling", faith, None);
        let x = &c.society.prisons;
        out.push(Event::new("prison.ruling", r.news_ruling).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "crowd" => (x.crowd() * 100.0).round(), "over" => ((x.total() - x.room).max(0.0) * people / 100.0).round()}));
    }
    let x = &mut c.society.prisons;
    let (rate, crowd, before) = (x.total(), x.crowd(), x.at("total"));
    let mut say = |key: &str, months: i32, weight: f64| if x.told.get(key).is_none_or(|d| now.months_since(*d) >= months) { x.told.insert(key.into(), now); out.push(Event::new(key, weight).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "rate" => rate.round(), "crowd" => (crowd * 100.0).round(), "inmates" => (rate * people / 100.0).round()})); };
    if crowd > r.news_crowded[0] * bear { say("prison.crowded", r.news_crowded[1] as i32, r.news_crowded[2]); }
    if rate > r.news_boom[0] * before { say("prison.boom", r.news_boom[1] as i32, r.news_boom[2]); }
    out
}
