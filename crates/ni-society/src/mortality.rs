use ni_core::prelude::*;

type Row = [f64; 9];
pub struct Toll { pub ages: [Vec<f64>; 2], pub bands: Vec<Row> }

fn crowd(f: &Folk, passed: f64) -> [LifeAges; 2] {
    let mut n = [[0.0; LIFE_AGES]; 2];
    for k in 0..f.men.len() { for (a, x) in Folk::age(k, passed) { n[0][a] += f.men[k] * x; n[1][a] += f.women[k] * x; } }
    n
}
fn band(age: usize) -> usize { if age < 2 { 0 } else { (age - 1).min(AGE_BANDS - 1) } }

pub fn level(f: &Folk, passed: f64) -> [f64; AGE_BANDS] {
    let n = crowd(f, passed);
    let (mut dead, mut all) = ([0.0; AGE_BANDS], [0.0; AGE_BANDS]);
    for s in 0..2 { for a in 0..LIFE_AGES { let x = n[s][a] + 1e-9; dead[band(a)] += x * f.dying[s].get(a).copied().unwrap_or(0.02); all[band(a)] += x; } }
    std::array::from_fn(|b| dead[b] / all[b])
}

pub fn expected(ages: &[Vec<f64>; 2], sons: f64) -> f64 {
    if ages[0].len() != LIFE_AGES || ages[1].len() != LIFE_AGES { return 0.0; }
    let boys = sons / (100.0 + sons);
    let one = |s: usize| life_table(&std::array::from_fn(|a| ages[s][a]));
    boys * one(0) + (1.0 - boys) * one(1)
}
pub fn with(ages: &[Vec<f64>; 2], more: impl Fn(usize) -> f64) -> [Vec<f64>; 2] { std::array::from_fn(|s| ages[s].iter().enumerate().map(|(a, x)| x + more(a)).collect()) }

pub fn toll(b: &Burden, f: &Folk, r: &FolkRules, direct: &dyn Fn(usize, f64) -> f64, social: &Row, tilt: &[Row; 2], passed: f64) -> Toll {
    let n = crowd(f, passed);
    let mut out = Toll { ages: std::array::from_fn(|_| vec![0.0; LIFE_AGES]), bands: vec![[0.0; 9]; AGE_BANDS] };
    let mut all = [0.0; AGE_BANDS];
    let mut known: Option<(f64, Row)> = None;
    for a in 0..LIFE_AGES {
        let own = match known { Some((fade, x)) if fade == r.fade[a] => x, _ => { let x: Row = std::array::from_fn(|q| direct(q, r.fade[a])); known = Some((r.fade[a], x)); x } };
        let found = (-(r.pace[a] - r.habits * r.fade[a]).max(0.0) * f.learnt).exp();
        let spread = (-r.spread[a] * f.taught).exp();
        let i = band(a);
        let social: Row = std::array::from_fn(|q| social[q] + tilt[(i >= 13) as usize][q]);
        let times: [[f64; 2]; 9] = std::array::from_fn(|q| {
            let t = own[q] + social[q];
            let k = if t > 0.0 { 1.2 * (t / 1.2).tanh() - t } else { t.max(-3.0) - t };
            [(own[q] + social[q].max(0.0) + k).exp(), (own[q] + social[q] + k).exp()]
        });
        for s in 0..2 {
            let (start, best) = (f.dying[s][a], r.reach * f.best[s][a]);
            let base = start.min(best);
            let x = n[s][a] + 1e-9;
            all[i] += x;
            for q in 0..9 {
                let m = b.mix[i][q] * (base * found * times[q][0] + (start - base) * spread * times[q][1]);
                out.ages[s][a] += m;
                out.bands[i][q] += x * m;
            }
        }
    }
    for (row, n) in out.bands.iter_mut().zip(all) { row.iter_mut().for_each(|x| *x /= n); }
    out
}
