use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize, or: u64| args.get(i).and_then(|x| x.parse().ok()).unwrap_or(or);
    let (seed, years) = (read(1, 1), read(2, 10));
    let data = Arc::new(match args.get(3).and_then(|x| x.parse().ok()) { Some(year) => GameData::load_start(&GameData::locate(), year), None => GameData::load(&GameData::locate()) }.expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    let iso = |w: &World, c: Option<CountryId>| c.map_or("everyone".to_string(), |c| w.country(c).iso3.clone());
    println!("in force on the first day:");
    for o in &e.world.borders.orders { println!("  {} {} {} {} ({})", iso(&e.world, Some(o.by)), iso(&e.world, o.on), o.matter.id(), o.level.id(), o.why); }
    let mut seen: BTreeMap<(CountryId, Option<CountryId>, Lane), (Bar, Date)> = e.world.borders.orders.iter().map(|o| (o.slot(), (o.level, o.since))).collect();
    let mut tally: BTreeMap<(i32, String), usize> = BTreeMap::new();
    let mut lengths: Vec<i32> = vec![];
    let mut blockades = 0;
    let mut past = 0;
    for m in 0..years * 12 {
        let year = (m / 12) as i32 + 1;
        e.step_month(&[]);
        let w = &e.world;
        for o in &w.borders.orders {
            if o.inherited || seen.get(&o.slot()) == Some(&(o.level, o.since)) { continue; }
            seen.insert(o.slot(), (o.level, o.since));
            println!("{:?} {} {} {} {} ({})", w.date, iso(w, Some(o.by)), iso(w, o.on), o.matter.id(), o.level.id(), o.why);
            *tally.entry((year, format!("{} {}", o.matter.id(), o.level.id()))).or_default() += 1;
            *tally.entry((year, format!("because of {}", o.why))).or_default() += 1;
        }
        for p in &w.borders.past[past.min(w.borders.past.len())..] { if !p.order.inherited { lengths.push(w.date.months_since(p.order.since)); } }
        past = w.borders.past.len();
        let gone: Vec<_> = seen.keys().filter(|k| !w.borders.orders.iter().any(|o| o.slot() == **k)).copied().collect();
        for k in gone { if let Some((level, since)) = seen.remove(&k) { let n = w.date.months_since(since); println!("{:?} {} {} {} {} ended after {n} months", w.date, iso(w, Some(k.0)), iso(w, k.1), k.2.id(), level.id()); } }
        for b in w.borders.blockades.iter().filter(|b| b.since == w.date.plus(-1) || b.since == w.date) { if b.id > blockades { blockades = b.id; println!("{:?} blockade {} towards {} by {} over {}", w.date, iso(w, Some(b.country)), iso(w, Some(b.on)), GroupKind::ALL[b.group as usize].id(), b.grievance); *tally.entry((year, "blockade".into())).or_default() += 1; } }
    }
    lengths.sort();
    println!("ended {}, median length {:?} months, longest {:?}; blockades {blockades}; still in force {}", lengths.len(), lengths.get(lengths.len() / 2), lengths.last(), e.world.borders.live().count());
    for ((y, k), n) in &tally { println!("year {y} {k}: {n}"); }
    println!("wars {}, date {:?}", e.world.wars.iter().filter(|x| x.until.is_none()).count(), e.world.date);
}
