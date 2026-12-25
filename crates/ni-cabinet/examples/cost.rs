use ni_core::prelude::*;
use std::sync::Arc;

fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<f64> = s.rsplit(')').next().unwrap_or("").split_whitespace().skip(11).take(2).filter_map(|x| x.parse().ok()).collect();
    f.iter().sum::<f64>() * 10.0
}
fn main() {
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let c = data.find_country("FRA").expect("country");
    let mut both: Vec<Engine> = [false, true].into_iter().map(|played| {
        let mut e = ni_server::new_engine(data.clone(), 1, "en");
        e.execute(ni_server::game::control(&data, c, &Controller::Player { player: 0 })).expect("control");
        if played { e.execute(ni_server::game::usual(c)).expect("usual"); } else { e.execute(ni_server::game::control(&data, c, &Controller::Algorithm)).expect("control"); }
        e
    }).collect();
    let mut sums = [[0.0; 2]; 2];
    for _ in 0..36 {
        for (k, e) in both.iter_mut().enumerate() {
            let (a, t) = (cpu(), std::time::Instant::now());
            e.step_month(&[]);
            sums[k][0] += cpu() - a;
            sums[k][1] += t.elapsed().as_secs_f64() * 1000.0;
        }
    }
    for (k, s) in sums.iter().enumerate() { println!("{}: {:.0} ms cpu, {:.0} ms wall per month; {:?}", ["algorithm", "played"][k], s[0] / 36.0, s[1] / 36.0, both[k].spent().iter().map(|(n, v)| format!("{n} {:.1}", v / 36.0)).collect::<Vec<_>>()); }
}
