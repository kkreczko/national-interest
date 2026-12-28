use crate::{P, program};
use ni_core::prelude::*;

const BIRTH: [f64; 7] = [0.05, 0.18, 0.29, 0.27, 0.15, 0.05, 0.01];

fn expected(c: &Country) -> f64 {
    let mut b = 0.0;
    for r in &c.regions { for (a, k) in r.pop.ages[3..].iter().zip(BIRTH) { b += a.iter().sum::<f64>() * 0.49 * k / 5.0; } }
    b
}
pub fn init(c: &mut Country, data: &GameData, d: &CountryDef, p: &P, now: Date) {
    let b = expected(c);
    let pop = c.population();
    c.society.birth_k = d.ind("birth_rate") * pop / b.max(1e-9) / birth_climate(c, p);
    crate::body::init(c, data, Some(d), now);
    let dead: f64 = c.society.ills.body.dead.iter().sum();
    c.society.migration = d.ind("net_migration") / 1000.0;
    c.society.foreign_born = (0.02 + d.ind("gdp_pc_ppp") / 500_000.0).min(0.2);
    let k = (b * c.society.birth_k * birth_climate(c, p), dead);
    for r in &mut c.regions { let s = r.pop.total() / pop.max(1e-9); r.pop.births_y = k.0 * s; r.pop.deaths_y = k.1 * s; r.pop.migration_y = c.society.migration * s; }
}
fn birth_climate(c: &Country, p: &P) -> f64 {
    let housing = c.regions.iter().map(|r| r.econ.housing).sum::<f64>() / c.regions.len().max(1) as f64;
    (1.0 + 0.45 * p.get(c, "child_benefit") + 6.0 * program(c, "family").0 + 0.15 * (housing - 1.0).clamp(-0.6, 0.4) + 0.2 * (c.society.mood - 0.5) - 0.5 * (c.econ.m.unemployment - 0.06).clamp(0.0, 0.3) + c.institutions.effect("births")).clamp(0.45, 1.4)
}
fn ruin(damage: f64) -> f64 { 1.0 + 0.9 * damage }

pub fn month(c: &mut Country, p: &P, r: &PrisonRules) {
    let (bk, dk) = (c.society.birth_k * birth_climate(c, p) * (1.0 - 0.8 * crate::hunger::excess(c)).max(0.2), c.society.death_k);
    let rates = crate::body::rates(&c.society.ills.body);
    let g = |k| p.get(c, k);
    let edu_money = (g("spend_education") / 0.045).clamp(0.2, 2.2).powf(0.35);
    let quality = c.society.education;
    let finish_secondary = ((0.45 + 0.5 * quality) * edu_money * (1.0 + 0.012 * (g("education_compulsory") - 17.0)) * (1.0 + 4.0 * program(c, "vocational").0)).clamp(0.05, 0.98);
    let stem = 1.0 + 25.0 * (program(c, "stem_women").0 + program(c, "stem").0);
    let finish_higher = ((0.1 + 0.55 * quality) * edu_money * (1.12 - 0.35 * g("tuition_fees")) * stem.min(1.2)).clamp(0.01, 0.7);
    let women = 0.18 + 0.22 * g("gender_equality") + (40.0 * program(c, "stem_women").0).min(0.25);
    let tech = (0.16 + 0.3 * g("engineering_focus") + (30.0 * program(c, "stem").0).min(0.15)) * (0.6 + women);
    c.society.graduates = [finish_higher * tech.min(0.7), finish_higher * 0.14, finish_higher * (0.86 - tech.min(0.7)), finish_secondary * (0.2 + 0.5 * g("vocational_focus"))];

    let deaths: Vec<f64> = c.regions.iter().map(|r| dk * ruin(r.damage)).collect();
    for (r, dc) in c.regions.iter_mut().zip(deaths) {
        let a = &mut r.pop.ages;
        let mut born = 0.0;
        for (k, share) in BIRTH.iter().enumerate() { born += a[k + 3].iter().sum::<f64>() * 0.49 * share / 5.0 * bk / 12.0; }
        let mut dead = 0.0;
        for (i, band) in a.iter_mut().enumerate() {
            for x in band.iter_mut() { let d = (*x * rates[i] * dc / 12.0).min(*x); *x -= d; dead += d; }
        }
        for i in (0..AGE_BANDS - 1).rev() {
            let up = a[i].map(|x| x / 60.0);
            for e in 0..3 { a[i][e] -= up[e]; }
            match i {
                3 => { let all: f64 = up.iter().sum(); let s = (all * finish_secondary).max(up[1] + up[2]).min(all); a[4][0] += all - s; a[4][1] += s; }
                4 => { let all: f64 = up.iter().sum(); let h = (all * finish_higher).max(up[2]).min(all * 0.98); let s = (up[1] + up[2] - h).clamp(0.0, all - h); a[5][0] += all - h - s; a[5][1] += s; a[5][2] += h; }
                _ => for e in 0..3 { a[i + 1][e] += up[e]; },
            }
        }
        a[0][0] += born;
        r.pop.births_y += (born * 12.0 - r.pop.births_y) / 6.0;
        r.pop.deaths_y += (dead * 12.0 - r.pop.deaths_y) / 6.0;
    }
    institutions(c, p, r);
    resize_groups(c, p);
}

fn raw(c: &Country, p: &P, r: &PrisonRules) -> [f64; 2] {
    let g = |k| p.get(c, k);
    let rich = (c.econ.m.gdp_real / c.population().max(1e-9) * 1000.0 / 12_000.0).max(0.02).ln();
    let damage = c.regions.iter().map(|r| r.damage).sum::<f64>() / c.regions.len().max(1) as f64;
    let (mut young, mut n) = ([0.0; 3], 0.0);
    for r in &c.regions { for b in &r.pop.ages[5..9] { for e in 0..3 { young[e] += b[e]; n += b[e]; } } }
    let schooled = ((young[1] + 2.0 * young[2]) / n.max(1e-9) / 1.35).clamp(0.0, 1.0);
    let education = 0.75 * schooled + 0.25 * (g("spend_education") / 0.055).clamp(0.0, 1.3) + c.institutions.effect("education");
    let crime = 0.42 - 0.045 * rich + 0.9 * (c.econ.m.unemployment - 0.06) + 0.7 * (c.econ.m.gini - 0.32) + 0.8 * c.econ.m.shadow_share - 4.0 * (g("spend_police") - 0.015) - 0.12 * g("anticorruption") - 0.06 * g("police_powers") - r.severity * g("sentencing") - 0.06 * g("organized_crime_focus") - 2.0 * program(c, "anti_drug").0 + 0.05 * g("gun_rights") + 0.3 * damage + c.institutions.effect("crime");
    [education, crime]
}
pub fn anchor(c: &mut Country, p: &P, r: &PrisonRules) {
    let v = raw(c, p, r);
    let s = &mut c.society;
    s.anchor = Some([0.0, s.education - v[0], s.crime - v[1]]);
}

fn institutions(c: &mut Country, p: &P, r: &PrisonRules) {
    if c.society.anchor.is_none() { anchor(c, p, r); }
    let v = raw(c, p, r);
    let s = &mut c.society;
    let k = s.anchor.unwrap_or_default();
    let (education, crime) = ((v[0] + k[1]).clamp(0.0, 1.0), (v[1] + k[2]).clamp(0.02, 1.0));
    if s.ills.body.ready { s.health += (((s.ills.body.calm - 50.0) / 35.0).clamp(0.05, 1.0) - s.health) / 12.0; }
    s.education += (education - s.education) / 90.0;
    let bite = if s.prisons.bite > 0.0 { s.prisons.bite } else { 1.0 };
    let free = s.crime / bite;
    s.crime = ((free + (crime - free) / 24.0) * bite).clamp(r.crime_bound[0], r.crime_bound[1]);
    for r in &mut c.regions { r.pop.health += (s.health * (1.0 - 0.5 * r.damage) - r.pop.health) / 24.0; }
}

fn resize_groups(c: &mut Country, p: &P) {
    use GroupKind::*;
    let retire = p.get(c, "retirement_age");
    let jobless = (c.econ.m.unemployment).clamp(0.0, 0.8);
    let study = 0.55 * c.society.education + 0.1;
    for r in &mut c.regions {
        let adults = r.pop.total() - r.pop.aged(0, 15);
        let band = (retire / 5.0).floor() as usize;
        let part = retire / 5.0 - band as f64;
        let old: f64 = r.pop.ages.iter().enumerate().map(|(i, a)| a.iter().sum::<f64>() * if i > band { 1.0 } else if i == band { 1.0 - part } else { 0.0 }).sum::<f64>() * 0.92;
        let students = r.pop.aged(15, 25) * study.min(0.85);
        let active = (adults - old - students).max(adults * 0.1);
        let mut target = [0.0; 10];
        target[Retirees.i()] = old;
        target[Students.i()] = students;
        target[Jobless.i()] = active * jobless;
        let working: Vec<usize> = [Workers, Farmers, ServiceWorkers, MiddleClass, Professionals, PublicServants, Entrepreneurs].iter().map(|g| g.i()).collect();
        let now: f64 = working.iter().map(|g| r.groups[*g].size).sum();
        let mean: f64 = working.iter().map(|g| r.groups[*g].income * r.groups[*g].size).sum::<f64>() / now.max(1e-9);
        let skilled: f64 = { let (mut h, mut n) = (0.0, 0.0); for a in &r.pop.ages[5..13] { h += a[2]; n += a.iter().sum::<f64>(); } h / n.max(1e-9) };
        let labor = r.econ.labor.max(1e-9);
        let own = &mut r.econ.own;
        let held = [own.hands / labor, own.people[1] / labor];
        if own.seen == [0.0; 2] { own.seen = held; }
        let moved = [held[0] - own.seen[0], held[1] - own.seen[1]];
        for (s, m) in own.seen.iter_mut().zip(&moved) { *s += 0.25 * m; }
        let mut weight = [0.0; 10];
        for g in &working {
            let x = &r.groups[*g];
            let pull = if mean > 0.0 { ((x.income / mean).max(0.05).ln() * 0.004).clamp(-0.004, 0.004) } else { 0.0 };
            let barrier = if [MiddleClass.i(), Professionals.i()].contains(g) { (skilled * 2.2).min(1.0) } else { 1.0 };
            let pull = if *g == Farmers.i() { 0.0 } else { pull };
            weight[*g] = x.size.max(adults * 1e-4) * (1.0 + if pull > 0.0 { pull * barrier } else { pull });
        }
        for (g, m) in [Farmers.i(), ServiceWorkers.i()].into_iter().zip(moved) { weight[g] = (weight[g] + m * active).max(adults * 1e-4); }
        let sum: f64 = weight.iter().sum();
        for g in &working { target[*g] = active * (1.0 - jobless) * weight[*g] / sum.max(1e-9); }
        for (x, t) in r.groups.iter_mut().zip(target) { x.size += (t - x.size) * 0.25; }
        let k = adults / r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
        r.groups.iter_mut().for_each(|g| g.size *= k);
    }
}

const YEARLY_INTAKE: f64 = 0.015;

pub fn migrate(w: &mut World, p: &P) {
    let appeal: Vec<f64> = w.countries.iter().map(|c| {
        let pc = (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0).max(200.0);
        let damage = c.regions.iter().map(|r| r.damage + r.unrest * 0.5).sum::<f64>() / c.regions.len().max(1) as f64;
        pc.ln() + 1.2 * (c.politics.stability - 0.5) - 6.0 * (c.econ.m.unemployment - 0.06) - 3.0 * damage
    }).collect();
    let pops: Vec<f64> = w.countries.iter().map(|c| c.population()).collect();
    let world: f64 = pops.iter().sum();
    let mean = appeal.iter().zip(&pops).map(|(a, n)| a * n).sum::<f64>() / world.max(1e-9);
    let idle: Vec<f64> = w.countries.iter().map(|c| c.econ.m.unemployment).collect();
    let hunger: Vec<f64> = w.countries.iter().map(crate::hunger::excess).collect();
    let mut leave: Vec<f64> = appeal.iter().zip(&pops).zip(&idle).zip(&hunger).map(|(((a, n), u), h)| {
        let usual = 0.0014 * ((mean - a) * 0.55 + 0.35).clamp(0.02, 6.0);
        let slump = 0.075 * (u - 0.1).clamp(0.0, 0.2) * (10000.0 / n.max(10000.0)).powf(0.4);
        n * ((usual + slump).min(0.02) + 0.08 * h) / 12.0
    }).collect();
    let pull: Vec<f64> = w.countries.iter().zip(&appeal).zip(&pops).zip(&idle).map(|(((c, a), n), u)| n.powf(0.75) * ((a - mean) * 0.9).clamp(-2.0, 3.0).exp() * (0.15 + 1.7 * p.get(c, "immigration")) * (1.25 - 0.5 * p.get(c, "border_control")) * w.borders.welcome(c.id) * ((0.3 - u) / 0.18).clamp(0.0, 1.0)).collect();
    let wish: f64 = leave.iter().sum();
    let mut enter = vec![0.0; pops.len()];
    let mut left = wish;
    for _ in 0..4 {
        let open = |i: usize, got: f64| YEARLY_INTAKE / 12.0 * pops[i] - got;
        let sum: f64 = pull.iter().enumerate().filter(|(i, _)| open(*i, enter[*i]) > 1e-9).map(|v| v.1).sum();
        if sum <= 0.0 || left < 1e-9 { break; }
        let batch = left;
        for (i, k) in pull.iter().enumerate() {
            let free = open(i, enter[i]);
            if free <= 1e-9 { continue; }
            let add = (batch * k / sum).min(free);
            enter[i] += add;
            left -= add;
        }
    }
    let fits = if wish > 0.0 { 1.0 - left.max(0.0) / wish } else { 0.0 };
    for l in &mut leave { *l *= fits; }
    let (out, room): (f64, f64) = (leave.iter().sum(), enter.iter().sum());
    let mut pool = [[0.0; 3]; AGE_BANDS];
    let young = |i: usize| match i { 0..=2 => 0.5, 3..=7 => 1.9, 8..=10 => 0.9, _ => 0.25 };
    for (c, l) in w.countries.iter_mut().zip(&leave) {
        let base: f64 = c.regions.iter().flat_map(|r| r.pop.ages.iter().enumerate().map(|(i, a)| a.iter().sum::<f64>() * young(i))).sum();
        let k = l / base.max(1e-9);
        for r in &mut c.regions { for (i, a) in r.pop.ages.iter_mut().enumerate() { for e in 0..3 { let m = (a[e] * young(i) * k).min(a[e] * 0.2); a[e] -= m; pool[i][e] += m; } } }
    }
    let moved: f64 = pool.iter().flatten().sum();
    for ((c, share), l) in w.countries.iter_mut().zip(&enter).zip(&leave) {
        let s = share / room.max(1e-9);
        let weight: Vec<f64> = c.regions.iter().map(|r| r.pop.total() * (r.econ.gdp_y / r.pop.total().max(1e-9)).max(1e-6).sqrt() * (1.0 - r.damage)).collect();
        let sum: f64 = weight.iter().sum();
        for (r, x) in c.regions.iter_mut().zip(&weight) {
            let k = s * x / sum.max(1e-9);
            for (i, a) in r.pop.ages.iter_mut().enumerate() { for e in 0..3 { a[e] += pool[i][e] * k; } }
        }
        let net = moved * s - l * moved / out.max(1e-9);
        c.society.migration += (net * 12.0 - c.society.migration) / 12.0;
        let n = c.population().max(1e-9);
        c.society.foreign_born += (moved * s - c.society.foreign_born * (moved * s + n * 0.015 / 12.0)) / n;
        internal(c);
        for r in &mut c.regions { r.pop.migration_y = c.society.migration * r.pop.total() / n; }
    }
}
fn internal(c: &mut Country) {
    if c.regions.len() < 2 { return; }
    let pull: Vec<f64> = c.regions.iter().map(|r| (r.econ.gdp_y / r.pop.total().max(1e-9)).max(1e-6).ln() * 0.5 + 0.3 * (r.econ.housing - 1.0).clamp(-1.0, 0.5) - 3.0 * r.damage - r.unrest - 2.0 * crate::hunger::short(r)).collect();
    let n: Vec<f64> = c.regions.iter().map(|r| r.pop.total()).collect();
    let mean = pull.iter().zip(&n).map(|(a, b)| a * b).sum::<f64>() / n.iter().sum::<f64>().max(1e-9);
    let mut pool = [[0.0; 3]; AGE_BANDS];
    for (r, a) in c.regions.iter_mut().zip(&pull) {
        let k = (0.0006 * (mean - a)).clamp(0.0, 0.01);
        for (i, b) in r.pop.ages.iter_mut().enumerate() { let y = if (3..8).contains(&i) { 2.0 } else { 0.5 }; for e in 0..3 { let m = b[e] * k * y; b[e] -= m; pool[i][e] += m; } }
    }
    let gain: Vec<f64> = pull.iter().zip(&n).map(|(a, b)| (a - mean).max(0.0) * b).collect();
    let sum: f64 = gain.iter().sum();
    let last = c.regions.len() as f64;
    for (r, g) in c.regions.iter_mut().zip(&gain) { let s = if sum > 0.0 { g / sum } else { 1.0 / last }; for (i, b) in r.pop.ages.iter_mut().enumerate() { for e in 0..3 { b[e] += pool[i][e] * s; } } }
}

pub fn overview(c: &Country) -> Value {
    let mut ages = [[0.0; 3]; AGE_BANDS];
    for r in &c.regions { for (i, a) in r.pop.ages.iter().enumerate() { for e in 0..3 { ages[i][e] += a[e]; } } }
    json!({"total": c.population(), "ages": ages, "births": c.regions.iter().map(|r| r.pop.births_y).sum::<f64>(), "deaths": c.regions.iter().map(|r| r.pop.deaths_y).sum::<f64>(), "migration": c.society.migration, "foreign_born": c.society.foreign_born,
        "graduates": {"technical": c.society.graduates[0], "medical": c.society.graduates[1], "other": c.society.graduates[2], "vocational": c.society.graduates[3]}, "health": c.society.health, "education": c.society.education,
        "regions": c.regions.iter().map(|r| json!({"id": r.id, "population": r.pop.total(), "health": r.pop.health})).collect::<Vec<_>>()})
}
