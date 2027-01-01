use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn year(data: &Arc<GameData>, packed: &[u8], months: i32, orders: &[(CountryId, usize, f64)]) -> (Vec<(f64, f64)>, Vec<CountryId>) {
    let (systems, brain) = ni_server::chosen(&[]).unwrap();
    let mut e = Engine::load(data.clone(), systems, brain, packed).unwrap();
    let mut refused = vec![];
    for (c, p, to) in orders {
        let ops = json!([{"op": "set_policy", "policy": data.policies[*p].id, "value": to}]);
        if e.execute(Command::new(*c, Source::Editor, "politics.decree", json!({"title": "A lever", "ops": ops}))).is_err() { refused.push(*c); }
    }
    let kept = |e: &Engine| e.world.countries.iter().map(|c| c.econ.m.revenue - c.econ.m.spending).collect::<Vec<_>>();
    let mut last = kept(&e);
    let mut sum = vec![0.0; last.len()];
    for _ in 0..months {
        e.step_month(&[]);
        let now = kept(&e);
        for (s, (n, l)) in sum.iter_mut().zip(now.iter().zip(&last)) { *s += n - l * 11.0 / 12.0; }
        last = now;
    }
    (sum.into_iter().zip(e.world.countries.iter().map(|c| c.econ.m.gdp)).collect(), refused)
}

fn main() {
    let a: Vec<usize> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let (seed, months) = (a.first().copied().unwrap_or(7), a.get(1).copied().unwrap_or(12));
    let data = Arc::new(GameData::load(std::path::Path::new("data")).unwrap());
    let n = data.policies.len();
    let (from, to) = (a.get(2).copied().unwrap_or(0), a.get(3).copied().unwrap_or(n).min(n));
    let mut e = ni_server::new_engine(data.clone(), seed as u64, "en");
    e.step_month(&[]);
    let packed = Engine::pack(&e.raw().unwrap()).unwrap();
    let states: Vec<CountryId> = (0..e.world.countries.len()).map(|i| CountryId(i as u16)).filter(|c| e.world.country(*c).full()).collect();
    let plain = year(&data, &packed, months as i32, &[]).0;
    for turn in from..to {
        let orders: Vec<(CountryId, usize, f64)> = states.iter().enumerate().map(|(i, c)| {
            let k = (i * 7 + turn) % n;
            let p = &data.policies[k];
            let now = e.world.country(*c).policy(data.policy(&p.id));
            let step = (p.max - p.min) / 10.0;
            (*c, k, if now + step <= p.max { now + step } else { now - step })
        }).collect();
        let (got, refused) = year(&data, &packed, months as i32, &orders);
        for (c, k, to) in orders {
            let p = &data.policies[k];
            let moved = to - e.world.country(c).policy(data.policy(&p.id));
            let gain = (!refused.contains(&c)).then(|| (got[c.i()].0 - plain[c.i()].0) / plain[c.i()].1);
            println!("{}", json!({"seed": seed, "months": months, "turn": turn, "iso": data.countries[c.i()].iso3, "policy": p.id, "moved": moved, "gain": gain}));
        }
    }
    let used: BTreeMap<&str, usize> = BTreeMap::from([("states", states.len()), ("policies", n)]);
    eprintln!("{used:?}");
}
