use ni_conflict::{book, facts, onset};
use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let year: i32 = args.get(1).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("year"));
    let months: u32 = args.get(2).map_or(0, |x| x.parse().expect("months"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), year).expect("data"));
    let mut e = ni_server::new_engine(data, 1, "en");
    let watch: Vec<String> = args.get(3).map_or(vec![], |x| x.split(',').map(String::from).collect());
    for k in 0..months {
        if k % 6 == 0 {
            let w = &e.world;
            for m in w.conflict.movements.iter().filter(|m| m.alive() && watch.contains(&w.country(m.home).iso3)) {
                let r = w.region(m.bases[0].region);
                let s = w.conflict.stances.get(&m.against()).copied().unwrap_or_default();
                println!("{:3} {} {} men {:.0} x {:.2} support {:.3} held {:.3} toll {:.0} room {:.2} lean {:+.2} | {} hearts {:.2} militias {:.2} effort {:.2} men {:.0} | radical {:.3} approval {:.3} unrest {:.3}", k, w.country(m.home).iso3, m.band.id(), m.fighters, m.odds, ni_conflict::fight::backing(r, &m.bases[0].support), m.held, m.toll(), m.room, m.lean, s.approach.id(), s.hearts, s.militias, s.effort, s.men, r.groups[0].radicalism, r.groups[0].approval, r.unrest);
            }
        }
        e.step_month(&[]);
        for iso in args.get(4).map_or("", String::as_str).split(',').filter(|x| !x.is_empty()) {
            let c = e.world.country_ids().find(|c| e.world.country(*c).iso3 == iso).expect("country");
            for lang in ["pl", "en"] {
                let paper = ni_people::newspaper(&e.world, &e.ctx(), Viewer { country: Some(c), omniscient: false }, Date(e.world.date.0 - 1), lang);
                for x in paper["articles"].as_array().into_iter().flatten() {
                    let key = x["event"].as_u64().map_or("", |i| e.world.events[i as usize].key.as_str());
                    if key.starts_with("conflict.") { println!("{} {iso} {lang} [{}] {key}: {} | {} | {}", e.world.date.year(), x["section"], x["title"], x["body"], x["who"]); }
                }
            }
        }
    }
    let w = &e.world;
    let live: Vec<&Movement> = w.conflict.movements.iter().filter(|m| m.alive()).collect();
    println!("{}: active {}, wars {}, deaths {:.0}, without cartels {:.0}, fighters {:.0}, spread {:?}", w.date.year(), live.iter().filter(|m| m.toll() >= 25.0).count(), live.iter().filter(|m| m.toll() >= 1000.0).count(), live.iter().map(|m| m.toll()).sum::<f64>(), live.iter().filter(|m| m.band != Band::Cartel).map(|m| m.toll()).sum::<f64>(), live.iter().map(|m| m.fighters).sum::<f64>(), w.conflict.spread);
    for m in live {
        let income: Vec<String> = m.income.iter().map(|x| format!("{} {:.2}", x.0.trim_start_matches("conflict.money."), x.1 / m.need.max(1e-12))).collect();
        println!("{} {:10} {:10} men {:6.0} held {:.2} odds {:5.2} tilt {:6.2} room {:6.2} lean {:+.2} grudge {:.2} arms {:.2} funded {:.2} toll {:6.0} | {}", w.country(m.home).iso3, m.band.id(), m.phase.id(), m.fighters, m.held, m.odds, m.tilt, m.room, m.lean, m.grudge, m.arms, m.funded, m.toll(), income.join(" "));
    }
    let f = facts::learn(w, &e.data, &facts::neighbours(w));
    for (k, band) in onset::KINDS.iter().enumerate() {
        let mut list: Vec<(f64, &str)> = f.iter().filter(|x| x.alive).map(|x| (onset::hazard(book::book(&e.data), x, k), x.iso.as_str())).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{} a year {:.2}: {}", band.id(), list.iter().map(|x| x.0).sum::<f64>(), list.iter().take(14).map(|x| format!("{} {:.3}", x.1, x.0)).collect::<Vec<_>>().join(" "));
    }
}
