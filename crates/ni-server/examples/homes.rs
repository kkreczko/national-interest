use ni_core::prelude::*;
use std::{io::Write, sync::Arc};

fn law(e: &mut Engine, c: CountryId, text: &str) -> String { match ni_server::programme::enact(e, c, text) { Ok((p, _)) => serde_json::to_string(&p).unwrap_or_default(), Err(x) => format!("NOT READ {x}") } }
fn largest(c: &Country) -> usize { (0..c.regions.len()).max_by(|a, b| c.regions[*a].pop.total().total_cmp(&c.regions[*b].pop.total())).unwrap_or(0) }

fn act(e: &mut Engine, c: CountryId, case: &str) -> String {
    let (name, size) = case.split_once(':').map_or((case, None), |(a, b)| (a, b.parse::<f64>().ok()));
    match name {
        "base" => String::new(),
        "placebo" => law(e, c, "Declare a new national holiday."),
        "freeze" => law(e, c, "Freeze rents."),
        "open" => law(e, c, "Open the borders to all immigrants."),
        "arrive" | "leave" => {
            let k = size.unwrap_or(0.05) * if name == "leave" { -1.0 } else { 1.0 };
            let c = e.world.country_mut(c);
            let r = largest(c);
            for band in &mut c.regions[r].pop.ages[4..9] { for x in band.iter_mut() { *x *= 1.0 + 2.4 * k; } }
            format!("region {} {:+.1}%", r, 100.0 * k)
        }
        "fewer" => { let k = size.unwrap_or(0.05); for r in &mut e.world.country_mut(c).regions { r.econ.home.count *= 1.0 - k; } format!("homes -{:.1}%", 100.0 * k) }
        "policy" => String::new(),
        _ => {
            let Some(p) = e.data.find_policy(name) else { return format!("unknown case {name}") };
            let was = e.world.country(c).policies[p.i()];
            e.world.country_mut(c).policies[p.i()] = was + size.unwrap_or(0.01);
            format!("{name} {was} -> {}", was + size.unwrap_or(0.01))
        }
    }
}

fn read(e: &Engine, c: CountryId) -> Value {
    let x = e.world.country(c);
    let n = x.population();
    let view = e.query(Viewer { country: Some(c), omniscient: true }, "economy.housing", &json!({"country": x.iso3})).unwrap_or(Value::Null);
    let mut view = view;
    if let Some(m) = view.as_object_mut() { for k in ["history", "tools", "money"] { m.remove(k); } }
    let homes: Vec<Value> = x.regions.iter().map(|r| {
        let mut h = serde_json::to_value(&r.econ.home).unwrap_or_default();
        if let Some(m) = h.as_object_mut() { m.retain(|_, v| v.is_number()); }
        json!({"pop": r.pop.total(), "births": r.pop.births_y, "home": h, "gdp": r.econ.gdp_y, "groups": r.groups.iter().map(|g| [g.size, g.approval, g.income]).collect::<Vec<_>>()})
    }).collect();
    let mut whole = serde_json::to_value(&x.econ.x.homes).unwrap_or_default();
    if let Some(m) = whole.as_object_mut() { m.retain(|_, v| v.is_number()); }
    json!({"pop": n, "births": x.regions.iter().map(|r| r.pop.births_y).sum::<f64>() / n * 1000.0, "migration": x.society.migration / n * 1000.0, "approval": x.politics.approval, "mood": x.society.mood, "cpi": x.econ.m.cpi, "real": x.econ.m.gdp_real, "gdp": x.econ.m.gdp, "unemployment": x.econ.m.unemployment, "rate": x.econ.m.policy_rate, "growth": x.econ.m.growth, "equity": x.econ.bank_equity / x.econ.m.gdp.max(1e-9), "loans": x.econ.loans / x.econ.m.gdp.max(1e-9),
        "issue": x.society.issues.iter().find(|i| i.0 == "issue.housing").map_or(0.0, |i| i.1), "drivers": x.society.drivers, "homes": whole, "view": view, "regions": homes})
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "homes <out.jsonl> <seeds> <start year> <years> <ISO3,...> <cases> [months between readings]";
    let part = |i: usize| a.get(i).expect(usage);
    let seeds: Vec<u64> = part(1).split(',').map(|x| x.parse().expect("seed")).collect();
    let (start, years): (i32, i32) = (part(2).parse().expect("start"), part(3).parse().expect("years"));
    let states: Vec<&str> = part(4).split(',').collect();
    let step: i32 = a.get(6).map_or(12, |x| x.parse().expect("months"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let ids: Vec<(String, CountryId)> = if states == ["all"] { data.countries.iter().map(|c| (c.iso3.clone(), data.find_country(&c.iso3).expect("country"))).collect() } else { states.iter().map(|k| (k.to_string(), data.find_country(k).expect("country"))).collect() };
    let mut out = std::io::BufWriter::new(std::fs::File::create(part(0)).expect("file"));
    for seed in seeds {
        for case in part(5).split(',') {
            let mut e = ni_server::new_engine(data.clone(), seed, "en");
            for _ in 0..3 { e.step_month(&[]); }
            for (k, c) in &ids { let said = act(&mut e, *c, case); if !said.is_empty() && ids.len() < 40 { println!("{seed} {case} {k}: {}", said.chars().take(300).collect::<String>()); } }
            for m in 0..=years * 12 {
                if m > 0 { e.step_month(&[]); }
                if m % step == 0 { for (k, c) in &ids { writeln!(out, "{}", json!({"seed": seed, "case": case, "month": m, "state": k, "v": read(&e, *c)})).expect("write"); } }
            }
            out.flush().expect("write");
            println!("{seed} {case} done");
        }
    }
}
