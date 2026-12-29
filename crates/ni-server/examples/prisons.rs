use ni_core::prelude::*;
use std::sync::Arc;

const PLACEBO: &str = "Increase lobbying transparency.";

fn quant(v: &mut [f64], q: f64) -> f64 { v.sort_by(f64::total_cmp); v[((v.len() - 1) as f64 * q).round() as usize] }

fn quiet(data: &Arc<GameData>, seed: u64) -> Engine {
    let mut e = Engine::new(data.clone(), vec![Box::new(ni_society::SocietySystem)], Box::new(Idle), seed, "en");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } }
    e.world.plagues.calm = true;
    e
}

fn long(data: Arc<GameData>, seed: u64, years: i32, alone: bool) {
    let mut e = if alone { quiet(&data, seed) } else { ni_server::new_engine(data.clone(), seed, "en") };
    e.step_month(&[]);
    let big = |e: &Engine| -> Vec<(String, f64, f64, f64, u32)> { e.world.countries.iter().filter(|c| c.alive() && c.population() > 1000.0).map(|c| { let x = &c.society.prisons; (c.iso3.clone(), x.total(), x.crowd(), c.society.crime, x.riots) }).collect() };
    let first = big(&e);
    let zero = e.world.clone();
    let service = |c: &Country| c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 { i.service / i.base } else { 1.0 });
    let (mut amnesties, mut riots, mut states) = (0, 0, 0);
    for y in 0..=years {
        if y % 5 == 0 || y == years {
            let now = big(&e);
            let mut r: Vec<f64> = now.iter().map(|x| x.1).collect();
            let people: f64 = e.world.countries.iter().filter(|c| c.alive()).map(|c| c.population()).sum();
            let held: f64 = e.world.countries.iter().filter(|c| c.alive()).map(|c| c.population() * c.society.prisons.total() / 1e5).sum();
            let mut crowd: Vec<f64> = now.iter().map(|x| x.2).collect();
            println!("year {y}: {}", now.iter().filter(|x| ["POL", "USA", "DEU", "BRA", "JPN", "RUS"].contains(&x.0.as_str())).map(|x| { let c = e.world.country(data.find_country(&x.0).unwrap()); format!("{} {:.0} (crime {:.2}, sentencing {:.2})", x.0, x.1, x.3, c.policy(data.policy("sentencing"))) }).collect::<Vec<_>>().join(", "));
            println!("year {y}: {} states, inmates per 100k p5 {:.0} p25 {:.0} median {:.0} p75 {:.0} p95 {:.0} max {:.0}; world {:.1} million, {:.0} per 100k; occupancy median {:.2}, over 100% {:.0}%; amnesties {amnesties} riots {riots} in {states} state-years", now.len(), quant(&mut r, 0.05), quant(&mut r, 0.25), quant(&mut r, 0.5), quant(&mut r, 0.75), quant(&mut r, 0.95), quant(&mut r, 1.0), held / 1000.0, held / people * 1e5, quant(&mut crowd, 0.5), 100.0 * crowd.iter().filter(|x| **x > 1.0).count() as f64 / crowd.len() as f64);
        }
        if y == years { break; }
        let from = e.world.date;
        for _ in 0..12 {
            let before: Vec<Option<Date>> = e.world.countries.iter().map(|c| c.society.prisons.amnesty).collect();
            let was: u32 = e.world.countries.iter().map(|c| c.society.prisons.riots).sum();
            e.step_month(&[]);
            amnesties += e.world.countries.iter().zip(&before).filter(|(c, b)| c.society.prisons.amnesty != **b && c.society.prisons.amnesty.is_some_and(|d| d >= from)).count();
            riots += e.world.countries.iter().map(|c| c.society.prisons.riots).sum::<u32>().saturating_sub(was);
        }
        states += e.world.countries.iter().filter(|c| c.full()).count();
    }
    let last = big(&e);
    let mut far: Vec<(f64, String)> = first.iter().filter_map(|a| last.iter().find(|b| b.0 == a.0).map(|b| ((b.1 / a.1).ln(), format!("{} {:.0}→{:.0} (crime {:.2}→{:.2}, occupancy {:.2}→{:.2}, riots {})", a.0, a.1, b.1, a.3, b.3, a.2, b.2, b.4)))).collect();
    far.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut change: Vec<f64> = far.iter().map(|x| x.0.exp()).collect();
    println!("rate against the start: p5 {:.2} p25 {:.2} median {:.2} p75 {:.2} p95 {:.2} max {:.2}", quant(&mut change, 0.05), quant(&mut change, 0.25), quant(&mut change, 0.5), quant(&mut change, 0.75), quant(&mut change, 0.95), quant(&mut change, 1.0));
    let harsh = data.policy("sentencing");
    let money = data.policy("spend_police");
    let mut why: [Vec<f64>; 13] = Default::default();
    for c in e.world.countries.iter().filter(|c| c.alive() && c.population() > 1000.0) {
        let x = &c.society.prisons;
        let old = zero.countries.get(c.id.i()).map_or(x, |o| &o.society.prisons);
        let of = |k: &str| { let p = data.policy(k); c.policy(p) - zero.countries.get(c.id.i()).map_or(c.policy(p), |o| o.policy(p)) };
        let row = [c.society.crime / x.at("crime"), x.entered / x.at("entered"), (prison_rules(&data).oftener * (c.policy(harsh) - x.at("harsh"))).exp(), c.policy(money) / x.at("money").max(1e-9), x.term[0] / x.term0[0], service(c) / service(zero.countries.get(c.id.i()).unwrap_or(c)).max(1e-9), 1.0 + of("police_powers"), 1.0 + of("anticorruption"), 1.0 + of("organized_crime_focus"), x.back / x.entered.max(1e-9), 1.0 + (x.held[4] - old.held[4]) / old.total().max(1e-9), (x.total() - x.held[4]) / (old.total() - old.held[4]).max(1e-9), x.remand() / old.remand().max(1e-9)];
        for (v, y) in why.iter_mut().zip(row) { v.push(y); }
    }
    for (name, v) in ["crime", "entries", "readiness to use custody", "police money", "terms", "police service", "police powers", "anticorruption", "focus on gangs", "returning as a share of entries", "political prisoners as a part of the total", "all but the political", "on remand"].iter().zip(&mut why) { println!("{name} against the start: p25 {:.2} median {:.2} p75 {:.2}", quant(v, 0.25), quant(v, 0.5), quant(v, 0.75)); }
    let mut groups: std::collections::BTreeMap<&str, Vec<f64>> = Default::default();
    for (iso, was, ..) in &first { if let (Some(b), Some(id)) = (last.iter().find(|b| b.0 == *iso), data.find_country(iso)) { groups.entry(data.countries[id.i()].continent.as_str()).or_default().push(b.1 / was); } }
    for (name, v) in &mut groups { println!("{name}: {} states, rate against the start p5 {:.2} median {:.2} p95 {:.2}", v.len(), quant(v, 0.05), quant(v, 0.5), quant(v, 0.95)); }
    let r = prison_rules(&data);
    let mut split: Vec<(&str, Vec<f64>)> = ["entries", "new cases", "cases closed", "readiness to use custody", "crime", "money for the police", "police service", "powers", "honesty", "focus on gangs", "return from the pool", "pool", "return through jobs"].map(|k| (k, vec![])).to_vec();
    for c in e.world.countries.iter().filter(|c| c.alive() && c.population() > 1000.0) {
        let Some(o) = zero.countries.get(c.id.i()).filter(|o| o.iso3 == c.iso3) else { continue };
        let (x, y) = (&c.society.prisons, &o.society.prisons);
        let share = |f: &dyn Fn(&Country) -> f64| (f(c) / f(o).max(1e-9)).max(1e-6).ln();
        let g = |c: &Country, k: &str| c.policy(data.policy(k));
        let paid = |c: &Country| g(c, "spend_police").max(r.solved_floor) * if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
        let row = [(x.entered / y.entered.max(1e-9)).ln(), ((x.entered - x.back) / (y.entered - y.back).max(1e-9)).ln(), (x.judged / y.judged.max(1e-9)).ln(), r.oftener * (g(c, "sentencing") - x.at("harsh")), (c.society.crime / x.at("crime")).ln(), r.solved_money * share(&paid), share(&|c| 1.0 - r.solved_service + r.solved_service * service(c)), share(&|c| r.solved_powers[0] + r.solved_powers[1] * g(c, "police_powers")), share(&|c| r.solved_honesty[0] + r.solved_honesty[1] * g(c, "anticorruption")), share(&|c| 1.0 + r.solved_gangs * g(c, "organized_crime_focus")), ((x.back / x.loose.max(1e-9)) / (y.back / y.loose.max(1e-9)).max(1e-9)).ln(), (x.loose / y.loose.max(1e-9)).ln(), (r.jobs * (c.econ.m.unemployment - x.at("jobless"))).clamp(r.jobs_bound[0], r.jobs_bound[1])];
        for (v, z) in split.iter_mut().zip(row) { if z.is_finite() { v.1.push(z); } }
    }
    for (k, v) in &split { println!("in logarithms, mean of the states: {k} {:+.3}", v.iter().sum::<f64>() / v.len().max(1) as f64); }
    for c in e.world.countries.iter().filter(|c| c.alive() && c.population() > 1000.0) {
        let Some(o) = zero.countries.get(c.id.i()).filter(|o| o.iso3 == c.iso3) else { continue };
        let (x, y) = (&c.society.prisons, &o.society.prisons);
        println!("state,{},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.4},{:.4},{:.3},{:.3}", c.iso3, y.total(), x.total(), y.entered, x.entered, y.back, x.back, y.loose, x.loose, c.econ.m.unemployment, o.econ.m.unemployment, c.society.crime / x.at("crime"), x.at("stay"));
    }
    println!("fell most: {:#?}", far.iter().take(6).map(|x| &x.1).collect::<Vec<_>>());
    println!("rose most: {:#?}", far.iter().rev().take(6).map(|x| &x.1).collect::<Vec<_>>());
}

fn laws(data: Arc<GameData>, months: i32, seeds: &[u64], isos: &[&str], texts: &[String]) {
    let states: Vec<CountryId> = isos.iter().map(|k| data.find_country(k).expect("country")).collect();
    let run = |seed: u64, text: Option<&str>| {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if let Some(t) = text { for c in &states { let (points, _) = ni_server::programme::enact(&mut e, *c, t).expect("law"); println!("  seed {seed}, {}: {t} -> {}", e.world.country(*c).iso3, points.iter().map(|p| p["done"].to_string()).collect::<String>().chars().take(160).collect::<String>()); } }
        let read = |e: &Engine| states.iter().map(|c| { let c = e.world.country(*c); [c.society.crime, c.society.prisons.total(), c.society.prisons.due / c.econ.m.gdp, c.politics.approval, c.econ.m.unemployment, c.policy(data.policy("sentencing")), c.policy(data.policy("spend_police")), c.society.prisons.amnesty.map_or(0.0, |d| f64::from(d.0)), c.politics.government.since.0.into()] }).collect::<Vec<_>>();
        let mut path = vec![];
        for m in 1..=months { e.step_month(&[]); if m == 1 || m == 6 || m % 12 == 0 { path.push((m, read(&e))); } }
        path
    };
    for s in seeds {
        let base = run(*s, None);
        for t in std::iter::once(PLACEBO).chain(texts.iter().map(String::as_str)) {
            let with = run(*s, Some(t));
            for (i, k) in isos.iter().enumerate() { for ((m, a), (_, b)) in base.iter().zip(&with) { let r = |q: usize| 100.0 * (b[i][q] / a[i][q] - 1.0); println!("    {k} month {m}: crime {:+.2}%, inmates {:+.1}%, cost {:+.1}%, approval {:+.2}%, unemployment {:+.2}%; sentencing {:.2}→{:.2}, police money {:.4}→{:.4}, last amnesty {}→{}, government since {}→{}", r(0), r(1), r(2), r(3), r(4), a[i][5], b[i][5], a[i][6], b[i][6], a[i][7], b[i][7], a[i][8], b[i][8]); } }
        }
    }
}

fn figures(data: Arc<GameData>, months: i32, seeds: &[u64], isos: &[&str], keys: &[&str], texts: &[String]) {
    let states: Vec<CountryId> = isos.iter().map(|k| data.find_country(k).expect("country")).collect();
    let run = |seed: u64, text: Option<&str>| {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if let Some(t) = text { for c in &states { let (points, _) = ni_server::programme::enact(&mut e, *c, t).expect("law"); if *c == states[0] { println!("  {t} -> {}", points.iter().map(|p| p["done"].to_string()).collect::<String>().chars().take(300).collect::<String>()); } } }
        let mut path = vec![];
        for m in 1..=months { e.step_month(&[]); if m == 1 || m == 6 || m % 12 == 0 { path.push((m, states.iter().map(|c| ni_server::probe::figures(&e, *c)).collect::<Vec<_>>())); } }
        path
    };
    for s in seeds {
        let base = run(*s, None);
        if keys == ["names"] { for (k, v) in &base[0].1[0] { println!("{k} = {v:.5}"); } return; }
        for t in std::iter::once(PLACEBO).chain(texts.iter().map(String::as_str)) {
            let with = run(*s, Some(t));
            for (i, k) in isos.iter().enumerate() { for ((m, a), (_, b)) in base.iter().zip(&with) { println!("    seed {s}, {k} month {m}: {}", keys.iter().map(|q| { let (x, y) = (a[i].get(*q).copied().unwrap_or(f64::NAN), b[i].get(*q).copied().unwrap_or(f64::NAN)); format!("{} {x:.4}→{y:.4} ({:+.2}%)", q.rsplit('.').next().unwrap_or(q), 100.0 * (y / x - 1.0)) }).collect::<Vec<_>>().join(", ")); } }
        }
    }
}

fn trace(data: Arc<GameData>, months: i32, seed: u64, iso: &str, text: &str) {
    let id = data.find_country(iso).expect("country");
    let run = |law: Option<&str>| {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        if let Some(t) = law { ni_server::programme::enact(&mut e, id, t).expect("law"); }
        (1..=months).map(|m| {
            let from = e.world.date;
            e.step_month(&[]);
            let (w, c) = (&e.world, e.world.country(id));
            let mut facts: std::collections::BTreeMap<String, String> = data.policies.iter().zip(&c.policies).map(|(p, v)| (format!("policy {}", p.id), format!("{v:.4}"))).collect();
            for x in &c.measures { facts.insert(format!("law {:?}", x.op).replace(char::is_numeric, "").chars().take(180).collect(), format!("since {:?}, {}", x.since, w.causes.get(x.cause.i()).map_or("", |k| k.key.as_str()))); }
            for x in w.events.iter().filter(|x| x.date >= from && x.countries.contains(&id)) { facts.insert(format!("month {m}: event {} {:?}", x.key, x.args).chars().take(220).collect(), "seen".into()); }
            for (n, x) in w.causes.iter().enumerate().rev().take_while(|x| x.1.date >= from).filter(|x| x.1.actor == Some(id)) { let _ = n; facts.insert(format!("month {m}: cause {} {:?}", x.key, x.args).chars().take(220).collect(), "seen".into()); }
            for b in &c.politics.bills { facts.insert(format!("bill {} {:?}", b.title, b.ops).chars().take(220).collect(), format!("{:?}, vote on {:?}", b.stage, b.vote_on)); }
            facts.insert("last amnesty".into(), format!("{:?}", c.society.prisons.amnesty));
            let x = &c.society.prisons;
            (facts, [x.entered, c.society.crime, x.held[2], c.econ.x.funding, c.politics.approval])
        }).collect::<Vec<_>>()
    };
    let base = run(None);
    for law in [PLACEBO, text] {
        println!("{iso}, seed {seed}: {law}");
        let with = run(Some(law));
        let mut told = std::collections::BTreeMap::new();
        for (m, ((a, n), (b, v))) in base.iter().zip(&with).enumerate() {
            println!("  month {}: entries {:+.2}%, crime {:+.2}%, held for drugs {:+.2}%, money {:+.2}%, approval {:+.2}%", m + 1, 100.0 * (v[0] / n[0] - 1.0), 100.0 * (v[1] / n[1] - 1.0), 100.0 * (v[2] / n[2] - 1.0), 100.0 * (v[3] / n[3] - 1.0), 100.0 * (v[4] / n[4] - 1.0));
            let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for k in keys { let (x, y) = (a.get(k), b.get(k)); if x != y { let line = format!("{} -> {}", x.map_or("none", String::as_str), y.map_or("none", String::as_str)); if told.get(k) != Some(&line) { println!("    {k}: {line}"); told.insert(k.clone(), line); } } else if told.remove(k).is_some() { println!("    {k}: the same again"); } }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let start = a.get(3).filter(|_| a[0] == "long" || a[0] == "alone").and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    match a.first().map(String::as_str) {
        Some(k @ ("long" | "alone")) => long(data, a.get(1).and_then(|x| x.parse().ok()).unwrap_or(1), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(20), k == "alone"),
        Some("laws") => {
            let seeds: Vec<u64> = a[2].split(',').filter_map(|s| s.parse().ok()).collect();
            laws(data, a[1].parse().expect("months"), &seeds, &a[3].split(',').collect::<Vec<_>>(), &a[4..]);
        }
        Some("figures") => {
            let seeds: Vec<u64> = a[2].split(',').filter_map(|s| s.parse().ok()).collect();
            figures(data, a[1].parse().expect("months"), &seeds, &a[3].split(',').collect::<Vec<_>>(), &a[4].split(',').collect::<Vec<_>>(), &a[5..]);
        }
        Some("trace") => trace(data, a[1].parse().expect("months"), a[2].parse().expect("seed"), &a[3], &a[4]),
        _ => println!("long <seed> <years> [start] | trace <months> <seed> <ISO3> <sentence> | laws <months> <seeds> <ISO3,...> <sentence>..."),
    }
}
