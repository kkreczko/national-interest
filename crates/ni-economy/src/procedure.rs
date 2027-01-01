use crate::fiscal;
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Debug, serde::Deserialize)]
pub struct Guns { pub most: f64, pub until: (i32, u32), pub usual: BTreeMap<String, f64> }
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Open { pub due: i32, pub failures: u32, pub notice: bool }
#[derive(Debug, serde::Deserialize)]
pub struct News { pub open: f64, pub failed: f64, pub notice: f64, pub fine: f64, pub spared: f64, pub held: f64, pub back: f64, pub later: f64, pub closed: f64 }
#[derive(Debug, serde::Deserialize)]
pub struct Rules {
    pub deficit: f64, pub debt: f64, pub close: f64, pub step: f64, pub act: i32, pub months: Vec<i32>, pub over: f64, pub deadline: [f64; 2], pub aside: Vec<String>, pub taxes: BTreeMap<String, Vec<String>>, pub downturn: f64,
    pub fine: f64, pub held: [f64; 2], pub vote: [f64; 2], pub news: News, pub guns: Guns, pub funds: BTreeMap<String, f64>, pub open: BTreeMap<String, BTreeMap<String, Open>>, pub history: BTreeMap<String, Vec<Vec<String>>>,
}

pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| crate::tables::read(d, "procedure")) }

pub fn member(c: &Country) -> bool { c.alive() && c.in_bloc("EU") }
pub fn euro(c: &Country) -> bool { member(c) && c.currency.code == "EUR" && c.econ.x.cur.regime == FxRegime::Union }
pub fn deficit(c: &Country) -> f64 { (c.econ.m.spending - c.econ.m.revenue) / c.econ.m.gdp.max(1e-9) }
fn when(s: &str) -> Option<Date> { let (y, m) = s.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok()?)) }

pub fn net(r: &Rules, c: &Country) -> f64 {
    let (m, x) = (&c.econ.m, &c.econ.x);
    let spent: f64 = x.budget.spending.iter().filter(|i| !r.aside.contains(&i.key)).map(|i| if i.key == "unemployment" { i.year * (x.u_natural / m.unemployment.max(1e-6)).min(2.0) } else { i.year }).sum();
    let matched: f64 = x.budget.revenue.iter().filter(|i| i.key == "eu_funds").map(|i| i.year).sum();
    (spent - matched) / m.gdp.max(1e-9)
}

fn rates(r: &Rules, d: &GameData, c: &Country) -> Vec<f64> { r.taxes.values().map(|v| v.iter().map(|k| c.policies[d.policy(k).i()]).sum::<f64>() * c.econ.x.tax_effort).collect() }
fn raised(r: &Rules, d: &GameData, c: &Country, p: &Procedure) -> f64 {
    r.taxes.keys().zip(rates(r, d, c)).zip(&p.rates).map(|((k, now), was)| {
        let paid: f64 = c.econ.x.budget.revenue.iter().filter(|i| i.key == *k).map(|i| i.month).sum();
        if now > 1e-9 { paid * (1.0 - was / now) } else { 0.0 }
    }).sum()
}

pub fn guns(r: &Rules, c: &Country, now: Date) -> Option<f64> {
    if now > Date::new(r.guns.until.0, r.guns.until.1) { return None; }
    let usual = r.guns.usual.get(&c.iso3)?;
    let spent: f64 = c.econ.x.budget.spending.iter().filter(|i| i.key == "military").map(|i| i.year).sum();
    Some((spent / c.econ.m.gdp.max(1e-9) - usual).clamp(0.0, r.guns.most))
}

fn years(r: &Rules, over: f64) -> i32 { (r.deadline[0] + r.deadline[1] * (over - r.deficit).max(0.0)).round().max(1.0) as i32 }
fn ends(year: i32) -> Date { Date::new(year, 12) }

pub fn set(r: &Rules, d: &GameData, c: &Country, now: Date, p: &mut Procedure, due: Option<Date>) {
    let over = deficit(c);
    p.set = now;
    p.over = over;
    p.from = net(r, c);
    p.base = c.econ.m.gdp;
    p.trend = crate::state::yearly(c.econ.x.expected) + c.econ.x.tfp_trend;
    p.path = p.from * p.base;
    p.rates = rates(r, d, c);
    p.raised = 0.0;
    p.due = due.unwrap_or_else(|| ends(now.year() + years(r, over)));
    p.guns = guns(r, c, now).unwrap_or(0.0);
    p.pace = ((over - r.deficit) / (f64::from(p.due.months_since(now)) / 12.0).max(1.0)).max(r.step);
    p.gap = 0.0;
}

pub fn gone(p: &Procedure, now: Date) -> f64 { p.pace * f64::from(now.min(p.due).months_since(p.set).max(0)) / 12.0 }
pub fn asked(r: &Rules, p: &Procedure, now: Date) -> f64 { (p.over - gone(p, now)).max(r.deficit) }

fn walk(r: &Rules, d: &GameData, c: &Country, p: &mut Procedure, now: Date) {
    let t = f64::from(now.months_since(p.set).max(0)) / 12.0;
    let month = (p.from - gone(p, now)) * p.base * (p.trend * t).exp() / 12.0;
    p.path += month - p.path / 12.0;
    p.raised += raised(r, d, c, p) - p.raised / 12.0;
}

pub fn strayed(r: &Rules, c: &Country, p: &Procedure, now: Date) -> f64 {
    let spare = guns(r, c, now).map_or(0.0, |g| (g - p.guns).max(0.0));
    net(r, c) - (p.path + p.raised) / c.econ.m.gdp.max(1e-9) - spare
}

fn acted(r: &Rules, c: &Country, now: Date) -> bool { fiscal::law(c).is_some_and(|(max, since, months)| max <= r.deficit && fiscal::settled(now, since, months) < 1.0) }

fn shy(r: &Rules, c: &Country) -> bool { c.econ.x.fiscal.procedure.is_some() || deficit(c) > r.deficit }
pub fn carried(r: &Rules, w: &World, on: CountryId, club: fn(&Country) -> bool, by: fn(&Rules, &Country) -> bool) -> bool {
    let (mut n, mut all, mut heads, mut people) = (0.0, 0.0, 0.0, 0.0);
    for c in w.countries.iter().filter(|c| c.id != on && club(c)) {
        let size = c.population();
        all += 1.0;
        people += size;
        if by(r, c) { n += 1.0; heads += size; }
    }
    all > 0.0 && n >= r.vote[0] * all && heads >= r.vote[1] * people
}
pub fn fine_passes(r: &Rules, w: &World, on: CountryId) -> bool { carried(r, w, on, euro, |r, c| !shy(r, c)) }
pub fn funds_kept(r: &Rules, w: &World, on: CountryId) -> bool { carried(r, w, on, member, shy) }
pub fn withheld(r: &Rules, c: &Country) -> f64 { (r.held[0] * r.funds.get(&c.iso3).copied().unwrap_or(0.0)).min(r.held[1]) }

pub fn start(d: &GameData, w: &mut World) {
    let r = rules(d);
    let now = w.date;
    let listed = r.open.get(&d.start.to_string());
    for c in w.countries.iter_mut().filter(|c| member(c)) {
        let Some(since) = r.history.get(&c.iso3).into_iter().flatten().find_map(|v| { let from = when(v.first()?)?; (from <= now && v.get(1).is_none_or(|x| when(x).is_some_and(|x| x > now))).then_some(from) }) else { continue };
        let known = listed.and_then(|l| l.get(&c.iso3));
        let mut p = Procedure { since, failures: known.map_or(0, |o| o.failures), notice: known.is_some_and(|o| o.notice), opening: true, ..Default::default() };
        set(r, d, c, now, &mut p, known.map(|o| ends(o.due)));
        c.econ.x.fiscal.procedure = Some(p);
    }
}

fn tell(w: &mut World, id: CountryId, key: &str, weight: f64, args: Args) {
    let cause = w.cause(Some(id), "cause.procedure", args! {"country" => EntityRef::Country(id)}, false);
    w.emit(Event::new(key, weight).country(id).cause(cause).args(args));
}
fn points(v: f64) -> f64 { (v * 1000.0).round() / 10.0 }

pub fn month(d: &GameData, w: &mut World) {
    let r = rules(d);
    let now = w.date;
    let session = r.months.contains(&(now.month() as i32));
    let (mut size, mut grown) = (0.0, 0.0);
    for c in w.countries.iter().filter(|c| member(c)) { let y = c.econ.m.gdp / c.econ.m.fx.max(1e-9); size += y; grown += y * c.econ.m.growth; }
    let slump = size > 0.0 && grown / size < r.downturn;
    for i in 0..w.countries.len() {
        let id = w.countries[i].id;
        if !member(&w.countries[i]) { if w.countries[i].econ.x.fiscal.procedure.is_some() { w.countries[i].econ.x.fiscal.procedure = None; } continue; }
        if let Some(mut p) = w.countries[i].econ.x.fiscal.procedure.take() {
            if p.opening && now > p.set {
                let (first, due) = (p.set, p.due);
                set(r, d, &w.countries[i], now, &mut p, Some(due));
                p.base *= (-p.trend * f64::from(now.months_since(first)) / 12.0).exp();
                (p.set, p.opening) = (first, false);
            } else { walk(r, d, &w.countries[i], &mut p, now); }
            p.gap = strayed(r, &w.countries[i], &p, now);
            w.countries[i].econ.x.fiscal.procedure = Some(p);
        }
        if session && w.countries[i].econ.x.fiscal.known { judge(r, d, w, id, slump, now); }
        let c = &w.countries[i];
        let Some(p) = &c.econ.x.fiscal.procedure else { continue };
        let fine = 2.0 * r.fine;
        let stake = if p.holds.is_some() { p.held } else if funds_kept(r, w, id) { 0.0 } else { withheld(r, c) } + if p.notice && fine_passes(r, w, id) { fine } else { 0.0 };
        let paying = [if p.fined { fine } else { 0.0 }, if p.holds.is_some_and(|x| x <= now) { p.held } else { 0.0 }];
        if let Some(p) = &mut w.countries[i].econ.x.fiscal.procedure { (p.stake, p.paying) = (stake, paying); }
    }
}

fn judge(r: &Rules, d: &GameData, w: &mut World, id: CountryId, slump: bool, now: Date) {
    let c = &w.countries[id.i()];
    let (over, late) = (deficit(c), c.econ.x.fiscal.now);
    let me = EntityRef::Country(id);
    let Some(mut p) = c.econ.x.fiscal.procedure.clone() else {
        let spare = guns(r, c, now).unwrap_or(0.0);
        let passing = late <= r.deficit && (c.econ.m.debt / c.econ.m.gdp.max(1e-9) <= r.debt || over <= r.deficit + r.close);
        if over - spare <= r.deficit || slump || passing { return; }
        let mut p = Procedure { since: now, ..Default::default() };
        set(r, d, c, now, &mut p, None);
        let args = args! {"country" => me, "deficit" => points(over), "limit" => points(r.deficit), "year" => p.due.year(), "pace" => points(p.pace)};
        w.countries[id.i()].econ.x.fiscal.procedure = Some(p);
        return tell(w, id, "procedure_open", r.news.open, args);
    };
    if now.months_since(p.set) < r.act { return; }
    p.judged = Some(now);
    if over <= r.deficit && late <= r.deficit {
        w.countries[id.i()].econ.x.fiscal.procedure = None;
        return tell(w, id, "procedure_closed", r.news.closed, args! {"country" => me, "deficit" => points(over)});
    }
    if slump {
        let due = ends(p.due.year().max(now.year()) + 1);
        set(r, d, c, now, &mut p, Some(due));
        let args = args! {"country" => me, "year" => p.due.year()};
        w.countries[id.i()].econ.x.fiscal.procedure = Some(p);
        return tell(w, id, "procedure_later", r.news.later, args);
    }
    let gap = strayed(r, c, &p, now);
    p.gap = gap;
    let failed = !acted(r, c, now) && (gap > r.over || now > p.due);
    if !failed {
        let back = p.fined || p.holds.is_some();
        (p.fined, p.holds, p.held) = (false, None, 0.0);
        w.countries[id.i()].econ.x.fiscal.procedure = Some(p);
        if back { tell(w, id, "procedure_back", r.news.back, args! {"country" => me}); }
        return;
    }
    let (coin, warned) = (euro(c), p.notice);
    p.failures += 1;
    set(r, d, c, now, &mut p, None);
    let holds = p.holds.is_none() && withheld(r, c) > 0.0 && !funds_kept(r, w, id);
    if holds { p.holds = Some(Date::new(now.year() + 1, 1)); p.held = withheld(r, c); }
    p.notice = coin;
    let fine = coin && warned && fine_passes(r, w, id);
    let fresh = fine && !p.fined;
    p.fined = fine;
    let y = c.econ.m.gdp;
    let usual = args! {"country" => me, "gap" => points(gap), "deficit" => points(over), "year" => p.due.year(), "pace" => points(p.pace)};
    let (from, held) = (p.holds.map_or(now.year(), |x| x.year()), p.held);
    w.countries[id.i()].econ.x.fiscal.procedure = Some(p);
    if coin && !warned { tell(w, id, "procedure_notice", r.news.notice, usual); }
    else if fresh { tell(w, id, "procedure_fine", r.news.fine, args! {"country" => me, "money" => (r.fine * y).round(), "share" => (r.fine * 1e4).round() / 100.0}); }
    else if coin && warned && !fine { tell(w, id, "procedure_spared", r.news.spared, args! {"country" => me, "gap" => points(gap), "year" => from}); }
    else { tell(w, id, "procedure_failed", r.news.failed, usual); }
    if holds { tell(w, id, "procedure_held", r.news.held, args! {"country" => me, "money" => (held * y).round(), "year" => from}); }
}
