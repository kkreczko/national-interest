use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Count = [f64; 2];

fn told(name: &str, x: Count) { println!("{name:24} expected {:8.1}  died {:6.0}  ratio {:.3}  deviations {:+.2}", x[0], x[1], x[1] / x[0], (x[1] - x[0]) / x[0].sqrt()); }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize, or: usize| args.get(i).and_then(|x| x.parse().ok()).unwrap_or(or);
    let (seed, months, start) = (read(1, 1), read(2, 24), read(3, ni_core::genesis::START_YEAR as usize));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start as i32).expect("data"));
    let mut e = ni_server::new_engine(data, seed as u64, "en");
    e.step_month(&[]);
    let care: Vec<f64> = e.world.countries.iter().map(|c| c.society.health).collect();
    let mut order: Vec<usize> = (0..care.len()).collect();
    order.sort_by(|a, b| care[*a].total_cmp(&care[*b]));
    let third = |c: usize| order.iter().position(|x| *x == c).unwrap() * 3 / order.len();
    let (mut all, mut violent) = ([[0.0; 2]; 2], 0);
    let (mut ages, mut states, mut thirds): (BTreeMap<i32, Count>, BTreeMap<usize, Count>, BTreeMap<usize, Count>) = Default::default();
    let mut causes = e.world.causes.len();
    for _ in 0..months {
        let followed: BTreeSet<PersonId> = ni_people::vitals::notables(&e.world).into_iter().collect();
        let date = e.world.date;
        let before: Vec<(PersonId, i32, usize, bool)> = e.world.people.iter().filter(|p| !matches!(p.status, LifeStatus::Dead | LifeStatus::Missing)).map(|p| (p.id, p.age(date), p.country.i(), p.female)).collect();
        e.step_month(&[]);
        let natural: BTreeSet<PersonId> = e.world.causes[causes..].iter().filter(|c| c.key == "cause.people.death").filter_map(|c| c.args.get("who").and_then(|v| serde_json::from_value::<EntityRef>(v.clone()).ok()).and_then(|x| match x { EntityRef::Person(p) => Some(p), _ => None })).collect();
        causes = e.world.causes.len();
        for (x, age, c, female) in before {
            let rates = &e.world.countries[c].society.folk.now[female as usize];
            if rates.len() != LIFE_AGES { continue; }
            let passed = (date.month() - 1) as f64 / 12.0;
            let yearly: f64 = Folk::age(age.max(0) as usize, passed).iter().map(|(a, s)| rates[*a] * s).sum();
            let died = natural.contains(&x);
            if !died && e.world.person(x).status == LifeStatus::Dead { violent += 1; }
            let one = [1.0 - (-yearly / 12.0).exp(), died as u8 as f64];
            for sum in [&mut all[followed.contains(&x) as usize], ages.entry(age / 10 * 10).or_default(), states.entry(c).or_default(), thirds.entry(third(c)).or_default()] { sum[0] += one[0]; sum[1] += one[1]; }
        }
    }
    println!("start {start} seed {seed}, {months} months, {} people alive, {violent} died by violence", e.world.people.iter().filter(|p| p.status != LifeStatus::Dead).count());
    told("all", [all[0][0] + all[1][0], all[0][1] + all[1][1]]);
    told("followed", all[1]);
    told("others", all[0]);
    for (a, x) in ages { told(&format!("aged {a} to {}", a + 9), x); }
    for (k, x) in thirds { told(["worst third of care", "middle third of care", "best third of care"][k], x); }
    let large: Vec<(usize, f64)> = states.iter().filter(|x| x.1[0] >= 5.0).map(|(c, x)| (*c, (x[1] - x[0]) / x[0].sqrt())).collect();
    let near = large.iter().filter(|x| x.1.abs() <= 2.0).count();
    println!("states with 5 or more expected: {}, within 2 deviations {near} ({:.1}%)", large.len(), 100.0 * near as f64 / large.len().max(1) as f64);
    for (c, z) in large.iter().filter(|x| x.1.abs() > 2.0) { println!("  {} {z:+.2}: expected {:.1}, died {}", e.world.countries[*c].iso3, states[c][0], states[c][1]); }
}
