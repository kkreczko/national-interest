use ni_core::prelude::*;
use std::sync::Arc;

const PLACEBO: &str = "Increase lobbying transparency.";
const ARMS: [&str; 13] = ["law", "cover held", "money held", "staff held", "work held", "all held", "medicines held", "jobs held", "every one held", "cover and work held", "placebo", "quality held", "cover, work and quality held"];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, months) = (a[0].parse::<u64>().unwrap(), a[1].parse::<usize>().unwrap());
    let states: Vec<&str> = a[2].split(',').collect();
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let arms: Vec<usize> = a.get(4).map_or((0..ARMS.len()).collect(), |v| v.split(',').map(|x| x.parse().unwrap()).collect());
    let start = || { let mut e = ni_server::new_engine(d.clone(), seed, "en"); for _ in 0..3 { e.step_month(&[]); } e };
    let ids: Vec<CountryId> = states.iter().map(|k| d.find_country(k).unwrap()).collect();
    let lead = |e: &mut Engine| for id in &ids {
        e.execute(ni_server::game::control(&d, *id, &Controller::Player { player: 0 })).unwrap();
        for (action, params) in [("cabinet.all", serde_json::json!({"rein": "run"})), ("cabinet.limit", serde_json::json!({"lever": "policy:spend_health", "bound": "forbid"})), ("cabinet.limit", serde_json::json!({"lever": "policy:private_healthcare", "bound": "forbid"})), ("cabinet.limit", serde_json::json!({"lever": "law:institution.health", "bound": "forbid"}))] { e.execute(Command::new(*id, Source::Player, action, params)).unwrap(); }
    };
    let quiet = |e: &mut Engine| for id in &ids { for q in &mut e.world.country_mut(*id).politics.parties { q.initiative = 0.0; } };
    let mut base = start();
    let mut worlds: Vec<_> = arms.iter().map(|&n| { let mut e = start(); for id in &ids { ni_server::programme::enact(&mut e, *id, if n == 10 { PLACEBO } else { &a[3] }).unwrap(); } lead(&mut e); e }).collect();
    lead(&mut base);
    for month in 1..=months {
        quiet(&mut base);
        for e in &mut worlds { quiet(e); }
        std::thread::scope(|s| { s.spawn(|| base.step_month(&[])); for e in &mut worlds { s.spawn(|| e.step_month(&[])); } });
        for id in &ids {
            let own = base.world.country(*id);
            let from = &own.society.hospitals;
            for (&n, e) in arms.iter().zip(worlds.iter_mut()) {
                let c = e.world.country_mut(*id);
                let hold = |k: usize| n == k || n == 8 || n == 5 && k < 5 || (n == 9 || n == 12) && (k == 1 || k == 4) || n == 12 && k == 11;
                let h = &mut c.society.hospitals;
                if hold(1) { (h.open, h.reach) = (from.open, from.reach); }
                if hold(2) { let v = from.at("money_now"); h.start.insert("money_now".into(), v); }
                if hold(3) { (h.pool, h.working) = (from.pool, from.working); }
                if hold(6) { h.drugs = from.drugs; }
                if hold(7) { h.work = from.work; }
                if hold(4) { h.upset = from.upset; }
                if hold(11) { let usual = h.at("quality_now") * from.at("quality") / from.at("quality_now"); h.start.insert("quality".into(), usual); }
                if hold(3) { for (x, y) in c.regions.iter_mut().zip(&own.regions) { x.ward.staff = y.ward.staff; } }
            }
        }
        if month % 6 == 0 { for (id, iso) in ids.iter().zip(&states) {
            let x = base.world.country(*id);
            let h = &x.society.hospitals;
            println!("{seed} {iso} {month} untouched: life {:.3}, open {:.3}, money {:.3}, doctors {:.3}, avoidable {:.1}, wait {:.1}, medicines {:.3}, jobs {:.3}, working doctors {:.3}", x.society.ills.body.life, h.open, h.at("money_now"), h.pool[0] / x.population(), h.lost() / x.population() * 1e5, h.wait, h.drugs, h.work, h.working[0] / x.population());
            for (arm, e) in arms.iter().map(|n| ARMS[*n]).zip(&worlds) {
                let c = e.world.country(*id);
                let h = &c.society.hospitals;
                println!("{seed} {iso} {month} {arm}: life {:+.3}, open {:.3}, money {:.3}, doctors {:.3}, avoidable {:.1}, wait {:.1}, work lost {:.3}, public {:.4}, medicines {:.3}, jobs {:.3}, working doctors {:.3}", c.society.ills.body.life - x.society.ills.body.life, h.open, h.at("money_now"), h.pool[0] / c.population(), h.lost() / c.population() * 1e5, h.wait, h.upset, c.policy(d.policy("spend_health")), h.drugs, h.work, h.working[0] / c.population());
                let all: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum();
                let bare: f64 = c.regions.iter().flat_map(|r| r.groups.iter().enumerate()).map(|(g, x)| x.size * (1.0 - h.covered[g])).sum();
                let deaths = |from: usize, to: usize| { let sum = |v: &Country| (0..2).map(|s| v.society.folk.now[s][from..to].iter().sum::<f64>()).sum::<f64>(); 100.0 * (sum(c) / sum(x) - 1.0) };
                println!("{seed} {iso} {month} {arm}: uninsured {:.3}, death rates at 45 to 64 {:+.2}%, from 65 {:+.2}%", bare / all, deaths(10, 14), deaths(14, LIFE_AGES));
            }
        } }
    }
}
