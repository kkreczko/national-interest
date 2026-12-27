use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

const USAGE: &str = "orders [months] [seeds] [ISO3,...] [start year]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") { println!("{USAGE}"); return; }
    let months: i32 = args.first().map_or(36, |x| x.parse().expect(USAGE));
    let seeds: u64 = args.get(1).map_or(3, |x| x.parse().expect(USAGE));
    let list = args.get(2).cloned().unwrap_or("POL,DEU,FRA,JPN,KOR,IND".into());
    let start: i32 = args.get(3).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect(USAGE));
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let states: Vec<CountryId> = list.split(',').map(|k| d.find_country(k).unwrap_or_else(|| panic!("{k}"))).collect();
    let mut table: BTreeMap<String, Vec<[f64; 4]>> = BTreeMap::new();
    let mut world: Vec<f64> = vec![];
    for seed in 1..=seeds {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        let mut last: Vec<u32> = e.world.countries.iter().map(|c| c.econ.x.arms.next).collect();
        let (mut signed, mut number, mut spent, mut flow) = (vec![0.0; last.len()], vec![0; last.len()], vec![0.0; last.len()], vec![0.0; last.len()]);
        for m in 0..months {
            e.step_month(&[]);
            let w = &e.world;
            for c in &w.countries {
                let i = c.id.i();
                let y = c.econ.m.gdp / c.econ.m.fx.max(1e-12);
                flow[i] += ni_military::need::CLASSES.iter().zip(&c.forces.bill).filter(|x| ["replacement", "losses", "missiles", "ammunition"].contains(x.0)).map(|x| x.1).sum::<f64>() / y;
                for o in &c.econ.x.arms.orders {
                    let from = w.country(o.seller.unwrap_or(c.id));
                    let price = from.econ.x.pd[o.good.i()] / from.econ.m.fx.max(1e-12);
                    if o.state == OrderState::Open { spent[i] += o.rate * o.unit * price / y; }
                    if o.id <= last[i] { continue; }
                    signed[i] += o.count * o.unit * price / y;
                    number[i] += 1;
                    if states.contains(&c.id) { println!("seed {seed}, month {:2}, {}: {:.0} {} from {}, {:.0} M USD, {:.2}% of output, {} months", m + 1, c.iso3, o.count, o.class, from.iso3, o.count * o.unit * price, o.count * o.unit * price / y * 100.0, o.months); }
                }
                last[i] = c.econ.x.arms.next;
            }
            if m != 0 && m + 1 != months { continue; }
            for s in &states {
                let c = w.country(*s);
                let t = ni_economy::arms::threat(w, &d, *s);
                let spend = c.policies[d.policy("spend_military").i()];
                println!("seed {seed}, month {:2}, {}: fears {} {:.2}, own {:.2}, called for {:.2} (duty {:.2}, allies {:.2}, against {:.2}), short {:.2}, lacks {:.2}% of output, defence {:.2}%, asked {:.2}%, budget held {:.2}", m + 1, c.iso3, t.foe.map_or("nobody", |f| &w.country(f).iso3), t.fear, t.mine, t.due(), t.duty, t.beside, t.against, t.short(), t.lacking(c.military.equipment) / (c.econ.m.gdp / c.econ.m.fx) * 100.0, spend * 100.0, c.forces.asked * 1200.0 / (c.econ.m.gdp / c.econ.m.fx), c.econ.x.funding);
            }
        }
        let years = months as f64 / 12.0;
        for s in &states { table.entry(e.world.country(*s).iso3.clone()).or_default().push([signed[s.i()] / years * 100.0, spent[s.i()] / months as f64 * 1200.0, number[s.i()] as f64 / years, flow[s.i()] / months as f64 * 1200.0]); }
        world.push(signed.iter().filter(|x| **x > 0.0).count() as f64);
    }
    println!("\nstart {start}, {months} months, {seeds} seeds; percent of output a year: signed, by seed and mean; made and paid, mean; contracts a year, mean; gear and shells needed outside contracts, mean");
    for s in &states {
        let k = &d.countries[s.i()].iso3;
        let v = &table[k];
        let mean = |i: usize| v.iter().map(|x| x[i]).sum::<f64>() / v.len() as f64;
        println!("{k}: {} | {:.2} | {:.2} | {:.1} | {:.2}", v.iter().map(|x| format!("{:.2}", x[0])).collect::<Vec<_>>().join(" "), mean(0), mean(1), mean(2), mean(3));
    }
    println!("states that signed anything: {world:?}");
}
