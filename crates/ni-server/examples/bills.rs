use ni_core::prelude::*;
use ni_military::{book, need};
use std::sync::Arc;

const USAGE: &str = "bills [start years, comma separated] [seed]";
const PEOPLE: [&str; 7] = ["pay", "reserves", "civilians", "pensions", "care", "support", "signals"];
const ARMS: [&str; 7] = ["replacement", "losses", "programmes", "missiles", "ammunition", "research", "warheads"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") { println!("{USAGE}"); return; }
    let starts: Vec<i32> = args.first().map_or(GameData::starts(&GameData::locate()), |x| x.split(',').map(|y| y.parse().expect(USAGE)).collect());
    let seed: u64 = args.get(1).map_or(1, |x| x.parse().expect(USAGE));
    println!("start,state,war,asked,ceiling,people,arms,running,orders,soldiers,conscripts,wage_firms,wage_all,output_a_head,price_level,{}", need::CLASSES.join(","));
    for start in starts {
        let d = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
        let e = ni_server::new_engine(d.clone(), seed, "en");
        let w = &e.world;
        let b = book::book(&d);
        for c in w.countries.iter().filter(|c| c.forces.armed) {
            let f = &c.forces;
            let sum = |k: &[&str]| need::CLASSES.iter().zip(&f.bill).filter(|x| k.contains(x.0)).map(|x| x.1).sum::<f64>();
            let s = ni_economy::own::share(c);
            let (mut own, mut hands) = (0.0, 0.0);
            for r in &c.regions { for k in 0..2 { own += r.econ.own.people[k] * r.econ.own.pay[k]; hands += r.econ.own.people[k]; } }
            let firm = c.econ.m.wage / c.econ.m.fx;
            let own = if hands > 0.0 { own / hands * 1000.0 / c.econ.m.fx } else { 0.0 };
            let all = firm * (1.0 - s[0] - s[1]) + own * (s[0] + s[1]);
            let head = c.econ.m.gdp / c.econ.m.fx / c.population() * 1000.0;
            let open = c.econ.x.arms.orders.iter().filter(|o| o.state == OrderState::Open).count();
            let total: f64 = f.bill.iter().sum();
            println!("{start},{},{},{total:.2},{:.2},{:.2},{:.2},{:.2},{open},{:.0},{:.0},{firm:.1},{all:.1},{head:.1},{:.3},{}", c.iso3, u8::from(book::fights(w, c.id).next().is_some()), need::ceiling(c, &d), sum(&PEOPLE), sum(&ARMS), total - sum(&PEOPLE) - sum(&ARMS), c.military.personnel, need::conscripts(c, &d, &b) * 100.0, need::ppp(c, &d, &b), f.bill.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(","));
        }
    }
}
