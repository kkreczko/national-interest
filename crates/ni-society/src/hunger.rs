use ni_core::prelude::*;
use EntityRef as E;

const SPREAD: f64 = 0.28;
const DEEP: f64 = 0.9;
const DEADLY: f64 = 3.3;
const FULL: f64 = 1.35;
const FAMILY: f64 = 0.5;
const COMMON: f64 = 0.75;
const STUDENT: usize = 7;
const SETTLE: i32 = 8;
const FRAIL: [f64; AGE_BANDS] = [3.0, 1.0, 0.8, 0.6, 0.6, 0.6, 0.6, 0.6, 0.6, 0.7, 0.8, 1.0, 1.4, 1.9, 2.4, 2.8, 3.0];

pub fn normal(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let tail = 0.3989423 * (-0.5 * z * z).exp() * t * (0.3193815 + t * (-0.3565638 + t * (1.781478 + t * (-1.821256 + t * 1.330274))));
    if z > 0.0 { 1.0 - tail } else { tail }
}
fn probit(x: f64) -> f64 { let (mut lo, mut hi) = (-6.0, 6.0); for _ in 0..50 { let mid = 0.5 * (lo + hi); if normal(mid) < x { lo = mid; } else { hi = mid; } } 0.5 * (lo + hi) }

fn found(c: &mut Country) {
    let (size, money) = crate::body::groups(c);
    let all: f64 = size.iter().sum::<f64>().max(1e-9);
    let earners = (0..10).filter(|k| *k != STUDENT).map(|k| size[k]).sum::<f64>().max(1e-9);
    let mean = (0..10).filter(|k| *k != STUDENT).map(|k| size[k] * money[k]).sum::<f64>() / earners;
    let lean: Vec<f64> = money.iter().enumerate().map(|(k, m)| if k != STUDENT && mean > 0.0 && *m > 0.0 { -0.3 * (m / mean).clamp(0.1, 8.0).ln() / SPREAD } else { 0.0 }).collect();
    let b = &mut c.society.ills.body;
    let share = b.fact("hunger").clamp(0.004, 0.75);
    let (mut lo, mut hi) = (-6.0, 6.0);
    for _ in 0..50 { let mid = 0.5 * (lo + hi); let x = (0..10).map(|k| size[k] * normal(mid + lean[k])).sum::<f64>() / all; if x < share { lo = mid; } else { hi = mid; } }
    if share <= 0.0 { lo = probit(0.004); }
    b.floor = lean.iter().map(|x| lo + x).collect();
    (b.lacking, b.lacking0) = (share, share);
}
fn toll(z: f64) -> f64 { 0.008 * normal(z - DEEP).powf(1.3) + 0.9 * normal(z - DEADLY) }

fn plates(r: &Region) -> Option<([f64; 10], f64)> {
    let own: [f64; 10] = std::array::from_fn(|k| if k != STUDENT && r.econ.fed0[k] > 1e-12 { (r.econ.fed[k] / r.econ.fed0[k]).min(FULL) } else { -1.0 });
    let (mut mean, mut n) = (0.0, 0.0);
    for (k, g) in r.groups.iter().enumerate().take(10) { if own[k] >= 0.0 { mean += g.size * own[k]; n += g.size; } }
    if n <= 0.0 { return None; }
    mean /= n;
    Some((own.map(|x| if x < 0.0 { mean } else { shared(x, mean) }), mean))
}
fn shared(x: f64, mean: f64) -> f64 { (x + (mean - x) * FAMILY).max(COMMON * mean) }
pub fn short(r: &Region) -> f64 { plates(r).map_or(0.0, |x| (1.0 - x.1).clamp(0.0, 1.0)) }
pub fn excess(c: &Country) -> f64 { let b = &c.society.ills.body; (b.lacking - b.lacking0).max(0.0) }

pub fn world_table(w: &World) -> f64 {
    let (mut full, mut all) = (0.0, 0.0);
    for c in &w.countries { let b = &c.society.ills.body; if b.eaten > 0.0 && b.fact("kcal") > 0.0 { full += c.population() * (b.eaten / b.fact("kcal")).min(1.05); all += c.population(); } }
    if all > 0.0 { ((full / all - 0.85) / 0.12).clamp(0.0, 1.0) } else { 1.0 }
}
pub struct Help { pub aid: f64 }

pub fn month(c: &mut Country, now: Date, sky: &ni_core::model::climate::Climate, help: &Help) -> Vec<Event> {
    let mut out = vec![];
    let grown = |r: RegionId| if sky.calm { 1.0 } else { let e = sky.effect(r); f64::from(e.crops * e.grain) };
    let settling = now.months_since(c.society.ills.body.since) < SETTLE;
    for r in &mut c.regions {
        let calm = settling && r.damage < 0.05 && grown(r.id) > 0.85;
        for k in 0..10 { if r.econ.fed[k] <= 0.0 { continue; } if r.econ.fed0[k] <= 0.0 { r.econ.fed0[k] = r.econ.fed[k]; } else if calm { r.econ.fed0[k] += (r.econ.fed[k] - r.econ.fed0[k]) * 0.35; } }
    }
    if c.regions.iter().all(|r| r.econ.fed0.iter().all(|x| *x <= 0.0)) { return out; }
    if c.society.ills.body.floor.len() < 10 { found(c); }
    let equal = 0.5 * c.society.ills.body.tool("food");
    let floor = c.society.ills.body.floor.clone();
    let away = (c.society.refuge.displaced / c.population().max(1e-9)).clamp(0.0, 1.0);
    let (mut lack, mut all, mut dead, mut fed) = ([0.0; 10], [0.0; 10], 0.0, 0.0);
    let mut killed = vec![0.0; AGE_BANDS];
    let mut sent = 0.0;
    for r in &mut c.regions {
        let Some((own, mean)) = plates(r) else { continue };
        let n: f64 = r.groups.iter().take(10).map(|g| g.size).sum::<f64>().max(1e-9);
        let mut rate = 0.0;
        let aid = 0.35 * help.aid * (1.0 - 0.5 * r.damage);
        for (k, g) in r.groups.iter().enumerate().take(10) {
            let share = (own[k] + (mean - own[k]) * equal).clamp(0.02, 4.0);
            let share = if k == GroupKind::Farmers.i() && r.econ.fed0[k] > 1e-12 { share.max((r.econ.own.fed / r.econ.fed0[k]).min(1.0) * (1.0 - r.damage)) } else { share };
            let field = if k == GroupKind::Farmers.i() && r.econ.fed0[k] > 1e-12 { (r.econ.own.fed / r.econ.fed0[k]).min(1.0) } else { 0.0 };
            let part = if field > 0.0 { away } else { 0.0 };
            for (size, share) in [(g.size * (1.0 - part), share), (g.size * part, shared(share - field, mean).min(share))] {
                if size <= 0.0 { continue; }
                let gift = aid * (0.95 - share).max(0.0);
                let share = share + gift;
                sent += gift * size;
                let z = floor[k] - share.ln() / SPREAD;
                lack[k] += size * normal(z);
                all[k] += size;
                fed += size * share;
                rate += size * (toll(z) - toll(floor[k])).max(0.0);
            }
        }
        rate /= n * 12.0;
        if rate < 1e-7 { continue; }
        let people = r.pop.total().max(1e-9);
        let base = r.pop.ages.iter().zip(FRAIL).map(|(a, f)| a.iter().sum::<f64>() * f).sum::<f64>() / people;
        for (i, a) in r.pop.ages.iter_mut().enumerate() { let k = (rate * FRAIL[i] / base.max(1e-9)).min(0.6); for x in a.iter_mut() { let d = *x * k; *x -= d; dead += d; killed[i] += d; } }
    }
    let people: f64 = all.iter().sum::<f64>().max(1e-9);
    let id = c.id;
    let full = c.full();
    let b = &mut c.society.ills.body;
    for k in 0..10 { b.hungry[k] = (lack[k] / all[k].max(1e-9) - normal(floor[k])).max(0.0); }
    b.lacking = lack.iter().sum::<f64>() / people;
    b.relief = sent / people;
    b.eaten = b.fact("kcal") * fed / people;
    if b.killed.len() == AGE_BANDS { for (k, d) in b.killed.iter_mut().zip(&killed) { *k += d; } }
    b.starved += dead - b.starved / 12.0;
    b.starved_all += dead;
    let yearly = dead * 12.0 / people;
    let args = |dead: f64, lack: f64| args! {"country" => E::Country(id), "dead" => (dead * 1000.0).round(), "people" => (lack * 1000.0).round()};
    if b.famine.is_none() && (yearly > 0.002 || full && yearly > 0.001) {
        b.famine = Some(now);
        out.push(Event::new("hunger.famine", 72.0).country(id).entity(E::Country(id)).args(args(b.starved, b.lacking * people)));
    } else if b.famine.is_some_and(|d| now.months_since(d) >= 6) && yearly < 0.0003 {
        b.famine = None;
        out.push(Event::new("hunger.over", 46.0).country(id).entity(E::Country(id)).args(args(b.starved_all, b.lacking * people)));
    } else if b.lacking > b.lacking0 + 0.08 && b.at("warned") + 24.0 < now.0 as f64 {
        b.start.insert("warned".into(), now.0 as f64);
        out.push(Event::new("hunger.shortage", if full { 50.0 } else { 38.0 }).country(id).entity(E::Country(id)).args(args(b.starved, b.lacking * people)));
    }
    out
}

pub fn feed(c: &mut Country) {
    let gdp = c.econ.m.gdp;
    let b = &c.society.ills.body;
    let extra = (b.tools[6] - b.tools0[6]) * crate::body::cost(6) * gdp / 12.0;
    if extra <= 1e-9 * gdp { return; }
    let gov = c.econ.gov;
    let weight = [0.5, 0.8, 0.7, 0.1, 0.0, 0.1, 0.0, 0.5, 1.0, 1.6];
    let sum: f64 = c.regions.iter().flat_map(|r| r.groups.iter().zip(weight)).map(|(g, w)| g.size * w).sum::<f64>().max(1e-9);
    let mut paid = 0.0;
    for r in &c.regions { for (g, w) in r.groups.iter().zip(weight) { if w > 0.0 { paid += c.econ.ledger.pay(gov, g.acc, extra * g.size * w / sum, Flow::SocialAid); } } }
    c.econ.x.enter("food_support", -paid, Flow::SocialAid);
}
