use ni_core::prelude::*;
use std::sync::Arc;

fn mood(w: &World, c: CountryId, g: usize) -> [f64; 3] {
    let mut s = [0.0; 4];
    for x in w.country(c).regions.iter().map(|r| &r.groups[g]) { s[0] += x.size; s[1] += x.size * x.approval; s[2] += x.size * x.income; s[3] += x.size * x.income_ref; }
    [s[1] / s[0], s[2] / s[0], s[3] / s[0]]
}

fn main() {
    let arg = |i: usize| std::env::args().nth(i);
    let seeds: Vec<u64> = arg(1).unwrap_or("74,75,76".into()).split(',').filter_map(|s| s.parse().ok()).collect();
    let states = arg(2).unwrap_or("POL,DEU,FRA".into());
    let (part, months, span) = (arg(3).and_then(|s| s.parse().ok()).unwrap_or(0.3), arg(4).and_then(|s| s.parse().ok()).unwrap_or(4), arg(5).and_then(|s| s.parse().ok()).unwrap_or(16));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let old = GroupKind::Retirees.i();
    for seed in seeds {
        let mut a = ni_server::new_engine(data.clone(), seed, "en");
        a.step_month(&[]);
        let mut b = ni_server::new_engine(data.clone(), seed, "en");
        b.step_month(&[]);
        let ids: Vec<CountryId> = states.split(',').map(|k| data.find_country(k).expect("state")).collect();
        for c in &ids { b.execute(Command::new(*c, Source::System, "economy.pay_ahead", json!({"kind": "pensions", "part": part, "months": months}))).expect("order"); }
        for m in 1..=span {
            a.step_month(&[]);
            b.step_month(&[]);
            for c in &ids {
                let (x, y) = (mood(&a.world, *c, old), mood(&b.world, *c, old));
                let drive = |w: &World, k: &str| w.country(*c).society.drivers.get(k).copied().unwrap_or(0.0);
                let other: Vec<String> = a.world.country(*c).society.drivers.keys().map(|k| (k, drive(&b.world, k) - drive(&a.world, k))).filter(|x| x.1.abs() > 0.002).map(|(k, v)| format!("{} {v:+.3}", k.trim_start_matches("why."))).collect();
                println!("seed {seed} {} month {m}: income {:+.4}, habit {:+.4}, income driver {:+.4}, approval of the retired {:+.4}, of all {:+.4}, left {}, owed {:.0} {other:?}", data.countries[c.i()].iso3, y[1] / x[1] - 1.0, y[2] / x[2] - 1.0, drive(&b.world, "why.income") - drive(&a.world, "why.income"), y[0] - x[0], b.world.country(*c).politics.approval - a.world.country(*c).politics.approval, b.world.country(*c).econ.x.ahead.left, b.world.country(*c).econ.x.ahead.owed);
            }
        }
    }
}
