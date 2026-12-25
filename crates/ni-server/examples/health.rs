use ni_core::prelude::*;
use std::{io::Write, sync::Arc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start: i32 = args.get(3).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("start year"));
    let mut file = std::io::BufWriter::new(std::fs::File::create(args.get(4).map_or("health.csv", |x| x.as_str())).expect("output file"));
    let jobs: Option<(i32, f64)> = std::env::var("NI_SLUMP").ok().and_then(|x| x.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
    let steps: Vec<Value> = std::env::var("NI_DO").ok().map_or(vec![], |x| serde_json::from_str(&x).expect("NI_DO"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    e.world.plagues.calm = std::env::var("NI_CALM").is_ok();
    writeln!(file, "year,iso,tier,people,income,jobless,life,calm,healthy,index,{},suicides,mind,eaten,lacking,starved,medics,care,smoke,drink,weight,air,poverty,knowledge,addiction,resistance,unfit,growth,epidemic,war", CAUSES.join(",")).expect("write");
    let mut seen = 0;
    let mut first: Vec<Vec<f64>> = vec![];
    let mut normal: Vec<f64> = vec![];
    let mut scale: Vec<f64> = vec![];
    let mut quarters: Vec<f64> = vec![];
    for month in 0..years * 12 {
        if let Some((from, up)) = jobs && month >= from {
            if normal.is_empty() { normal = e.world.countries.iter().map(|c| c.econ.m.unemployment).collect(); }
            for (c, base) in e.world.countries.iter_mut().zip(&normal) { c.econ.m.unemployment = base + up; }
        }
        for s in steps.iter().filter(|s| s["month"].as_i64().unwrap_or(0) == i64::from(month)) {
            let any = e.world.country_ids().next().expect("a country");
            match e.execute(Command::new(any, Source::Editor, s["do"].as_str().expect("do"), s["with"].clone())) { Ok(_) => println!("done {}", s["do"]), Err(x) => println!("refused {}: {x}", s["do"]) }
        }
        e.step_month(&[]);
        if scale.is_empty() { scale = e.world.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.econ.m.gdp_real.max(1e-9)).collect(); }
        if month % 3 == 2 {
            let made = e.world.countries.iter().zip(&scale).map(|(c, k)| c.econ.x.gdp_real_months.iter().rev().take(3).sum::<f64>() * k).sum::<f64>();
            quarters.push(made);
            let n = quarters.len();
            if n > 1 { println!("quarter {:.2}: world product {:.1} of the first, {:+.1}% against a year before", (month + 1) as f64 / 12.0, made / quarters[0] * 100.0, if n > 4 { (made / quarters[n - 5] - 1.0) * 100.0 } else { 0.0 }); }
        }
        for x in &e.world.events[seen..] {
            if !(x.key.starts_with("plague.") || x.key.starts_with("hunger.") || x.key.starts_with("disease.")) || x.importance < 45.0 { continue; }
            let c = x.countries.first().map_or("", |c| e.world.country(*c).iso3.as_str());
            println!("{}-{:02} {} {} {}", x.date.year(), x.date.month(), x.key, c, serde_json::to_string(&x.args).unwrap_or_default());
        }
        seen = e.world.events.len();
        if let Some(g) = e.world.plagues.list.iter().rev().find(|g| g.known.is_some() && g.over.is_none() && g.reached.len() > 100) && month % 3 == 2 {
            let mut bands = [[0.0; 4]; 4];
            for c in e.world.countries.iter().filter(|c| c.alive()) {
                let (n, q) = (c.population(), &c.society.response);
                let rich = c.econ.m.gdp / c.econ.m.fx.max(1e-9) / n.max(1e-9) * 1000.0;
                let x = &mut bands[[1145.0, 4515.0, 14005.0].iter().filter(|k| rich > **k).count()];
                for (x, y) in x.iter_mut().zip([n, q.dosed * n, c.regions.iter().map(|r| g.spots[r.id.i()].dead).sum::<f64>(), q.lockdown * n]) { *x += y; }
            }
            let part = |k: usize, by: f64| bands.iter().map(|x| format!("{:.2}", x[k] / x[0].max(1e-9) * by)).collect::<Vec<_>>().join(" ");
            println!("wave {}-{:02} {}: dosed {:.2}, half {:?}, from low to high income: dosed {}, dead per 100k {}, lockdown {}", e.world.date.year(), e.world.date.month(), g.name, g.world_dosed, g.half.map(|d| d.months_since(g.since)), part(1, 1.0), part(2, 100_000.0), part(3, 1.0));
        }
        if month % 12 != 11 && month != 0 { continue; }
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let (b, m) = (&c.society.ills.body, &c.econ.m);
            let mean = b.mind.iter().enumerate().map(|(k, x)| x * c.regions.iter().map(|r| r.groups[k].size).sum::<f64>()).sum::<f64>() / c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
            let war = e.world.wars.iter().any(|w| w.until.is_none() && (w.attackers.contains(&c.id) || w.defenders.contains(&c.id)));
            let v: Vec<f64> = [c.population(), m.gdp / m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0, m.unemployment, b.life, b.calm, b.healthy, c.society.health].into_iter().chain(b.dead).chain([b.suicides, mean, b.eaten, b.lacking, b.starved, b.medics, b.now[5], b.now[0], b.now[1], b.now[2], b.now[3], b.now[4], b.now[6], c.society.ills.addiction, c.society.ills.resistance, b.unfit, m.growth, c.society.response.dead_total]).collect();
            writeln!(file, "{},{},{:?},{},{}", start as f64 + (month + 1) as f64 / 12.0, c.iso3, c.tier, v.iter().map(|x| format!("{x:.5}")).collect::<Vec<_>>().join(","), u8::from(war)).expect("write");
        }
        let w = &e.world;
        let all: f64 = w.countries.iter().map(Country::population).sum();
        let sum = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(f).sum::<f64>();
        let (mut now, mut then) = (0.0, 0.0);
        for c in &w.countries { let m = &c.econ.m; let usd = m.gdp / m.fx.max(1e-9); now += usd; then += usd / (1.0 + m.growth.max(-0.9)); }
        let mut idle: Vec<f64> = w.countries.iter().filter(|c| c.full()).map(|c| c.econ.m.unemployment).collect();
        idle.sort_by(f64::total_cmp);
        let shelf = |w: &World, g: usize| w.countries.iter().flat_map(|c| c.regions.iter().map(move |r| r.econ.price[g] / c.econ.m.cpi.max(1e-9))).collect::<Vec<f64>>();
        let goods: Vec<(&str, usize)> = ["cereals", "rice", "meat_dairy", "processed_food"].iter().filter_map(|k| e.data.find_good(k).map(|g| (*k, g.i()))).collect();
        if first.is_empty() { first = goods.iter().map(|x| shelf(w, x.1)).collect(); }
        let people: Vec<f64> = w.countries.iter().flat_map(|c| c.regions.iter().map(|r| r.pop.total())).collect();
        let foods = goods.iter().zip(&first).map(|(x, old)| { let v = shelf(w, x.1); let n: f64 = people.iter().sum(); format!("{} {:.2}", x.0, v.iter().zip(old).zip(&people).map(|((a, b), p)| a / b.max(1e-12) * p).sum::<f64>() / n) }).collect::<Vec<_>>().join(", ");
        let (mut fields, mut hands) = (0.0, 0.0);
        for r in w.countries.iter().flat_map(|c| &c.regions) { let n = r.groups[GroupKind::Farmers.i()].size; fields += n * f64::from(w.climate.effect(r.id).crops); hands += n; }
        println!("harvest {:.1}: {:.3} of the usual, warming {:+.2}", (month + 1) as f64 / 12.0, fields / hands.max(1e-9), w.climate.warming);
        println!("economy {:.1}: growth {:+.1}%, median unemployment {:.1}%, food prices against the start: {foods}", (month + 1) as f64 / 12.0, (now / then - 1.0) * 100.0, idle[idle.len() / 2] * 100.0);
        println!("year {:.1}: people {:.0} m, life {:.1}, without epidemics and hunger {:.1}, deaths {:.1} m, suicides {:.0} k, undernourished {:.0} m, starved {:.2} m", (month + 1) as f64 / 12.0, all / 1000.0, sum(&|c| c.society.ills.body.life * c.population()) / all, sum(&|c| c.society.ills.body.calm * c.population()) / all, sum(&|c| c.society.ills.body.dead.iter().sum::<f64>()) / 1000.0, sum(&|c| c.society.ills.body.suicides), sum(&|c| c.society.ills.body.lacking * c.population()) / 1000.0, sum(&|c| c.society.ills.body.starved) / 1000.0);
    }
    for g in &e.world.plagues.list { println!("pathogen {} {} since {}-{:02} known {:?} vaccine {:?} over {:?} endemic {} r0 {:.1} cases {:.0} k dead {:.1} k countries {}", g.name, g.kind, g.since.year(), g.since.month(), g.known.map(|d| d.months_since(g.since)), g.vaccine.map(|d| d.months_since(g.since)), g.over.map(|d| d.months_since(g.since)), g.endemic, g.r0, g.cases, g.dead, g.reached.len()); }
    let mut spent: Vec<(String, f64)> = e.spent().into_iter().map(|(k, v)| (k.to_string(), *v)).collect();
    spent.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("time per year, ms: {}", spent.iter().map(|(k, v)| format!("{k} {:.0}", v / years as f64)).collect::<Vec<_>>().join(", "));
}
