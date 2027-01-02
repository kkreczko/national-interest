use crate::{P, faith, ills, plague, stance};
use ni_core::prelude::*;
use std::collections::BTreeMap;

const LEAN: [Views; 10] = [[-0.2, 0.1, 0.05, 0.15], [-0.05, 0.35, 0.1, 0.2], [-0.15, -0.05, 0.0, 0.05], [0.1, -0.05, -0.05, -0.1], [0.05, -0.25, -0.2, -0.25], [-0.25, -0.05, 0.05, -0.05], [0.45, 0.05, -0.1, -0.05], [-0.2, -0.4, -0.3, -0.25], [-0.15, 0.3, 0.2, 0.1], [-0.35, 0.05, 0.1, 0.15]];
pub const BASE: f64 = 0.46;
const PACE: f64 = 0.12;
const FADE: f64 = 0.93;
#[derive(Clone)]
pub struct Hit { pub group: usize, pub value: f64, pub cause: CauseId, pub source: u64 }
pub fn source(w: &World, cause: CauseId) -> u64 {
    let Some(c) = w.causes.get(cause.i()) else { return cause.i() as u64 };
    let text = format!("{}{}", c.key, serde_json::to_string(&c.args).unwrap_or_default());
    text.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
const DRIVERS: [&str; 22] = ["why.income", "why.prices", "why.jobs", "why.views", "why.health_care", "why.schools", "why.crime", "why.war", "why.propaganda", "why.critical_press", "why.fatigue", "why.decisions", "why.institutions", "why.faith", "why.clergy", "why.kinship", "why.pandemic", "why.ills", "why.refugees", "why.narratives", "why.slums", "why.works"];

pub fn init(c: &mut Country, base: Views, policy: Views) {
    let mean = c.regions.iter().map(|r| r.pop.total()).sum::<f64>() / c.regions.iter().map(|r| r.area).sum::<f64>().max(1.0);
    for r in &mut c.regions {
        let city = ((r.pop.total() / r.area.max(1.0) / mean.max(1e-9)).max(0.02).ln() * 0.05).clamp(-0.12, 0.15);
        for (g, lean) in r.groups.iter_mut().zip(LEAN) {
            let local = g.views;
            g.roots = std::array::from_fn(|a| (base[a] + lean[a] + local[a] - city * [0.0, 1.0, 0.4, 0.8][a]).clamp(-0.95, 0.95));
            g.views = g.roots;
            g.approval = (BASE + 0.55 * (0.26 - view_distance(&g.views, &policy))).clamp(0.1, 0.9);
        }
    }
    c.politics.approval = average(c, |g| g.approval);
}
pub fn average(c: &Country, f: impl Fn(&Group) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in c.regions.iter().flat_map(|r| &r.groups) { s += f(g) * g.size; n += g.size; }
    s / f64::max(n, 1e-9)
}

pub fn month(c: &mut Country, ctx: &Ctx, p: &P, hits: &[Hit], sway: &Sway, war: bool, lift: f64) {
    let home = home_rules(ctx.data);
    let get = |k| p.get(c, k);
    let policy = stance(ctx.data, &c.policies);
    let m = &c.econ.m;
    let habit = |k: &str, now: f64| c.history.get(k).map_or(now, |h| { let t = &h[h.len().saturating_sub(36)..]; t.iter().map(|x| *x as f64).sum::<f64>() / t.len().max(1) as f64 });
    let (usual, usual_prices) = (habit("unemployment", m.unemployment), habit("inflation", m.inflation));
    let usual_crime = habit("crime", c.society.crime);
    let (inflation, unemployment) = (m.inflation, m.unemployment);
    let (health, education, crime) = (c.society.health, c.society.education, c.society.crime);
    let (press, state_media, propaganda, police, spying) = (get("press_freedom"), get("state_media"), get("propaganda"), get("police_powers"), get("surveillance"));
    let months = ctx_date(ctx).months_since(c.politics.government.since).max(0) as f64;
    let (mut voice, mut reach) = ([0.0; 4], 0.0);
    for o in &c.media { for a in 0..4 { voice[a] += o.views[a] * o.reach; } reach += o.reach; }
    if reach > 0.0 { voice.iter_mut().for_each(|x| *x /= reach); }
    let mut shocks = [0.0; 10];
    let mut blame: BTreeMap<CauseId, f64> = BTreeMap::new();
    let mut news: BTreeMap<(u8, u64), f64> = BTreeMap::new();
    for h in hits.iter().filter(|h| h.group < 10) { *news.entry((h.group as u8, h.source)).or_default() += h.value * 0.35; *blame.entry(h.cause).or_default() += h.value; }
    let mut moved: Vec<((u8, u64), f64)> = vec![];
    let mut felt: BTreeMap<(u8, u64), f64> = c.society.felt.iter().map(|f| ((f.group, f.source), f.value * FADE)).collect();
    for (key, x) in news {
        let old = felt.get(&key).copied().unwrap_or(0.0);
        let new = if old * x > 0.0 { if x.abs() > old.abs() { x } else { old } } else { old + x };
        shocks[key.0 as usize] += new - old;
        felt.insert(key, new);
        moved.push((key, new - old));
    }
    c.society.felt = felt.into_iter().filter(|x| x.1.abs() > 0.002).map(|((group, source), value)| Felt { group, source, value }).collect();

    let reform = c.institutions.mood;
    let fresh = c.society.drivers.is_empty();
    let pace = if fresh { 1.0 } else { PACE };
    let mut now = [0.0; DRIVERS.len()];
    let (mut size, mut held) = (0.0, 0.0);
    let before = average(c, |g| g.approval);
    let migrants = (c.society.migration.max(0.0) / c.regions.iter().map(|r| r.pop.total()).sum::<f64>().max(1e-9)).min(0.03);
    let ill = ills::burden(c);
    let felt: [f64; 10] = std::array::from_fn(|k| crate::body::felt(c, k) + crate::hospital::felt(c, ctx.data, k));
    let angry: [f64; 10] = std::array::from_fn(|k| crate::body::anger(c, k));
    let strain = c.society.refuge.strain;
    let rules = upkeep_rules(ctx.data);
    let works: Vec<f64> = c.regions.iter().map(|r| { let [fall, broken] = c.neglect(r); -(rules.felt[0] * fall + rules.felt[1] * broken).clamp(-0.05, 0.25) }).collect();
    let local: Vec<[f64; 4]> = c.regions.iter().map(|r| { let f = faith::mood(c, r); [f[0], f[1], f[2], plague::mood(c) + crate::schools::mood(c, school_rules(ctx.data))] }).collect();
    for ((r, local), works) in c.regions.iter_mut().zip(local).zip(works) {
        let (damage, loss) = (r.damage, crate::homefront::loss(r, home));
        let slums = crate::towns::mood(r, ni_core::model::towns::town_rules(ctx.data));
        for (k, g) in r.groups.iter_mut().enumerate() {
            if g.income_ref <= 0.0 { g.income_ref = g.income; }
            let change = if g.income_ref > 0.0 { (g.income / g.income_ref - 1.0).clamp(-0.4, 0.3) } else { 0.0 };
            g.income_ref += (g.income - g.income_ref) / 30.0;
            g.shock = (g.shock * FADE + shocks[k]).clamp(-0.6, 0.4);
            let distance = view_distance(&g.views, &policy);
            let (sick, school) = match k { 8 => (2.0, 0.3), 7 => (0.6, 2.2), _ => (1.0, 1.0) };
            let parts = [
                if change < 0.0 { 1.5 * change } else { 0.8 * change },
                -0.4 * (inflation - 0.03).clamp(-0.02, 0.5) - 0.9 * (inflation - usual_prices).clamp(-0.05, 0.35),
                (-1.4 * (unemployment - usual) - 0.35 * (unemployment - 0.06)).clamp(-0.25, 0.1) * if k == 9 { 1.5 } else { 1.0 },
                0.55 * (0.26 - distance),
                0.16 * (health - 0.68) * sick,
                0.1 * (education - 0.65) * school,
                -0.12 * (crime - 0.28) - 0.6 * (crime - usual_crime).clamp(-0.2, 0.3),
                -0.35 * damage + lift - home.grief.approval * loss,
                (0.12 * propaganda + 0.07 * state_media) * (1.0 - 0.6 * press) * (1.2 - 0.5 * education),
                -0.17 * press * (1.0 - 0.5 * state_media),
                -(0.0011 * months).min(0.08),
                g.shock,
                reform.get(k).copied().unwrap_or(0.0),
                local[0], local[1], local[2], local[3], ill * sick + felt[k.min(9)],
                (-strain * (0.3 + 0.45 * g.views[1]).clamp(-0.1, 0.9)).max(-0.14),
                sway.group(Feel::Approval, k),
                if [0, 2, 9].contains(&k) { slums } else { 0.0 },
                works,
            ];
            let free = BASE + parts.iter().sum::<f64>();
            let target = free.clamp(0.02, 0.97);
            held += (target - free) * g.size;
            for (n, x) in now.iter_mut().zip(parts) { *n += x * g.size; }
            size += g.size;
            g.approval += (target - g.approval) * pace;
            let mood = (0.52 + 0.9 * change - 0.25 * (inflation - 0.03).clamp(0.0, 0.5) - 0.5 * (inflation - usual_prices).clamp(-0.05, 0.35) - 0.4 * (unemployment - 0.06) + 0.25 * (health - 0.68) - 0.3 * (crime - 0.28) - 0.5 * damage - home.grief.mood * loss + 0.3 * g.shock + 0.5 * reform.get(k).copied().unwrap_or(0.0) + 1.5 * felt[k.min(9)]).clamp(0.02, 0.98);
            g.mood += (mood - g.mood) * pace;
            let fear = (0.45 * spying + 0.35 * police - 0.25).clamp(0.0, 0.7) * (1.0 - 0.4 * press);
            let fear = (fear + 0.5 * sway.group(Feel::Fear, k)).clamp(0.0, 0.9);
            g.fear += (fear - g.fear) * 0.06;
            let restless = [1.0, 0.8, 0.95, 0.75, 0.9, 0.7, 0.75, 1.6, 0.55, 1.35][k];
            let rage = (0.03 + 0.35 * (distance - 0.32).max(0.0) + (0.55 * (0.36 - g.approval)).max(0.5 * (-change - 0.05)).max(0.35 * -g.shock).max(0.45 * (-local[0] - 0.02)).max(0.4 * (-reform.get(k).copied().unwrap_or(0.0) - 0.04)).max(0.0)) * restless + angry[k.min(9)] + sway.group(Feel::Radicalism, k);
            g.radicalism += (rage.clamp(0.0, 1.0) - g.radicalism) * if rage > g.radicalism { 0.12 } else { 0.05 };
            let lived: Views = [-0.004 * (-change).max(0.0) * 5.0 - 0.002 * (unemployment - 0.08).max(0.0) * 5.0, 0.0, 0.006 * (crime - 0.35).max(0.0) * 3.0, 0.08 * migrants];
            for a in 0..4 {
                let push = if reach > 0.0 { (voice[a] - g.views[a]) * 0.004 * press.max(0.3) } else { 0.0 };
                let state = (policy[a] - g.views[a]) * 0.006 * propaganda;
                g.views[a] = (g.views[a] + (g.roots[a] - g.views[a]) * 0.012 + push + state + lived[a] + 0.012 * sway.views[k][a]).clamp(-1.0, 1.0);
                g.roots[a] += (g.views[a] - g.roots[a]) * 0.003;
            }
        }
    }
    if c.why.on() {
        let held = held / f64::max(size, 1e-9);
        let old = c.why.book.held.unwrap_or(held);
        let bound = if fresh { held } else { old + (held - old) * PACE };
        c.why.book.held = Some(bound);
        if !fresh { c.why.add("approval", "why.bound", None, bound - old); }
    }
    let mut settled = 0.0;
    for (k, x) in DRIVERS.iter().zip(now) {
        let x = x / f64::max(size, 1e-9);
        let old = *c.society.drivers.get(*k).unwrap_or(&x);
        let new = if fresh { x } else { old + (x - old) * PACE };
        c.society.drivers.insert(k.to_string(), new);
        if !fresh { if *k == "why.decisions" { settled = new - old; } else { c.why.add("approval", k, if *k == "why.narratives" { sway.causes.first().map(|x| x.0) } else { None }, new - old); } }
        if !fresh && *k != "why.decisions" { c.explain.add("approval", k, new - old, if *k == "why.narratives" { sway.causes.first().map(|x| x.0) } else { None }); }
    }
    if !fresh && c.why.on() { verdicts(c, hits, &moved, settled); }
    if !fresh {
        let rest = average(c, |g| g.approval) - before - DRIVERS.iter().filter(|k| **k != "why.decisions").map(|k| c.explain.now("approval", k)).sum::<f64>();
        let total: f64 = blame.values().map(|x| x.abs()).sum();
        if total > 0.0 && rest.abs() > 1e-5 { for (cause, x) in &blame { c.explain.add("approval", "why.decisions", rest.abs() * x / total, Some(*cause)); } } else { c.explain.add("approval", "why.decisions", rest, None); }
    }

    let s = (average(c, |g| g.mood), average(c, |g| g.approval), average(c, |g| g.radicalism));
    let corruption = (1.0 - c.honesty() + c.institutions.effect("corruption")).clamp(0.0, 1.2);
    let spread = polarization(c);
    let (crime, judges) = (c.society.crime, p.get(c, "judicial_independence"));
    c.society.mood = s.0;
    if fresh { c.politics.approval = s.1; }
    let by = [0.35 * s.1, 0.2 * s.0, 0.15 * judges, -0.15 * corruption, -0.15 * crime, c.institutions.effect("trust"), sway.all(Feel::Trust)];
    let trust = 0.15 + 0.35 * s.1 + 0.2 * s.0 + 0.15 * judges + 0.15 * (1.0 - corruption) - 0.15 * crime + c.institutions.effect("trust") + sway.all(Feel::Trust);
    let cohesion = 0.75 - 0.9 * spread - 0.4 * s.2 - 0.3 * (c.econ.m.gini - 0.3) + c.institutions.effect("cohesion");
    let k = *c.society.anchor_trust.get_or_insert([c.society.trust - trust, c.society.cohesion - cohesion]);
    c.society.trust += ((trust + k[0]).clamp(0.0, 1.0) - c.society.trust) / 18.0;
    if !fresh { c.why.follow("trust", TRUST.into_iter().zip(by), 1.0 / 18.0, 1.0); }
    trace(c, by);
    c.society.cohesion += ((cohesion + k[1]).clamp(0.0, 1.0) - c.society.cohesion) / 24.0;
    issues(c, ctx.data, p, war);
}
pub const TRUST: [&str; 7] = ["why.trust.approval", "why.trust.mood", "why.trust.courts", "why.trust.corruption", "why.trust.crime", "why.trust.institutions", "why.trust.stories"];
fn verdicts(c: &mut Country, hits: &[Hit], moved: &[((u8, u64), f64)], settled: f64) {
    let mut sizes = [0.0; 10];
    for r in &c.regions { for (k, g) in r.groups.iter().enumerate().take(10) { sizes[k] += g.size; } }
    let all: f64 = sizes.iter().sum::<f64>().max(1e-9);
    let mut news: BTreeMap<CauseId, f64> = BTreeMap::new();
    for ((group, source), v) in moved {
        let Some(h) = hits.iter().filter(|h| h.group == *group as usize && h.source == *source).max_by(|a, b| a.value.abs().total_cmp(&b.value.abs()).then(b.cause.cmp(&a.cause))) else { continue };
        *news.entry(h.cause).or_default() += v * sizes[*group as usize] / all;
    }
    let mut list = std::mem::take(&mut c.why.book.felt);
    for (cause, v) in &news { if !list.iter().any(|x| x.0 == *cause) { list.push((*cause, 0.0, 0.0)); } if let Some(x) = list.iter_mut().find(|x| x.0 == *cause) { x.1 += v / FADE; } }
    let mut left = settled;
    for x in &mut list {
        x.1 *= FADE;
        let step = (x.1 - x.2) * PACE;
        x.2 += step;
        left -= step;
        c.why.add("approval", "why.decisions", Some(x.0), step);
    }
    list.retain(|x| x.1.abs() > LOST || x.2.abs() > LOST);
    c.why.book.felt = list;
    c.why.add("approval", "why.decisions", None, left);

    let now: Vec<[f64; 2]> = (0..10).map(|k| [sizes[k] / all, c.regions.iter().filter_map(|r| r.groups.get(k)).map(|g| g.size * g.approval).sum::<f64>() / sizes[k].max(1e-9)]).collect();
    let old = std::mem::replace(&mut c.why.book.groups, now.clone());
    if old.len() != now.len() { return; }
    let mid = 0.5 * (old.iter().chain(&now).map(|x| x[0] * x[1]).sum::<f64>());
    for (k, (o, n)) in old.iter().zip(&now).enumerate() {
        c.why.add("approval:group", &format!("group.{}", GroupKind::ALL[k].id()), None, 0.5 * (o[0] + n[0]) * (n[1] - o[1]));
        c.why.add("approval:group", "why.group.size", None, (0.5 * (o[1] + n[1]) - mid) * (n[0] - o[0]));
    }
}
const LOST: f64 = 1e-6;
fn trace(c: &mut Country, by: [f64; 7]) {
    let now = c.society.trust;
    let mut old = std::mem::take(&mut c.society.causes);
    let mut kept = old.trust_by.clone();
    if kept.len() == by.len() {
        let mut rest = now - old.trust;
        for ((key, was), x) in TRUST.iter().zip(&mut kept).zip(by) {
            let step = (x - *was) / 18.0;
            *was += step;
            rest -= step;
            c.explain.add("trust", key, step, None);
        }
        fade(&mut old.trust_told, 1.0 / 18.0, |t, d| { rest -= d; c.explain.add("trust", &t.key, d, t.cause); });
        c.explain.add("trust", "why.trust.events", rest, None);
    } else { kept = by.to_vec(); old.trust_told.clear(); }
    c.society.causes = Causes { trust: now, trust_by: kept, ..old };
}
fn ctx_date(ctx: &Ctx) -> Date { Date((ctx.tick / WEEKS_PER_MONTH as u64) as i32 - i32::from(ctx.tick % WEEKS_PER_MONTH as u64 == 0 && ctx.tick > 0)) }

pub fn polarization(c: &Country) -> f64 {
    let mean: Views = std::array::from_fn(|a| average(c, |g| g.views[a]));
    average(c, |g| view_distance(&g.views, &mean))
}
fn door(c: &mut Country, r: &FolkRules, rest: f64) -> f64 {
    let arrivals = c.society.migration / c.population().max(1e-9);
    let working: f64 = c.regions.iter().map(|x| x.pop.aged(r.hands_ages[0], r.hands_ages[1])).sum::<f64>().max(1e-9);
    let short = c.econ.x.u_natural - c.econ.m.unemployment - (c.econ.x.own.idle[0] - c.econ.x.own.idle[1]);
    let x = &mut c.society.folk.door;
    if !x.ready { *x = Door { ready: true, used: arrivals, working, short, ..Default::default() }; }
    let worry = (r.worry[0] + r.worry[1] * x.used + r.worry[2] * (arrivals - x.used)).clamp(0.0, r.worry_most);
    x.used += (arrivals - x.used) / r.worry_memory;
    x.working += (working - x.working) / r.hands_memory[0];
    x.short += (short - x.short) / r.hands_memory[1];
    x.missing = (x.short + (x.working / working).ln()).max(0.0);
    let weight = r.hands * x.missing;
    x.case = weight / (weight + rest).max(1e-9);
    x.worry = worry;
    worry
}
#[derive(Clone, serde::Deserialize)]
pub struct Heard { pub prices: [f64; 2], pub jobs: [f64; 2], pub health: [f64; 2], pub schools: [f64; 2], pub crime: [f64; 2], pub housing: [f64; 2], pub corruption: [f64; 2], pub freedom: [f64; 2], pub inequality: [f64; 2], pub energy: [f64; 2], incomes: f64, always: [f64; 3], bodies: f64, war: [f64; 2], named: usize }
impl Heard {
    pub fn of(d: &GameData) -> &'static Heard { d.table(|d| d.extra("society/issues.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/society/issues.json does not hold what people begin to complain of")) }
    pub fn line(&self, k: &str) -> Option<f64> {
        Some(match k { "prices" => self.prices, "jobs" => self.jobs, "health" => self.health, "schools" => self.schools, "crime" => self.crime, "housing" => self.housing, "corruption" => self.corruption, "freedom" => self.freedom, "inequality" => self.inequality, "energy" => self.energy, _ => return None }[0])
    }
}
fn issues(c: &mut Country, d: &GameData, p: &P, war: bool) {
    let waiting = crate::hospital::issue(c, d);
    let r = upkeep_rules(d);
    let h = Heard::of(d);
    let over = |k: [f64; 2], x: f64| k[1] * (x - k[0]).max(0.0);
    let under = |k: [f64; 2], x: f64| k[1] * (k[0] - x).max(0.0);
    let [fall, broken] = c.neglected();
    let dark = (c.darkness(r) - c.econ.x.upkeep.dark0).max(0.0);
    let m = &c.econ.m;
    let n = c.regions.len().max(1) as f64;
    let mean = |f: fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>() / n;
    let mut v: Vec<(String, f64)> = [
        ("prices", over(h.prices, m.inflation)), ("jobs", over(h.jobs, m.unemployment)), ("incomes", h.incomes * (-c.society.drivers.get("why.income").copied().unwrap_or(0.0)).max(0.0) + h.always[0]),
        ("health", under(h.health, c.society.health) + h.always[1] + waiting), ("schools", under(h.schools, c.society.education)), ("crime", over(h.crime, c.society.crime)),
        ("housing", under(h.housing, mean(|r| r.econ.housing)) + h.always[2]), ("corruption", (under(h.corruption, c.honesty()) + h.bodies * c.institutions.effect("corruption")).max(0.0)),
        ("freedom", under(h.freedom, p.get(c, "press_freedom")) * (1.0 - average(c, |g| g.fear))), ("war", if war { h.war[0] } else { 0.0 } + h.war[1] * mean(|r| r.damage)), ("inequality", over(h.inequality, m.gini)), ("energy", under(h.energy, mean(|r| r.econ.power)) + r.issue[2] * dark), ("works", (r.issue[0] * fall + r.issue[1] * broken).max(0.0)),
    ].into_iter().map(|(k, x)| (format!("issue.{k}"), x)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let rest: f64 = v.iter().take(h.named - 1).map(|x| x.1).sum();
    let worry = door(c, folk_rules(d), rest);
    v.push(("issue.migration".into(), rest * worry / (1.0 - worry)));
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(h.named);
    let s: f64 = v.iter().map(|x| x.1).sum();
    v.iter_mut().for_each(|x| x.1 /= s.max(1e-9));
    c.society.issues = v;
}

const INCIDENCE: &[(&str, &[(usize, f64)], bool)] = &[
    ("pension_level", &[(8, 1.6)], true), ("unemployment_benefit", &[(9, 1.4), (0, 0.15)], true), ("social_assistance", &[(9, 1.0), (8, 0.2), (2, 0.15)], true), ("child_benefit", &[(0, 0.5), (2, 0.5), (1, 0.45), (3, 0.3), (9, 0.4)], true),
    ("retirement_age", &[(0, -1.1), (2, -0.8), (1, -0.5), (5, -0.6), (3, -0.5), (4, -0.25)], false), ("minimum_wage", &[(2, 0.7), (0, 0.4), (6, -0.6)], false), ("labor_protection", &[(0, 0.5), (2, 0.4), (6, -0.45)], false),
    ("union_rights", &[(0, 0.45), (5, 0.3), (6, -0.35)], false), ("working_week", &[(0, -0.8), (2, -0.7), (5, -0.5), (3, -0.4), (6, 0.5)], false), ("public_wages", &[(5, 1.5)], true), ("tuition_fees", &[(7, -1.2), (3, -0.3)], false),
    ("conscription", &[(7, -0.9), (0, -0.2)], false), ("subsidy_farming", &[(1, 1.8)], false), ("spend_education", &[(7, 0.7), (5, 0.5)], false), ("spend_health", &[(8, 0.9), (5, 0.3), (9, 0.3)], false), ("spend_culture", &[(4, 0.3)], false),
    ("spend_housing", &[(2, 0.4), (0, 0.35), (7, 0.3)], false), ("surveillance", &[(4, -0.35), (7, -0.45)], false), ("internet_control", &[(7, -0.6), (4, -0.4), (6, -0.2)], false), ("press_freedom", &[(4, 0.3), (7, 0.25)], false),
];
pub fn exposure(w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
    let c = w.country(actor);
    let mut after = c.policies.clone();
    let mut hit = [(0.0f64, 0.0f64); 10];
    let size: [f64; 10] = std::array::from_fn(|k| c.regions.iter().map(|r| r.groups[k].size).sum());
    let income = average(c, |g| g.income);
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => {
                let Some(id) = ctx.data.find_policy(policy) else { continue };
                let def = &ctx.data.policies[id.i()];
                let d = value - after[id.i()];
                after[id.i()] = *value;
                if let Some((_, groups, money)) = INCIDENCE.iter().find(|x| x.0 == policy) {
                    for (g, k) in *groups {
                        let m = if *money { d * k.min(1.0) * income * 12.0 * size[*g] / 1000.0 } else { 0.0 };
                        hit[*g].0 += k * d / (def.max - def.min);
                        hit[*g].1 += m;
                    }
                }
            }
            LawOp::Program { target, budget, .. } => if let Some(g) = GroupKind::ALL.iter().find(|g| g.id() == target) {
                hit[g.i()].0 += (budget * 40.0).min(0.6);
                hit[g.i()].1 += budget * c.econ.m.gdp;
            },
            _ => {}
        }
    }
    let (old, new) = (stance(ctx.data, &c.policies), stance(ctx.data, &after));
    let mut out = vec![];
    for k in 0..10 {
        let target = EntityRef::Group(actor, k as u8);
        if hit[k].0.abs() > 0.004 { out.push(Exposure { target, magnitude: hit[k].0.clamp(-1.0, 1.0), money: hit[k].1, key: "why.own_interest".into() }); }
        let v: Views = std::array::from_fn(|a| c.regions.iter().map(|r| r.groups[k].views[a] * r.groups[k].size).sum::<f64>() / size[k].max(1e-9));
        let shift = (view_distance(&v, &old) - view_distance(&v, &new)) * 2.5;
        if shift.abs() > 0.004 { out.push(Exposure { target, magnitude: shift.clamp(-1.0, 1.0), money: 0.0, key: "why.views".into() }); }
    }
    out
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country) -> Value {
    let lang = &w.settings.lang;
    let groups: Vec<Value> = GroupKind::ALL.iter().map(|k| {
        let (mut n, mut a, mut m, mut r, mut i, mut v) = (0.0, 0.0, 0.0, 0.0, 0.0, [0.0; 4]);
        for g in c.regions.iter().map(|x| &x.groups[k.i()]) { n += g.size; a += g.approval * g.size; m += g.mood * g.size; r += g.radicalism * g.size; i += g.income * g.size; for x in 0..4 { v[x] += g.views[x] * g.size; } }
        let d = f64::max(n, 1e-9);
        json!({"kind": k.id(), "name": ctx.data.text(lang, &format!("group.{}", k.id())), "size": n, "approval": a / d, "mood": m / d, "radicalism": r / d, "income": i / d, "views": v.map(|x| x / d)})
    }).collect();
    json!({"groups": groups, "stance": stance(ctx.data, &c.policies), "mood": c.society.mood, "trust": c.society.trust, "cohesion": c.society.cohesion, "crime": c.society.crime, "strikes": c.society.strikes,
        "drivers": c.society.drivers.iter().map(|(k, v)| json!({"key": k, "text": ctx.data.text(lang, k), "value": v})).collect::<Vec<_>>(),
        "issues": c.society.issues.iter().map(|(k, v)| json!({"key": k, "text": ctx.data.text(lang, k), "weight": v})).collect::<Vec<_>>(),
        "unrest": c.regions.iter().filter(|r| r.unrest > 0.1).map(|r| json!({"region": r.id, "name": w.name(ctx.data, EntityRef::Region(r.id), lang), "value": r.unrest})).collect::<Vec<_>>()})
}
