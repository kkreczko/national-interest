use ni_core::prelude::*;
use std::sync::Arc;

const OLD: usize = 14;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, months, iso) = (a[0].parse::<u64>().unwrap(), a[1].parse::<usize>().unwrap(), a[2].as_str());
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let r = ni_core::model::hospital_rules(&d);
    let me = d.find_country(iso).unwrap();
    let mut worlds: Vec<Engine> = [false, true].iter().map(|law| {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if *law { ni_server::programme::enact(&mut e, me, &a[3]).unwrap(); }
        e.execute(ni_server::game::control(&d, me, &Controller::Player { player: 0 })).unwrap();
        e.execute(Command::new(me, Source::Player, "cabinet.all", serde_json::json!({"rein": "run"}))).unwrap();
        for lever in ["policy:spend_health", "policy:private_healthcare", "law:institution.health"] { e.execute(Command::new(me, Source::Player, "cabinet.limit", serde_json::json!({"lever": lever, "bound": "forbid"}))).unwrap(); }
        e
    }).collect();
    let old = GroupKind::Retirees.i();
    for month in 1..=months {
        for e in &mut worlds { for q in &mut e.world.country_mut(me).politics.parties { q.initiative = 0.0; } e.step_month(&[]); }
        let c: Vec<&Country> = worlds.iter().map(|e| e.world.country(me)).collect();
        let size = |k: usize, g: usize| c[k].regions.iter().map(|x| x.groups[g].size).sum::<f64>();
        let bare = |k: usize, pick: &dyn Fn(usize) -> bool, pays: bool| { let h = &c[k].society.hospitals; let (n, v) = (0..10).filter(|g| pick(*g)).fold((0.0, 0.0), |s, g| (s.0 + size(k, g), s.1 + size(k, g) * (1.0 - h.covered[g]) * if pays { 1.0 - h.pays[g] } else { 1.0 })); v / n.max(1e-9) };
        let gap = |pick: &dyn Fn(usize) -> bool, pays: bool| 100.0 * (bare(1, pick, pays) - bare(0, pick, pays));
        let share = size(1, old) / (0..10).map(|g| size(1, g)).sum::<f64>();
        let (f, g) = (&c[0].society.folk, &c[1].society.folk);
        let boys = f.sons / (100.0 + f.sons);
        let life = |pick: &dyn Fn(usize) -> bool| { let one = |s: usize| life_table(&std::array::from_fn(|i| if pick(i) { g.now[s][i] } else { f.now[s][i] })); boys * one(0) + (1.0 - boys) * one(1) };
        let base = life(&|_| false);
        let ratio = |from: usize, to: usize| { let (mut x, mut y) = (0.0, 0.0); for s in 0..2 { for i in from..to { x += g.now[s][i]; y += f.now[s][i]; } } x / y };
        let h = &c[1].society.hospitals;
        let hazard: Vec<String> = h.served.iter().zip(&r.effect).map(|(v, e)| { let v = v / h.open.max(1e-9); format!("{:.2}", 1.0 / (1.0 - e * v.min(1.0))) }).collect();
        println!("{month}\tlost cover % all {:.1}, old {:.1}, rest {:.1}; and cannot pay all {:.1}, old {:.1}, rest {:.1}; old are {:.1}% of people; open {:.3} to {:.3}; public {:.4} to {:.4}, all money {:.0} to {:.0}; work lost {:.3}; avoidable {:.1} to {:.1}; death rates young adults {:.3}, 45 to 64 {:.3}, 65 on {:.3}; life {:+.3}, of it under 65 {:+.3}, from 65 {:+.3}; hazard without care by cause {}",
            gap(&|_| true, false), gap(&|g| g == old, false), gap(&|g| g != old, false), gap(&|_| true, true), gap(&|g| g == old, true), gap(&|g| g != old, true), 100.0 * share,
            c[0].society.hospitals.open, h.open, c[0].policy(d.policy("spend_health")), c[1].policy(d.policy("spend_health")), c[0].society.hospitals.at("money_now"), h.at("money_now"), h.upset,
            c[0].society.hospitals.lost() / c[0].population() * 1e5, h.lost() / c[1].population() * 1e5, ratio(5, 10), ratio(10, OLD), ratio(OLD, LIFE_AGES), life(&|_| true) - base, life(&|i| i < OLD) - base, life(&|i| i >= OLD) - base, hazard.join(" "));
    }
}
