use crate::{P, mortality, program};
use ni_core::prelude::*;

fn real(c: &Country) -> [f64; AGE_BANDS] { let mut n = [0.0; AGE_BANDS]; for r in &c.regions { for (x, a) in n.iter_mut().zip(&r.pop.ages) { *x += a.iter().sum::<f64>(); } } n }
fn logit(x: f64) -> f64 { let x = x.clamp(0.01, 0.99); (x / (1.0 - x)).ln() }
pub fn wealth(c: &Country) -> f64 { c.econ.m.gdp_real / c.population().max(1e-9) }
fn pupils_share(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.aged(5, 20)).sum::<f64>() / c.population().max(1e-9) }
pub fn pupils(c: &Country) -> f64 { let was = c.society.folk.at("pupils"); if was > 0.0 { (was / pupils_share(c).max(1e-6)).clamp(0.3, 3.0) } else { 1.0 } }
pub fn young_men(c: &Country) -> f64 {
    let f = &c.society.folk;
    if !f.ready() { return 0.0; }
    f.men[16..=30].iter().sum::<f64>() / f.total().max(1e-9)
}
fn open_schools(c: &Country) -> f64 { c.institutions.list.get("schools").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.5) } else { 1.0 }) }
fn homes(c: &Country) -> f64 { c.regions.iter().map(|r| r.econ.housing).sum::<f64>() / c.regions.len().max(1) as f64 }
fn cash(c: &Country, p: &P, r: &FolkRules) -> f64 { r.cash_child * p.get(c, "child_benefit") * c.regions.iter().map(|x| x.pop.aged(0, 15)).sum::<f64>() / c.population().max(1e-9) + program(c, "family").0 }

pub fn init(c: &mut Country, d: &GameData, p: &P, now: Date) {
    let book = folk_book(d);
    let year = book.near(if now.year() == d.start { d.start } else { now.year() });
    let own = book.starts.get(&year).and_then(|t| t.get(&c.iso3)).or_else(|| book.starts.values().find_map(|t| t.get(&c.iso3))).or_else(|| d.countries[c.id.i()].kin.as_deref().and_then(|k| book.of(k, year)));
    let Some(s) = own.or_else(|| book.starts.get(&year).and_then(|t| t.values().next())) else { return };
    let r = folk_rules(d);
    let f = &mut c.society.folk;
    *f = Folk { kin: std::mem::take(&mut f.kin), ..Default::default() };
    f.year = now.year();
    for (sex, v) in [(0, &mut f.men), (1, &mut f.women)] { *v = std::iter::once(0.0).chain(s.single(sex)).collect(); }
    f.schooled = (0..COHORTS).map(|k| { let i = (k as i32 - 16).div_euclid(5); if i < 0 { 0.0 } else if i < 7 { s.6[i as usize] } else { s.6[6] * 0.9f64.powi(i - 6) } }).collect();
    f.dying = [&s.2, &s.3].map(|v| v.iter().map(|x| x / 1e6).collect());
    f.best = book.best.get(&year).cloned().unwrap_or_else(|| [s.2.clone(), s.3.clone()]).map(|v| v.iter().map(|x| x / 1e6).collect());
    f.now = f.dying.clone();
    let sum = s.4.iter().sum::<f64>().max(1e-9);
    f.curve = std::array::from_fn(|i| s.4[i] / sum);
    (f.sons, f.children, f.period) = (s.5.clamp(r.son_bound[0], r.son_bound[1]), sum * 0.005, sum * 0.005);
    (f.girls, f.girls0, f.planned) = (s.7, s.7, s.8);
    let passed = f.passed(now);
    let bands = real(c);
    c.society.folk.agree(&bands, passed);
    remember(c, p, r, home_rules(d));
    crate::schools::init(c, d, now);
}
fn remember(c: &mut Country, p: &P, r: &FolkRules, h: &HomeRules) {
    let paid = cash(c, p, r);
    let list = [("cash", paid), ("homes", homes(c)), ("mood", c.society.mood), ("uprooted", crate::body::uprooted(c)), ("away", crate::homefront::apart(c, h)), ("wealth", wealth(c)), ("pupils", pupils_share(c)), ("schools", p.get(c, "spend_education").max(1e-4)), ("equal", p.get(c, "gender_equality")), ("compulsory", p.get(c, "education_compulsory")), ("abortion", p.get(c, "abortion_access")), ("prevent", p.get(c, "public_health")), ("people", c.population()), ("practice", crate::faith::practice(c)), ("fighters", c.society.folk.fighters()), ("jobless", c.econ.m.unemployment)];
    let f = &mut c.society.folk;
    let fresh = !f.start.contains_key("cash");
    if fresh { f.family = paid; }
    for (k, v) in list { if fresh || ["homes", "mood", "wealth", "practice", "people", "pupils", "fighters", "uprooted", "away"].contains(&k) { f.start.insert(k.into(), v); } }
}

pub fn keep(c: &mut Country, d: &GameData, p: &P, now: Date) {
    let r = folk_rules(d);
    if !c.society.folk.ready() { init(c, d, p, now); }
    if !c.society.folk.start.contains_key("first") { remember(c, p, r, home_rules(d)); c.society.folk.start.insert("first".into(), now.0 as f64); }
    let bands = real(c);
    let passed = c.society.folk.passed(now);
    let f = &mut c.society.folk;
    let fallen = std::mem::take(&mut f.fallen);
    f.lose_men(passed, &fallen, r.fallen_women);
    f.agree(&bands, passed);
    if now.year() > c.society.folk.year {
        let f = &c.society.folk;
        let years = (now.0 as f64 - f.at("first")) / 12.0;
        let level = logit(f.girls0) + (r.girls[0] * years + r.girls[1] * (wealth(c) / f.at("wealth").max(1e-9)).clamp(0.05, 20.0).ln()) + r.girls_money * (p.get(c, "spend_education").max(1e-4) / f.at("schools").max(1e-4) * pupils(c)).clamp(0.05, 10.0).ln()
            + r.girls_equal * (p.get(c, "gender_equality") - f.at("equal")) + r.girls_years * (p.get(c, "education_compulsory") - f.at("compulsory")) + open_schools(c).ln();
        let f = &mut c.society.folk;
        f.girls = (1.0 / (1.0 + (-level).exp())).clamp(0.01, r.girls_top.max(f.girls0));
        f.turn();
        f.year = now.year();
        f.schooled[18] = f.girls;
    }
}

pub fn under5(f: &Folk) -> f64 { let one = |s: usize| if f.now[s].len() > 1 { 1.0 - (-f.now[s][0] - 4.0 * f.now[s][1]).exp() } else { 0.05 }; 0.5 * (one(0) + one(1)) }
pub fn mothers(f: &Folk, r: &FolkRules) -> f64 {
    let mut out = 0.0;
    for (i, w) in r.rearing.iter().enumerate() {
        let span = 21 + 5 * i..26 + 5 * i;
        let (n, s) = span.fold((1e-12, 0.0), |a, k| (a.0 + f.women[k], a.1 + f.women[k] * f.schooled[k]));
        out += w * s / n;
    }
    out / r.rearing.iter().sum::<f64>()
}
fn devout(c: &Country) -> f64 { crate::faith::practice(c) - c.society.folk.start.get("practice").copied().unwrap_or_else(|| crate::faith::practice(c)) }
pub fn drift(f: &Folk, r: &FolkRules, schooled: f64, dying: f64, faith: f64) -> f64 {
    let level = (f.children - r.floor).max(r.least).ln();
    let step = r.wish[0] + r.wish[1] * level + r.wish[2] * schooled + r.wish[3] * (dying + 0.01).ln() + r.wish[4] * f.planned + r.wish_faith * faith;
    (level + step / 5.0).exp() - level.exp()
}
pub fn later(f: &Folk, r: &FolkRules) -> f64 {
    let t = f.period;
    let pace = match r.later.iter().position(|x| x[0] >= t) {
        Some(0) => r.later[0][1],
        Some(i) => { let (a, b) = (r.later[i - 1], r.later[i]); a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]) }
        None => 0.0,
    };
    pace * ((r.latest - age(f)) / r.late_room).clamp(0.0, 1.0)
}
pub fn age(f: &Folk) -> f64 { schedule(f).iter().enumerate().map(|(i, x)| x * (17.5 + 5.0 * i as f64)).sum() }
pub fn schedule(f: &Folk) -> [f64; 7] {
    let shift = (f.late / 5.0).clamp(0.0, 1.9);
    let at = |x: f64| { let i = x.floor(); let k = x - i; let get = |j: f64| if (0.0..7.0).contains(&j) { f.curve[j as usize] } else { 0.0 }; get(i) * (1.0 - k) + get(i + 1.0) * k };
    let raw: [f64; 7] = std::array::from_fn(|i| at(i as f64 - shift));
    let sum = raw.iter().sum::<f64>().max(1e-9);
    raw.map(|x| x / sum)
}
pub fn births(f: &Folk, k: f64, passed: f64) -> [f64; 7] {
    let bands = f.bands(passed);
    let shape = schedule(f);
    std::array::from_fn(|i| bands[i + 3][1] * shape[i] * f.period * k / 5.0)
}

pub fn wish(c: &mut Country, p: &P, r: &FolkRules, h: &HomeRules) {
    let b = &c.society.ills.body;
    let f = &c.society.folk;
    let paid = cash(c, p, r);
    let apart = crate::homefront::apart(c, h);
    let care = (1.0 / b.now[5].max(0.2)).clamp(0.1, 1.5);
    let access = (care * (1.0 + r.planned_care * (p.get(c, "public_health") - f.at("prevent")) + r.planned_abortion * (p.get(c, "abortion_access") - f.at("abortion")))).clamp(0.0, 2.0);
    let hunger = r.hunger * b.starved / c.population().max(1e-9);
    let chosen = ((r.slump_chosen[1] - f.children) / (r.slump_chosen[1] - r.slump_chosen[0])).clamp(0.0, 1.0);
    let why = [
        ("benefits", r.family_lasting * (paid - f.at("cash"))), ("early", r.family_early * (paid - f.family)), ("homes", r.homes * (homes(c) - f.at("homes")).clamp(-0.8, 0.8)), ("slump", -r.slump * chosen * b.at("slump")),
        ("mood", r.mood * (c.society.mood - f.at("mood"))), ("war", -r.uprooted * (crate::body::uprooted(c) - f.at("uprooted"))), ("away", (apart / f.start.get("away").copied().unwrap_or(apart)).ln()), ("laws", (1.0 + c.institutions.effect("births")).max(0.3).ln()), ("hunger", -hunger), ("abortion", p.abortion * (f.at("abortion") - p.get(c, "abortion_access"))),
    ];
    let (taught, dying, faith) = (mothers(f, r), under5(f), devout(c));
    let first = *c.society.folk.start.entry("taught".into()).or_insert(taught);
    let f = &mut c.society.folk;
    f.planned = (f.planned + r.planned_pace / 12.0 * (r.planned_full - f.planned).max(0.0) * access).clamp(0.0, 0.95);
    let f_level = (f.children - r.floor).max(r.least);
    f.children = (f.children + drift(f, r, taught, dying, faith) / 12.0).max(0.5);
    f.late += later(f, r) / 12.0;
    f.family += (paid - f.family) / r.family_memory;
    f.period = f.children * why.iter().map(|x| x.1).sum::<f64>().exp().clamp(r.birth_bound[0], r.birth_bound[1]);
    let bear = f.period / f.children;
    let mut parts: Vec<(String, f64)> = why.iter().map(|x| (format!("why.births.{}", x.0), x.1 * f.period)).collect();
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    f.why = why.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    c.why.levels("births_per_woman", parts.iter().map(|x| (x.0.as_str(), x.1)));
    c.why.add("births_per_woman", "why.births.schooling", None, r.wish[2] * (taught - first) / 60.0 * (f_level) * bear);
}

pub fn live(f: &mut Folk, born: f64, harm: f64, passed: f64, _: &FolkRules) {
    for s in 0..2 {
        let rate: Vec<f64> = (0..COHORTS).map(|k| Folk::age(k, passed).iter().map(|(a, x)| f.now[s].get(*a).copied().unwrap_or(0.0) * x).sum::<f64>() * harm / 12.0).collect();
        for (n, d) in (if s == 0 { &mut f.men } else { &mut f.women }).iter_mut().zip(rate) { *n *= 1.0 - d.min(1.0); }
    }
    let boys = f.sons / (100.0 + f.sons);
    f.men[0] += born * boys;
    f.women[0] += born * (1.0 - boys);
}

pub fn forecast(c: &Country, r: &FolkRules, years: usize) -> Vec<Value> {
    let mut f = c.society.folk.clone();
    if !f.ready() { return vec![]; }
    let pace: f64 = r.field / (r.field + r.finds);
    let net = c.society.migration;
    let faith = devout(c);
    let weight: f64 = r.movers.iter().sum();
    let mut out = vec![];
    let year = f.year;
    for y in 0..=years {
        let bands = f.bands(1.0);
        let total = f.total();
        let part = |lo: usize, hi: usize| bands[lo..hi].iter().map(|x| x[0] + x[1]).sum::<f64>();
        if y % 5 == 0 { out.push(json!({"year": year + y as i32, "people": total, "children": part(0, 3), "working": part(3, 13), "old": part(13, AGE_BANDS), "median": f.median(1.0), "fertility": f.period, "life": mortality::expected(&f.now, f.sons), "pyramid": bands})); }
        let (taught, dying) = (mothers(&f, r), under5(&f));
        let change = drift(&f, r, taught, dying, faith);
        let k = f.period / f.children.max(1e-9);
        f.children = (f.children + change).max(0.5);
        f.late += later(&f, r);
        f.period = f.children * k;
        f.planned += r.planned_pace * (r.planned_full - f.planned).max(0.0);
        for s in 0..2 { for (a, x) in f.now[s].iter_mut().enumerate() { let low = f.dying[s][a].min(r.reach * f.best[s][a]) / f.dying[s][a].max(1e-9); *x *= (-(low * r.pace[a] * pace + (1.0 - low) * r.spread[a])).exp(); } }
        f.turn();
        f.schooled[18] = f.girls;
        let born = births(&f, c.society.birth_k, 0.5).iter().sum::<f64>();
        live_year(&mut f, born);
        for b in 0..AGE_BANDS { let n = net * r.movers[b] / weight / 10.0; let span = if b + 1 < AGE_BANDS { 5 * b + 1..5 * b + 6 } else { 81..86 }; for k in span { f.men[k] = (f.men[k] + n).max(0.0); f.women[k] = (f.women[k] + n).max(0.0); } }
    }
    out
}
fn live_year(f: &mut Folk, born: f64) {
    let boys = f.sons / (100.0 + f.sons);
    f.men[0] = born * boys;
    f.women[0] = born * (1.0 - boys);
    for s in 0..2 {
        let rate: Vec<f64> = (0..COHORTS).map(|k| Folk::age(k, 0.5).iter().map(|(a, x)| f.now[s][*a] * x).sum::<f64>() * if k == 0 { 0.5 } else { 1.0 }).collect();
        for (n, d) in (if s == 0 { &mut f.men } else { &mut f.women }).iter_mut().zip(rate) { *n *= (-d).exp(); }
    }
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country) -> Value {
    let f = &c.society.folk;
    let r = folk_rules(ctx.data);
    let passed = f.passed(w.date);
    let mut ages = [[0.0; 3]; AGE_BANDS];
    for r in &c.regions { for (i, a) in r.pop.ages.iter().enumerate() { for e in 0..3 { ages[i][e] += a[e]; } } }
    let body = &c.society.ills.body;
    let sum = |g: fn(&Region) -> f64| c.regions.iter().map(g).sum::<f64>();
    let of = |lo, hi| f.aged(lo, hi, passed);
    let both = |lo, hi| of(lo, hi).iter().sum::<f64>();
    let mut from: Vec<&Kin> = f.kin.iter().filter(|k| k.people > 0.0).collect();
    from.sort_by(|a, b| b.people.total_cmp(&a.people));
    let mut to: Vec<(CountryId, &Kin)> = w.countries.iter().filter(|x| x.id != c.id).flat_map(|x| x.society.folk.kin.iter().filter(|k| k.from == c.id && k.people > 0.0).map(move |k| (x.id, k))).collect();
    to.sort_by(|a, b| b.1.people.total_cmp(&a.1.people));
    let row = |id: CountryId, k: &Kin| json!({"country": EntityRef::Country(id), "people": k.people, "came": k.came, "back": k.back});
    let new = &w.late().country(c.id).society;
    json!({"total": c.population(), "ages": ages, "births": sum(|r| r.pop.births_y), "deaths": sum(|r| r.pop.deaths_y), "migration": c.society.migration, "foreign_born": c.society.foreign_born,
        "pyramid": f.bands(passed), "fertility": f.period, "wished": f.children, "why_births": new.folk.why, "mothers_age": if f.ready() { age(f) } else { 0.0 }, "mothers_schooled": if f.ready() { mothers(f, r) } else { 0.0 }, "planned": f.planned, "under5": under5(f),
        "life": body.life, "life_men": life_of(f, 0), "life_women": life_of(f, 1), "median": f.median(passed), "burden_old": both(65, 200) / both(15, 65).max(1e-9), "burden_young": both(0, 15) / both(15, 65).max(1e-9), "school_age": both(6, 19), "army_age": of(18, 27)[0],
        "causes": CAUSES.iter().zip(body.dead).map(|(k, n)| json!({"cause": k, "dead": n})).collect::<Vec<_>>(), "came": new.folk.came, "left": new.folk.left,
        "from": from.iter().take(8).map(|k| row(k.from, k)).collect::<Vec<_>>(), "to": to.iter().take(8).map(|(id, k)| row(*id, k)).collect::<Vec<_>>(), "abroad": to.iter().map(|x| x.1.people).sum::<f64>(), "forecast": forecast(c, r, 50),
        "graduates": {"technical": new.graduates[0], "medical": new.graduates[1], "other": new.graduates[2], "vocational": new.graduates[3]}, "health": c.society.health, "education": c.society.education,
        "towns": crate::towns::overview(w.late().country(c.id)),
        "regions": c.regions.iter().map(|r| json!({"id": r.id, "population": r.pop.total(), "health": r.pop.health, "urban": r.pop.urban(), "slums": r.pop.slum})).collect::<Vec<_>>()})
}
pub(crate) fn life_of(f: &Folk, s: usize) -> f64 { if f.now[s].len() == LIFE_AGES { life_table(&std::array::from_fn(|a| f.now[s][a])) } else { 0.0 } }
