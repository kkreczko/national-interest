#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (year, seed, months): (i32, u64, i32) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).expect("data"));
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), seed, "en");
    let st = ni_economy::stat::Stat::new(&d);
    let mut first: Vec<f64> = vec![];
    let mut fed0: Vec<Vec<f64>> = vec![];
    for m in 0..=months {
        if m > 0 { e.step_month(&[]); }
        if m == 12 { for c in &mut e.world.countries { fed0.push(c.regions.iter().flat_map(|r| r.econ.fed.clone()).collect()); first.push(c.econ.m.gdp_real); } }
        if m == 12 { for law in a[4].split(',') { for c in &mut e.world.countries { match law {
            "wage" => { let v = &mut c.policies[st.p.minimum_wage]; *v = (*v + 0.15).min(0.8); }
            "child" => { c.policies[st.p.child_benefit] += 0.03; }
            "pension" => { c.policies[st.p.pension_level] *= 0.5; }
            "vat" => { c.policies[st.p.vat] += 0.06; }
            "drought" => { for p in &mut c.econ.plants { if st.food[d.industries[p.industry.i()].outputs[0].0.i()] { p.capacity *= 0.7; } } for r in &mut c.regions { r.econ.own.land *= 0.4; } }
            "slump" => { for p in &mut c.econ.plants { p.capacity *= 0.8; } }
            _ => {}
        } } } }
        if m < 12 || (m - 12) % 12 != 0 || m == 12 { continue; }
        let mut out = [[0.0f64; 9]; 2];
        for (i, c) in e.world.countries.iter().enumerate().filter(|(_, c)| c.population() > 1000.0) {
            let (x, q) = (&c.econ.x, &c.econ.m);
            let w = c.population();
            let own = c.regions.iter().fold([0.0; 2], |s, r| [s[0] + r.econ.own.people[0], s[1] + r.econ.own.people[1]]);
            let now: Vec<f64> = c.regions.iter().flat_map(|r| r.econ.fed.clone()).collect();
            let size: Vec<f64> = c.regions.iter().flat_map(|r| r.groups.iter().map(|g| g.size)).collect();
            let hungry: f64 = now.iter().zip(&fed0[i]).zip(&size).filter(|((n, f), _)| **f > 1e-12 && **n < 0.85 * **f).map(|(_, s)| s).sum::<f64>() / size.iter().sum::<f64>().max(1e-9);
            let lf = x.labor_force.max(1e-9);
            let v = [q.unemployment, own[0] / lf, own[1] / lf, x.labor_force / w, q.gdp_real / first[i], hungry, ni_economy::supply::lowest(x), q.inflation.clamp(-0.1, 1.0), q.revenue / q.gdp.max(1e-9)];
            let poor = usize::from(q.gdp / q.fx.max(1e-9) / w > 6.0);
            let _ = poor;
            for k in 0..9 { out[0][k] += v[k] * w; out[1][k] += v[k]; }
        }
        let (all, n) = e.world.countries.iter().filter(|c| c.population() > 1000.0).fold((0.0, 0.0), |s, c| (s.0 + c.population(), s.1 + 1.0));
        println!("{} P {} C {}", m / 12, out[0].map(|v| format!("{:.5}", v / all)).join(" "), out[1].map(|v| format!("{:.5}", v / n)).join(" "));
    }
}
