use ni_core::prelude::*;
use ni_politics::night::{Claim, Count};
use std::{collections::BTreeMap, sync::Arc};

fn true_at_the_end(c: Claim, e: &Election, n: &Night) -> bool {
    let over = n.seats / 2 + 1;
    let ruled: u32 = n.ruled.iter().filter_map(|i| e.seats.get(*i as usize)).sum();
    let top = |v: &[f64]| (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap() as u8;
    match c { Claim::First(i) | Claim::Elected(i) => top(&e.votes) == i, Claim::Majority(i) => e.seats[i as usize] >= over, Claim::Hung => e.seats.iter().all(|s| *s < over), Claim::Keeps => ruled >= over, Claim::Loses => ruled < over, Claim::Enters(i) => e.seats[i as usize] > 0 }
}

fn main() {
    let arg = |i: usize| std::env::args().nth(i);
    let seeds: Vec<u64> = arg(1).unwrap_or("11,12".into()).split(',').filter_map(|s| s.parse().ok()).collect();
    let months: u32 = arg(2).and_then(|s| s.parse().ok()).unwrap_or(36);
    let loud = std::env::var("LOUD").is_ok();
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let voice = night_rules(&data).voice;
    let (mut errors, mut scaled, mut worst, mut wrong, mut claims, mut slow, mut gap) = (vec![], vec![], vec![], 0, 0, 0.0f64, 0.0f64);
    let mut held: BTreeMap<usize, [u32; 3]> = BTreeMap::new();
    let mut odds: BTreeMap<usize, [f64; 3]> = BTreeMap::new();
    let mut nights = 0;
    let mut tried: BTreeMap<(u64, String, i32), (Vec<f64>, f64, usize)> = BTreeMap::new();
    for seed in &seeds {
        let mut e = ni_server::new_engine(data.clone(), *seed, "en");
        for _ in 0..months {
            let date = e.world.date;
            e.step_month(&[]);
            for c in e.world.country_ids() {
                if let Some(t) = e.world.country(c).politics.trail.as_ref().filter(|t| t.begun && !t.counted) {
                    let v = e.query(Viewer { country: Some(c), omniscient: true }, "politics.trail", &json!({})).expect("a campaign");
                    let gone: Vec<f64> = v["parties"].as_array().unwrap().iter().filter(|p| p["share"].as_f64() >= Some(voice)).filter_map(|p| p["moved"].as_f64()).collect();
                    let most = t.debate.iter().flat_map(|d| &d.gain).fold(0.0f64, |m, x| m.max(x.abs()));
                    tried.insert((*seed, e.world.country(c).iso3.clone(), t.vote.0), (gone, most, t.stands.len()));
                }
                let co = e.world.country(c);
                for x in co.politics.elections.iter().filter(|x| x.date >= date) {
                    let Some(n) = &x.night else { continue };
                    nights += 1;
                    let count = Count::new(n, &data, &x.seats);
                    let all: f64 = n.places.iter().map(Booth::cast).sum();
                    for (j, v) in x.votes.iter().enumerate() { gap = gap.max((n.places.iter().map(|p| p.votes[j]).sum::<f64>() / all - v).abs()); }
                    if n.places.iter().all(|p| p.exit.is_empty()) { continue; }
                    let poll = count.poll();
                    let mine: Vec<f64> = x.votes.iter().zip(&poll).filter(|(v, _)| **v >= voice && **v < 0.999).map(|(v, q)| q - v).collect();
                    if x.fraud < 1e-6 && !mine.is_empty() {
                        for (v, q) in x.votes.iter().zip(&poll).filter(|(v, _)| **v >= voice && **v < 0.999) { errors.push((q - v).abs() * 100.0); scaled.push((q - v).powi(2) / (v * (1.0 - v))); }
                        worst.push(mine.iter().map(|x| x.abs()).sum::<f64>() / mine.len() as f64 * 100.0);
                    }
                    let begun = std::time::Instant::now();
                    let hours = count.hours();
                    let frames: Vec<_> = hours.iter().map(|h| count.frame(*h)).collect();
                    let moments = count.moments(&hours);
                    slow = slow.max(begun.elapsed().as_secs_f64());
                    for f in &frames {
                        let Some(a) = &f.ahead else { continue };
                        let k = (f.counted * 10.0 + 1e-6).floor() as usize;
                        let y = held.entry(k).or_default();
                        for (s, r) in x.seats.iter().zip(&a.seats) { if *s == 0 && r[2] == 0 { continue; } y[0] += 1; if *s >= r[0] && *s <= r[2] { y[1] += 1; } y[2] += r[2] - r[0]; }
                        let y = odds.entry(k).or_default();
                        let top = (0..x.votes.len()).max_by(|a, b| x.votes[*a].total_cmp(&x.votes[*b])).unwrap();
                        let said = (0..a.lead.len()).max_by(|b, c| a.lead[*b].total_cmp(&a.lead[*c])).unwrap();
                        y[0] += 1.0; y[1] += a.lead[said]; if said == top { y[2] += 1.0; }
                    }
                    for (h, m) in &moments { claims += 1; if !true_at_the_end(*m, x, n) { wrong += 1; println!("WRONG {} {:?} {m:?} at {h:.2}", co.iso3, x.date); } }
                    if loud {
                        let say: Vec<String> = moments.iter().map(|(h, m)| format!("{} {:.1}h", m.id(), h)).collect();
                        println!("{seed} {} {:?} {:?} places {} hours {:.1} error {:.2} fraud {:.3} {}", co.iso3, x.date, x.kind, n.places.len(), hours.last().unwrap(), worst.last().unwrap_or(&0.0), x.fraud, say.join(", "));
                    }
                }
            }
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    worst.sort_by(f64::total_cmp);
    println!("nights {nights}, polls {}, lists {}, mean error {:.3} points, scaled {:.4}, by election: middle {:.2}, nine in ten under {:.2}, worst {:.2}", worst.len(), errors.len(), mean(&errors), mean(&scaled).sqrt(), worst.get(worst.len() / 2).unwrap_or(&0.0), worst.get(worst.len() * 9 / 10).unwrap_or(&0.0), worst.last().unwrap_or(&0.0));
    for (k, [n, h, w]) in held { let o = odds[&k]; println!("counted {:>3}%: seats held {:.3} of {n}, width {:.1}; leader named with {:.3}, right {:.3} of {}", k * 10, h as f64 / n.max(1) as f64, w as f64 / n.max(1) as f64, o[1] / o[0], o[2] / o[0], o[0]); }
    let gone: Vec<f64> = tried.values().flat_map(|x| &x.0).map(|x| x.abs() * 100.0).collect();
    let talks: Vec<f64> = tried.values().map(|x| x.1 * 100.0).filter(|x| *x > 0.0).collect();
    println!("campaigns {}, promises for one {:.1}, change of a list {:.3} points, largest {:.2}; debates {}, largest change of one {:.3} points on average, {:.2} at most", tried.len(), mean(&tried.values().map(|x| x.2 as f64).collect::<Vec<_>>()), mean(&gone), gone.iter().fold(0.0f64, |a, b| a.max(*b)), talks.len(), mean(&talks), talks.iter().fold(0.0f64, |a, b| a.max(*b)));
    println!("claims {claims}, undone {wrong}; votes of places against the result: {gap:.2e}; slowest night {slow:.2} s");
}
