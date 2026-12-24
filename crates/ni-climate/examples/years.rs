use ni_climate::{ClimateSystem, disaster, stat};
use ni_core::{model::climate::*, prelude::*};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

fn main() {
    let years: i32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let t = Instant::now();
    let st = stat::Stat::load(&data);
    println!("climate norms {:?}", t.elapsed());
    let e = ni_server::new_engine(data.clone(), seed, "pl");
    let mut w = e.world;
    let (mut start, mut seen): (BTreeMap<&str, u32>, BTreeMap<u32, Disaster>) = Default::default();
    let mut dry = vec![0u32; 12];
    let t = Instant::now();
    let mut spent = 0.0;
    let (mut all, mut all_n) = ([(0.0f64, 9.0f64, 0.0f64); 10], 0.0);
    for _ in 0..years * 12 {
        let ctx = Ctx { data: &data, seed, tick: w.date.0 as u64 * 4 + 4, systems: &[] };
        let u = Instant::now();
        ClimateSystem.month(&mut w, &ctx);
        spent += u.elapsed().as_secs_f64();
        w.date = w.date.plus(1);
        w.impacts.clear();
        for e in &w.climate.effects { all_n += 1.0; for (a, x) in all.iter_mut().zip(e.items()) { let v = x.1 as f64; *a = (a.0 + v, a.1.min(v), a.2.max(v)); } }
        for c in &mut w.countries { c.econ.x.month_budget.clear(); for r in &mut c.regions { r.damage = (r.damage - 0.006).max(0.0); r.unrest *= 0.7; } }
        for d in &w.climate.disasters { seen.insert(d.id, d.clone()); }
        dry[w.date.month() as usize - 1] += w.climate.now.iter().filter(|x| x.dry > 1.35).count() as u32;
    }
    println!("{years} years in {:?}, module {:.3} s per year, warming {:.2}", t.elapsed(), spent / years as f64, w.climate.warming);
    for d in seen.values() { *start.entry(d.kind.id()).or_default() += 1; }
    for k in DisasterKind::ALL {
        let v: Vec<&Disaster> = seen.values().filter(|d| d.kind == k).collect();
        let y = years as f64;
        let mut dead: Vec<f64> = v.iter().map(|d| d.dead).collect();
        dead.sort_by(|a, b| b.total_cmp(a));
        let n = |x: f64| dead.iter().filter(|d| **d >= x).count() as f64 / y;
        println!("{:11} per year {:6.1}  dead/year {:9.0}  >=10 {:5.1}  >=100 {:5.1}  >=1000 {:5.2}  >=10000 {:5.2}  losses bn USD/year {:6.1}  displaced m/year {:5.1}  lasts {:4.1} months  regions {:4.1}  max {:?}", k.id(), v.len() as f64 / y, dead.iter().sum::<f64>() / y, n(10.0), n(100.0), n(1000.0), n(10000.0),
            v.iter().map(|d| (d.loss + d.loss_crops) / w.country(d.country).econ.m.fx).sum::<f64>() / y / 1000.0, v.iter().map(|d| d.sites.iter().map(|s| s.displaced).sum::<f64>()).sum::<f64>() / y / 1000.0,
            v.iter().map(|d| d.ended.unwrap_or(w.date).months_since(d.started) as f64).sum::<f64>() / v.len().max(1) as f64, v.iter().map(|d| d.sites.len() as f64).sum::<f64>() / v.len().max(1) as f64, dead.iter().take(4).map(|x| x.round()).collect::<Vec<_>>());
    }
    let mut big: Vec<&Disaster> = seen.values().collect();
    big.sort_by(|a, b| b.dead.total_cmp(&a.dead));
    for d in big.iter().take(14) { println!("  {:?} {} {} strength {:.1} dead {:.0} regions {}", d.started.year(), d.kind.id(), data.countries[d.country.i()].name_pl, d.peak, d.dead, d.sites.len()); }
    println!("events per year {}, causes {}, average drought of regions {:?}", w.events.len() as i32 / years, w.causes.len() as i32 / years, dry.iter().map(|x| *x as i32 / years).collect::<Vec<_>>());
    let names = Effects::default().items().map(|x| x.0);
    println!("average effects over the whole period {:?}", names.iter().zip(&all).map(|(k, x)| format!("{k} {:.3} (lowest {:.2}, highest {:.2})", x.0 / all_n, x.1, x.2)).collect::<Vec<_>>());
    for r in ["POL-MZ", "USA-FL", "JPN-KT", "BGD-00", "PHL-00", "EGY-00"] { if let Some(r) = data.find_region(r) { let (z, p) = (&st.zones[r.i()], disaster::place(&w, &data, r, 0.0)); println!("{} heat {:.1} frost {:.1} wave {:.0}±{:.0} fire {:.2} development {:.2} levees {:.2} firefighters {:.2}", data.regions[r.i()].id, z.hot, z.frost, z.peak, z.peak_s, z.fire, p.dev, p.levees, p.rescue); } }
}
