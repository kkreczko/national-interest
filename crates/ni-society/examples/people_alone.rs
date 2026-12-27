use ni_core::prelude::*;
use ni_society::*;
use std::{collections::BTreeMap, io::Write, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years, start): (u64, i32, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"), args[3].parse().expect("start year"));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[4]).expect("output"));
    let path: BTreeMap<String, BTreeMap<i32, f64>> = args.get(5).map(|p| serde_json::from_str(&std::fs::read_to_string(p).expect("incomes")).expect("incomes")).unwrap_or_default();
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = Engine::new(data.clone(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    e.world.plagues.calm = true;
    let first: Vec<[f64; 3]> = e.world.countries.iter().map(|c| [c.econ.m.gdp_real, c.econ.m.gdp, c.population()]).collect();
    let mut say = |e: &Engine, year: i32| for c in &e.world.countries {
        let (s, f) = (&c.society, &c.society.folk);
        let sum = |g: fn(&Region) -> f64| c.regions.iter().map(g).sum::<f64>();
        writeln!(out, "{}", json!({"kind": "state", "year": year, "v": {"iso": c.iso3, "alive": c.alive(), "pop": c.population(), "births": sum(|r| r.pop.births_y), "deaths": sum(|r| r.pop.deaths_y), "migration": s.migration, "fertility": f.period, "wished": f.children, "why": f.why, "life": s.ills.body.life, "median": f.median(f.passed(e.world.date)), "came": f.came, "left": f.left, "planned": f.planned, "schooled": f.girls, "learnt": f.learnt, "taught": f.taught, "now": s.ills.body.now, "risk": s.ills.body.risk, "starved": s.ills.body.starved}})).unwrap();
    };
    say(&e, start - 1);
    for y in 0..years {
        for month in 0..12 {
            let at = (start + y) as f64 + month as f64 / 12.0;
            for (c, x) in e.world.countries.iter_mut().zip(&first) {
                c.politics.capital = 100.0;
                let own = path.get(&c.iso3);
                let look = |t: f64| own.and_then(|p| { let k = t.floor() as i32; let (a, b) = (p.get(&k).or_else(|| p.values().last())?, p.get(&(k + 1)).or_else(|| p.values().last())?); Some(a + (b - a) * (t - t.floor())) }).unwrap_or(1.0);
                let k = look(at) / look(start as f64) * c.population() / x[2].max(1e-9);
                c.econ.m.gdp_real = x[0] * k;
                c.econ.m.gdp = x[1] * k;
                for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } }
            }
            e.step_month(&[]);
        }
        say(&e, start + y);
    }
}
