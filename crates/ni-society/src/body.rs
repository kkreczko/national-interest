use crate::{P, mortality, program};
use ni_core::prelude::*;
use std::collections::BTreeMap;

type Row = [f64; 9];
const MIX: [Row; AGE_BANDS] = [
    [0.01, 0.01, 0.005, 0.01, 0.72, 0.0, 0.0, 0.055, 0.19], [0.03, 0.10, 0.01, 0.02, 0.46, 0.0, 0.0, 0.27, 0.11], [0.05, 0.10, 0.01, 0.02, 0.38, 0.0, 0.0, 0.32, 0.12],
    [0.06, 0.07, 0.01, 0.02, 0.22, 0.001, 0.02, 0.49, 0.11], [0.07, 0.07, 0.015, 0.02, 0.20, 0.002, 0.035, 0.48, 0.11], [0.09, 0.08, 0.02, 0.02, 0.24, 0.002, 0.045, 0.39, 0.115],
    [0.12, 0.11, 0.025, 0.02, 0.25, 0.002, 0.05, 0.30, 0.125], [0.16, 0.15, 0.03, 0.022, 0.22, 0.002, 0.05, 0.235, 0.13], [0.21, 0.19, 0.035, 0.027, 0.18, 0.002, 0.045, 0.175, 0.135],
    [0.26, 0.23, 0.042, 0.035, 0.135, 0.001, 0.035, 0.125, 0.14], [0.29, 0.26, 0.048, 0.045, 0.105, 0.001, 0.025, 0.09, 0.135], [0.32, 0.27, 0.055, 0.058, 0.085, 0.001, 0.018, 0.065, 0.13],
    [0.35, 0.265, 0.06, 0.07, 0.075, 0.001, 0.011, 0.048, 0.12], [0.37, 0.245, 0.062, 0.08, 0.072, 0.001, 0.007, 0.038, 0.125], [0.39, 0.215, 0.06, 0.09, 0.072, 0.001, 0.004, 0.032, 0.136],
    [0.41, 0.175, 0.055, 0.095, 0.075, 0.001, 0.002, 0.028, 0.159], [0.43, 0.10, 0.045, 0.085, 0.085, 0.002, 0.001, 0.027, 0.225],
];
const SMOKE: Row = [0.17, 0.25, 0.08, 0.45, 0.04, 0.0, 0.0, 0.0, 0.04];
const DRINK: Row = [0.03, 0.05, 0.02, 0.0, 0.04, 0.10, 0.50, 0.18, 0.12];
const WEIGHT: Row = [0.13, 0.05, 0.60, 0.04, 0.02, 0.02, 0.0, 0.0, 0.08];
const AIR: Row = [0.18, 0.04, 0.08, 0.28, 0.08, 0.0, 0.0, 0.0, 0.02];
const WORLD: [f64; 4] = [0.21, 5.5, 0.095, 32.0];
const CARED: Row = [0.45, 0.35, 0.50, 0.30, 0.60, 0.35, 0.30, 0.25, 0.40];
const POOR: Row = [0.10, 0.0, 0.10, 0.15, 0.55, 0.10, 0.10, 0.20, 0.20];
const YEARS: Row = [0.0045, 0.001, 0.0062, 0.005, 0.012, 0.016, 0.004, 0.010, 0.053];
const OLDER: Row = [1.6, 1.6, 1.3, 1.2, -0.2, 0.0, 0.0, 0.2, 0.9];
const SLOPE: Row = [0.22, 0.10, 0.20, 0.25, 0.45, 0.15, 0.30, 0.30, 0.15];
const AT_WORK: Row = [0.5, 0.6, 0.6, 0.6, 0.6, 1.25, 1.5, 1.1, 0.7];
const LOW: [f64; 10] = [1.0, 0.9, 1.05, 0.85, 0.9, 0.9, 0.9, 1.2, 1.05, 2.1];
const COST: [f64; 7] = [0.0025, 0.0006, 0.002, 0.001, 0.004, 0.0002, 0.004];
pub const DOWN: f64 = 0.08;

struct Book { starts: BTreeMap<i32, BTreeMap<String, Vec<f64>>> }
fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        let v = d.extra("society/health.json").unwrap_or_default();
        let starts = v["starts"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, serde_json::from_value(t.clone()).ok()?))).collect();
        Book { starts }
    })
}
fn facts(d: &GameData, iso: &str, year: i32) -> Vec<f64> {
    let all = &book(d).starts;
    let near = all.iter().filter(|x| x.1.contains_key(iso)).min_by_key(|x| (x.0 - year).abs());
    near.and_then(|x| x.1.get(iso)).cloned().unwrap_or_else(|| vec![0.3, 0.6, 0.1, 9.0, 17.0, 0.04, 0.21, 5.5, 32.0, 0.08, 0.85, 0.85, 0.005, 0.6, 1.2, 0.7, 5.0, 0.08, 1.8, 3.8, 0.9, 0.8, 0.35, 2900.0])
}

fn crowd(c: &Country) -> [f64; AGE_BANDS] { let mut n = [0.0; AGE_BANDS]; for r in &c.regions { for (x, a) in n.iter_mut().zip(&r.pop.ages) { *x += a.iter().sum::<f64>(); } } n }
fn shared(share: f64, size: f64, world: f64, ratio: f64) -> f64 { let k = (share * (size / world).clamp(0.1, 2.2)).min(0.85); (1.0 + k * (ratio - 1.0)).max(0.12) }

fn causes(n: &[f64; AGE_BANDS], m: &[f64; AGE_BANDS], f: &Burden) -> Vec<Row> {
    let sizes = [f.fact("smoke"), f.fact("alcohol"), f.fact("diabetes"), f.fact("pm25")];
    let lean: Row = std::array::from_fn(|k| [SMOKE, DRINK, WEIGHT, AIR].iter().zip(sizes).zip(WORLD).map(|((t, v), w)| (1.0 + t[k] * (v / w - 1.0)).max(0.15)).product());
    let (mut germs, mut hurt) = (1.0, 1.0);
    let mut out = vec![[0.0; 9]; AGE_BANDS];
    for _ in 0..60 {
        let (mut all, mut a, mut b) = (0.0, 0.0, 0.0);
        for i in 0..AGE_BANDS {
            let w: Row = std::array::from_fn(|k| MIX[i][k] * match k { 4 => germs, 7 => hurt, _ => lean[k] });
            let sum: f64 = w.iter().sum();
            out[i] = w.map(|x| x / sum);
            all += n[i] * m[i];
            a += n[i] * m[i] * out[i][4];
            b += n[i] * m[i] * out[i][7];
        }
        let odds = |x: f64| { let x = x.clamp(0.005, 0.95); x / (1.0 - x) };
        germs *= odds(f.fact("comm")) / odds(a / all.max(1e-12));
        hurt *= odds(f.fact("injury")) / odds(b / all.max(1e-12));
    }
    out
}

fn wealth(c: &Country) -> f64 { (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0).max(200.0) }
pub fn init(c: &mut Country, d: &GameData, now: Date) {
    let n = crowd(c);
    let mut b = Burden { since: now, facts: facts(d, &c.iso3, now.year()), ..Default::default() };
    let people = n.iter().sum::<f64>().max(1e-9);
    let passed = (now.month() - 1) as f64 / 12.0;
    let f = &c.society.folk;
    let m = mortality::level(f, passed);
    b.mix = causes(&n, &m, &b);
    b.rates = b.mix.iter().zip(m).map(|(x, m)| x.map(|s| s * m)).collect();
    b.toll = b.rates.clone();
    let life = mortality::expected(&f.dying, f.sons);
    (b.life, b.life0, b.calm) = (life, life, life);
    (b.now, b.late, b.risk) = ([1.0; 10], [1.0; 10], [1.0; 9]);
    b.dead = std::array::from_fn(|k| n.iter().zip(&b.rates).map(|(a, r)| a * r[k]).sum());
    b.suicides = b.fact("suicide") / 1e5 * people;
    b.killed = vec![0.0; AGE_BANDS];
    (b.medics, b.trainees) = (1.0, 1.0);
    b.eaten = b.fact("kcal");
    let k = ((wealth(c) / 1000.0).ln() / 4.2).clamp(0.0, 1.0);
    b.tools = [0.1 + 0.6 * k, b.fact("dpt"), 0.05 + 0.5 * k, 0.4, 0.4, 0.2 + 0.4 * k, 0.05 + 0.2 * (1.0 - k)];
    b.tools0 = b.tools;
    c.society.death_k = 1.0;
    c.society.ills.body = b;
}

pub fn groups(c: &Country) -> ([f64; 10], [f64; 10]) {
    let (mut size, mut money) = ([0.0; 10], [0.0; 10]);
    for r in &c.regions { for (k, g) in r.groups.iter().enumerate().take(10) { size[k] += g.size; money[k] += g.income * g.size; } }
    (size, std::array::from_fn(|k| if size[k] > 1e-9 { money[k] / size[k] } else { 0.0 }))
}
fn per(c: &Country, d: &GameData, goods: &[(&str, f64)]) -> f64 {
    let hidden = &c.econ.x.shadow.black_market;
    goods.iter().filter_map(|(k, w)| d.find_good(k).map(|g| w * (c.econ.demand.get(g.i()).copied().unwrap_or(0.0) + hidden.get(g.i()).copied().unwrap_or(0.0)))).sum::<f64>() / c.population().max(1e-9)
}
fn ratio(now: f64, start: f64) -> f64 { if start > 1e-12 && now.is_finite() { (now / start).clamp(0.02, 8.0) } else { 1.0 } }
fn own_part(c: &Country) -> f64 { c.institutions.list.get("health").map_or(0.0, |i| { let loss = if i.base > 0.02 { 1.0 - i.service / i.base } else { 0.0 }; -0.38 * if loss < 0.0 { (0.6 * loss).max(-0.6) } else { loss.min(1.0) } }) }

fn drivers(c: &Country, d: &GameData, p: &P) -> BTreeMap<String, f64> {
    let m = &c.econ.m;
    let people = c.population().max(1e-9);
    let damage = c.regions.iter().map(|r| r.damage * r.pop.total()).sum::<f64>() / people;
    let service = c.institutions.list.get("health").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).max(0.02) } else { 1.0 });
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let work = (p.get(c, "working_week") / 40.0).powf(1.2) * (1.25 - 0.5 * p.get(c, "union_rights"));
    [("income", m.gdp_real / people), ("cigarettes", per(c, d, &[("cigarettes", 1.0)])), ("alcohol", per(c, d, &[("alcohol", 1.0)])), ("cannabis", per(c, d, &[("cannabis", 1.0)])), ("coal", per(c, d, &[("coal", 1.0)])), ("fuel", per(c, d, &[("motor_fuels", 1.0)])),
        ("money", (p.get(c, "spend_health") * funded + program(c, "health").0).max(0.0005)), ("service", service), ("damage", damage), ("green", p.get(c, "environment_regulation")), ("dry", p.get(c, "alcohol_control")), ("work", work),
        ("prevent", p.get(c, "public_health")), ("wages", p.get(c, "public_wages")), ("tech", c.tech.effect("health").max(0.1)), ("cohesion", c.society.cohesion), ("safety", p.get(c, "unemployment_benefit") + 0.5 * p.get(c, "social_assistance")), ("rest", c.institutions.effect("health") - own_part(c)), ("graduates", c.society.graduates[1]), ("crime", c.society.crime)]
        .into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

pub fn uprooted(c: &Country) -> f64 { let r = &c.society.refuge; ((r.displaced + (0.15 + 0.5 * crate::pact::needy(c)) * r.guests()) / c.population().max(1e-9)).clamp(0.0, 0.6) }

fn expose(c: &mut Country, d: &GameData, p: &P, now: Date, war: bool) {
    let v = drivers(c, d, p);
    let years = now.months_since(c.society.ills.body.since) as f64 / 12.0;
    let effect = |k: &str| c.institutions.effect(k);
    let (smoke, drink, diet, air, mental) = (effect("smoke"), effect("drink"), effect("diet"), effect("air"), effect("mind"));
    let hidden = |k: &str| { let g = d.find_good(k).map_or(0, |g| g.i()); let h = c.econ.x.shadow.black_market.get(g).copied().unwrap_or(0.0); h / (h + c.econ.demand.get(g).copied().unwrap_or(0.0)).max(1e-12) };
    let poison = hidden("alcohol");
    let (lock, fear) = (c.society.response.lockdown, c.society.response.fear);
    let moved = uprooted(c);
    let jobless = c.econ.m.unemployment;
    let resist = c.society.ills.resistance - c.society.ills.resistance0;
    let (size, _) = groups(c);
    let incomes: [f64; 10] = { let mut s = [0.0; 10]; for r in &c.regions { for (k, g) in r.groups.iter().enumerate().take(10) { if g.income_ref > 0.0 { s[k] += g.size * (g.income / g.income_ref - 1.0).clamp(-0.5, 0.3); } } } std::array::from_fn(|k| s[k] / size[k].max(1e-9)) };
    let rules = folk_rules(d);
    let mut learnt = c.society.folk.learnt;
    let b = &mut c.society.ills.body;
    let fresh = b.start.is_empty();
    let people = size.iter().sum::<f64>().max(1e-9);
    if fresh { b.start = v.clone(); b.usual = jobless; b.long = 0.75 * jobless * (jobless / (jobless + 0.09)); b.start.insert("long".into(), b.long); }
    else if (people / b.at("people").max(1e-9)).ln().abs() > 0.04 { for k in ["income", "cigarettes", "alcohol", "cannabis", "coal", "fuel"] { let past = b.at(&format!("past_{k}")); if past > 0.0 && v[k] > 0.0 { let s = b.at(k) * v[k] / past; b.start.insert(k.into(), s); } } }
    b.start.insert("people".into(), people);
    for k in ["income", "cigarettes", "alcohol", "cannabis", "coal", "fuel"] { b.start.insert(format!("past_{k}"), v[k]); }
    let r = |k: &str| ratio(v[k], b.start.get(k).copied().unwrap_or(0.0));
    let gap = |k: &str| v[k] - b.start.get(k).copied().unwrap_or(v[k]);
    let rich = r("income");
    let prevent = v["prevent"];
    let need = b.need.max(0.2);
    b.medics += b.medics * (0.033 / 12.0) * (b.trainees - 1.0) + b.medics * (0.05 * (b.tools[4] - b.tools0[4]) + 0.02 * gap("wages")).clamp(-0.06, 0.03) / 12.0;
    b.medics = b.medics.clamp(0.1, 4.0);
    b.trainees += ((1.0 + 1.2 * (b.tools[3] - b.tools0[3]) + 0.4 * (r("graduates") - 1.0)).clamp(0.1, 2.5) - b.trainees) / 72.0;
    let quality = r("money").powf(0.35) * rich.powf(0.2) * b.medics.powf(0.3) * r("service").powf(0.8) * (1.0 + 0.12 * (b.tools[0] - b.tools0[0])) / need.powf(0.25) * (1.0 - 0.5 * (gap("damage")).clamp(0.0, 0.9));
    learnt += ((rules.field * years + r("tech").ln()).max(0.0) / (rules.field + rules.finds) - learnt) / 12.0;
    let taught = (r("service") * r("money").powf(0.35)).clamp(0.0, 1.5) / 12.0;
    let grown = 0.015 * (1.0 - b.fact("diabetes") * b.now[2] / 0.25).clamp(-0.2, 1.0) * (1.25 - 0.5 * prevent);
    let goal = [
        ratio(v["cigarettes"], b.at("cigarettes")) / rich.powf(0.6) * (-(0.010 + 0.012 * prevent) * years).exp() * (1.0 + smoke).clamp(0.1, 1.5),
        ratio(v["alcohol"], b.at("alcohol")) / rich.powf(0.75) * (1.0 + drink - 0.25 * gap("dry")).clamp(0.1, 1.5) * (1.0 + 1.5 * poison),
        rich.powf(0.25) * (grown * years).exp() * (1.0 + diet - 0.15 * gap("prevent")).clamp(0.4, 1.4) / (1.0 + 0.6 * (r("tech") - 1.0).max(0.0)),
        (0.25 + 0.45 * ratio(v["coal"], b.at("coal")) + 0.30 * ratio(v["fuel"], b.at("fuel"))) * (1.0 + air - 0.5 * gap("green")).clamp(0.3, 1.6),
        rich.powf(if rich < 1.0 { -0.6 } else { -rules.richer }).clamp(0.15, 3.0) * (1.0 + 2.0 * gap("damage").max(0.0) + 1.5 * moved),
        1.0 / quality.clamp(0.4, 5.0),
        (-rules.pace[12] * learnt).exp(),
        1.0, r("work"), (1.0 + 1.6 * resist).max(0.5),
    ];
    let pace = [18.0, 9.0, 60.0, 24.0, 48.0, 18.0, 12.0, 1.0, 12.0, 6.0];
    let slow = [180.0, 36.0, 60.0, 60.0, 48.0, 18.0, 12.0, 1.0, 12.0, 6.0];
    for i in 0..10 { if i == 7 { continue; } let g = goal[i].clamp(0.05, 8.0); b.now[i] += (g - b.now[i]) / pace[i]; b.late[i] += (b.now[i] - b.late[i]) / slow[i]; }

    b.long += (0.75 * jobless * (jobless / (jobless + 0.09)) - b.long) / 18.0;
    b.usual += (jobless - b.usual) / 60.0;
    let slump = (jobless - b.usual).clamp(-0.08, 0.3);
    let worn = (b.long - b.at("long")).clamp(-0.1, 0.3);
    let alone = (b.at("cohesion") - v["cohesion"]).clamp(-0.4, 0.6);
    let shield = (1.5 - 1.2 * v["safety"]).clamp(0.5, 1.6);
    let smoked = trade_rules(d).gloom(ratio(v["cannabis"], b.start.get("cannabis").copied().unwrap_or(0.0)));
    let common = smoked + 0.9 * alone + 1.3 * gap("damage").max(0.0) + 0.12 * f64::from(war) + 0.5 * moved + 0.25 * lock + 0.2 * fear - 0.45 * (b.tools[2] - b.tools0[2]) - 0.35 * (1.0 - b.now[5]).clamp(-1.0, 0.6) - mental + 0.9 * b.starved / size.iter().sum::<f64>().max(1e-9) * 100.0;
    for k in 0..10 {
        let own = match k { 9 => 2.2 * worn + 0.6 * slump, 8 => 0.3 * slump, 7 => 1.2 * slump + 0.8 * worn, _ => 1.4 * slump + 1.2 * worn } * shield + 0.8 * (-incomes[k]).max(0.0);
        let goal = DOWN * LOW[k] * (common + own).clamp(-0.6, 1.4).exp();
        if fresh || b.mind[k] <= 0.0 { b.mind[k] = DOWN * LOW[k]; }
        b.strain[k] = own;
        b.mind[k] += (goal - b.mind[k]) / if goal > b.mind[k] { 8.0 } else { 36.0 };
    }
    let mind = b.mind.iter().zip(&size).map(|(m, s)| m * s).sum::<f64>() / size.iter().sum::<f64>().max(1e-9);
    if fresh { b.start.insert("mind".into(), mind); }
    b.now[7] = ratio(mind, b.at("mind"));
    b.start.insert("slump".into(), slump);
    b.start.insert("cannabis_mind".into(), smoked);
    b.start.insert("worn".into(), worn);
    b.start.insert("shield".into(), shield);
    b.start.insert("crime_now".into(), v["crime"]);
    b.start.insert("damage_now".into(), v["damage"]);
    b.start.insert("rest_now".into(), v["rest"]);
    c.society.folk.learnt = learnt;
    c.society.folk.taught += taught;
}
fn crowd_size(s: &[f64; 10]) -> f64 { s.iter().sum::<f64>().max(1e-9) }

fn weigh(b: &Burden, addiction: f64, germs: [f64; 2]) -> Vec<[f64; 10]> {
    let sizes = [b.fact("smoke"), b.fact("alcohol"), b.fact("diabetes"), b.fact("pm25")];
    let rest = (-3.3 * (b.at("rest_now") - b.at("rest"))).exp();
    (0..9).map(|c| {
        let mut w = [0.0; 10];
        for (i, x) in habits(b, c).iter().enumerate() { w[i] = shared([SMOKE, DRINK, WEIGHT, AIR][i][c], sizes[i], WORLD[i], *x).ln(); }
        w[4] = POOR[c] * b.now[4].ln();
        w[5] = CARED[c] * b.now[5].ln() + rest.ln();
        w[7] = match c { 5 => b.now[7].ln(), 0 => 0.06 * b.now[7].ln(), 6 => 0.45 * addiction.max(0.05).ln(), 7 => 0.25 * b.now[7].ln() + 0.8 * (b.at("crime_now") - b.at("crime")) + 1.5 * (b.at("damage_now") - b.at("damage")).max(0.0), _ => 0.0 };
        w[8] = match c { 7 => 0.25 * b.now[8].ln(), 0 => 0.05 * b.now[8].ln(), _ => 0.0 };
        w[9] = match c { 4 => { let part = (germs[0] / b.at("infect").max(1e-6)).clamp(0.0, 0.8); let rest = w[..9].iter().sum::<f64>().clamp(-2.3, 2.3).exp(); 0.5 * b.now[9].ln() + (1.0 - part + part * germs[1] / germs[0].max(1e-9) / rest).max(0.05).ln() } 8 | 1 => 0.08 * b.now[9].ln(), _ => 0.0 };
        w
    }).collect()
}
fn habits(b: &Burden, c: usize) -> [f64; 4] { [match c { 1 | 3 => b.late[0], _ => b.now[0] }, if c == 8 || c == 1 { b.late[1] } else { b.now[1] }, b.now[2], b.late[3]] }
fn settle(b: &Burden, f: &Folk, rules: &FolkRules, why: &[[f64; 10]], passed: f64) -> mortality::Toll {
    let sizes = [b.fact("smoke"), b.fact("alcohol"), b.fact("diabetes"), b.fact("pm25")];
    let plain: Row = std::array::from_fn(|q| why[q][7] + why[q][8] + why[q][9]);
    let social: Row = std::array::from_fn(|q| why[q][4] + why[q][5]);
    let habit = |q: usize, fade: f64| habits(b, q).iter().enumerate().map(|(i, x)| shared([SMOKE, DRINK, WEIGHT, AIR][i][q] * fade, sizes[i], WORLD[i], *x).ln()).sum::<f64>();
    mortality::toll(b, f, rules, &|q, fade| habit(q, fade) + plain[q], &social, passed)
}

pub fn suicide(b: &Burden) -> f64 {
    let at = |k: &str| b.at(k);
    (0.35 * at("slump") * at("shield") + 0.5 * at("worn") * at("shield") + 0.45 * b.now[7].max(0.1).ln() + 0.3 * shared(0.25, b.fact("alcohol"), WORLD[1], b.now[1]).ln() + 0.35 * b.now[5].max(0.1).ln() + 0.5 * b.now[6].max(0.1).ln()).clamp(-1.6, 1.8).exp()
}

pub fn rates(b: &Burden) -> [f64; AGE_BANDS] { std::array::from_fn(|i| b.toll.get(i).map_or(0.0, |r| r.iter().sum())) }

pub(crate) fn month(c: &mut Country, d: &GameData, p: &P, now: Date, war: bool, germs: [f64; 2]) {
    if !c.society.ills.body.ready || c.society.ills.body.mix.is_empty() {
        if c.society.ills.body.mix.is_empty() { init(c, d, now); }
        c.society.ills.body.ready = true;
        c.society.ills.body.need = 1.0;
    }
    expose(c, d, p, now, war);
    let (size, money) = groups(c);
    let addiction = c.society.ills.addiction;
    let n = crowd(c);
    let people = n.iter().sum::<f64>().max(1e-9);
    let k = c.society.death_k;
    let covered: [f64; 10] = c.institutions.list.get("health").map_or([0.9; 10], |i| i.covered.map(|x| (x * i.quality.max(0.05)).clamp(0.02, 1.2)));
    let rules = folk_rules(d);
    let passed = (now.month() - 1) as f64 / 12.0;
    let f = &mut c.society.folk;
    let b = &mut c.society.ills.body;
    b.rates = b.mix.iter().zip(mortality::level(f, passed)).map(|(x, m)| x.map(|s| s * m)).collect();
    if !b.start.contains_key("infect") { let x = n.iter().zip(&b.rates).map(|(a, r)| a * r[4]).sum::<f64>() / people * 1000.0; b.start.insert("infect".into(), x); }
    let mut why = weigh(b, addiction, germs);
    let toll = settle(b, f, rules, &why, passed);
    let sum = |v: &[Row], q: usize| n.iter().zip(v).map(|(a, r)| a * r[q]).sum::<f64>();
    let risk: Row = std::array::from_fn(|q| (sum(&toll.bands, q) / sum(&b.rates, q).max(1e-12)).clamp(0.02, 20.0));
    for (w, x) in why.iter_mut().zip(risk) { w[6] = x.ln() - w.iter().sum::<f64>(); }
    b.risk = risk;
    b.why = why;
    b.toll = toll.bands;
    b.calm = mortality::expected(&toll.ages, f.sons);
    let hit = mortality::with(&toll.ages, |g| { let i = if g < 2 { 0 } else { (g - 1).min(AGE_BANDS - 1) }; b.killed.get(i).copied().unwrap_or(0.0) / n[i].max(1e-9) });
    b.life = mortality::expected(&hit, f.sons);
    f.now = toll.ages;
    b.killed.iter_mut().for_each(|x| *x *= 1.0 - 1.0 / 12.0);
    let dead: Row = std::array::from_fn(|q| n.iter().zip(&b.toll).map(|(a, r)| a * r[q]).sum::<f64>() * k);
    for q in 0..9 { b.dead[q] += (dead[q] - b.dead[q]) / 6.0; }
    if !b.start.contains_key("suicide") { let x = b.suicides / people; b.start.insert("suicide".into(), x); }
    let killing = b.at("suicide") * people * suicide(b);
    b.suicides += (killing.min(0.9 * dead[7]) - b.suicides) / 6.0;

    let old = n[10..].iter().sum::<f64>() / people;
    let mean = money.iter().zip(&size).map(|(a, s)| a * s).sum::<f64>() / crowd_size(&size);
    let reach = covered.iter().zip(&size).map(|(a, s)| a * s).sum::<f64>() / crowd_size(&size);
    let mind0 = b.at("mind").max(1e-6);
    let ages = |g: usize| match g { 8 => 3.0, 7 => 0.25, _ => 0.75 };
    let raw: Vec<Row> = (0..10).map(|g| std::array::from_fn(|q| {
        let poor = if mean > 0.0 && money[g] > 0.0 { (money[g] / mean).clamp(0.15, 6.0).powf(-SLOPE[q]) } else { 1.0 };
        let cared = (reach / covered[g]).clamp(0.5, 4.0).powf(CARED[q] * 0.6);
        let aged = if OLDER[q] > 0.5 { f64::powf(ages(g), OLDER[q].min(1.0)) } else { 1.0 };
        let mind = if q == 5 { b.mind[g] / mind0 } else if q == 6 { (b.mind[g] / mind0).powf(0.7) } else { 1.0 };
        poor * cared * aged * mind
    })).collect();
    let ill: Row = std::array::from_fn(|q| YEARS[q] * (old / 0.24).max(0.2).powf(OLDER[q] * 0.7) * risk[q].powf(if q == 5 { 1.0 } else { 0.7 }) * if q == 5 { mind0 / DOWN } else { 1.0 });
    let lost: Row = std::array::from_fn(|q| n.iter().zip(&b.toll).enumerate().map(|(i, (a, r))| a * r[q] * (86.0 - (i as f64 * 5.0 + 2.5)).max(6.0)).sum::<f64>() * k / people);
    b.load = (0..10).map(|g| std::array::from_fn(|q| { let avg = (0..10).map(|j| raw[j][q] * size[j]).sum::<f64>() / crowd_size(&size); (ill[q] + lost[q]) * raw[g][q] / avg.max(1e-9) })).collect();
    let total: f64 = ill.iter().sum::<f64>();
    b.healthy = b.life * (1.0 - total * 1.15).clamp(0.5, 0.98);
    let need = (0..9).map(|q| ill[q] + 0.35 * lost[q]).sum::<f64>();
    if !b.start.contains_key("need") { b.start.insert("need".into(), need); }
    b.need += (ratio(need, b.at("need")) - b.need) / 12.0;
    let idle: f64 = (0..9).map(|q| ill[q] * AT_WORK[q]).sum::<f64>() / (old / 0.24).max(0.2).powf(0.35);
    if !b.start.contains_key("idle") { b.start.insert("idle".into(), idle); }
    let gone = (idle - b.at("idle")).clamp(-0.05, 0.2);
    b.unfit = 0.45 * gone;
    b.sick = 0.3 * gone;
    c.econ.x.unfit = b.unfit;
    c.econ.x.sick = b.sick;
}

pub(crate) fn bill(c: &mut Country, p: &P) {
    let gdp = c.econ.m.gdp;
    let b = &c.society.ills.body;
    let extra: f64 = (0..7).map(|i| COST[i] * (b.tools[i] - b.tools0[i])).sum::<f64>() * gdp / 12.0;
    let (unfit, people) = (b.unfit, c.population().max(1e-9));
    let work: f64 = c.regions.iter().map(|r| r.pop.aged(15, 65)).sum();
    let pension = (unfit * work * p.get(c, "pension_level") * c.econ.m.gdp / people / 12.0 * 0.45).max(-0.002 * gdp / 12.0);
    let gov = c.econ.gov;
    let mut paid = 0.0;
    if extra.abs() > 1e-9 * gdp {
        for r in &c.regions { if let Some(a) = r.econ.small_acc { let v = extra * r.pop.total() / people; paid += if v > 0.0 { c.econ.ledger.pay(gov, a, v, Flow::Program) } else { -c.econ.ledger.pay(a, gov, -v, Flow::Program) }; } }
        c.econ.x.enter("health_tools", -paid, Flow::Program);
    }
    let mut out = 0.0;
    if pension > 1e-9 * gdp {
        for r in &c.regions { out += c.econ.ledger.pay(gov, r.groups[GroupKind::Jobless.i()].acc, pension * r.pop.total() / people, Flow::SocialAid); }
        c.econ.x.enter("disability", -out, Flow::SocialAid);
    }
    c.society.ills.body.paid = paid + out;
}

pub fn felt(c: &Country, k: usize) -> f64 {
    let b = &c.society.ills.body;
    if !b.ready || b.load.len() < 10 || !b.start.contains_key("need") { return 0.0; }
    let mind = (b.mind[k] / (DOWN * LOW[k]) - 1.0).clamp(-0.4, 1.5);
    -0.05 * mind - 0.35 * b.hungry[k].min(0.5) + 0.012 * (b.life - b.at("life_past")).clamp(-4.0, 1.5) * f64::from(b.start.contains_key("life_past"))
}
pub fn anger(c: &Country, k: usize) -> f64 {
    let b = &c.society.ills.body;
    if !b.ready { return 0.0; }
    0.05 * (b.mind[k] / (DOWN * LOW[k]) - 1.0).clamp(0.0, 1.5) + 0.25 * b.hungry[k].min(0.6)
}
pub fn remember(b: &mut Burden) { let x = b.at("life_past"); let next = if x <= 0.0 { b.life } else { x + (b.life - x) / 48.0 }; b.start.insert("life_past".into(), next); }
pub fn fitness(c: &Country) -> f64 { c.society.ills.body.fitness() }
pub fn cost(tool: usize) -> f64 { COST[tool] }
pub fn shift(c: &mut Country, years: f64) -> f64 {
    let f = &mut c.society.folk;
    let b = &mut c.society.ills.body;
    if !b.ready || f.now[0].len() != LIFE_AGES { return 0.0; }
    let before = mortality::expected(&f.now, f.sons);
    let goal = (before + years).clamp(20.0, 95.0);
    let (mut lo, mut hi) = (0.02f64, 60.0f64);
    let times = |k: f64| f.now.clone().map(|v| v.iter().map(|x| x * k).collect::<Vec<f64>>());
    for _ in 0..60 { let mid = (lo * hi).sqrt(); if mortality::expected(&times(mid), f.sons) > goal { lo = mid; } else { hi = mid; } }
    let k = (lo * hi).sqrt();
    for v in f.dying.iter_mut().chain(&mut f.best).chain(&mut f.now) { v.iter_mut().for_each(|x| *x *= k); }
    for r in b.rates.iter_mut().chain(&mut b.toll) { r.iter_mut().for_each(|x| *x *= k); }
    b.calm = goal;
    c.society.health = ((goal - 50.0) / 35.0).clamp(0.05, 1.0);
    goal - before
}
