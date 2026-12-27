use ni_core::{prelude::*, rayon::prelude::*};
use std::{collections::BTreeMap, sync::Arc};

type Given = [BTreeMap<String, f64>; 2];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (first, last): (u64, u64) = (args.first().map_or(1, |x| x.parse().expect("first seed")), args.get(1).map_or(6, |x| x.parse().expect("last seed")));
    let months: u32 = args.get(2).map_or(24, |x| x.parse().expect("months"));
    let d = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let sides = ["RUS", "UKR"].map(|k| d.find_country(k).expect("country"));
    let seeds: Vec<u64> = (first..=last).collect();
    let runs: Vec<([f64; 2], Given)> = seeds.par_iter().map(|seed| {
        let mut e = Engine::new(d.clone(), vec![Box::new(ni_nations::NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(ni_nations::Strategist), *seed, "pl");
        for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
        for c in sides { e.world.country_mut(c).controller = Controller::Player { player: 0 }; }
        let was = e.world.wars[0].losses;
        let mut given = Given::default();
        for _ in 0..months {
            let date = e.world.date;
            e.step_month(&[]);
            for x in e.world.events.iter().filter(|x| x.key == "arms_sent" && x.date >= date && x.date < e.world.date) {
                let who = |k: &str| x.args.get(k).and_then(|v| v.as_str()).and_then(|v| v.parse().ok()).and_then(|v| if let EntityRef::Country(c) = v { Some(c) } else { None });
                let (Some(from), Some(to)) = (who("from"), who("to")) else { continue };
                if let Some(i) = sides.iter().position(|s| *s == to) { *given[i].entry(e.world.country(from).iso3.clone()).or_default() += x.args.get("musd").and_then(|v| v.as_f64()).unwrap_or(0.0); }
            }
        }
        let now = e.world.wars[0].losses;
        ([0, 1].map(|i| (now[i] - was[i]) * 12.0 / months as f64 / 1000.0), given)
    }).collect();
    for (i, k) in ["Russia", "Ukraine"].iter().enumerate() {
        let v: Vec<f64> = runs.iter().map(|r| r.0[i]).collect();
        let n = v.len() as f64;
        let mean = v.iter().sum::<f64>() / n;
        let spread = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
        println!("{k}: thousand a year {}; mean {mean:.1}, deviation {spread:.1}, error of the mean {:.1}", v.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" "), spread / n.sqrt());
        let mut all: BTreeMap<&str, f64> = BTreeMap::new();
        for (from, v) in runs.iter().flat_map(|r| &r.1[i]) { *all.entry(from).or_default() += v / n / 1000.0; }
        let mut list: Vec<(&str, f64)> = all.into_iter().collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("  arms given to it over the whole time, thousand million USD of the givers' stocks, mean: {:.1}; {}", list.iter().map(|x| x.1).sum::<f64>(), list.iter().take(12).map(|x| format!("{} {:.1}", x.0, x.1)).collect::<Vec<_>>().join(", "));
    }
}
