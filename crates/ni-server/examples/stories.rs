use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[v.len() / 2] } }

fn main() {
    let arg = |i: usize, d: u64| std::env::args().nth(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (seed, years) = (arg(1, 1), arg(2, 10));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut spent = [0.0; 2];
    let mut last = None;
    let mut why = [BTreeMap::<String, f64>::new(), BTreeMap::new()];
    for (i, calm) in [true, false].into_iter().enumerate() {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        e.world.info.calm = calm;
        let (mut most, mut worst, mut kinds) = (0, (0.0f64, String::new()), BTreeMap::<String, usize>::new());
        println!("stories {}", if calm { "off" } else { "on" });
        for _ in 0..years {
            for _ in 0..12 {
                e.step_month(&[]);
                let info = &e.world.info;
                most = most.max(info.list.len());
                for (c, l) in info.lands.iter().enumerate() { for f in Feel::ALL { let x = l.sway.all(f); if x.abs() > worst.0.abs() { worst = (x, format!("{} {} {:?}", e.world.countries[c].iso3, f.id(), e.world.date)); } } }
            }
            let of = |f: &dyn Fn(&Country) -> f64| median(e.world.countries.iter().filter(|c| c.full() && c.alive()).map(f).collect()) * 100.0;
            let loud = e.world.info.list.iter().filter(|n| n.spots.iter().any(|s| s.reach > 0.15)).count();
            let push = median(e.world.info.lands.iter().zip(&e.world.countries).filter(|x| x.1.full()).map(|x| x.0.sway.all(Feel::Approval)).collect()) * 100.0;
            println!("{:4} approval {:5.1} stability {:5.1} unrest {:5.1} trust {:5.1} | stories {:4} loud {:4} born {:5} campaigns {:3} exposed {:3} push {:5.1}", e.world.date.year(), of(&|c| c.politics.approval), of(&|c| c.politics.stability), of(&|c| c.regions.iter().map(|r| r.unrest).fold(0.0, f64::max)), of(&|c| c.society.trust), e.world.info.list.len(), loud, e.world.info.next, e.world.info.campaigns.len(), e.world.info.unmasked.len(), push);
        }
        for n in &e.world.info.list { *kinds.entry(n.kind.clone()).or_default() += 1; }
        spent[i] = e.spent().iter().filter(|x| x.0.contains("people")).map(|x| x.1).sum();
        let mut modes = BTreeMap::<String, usize>::new();
        for c in &e.world.info.campaigns { *modes.entry(format!("{}{}", c.mode, if c.actor == c.target { " home" } else { "" })).or_default() += 1; }
        println!("{modes:?}");
        for c in e.world.countries.iter().filter(|c| c.full()) { for (k, x) in &c.society.drivers { *why[i].entry(k.clone()).or_default() += x / 0.58; } }
        let mut seen = BTreeMap::<String, usize>::new();
        for x in e.world.events.iter().filter(|x| x.key.starts_with("people.info")) { *seen.entry(x.key.clone()).or_default() += 1; }
        println!("{seen:?}");
        println!("most at once {most}, strongest pressure {:.3} ({})\n{kinds:?}\npeople {:.0} ms a year", worst.0, worst.1, spent[i] / years as f64);
        last = Some(e.world.clone());
    }
    let mut w = last.expect("world");
    let e = ni_server::new_engine(data.clone(), seed, "en");
    let t = std::time::Instant::now();
    for _ in 0..60 { ni_people::info::month(&mut w, &e.ctx()); }
    println!("information module alone {:.0} ms a year", t.elapsed().as_secs_f64() * 200.0);
    for k in why[1].keys() { let (a, b) = (why[0].get(k).copied().unwrap_or(0.0), why[1][k]); if (a - b).abs() > 0.1 { println!("{k} {a:.1} -> {b:.1}"); } }
    println!("cost of stories {:.0} ms a year", (spent[1] - spent[0]) / years as f64);
}
