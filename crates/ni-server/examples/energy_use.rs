use ni_core::prelude::*;
use ni_nations::borders::effects::gas_dependence;
use serde_json::Value;
use std::sync::Arc;

const LARGE: f64 = 20.0;
const OFF: f64 = 0.25;
const GOODS: [(&str, &[&str]); 4] = [("natural_gas", &["natural_gas"]), ("crude_oil", &["crude_oil", "oil"]), ("coal", &["coal"]), ("electricity", &["electricity"])];
const SHOWN: [&str; 18] = ["UKR", "BLR", "MDA", "DEU", "FRA", "ITA", "POL", "GBR", "ESP", "NLD", "TUR", "JPN", "KOR", "CHN", "IND", "USA", "ARG", "URY"];
const GULF: [&str; 7] = ["SAU", "ARE", "KWT", "QAT", "IRQ", "IRN", "BHR"];

struct Row { iso: String, record: [f64; 3], game: [f64; 3], parts: [f64; 2], field: f64 }

fn part(bought: f64, used: f64, sold: f64) -> f64 { if used + sold > 0.0 { bought / (used + sold) } else { 0.0 } }

fn main() {
    let years: Vec<i32> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let root = GameData::locate();
    let book: Value = serde_json::from_slice(&std::fs::read(root.join("world/energy_use.json")).expect("data/world/energy_use.json")).expect("data/world/energy_use.json");
    for year in GameData::starts(&root).into_iter().filter(|y| years.is_empty() || years.contains(y)) {
        let d = Arc::new(GameData::load_start(&root, year).unwrap());
        let e = ni_server::new_engine(d.clone(), 1, "en");
        let w = &e.world;
        for (good, names) in GOODS {
            let g = d.good(good).i();
            let dug = |c: &Country| { let p = &d.countries[c.id.i()].production; match good { "natural_gas" => p.natural_gas_twh, "crude_oil" => p.crude_oil_twh, "coal" => p.coal_twh, _ => p.electricity_twh } };
            let made = |c: &Country| (c.econ.x.dem[g] + c.econ.exports[g] - c.econ.imports[g]).max(0.0);
            let level = w.countries.iter().map(dug).sum::<f64>() / w.countries.iter().map(made).sum::<f64>();
            let twh = |c: &Country| if good == "electricity" { WEEKS_PER_YEAR / 1e3 * c.econ.x.gwh } else { level };
            let rows: Vec<Row> = w.countries.iter().filter_map(|c| {
                let state = &book["starts"][year.to_string()][&c.iso3];
                let r = names.iter().map(|n| &state[*n]).find(|r| r.is_object())?;
                let v = |k: &str| r[k].as_f64().unwrap_or(0.0);
                let k = twh(c);
                let (used, bought, sold) = (c.econ.x.dem[g], c.econ.imports[g], c.econ.exports[g]);
                Some(Row { iso: c.iso3.clone(), record: [v("use"), v("output"), v("imports")], game: [used * k, made(c) * k, bought * k], parts: [part(v("imports"), v("use"), v("exports")), part(bought, used, sold)], field: dug(c) })
            }).collect();
            let large: Vec<&Row> = rows.iter().filter(|r| r.record[0] > LARGE).collect();
            let off = large.iter().filter(|r| (r.parts[0] - r.parts[1]).abs() > OFF).count();
            let sum = |of: fn(&Row) -> f64| rows.iter().map(of).sum::<f64>();
            println!("{year} {good}: import part more than {OFF} off in {off} of {} states using over {LARGE} TWh; world use {:.0} on record, {:.0} in the game{}", large.len(), sum(|r| r.record[0]), sum(|r| r.game[0]), if good == "electricity" { "" } else { " (the world's output set to the record)" });
            let mut buyers = large.clone();
            buyers.sort_by(|a, b| b.record[2].total_cmp(&a.record[2]));
            for r in rows.iter().filter(|r| SHOWN.contains(&r.iso.as_str()) || buyers.iter().take(12).any(|b| b.iso == r.iso)) {
                println!("  {} use {:.1} / {:.1}, output {:.1} / {:.1}, import part {:.2} / {:.2}", r.iso, r.record[0], r.game[0], r.field, r.game[1], r.parts[0], r.parts[1]);
            }
            let mut use_: Vec<(f64, &Row)> = rows.iter().filter(|r| r.record[0] > 5.0).map(|r| (r.game[0] / r.record[0], r)).filter(|r| (r.0 - 1.0).abs() > 0.1).collect();
            use_.sort_by(|a, b| (b.1.record[0] * (b.0 - 1.0).abs()).total_cmp(&(a.1.record[0] * (a.0 - 1.0).abs())));
            println!("  {year} {good} use over record where a tenth off, {} states, the largest first: {}", use_.len(), use_.iter().take(40).map(|(k, r)| format!("{} {k:.2}", r.iso)).collect::<Vec<_>>().join(" "));
            let mut dug: Vec<(f64, &Row)> = rows.iter().filter(|r| r.field > LARGE).map(|r| (r.game[1] / r.field, r)).collect();
            dug.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("  {year} {good} output over record, {:.2} for the world: {}", rows.iter().map(|r| r.game[1]).sum::<f64>() / rows.iter().map(|r| r.field).sum::<f64>(), dug.iter().map(|(k, r)| format!("{} {k:.2}", r.iso)).collect::<Vec<_>>().join(" "));
        }
        for iso in ["UKR", "DEU", "POL", "ITA", "TUR", "HUN", "FRA", "CHN", "JPN", "URY"] {
            let c = w.country(d.find_country(iso).unwrap());
            let mut from: Vec<_> = w.trade.shares[c.id.i()][d.good("natural_gas").i()].iter().map(|s| (s.1, w.country(s.0).iso3.as_str())).collect();
            from.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("  {year} {iso} buys gas from {}", from.iter().take(6).map(|x| format!("{} {:.3}", x.1, x.0)).collect::<Vec<_>>().join(", "));
        }
        for iso in SHOWN {
            let me = d.find_country(iso).unwrap();
            let mut on: Vec<(f64, &str)> = w.countries.iter().map(|c| (gas_dependence(w, &d, me, c.id), c.iso3.as_str())).filter(|x| x.0 > 0.0).collect();
            on.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("  {year} {iso} depends by pipe on {}", on.iter().take(3).map(|x| format!("{} {:.3}", x.1, x.0)).collect::<Vec<_>>().join(", "));
        }
        for iso in ["JPN", "KOR", "CHN", "IND"] {
            let c = w.country(d.find_country(iso).unwrap());
            for good in ["crude_oil", "natural_gas"] {
                let gulf: f64 = w.trade.shares[c.id.i()][d.good(good).i()].iter().filter(|s| GULF.contains(&w.country(s.0).iso3.as_str())).map(|s| f64::from(s.1)).sum();
                println!("  {year} {iso} buys {gulf:.2} of its imported {good} from the Gulf");
            }
        }
    }
}
