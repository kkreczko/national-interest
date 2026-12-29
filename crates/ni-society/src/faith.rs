use crate::{P, stat::{Stat, kin, km, stat}};
use ni_core::prelude::*;
use EntityRef as E;

const N: usize = SECULAR + 1;
const LADDER: [f64; 3] = [0.5, 0.64, 0.8];
const TOP: usize = 3;

pub fn flock(c: &Country) -> Flock {
    let (mut v, mut n) = ([0.0; N], 0.0);
    for r in &c.regions { let k = r.pop.total(); n += k; for (a, b) in v.iter_mut().zip(r.pop.faith.share) { *a += b * k; } }
    v.map(|x| x / f64::max(n, 1e-9))
}
pub fn influence(c: &Country, d: &GameData, h: &Church) -> f64 { let i = h.faith as usize; flock(c)[i] * practice(c).powf(0.7) * (0.4 + 0.6 * stat(d).faiths[i].hierarchy) * (0.5 + 0.5 * h.wealth) }
pub fn practice(c: &Country) -> f64 { weigh(c, |f| f.practice) }
pub fn weigh(c: &Country, f: impl Fn(&Creed) -> f64) -> f64 { c.regions.iter().map(|r| f(&r.pop.faith) * r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
pub fn main(v: &Flock) -> usize { (0..SECULAR).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(0) }
pub fn faith_name(f: usize) -> String { format!("#faith.{}", FAITHS[f]) }

fn origin(c: &Country, p: &P) -> FaithStart {
    FaithStart { education: c.society.education, farms: farms(c), rich: rich(c), state: p.get(c, "religion_state"), morals: morals(c, p), jobs: c.econ.m.unemployment, mood: c.society.mood, damage: weigh_damage(c), war: 0.0 }
}
fn farms(c: &Country) -> f64 { let n: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum(); c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() / n.max(1e-9) }
fn rich(c: &Country) -> f64 { (c.econ.m.gdp_real / c.population().max(1e-9)).max(1e-9).ln() }
fn morals(c: &Country, p: &P) -> f64 { -0.6 * p.get(c, "abortion_access") - 0.5 * p.get(c, "same_sex_rights") }

pub(crate) fn init(w: &mut World, d: &GameData, p: &P) {
    let st = stat(d);
    let v = d.extra("society/faith.json").unwrap_or_default();
    let (now, past) = (v["year"].as_f64().unwrap_or(2025.0), v["past_year"].as_f64().unwrap_or(2000.0));
    let back = ((now - w.date.year() as f64) / (now - past).max(1.0)).clamp(0.0, 1.0);
    let read = |x: &Value| -> Option<Flock> { let m = x["share"].as_object()?; let mut s = [0.0; N]; for (k, x) in m { s[faith_index(k)?] = x.as_f64()?; } let n: f64 = s.iter().sum(); (n > 0.0).then(|| s.map(|x| x / n)) };
    let known: Vec<Option<Flock>> = d.countries.iter().map(|c| read(&v["countries"][&c.iso3])).collect();
    let place: Vec<(f64, f64)> = w.countries.iter().map(|c| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat, r.lon))).collect();
    let fighting: Vec<bool> = w.slots().map(|c| w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)))).collect();
    let seed = w.seed;
    for c in &mut w.countries {
        let x = &v["countries"][&c.iso3];
        let guess = known[c.id.i()].is_none();
        let base = known[c.id.i()].unwrap_or_else(|| {
            let mut near: Vec<(f64, usize)> = (0..known.len()).filter(|i| known[*i].is_some()).map(|i| (km(place[i], place[c.id.i()]), i)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut s = [0.0; N];
            for (far, i) in near.into_iter().take(4) { for (a, b) in s.iter_mut().zip(known[i].unwrap()) { *a += b / (far + 200.0); } }
            let n = s.iter().sum::<f64>();
            if n > 0.0 { s.map(|x| x / n) } else { std::array::from_fn(|i| f64::from(i == SECULAR)) }
        });
        let old_none = x["past"]["none"].as_f64().unwrap_or(base[SECULAR]);
        let (now_p, old_p) = (x["practice"].as_f64().unwrap_or(0.3), x["past"]["practice"].as_f64().or(x["practice"].as_f64()).unwrap_or(0.3));
        let (secular, devout) = (ratio(old_none, base[SECULAR], back), ratio(old_p, now_p, back));
        let many = c.regions.len() > 1;
        let tense = x["tension"].as_f64().unwrap_or(0.12);
        for r in &mut c.regions {
            let y = &v["regions"][&d.regions[r.id.i()].id];
            let own = read(y);
            let mut s = own.unwrap_or(base);
            let none = (s[SECULAR] * secular).clamp(0.0, 0.97);
            let k = (1.0 - none) / (1.0 - s[SECULAR]).max(1e-9);
            for f in &mut s[..SECULAR] { *f *= k; }
            s[SECULAR] = none;
            let n: f64 = s.iter().sum();
            let s = s.map(|x| x / n.max(1e-9));
            let pr = (y["practice"].as_f64().unwrap_or(now_p) * devout).clamp(0.01, 0.97);
            let t = y["tension"].as_f64().unwrap_or(tense).clamp(0.0, 1.0);
            let limit = -(1.0 - Rng::derive(seed, 0, "faith.heat", r.id.0 as u64).f()).ln();
            r.pop.faith = Creed { share: s, start: s, practice: pr, practice0: pr, tension: t, tension0: t, damage0: r.damage, limit, stage: stage(t, 0), estimated: guess || own.is_none() && many, ..Default::default() };
        }
        start(c, p, st);
        c.society.faith.limit = -(1.0 - Rng::derive(seed, 0, "faith.attack", c.id.0 as u64).f()).ln();
    }
    for (c, at_war) in w.countries.iter_mut().zip(fighting) { c.society.faith.origin.war = f64::from(at_war); }
    let kins = kinship(w, st);
    for (c, k) in w.countries.iter_mut().zip(kins) { c.society.faith.kin = k; c.society.faith.kin0 = k; }
}
fn ratio(old: f64, now: f64, back: f64) -> f64 { if now <= 0.0 { 1.0 } else { 1.0 + (old / now - 1.0) * back } }

pub(crate) fn renew(c: &mut Country, d: &GameData, p: &P) { start(c, p, stat(d)); }
fn start(c: &mut Country, p: &P, st: &Stat) {
    let all = flock(c);
    let (press, _) = pressure(c, p, st, &all);
    let lead = main(&all);
    let rs = p.get(c, "religion_state");
    let mut f = Faith { ready: true, origin: origin(c, p), pressure: press, pressure0: press, sectarian: sectarian(c), ..Default::default() };
    f.sectarian0 = f.sectarian;
    f.zeal0 = zeal_target(c, &all, &f, p, false);
    f.zeal = f.zeal0;
    let mut order: Vec<usize> = (0..SECULAR).filter(|i| all[*i] > 0.03).collect();
    order.sort_by(|a, b| all[*b].total_cmp(&all[*a]));
    order.truncate(TOP);
    f.churches = order.into_iter().map(|i| { let s = if i == lead { 0.2 + 0.35 * rs } else { 0.1 - 0.5 * press[i].max(0.0) }; Church { faith: i as u8, leader: None, wealth: 1.0, stance: s, stance0: s, captured: 0.0, funding: 0.0, talks: 0.0, stirred: None } }).collect();
    c.society.faith = f;
}

pub fn hours(c: &Country) -> f64 {
    c.measures.iter().rev().find_map(|m| match &m.op { LawOp::Limit { matter, min, max, on: true, .. } if matter == "humanities_hours" => min.or(*max), _ => None }).unwrap_or(1.0).clamp(0.0, 6.0)
}
fn pressure(c: &Country, p: &P, st: &Stat, all: &Flock) -> (Flock, [Option<CauseId>; N]) {
    let lead = main(all);
    let (rs, mr) = (p.get(c, "religion_state"), p.get(c, "minority_rights"));
    let mut free = [1.0; N];
    let mut why: [(f64, Option<CauseId>); N] = [(0.0, None); N];
    let mut hit = |i: usize, x: f64, cause: Option<CauseId>| { free[i] *= 1.0 - x.clamp(0.0, 0.95); if x > why[i].0 { why[i] = (x, cause); } };
    for m in &c.measures {
        match &m.op {
            LawOp::Ban { subject, on: true, penalty, enforcement, .. } => {
                let k = (0.4 + 0.6 * enforcement) * (0.6 + 0.4 * penalty.weight() / 0.75).min(1.1);
                if subject == "religion_school" { hit(lead, st.school * k, Some(m.cause)); }
                for (i, x) in st.laws.get(subject).into_iter().flatten() { hit(*i, x * k, Some(m.cause)); }
            }
            LawOp::Levy { base, rate, amount, .. } if base == "churches" => for i in 0..SECULAR { hit(i, 0.08 + (0.3 * rate).min(0.15) + if *amount > 0.0 { 0.03 } else { 0.0 }, Some(m.cause)); },
            _ => {}
        }
    }
    let school = hours(c) - 1.0;
    let f = &c.society.faith;
    let mut out = [0.0; N];
    for i in 0..N {
        let harsh = 1.0 - free[i] * (1.0 - 0.5 * f.crackdown[i]) * (1.0 - 0.3 * f.curb[i]);
        let rank = if i == lead { -0.2 * rs - 0.03 * school } else if i == SECULAR { 0.22 * rs + 0.05 * school.max(0.0) } else { (1.0 - mr) * (0.12 + 0.3 * rs) + 0.04 * school.max(0.0) * (0.5 + rs) };
        out[i] = (harsh + rank * (1.0 - harsh.max(0.0))).clamp(-0.5, 1.0);
    }
    (out, why.map(|x| x.1))
}
fn devotion(i: usize, lead: usize, practice: f64) -> f64 { if i == SECULAR { 0.45 } else if i == lead { 0.25 + 0.75 * practice } else { 0.45 + 0.5 * practice } }
fn sectarian(c: &Country) -> f64 { weigh(c, |f| f.tension * f.tension).sqrt() }

fn zeal_target(c: &Country, all: &Flock, f: &Faith, p: &P, live: bool) -> Flock {
    if !live { return std::array::from_fn(|i| if i == SECULAR || all[i] < 0.002 { 0.0 } else { 0.03 + 0.28 * f.sectarian }); }
    let jobs = (c.econ.m.unemployment - f.origin.jobs).clamp(-0.05, 0.25);
    let damage = (weigh_damage(c) - f.origin.damage).max(0.0);
    std::array::from_fn(|i| {
        if i == SECULAR || all[i] < 0.002 { return 0.0; }
        let push = (f.pressure[i] - f.pressure0[i]).max(0.0);
        let paid = f.sponsors.iter().filter(|s| s.faith as usize == i).map(|s| s.monthly * 12.0 / c.econ.m.gdp.max(1e-9)).sum::<f64>();
        let order = 0.5 * p.get(c, "police_powers") + 0.5 * p.get(c, "surveillance");
        let talk = f.churches.iter().find(|x| x.faith as usize == i).map_or(0.0, |x| 0.12 * x.talks);
        let raise = 0.4 * push + 0.35 * f.grievance[i] + 0.5 * jobs + 0.3 * damage + 0.3 * (-(f.kin - f.kin0)).max(0.0) + (0.35 * (paid / 0.0004).sqrt()).min(0.4);
        (f.zeal0[i] + raise * (1.15 - 0.4 * order) - 0.25 * f.crackdown[i] * (1.0 - f.grievance[i]) - talk).clamp(0.0, 1.0)
    })
}
fn weigh_damage(c: &Country) -> f64 { c.regions.iter().map(|r| r.damage * r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
fn stage(t: f64, old: u8) -> u8 { (0..3).filter(|i| t >= LADDER[*i as usize] - if *i < old { 0.06 } else { 0.0 }).count() as u8 }

pub fn mood(c: &Country, r: &Region) -> [f64; 3] {
    let f = &c.society.faith;
    let x = &r.pop.faith;
    let lead = main(&x.share);
    let believers: f64 = (0..N).map(|i| { let d = f.pressure[i] - f.pressure0[i]; -x.share[i] * devotion(i, lead, x.practice) * if d > 0.0 { 0.38 * d } else { 0.22 * d } }).sum();
    let pulpit: f64 = f.churches.iter().map(|h| x.share[h.faith as usize] * x.practice * (0.5 + 0.5 * h.wealth) * (h.stance - h.stance0) * 0.22).sum();
    [believers.clamp(-0.3, 0.12), pulpit.clamp(-0.15, 0.1), (f.kin - f.kin0).clamp(-0.12, 0.08)]
}

fn told(f: &mut Faith, key: &str, now: Date, months: i32) -> bool {
    if f.told.get(key).is_some_and(|d| now.months_since(*d) < months) { return false; }
    f.told.insert(key.into(), now);
    true
}

pub(crate) fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date, war: bool, rumour: f64) -> Vec<Event> {
    let st = stat(ctx.data);
    let mut out = vec![];
    let all = flock(c);
    let lead = main(&all);
    let id = c.id;
    let me = E::Country(id);
    if !c.society.faith.ready { return out; }
    let (press, why) = pressure(c, p, st, &all);
    let zeal = { let mut f = std::mem::take(&mut c.society.faith); f.pressure = press; let z = zeal_target(c, &all, &f, p, true); c.society.faith = f; z };
    let base = c.society.faith.origin;
    let (edu, farm, wealth) = (c.society.education - base.education, farms(c) - base.farms, rich(c) - base.rich);
    let (rs, gloom) = (p.get(c, "religion_state") - base.state, (base.mood - c.society.mood).max(0.0));
    let (school, learned) = (hours(c) - 1.0, c.society.education);
    let fight = (f64::from(war) - base.war).max(0.0);
    let gdp = c.econ.m.gdp;
    let f = &mut c.society.faith;
    f.sponsors.retain(|s| s.until > now);
    for i in 0..N {
        let push = (press[i] - f.pressure0[i]).max(0.0);
        f.grievance[i] += (push - f.grievance[i]) / if push > f.grievance[i] { 14.0 } else { 90.0 };
        f.zeal[i] += (zeal[i] - f.zeal[i]) / if zeal[i] > f.zeal[i] { 16.0 } else { 40.0 };
        f.crackdown[i] = if f.crackdown[i] < 0.01 { 0.0 } else { f.crackdown[i] * 0.96 };
        f.curb[i] = if f.curb[i] < 0.01 { 0.0 } else { f.curb[i] * 0.985 };
    }
    let f = &c.society.faith;
    let (grief, fervour, feud) = (f.grievance, f.zeal, f.feud);
    let (zeal0, jobs) = (f.zeal0, (c.econ.m.unemployment - base.jobs).clamp(0.0, 0.25));
    let police = p.get(c, "police_powers");
    let mut waves: [Vec<RegionId>; 3] = Default::default();
    let full = c.full();
    let before = c.unrest();
    for r in &mut c.regions {
        let damage = (r.damage - r.pop.faith.damage0).max(0.0);
        let people = r.pop.total();
        let x = &mut r.pop.faith;
        let hurt = (0..SECULAR).map(|i| x.share[i] * (press[i] - c.society.faith.pressure0[i]).max(0.0)).sum::<f64>();
        let want = x.practice0 * (-0.55 * edu + 1.1 * farm - 0.16 * wealth).clamp(-0.6, 0.3).exp() * (1.0 + 0.25 * rs + 0.03 * school.clamp(-1.0, 4.0)) * (1.0 - 0.45 * hurt) + 0.1 * damage + 0.04 * fight + 0.08 * gloom;
        x.practice += (want.clamp(0.01, 0.98) - x.practice) / 170.0;
        x.practice0 *= 1.0 - 0.0035 / 12.0 * learned;
        let local = main(&x.share);
        let drift = (0.011 / 12.0 * (0.5 - x.practice).max(0.0) * learned * (1.0 - x.share[SECULAR]) * (1.0 - 0.5 * rs.max(0.0))).max(0.0);
        let back = 0.004 / 12.0 * (x.practice - 0.6).max(0.0) * x.share[SECULAR];
        let mut moved = 0.0;
        for i in 0..SECULAR {
            let gone = x.share[i] * (drift + 0.014 / 12.0 * (press[i] - 0.3).max(0.0));
            x.share[i] -= gone;
            moved += gone;
        }
        x.share[SECULAR] += moved - back;
        x.share[local] += back;
        let anger = (0..N).map(|i| (x.share[i] * 5.0).min(1.0) * (0.38 * (press[i] - c.society.faith.pressure0[i]).max(0.0) + 0.3 * grief[i] + 0.45 * (fervour[i] - zeal0[i]).max(0.0))).sum::<f64>().min(0.6);
        let blocs = 1.0 - x.share[..SECULAR].iter().map(|s| s * s).sum::<f64>() - x.share[SECULAR].powi(2);
        let target = (x.tension0 + anger + (0.7 * jobs + 0.3 * damage + feud) * blocs + rumour * (0.3 + blocs) - 0.3 * x.calm).clamp(0.0, 1.0);
        x.tension += (target - x.tension) / if target > x.tension { 11.0 } else { 34.0 };
        x.calm = if x.calm < 0.01 { 0.0 } else { x.calm * 0.965 };
        x.fled *= 11.0 / 12.0;
        let next = stage(x.tension, x.stage);
        if next > x.stage && next > 0 { waves[next as usize - 1].push(r.id); }
        x.stage = next;
        let over = (x.tension - x.tension0).max(0.0);
        let hot = (x.tension - LADDER[1]).max(0.0).min(over);
        if hot > 0.0 { r.unrest = r.unrest.max((0.3 + 0.5 * hot).min(0.49)); }
        x.built += 0.5 * (x.tension - 0.42).max(0.0).powi(2) + 0.1 * over * (x.tension > LADDER[0]) as u8 as f64;
        if x.built > x.limit {
            let mut rng = ctx.rng("faith.clash", r.id.0 as u64);
            x.built = 0.0;
            x.limit = -(1.0 - rng.f()).ln();
            let dead = (people / 4000.0).clamp(0.2, 4.0) * (rng.normal() * 0.8).exp() * 14.0 * (x.tension - 0.35).max(0.05) * (1.2 - 0.6 * police);
            let dead = dead.round();
            for g in &mut r.groups { g.fear = (g.fear + 0.02).min(1.0); g.shock = (g.shock - 0.015).max(-0.6); g.radicalism = (g.radicalism + 0.01).min(1.0); }
            r.unrest = r.unrest.max((r.unrest + 0.08).min(0.5));
            c.society.faith.victims += dead;
            if full || dead >= 15.0 {
                let mut e = Event::new("faith.clash", 30.0 + dead.sqrt() * 2.5).country(id).region(r.id).entity(E::Region(r.id)).args(args! {"region" => E::Region(r.id), "country" => me, "dead" => dead});
                e.cause = (0..N).max_by(|a, b| press[*a].total_cmp(&press[*b])).and_then(|i| why[i]);
                out.push(e);
            }
        }
    }
    c.blame_unrest("why.unrest.faith", before, (0..N).max_by(|a, b| press[*a].total_cmp(&press[*b])).and_then(|i| why[i]));
    for (k, v) in waves.iter().enumerate() {
        let Some(r) = v.first() else { continue };
        let key = ["faith.incidents", "faith.riots", "faith.violence"][k];
        if !full && k == 0 || !told(&mut c.society.faith, key, now, 6) { continue; }
        let mut e = Event::new(key, [30.0, 54.0, 74.0][k]).country(id).region(*r).args(args! {"region" => E::Region(*r), "country" => me, "n" => v.len()});
        for r in v { e = e.entity(E::Region(*r)); }
        e.cause = (0..N).max_by(|a, b| press[*a].total_cmp(&press[*b])).and_then(|i| why[i]);
        out.push(e);
    }
    c.society.faith.sectarian = sectarian(c);
    let f = &c.society.faith;
    if f.sectarian > 0.62 && f.sectarian > f.sectarian0 + 0.12 && told(&mut c.society.faith, "faith.brink", now, 24) {
        let r = c.regions.iter().max_by(|a, b| a.pop.faith.tension.total_cmp(&b.pop.faith.tension)).unwrap().id;
        out.push(Event::new("faith.brink", 82.0).country(id).region(r).entity(me).args(args! {"country" => me, "region" => E::Region(r)}));
    }
    attack(c, ctx, &all, &mut out);
    churches(c, ctx, p, &press, lead, now, gdp, &mut out);
    out
}

fn attack(c: &mut Country, ctx: &Ctx, all: &Flock, out: &mut Vec<Event>) {
    let people = c.population();
    let f = &mut c.society.faith;
    let risk: Flock = std::array::from_fn(|i| 15.0 * (f.zeal[i] - 0.6 * f.zeal0[i] - 0.05).max(0.0).powi(2) * (all[i] * people / 20_000.0).sqrt().min(1.0));
    f.built += risk.iter().sum::<f64>().min(0.45);
    if f.built < f.limit { return; }
    let mut rng = ctx.rng("faith.attack", c.id.0 as u64);
    f.built = 0.0;
    f.limit = -(1.0 - rng.f()).ln();
    let i = rng.weighted(&risk).unwrap_or(0);
    let dead = ((rng.normal() * 1.1 + 1.0).exp() * (0.7 + 2.0 * f.zeal[i])).min(400.0).round();
    f.attacks += 1;
    f.victims += dead;
    let paid = f.sponsors.iter().find(|s| s.faith as usize == i).map(|s| s.cause);
    let weights: Vec<f64> = c.regions.iter().map(|r| r.pop.total() * r.pop.faith.share[i] * (0.1 + r.pop.faith.tension)).collect();
    let Some(k) = rng.weighted(&weights) else { return };
    for r in &mut c.regions { for g in &mut r.groups { g.fear = (g.fear + 0.004 * dead.sqrt()).min(1.0); g.views[2] = (g.views[2] + 0.002 * dead.sqrt()).min(1.0); } }
    let r = &mut c.regions[k];
    r.pop.faith.built += 0.1 + 0.02 * dead.sqrt();
    for g in &mut r.groups { g.shock = (g.shock - 0.01 * dead.sqrt()).max(-0.6); }
    let (rid, id) = (r.id, c.id);
    if !c.full() && dead < 25.0 { return; }
    let mut e = Event::new("faith.attack", 40.0 + 4.0 * dead.sqrt()).country(id).region(rid).entity(E::Region(rid)).args(args! {"country" => E::Country(id), "region" => E::Region(rid), "dead" => dead});
    e.cause = paid;
    out.push(e);
}

fn churches(c: &mut Country, ctx: &Ctx, p: &P, press: &Flock, lead: usize, now: Date, gdp: f64, out: &mut Vec<Event>) {
    let st = stat(ctx.data);
    let (rs, moral) = (p.get(c, "religion_state") - c.society.faith.origin.state, morals(c, p) - c.society.faith.origin.morals);
    let levy = c.measures.iter().any(|m| matches!(&m.op, LawOp::Levy { base, .. } if base == "churches"));
    let mut list = std::mem::take(&mut c.society.faith.churches);
    let all = flock(c);
    let devout = practice(c);
    let (pressure0, crackdown) = (c.society.faith.pressure0, c.society.faith.crackdown);
    let id = c.id;
    let mut spent = 0.0;
    for h in &mut list {
        let i = h.faith as usize;
        if h.funding > 0.0 { spent += h.funding * gdp / 12.0; h.captured += (h.funding / 0.002).min(1.0) * (0.5 - h.captured).max(0.0) / 40.0; }
        h.captured = (h.captured * 0.997).clamp(0.0, 1.0);
        h.talks *= 0.95;
        let wealth = 1.0 + (h.funding * 220.0).min(0.6) - if levy { 0.2 } else { 0.0 } - 0.5 * crackdown[i] - 0.6 * (press[i] - pressure0[i]).max(0.0);
        h.wealth += (wealth.max(0.1) - h.wealth) / 30.0;
        let heard = if i == lead { 0.8 * rs } else { -0.3 * rs };
        let target = h.stance0 + 0.9 * moral * st.faiths[i].zeal + heard - 1.2 * (press[i] - pressure0[i]) + 0.5 * h.captured + (h.funding * 200.0).min(0.35) + 0.3 * h.talks;
        h.stance += (target.clamp(-1.0, 1.0) - h.stance) / 7.0;
        let reach = all[i] * devout.powf(0.7) * (0.4 + 0.6 * st.faiths[i].hierarchy) * (0.5 + 0.5 * h.wealth);
        let quiet = h.stirred.is_none_or(|d| now.months_since(d) >= 10);
        if h.stance < -0.3 && h.stance < h.stance0 - 0.25 && reach > 0.03 && quiet && c.full() {
            h.stirred = Some(now);
            let before = c.unrest();
            for r in &mut c.regions {
                let k = (r.pop.faith.share[i] * r.pop.faith.practice * 2.0).min(1.0) * -h.stance;
                r.unrest = r.unrest.max((r.unrest + 0.12 * k).min(0.6));
                for g in &mut r.groups { g.shock = (g.shock - 0.05 * k).max(-0.6); g.radicalism = (g.radicalism + 0.01 * k).min(1.0); }
            }
            c.blame_unrest("why.unrest.believers", before, None);
            let who = h.leader.map_or(E::Country(id), E::Person);
            let crowd = (c.population() * all[i] * devout * 0.012 * -h.stance).round();
            out.push(Event::new(if h.leader.is_some() { "faith.clergy_protest" } else { "faith.believers_protest" }, 42.0 + 30.0 * reach.min(0.5)).country(id).entity(who).args(args! {"country" => E::Country(id), "person" => who, "faith" => faith_name(i), "crowd" => crowd}));
        }
    }
    c.society.faith.churches = list;
    if spent > 0.0 {
        let paid = crate::unrest::pay_media(c, spent);
        c.econ.x.enter("churches", -paid, Flow::Program);
    }
}

pub fn leaders(w: &mut World) {
    let mut clergy: Vec<Vec<(f64, PersonId)>> = vec![vec![]; w.countries.len()];
    for p in &w.people { if p.roles.first() == Some(&Role::Cleric) && p.active() { clergy[p.country.i()].push((p.influence, p.id)); } }
    for c in &mut w.countries {
        let v = &mut clergy[c.id.i()];
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let list = &mut c.society.faith.churches;
        for h in list.iter_mut() { if h.leader.is_some_and(|l| !v.iter().any(|x| x.1 == l)) { h.leader = None; } }
        for k in 0..list.len() { if list[k].leader.is_none() { list[k].leader = v.iter().map(|x| x.1).find(|p| list.iter().all(|h| h.leader != Some(*p))); } }
    }
}

fn sides(w: &World) -> Vec<(CountryId, CountryId, bool)> {
    w.wars.iter().filter(|x| x.until.is_none()).filter_map(|x| Some((*x.attackers.first()?, *x.defenders.first()?, x.since > w.settings.start))).collect()
}
fn kinship(w: &World, st: &Stat) -> Vec<f64> {
    let wars = sides(w);
    if wars.is_empty() { return vec![0.0; w.countries.len()]; }
    let all: Vec<Flock> = w.countries.iter().map(flock).collect();
    w.countries.iter().map(|c| {
        let devout = practice(c);
        wars.iter().map(|(a, b, _)| {
            let (x, y) = (kin(&all[c.id.i()], &all[a.i()], st), kin(&all[c.id.i()], &all[b.i()], st));
            if c.id == *a { return -0.09 * devout * (y - 0.35).max(0.0); }
            if c.id == *b { return -0.05 * devout * (x - 0.35).max(0.0); }
            0.12 * devout * (y - x) * (w.diplomacy.score(c.id, *b) - w.diplomacy.score(c.id, *a)) / 200.0
        }).sum::<f64>().clamp(-0.15, 0.1)
    }).collect()
}

pub(crate) fn abroad(w: &mut World, d: &GameData, p: &P) {
    let st = stat(d);
    let kins = kinship(w, st);
    let wars = sides(w);
    let n = w.countries.len();
    let all: Vec<Flock> = w.countries.iter().map(flock).collect();
    let devout: Vec<f64> = w.countries.iter().map(practice).collect();
    let now = w.date;
    let homes: Vec<Vec<usize>> = (0..SECULAR).map(|i| (0..n).filter(|o| all[*o][i] > 0.45).collect()).collect();
    let mut shifts: Vec<(CountryId, CountryId, f64, f64)> = vec![];
    let mut events = vec![];
    for c in 0..n {
        let id = CountryId(c as u16);
        let f = &mut w.countries[c].society.faith;
        f.kin += (kins[c] - f.kin) / 6.0;
        let lead = main(&all[c]);
        f.feud = wars.iter().filter(|x| x.2).map(|(a, b, _)| { let (i, j) = (main(&all[a.i()]), main(&all[b.i()])); if i != j { 0.35 * (all[c][i].min(all[c][j]) * 6.0).min(1.0) } else { 0.0 } }).fold(0.0, f64::max);
        for (a, b, fresh) in &wars {
            if !fresh || c == a.i() || c == b.i() { continue; }
            let k = kin(&all[c], &all[b.i()], st) - kin(&all[c], &all[a.i()], st);
            if k.abs() > 0.2 && devout[c] > 0.15 {
                let (foe, friend) = if k > 0.0 { (*a, *b) } else { (*b, *a) };
                shifts.push((id, foe, -0.5 * k.abs() * devout[c], -75.0));
                shifts.push((id, friend, 0.2 * k.abs() * devout[c], 60.0));
                if k > 0.45 && devout[c] > 0.3 && w.countries[c].full() && told(&mut w.countries[c].society.faith, &format!("kin.{}", b.0), now, 36) {
                    events.push(Event::new("faith.solidarity", 34.0).country(id).entity(E::Country(*b)).args(args! {"country" => E::Country(id), "victim" => E::Country(*b), "attacker" => E::Country(*a), "faith" => faith_name(lead)}));
                }
            }
        }
        let f = &w.countries[c].society.faith;
        for i in 0..SECULAR {
            let push = f.pressure[i] - f.pressure0[i];
            if push < 0.12 { continue; }
            for o in &homes[i] { if *o != c { shifts.push((id, CountryId(*o as u16), -1.1 * push * all[*o][i] * (0.3 + devout[*o]), 15.0 - 85.0 * push * (0.4 + 0.6 * devout[*o]))); } }
        }
    }
    for (a, b, by, stop) in shifts {
        let r = w.diplomacy.rel_mut(a, b);
        if by < 0.0 && r.score <= stop || by > 0.0 && r.score >= stop { continue; }
        r.score = (r.score + by).clamp(-100.0, 100.0);
        r.base = (r.base + by * 0.5).clamp(-100.0, 100.0);
    }
    for e in events { w.emit(e); }
    exodus(w, st, p, &all, folk_rules(d));
    expose(w, d);
}

fn exodus(w: &mut World, st: &Stat, p: &P, all: &[Flock], r: &FolkRules) {
    let place: Vec<(f64, f64)> = w.countries.iter().map(|c| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat, r.lon))).collect();
    let mut events = vec![];
    for c in 0..w.countries.len() {
        let id = CountryId(c as u16);
        for i in 0..N {
            let co = &mut w.countries[c];
            let born = co.regions.iter().map(|r| r.pop.births_y).sum::<f64>() / co.population().max(1e-9) / 12.0;
            let f = &mut co.society.faith;
            f.apart[i] *= 1.0 - born.min(1.0);
            let push = (f.pressure[i].max(0.0) - f.pressure0[i].max(0.0) - 0.1).max(0.0);
            let fear = if all[c][i] < 0.5 { (f.sectarian - f.sectarian0 - 0.1).max(0.0) } else { 0.0 };
            let rate = (0.075 * push + 0.05 * fear) / 12.0;
            let ready = r.faith_leave * (push + fear).min(1.0);
            if rate <= 1e-5 || all[c][i] <= 0.0 || f.apart[i] >= ready { continue; }
            let left = 1.0 - f.apart[i] / ready;
            let mut weight: Vec<(usize, f64)> = w.countries.iter().map(|o| (o.id.i(), if o.id == id { 0.0 } else { (0.03 + all[o.id.i()][i]) * (0.1 + p.get(o, "immigration")) * o.population().sqrt() / (1.0 + km(place[c], place[o.id.i()]) / 900.0).powi(2) * (1.0 - o.society.faith.pressure[i]).max(0.0) * w.borders.entry(o.id, id) })).collect();
            weight.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            weight.truncate(14);
            let sum: f64 = weight.iter().map(|x| x.1).sum();
            let open = weight.iter().map(|x| x.1 * crate::migrate::door(&w.countries[x.0], p, r)).sum::<f64>() / sum.max(1e-12) / ((r.door[0] + r.door[1]) * r.guard[0]);
            let rate = rate * left * open.clamp(0.0, 1.0);
            if rate <= 1e-7 { continue; }
            let want = rate * w.countries[c].regions.iter().map(|x| x.pop.faith.share[i] * x.pop.total()).sum::<f64>();
            let room: Vec<f64> = w.countries.iter().map(|o| crate::refuge::free(o, o.population(), &st.flight)).collect();
            let (share, turned) = crate::refuge::settle(&weight, &room, want);
            let rate = rate * (1.0 - turned / want.max(1e-12)).clamp(0.0, 1.0);
            if rate <= 1e-9 { continue; }
            let co = &mut w.countries[c];
            co.society.faith.apart[i] += rate;
            let mut pool = [[0.0; 3]; AGE_BANDS];
            for r in &mut co.regions {
                let x = &mut r.pop.faith;
                let k = rate * x.share[i];
                if k <= 0.0 { continue; }
                for (a, o) in r.pop.ages.iter_mut().zip(&mut pool) { for e in 0..3 { let m = a[e] * k; a[e] -= m; o[e] += m; } }
                x.share[i] -= k;
                x.share.iter_mut().for_each(|s| *s /= 1.0 - k);
                x.fled += k;
            }
            let gone: f64 = pool.iter().flatten().sum();
            co.society.migration -= gone;
            let taken: f64 = share.iter().sum();
            for (o, k) in weight.iter().zip(&share).map(|(x, s)| (CountryId(x.0 as u16), *s)).collect::<Vec<_>>() {
                let got = gone * k / taken.max(1e-12);
                if got < 1e-6 { continue; }
                let o = w.country_mut(o);
                o.society.migration += got;
                o.society.refuge.settled += got;
                o.society.refuge.year += got;
                let n = o.population().max(1e-9);
                for r in &mut o.regions {
                    let here = r.pop.total();
                    let add = got * here / n;
                    for (a, p) in r.pop.ages.iter_mut().zip(&pool) { for e in 0..3 { a[e] += p[e] / gone.max(1e-12) * add; } }
                    let x = &mut r.pop.faith.share;
                    x.iter_mut().for_each(|s| *s *= here / (here + add));
                    x[i] += add / (here + add);
                }
            }
            let co = &mut w.countries[c];
            let yearly = gone * 12.0;
            if yearly > 1.0 && yearly > 0.004 * all[c][i] * co.population() && told(&mut co.society.faith, &format!("exodus.{i}"), w.date, 30) {
                let cause = co.measures.iter().rev().find(|m| matches!(&m.op, LawOp::Ban { subject, on: true, .. } if st.laws.get(subject).is_some_and(|v| v.iter().any(|x| x.0 == i)))).map(|m| m.cause);
                let mut e = Event::new("faith.exodus", 46.0).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "faith" => faith_name(i), "people" => (yearly * 1000.0).round()});
                e.cause = cause;
                events.push(e);
            }
        }
    }
    for e in events { w.emit(e); }
}

fn expose(w: &mut World, d: &GameData) {
    let mut rng = Rng::derive(w.seed, w.date.0 as u64, "faith.expose", 0);
    let guard = d.policy("spend_intelligence");
    let (mut events, mut costs) = (vec![], vec![]);
    for c in &mut w.countries {
        let watch = (c.policies[guard.i()] / 0.002).sqrt().clamp(0.3, 2.0);
        for s in &mut c.society.faith.sponsors {
            costs.push((s.from, s.monthly, c.id));
            if s.known || !rng.chance(0.03 * watch) { continue; }
            s.known = true;
            s.until = s.until.min(w.date.plus(2));
            events.push((c.id, s.from, s.faith as usize, s.cause));
        }
    }
    let rates: Vec<f64> = w.countries.iter().map(|c| c.econ.m.fx.max(1e-6)).collect();
    for (from, monthly, to) in costs {
        let a = w.country_mut(from);
        let local = monthly / rates[to.i()] * rates[from.i()];
        let sent = a.econ.ledger.pay(a.econ.gov, a.econ.fx_dealer, local, Flow::Other);
        a.econ.x.enter("covert", -sent, Flow::Other);
        let there = sent / rates[from.i()] * rates[to.i()];
        let b = w.country_mut(to);
        let k = b.regions.iter().position(|r| r.id == b.capital).unwrap_or(0);
        if let Some(acc) = b.regions.get(k).and_then(|r| r.econ.small_acc) { b.econ.ledger.pay(b.econ.fx_dealer, acc, there, Flow::Other); }
    }
    for (c, from, i, cause) in events {
        let r = w.diplomacy.rel_mut(c, from);
        r.score = (r.score - 22.0).max(-100.0);
        r.base = (r.base - 10.0).max(-100.0);
        w.emit(Event::new("faith.sponsor_exposed", 62.0).country(c).country(from).entity(E::Country(from)).cause(cause).args(args! {"country" => E::Country(c), "from" => E::Country(from), "faith" => faith_name(i)}));
    }
}

fn pick(cmd: &Command) -> Result<usize, String> { faith_index(cmd.str("faith")?).filter(|i| *i != SECULAR).ok_or("unknown faith".into()) }
pub fn defs() -> Vec<ActionDef> {
    let faiths = || ParamKind::Choice { options: FAITHS[..SECULAR].iter().map(|x| x.to_string()).collect() };
    vec![
        action("society.clergy", "society", false, vec![param("faith", faiths()), param("method", ParamKind::Choice { options: ["dialogue", "fund", "control", "repress"].map(String::from).to_vec() }), optional("budget", ParamKind::Number { min: 0.0, max: 0.004, unit: "gdp".into() })]),
        action("society.sponsor", "foreign", true, vec![param("country", ParamKind::Country), param("faith", faiths()), param("budget", ParamKind::Number { min: 0.00001, max: 0.002, unit: "gdp".into() })]),
    ]
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let i = pick(cmd)?;
    let mut p = Preview::default();
    if cmd.action == "society.sponsor" {
        let to = target(ctx, cmd)?;
        if to == cmd.actor { return Err("radicals cannot be funded in our own country".into()); }
        if flock(w.country(to))[i] < 0.002 { return Err("this faith has no community there".into()); }
        let budget = cmd.num("budget")?.clamp(0.00001, 0.002);
        p.cost = Cost { capital: 0.0, money: budget * c.econ.m.gdp, covert: 6.0 };
        p.warnings.push("warn.sponsor".into());
        p.losers.push((E::Country(to), -0.5, "why.sponsor".into()));
        return Ok(p);
    }
    let h = c.society.faith.churches.iter().find(|h| h.faith as usize == i).ok_or("this faith has no strong hierarchy in this country")?;
    let all = flock(c)[i];
    let me = h.leader.map(E::Person);
    match cmd.str("method")? {
        "dialogue" => { p.cost.capital = 6.0; if let Some(m) = me { p.winners.push((m, 0.2, "why.clergy_dialogue".into())); } }
        "fund" => {
            let b = cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.004);
            p.cost = Cost { capital: 5.0, money: b * c.econ.m.gdp / 12.0, covert: 0.0 };
            if let Some(m) = me { p.winners.push((m, if b >= h.funding { 0.35 } else { -0.3 }, "why.clergy_money".into())); }
            if all < 0.5 && b > 0.0 { p.warnings.push("warn.clergy_fund".into()); }
        }
        "control" => { p.cost.capital = 14.0; p.warnings.push("warn.clergy_control".into()); if let Some(m) = me { p.losers.push((m, -0.4, "why.clergy_control".into())); } }
        "repress" => { p.cost.capital = 18.0; p.warnings.push("warn.clergy_repress".into()); if let Some(m) = me { p.losers.push((m, -0.8, "why.clergy_repress".into())); } }
        _ => return Err("unknown method".into()),
    }
    Ok(p)
}
fn target(ctx: &Ctx, cmd: &Command) -> Result<CountryId, String> {
    match cmd.entity("country") { Ok(E::Country(c)) => Ok(c), _ => ctx.data.find_country(cmd.str("country")?).ok_or("unknown country".into()) }
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let view = preview(w, ctx, cmd)?;
    let i = pick(cmd)?;
    let now = w.date;
    let name = faith_name(i);
    if cmd.action == "society.sponsor" {
        let to = target(ctx, cmd)?;
        let cause = w.cause(Some(cmd.actor), "cause.sponsor", args! {"country" => E::Country(to), "faith" => name.clone()}, true);
        let yearly = cmd.num("budget")?.clamp(0.00001, 0.002) * w.country(cmd.actor).econ.m.gdp;
        let monthly = yearly / 12.0 / w.country(cmd.actor).econ.m.fx.max(1e-6) * w.country(to).econ.m.fx.max(1e-6);
        let list = &mut w.country_mut(to).society.faith.sponsors;
        list.retain(|s| s.from != cmd.actor || s.faith as usize != i);
        list.push(Sponsor { from: cmd.actor, faith: i as u8, monthly, until: now.plus(12), known: false, cause });
        w.emit(Event::new("faith.sponsor", 30.0).country(cmd.actor).entity(E::Country(to)).cause(cause).secret(vec![cmd.actor]).args(args! {"country" => E::Country(to), "faith" => name}));
        return Ok(Outcome::ok("result.sponsor", cause));
    }
    let how = cmd.str("method")?.to_string();
    let cause = w.cause(Some(cmd.actor), &format!("cause.clergy_{how}"), args! {"faith" => name.clone()}, false);
    let budget = cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.004);
    let c = w.country_mut(cmd.actor);
    let f = &mut c.society.faith;
    let Some(h) = f.churches.iter_mut().find(|h| h.faith as usize == i) else { return Err("this faith has no strong hierarchy in this country".into()) };
    let leader = h.leader;
    match how.as_str() {
        "dialogue" => { h.talks = 1.0; h.stance = (h.stance + 0.1).min(1.0); for r in &mut c.regions { r.pop.faith.calm = (r.pop.faith.calm + 0.35 * (0.3 + r.pop.faith.share[i])).min(1.0); } }
        "fund" => { let before = h.funding; h.funding = budget; h.stance = (h.stance + if budget >= before { 0.08 } else { -0.12 }).clamp(-1.0, 1.0); }
        "control" => { h.captured = (h.captured + 0.35).min(1.0); f.curb[i] = (f.curb[i] + 0.6).min(1.0); }
        _ => { h.stance = (h.stance - 0.35).max(-1.0); h.wealth *= 0.8; f.crackdown[i] = (f.crackdown[i] + 0.6).min(1.0); }
    }
    if let Some(l) = leader { let m = view.winners.iter().chain(&view.losers).find(|x| x.0 == E::Person(l)).map_or(0.0, |x| x.1); w.impact(E::Person(l), m, 0.0, cause); }
    let weight = match how.as_str() { "repress" => 56.0, "control" => 44.0, _ => 26.0 };
    w.emit(Event::new(&format!("faith.clergy_{how}"), weight).country(cmd.actor).entity(leader.map_or(E::Country(cmd.actor), E::Person)).cause(cause).args(args! {"country" => E::Country(cmd.actor), "faith" => name}));
    Ok(Outcome::ok(&format!("result.clergy_{how}"), cause))
}

pub fn candidates(w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let mut out = vec![];
    if !c.full() { return out; }
    let make = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| Candidate { action: action.into(), params, key: key.into(), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    let f = &c.society.faith;
    let all = flock(c);
    let hard = !c.politics.regime.democratic();
    for h in &f.churches {
        let i = h.faith as usize;
        let sour = (h.stance0 - h.stance).max(0.0) * all[i];
        let fury = (f.zeal[i] - f.zeal0[i]).max(0.0) + (f.sectarian - f.sectarian0).max(0.0);
        if sour + fury < 0.12 { continue; }
        let a = || args! {"faith" => faith_name(i)};
        out.push(make("society.clergy", json!({"faith": FAITHS[i], "method": "dialogue"}), "option.clergy_dialogue", a(), &[("stability", 0.35 * sour + 0.5 * fury), ("survival", 0.2 * sour), ("security", 0.3 * fury)]));
        if hard { out.push(make("society.clergy", json!({"faith": FAITHS[i], "method": "control"}), "option.clergy_control", a(), &[("power", 0.3 * sour + 0.2 * fury), ("security", 0.3 * fury), ("ideology", -0.05)])); }
        if hard && fury > 0.2 { out.push(make("society.clergy", json!({"faith": FAITHS[i], "method": "repress"}), "option.clergy_repress", a(), &[("power", 0.3 * fury), ("security", 0.5 * fury), ("prestige", -0.15)])); }
        if sour > 0.1 && h.funding <= 0.0 { out.push(make("society.clergy", json!({"faith": FAITHS[i], "method": "fund", "budget": 0.0005}), "option.clergy_fund", a(), &[("survival", 0.25 * sour), ("wealth", -0.06), ("stability", 0.15 * sour)])); }
    }
    let state = c.policy(ctx.data.policy("religion_state"));
    if hard && state > 0.55 {
        let i = main(&all);
        for o in &w.countries {
            let bad = w.diplomacy.score(actor, o.id);
            if o.id == actor || bad > -45.0 || !o.full() || o.society.faith.sponsors.iter().any(|s| s.from == actor) { continue; }
            let s = flock(o)[i];
            if s < 0.02 { continue; }
            out.push(make("society.sponsor", json!({"country": E::Country(o.id), "faith": FAITHS[i], "budget": 0.0001}), "option.sponsor", args! {"country" => E::Country(o.id), "faith" => faith_name(i)}, &[("power", 0.16 * (-bad / 100.0) * (0.4 + s)), ("security", 0.05), ("prestige", -0.08), ("ideology", 0.1 * state)]));
        }
    }
    out
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country, v: Viewer) -> Value {
    let lang = &w.settings.lang;
    let st = stat(ctx.data);
    let f = &c.society.faith;
    let all = flock(c);
    let first: Flock = { let mut s = [0.0; N]; for r in &c.regions { for i in 0..N { s[i] += r.pop.faith.start[i] * r.pop.total() / c.population().max(1e-9); } } s };
    let text = |k: &str| ctx.data.text(lang, k).to_string();
    let own = v.sees(c.id);
    let kins = |i: usize| -> Vec<Value> {
        let mut near: Vec<(f64, CountryId)> = w.countries.iter().filter(|o| o.id != c.id).map(|o| (flock(o)[i] * o.population(), o.id)).filter(|x| flock(w.country(x.1))[i] > 0.4).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        near.into_iter().take(5).map(|x| json!({"country": E::Country(x.1), "name": w.name(ctx.data, E::Country(x.1), lang), "relation": w.diplomacy.score(c.id, x.1)})).collect()
    };
    let lead = main(&all);
    let faiths: Vec<Value> = (0..N).filter(|i| all[*i] > 0.0005).map(|i| json!({
        "id": FAITHS[i], "name": text(&format!("faith.{}", FAITHS[i])), "share": all[i], "start": first[i], "pressure": f.pressure[i], "pressure_start": f.pressure0[i], "grievance": f.grievance[i], "extremism": f.zeal[i], "main": i == lead,
        "kin": if f.pressure[i] - f.pressure0[i] > 0.1 && i != SECULAR { kins(i) } else { vec![] },
    })).collect();
    let churches: Vec<Value> = w.late().country(c.id).society.faith.churches.iter().map(|h| { let i = h.faith as usize; json!({
        "faith": FAITHS[i], "name": text(&format!("faith.{}", FAITHS[i])), "leader": h.leader.map(E::Person), "leader_name": h.leader.map(|l| w.person(l).called(lang)), "stance": h.stance, "stance_start": h.stance0, "wealth": h.wealth,
        "influence": influence(c, ctx.data, h), "captured": if own { json!(h.captured) } else { Value::Null }, "funding": h.funding, "budget": h.funding * c.econ.m.gdp,
    }) }).collect();
    let laws: Vec<Value> = c.measures.iter().filter(|m| match &m.op { LawOp::Ban { subject, on: true, .. } => st.laws.contains_key(subject), LawOp::Limit { matter, on: true, .. } => matter == "humanities_hours", LawOp::Levy { base, .. } => base == "churches", _ => false })
        .map(|m| { let (kind, id) = match &m.op { LawOp::Ban { subject, .. } => ("ban", subject), LawOp::Limit { matter, .. } => ("limit", matter), LawOp::Levy { base, .. } => ("levy", base), _ => unreachable!() }; json!({"kind": kind, "text": text(&format!("matter.{kind}.{id}")), "since": m.since, "cause": m.cause}) }).collect();
    let sponsors: Vec<Value> = f.sponsors.iter().filter(|s| s.known && own || v.sees(s.from)).map(|s| json!({"from": E::Country(s.from), "name": w.name(ctx.data, E::Country(s.from), lang), "faith": text(&format!("faith.{}", FAITHS[s.faith as usize])), "until": s.until})).collect();
    json!({"country": E::Country(c.id), "faiths": faiths, "practice": practice(c), "practice_start": weigh(c, |x| x.practice0), "tension": f.sectarian, "tension_start": f.sectarian0, "estimated": true, "churches": churches, "laws": laws, "sponsors": sponsors, "attacks": f.attacks, "victims": f.victims, "solidarity": f.kin - f.kin0,
        "role": c.policy(ctx.data.policy("religion_state")), "minority_rights": c.policy(ctx.data.policy("minority_rights")), "hours": hours(c),
        "regions": c.regions.iter().map(|r| { let x = &r.pop.faith; let mut top: Vec<usize> = (0..N).filter(|i| x.share[*i] > 0.015).collect(); top.sort_by(|a, b| x.share[*b].total_cmp(&x.share[*a])); json!({"id": r.id, "name": w.name(ctx.data, E::Region(r.id), lang), "practice": x.practice, "tension": x.tension, "tension_start": x.tension0, "stage": x.stage, "fled": x.fled, "estimated": x.estimated, "faiths": top.into_iter().take(5).map(|i| json!([FAITHS[i], x.share[i]])).collect::<Vec<_>>()}) }).collect::<Vec<_>>()})
}
