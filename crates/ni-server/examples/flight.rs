use ni_core::prelude::*;
use std::sync::Arc;

type Side = [f64; 9];
fn side(e: &Engine, c: &Country) -> Side {
    let (h, b, p) = (&c.society.hospitals, &c.society.ills.body, |k: &str| c.policy(e.data.policy(k)));
    let people = c.population().max(1e-9);
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    [(c.econ.m.gdp / people).max(1e-9).ln(), c.econ.m.fx.max(1e-9).ln(), p("public_wages"), funded, b.tools[4], h.vacant(0), h.posts[0], h.strike, p("immigration")]
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, months, text): (u64, i32, &str) = (a[0].parse().unwrap(), a[1].parse().unwrap(), &a[3]);
    let list: Vec<&str> = a[2].split(',').collect();
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut worlds: Vec<Engine> = [false, true].map(|on| {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if on { for k in &list { ni_server::programme::enact(&mut e, d.find_country(k).unwrap(), text).unwrap(); } }
        e
    }).into();
    for m in 1..=months {
        for e in &mut worlds { e.step_month(&[]); }
        for k in &list {
            let id = d.find_country(k).unwrap();
            let [x, y] = [0, 1].map(|i| { let h = &worlds[i].world.country(id).society.hospitals; (h.left[0] / h.pool[0], h.gone.clone()) });
            println!("L\t{m}\t{k}\t{:.6}\t{:.6}\t{:+.3}", x.0, y.0, (y.0 / x.0).ln());
            if m % 12 == 0 {
                for (to, v) in &x.1 { let w = y.1.iter().find(|q| q.0 == *to).map_or(0.0, |q| q.1); println!("T\t{m}\t{k}\t{}\t{v:.1}\t{w:.1}", d.countries[to.i()].iso3); }
                println!("S\t{m}\t{k}\t{:?}\t{:?}", side(&worlds[0], worlds[0].world.country(id)), side(&worlds[1], worlds[1].world.country(id)));
            }
        }
        if m % 12 == 0 { for c in &worlds[0].world.countries {
            let (x, y) = (side(&worlds[0], c), side(&worlds[1], worlds[1].world.country(c.id)));
            if x[0] - x[1] < 2.9 || c.population() < 3000.0 { continue; }
            println!("D\t{m}\t{}\tln gdp a head {:+.3}\tln fx {:+.3}\tpay {:.3}>{:.3}\tfunding {:.2}>{:.2}\tmedical pay {:.2}>{:.2}\tvacant {:.3}>{:.3}\tposts {:+.3}\tstrike {:.2}>{:.2}\timmigration {:.2}>{:.2}", c.iso3, y[0] - x[0], y[1] - x[1], x[2], y[2], x[3], y[3], x[4], y[4], x[5], y[5], (y[6] / x[6]).ln(), x[7], y[7], x[8], y[8]);
        } }
    }
}
