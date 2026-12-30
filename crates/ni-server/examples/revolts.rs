use ni_core::prelude::*;
use std::sync::Arc;
fn mean(c: &Country, f: impl Fn(&Region, &Group) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for r in &c.regions { for g in &r.groups { s += f(r, g) * g.size; n += g.size; } }
    s / f64::max(n, 1e-9)
}
fn parts(c: &Country) -> [f64; 12] {
    let p = &c.politics;
    let force = (p.pillar_power[0] * p.pillars[0] + p.pillar_power[1] * p.pillars[1]) / (p.pillar_power[0] + p.pillar_power[1]).max(1e-9);
    [p.revolt, 2.2 * mean(c, |_, g| (0.36 - g.approval).max(0.0)), 0.35 * mean(c, |_, g| g.radicalism), 0.35 * mean(c, |r, _| r.unrest), 0.25 * p.grievances.iter().sum::<f64>() / 10.0, 0.08 * c.services.pressure.protest, 0.35 * p.parties.iter().map(|q| q.cells).sum::<f64>(),
        0.45 * mean(c, |_, g| g.fear), 0.2 * p.legitimacy, force, p.pillars[0], p.approval]
}
fn chart(w: &World, since: Date) {
    let live: Vec<&Movement> = w.conflict.movements.iter().filter(|m| m.alive()).collect();
    let y = w.date.plus(-1).year();
    let toll = |m: &Movement| if m.year.iter().sum::<f64>() > 0.0 { m.year.iter().sum::<f64>() } else { m.years.iter().find(|x| x.0 == y).map_or(0.0, |x| x.1.iter().map(|v| *v as f64).sum()) };
    let all = |m: &&Movement| toll(m) >= 25.0;
    let armed = w.conflict.movements.iter().filter(all).count();
    let state = |m: &&Movement| m.band != Band::Cartel && m.band != Band::Militia;
    let dead: f64 = w.conflict.movements.iter().map(toll).sum();
    let men: f64 = live.iter().map(|m| m.fighters).sum();
    let shown: Vec<f64> = w.countries.iter().map(|c| c.society.refuge.displaced + c.society.refuge.abroad()).collect();
    println!("conflicts {y}: active {armed} (without cartels {}), above 1000 dead {}, frozen {}, cells {}, dead {:.0}, fighters {:.0}, displaced {:.1} m | quarrels with 25 dead {} | interstate wars {}", w.conflict.movements.iter().filter(all).filter(state).count(), w.conflict.movements.iter().filter(|m| toll(m) >= 1000.0).count(), live.iter().filter(|m| m.phase == Course::Frozen).count(), live.iter().filter(|m| m.opened.is_none()).count(), dead, men, shown.iter().sum::<f64>() / 1000.0, w.conflict.disputes.iter().filter(|q| q.year >= 25.0 || q.opened.is_some()).count(), w.wars.iter().filter(|x| x.until.is_none()).count());
    for e in w.events.iter().filter(|e| e.date > since && (e.key.starts_with("conflict.") && !matches!(e.key.as_str(), "conflict.formed" | "conflict.massacre" | "conflict.massacre_state" | "conflict.bombing" | "conflict.clash" | "conflict.refused" | "conflict.leader_killed" | "conflict.strategy" | "conflict.terror" | "conflict.amnesty" | "conflict.exposed" | "conflict.reinforced" | "conflict.calmed") || matches!(e.key.as_str(), "war_declared" | "peace" | "mission_sent"))) {
        let who: Vec<&str> = e.countries.iter().take(2).map(|c| w.country(*c).iso3.as_str()).collect();
        let get = |k: &str| e.args.get(k).map_or(String::new(), |v| format!(" {k} {v}"));
        println!("  {}-{:02} {} {}{}{}{}{}", e.date.year(), e.date.month(), e.key.trim_start_matches("conflict."), who.join("-"), get("dead"), get("years"), get("share"), get("terms"));
    }
}
fn hearings(w: &World, years: i32) {
    let kind = |c: &Country| match c.politics.regime { r if r.democratic() => if c.politics.regime == Regime::Presidential { "presidential" } else { "parliamentary" }, _ => "unfree" };
    let n = |c: &Country, k: &str| w.events.iter().filter(|e| e.key == k && e.countries.first() == Some(&c.id)).count();
    for group in ["parliamentary", "presidential", "unfree"] {
        let list: Vec<&Country> = w.countries.iter().filter(|c| c.full() && c.alive() && kind(c) == group).collect();
        let sum = |k: &str| list.iter().map(|c| n(c, k)).sum::<usize>();
        let opened: Vec<usize> = list.iter().map(|c| n(c, "politics.inquiry_opened") + n(c, "politics.inquiry_party") + n(c, "politics.inquiry_service")).collect();
        let mut sorted = opened.clone();
        sorted.sort();
        let k = years as f64;
        println!("inquiries, {group}: {} states, {} opened, {:.2} per state and year, median {:.2}, highest {:.2}, none in {} | refused {}, reports {}, without report {}, defied {}, whitewash {}, dismissals {}", list.len(), opened.iter().sum::<usize>(), opened.iter().sum::<usize>() as f64 / (list.len().max(1) as f64 * k), sorted.get(sorted.len() / 2).copied().unwrap_or(0) as f64 / k, sorted.last().copied().unwrap_or(0) as f64 / k, opened.iter().filter(|x| **x == 0).count(),
            sum("politics.inquiry_refused"), sum("politics.inquiry_report"), sum("politics.inquiry_dissolved"), sum("politics.inquiry_defied"), sum("politics.inquiry_whitewash"), sum("politics.inquiry_dismissed"));
        println!("  bills of the government in committee: amended {}, held back {}, advised against {}; other bills stopped {}; laws passed {}, rejected {}", sum("politics.bill_amended"), sum("politics.bill_delayed"), sum("politics.bill_advised"), sum("politics.bill_buried"), sum("politics.law_passed"), sum("politics.law_rejected"));
        println!("  {}", list.iter().zip(&opened).filter(|x| *x.1 > 0).map(|(c, n)| format!("{} {n}", c.iso3)).collect::<Vec<_>>().join(", "));
    }
    let mut sources = std::collections::BTreeMap::<(String, bool), usize>::new();
    for e in w.events.iter().filter(|e| e.key.starts_with("politics.inquiry_") && ["opened", "refused", "party", "service"].iter().any(|k| e.key.ends_with(k))) { *sources.entry((e.args.get("matter").and_then(Value::as_str).unwrap_or("").replace("#inquiry.", ""), !e.key.ends_with("refused"))).or_default() += 1; }
    println!("  matters, opened or refused: {}", sources.iter().map(|(k, n)| format!("{} {} {n}", k.0, if k.1 { "opened" } else { "refused" })).collect::<Vec<_>>().join(", "));
    let mut found = std::collections::BTreeMap::<String, usize>::new();
    for e in w.events.iter().filter(|e| e.key == "politics.inquiry_report") { *found.entry(format!("{} {}", e.args.get("matter").and_then(Value::as_str).unwrap_or(""), e.args.get("finding").and_then(Value::as_str).unwrap_or(""))).or_default() += 1; }
    println!("  findings: {found:?}");
    let mut long: Vec<i32> = w.countries.iter().flat_map(|c| &c.politics.powers.commissions).filter(|q| q.phase == Sitting::Reported && q.forum == Forum::Parliament).filter_map(|q| q.ended.map(|d| d.months_since(q.opened))).collect();
    long.sort();
    println!("  months to a report, median {:?} of {}", long.get(long.len() / 2), long.len());
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start: i32 = args.get(3).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("start year"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    println!("columns: revolt | angry radical unrest grievances protest cells | fear legitimacy | force army approval");
    let show = |x: &[f64; 12]| format!("{:.2} | {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} | {:.2} {:.2} | {:.2} {:.2} {:.2}", x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11]);
    for month in 0..years * 12 {
        let before: Vec<[f64; 12]> = e.world.countries.iter().map(parts).collect();
        let seen = e.world.events.len();
        e.step_month(&[]);
        for x in &e.world.events[seen.min(e.world.events.len())..] {
            if !matches!(x.key.as_str(), "politics.revolution" | "politics.crackdown" | "politics.coup" | "politics.coup_failed" | "politics.plot_foiled") { continue; }
            let Some(c) = x.countries.first() else { continue };
            let co = e.world.country(*c);
            println!("month {month:3} {} {:22} {:?} | {}", co.iso3, x.key.trim_start_matches("politics."), co.politics.regime, show(&before[c.i()]));
        }
        if month % 12 == 11 {
            let v: Vec<[f64; 12]> = e.world.countries.iter().filter(|c| !c.politics.regime.democratic() && c.population() >= 30.0).map(parts).collect();
            let mut avg = [0.0; 12];
            for x in &v { for i in 0..12 { avg[i] += x[i] / v.len() as f64; } }
            if matches!(month / 12 + 1, 1 | 6 | 12) {
                let list: Vec<&Country> = e.world.countries.iter().filter(|c| !c.politics.regime.democratic() && c.population() >= 30.0).collect();
                let mut all = std::collections::BTreeMap::<String, f64>::new();
                for c in &list { for (k, x) in &c.society.drivers { *all.entry(k.clone()).or_default() += x / list.len() as f64; } }
                let line = |m: &std::collections::BTreeMap<String, f64>| m.iter().filter(|x| x.1.abs() >= 0.005).map(|(k, x)| format!("{} {:+.2}", k.trim_start_matches("why."), x)).collect::<Vec<_>>().join(" ");
                println!("  drivers, autocracies: {}", line(&all));
                for c in list.iter().filter(|c| ["CAF", "YEM", "VEN", "EGY", "CUB", "RUS", "CHN", "SAU"].contains(&c.iso3.as_str())) { println!("  drivers {} approval {:.2} cells {:.2}: {}", c.iso3, c.politics.approval, c.politics.parties.iter().map(|q| q.cells).sum::<f64>(), line(&c.society.drivers)); }
            }
            let w = &e.world;
            let (mut now, mut then) = (0.0, 0.0);
            for c in &w.countries { let m = &c.econ.m; let usd = m.gdp / m.fx.max(1e-9); if m.growth < -0.5 || !m.growth.is_finite() { println!("collapsed {}: alive {} growth {:.6} gdp {:.6} real {:.6} people {:.1} regions {} occupied {}", c.iso3, c.alive(), m.growth, usd, m.gdp_real, c.population(), c.regions.len(), c.regions.iter().filter(|r| r.occupied_by.is_some()).count()); continue; } now += usd; then += usd / (1.0 + m.growth); }
            let mut jobless: Vec<f64> = w.countries.iter().filter(|c| c.full()).map(|c| c.econ.m.unemployment).collect();
            jobless.sort_by(f64::total_cmp);
            let since = w.date.plus(-12);
            let n = |k: &str| w.events.iter().filter(|x| x.date > since && x.key == k).count();
            println!("world year {:2}: growth {:+.1}% median unemployment {:.1}% | {}", month / 12 + 1, (now / then - 1.0) * 100.0, jobless[jobless.len() / 2] * 100.0,
                ["plague.alarm", "plague.known", "bank_crisis", "housing_crash", "default", "inflation_crisis", "hyperinflation", "currency_fall", "war_declared", "conflict.began", "conflict.resumed", "conflict.war", "conflict.clash", "conflict.intervention", "conflict.exposed", "conflict.terror", "politics.government_new", "politics.election", "politics.coup", "politics.revolution", "politics.crackdown", "ultimatum", "sanctions", "treaty_signed", "refuge.wave", "people.scandal", "protest_wave", "strike_wave", "nationalized", "tech.first", "mission_sent"].iter().map(|k| format!("{} {}", k.rsplit('.').next().unwrap(), n(k))).collect::<Vec<_>>().join(" "));
            chart(w, since);
            println!("year {:2}: {} autocracies, {} above 0.6, {} with a plot | mean {}", month / 12 + 1, v.len(), v.iter().filter(|x| x[0] >= 0.6).count(), e.world.countries.iter().filter(|c| c.politics.plot.is_some()).count(), show(&avg));
        }
    }
    let w = &e.world;
    let new: Vec<&Movement> = w.conflict.movements.iter().filter(|m| !m.seeded && m.opened.is_some()).collect();
    println!("conflicts begun {}: {}", new.len(), new.iter().map(|m| format!("{} {} {}-{} {:.0}", w.country(m.home).iso3, m.band.id(), m.opened.unwrap().year(), m.ended.map_or(String::new(), |d| d.year().to_string()), m.killed())).collect::<Vec<_>>().join("; "));
    let mut ends = std::collections::BTreeMap::<&str, Vec<f64>>::new();
    for m in w.conflict.movements.iter().filter(|m| m.ended.is_some() && m.opened.is_some()) { ends.entry(m.end.map_or("", |e| e.id())).or_default().push(m.ended.unwrap().months_since(m.opened.unwrap()) as f64 / 12.0); }
    println!("ends: {}", ends.iter().map(|(k, v)| format!("{k} {} (mean {:.1} years)", v.len(), v.iter().sum::<f64>() / v.len() as f64)).collect::<Vec<_>>().join(", "));
    for m in w.conflict.movements.iter().filter(|m| m.alive() && m.opened.is_some()) { println!("  {} {:10} {:10} men {:6.0} held {:.2} odds {:.2} arms {:.2} funded {:.2} toll {:6.0} dead {:7.0}{}", w.country(m.home).iso3, m.band.id(), m.phase.id(), m.fighters, m.held, m.odds, m.arms, m.funded, m.toll(), m.killed(), if m.seeded { "" } else { " new" }); }
    for q in w.conflict.disputes.iter().filter(|q| q.clashes > 0) { println!("  quarrel {}-{} {} heat {:.2} clashes {} dead {:.0}", w.country(q.by).iso3, w.country(q.holder).iso3, q.kind, q.heat, q.clashes, q.dead); }
    for x in &w.wars { println!("  war {:?}-{:?} {} {}-{} losses {:.0} civilian {:.0} {}", x.attackers.iter().map(|c| w.country(*c).iso3.as_str()).collect::<Vec<_>>(), x.defenders.iter().map(|c| w.country(*c).iso3.as_str()).collect::<Vec<_>>(), x.goal, x.since.year(), x.until.map_or(String::new(), |d| d.year().to_string()), x.losses.iter().sum::<f64>(), x.civilian, x.outcome.as_deref().unwrap_or("")); }
    hearings(w, years);
    let mut spent: Vec<(String, f64)> = e.spent().into_iter().map(|(k, v)| (k.to_string(), *v)).collect();
    spent.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("time per year, ms: {}", spent.iter().map(|(k, v)| format!("{k} {:.0}", v / years as f64)).collect::<Vec<_>>().join(", "));
    let count = |k: &str| e.world.events.iter().filter(|x| x.key == k).count();
    println!("{}", ["politics.revolution", "politics.coup", "politics.coup_failed", "politics.plot_foiled", "politics.crackdown", "politics.regime_change", "politics.government_fall", "politics.revolt_brewing", "ultimatum", "threat_obeyed", "threat_defied", "bluff_called", "threat_done", "sanctions", "war_declared", "peace", "uprising"].map(|k| format!("{} {}", k.trim_start_matches("politics."), count(k))).join(", "));
}
