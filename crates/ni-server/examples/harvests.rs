use ni_core::prelude::*;
use ni_economy::{calib, stat::{Sec, Stat}, trade};
use serde_json::Value;
use std::sync::Arc;

const GROUPS: [&str; 9] = ["cereals", "rice", "oilseeds", "fruit_veg", "sugar_crops", "cotton_fibers", "coffee_cocoa", "rubber", "livestock"];
const EATEN: [&str; 7] = ["cereals", "rice", "oilseeds", "fruit_veg", "sugar_crops", "coffee_cocoa", "livestock"];
const LARGE: f64 = 100.0;
const OFF: f64 = 0.25;
const ROUNDS: usize = 40;
const NAMED: usize = 15;
const SHOWN: [&str; 14] = ["PAK", "ETH", "PNG", "SDN", "SSD", "MMR", "NGA", "BEL", "LUX", "NLD", "SRB", "CHN", "IND", "USA"];

fn list(mut of: Vec<(f64, &str)>, lead: &str) -> String {
    of.sort_by(|a, b| b.0.total_cmp(&a.0));
    let name = |x: &(f64, &str)| format!("{} {:.2}", x.1, x.0);
    let low: Vec<String> = of.iter().rev().take(NAMED).map(name).collect();
    format!("{lead}: highest {}; lowest {}", of.iter().take(NAMED).map(name).collect::<Vec<_>>().join(" "), low.join(" "))
}

fn main() {
    let years: Vec<i32> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let root = GameData::locate();
    let read = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))).unwrap_or_else(|e| panic!("{name}: {e}")) };
    let (book, table) = (read("world/harvests.json"), read("world/diet.json"));
    for year in GameData::starts(&root).into_iter().filter(|y| years.is_empty() || years.contains(y)) {
        let d = Arc::new(GameData::load_start(&root, year).unwrap());
        let e = ni_server::new_engine(d.clone(), 1, "en");
        let w = &e.world;
        let st = Stat::new(&d);
        let set: Vec<Vec<f64>> = w.countries.iter().map(|c| c.policies.clone()).collect();
        let mut open = calib::solve(&st, &d, &set);
        calib::illegal(&st, &d, &mut open);
        trade::bilateral(&st, &d, w, &mut open);
        calib::refine(&st, &d, &mut open, ROUNDS);
        let used_by = |c: &Country, g: usize| open[c.id.i()].demand[g];
        let goods: Vec<usize> = GROUPS.iter().map(|g| d.good(g).i()).collect();
        let record = |c: &Country, n: usize| book["starts"][year.to_string()][&c.iso3][GROUPS[n]]["value"].as_f64().unwrap_or(0.0);
        let net = |c: &Country, g: usize| open[c.id.i()].m[g] - open[c.id.i()].e[g];
        let made = |c: &Country, g: usize| (used_by(c, g) - net(c, g)).max(0.0);
        let whole: Vec<[f64; 2]> = goods.iter().enumerate().map(|(n, g)| w.countries.iter().fold([0.0, 0.0], |a, c| [a[0] + record(c, n), a[1] + made(c, *g)])).collect();
        let all = whole.iter().fold([0.0, 0.0], |a, v| [a[0] + v[0], a[1] + v[1]]);
        println!("{year} parts of the world's harvest, record / game: {}", GROUPS.iter().zip(&whole).map(|(g, v)| format!("{g} {:.3} / {:.3}", v[0] / all[0], v[1] / all[1])).collect::<Vec<_>>().join(", "));
        for (n, g) in goods.iter().enumerate() {
            let k = whole[n][0] / whole[n][1].max(1e-9);
            let large: Vec<(f64, &str)> = w.countries.iter().filter(|c| record(c, n) > LARGE).map(|c| (made(c, *g) * k / record(c, n), c.iso3.as_str())).collect();
            let off = large.iter().filter(|x| (x.0 - 1.0).abs() > OFF).count();
            println!("  {}", list(large.clone(), &format!("{year} {} harvest over record, more than {OFF} off in {off} of {} states growing over {LARGE} million", GROUPS[n], large.len())));
        }
        for c in w.countries.iter().filter(|c| SHOWN.contains(&c.iso3.as_str())) {
            let rows = goods.iter().enumerate().filter(|(n, _)| record(c, *n) > 0.0).map(|(n, g)| format!("{} {:.2}", GROUPS[n], made(c, *g) * whole[n][0] / whole[n][1].max(1e-9) / record(c, n))).collect::<Vec<_>>().join(", ");
            let me = &open[c.id.i()];
            println!("  {year} {} farming {:.3} of output on record, {:.3} in the game; harvest over record: {rows}", c.iso3, d.countries[c.id.i()].ind("va_agr"), calib::va(&st, &d, me, Sec::Agr) / (me.gdp - me.product_tax));
        }
        let bought = w.countries.iter().map(|c| (100.0 * goods.iter().map(|g| net(c, *g).max(0.0)).sum::<f64>() / open[c.id.i()].gdp.max(1e-9), c.iso3.as_str())).collect();
        println!("  {}", list(bought, &format!("{year} harvests bought abroad, net, percent of output")));
        let farm = |c: &Country| goods.iter().enumerate().map(|(n, _)| record(c, n)).sum::<f64>();
        let grown = w.countries.iter().filter(|c| farm(c) > LARGE).map(|c| (goods.iter().map(|g| made(c, *g)).sum::<f64>() / all[1] * all[0] / farm(c), c.iso3.as_str())).collect();
        let played = w.countries.iter().map(|c| (100.0 * WEEKS_PER_YEAR * goods.iter().map(|g| (c.econ.imports[*g] - c.econ.exports[*g]).max(0.0)).sum::<f64>() / c.econ.m.gdp.max(1e-9), c.iso3.as_str())).collect();
        println!("  {}", list(played, &format!("{year} harvests bought abroad on the first day played, net, percent of output")));
        println!("  {}", list(grown, &format!("{year} all harvests at the game's worth over the record")));
        let diet = |c: &Country, n: usize, flow: usize| table["starts"][year.to_string()][&c.iso3][EATEN[n]]["value"][flow].as_f64().unwrap_or(0.0);
        let world: f64 = w.countries.iter().map(|c| open[c.id.i()].gdp).sum();
        let eaten: Vec<usize> = EATEN.iter().map(|g| d.good(g).i()).collect();
        let counted: Vec<&Country> = w.countries.iter().filter(|c| (0..EATEN.len()).any(|n| diet(c, n, 0) > 0.0)).collect();
        let used: Vec<[f64; 2]> = eaten.iter().enumerate().map(|(n, g)| counted.iter().fold([0.0, 0.0], |a, c| [a[0] + diet(c, n, 0), a[1] + used_by(c, *g)])).collect();
        for (n, g) in eaten.iter().enumerate().filter(|(n, _)| used[*n][0] > 0.0) {
            let k = used[n][0] / used[n][1].max(1e-9);
            let large: Vec<(f64, &str)> = counted.iter().filter(|c| diet(c, n, 0) > LARGE).map(|c| (used_by(c, *g) * k / diet(c, n, 0), c.iso3.as_str())).collect();
            let off = large.iter().filter(|x| (x.0 - 1.0).abs() > OFF).count();
            println!("  {}", list(large.clone(), &format!("{year} {} use over record, more than {OFF} off in {off} of {} states", EATEN[n], large.len())));
        }
        for (g, worth) in table["worth"][year.to_string()].as_object().into_iter().flatten() {
            let made: f64 = w.countries.iter().map(|c| made(c, d.good(g).i())).sum();
            println!("  {year} world worth of {g}, percent of output: {:.3} on record, {:.3} in the game", worth["percent"].as_f64().unwrap_or(0.0), 100.0 * made / world);
        }
        for c in counted.iter().filter(|c| SHOWN.contains(&c.iso3.as_str())) {
            let rows = eaten.iter().enumerate().filter(|(n, _)| diet(c, *n, 0) > 0.0).map(|(n, g)| {
                let worth = table["worth"][year.to_string()][EATEN[n]]["percent"].as_f64().unwrap_or(0.0) / used[n][0] * world / open[c.id.i()].gdp;
                format!("{} {:.1}/{:.1} {:.1}/{:.1}", EATEN[n], diet(c, n, 0) * worth, 100.0 * used_by(c, *g) / open[c.id.i()].gdp, (diet(c, n, 2) - diet(c, n, 3)) * worth, 100.0 * net(c, *g) / open[c.id.i()].gdp)
            }).collect::<Vec<_>>().join(", ");
            println!("  {year} {} use then net purchase, percent of output, record/game: {rows}", c.iso3);
        }
    }
}
