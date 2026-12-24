use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, months): (u64, u32) = (args[1].parse().expect("ziarno"), args[2].parse().expect("miesiące"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("dane"));
    let mut e = Engine::new(data.clone(), vec![Box::new(ni_nations::NationsSystem), Box::new(ni_tech::TechSystem), Box::new(ni_military::MilitarySystem)], Box::new(ni_nations::Strategist), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
    let id = |k: &str| data.find_country(k).expect("państwo");
    for k in args.get(4).map_or("USA,CHN,RUS,UKR,POL,DEU,FRA,TUR,LTU", |s| s.as_str()).split(',') {
        let c = e.world.country(id(k));
        let m = &c.military;
        let g: Vec<String> = GEAR.iter().enumerate().map(|(i, n)| format!("{n} {:.0}+{:.0}", c.forces.units.iter().map(|u| u.gear[i]).sum::<f64>(), c.forces.stock[i])).collect();
        println!("{k} siła {:.0} ludzi {:.0} sprzęt {:.0} związków {} korpusów {} po {:.0} | wyszk {:.2} morale {:.2} zapasy {:.2} gotowość {:.2} | {}", m.strength(), m.personnel, m.equipment, c.forces.units.len(), c.forces.corps.len(), c.forces.units.first().map_or(0.0, |u| u.full), m.training, m.morale, m.supplies, m.readiness, g.join(", "));
    }
    if let Some(p) = args.get(3).filter(|p| p.contains('>')) {
        let (a, d) = p.split_once('>').expect("napastnik>obrońca");
        e.execute(Command::new(id(a), Source::Editor, "nations.war", json!({"country": d, "goal": "regions"}))).expect("wojna");
    }
    let mut seen = 0;
    for _ in 0..months {
        e.step_month(&[]);
        let w = &e.world;
        for (i, x) in w.wars.iter().enumerate() {
            if x.until.is_some_and(|u| u < w.date.plus(-1)) { continue; }
            let (a, d) = (x.attackers[0], x.defenders[0]);
            println!("{}-{:02} {}>{} wynik {:.0} wycz {:.2}/{:.2} straty {:.0}/{:.0} tys. cyw {:.0} okupowane {} zdobycze {}", w.date.year(), w.date.month(), data.countries[a.i()].iso3, data.countries[d.i()].iso3, x.score, x.exhaustion[0], x.exhaustion[1], x.losses[0] / 1000.0, x.losses[1] / 1000.0, x.civilian,
                w.countries.iter().flat_map(|c| &c.regions).filter(|r| r.occupied_by.is_some()).map(|r| data.regions[r.id.i()].id.clone()).collect::<Vec<_>>().join(" "), w.warfare.gains.iter().map(|(r, h)| format!("{} {:.2}{}", data.regions[r.i()].id, h.share, if h.side == 0 { "a" } else { "d" })).collect::<Vec<_>>().join(" "));
            for c in [a, d] {
                let c = w.country(c);
                let f = &c.forces;
                let n = |k: Duty| f.units.iter().filter(|u| u.duty == k).count();
                println!("   {} ludzi {:.0} mob {} związki {} front {} odwód {} garnizon {} | pula {:.0} szkoła {:.0} ranni {:.0} rez {:.0} | amunicja {:.2} (+{:.3}) paliwo {:.2} czołgi {:.0}+{:.0} działa {:.0} drony {:.0} | org {:.2} morale {:.2} zaop {:.2} dośw {:.2} obsada {:.2}", c.iso3, c.military.personnel, c.military.mobilization, f.units.len(), n(Duty::Front), n(Duty::Reserve), n(Duty::Garrison), f.pool, f.school.iter().sum::<f64>(), f.wounded, f.reservists, f.ammo / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1), f.ammo_made / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1), f.fuel, f.units.iter().map(|u| u.gear[0]).sum::<f64>(), f.stock[0], f.units.iter().map(|u| u.gear[2]).sum::<f64>(), f.units.iter().map(|u| u.gear[5]).sum::<f64>(),
                    ni_military::book::mean(f.units.iter(), |u| u.org), c.military.morale, ni_military::book::mean(f.units.iter().filter(|u| u.duty == Duty::Front), |u| u.supply), ni_military::book::mean(f.units.iter(), |u| u.experience), f.units.iter().map(|u| u.men).sum::<f64>() / f.units.iter().map(|u| u.full).sum::<f64>());
            }
            if args.iter().any(|a| a == "siły") {
                for c in x.attackers.iter().chain(&x.defenders).take(2) {
                    let c = w.country(*c);
                    let f = &c.forces;
                    let planes: Vec<String> = Craft::ALL.iter().map(|k| { let v = f.wings.iter().filter(|q| q.craft == *k).fold((0.0, 0.0), |a, q| (a.0 + q.planes, a.1 + q.lost)); format!("{} {:.0}(-{:.0})", k.id(), v.0, v.1) }).collect();
                    let ships: Vec<String> = Ship::ALL.iter().map(|k| { let v = f.fleets.iter().fold((0.0, 0.0), |a, q| (a.0 + q.ships[k.i()], a.1 + q.lost[k.i()])); format!("{} {:.0}(-{:.1})", k.id(), v.0, v.1) }).collect();
                    println!("   {} lot {} | flota {} | zapasy {:?} opl {:.0} projekcja {:.2} desant {:.0} głowice {} gotowość {} zabici {:.0} wrócili {:.0} inwalidzi {:.0}", c.iso3, planes.join(" "), ships.join(" "), f.stores.map(|x| x.round()), ni_military::arsenal::sam(c), c.military.projection, f.lift, c.military.nukes, f.arsenal.alert, f.dead, f.returned, f.disabled);
                }
                for q in w.warfare.waters.iter().filter(|q| q.war == i as u32) { println!("     morze {} siła {:.1}+{:.1}+{:.1}/{:.1}+{:.1}+{:.1} panowanie {:.2}/{:.2}", data.network.basins[(q.sea - w.network.regions) as usize].id, q.power[0], q.under[0], q.air[0], q.power[1], q.under[1], q.air[1], q.control[0], q.control[1]); }
                for c in [a, d] { println!("     zespoły {} {}", w.country(c).iso3, w.country(c).forces.fleets.iter().map(|f| format!("{}:{}:{:.0}", f.sea.map_or("-", |z| data.network.basins[(z - w.network.regions) as usize].id.as_str()), f.mission.id(), f.ships.iter().sum::<f64>())).collect::<Vec<_>>().join(" ")); }
                for q in w.warfare.sieges.iter().filter(|q| q.war == i as u32) { println!("     blokada {} przez {} {:.2}", w.country(q.country).iso3, w.country(q.by).iso3, q.level); }
                for q in w.warfare.campaigns.iter().filter(|q| q.war == i as u32) { println!("     uderzenia {} -> {} {} wysiłek {:.2} odpalone {:.0} zestrzelone {:.0} ładunek {:.0} szkody {:.3} cyw {:.0}", w.country(q.by).iso3, w.country(q.foe).iso3, q.target.id(), q.effort, q.fired, q.stopped, q.load, q.damage, q.civilian); }
                for q in w.warfare.ladders.iter().filter(|q| q.war == i as u32) { println!("     drabina {} szczebel {} chce {} nacisk {:.2} obawa {:.2} użyto {} {:?}", w.country(q.who).iso3, q.rung.id(), q.want.id(), q.pressure, q.fear, q.used, q.why.iter().map(|x| format!("{} {:.2}", x.0.trim_start_matches("why.nuclear."), x.1)).collect::<Vec<_>>()); }
                for s in w.warfare.sectors.iter().filter(|s| s.war == i as u32) { println!("     niebo {}|{} {:.2}/{:.2} wsparcie {:.2}/{:.2} oczy {:.2}/{:.2} blokada {:.2}/{:.2}", data.regions[s.ends[0].i()].id, data.regions[s.ends[1].i()].id, s.sky[0], s.sky[1], s.air[0], s.air[1], s.eyes[0], s.eyes[1], s.blockade[0], s.blockade[1]); }
            }
            if args.iter().any(|a| a == "odcinki") {
                for s in w.warfare.sectors.iter().filter(|s| s.war == i as u32) { println!("     {}|{} {:.0} km siła {:.1}/{:.1} ludzi {:.0}/{:.0} zaop {:.2}/{:.2} rozp {:.2}/{:.2} {:?}/{:?} umoc {:.2}/{:.2}", data.regions[s.ends[0].i()].id, data.regions[s.ends[1].i()].id, s.km, s.power[0], s.power[1], s.men[0], s.men[1], s.supply[0], s.supply[1], s.recon[0], s.recon[1], s.posture[0], s.posture[1], w.warfare.works.get(&s.ends[0]).unwrap_or(&0.0), w.warfare.works.get(&s.ends[1]).unwrap_or(&0.0)); }
            }
        }
        for b in w.warfare.battles.iter().filter(|b| b.id > seen && !b.active()) { let v = b.verdict.as_ref().unwrap(); println!("     bitwa {} {} {} {:?} km {:.1} po {} h ludzi {:.0}/{:.0} straty {:.0}/{:.0}", b.id, data.regions[b.region.i()].id, if b.limited { "ograniczona" } else { "PEŁNA" }, (v.winner == b.attacker, &v.reason), v.km, b.hour, b.men[b.attacker as usize], b.men[1 - b.attacker as usize], b.losses[b.attacker as usize], b.losses[1 - b.attacker as usize]); }
        seen = w.warfare.battles.iter().filter(|b| !b.active()).map(|b| b.id).max().unwrap_or(seen).max(seen);
    }
    println!("{:?}", e.spent());
}
