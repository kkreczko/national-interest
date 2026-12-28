use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

const BANDS: [(f64, f64); 5] = [(0.0, 3000.0), (3000.0, 8000.0), (8000.0, 20000.0), (20000.0, 40000.0), (40000.0, 1e12)];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, usize) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), ni_core::genesis::START_YEAR).expect("data"));
    let closed = ni_politics::grip::book(&data).weights.closed;
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    if args.get(3).is_some_and(|x| x == "nudge") { for g in e.world.countries.iter_mut().flat_map(|c| &mut c.regions).flat_map(|r| &mut r.groups) { g.approval = (g.approval + 1e-6).min(1.0); } }
    let rich: Vec<f64> = e.world.countries.iter().map(|c| data.countries[c.id.i()].ind("gdp_pc_ppp") / c.econ.m.gdp_real.max(1e-9) * c.population()).collect();
    let income = |c: &Country| rich[c.id.i()] * c.econ.m.gdp_real / c.population().max(1e-9);
    let free = |c: &Country| c.politics.regime.democratic();
    let fair = |c: &Country, was: bool| free(c) && ni_politics::grip::tilt(c, &data) < if was { closed + 0.05 } else { closed - 0.05 };
    let start: Vec<f64> = e.world.countries.iter().filter(|c| free(c)).map(|c| ni_politics::grip::tilt(c, &data)).collect();
    println!("seed {seed}: {} democracies at the start, tilt already past the line in {}", start.len(), start.iter().filter(|x| **x >= closed).count());
    let mut flag: Vec<Vec<bool>> = vec![e.world.countries.iter().map(free).collect()];
    let mut real: Vec<Vec<bool>> = vec![e.world.countries.iter().map(|c| fair(c, true)).collect()];
    let mut wealth: Vec<Vec<f64>> = vec![e.world.countries.iter().map(income).collect()];
    let (mut tries, mut news) = (BTreeMap::<(bool, usize, &str), usize>::new(), vec![]);
    let (mut eroded, mut left) = (0, 0);
    let (mut worn, mut votes) = (std::collections::BTreeSet::<u16>::new(), Vec::<String>::new());
    let mut heads: Vec<(PersonId, f64)> = e.world.countries.iter().map(|c| (c.politics.leader(), ni_politics::grip::tilt(c, &data))).collect();
    let (mut wish, mut laws) = ([[0usize; 5]; 5], [[0usize; 2]; 5]);
    for _ in 0..years {
        for c in e.world.countries.iter().filter(|c| free(c)) {
            let band = BANDS.iter().position(|b| income(c) >= b.0 && income(c) < b.1).unwrap_or(4);
            let s = ni_politics::grip::stake(&e.world, &data, c.id);
            wish[band][0] += 1;
            wish[band][1] += usize::from(s.danger > 0.3);
            if s.value > 0.0 { wish[band][2] += 1; let x = ni_politics::grip::chance(&e.world, &data, c.id).unwrap_or(0.0); wish[band][3] += usize::from(x >= 0.2); wish[band][4] += usize::from(x >= 0.5); }
            if args.last().is_some_and(|x| x == "trace") && band < 2 { println!("army {} {} pillars {:.2} {:.2} power {:.2} {:.2} legitimacy {:.2} risk {:.2} conspiracy {:.2}", e.world.date.year(), c.iso3, c.politics.pillars[0], c.politics.pillars[1], c.politics.pillar_power[0], c.politics.pillar_power[1], c.politics.legitimacy, c.politics.coup_risk, c.services.pressure.conspiracy); }
            if args.last().is_some_and(|x| x == "trace") && s.danger > 0.3 { println!("{} {} {:.2} {}", e.world.date.year(), c.iso3, s.value, s.parts.iter().map(|x| format!("{} {:.2}", x.0, x.1)).collect::<Vec<_>>().join(" ")); }
        }
        let since = e.world.date;
        for _ in 0..12 {
            let seen = e.world.events.len();
            e.step_month(&[]);
            for x in &e.world.events[seen.min(e.world.events.len())..] {
                let Some(c) = x.countries.first().map(|c| e.world.country(*c)) else { continue };
                let k = match x.key.as_str() { "politics.coup" => "won", "politics.coup_failed" => "failed", "politics.plot_foiled" => "foiled", "politics.democracy_ends" => "worn", "politics.revolution" => "revolution", _ => continue };
                if k == "worn" { worn.insert(c.id.0); }
                let (was, money) = (flag.last().unwrap()[c.id.i()], wealth.last().unwrap()[c.id.i()]);
                let band = BANDS.iter().position(|b| money >= b.0 && money < b.1).unwrap_or(4);
                *tries.entry((was, band, k)).or_default() += 1;
                news.push(format!("{}-{:02} {} {k} ({})", x.date.year(), x.date.month(), c.iso3, if was { "democracy" } else { "other" }));
            }
            for x in e.world.events[seen.min(e.world.events.len())..].iter().filter(|x| matches!(x.key.as_str(), "politics.election" | "politics.election_president")) {
                let Some(c) = x.countries.first().map(|c| e.world.country(*c)) else { continue };
                if !worn.contains(&c.id.0) { continue; }
                let Some(l) = c.politics.elections.last() else { continue };
                votes.push(format!("{}-{:02} {} {} stolen {:.2} fairness {:.2} approval {:.2} winner's vote {:.2} legitimacy {:.2} revolt {:.2} now {:?}", x.date.year(), x.date.month(), c.iso3, x.key.trim_start_matches("politics."), l.fraud, c.policy(data.policy("election_fairness")), c.politics.approval, l.winner.map_or(0.0, |i| l.votes[i as usize]), c.politics.legitimacy, c.politics.revolt, c.politics.regime));
            }
            for c in &e.world.countries {
                let h = &mut heads[c.id.i()];
                let now = ni_politics::grip::tilt(c, &data);
                if h.0 != c.politics.leader() { if now > h.1 + 0.05 { eroded += 1; left += usize::from(c.politics.past.last().is_some_and(|g| g.fall.as_deref() == Some("election"))); } *h = (c.politics.leader(), now); }
            }
        }
        for c in e.world.countries.iter().filter(|c| flag.last().unwrap()[c.id.i()]) {
            let band = BANDS.iter().position(|b| income(c) >= b.0 && income(c) < b.1).unwrap_or(4);
            for l in c.politics.laws.iter().filter(|l| l.date >= since) { let x = ni_politics::grip::moved(ni_politics::grip::book(&data), l); if x > 0.0 { laws[band][0] += 1; } else if x < 0.0 { laws[band][1] += 1; } }
        }
        flag.push(e.world.countries.iter().map(free).collect());
        let was = real.last().unwrap().clone();
        real.push(e.world.countries.iter().map(|c| fair(c, was[c.id.i()])).collect());
        wealth.push(e.world.countries.iter().map(income).collect());
    }
    for (k, b) in BANDS.iter().enumerate() { let x = wish[k]; println!("income {:>6.0}+: democracies {}, afraid of the vote {}, with a motive {}, chance of a bill above 0.2 {}, above 0.5 {}; laws that weaken the checks {}, that restore them {}", b.0, x[0], x[1], x[2], x[3], x[4], laws[k][0], laws[k][1]); }
    for (name, v) in [("by the flag", &flag), ("by the contest", &real)] {
        let (mut sum, mut fall, mut back, mut early) = ([0usize; 5], [0usize; 5], 0, 0);
        for y in 1..v.len() {
            for i in 0..v[y].len() {
                if !v[y - 1][i] { continue; }
                let band = BANDS.iter().position(|b| wealth[y - 1][i] >= b.0 && wealth[y - 1][i] < b.1).unwrap_or(4);
                sum[band] += 1;
                if !v[y][i] { fall[band] += 1; if y + 5 < v.len() { early += 1; back += usize::from((y + 1..=y + 5).any(|z| v[z][i])); } }
            }
        }
        let (n, f): (usize, usize) = (sum.iter().sum(), fall.iter().sum());
        println!("{name}: {n} democracy-years, breakdowns {f}, per 1000 {:.1}, back within five years {back} of {early}", 1000.0 * f as f64 / n.max(1) as f64);
        for (k, b) in BANDS.iter().enumerate() { println!("  income {:>6.0}+: {:5} years, breakdowns {:3}, per 1000 {:.1}", b.0, sum[k], fall[k], 1000.0 * fall[k] as f64 / sum[k].max(1) as f64); }
    }
    let of = |was: bool, k: &str| tries.iter().filter(|x| x.0.0 == was && x.0.2 == k).map(|x| x.1).sum::<usize>();
    let other: usize = flag[1..].iter().zip(&flag).map(|(_, a)| a.iter().filter(|x| !**x).count()).sum();
    for (was, name) in [(true, "democracies"), (false, "the rest")] { println!("{name}: coups won {}, failed {}, plots foiled {}, revolutions {}, worn down {}", of(was, "won"), of(was, "failed"), of(was, "foiled"), of(was, "revolution"), of(was, "worn")); }
    println!("years of the rest {other}; executives that left after weakening the checks {eroded}, of them by an election {left}");
    println!("votes in states once worn down:");
    for v in &votes { println!("  {v}"); }
    println!("{}", news.join("; "));
}
