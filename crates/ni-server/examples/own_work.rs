#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years, start): (u64, i32, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"), args[3].parse().expect("start year"));
    let list: Vec<&str> = args[4].split(',').collect();
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let food: Vec<usize> = ["cereals", "rice"].iter().map(|k| data.good(k).i()).collect();
    println!("state year | out/data GDP | jobless formal farm trade % | pay formal farm trade usd a month | farm harvest traders % of GDP | informal undeclared shadow % | fed of start: farmers workers jobless | lacking starved k | imports of grain, price of grain/cpi | real GDP a head | inflation");
    for y in 0..=years {
        if y > 0 { for _ in 0..12 { e.step_month(&[]); } }
        for iso in &list {
            let Some(id) = data.find_country(iso) else { continue };
            let c = e.world.country(id);
            let (x, m) = (&c.econ.x, &c.econ.m);
            let s = ni_economy::own::share(c);
            let real = |k: usize| { let (mut a, mut b) = (0.0, 1e-12); for r in &c.regions { let o = &r.econ.own; a += o.pay[k] * o.people[k]; b += o.people[k]; } a / b * m.cpi / m.fx * 1000.0 };
            let fed = |k: usize| { let (mut a, mut b) = (0.0, 1e-12); for r in &c.regions { let n = r.groups[k].size; if r.econ.fed0[k] > 0.0 { a += n * r.econ.fed[k] / r.econ.fed0[k]; b += n; } } a / b };
            let b = &c.society.ills.body;
            println!("{iso} {} | {:.2} | {:5.1} {:5.1} {:5.1} {:5.1} | {:6.0} {:6.0} {:6.0} | {:4.1} {:4.1} | {:4.1} {:4.1} {:4.1} | {:.2} {:.2} {:.2} | {:.3} {:7.1} | {:.2} {:.2} | {:6.0} | {:5.1}",
                start + y, m.gdp / m.fx / data.countries[id.i()].ind("gdp_musd"), m.unemployment * 100.0, (1.0 - s[0] - s[1]) * (1.0 - m.unemployment) * 100.0, s[0] * (1.0 - m.unemployment) * 100.0, s[1] * (1.0 - m.unemployment) * 100.0,
                x.month_wages / m.fx * 1000.0, real(0), real(1), x.own.year[0] / m.gdp * 100.0, x.own.year[1] / m.gdp * 100.0, ni_economy::own::informal(c) * 100.0, x.shadow.undeclared * 100.0, m.shadow_share * 100.0,
                fed(1), fed(0), fed(9), b.lacking, b.starved, food.iter().map(|g| x.mu[*g]).sum::<f64>() / 2.0, food.iter().map(|g| c.econ.price[*g] / x.price0[*g]).sum::<f64>() / 2.0 / m.cpi, m.gdp_real / c.population() * 1000.0, m.inflation * 100.0);
        }
    }
}
