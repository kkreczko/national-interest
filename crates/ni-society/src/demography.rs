use crate::{P, folk, program};
use ni_core::model::towns::town_rules;
use ni_core::prelude::*;

pub fn init(c: &mut Country, data: &GameData, p: &P, now: Date) {
    folk::init(c, data, p, now);
    c.society.birth_k = 1.0;
    c.society.death_k = 1.0;
    crate::body::init(c, data, now);
    let dead: f64 = c.society.ills.body.dead.iter().sum();
    let (born, pop) = (folk::births(&c.society.folk, 1.0, 0.0).iter().sum::<f64>(), c.population().max(1e-9));
    for r in &mut c.regions { let s = r.pop.total() / pop; r.pop.births_y = born * s; r.pop.deaths_y = dead * s; }
}
fn ruin(damage: f64) -> f64 { 1.0 + 0.9 * damage }

pub fn month(c: &mut Country, d: &GameData, p: &P, r: &PrisonRules, now: Date) {
    let (rules, home) = (folk_rules(d), home_rules(d));
    folk::keep(c, d, p, now);
    crate::towns::keep(c, d, p, now);
    let towns: Vec<f64> = c.regions.iter().map(|r| r.pop.urban()).collect();
    let children = c.society.folk.children;
    folk::wish(c, p, rules, home);
    let dk = c.society.death_k;
    let passed = c.society.folk.passed(now);
    let rates = crate::body::rates(&c.society.ills.body);
    crate::homefront::month(c, home, &rates);
    let g = |k| p.get(c, k);
    let edu_money = (g("spend_education") / 0.045 * folk::pupils(c)).clamp(0.2, 2.2).powf(0.35);
    let quality = c.society.education;
    let finish_secondary = ((0.45 + 0.5 * quality) * edu_money * (1.0 + 0.012 * (g("education_compulsory") - 17.0)) * (1.0 + 4.0 * program(c, "vocational").0)).clamp(0.05, 0.98);
    let stem = 1.0 + 25.0 * (program(c, "stem_women").0 + program(c, "stem").0);
    let finish_higher = ((0.1 + 0.55 * quality) * edu_money * (1.12 - 0.35 * g("tuition_fees")) * stem.min(1.2)).clamp(0.01, 0.7);
    let women = 0.18 + 0.22 * g("gender_equality") + (40.0 * program(c, "stem_women").0).min(0.25);
    let tech = (0.16 + 0.3 * g("engineering_focus") + (30.0 * program(c, "stem").0).min(0.15)) * (0.6 + women);
    c.society.graduates = [finish_higher * tech.min(0.7), finish_higher * 0.14, finish_higher * (0.86 - tech.min(0.7)), finish_secondary * (0.2 + 0.5 * g("vocational_focus"))];

    let deaths: Vec<f64> = c.regions.iter().map(|r| dk * ruin(r.damage) * r.ward.deaths()).collect();
    let people = c.population().max(1e-9);
    let harm = c.regions.iter().zip(&deaths).map(|(r, k)| r.pop.total() * k).sum::<f64>() / people;
    let f = &c.society.folk;
    let births = folk::births(f, c.society.birth_k, passed);
    let bands = f.bands(passed);
    let whole = bands.map(|x| (x[0] + x[1]).max(1e-12));
    let up: [f64; AGE_BANDS] = std::array::from_fn(|i| if i + 1 < AGE_BANDS { ((f.men[5 * (i + 1)] + f.women[5 * (i + 1)]) / 12.0 / whole[i]).min(0.9) } else { 0.0 });
    let mut all = 0.0;
    for (r, dc) in c.regions.iter_mut().zip(deaths) {
        let a = &mut r.pop.ages;
        let born = births.iter().enumerate().map(|(k, n)| a[k + 3].iter().sum::<f64>() / whole[k + 3] * n / 12.0).sum::<f64>();
        let mut dead = 0.0;
        for (i, band) in a.iter_mut().enumerate() {
            for x in band.iter_mut() { let d = (*x * rates[i] * dc / 12.0).min(*x); *x -= d; dead += d; }
        }
        let was: [f64; AGE_BANDS] = std::array::from_fn(|i| a[i].iter().sum());
        for i in (0..AGE_BANDS - 1).rev() {
            let up = a[i].map(|x| x * up[i]);
            for e in 0..3 { a[i][e] -= up[e]; }
            match i {
                3 => { let all: f64 = up.iter().sum(); let s = (all * finish_secondary).max(up[1] + up[2]).min(all); a[4][0] += all - s; a[4][1] += s; }
                4 => { let all: f64 = up.iter().sum(); let h = (all * finish_higher).max(up[2]).min(all * 0.98); let s = (up[1] + up[2] - h).clamp(0.0, all - h); a[5][0] += all - h - s; a[5][1] += s; a[5][2] += h; }
                _ => for e in 0..3 { a[i + 1][e] += up[e]; },
            }
        }
        a[0][0] += born;
        crate::towns::Passage::new(was, up, born).pass(&mut r.pop, children, town_rules(d));
        all += born;
        r.pop.births_y += (born * 12.0 - r.pop.births_y) / 6.0;
        r.pop.deaths_y += (dead * 12.0 - r.pop.deaths_y) / 6.0;
    }
    folk::live(&mut c.society.folk, all, harm, passed, rules);
    crate::towns::month(c, d, p, &towns, now);
    institutions(c, d, p, r, rules);
    resize_groups(c, p);
}

fn raw(c: &Country, d: &GameData, p: &P, r: &PrisonRules, f: &FolkRules) -> [f64; 2] {
    let g = |k| p.get(c, k);
    let k = crate::rules::crime_rules(d);
    let rich = (c.econ.m.gdp_real / c.population().max(1e-9) * 1000.0 / k.money[0]).max(k.money[1]).ln();
    let damage = c.regions.iter().map(|r| r.damage).sum::<f64>() / c.regions.len().max(1) as f64;
    let (mut young, mut n) = ([0.0; 3], 0.0);
    for r in &c.regions { for b in &r.pop.ages[5..9] { for e in 0..3 { young[e] += b[e]; n += b[e]; } } }
    let schooled = ((young[1] + 2.0 * young[2]) / n.max(1e-9) / 1.35).clamp(0.0, 1.0);
    let education = 0.75 * schooled + 0.25 * (g("spend_education") / 0.055).clamp(0.0, 1.3) + c.institutions.effect("education");
    let crime = k.base - k.rich * rich + k.jobless[0] * (c.econ.m.unemployment - k.jobless[1]) + k.unequal[0] * (c.econ.m.gini - k.unequal[1]) + k.shadow * c.econ.m.shadow_share - k.police[0] * (g("spend_police") - k.police[1]) - k.honest * c.honesty() - c.bureaus.guard - k.powers * g("police_powers") - r.severity * g("sentencing") - k.gangs * g("organized_crime_focus") + c.econ.x.shadow.turf - k.drug_programme * program(c, "anti_drug").0 + k.guns * g("gun_rights") + k.damage * damage + crate::towns::crime(c, town_rules(d)) + f.youth_crime * folk::young_men(c) + c.institutions.effect("crime");
    [education, crime]
}
pub fn anchor(c: &mut Country, d: &GameData, p: &P, r: &PrisonRules, f: &FolkRules) {
    let v = raw(c, d, p, r, f);
    let s = &mut c.society;
    s.anchor = Some([0.0, s.education - v[0], s.crime - v[1]]);
}

fn institutions(c: &mut Country, d: &GameData, p: &P, r: &PrisonRules, f: &FolkRules) {
    if c.society.anchor.is_none() { anchor(c, d, p, r, f); }
    let v = raw(c, d, p, r, f);
    let rule = crate::rules::crime_rules(d);
    let s = &mut c.society;
    let k = s.anchor.unwrap_or_default();
    let (education, crime) = ((v[0] + k[1]).clamp(0.0, 1.0), (v[1] + k[2]).clamp(rule.goal_least, 1.0));
    if s.ills.body.ready { s.health += (((s.ills.body.calm - 50.0) / 35.0).clamp(0.05, 1.0) - s.health) / 12.0; }
    s.education += (education - s.education) / 90.0;
    let bite = if s.prisons.bite > 0.0 { s.prisons.bite } else { 1.0 };
    let free = s.crime / bite;
    s.crime = ((free + (crime - free) / rule.months) * bite).clamp(r.crime_bound[0], r.crime_bound[1]);
    for r in &mut c.regions { r.pop.health += (s.health * (1.0 - 0.5 * r.damage) - r.pop.health) / 24.0; }
}

pub fn moved(r: &mut Region, land: f64, trade: f64) {
    if r.econ.own.seen == [0.0; 2] { return; }
    let active: f64 = r.groups.iter().enumerate().filter(|(k, _)| *k != GroupKind::Students.i() && *k != GroupKind::Retirees.i() && *k != GroupKind::Jobless.i()).map(|(_, g)| g.size).sum::<f64>().max(1e-9);
    let seen = &mut r.econ.own.seen;
    seen[0] = (seen[0] - land / active).max(1e-9);
    seen[1] += trade / active;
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

pub(crate) fn internal(c: &mut Country) {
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

