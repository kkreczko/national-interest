use ni_core::prelude::*;
use ni_server::{guide::briefing::{Rules, figure, rank}, new_engine};
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, seed, months) = (a.first().and_then(|x| x.parse().ok()).unwrap_or(2027), a.get(1).and_then(|x| x.parse().ok()).unwrap_or(7u64), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(0));
    let only = a.get(3).cloned().unwrap_or_default();
    let mut e = new_engine(Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()), seed, "en");
    for _ in 0..months { e.step_month(&[]); }
    let states: Vec<(CountryId, String)> = e.world.countries.iter().filter(|c| c.alive() && c.full()).map(|c| (c.id, c.iso3.clone())).collect();
    let began = std::time::Instant::now();
    for (c, iso) in states.iter().filter(|x| only.is_empty() || only.split(',').any(|k| k == x.1)) {
        let list = rank(&e, *c);
        println!("{iso} {} {}", list.len(), list.iter().map(|(x, rest)| format!("{} {:.1} ({:.3}/{:.3}, {} of {}){}", x.what.id, x.far, x.now, x.line, x.place, x.of, rest.iter().map(|y| format!("+{}", y.what.id)).collect::<String>())).collect::<Vec<_>>().join(" | "));
    }
    for x in &Rules::of(&e.data).problems {
        let mut v: Vec<(f64, &str)> = states.iter().filter_map(|(c, iso)| Some((figure(&e, *c, x)?, iso.as_str()))).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(a), Some(z)) = (v.first(), v.last()) { println!("# {} {} states, {:.3} {} to {:.3} {}, middle {:.3}", x.id, v.len(), a.0, a.1, z.0, z.1, v[v.len() / 2].0); }
    }
    println!("{} states, {} ms", states.len(), began.elapsed().as_millis());
}
