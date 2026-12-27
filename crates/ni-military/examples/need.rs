use ni_core::prelude::*;
use ni_military::{MilitarySystem, need};
use ni_nations::{NationsSystem, Strategist};
use std::{collections::BTreeMap, sync::Arc};

fn table(path: Option<&String>) -> BTreeMap<String, Vec<f64>> {
    let text = path.filter(|p| !p.is_empty()).map(|p| std::fs::read_to_string(p).expect("table")).unwrap_or_default();
    text.lines().filter_map(|l| { let mut v = l.trim().split(','); Some((v.next()?.to_string(), v.map(|x| x.parse().unwrap_or(f64::NAN)).collect())) }).collect()
}
fn quantile(v: &mut [f64], a: f64) -> f64 { v.sort_by(f64::total_cmp); if v.is_empty() { f64::NAN } else { v[((v.len() - 1) as f64 * a).round() as usize] } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start: i32 = args.first().map_or(2027, |x| x.parse().expect("start year"));
    let count: usize = args.get(1).map_or(50, |x| x.parse().expect("number of states"));
    let (spent, split) = (table(args.get(2)), table(args.get(3)));
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(ni_tech::TechSystem), Box::new(MilitarySystem)], Box::new(Strategist), 11, "en");
    let months: usize = args.get(4).map_or(0, |x| x.parse().expect("number of months"));
    let mut fired: BTreeMap<String, Vec<[f64; 4]>> = BTreeMap::new();
    if let Some((by, on)) = args.get(5).and_then(|x| x.split_once('>')) {
        let foe = d.find_country(on).expect("state attacked");
        for a in by.split(',') {
            let me = d.find_country(a).expect("state attacking");
            e.execute(Command::new(me, Source::Editor, "nations.war", json!({"country": e.world.country(foe).iso3, "goal": "regime"}))).expect("war");
        }
    }
    let every = args.get(5).is_some();
    for m in 0..months {
        e.step_month(&[]);
        if every { for c in e.world.countries.iter().filter(|c| ni_military::book::fights(&e.world, c.id).next().is_some()) { println!("month {}, {}: {:.2} brigade-months, {:.0} rounds", m + 1, c.iso3, c.forces.fired, c.forces.fired * ni_military::book::book(&d).rates.rounds.month); } }
        for c in e.world.countries.iter().filter(|c| ni_military::book::fights(&e.world, c.id).next().is_some()) {
            let q = need::reckon(c, &d, &ni_military::book::book(&d), e.world.date, ni_military::book::fights(&e.world, c.id).next().is_some());
            fired.entry(c.iso3.clone()).or_default().push([c.forces.fired, c.forces.units.iter().filter(|u| u.duty == Duty::Front).map(|u| u.men).sum::<f64>() / 1000.0, q.fuel.iter().sum::<f64>() / 1000.0, c.forces.bill.iter().sum::<f64>()]);
        }
    }
    for (k, v) in &fired { let n = v.len() as f64; let m = |i: usize| v.iter().map(|x| x[i]).sum::<f64>() / n; println!("{k} at war {n:.0} months, a month: brigade-months fired {:.1}, thousand men at the front {:.0}, fuel {:.0} thousand tonnes, need {:.0} M USD", m(0), m(1), m(2), m(3)); }
    let w = &e.world;
    let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx;
    let mut list: Vec<&Country> = w.countries.iter().collect();
    let size = |c: &Country| spent.get(&c.iso3).map_or(if spent.is_empty() { need::ceiling(c, &d) } else { 0.0 }, |v| v[1]);
    list.sort_by(|a, b| size(b).total_cmp(&size(a)).then(a.id.cmp(&b.id)));
    println!("start {start}; percent of output; “data” is mil_gdp of the start, “game” the policy after calibration\n");
    print!("{:4} {:>6} {:>5} {:>5} {:>6} {:>5}", "", "spent", "data", "game", "need", "part");
    for k in need::CLASSES { print!(" {:>5}", &k[..k.len().min(5)]); }
    println!(" | {:>4} {:>4} {:>4} {:>4} | {:>4} {:>4} {:>4} {:>4} | {:>6} {:>6} {:>6} | {:>7} {:>5} {:>5}", "eqN", "peN", "inN", "otN", "eq", "pe", "in", "ot", "landkt", "airkt", "seakt", "rounds", "grant", "stake");
    let mut parts = vec![];
    let mut fuel = [0.0; 3];
    for c in list.into_iter().take(count) {
        let f = &c.forces;
        let y = usd(c);
        let k = |v: f64| v * 1200.0 / y;
        let sum: f64 = f.bill.iter().sum();
        let real = spent.get(&c.iso3).map_or(f64::NAN, |v| v[0] * 100.0);
        if real.is_finite() { parts.push(k(sum) / real); }
        print!("{:4} {:6.2} {:5.2} {:5.2} {:6.2} {:5.2}", c.iso3, real, d.countries[c.id.i()].ind("mil_gdp") * 100.0, c.policies[d.policy("spend_military").i()] * 100.0, k(sum), k(sum) / real);
        for v in &f.bill { print!(" {:5.2}", k(*v)); }
        let of = |v: &[&str]| 100.0 * need::CLASSES.iter().zip(&f.bill).filter(|x| v.contains(x.0)).map(|x| x.1).sum::<f64>() / sum.max(1e-9);
        let n = split.get(&c.iso3).cloned().unwrap_or(vec![f64::NAN; 4]);
        let q = need::reckon(c, &d, &ni_military::book::book(&d), e.world.date, ni_military::book::fights(&e.world, c.id).next().is_some());
        for i in 0..3 { fuel[i] += q.fuel[i]; }
        println!(" | {:4.0} {:4.0} {:4.0} {:4.0} | {:4.0} {:4.0} {:4.0} {:4.0} | {:6.1} {:6.1} {:6.1} | {:7.0} {:5.2} {:5.2}", n[0], n[1], n[2], n[3], of(&["replacement", "losses", "programmes", "missiles", "ammunition", "research", "warheads", "signals"]), of(&["pay", "reserves", "civilians", "pensions"]), of(&["estate"]), of(&["kit", "support", "fuel", "upkeep", "care"]), q.fuel[0] / 1000.0, q.fuel[1] / 1000.0, q.fuel[2] / 1000.0, q.rounds, f.granted, f.stake * 100.0);
    }
    println!("\nneed over what was spent, {} states: tenth {:.2}, quarter {:.2}, median {:.2}, three quarters {:.2}, ninetieth {:.2}", parts.len(), quantile(&mut parts, 0.1), quantile(&mut parts, 0.25), quantile(&mut parts, 0.5), quantile(&mut parts, 0.75), quantile(&mut parts, 0.9));
    let mut rest: Vec<(f64, f64, String)> = w.countries.iter().filter(|c| c.forces.asked > 0.0 && need::ceiling(c, &d) > 100.0).map(|c| { let top = need::ceiling(c, &d); (1.0 - c.forces.bill.iter().sum::<f64>() / top, (top - c.forces.bill.iter().sum::<f64>()) * 1200.0 / usd(c), c.iso3.clone()) }).collect();
    rest.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("unattributed, share of the ceiling and percent of output: {}", rest.iter().map(|x| format!("{} {:.2} {:.2}", x.2, x.0, x.1)).collect::<Vec<_>>().join(", "));
    println!("fuel a month, thousand tonnes: land {:.0}, air {:.0}, sea {:.0}", fuel[0] / 1000.0, fuel[1] / 1000.0, fuel[2] / 1000.0);
    for (i, x) in w.wars.iter().enumerate().filter(|x| x.1.until.is_none()) {
        for c in x.attackers.iter().chain(&x.defenders) {
            let co = w.country(*c);
            if let Some((_, s)) = need::stakes(w, &d, &ni_military::book::book(&d), *c).into_iter().find(|s| s.0 == i as u32) { println!("{} {}: loses {:.0}, wins {:.0}, horizon {:.0} years, against {:.0}, beside {:.0}, worth spending {:.0} thousand million USD a year; purse {:.0}, ceiling {:.0}, asked {:.0}", x.name, co.iso3, s.lose / 1e3, s.win / 1e3, need::horizon(co, &ni_military::book::book(&d)), s.against / 1e3, s.beside / 1e3, need::useful(&s) / 1e3, need::purse(co) * 0.012, need::ceiling(co, &d) * 0.012, co.forces.asked * 0.012); }
        }
    }
    for (a, b) in [("POL", "RUS"), ("DEU", "RUS"), ("EST", "RUS"), ("USA", "CHN"), ("GRC", "TUR"), ("TWN", "CHN"), ("KOR", "PRK"), ("IND", "PAK"), ("PAK", "IND"), ("JPN", "CHN"), ("SAU", "IRN"), ("ESP", "RUS"), ("DZA", "MAR"), ("AUS", "CHN")] {
        let (x, y) = (d.find_country(a).unwrap(), d.find_country(b).unwrap());
        let t = ni_economy::arms::threat(w, &d, x);
        let c = w.country(x);
        let open: Vec<String> = c.econ.x.arms.orders.iter().map(|o| format!("{} {:.0}{}", o.class, o.count, o.seller.map_or(String::new(), |s| format!(" from {}", w.country(s).iso3)))).collect();
        println!("{a}: threat from {b} {:.2}; fears most {} {:.2}, own {:.1}, neighbours who are allies {:.1}, against {:.1}, short {:.2}, lacks {:.0} M USD, wage {:.0} USD a month, year of tanks {:.0}, orders {}", w.diplomacy.threat(x, y), t.foe.map_or("nobody", |f| &w.country(f).iso3), t.fear, t.mine, t.beside, t.against, t.short(), t.lacking(c.military.equipment), c.econ.m.wage / c.econ.m.fx, c.forces.units.first().map_or(0.0, |u| u.year[0] as f64), open.join(", "));
    }
    let g = |k: &str| d.good(k).i();
    for k in ["healthcare", "business_services", "construction", "military_vehicles", "small_arms", "motor_fuels", "processed_food"] {
        let mut v: Vec<f64> = w.countries.iter().map(|c| c.econ.price[g(k)] / c.econ.m.fx).collect();
        println!("price of {k} in USD against the base: tenth {:.2}, median {:.2}, ninetieth {:.2}", quantile(&mut v, 0.1), quantile(&mut v, 0.5), quantile(&mut v, 0.9));
    }
}
