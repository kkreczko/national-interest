use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args.first().and_then(|x| x.parse().ok()).unwrap_or(1);
    let years: i32 = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(20);
    let rein = args.get(2).cloned().unwrap_or("run".into());
    let list: Vec<String> = args.get(3).map_or("POL,TUR,IDN", |x| x.as_str()).split(',').map(String::from).collect();
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let ids: Vec<CountryId> = list.iter().map(|k| data.find_country(k).expect("country")).collect();
    if rein != "algorithm" {
        for c in &ids {
            e.execute(ni_server::game::control(&data, *c, &Controller::Player { player: 0 })).expect("control");
            e.execute(Command::new(*c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
        }
    }
    let real: Vec<f64> = ids.iter().map(|c| e.world.country(*c).econ.m.gdp_real).collect();
    let mut sums = vec![[0.0f64; 4]; ids.len()];
    let mut drive: Vec<std::collections::BTreeMap<String, f64>> = vec![Default::default(); ids.len()];
    let mut bills = vec![(0usize, 0usize); ids.len()];
    for m in 1..=years * 12 {
        e.step_month(&[]);
        for (n, c) in ids.iter().enumerate() {
            let x = e.world.country(*c);
            for p in x.explain.sum("approval", 1) { *drive[n].entry(p.key).or_default() += p.value; }
            for (s, v) in sums[n].iter_mut().zip([x.econ.m.inflation, x.econ.m.unemployment, x.politics.approval, x.politics.stability]) { *s += v; }
            if m == years * 12 { let b = x.politics.laws.iter().filter(|l| !l.decree).count(); bills[n] = (b, x.politics.past.len()); }
        }
    }
    for (k, c) in ids.iter().enumerate() {
        let x = e.world.country(*c);
        let n = (years * 12) as f64;
        let b = &x.politics.cabinet;
        println!("{} seed {seed} {rein}: growth {:.2}% inflation {:.1}% unemployment {:.1}% approval {:.0}% stability {:.0}% debt {:.0}% laws {} governments {} deeds {} matters open {} money {:.2}", list[k],
            100.0 * ((x.econ.m.gdp_real / real[k]).powf(1.0 / years as f64) - 1.0), 100.0 * sums[k][0] / n, 100.0 * sums[k][1] / n, 100.0 * sums[k][2] / n, 100.0 * sums[k][3] / n, 100.0 * x.econ.m.debt / x.econ.m.gdp, bills[k].0, bills[k].1, b.deeds.len(), b.open().count(), x.politics.capital);
        println!("    approval by cause, points: {}", drive[k].iter().filter(|x| x.1.abs() > 0.005).map(|(k, v)| format!("{} {:.0}", k.trim_start_matches("why."), 100.0 * v)).collect::<Vec<_>>().join(", "));
        let mut did: std::collections::BTreeMap<&str, usize> = Default::default();
        for (_, x) in e.log.iter().filter(|(_, x)| x.actor == *c && x.source != Source::System) { *did.entry(x.action.as_str()).or_default() += 1; }
        println!("    commands: {}", did.iter().map(|(a, n)| format!("{a} {n}")).collect::<Vec<_>>().join(", "));
    }
}
