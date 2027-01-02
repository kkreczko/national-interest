use ni_core::prelude::*;
use ni_military::{battle, book};
use ni_server::scenario::{self, run, shelf};
use std::{path::PathBuf, sync::Arc};

fn arms(c: &Country) -> [f64; 4] {
    let f = &c.forces;
    [f.fleets.iter().map(|x| x.ships.iter().sum::<f64>()).sum(), f.fleets.iter().map(|x| x.ships[4]).sum(), f.fleets.iter().map(|x| x.lost.iter().sum::<f64>()).sum(), f.wings.iter().map(|x| x.lost).sum()]
}
fn main() {
    let root = std::env::var("NI_DATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (what, seed, months) = (a[0].as_str(), a.get(1).and_then(|x| x.parse().ok()).unwrap_or(11u64), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(18));
    let d = Arc::new(GameData::load_start(&root, a.get(3).and_then(|x| x.parse().ok()).unwrap_or(2027)).unwrap());
    let mut going = None;
    let mut e = match what.split_once('-') {
        Some((x, y)) => {
            let (y, goal) = y.split_once(':').unwrap_or((y, "regime"));
            let mut e = ni_server::new_engine(d.clone(), seed, "en");
            for _ in 0..2 { e.step_month(&[]); }
            let me = d.find_country(x).unwrap();
            e.world.country_mut(me).politics.capital = 100.0;
            e.execute(Command::new(me, Source::Editor, "nations.war", json!({"country": y, "goal": goal}))).unwrap();
            e
        }
        None => { let s = shelf::library(&d).into_iter().find(|s| s.id == what).unwrap(); let (e, _, r) = run::prepare(d.clone(), &s, seed, "en").unwrap(); going = Some(r); e }
    };
    let b = book::book(&d);
    let name = |c: CountryId| d.countries[c.i()].iso3.clone();
    let known = e.world.wars.len();
    let mut war = e.world.wars.iter().rposition(|x| x.until.is_none()).filter(|_| going.is_none() || a.get(4).is_none());
    let start: Vec<[f64; 4]> = e.world.countries.iter().map(arms).collect();
    let mut seen = e.world.events.len();
    for m in 1..=months {
        e.step_month(&[]);
        if let Some(r) = &mut going { scenario::tick(&mut e, r); }
        let w = &e.world;
        let day = format!("{}-{:02}", w.date.year(), w.date.month());
        war = war.filter(|i| w.wars[*i].until.is_none()).or_else(|| (known..w.wars.len()).filter(|i| w.wars[*i].until.is_none()).max_by_key(|i| w.wars[*i].attackers.len() + w.wars[*i].defenders.len()));
        for n in w.events[seen..].iter().filter(|n| ["war_declared", "war_joined", "war_left", "war_goes_on", "peace", "bluff_called", "military.blockade", "military.captured", "military.annexed"].contains(&n.key.as_str())) { println!("  * {day} {} {} {}", n.key, n.countries.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" "), json!(n.args)); }
        for n in w.events[seen..].iter().filter(|n| n.key == "treaty_signed" && n.args.values().any(|v| v == "#treaty.defense_pact" || v == "#treaty.alliance")) { println!("  + {day} {}", n.countries.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" ")); }
        let Some(war) = war else { seen = w.events.len(); continue };
        let x = &w.wars[war];
        if std::env::var("NI_WHY").is_ok() {
            for m in x.attackers.iter().chain(&x.defenders).skip(1) {
                for terms in ["white", "status_quo"] {
                    let v = ni_nations::war::verdict(w, &d, war, *m, terms, ni_nations::war::Bill::default());
                    println!("    {} {terms} {:.2}: {}", name(*m), v.iter().map(|p| p.1).sum::<f64>(), v.iter().filter(|p| p.1.abs() > 0.02).map(|p| format!("{} {:.2}", p.0.trim_start_matches("why."), p.1)).collect::<Vec<_>>().join(", "));
                }
            }
        }
        println!("month {m} {day}: {:?} v {:?} score {:.0} exhaustion {:.2}/{:.2} losses {:.0}/{:.0} civilians {:.0}", x.attackers.iter().map(|c| name(*c)).collect::<Vec<_>>(), x.defenders.iter().map(|c| name(*c)).collect::<Vec<_>>(), x.score, x.exhaustion[0], x.exhaustion[1], x.losses[0], x.losses[1], x.civilian);
        for q in w.warfare.sectors.iter().filter(|q| q.war as usize == war) {
            let lead = [x.attackers[0], x.defenders[0]];
            let ammo = lead.map(|c| { let f = &w.country(c).forces; f.ammo / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1) });
            println!("  {}>{} sea {} men {:.0}/{:.0} power {:.2}/{:.2} supply {:.2}/{:.2} ammo {:.2}/{:.2} odds {:.2}/{:.2} blockade {:.2}/{:.2} sky {:.2}/{:.2} rest {} posture {:?} battle {} held {:.3}", d.regions[q.ends[0].i()].id, d.regions[q.ends[1].i()].id, q.sea, q.men[0], q.men[1], q.power[0], q.power[1], q.supply[0], q.supply[1], ammo[0], ammo[1], battle::odds(&battle::forecast(w, &b, q, 0)), battle::odds(&battle::forecast(w, &b, q, 1)), q.blockade[0], q.blockade[1], q.sky[0], q.sky[1], q.rest, q.posture, q.battle.is_some(), w.warfare.gains.get(&q.ends[1]).map_or(0.0, |h| h.share));
        }
        println!("  taken {}", x.attackers.iter().chain(&x.defenders).flat_map(|c| &w.country(*c).regions).filter_map(|r| r.occupied_by.map(|o| format!("{} by {}", d.regions[r.id.i()].id, name(o))).or_else(|| w.warfare.gains.get(&r.id).filter(|h| h.war as usize == war && h.share > 0.05).map(|h| format!("{} {:.2}", d.regions[r.id.i()].id, h.share)))).collect::<Vec<_>>().join(", "));
        println!("  waters {}", w.warfare.waters.iter().filter(|q| q.war as usize == war).map(|q| format!("{} ships {:.1}/{:.1} boats {:.1}/{:.1} air {:.1}/{:.1} control {:.2}/{:.2}", b.kit.seas.get((q.sea - w.network.regions) as usize).map_or("?", |s| s), q.power[0], q.power[1], q.under[0], q.under[1], q.air[0], q.air[1], q.control[0], q.control[1])).collect::<Vec<_>>().join("; "));
        println!("  fleets {}", x.attackers.iter().chain(&x.defenders).flat_map(|c| w.country(*c).forces.fleets.iter().map(move |f| (c, f))).map(|(c, f)| format!("{}/{} {} {:?}", name(*c), d.regions[f.port.i()].id, f.sea.map_or("port", |z| b.kit.seas.get((z - w.network.regions) as usize).map_or("?", |s| s)), f.mission)).collect::<Vec<_>>().join("; "));
        println!("  sieges {} | gates {} | strikes {} | ladders {}", w.warfare.sieges.iter().filter(|q| q.war as usize == war).map(|q| format!("{} by {} {:.2}", name(q.country), name(q.by), q.level)).collect::<Vec<_>>().join(" "), w.warfare.gates.iter().map(|g| format!("{} by {}", g.id, name(g.by))).collect::<Vec<_>>().join(" "),
            w.warfare.campaigns.iter().filter(|c| c.war as usize == war).map(|c| format!("{}>{} {:?} load {:.0} damage {:.3}", name(c.by), name(c.foe), c.target, c.load, c.total)).collect::<Vec<_>>().join(" "), w.warfare.ladders.iter().filter(|l| l.war as usize == war).map(|l| format!("{} {:?} {:.2}", name(l.who), l.rung, l.pressure)).collect::<Vec<_>>().join(" "));
        println!("  lost {}", x.attackers.iter().chain(&x.defenders).map(|c| { let (n, o) = (arms(w.country(*c)), start[c.i()]); format!("{} ships {:.0} (landing {:.0} left of {:.0}) aircraft {:.0} lift {:.0}", name(*c), n[2] - o[2], n[1], o[1], n[3] - o[3], w.country(*c).forces.lift) }).collect::<Vec<_>>().join("; "));
        for n in w.events[seen..].iter().filter(|n| n.countries.iter().any(|c| x.attackers.contains(c) || x.defenders.contains(c)) && (n.key.starts_with("military.") || ["war_joined", "peace", "region_taken", "region_freed", "capitulation", "nuke_strike", "war_declared"].contains(&n.key.as_str())) && n.importance >= 44.0) { println!("    {} {}", n.key, json!(n.args)); }
        seen = w.events.len();
        if x.until.is_some() { println!("ended: {:?}", x.outcome); break; }
    }
}
