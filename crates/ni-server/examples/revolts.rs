use ni_core::prelude::*;
use std::sync::Arc;
fn mean(c: &Country, f: impl Fn(&Region, &Group) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for r in &c.regions { for g in &r.groups { s += f(r, g) * g.size; n += g.size; } }
    s / f64::max(n, 1e-9)
}
fn parts(c: &Country) -> [f64; 12] {
    let p = &c.politics;
    let force = (p.pillar_power[0] * p.pillars[0] + p.pillar_power[1] * p.pillars[1]) / (p.pillar_power[0] + p.pillar_power[1]).max(1e-9);
    [p.revolt, 2.2 * mean(c, |_, g| (0.36 - g.approval).max(0.0)), 0.35 * mean(c, |_, g| g.radicalism), 0.35 * mean(c, |r, _| r.unrest), 0.25 * p.grievances.iter().sum::<f64>() / 10.0, 0.08 * c.services.pressure.protest, 0.35 * p.parties.iter().map(|q| q.cells).sum::<f64>(),
        0.45 * mean(c, |_, g| g.fear), 0.2 * p.legitimacy, force, p.pillars[0], p.approval]
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    println!("columns: revolt | angry radical unrest grievances protest cells | fear legitimacy | force army approval");
    let show = |x: &[f64; 12]| format!("{:.2} | {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} | {:.2} {:.2} | {:.2} {:.2} {:.2}", x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11]);
    for month in 0..years * 12 {
        let before: Vec<[f64; 12]> = e.world.countries.iter().map(parts).collect();
        let seen = e.world.events.len();
        e.step_month(&[]);
        for x in &e.world.events[seen.min(e.world.events.len())..] {
            if !matches!(x.key.as_str(), "politics.revolution" | "politics.crackdown" | "politics.coup" | "politics.coup_failed" | "politics.plot_foiled") { continue; }
            let Some(c) = x.countries.first() else { continue };
            let co = e.world.country(*c);
            println!("month {month:3} {} {:22} {:?} | {}", co.iso3, x.key.trim_start_matches("politics."), co.politics.regime, show(&before[c.i()]));
        }
        if month % 12 == 11 {
            let v: Vec<[f64; 12]> = e.world.countries.iter().filter(|c| !c.politics.regime.democratic() && c.population() >= 30.0).map(parts).collect();
            let mut avg = [0.0; 12];
            for x in &v { for i in 0..12 { avg[i] += x[i] / v.len() as f64; } }
            if matches!(month / 12 + 1, 1 | 6 | 12) {
                let list: Vec<&Country> = e.world.countries.iter().filter(|c| !c.politics.regime.democratic() && c.population() >= 30.0).collect();
                let mut all = std::collections::BTreeMap::<String, f64>::new();
                for c in &list { for (k, x) in &c.society.drivers { *all.entry(k.clone()).or_default() += x / list.len() as f64; } }
                let line = |m: &std::collections::BTreeMap<String, f64>| m.iter().filter(|x| x.1.abs() >= 0.005).map(|(k, x)| format!("{} {:+.2}", k.trim_start_matches("why."), x)).collect::<Vec<_>>().join(" ");
                println!("  drivers, autocracies: {}", line(&all));
                for c in list.iter().filter(|c| ["CAF", "YEM", "VEN", "EGY", "CUB", "RUS", "CHN", "SAU"].contains(&c.iso3.as_str())) { println!("  drivers {} approval {:.2} cells {:.2}: {}", c.iso3, c.politics.approval, c.politics.parties.iter().map(|q| q.cells).sum::<f64>(), line(&c.society.drivers)); }
            }
            let w = &e.world;
            let (mut now, mut then) = (0.0, 0.0);
            for c in &w.countries { let m = &c.econ.m; let usd = m.gdp / m.fx.max(1e-9); now += usd; then += usd / (1.0 + m.growth); }
            let mut jobless: Vec<f64> = w.countries.iter().filter(|c| c.full()).map(|c| c.econ.m.unemployment).collect();
            jobless.sort_by(f64::total_cmp);
            let since = w.date.plus(-12);
            let n = |k: &str| w.events.iter().filter(|x| x.date > since && x.key == k).count();
            println!("world year {:2}: growth {:+.1}% median unemployment {:.1}% | {}", month / 12 + 1, (now / then - 1.0) * 100.0, jobless[jobless.len() / 2] * 100.0,
                ["plague.alarm", "plague.known", "bank_crisis", "housing_crash", "default", "hyperinflation", "currency_fall", "war_declared", "politics.government_new", "politics.election", "politics.coup", "politics.revolution", "politics.crackdown", "ultimatum", "sanctions", "treaty_signed", "refuge.wave", "people.scandal", "protest_wave", "strike_wave", "nationalized", "tech.first", "mission_sent"].iter().map(|k| format!("{} {}", k.rsplit('.').next().unwrap(), n(k))).collect::<Vec<_>>().join(" "));
            println!("year {:2}: {} autocracies, {} above 0.6, {} with a plot | mean {}", month / 12 + 1, v.len(), v.iter().filter(|x| x[0] >= 0.6).count(), e.world.countries.iter().filter(|c| c.politics.plot.is_some()).count(), show(&avg));
        }
    }
    let count = |k: &str| e.world.events.iter().filter(|x| x.key == k).count();
    println!("{}", ["politics.revolution", "politics.coup", "politics.coup_failed", "politics.plot_foiled", "politics.crackdown", "politics.regime_change", "politics.government_fall", "politics.revolt_brewing", "ultimatum", "threat_obeyed", "threat_defied", "bluff_called", "threat_done", "sanctions", "war_declared", "peace", "uprising"].map(|k| format!("{} {}", k.trim_start_matches("politics."), count(k))).join(", "));
}
