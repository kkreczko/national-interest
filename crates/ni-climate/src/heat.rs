use crate::{stat::*, weather::probability};
use ni_core::{model::climate::Heat, prelude::*};
use EntityRef as E;

#[derive(serde::Deserialize)]
pub struct Work { pub line: [f64; 3], pub spread: f64, pub vapour: [f64; 3], pub inside: f64, pub noon: f64, pub deviation: f64, pub felt: [f64; 3], pub pace: f64 }
#[derive(serde::Deserialize)]
pub struct Death { pub line: f64, pub spread: f64, pub rate: f64, pub poor: f64, pub fall: f64, pub causes: [[f64; 9]; 2], pub told: f64 }
#[derive(serde::Deserialize)]
pub struct Fear { pub line: f64, pub weight: f64 }
#[derive(serde::Deserialize)]
pub struct Table { pub crops: [[f64; 2]; 3], pub least: f64, pub fear: Fear, pub work: Work, pub death: Death }
pub fn table(d: &GameData) -> &'static Table { d.table(|d| serde_json::from_value(d.extra("climate/heat.json").expect("missing data/climate/heat.json")).expect("bad file data/climate/heat.json")) }

pub fn above(mean: f64, line: f64, spread: f64) -> f64 {
    if spread <= 1e-6 { return (mean - line).max(0.0); }
    let z = (mean - line) / spread;
    (mean - line) * probability(-z) + spread * 0.398_942_28 * (-z * z / 2.0).exp()
}

const DAYS: [(f64, f64); 5] = [(-1.5, 0.1), (-0.75, 0.23), (0.0, 0.34), (0.75, 0.23), (1.5, 0.1)];

pub fn lost(t: &Work, temp: f64, wet: f64, effort: usize) -> f64 {
    let (damp, noon) = if effort == 2 { (0.0, t.noon) } else { (t.inside, 0.5 * t.noon) };
    let damp = (t.vapour[0] + t.vapour[1] * wet.clamp(0.0, 1.0)).min(t.vapour[2]) - damp;
    DAYS.iter().map(|(z, part)| {
        let day = temp + z * t.deviation;
        let steam = damp * 6.105 * (17.27 * day / (237.7 + day)).exp();
        let part = part * 0.5;
        [noon, 0.5 * noon].iter().map(|up| part * probability((t.line[effort] - t.felt[0] * (day + up) - t.felt[1] * steam - t.felt[2]) / t.spread)).sum::<f64>()
    }).sum()
}
pub fn days(t: &Death, temp: f64) -> f64 { 365.25 / 12.0 * probability((t.line - temp) / t.spread) }

fn spread(c: &mut Country, t: &Death, share: f64) {
    let mut n = [0.0; AGE_BANDS];
    for r in &c.regions { for (x, a) in n.iter_mut().zip(&r.pop.ages) { *x += a.iter().sum::<f64>(); } }
    let b = &mut c.society.ills.body;
    if b.toll.len() != AGE_BANDS { return; }
    let lean = |i: usize| t.causes[usize::from(i >= 12)];
    let (mut all, mut hit) = (0.0, 0.0);
    for (i, row) in b.toll.iter().enumerate() { for q in 0..9 { let x = n[i] * row[q] / (1.0 + b.hot.get(i).map_or(0.0, |h| h[q])); all += x; hit += x * lean(i)[q]; } }
    let k = share * all / hit.max(1e-12);
    b.hot = (0..AGE_BANDS).map(|i| lean(i).map(|x| x * k)).collect();
}

pub fn month(w: &mut World, ctx: &Ctx, st: &Stat) {
    let t = table(ctx.data);
    let m = w.date.month() as usize - 1;
    let (warming, date) = (w.climate.warming, w.date);
    if w.climate.heat.len() != w.countries.len() { w.climate.heat.resize(w.countries.len(), Heat::default()); }
    for c in 0..w.countries.len() {
        if !w.countries[c].alive() { continue; }
        let def = &ctx.data.countries[c];
        let care = w.climate.care.get(c).map_or(0.0, |x| x.income0);
        let grown = if care > 0.0 { (w.countries[c].econ.m.gdp_real / w.countries[c].population().max(1e-9) / care).clamp(0.2, 8.0) } else { 1.0 };
        let deadly = t.death.rate * (def.ind("gdp_pc_ppp").max(400.0) * grown / t.death.poor).max(1.0).powf(-t.death.fall);
        let (mut people, mut hot, mut dead, mut extra, mut whole) = (1e-9, 0.0, 0.0, [0.0; 3], 0.0);
        let (mut extra_deaths, mut deaths) = (0.0, 0.0);
        let farm = def.ind("emp_agr").clamp(0.0, 0.9);
        let make = def.ind("emp_ind").clamp(0.0, 0.6);
        let part = [(1.0 - farm - make).max(0.0), 0.7 * make, farm + 0.3 * make];
        for r in &w.countries[c].regions {
            let (z, now) = (&st.zones[r.id.i()], &w.climate.now[r.id.i()]);
            let n = r.pop.total();
            let usual = z.t[m] + z.shift(z.begun);
            let more = (0..12).map(|k| days(&t.death, z.t[k] + z.shift(warming)) - days(&t.death, z.t[k] + z.shift(z.begun))).sum::<f64>();
            people += n;
            hot += n * more;
            for k in 0..3 {
                let v = lost(&t.work, now.temp as f64, now.thirst as f64, k);
                extra[k] += n * (v - lost(&t.work, usual, z.thirst[m], k));
                whole += n * v * part[k];
            }
            extra_deaths += r.pop.deaths_y * deadly * more.max(0.0);
            deaths += r.pop.deaths_y;
        }
        let share = extra_deaths / deaths.max(1e-9);
        dead += deaths * share / (1.0 + share);
        spread(&mut w.countries[c], &t.death, share);
        let x = &mut w.countries[c].econ.x;
        for k in 0..3 { x.sweat[k] += ((extra[k] / people).clamp(-0.2, 0.5) - x.sweat[k]) * t.work.pace; }
        let v = &mut w.climate.heat[c];
        v.days = hot / people;
        v.hours += (whole / people - v.hours) / 12.0;
        v.lost += (extra.iter().zip(part).map(|(a, b)| a * b).sum::<f64>() / people - v.lost) / 12.0;
        v.dead = dead * 1000.0;
        let share = v.dead / 1000.0 / people;
        if share > t.death.told && (v.told == 0 || date.0 - v.told > 60) {
            v.told = date.0;
            let (args, id) = (args! {"country" => E::Country(CountryId(c as u16)), "dead" => crate::loss::tidy(v.dead), "days" => v.days.round() as i64}, CountryId(c as u16));
            w.emit(Event::new("climate.hot_years", 46.0).country(id).entity(E::Country(id)).args(args));
        }
    }
}
