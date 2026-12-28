use ni_core::prelude::*;
use ni_market::belief;
use std::{collections::BTreeMap, sync::Arc};

const WEEK: &str = "A working week of 32 hours.";
const NAMES: [&str; 23] = ["index", "profits", "rates", "risk", "outlook", "firm", "flows", "earned", "paid", "gdp", "ask", "real", "usual", "growth", "news", "heat", "fear", "world", "foreign", "stake", "cheap", "names", "cap"];

type Row = [f64; 23];
struct Share { name: String, made: String, last: f64, fair: f64, flow: f64, earn: f64, capital: f64, held: f64 }
struct Track { rows: BTreeMap<String, Vec<Row>>, rules: BTreeMap<String, Vec<Vec<f64>>>, talk: Vec<(i32, String)>, firms: BTreeMap<(String, i32), BTreeMap<u32, Share>> }

fn laws(spec: &str) -> Vec<(String, String)> {
    let plain = |s: &str| match s { "week" => WEEK, "retire" => "Lower the retirement age to 55.", "child" => "Triple the child benefit.", "rent" => "Freeze rents.", "health" => "Privatise health care.", "holiday" => "Declare a new national holiday.", s => s }.to_string();
    spec.split('+').filter(|x| *x != "base").map(|x| { let (c, l) = x.split_once(':').unwrap(); (c.to_string(), plain(l)) }).collect()
}

fn play(d: &Arc<GameData>, seed: u64, spec: &str, states: &[String], months: i32) -> Track {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    for (c, l) in laws(spec) { let (told, _) = ni_server::programme::enact(&mut e, d.find_country(&c).unwrap(), &l).unwrap(); assert!(told.iter().all(|p| p["done"].as_array().is_some_and(|x| !x.is_empty())), "{c}: {l}"); }
    let mut t = Track { rows: BTreeMap::new(), rules: BTreeMap::new(), talk: vec![], firms: BTreeMap::new() };
    let mut sums: BTreeMap<String, [f64; 6]> = BTreeMap::new();
    for m in 1..=months {
        let from = e.world.events.len();
        e.step_month(&[]);
        for k in states {
            let id = d.find_country(k).unwrap();
            let c = e.world.country(id);
            let (f, i) = (&c.market, &c.market.mind);
            let s = sums.entry(k.clone()).or_default();
            for (a, b) in s.iter_mut().zip(f.parts) { *a += b; }
            let ln = |x: f64| x.max(1e-9).ln();
            let (earned, paid) = f.list.iter().fold((0.0, 0.0), |a, l| (a.0 + l.earn, a.1 + belief::payout(l)));
            let row = [ln(f.index), s[0], s[1], s[2], s[3], s[4], s[5], ln(earned), ln(paid), ln(c.econ.m.gdp_real), belief::normal_yield(c), i.real, i.usual, i.growth, i.news, ln(ni_market::exchange::attention(i.quick, belief::usual_var(i))), ln(e.world.market.fear / e.world.market.usual), ln(e.world.market.index), f.list.iter().map(|l| l.foreign() * l.last).sum::<f64>() / f.cap.max(1e-9), i.stake / c.econ.m.gdp, i.cheap, f.list.len() as f64, ln(f.cap)];
            t.rows.entry(k.clone()).or_default().push(row);
            t.rules.entry(k.clone()).or_default().push(c.policies.clone());
            if m % 6 == 0 || m + 3 > months { t.firms.insert((k.clone(), m), f.list.iter().map(|l| { let x = &c.firms[l.firm as usize]; (l.firm, Share { name: x.name.clone(), made: e.data.industries[x.industry.i()].id.clone(), last: l.last, fair: l.fair, flow: l.flow, earn: l.earn, capital: l.capital, held: x.owners.iter().map(|o| o.1).sum() }) }).collect()); }
            for x in &f.tidings { t.talk.push((m, format!("{k} tiding {:+.3} {:?}", x.0, e.world.causes.get(x.1.0 as usize).map(|c| (&c.key, &c.args))))); }
            for x in e.world.events[from..].iter().filter(|x| x.countries.contains(&id) && x.importance >= 40.0) { t.talk.push((m, format!("{k} event {} {:.0}", x.key, x.importance))); }
        }
    }
    t
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seeds: Vec<u64> = a[0].split(',').map(|x| x.parse().unwrap()).collect();
    let months: i32 = a[1].parse().unwrap();
    let states: Vec<String> = a[2].split(',').map(String::from).collect();
    let loud = std::env::var("LOUD").is_ok();
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    for seed in seeds {
        let runs: Vec<Track> = std::thread::scope(|s| a[3..].iter().map(|x| { let (d, states) = (&d, &states); s.spawn(move || play(d, seed, x, states, months)) }).collect::<Vec<_>>().into_iter().map(|x| x.join().unwrap()).collect());
        for (n, r) in runs.iter().enumerate().skip(1) {
            for k in &states {
                let gap = |m: usize| -> Vec<f64> { runs[0].rows[k][m].iter().zip(&r.rows[k][m]).map(|(b, v)| v - b).collect() };
                let first = if loud { 0 } else { months as usize - 1 };
                for m in first..months as usize { println!("{seed} {} {k} {:2} {}", a[3 + n], m + 1, gap(m).iter().zip(NAMES).map(|(v, k)| format!("{k} {v:+.4}")).collect::<Vec<_>>().join(" ")); }
            }
            if loud { for k in &states { for m in 1..months as usize { for (i, p) in d.policies.iter().enumerate() {
                let [b0, b1, v0, v1] = [runs[0].rules[k][m - 1][i], runs[0].rules[k][m][i], r.rules[k][m - 1][i], r.rules[k][m][i]];
                if ((v1 - v0) - (b1 - b0)).abs() > 0.02 * (p.max - p.min).abs() { println!("{seed} {} RULE {k} {:2} {} {b0:.3}->{b1:.3} here {v0:.3}->{v1:.3}", a[3 + n], m + 1, p.id); }
            } } } }
            if loud { for ((k, m), base) in &runs[0].firms {
                let mine = &r.firms[&(k.clone(), *m)];
                let all: f64 = base.values().map(|x| x.last).sum();
                let mut v: Vec<(f64, String)> = base.iter().filter_map(|(i, b)| { let x = mine.get(i)?; Some((b.last / all * (x.fair / b.fair).ln(), format!("{} {} weight {:.3} price {:+.3} fair {:+.3} flow {:.0}->{:.0} earn {:.0}->{:.0} capital {:.0}->{:.0} held {:.2}->{:.2}", b.name, b.made, b.last / all, (x.last / b.last).ln(), (x.fair / b.fair).ln(), b.flow, x.flow, b.earn, x.earn, b.capital, x.capital, b.held, x.held))) }).collect();
                v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
                println!("{seed} {} FIRMS {k} {m} sum {:+.4}", a[3 + n], v.iter().map(|x| x.0).sum::<f64>());
                for x in v.iter().take(8) { println!("    {:+.4} {}", x.0, x.1); }
                for (i, x) in base.iter().filter(|x| !mine.contains_key(x.0)) { println!("    gone {i} {} weight {:.3}", x.name, x.last / all); }
                for (i, x) in mine.iter().filter(|x| !base.contains_key(x.0)) { println!("    come {i} {} weight {:.3}", x.name, x.last / all); }
            } }
            if loud { for x in &r.talk { if !runs[0].talk.contains(x) { println!("{seed} {} only {:2} {}", a[3 + n], x.0, x.1); } } for x in &runs[0].talk { if !r.talk.contains(x) { println!("{seed} {} lost {:2} {}", a[3 + n], x.0, x.1); } } }
        }
        if loud { for k in &states { for (m, r) in runs[0].rows[k].iter().enumerate() { println!("{seed} level {k} {:2} {}", m + 1, r.iter().zip(NAMES).map(|(v, k)| format!("{k} {v:+.4}")).collect::<Vec<_>>().join(" ")); } } }
    }
}
