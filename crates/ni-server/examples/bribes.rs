use ni_core::prelude::*;
use std::sync::Arc;

const PLACEBO: &str = "Increase lobbying transparency.";

fn read(e: &Engine, d: &GameData, c: CountryId) -> Vec<(&'static str, f64)> {
    let x = e.world.country(c);
    let (b, s, r) = (&x.bureaus, &x.econ.x.shadow, bureau_rules(d));
    let drugs: Vec<f64> = ["opiates", "cocaine", "synthetic_drugs"].iter().filter_map(|k| d.find_good(k)).map(|g| s.markup[g.i()]).collect();
    let offers = ni_state::honest::levers(&e.world, d, c, POLICE).into_iter().find(|v| v.0 == "offers").map_or(0.0, |v| v.1);
    let caught = x.society.prisons.start.get("solved").copied().unwrap_or(0.0);
    vec![
        ("income of gangs", s.earned[0]), ("offers over pay", b.offered / ni_state::honest::paybill(x, d)), ("lever of offers", offers),
        ("honest police", b.honest(POLICE)), ("honest customs", b.honest(CUSTOMS)), ("honest courts", b.honest(COURTS)), ("takers", b.takers(r)),
        ("bribes over output", s.bribes / x.econ.m.gdp * 12.0), ("seized so far over output", s.seized / x.econ.m.gdp), ("interdiction", s.interdiction),
        ("drug markup", drugs.iter().sum::<f64>() / drugs.len().max(1) as f64), ("organised", s.organized), ("solved at start", caught),
        ("entries a year", x.society.prisons.entered), ("inmates", x.society.prisons.total()), ("crime", x.society.crime),
    ]
}

fn world(data: &Arc<GameData>, seed: u64, months: i32, states: &[CountryId], law: Option<&str>, bent: f64) -> Vec<Vec<(&'static str, f64)>> {
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    for _ in 0..4 { e.step_month(&[]); }
    if let Some(text) = law { for c in states { ni_server::programme::enact(&mut e, *c, text).unwrap(); } }
    for _ in 0..months {
        if bent != 0.0 { for c in states { for k in [POLICE, CUSTOMS, COURTS] { let x = &mut e.world.country_mut(*c).bureaus.desks[k]; x.honest = (x.root - bent).max(0.02); } } }
        e.step_month(&[]);
    }
    states.iter().map(|c| read(&e, data, *c)).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let months: i32 = a[0].parse().expect("months");
    let isos: Vec<&str> = a[2].split(',').collect();
    let states: Vec<CountryId> = isos.iter().map(|k| data.find_country(k).expect("state")).collect();
    let bent: f64 = a.get(4).map_or(0.0, |x| x.parse().expect("bent"));
    for seed in a[1].split(',').map(|x| x.parse::<u64>().expect("seed")) {
        let (base, calm) = (world(&data, seed, months, &states, None, 0.0), world(&data, seed, months, &states, Some(PLACEBO), 0.0));
        let with = if bent != 0.0 { world(&data, seed, months, &states, None, bent) } else { world(&data, seed, months, &states, Some(&a[3]), 0.0) };
        for (i, iso) in isos.iter().enumerate() {
            for (k, x) in base[i].iter().enumerate() { println!("{iso} seed {seed} | {} | {:.6} | placebo {:.6} | with {:.6} | {:+.2}% | {:+.2}%", x.0, x.1, calm[i][k].1, with[i][k].1, 100.0 * (calm[i][k].1 / x.1 - 1.0), 100.0 * (with[i][k].1 / x.1 - 1.0)); }
        }
    }
}
