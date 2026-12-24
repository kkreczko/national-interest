use ni_core::prelude::*;
use ni_tech::{TechSystem, drive, stat};
use std::sync::Arc;

fn main() {
    let years: i32 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(20);
    let full = std::env::args().nth(2).is_some_and(|x| x == "full");
    let start = std::env::args().nth(3).and_then(|x| x.parse().ok()).unwrap_or(2027);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut e = ni_server::new_engine(data.clone(), 1, "pl");
    let show = |w: &World| {
        println!("== {} ==", w.date.year());
        print!("{:4}", "");
        for k in TECH_FIELDS { print!("{:>7}", &k[..k.len().min(6)]); }
        println!();
        for k in ["USA", "CHN", "DEU", "JPN", "KOR", "TWN", "GBR", "RUS", "IND", "POL", "UKR", "BRA", "TUR", "VNM", "IDN", "SAU", "EGY", "NGA", "ETH", "PRK", "ISR", "SGP", "VEN"] {
            let c = w.country(data.find_country(k).unwrap());
            print!("{k:4}");
            for f in TECH_FIELDS { print!("{:7.1}", w.progress.frontier[f] - c.tech.year(f)); }
            println!("  {:.1} #{}", ni_tech::start::average(c), w.progress.ranking.iter().position(|r| r.0 == c.id).unwrap() + 1);
        }
        println!("frontier {:?}", w.progress.frontier.iter().map(|(k, v)| format!("{k} {v:.1}")).collect::<Vec<_>>());
    };
    let people = |w: &World| {
        let d = &data;
        for k in ["USA", "CHN", "POL", "DEU", "VEN"] {
            let c = w.country(d.find_country(k).unwrap());
            let l = drive::labs(stat(d), d, c);
            println!("{k} public {:.0} firms {:.0} army {:.0} staff {:.2} institutions {:.2} openness {:.2} programmes {:?}", l.public, l.firms, l.army, l.minds, l.state, l.open, c.tech.ventures.iter().map(|v| format!("{} {:.2}", v.what, v.progress)).collect::<Vec<_>>());
            println!("   real GDP {:.2} times, industry {:.2} times, higher technologies {:.3}, stability {:.2}", c.econ.m.gdp_real / d.countries[c.id.i()].ind("gdp_musd"), drive::industrial(stat(d), c).0 / c.tech.private0[0], c.tech.private0[1], c.politics.stability);
            println!("   effects {:?}", c.tech.effects.iter().filter(|x| (x.1 - 1.0).abs() > 0.02).map(|x| format!("{} {:.2}", x.0, x.1)).collect::<Vec<_>>());
        }
    };
    show(&e.world);
    people(&e.world);
    let t = std::time::Instant::now();
    for y in 0..years {
        for _ in 0..12 {
            if full { e.step_month(&[]); } else {
                let tick = e.world.date.0 as u64 * 4 + 4;
                TechSystem.month(&mut e.world, &Ctx { data: &data, seed: 1, tick, systems: &[] });
                e.world.date = e.world.date.plus(1);
                e.world.impacts.clear();
                for c in &mut e.world.countries { c.econ.x.month_budget.clear(); }
            }
        }
        let list: Vec<String> = e.world.progress.firsts.iter().filter(|f| f.1.date.year() == e.world.date.year() - 1 && f.1.date >= e.world.settings.start).map(|f| format!("{} {}", f.0, e.world.country(f.1.country).iso3)).collect();
        if !list.is_empty() { println!("{}: {}", e.world.date.year() - 1, list.join(", ")); }
        if (y + 1) % 10 == 0 { show(&e.world); }
    }
    println!("{years} years: {:.1} s", t.elapsed().as_secs_f64());
    println!("time of systems {:?}", e.spent().iter().map(|x| format!("{} {:.0} ms", x.0, x.1 / years.max(1) as f64)).collect::<Vec<_>>());
    people(&e.world);
    let mut n: std::collections::BTreeMap<String, u32> = Default::default();
    for ev in &e.world.events { if ev.key.starts_with("tech.") { *n.entry(ev.key.clone()).or_default() += 1; } }
    println!("{n:?}");
}
