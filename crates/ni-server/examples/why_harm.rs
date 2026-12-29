use ni_core::prelude::*;
use std::sync::Arc;

const ARMS: [&str; 6] = ["law", "cover held", "money held", "staff held", "work held", "all held"];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, months) = (a[0].parse::<u64>().unwrap(), a[1].parse::<usize>().unwrap());
    let states: Vec<&str> = a[2].split(',').collect();
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let start = || { let mut e = ni_server::new_engine(d.clone(), seed, "en"); for _ in 0..3 { e.step_month(&[]); } e };
    let ids: Vec<CountryId> = states.iter().map(|k| d.find_country(k).unwrap()).collect();
    let mut base = start();
    let mut worlds: Vec<_> = ARMS.iter().map(|_| { let mut e = start(); for id in &ids { ni_server::programme::enact(&mut e, *id, &a[3]).unwrap(); } e }).collect();
    for month in 1..=months {
        std::thread::scope(|s| { s.spawn(|| base.step_month(&[])); for e in &mut worlds { s.spawn(|| e.step_month(&[])); } });
        for id in &ids {
            let own = base.world.country(*id);
            let from = &own.society.hospitals;
            for (n, e) in worlds.iter_mut().enumerate() {
                let c = e.world.country_mut(*id);
                let hold = |k: usize| n == k || n == 5;
                let h = &mut c.society.hospitals;
                if hold(1) { h.open = from.open; }
                if hold(2) { let v = from.at("money_now"); h.start.insert("money_now".into(), v); }
                if hold(3) { (h.pool, h.working) = (from.pool, from.working); }
                if hold(4) { h.upset = from.upset; h.start.insert("quality_now".into(), from.at("quality_now")); }
                if hold(3) { for (x, y) in c.regions.iter_mut().zip(&own.regions) { x.ward.staff = y.ward.staff; } }
            }
        }
        if month % 6 == 0 { for (id, iso) in ids.iter().zip(&states) {
            let x = base.world.country(*id);
            let h = &x.society.hospitals;
            println!("{seed} {iso} {month} untouched: life {:.3}, open {:.3}, money {:.0}, doctors {:.3}, avoidable {:.1}, wait {:.1}", x.society.ills.body.life, h.open, h.at("money_now"), h.pool[0] / x.population(), h.lost() / x.population() * 1e5, h.wait);
            for (arm, e) in ARMS.iter().zip(&worlds) {
                let c = e.world.country(*id);
                let h = &c.society.hospitals;
                println!("{seed} {iso} {month} {arm}: life {:+.3}, open {:.3}, money {:.0}, doctors {:.3}, avoidable {:.1}, wait {:.1}, work lost {:.3}, public {:.4}", c.society.ills.body.life - x.society.ills.body.life, h.open, h.at("money_now"), h.pool[0] / c.population(), h.lost() / c.population() * 1e5, h.wait, h.upset, c.policy(d.policy("spend_health")));
            }
        } }
    }
}
