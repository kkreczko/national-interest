use ni_core::{engine::{Engine, Idle}, prelude::*};
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = Arc::new(GameData::load_start(&GameData::locate(), a[1].parse().unwrap()).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 7, "pl");
    let id = d.find_country(&a[2]).unwrap();
    for m in 0..=3 {
        for n in &a[3..] {
            let g = d.good(n).i();
            let c = e.world.country(id);
            let x = &c.econ.x;
            println!("m{m} {} {n} gdp {:.3} p {:.3} landed {:.3} home {:.1} stock {:.1} bought {:.1} ordered {:.1}", a[2], c.econ.m.gdp_real / x.gdp0, x.pd[g], x.landed[g], x.dem[g], c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>(), x.import_qty[g], x.order[g]);
            let mut v = e.world.trade.shares[id.i()][g].clone();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (from, q) in v.iter().take(7) {
                let r: Vec<String> = e.world.trade.routes.iter().filter(|r| r.from == *from && r.to == id).map(|r| format!("{:?} open {:.2} cost {:.3} edges {}", r.cargo, r.open, r.cost, r.edges.len())).collect();
                let s = e.world.country(*from);
                println!("    {} {:.3} dug {:.0} sold {:.0} fill {:.2} way {:.2} | {}", s.iso3, q, d.industries.iter().position(|i| i.outputs.iter().any(|o| o.0.i() == g)).and_then(|i| s.econ.x.output.get(i)).copied().unwrap_or(0.0), s.econ.x.ex_out[g], s.econ.x.ex_fill[g], ni_economy::trade::way(&ni_economy::stat::Stat::new(&d), &e.world, *from, id, g).open, r.join("; "));
            }
        }
        e.step_month(&[]);
    }
}
