use ni_conflict::{book, facts, onset};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const ACTIVE: f64 = 25.0;
const WAR: f64 = 1000.0;
const FALLEN: f64 = 0.28;

#[derive(Clone, Default)]
struct Track { years: BTreeMap<i32, f64>, guests: bool, seeded: bool, members: Vec<u32> }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Sort { Civil, Internationalised, Interstate }
struct Episode { key: String, sort: Sort, from: i32, to: i32, dead: f64, worst: f64, running: bool, new: bool, first: bool, end: &'static str }

fn key(w: &World, m: &Movement) -> String {
    let home = &w.country(m.home).iso3;
    match m.band { Band::Separatist => format!("{home} separatist {}", m.bases[0].region.0), Band::Jihadist => format!("{home} jihadist"), _ => format!("{home} government") }
}
fn counted(m: &Movement) -> bool { m.band.rebel() }
fn pair(w: &World, a: CountryId, b: CountryId) -> String {
    let (a, b) = (&w.country(a).iso3, &w.country(b).iso3);
    if a < b { format!("{a}-{b}") } else { format!("{b}-{a}") }
}
fn finish(w: &World, t: &Track, last: i32) -> &'static str {
    let list: Vec<&Movement> = t.members.iter().filter_map(|i| w.conflict.get(*i)).collect();
    let ended: Vec<End> = list.iter().filter(|m| m.ended.is_some_and(|d| (d.year() - last).abs() <= 1)).filter_map(|m| m.end).collect();
    for (e, name) in [(End::Victory, "rebel victory"), (End::Secession, "rebel victory"), (End::Defeat, "government victory"), (End::Settlement, "peace agreement")] { if ended.contains(&e) { return name; } }
    if list.iter().any(|m| m.accord.is_some()) { return "peace agreement"; }
    if list.iter().any(|m| m.alive() && m.truce.is_some()) { return "ceasefire"; }
    if ended.contains(&End::Disbanded) { "actor ceases" } else { "low activity" }
}
fn cut(k: &str, t: &Track, sort: Sort, start: i32, end: i32) -> Vec<Episode> {
    let mut out: Vec<Episode> = vec![];
    for (y, d) in t.years.iter().filter(|x| *x.1 >= ACTIVE) {
        match out.last_mut() {
            Some(e) if y - e.to <= 1 => { e.to = *y; e.dead += d; e.worst = e.worst.max(*d); }
            _ => { let old = t.seeded && *y <= start + 1; let first = !t.seeded && out.is_empty(); out.push(Episode { key: k.into(), sort, from: *y, to: *y, dead: *d, worst: *d, running: false, new: !old, first, end: "" }); }
        }
    }
    for e in &mut out { e.running = e.to >= end - 1; }
    out
}
fn at(v: &[f64], p: f64) -> f64 { if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * p) as usize] } }
#[derive(Clone)]
struct Note { date: Date, text: String }
const HOT: [&str; 9] = ["ultimatum", "bluff_called", "threat_obeyed", "conflict.clash", "conflict.calmed", "military.blockade", "war_declared", "peace", "military.landing"];
fn diary(w: &World, seen: &mut (usize, u32), pairs: &[(String, String)], notes: &mut [Vec<Note>], demands: &mut BTreeMap<(String, String), u32>) {
    for t in w.diplomacy.threats.iter().filter(|t| t.id > seen.1) { *demands.entry((t.demand.clone(), t.action.clone())).or_default() += 1; }
    for ((a, b), out) in pairs.iter().zip(notes) {
        let ids: Vec<CountryId> = w.countries.iter().filter(|c| c.iso3 == *a || c.iso3 == *b).map(|c| c.id).collect();
        for x in w.events[seen.0..].iter().filter(|x| HOT.contains(&x.key.as_str()) && ids.iter().all(|c| x.countries.contains(c))) {
            let (me, foe) = (w.country(ids[0]), w.country(ids[1]));
            let what = ["demand", "means", "dead", "level", "goal", "terms"].iter().filter_map(|k| x.args.get(*k)).map(|v| format!("{v:?}")).collect::<Vec<_>>().join(" ");
            let first = x.countries.first().map_or("", |c| w.country(*c).iso3.as_str());
            out.push(Note { date: x.date, text: format!("{}-{:02} {} by {first} {what} (score {:.0}, approval {:.2}/{:.2}, trade {:.2}/{:.2}, strength {:.1}/{:.1})", x.date.year(), x.date.month(), x.key, w.diplomacy.score(ids[0], ids[1]), me.politics.approval, foe.politics.approval, ni_nations::trade_share(w, ids[0], ids[1]), ni_nations::trade_share(w, ids[1], ids[0]), me.military.strength(), foe.military.strength()) });
        }
        for x in w.events[seen.0..].iter().filter(|x| x.key == "military.strait_closed" && x.countries.first().is_some_and(|c| ids.contains(c))) { out.push(Note { date: x.date, text: format!("{}-{:02} strait {:?}", x.date.year(), x.date.month(), x.args.get("strait")) }); }
    }
    *seen = (w.events.len(), w.diplomacy.threats.iter().map(|t| t.id).fold(seen.1, u32::max));
}
const ASKS: [&str; 8] = ["demand", "treaty", "contract", "peace", "cede", "request_land", "swap_land", "unify"];
fn addressed(w: &World, seats: &[String], asked: &mut BTreeMap<String, BTreeMap<String, u32>>) {
    for r in w.countries.iter().flat_map(|c| &c.ai.recent).filter(|r| r.0 == w.date.plus(-1)) {
        let Some((what, to)) = r.1.strip_prefix("nations.").and_then(|k| k.split_once(':')) else { continue };
        let words: Vec<&str> = to.split(',').collect();
        let Some(seat) = seats.iter().find(|s| words.contains(&s.as_str())).filter(|_| ASKS.contains(&what)) else { continue };
        let kind = if what == "demand" { ni_nations::diplomacy::DEMANDS.iter().find(|d| words.contains(d)).copied().unwrap_or("?") } else { "" };
        *asked.entry(seat.clone()).or_default().entry(format!("{what} {kind}").trim().to_string()).or_default() += 1;
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args.get(1).map_or(1, |x| x.parse().expect("seed")), args.get(2).map_or(40, |x| x.parse().expect("years")));
    let start: i32 = args.get(3).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("start year"));
    let watch: Vec<String> = args.get(4).map_or(vec![], |x| x.split(',').map(String::from).collect());
    let pairs_watched: Vec<(String, String)> = args.get(5).map_or(vec![], |x| x.split(',').filter_map(|p| p.split_once('-')).map(|(a, b)| (a.into(), b.into())).collect());
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    let (mut civil, mut states) = (BTreeMap::<String, Track>::new(), BTreeMap::<String, Track>::new());
    let (mut was, mut lost, mut fought) = (BTreeMap::<u32, f64>::new(), BTreeMap::<(CountryId, CountryId, String), f64>::new(), BTreeMap::<usize, f64>::new());
    let mut closed = BTreeMap::<(String, i32), &'static str>::new();
    for m in &e.world.conflict.movements { was.insert(m.id, m.killed()); }
    for q in &e.world.conflict.disputes { *lost.entry((q.by, q.holder, q.kind.clone())).or_default() += q.dead; }
    for (i, x) in e.world.wars.iter().enumerate() { fought.insert(i, FALLEN * x.losses.iter().sum::<f64>() + x.civilian); }
    let begun = e.world.wars.len();
    let stock = |w: &World| -> Vec<f64> { w.countries.iter().map(|c| c.society.refuge.displaced + c.society.refuge.abroad()).collect() };
    let mut shown = vec![stock(&e.world)];
    let mut moved = [0.0f64; 3];
    let mut seen = (e.world.events.len(), e.world.diplomacy.threats.iter().map(|t| t.id).max().unwrap_or(0));
    if args.get(6).is_some_and(|x| x == "placebo") { for k in ["CHN", "TWN", "USA", "IND", "NGA", "POL"] { let c = e.data.find_country(k).unwrap(); println!("placebo {k}: {:?}", ni_server::programme::enact(&mut e, c, "Declare a new national holiday.").is_ok()); } }
    let seats: Vec<String> = args.get(6).and_then(|x| x.strip_prefix("play:").or(x.strip_prefix("ask:"))).map_or(vec![], |x| x.split(',').map(String::from).collect());
    if args.get(6).is_some_and(|x| x.starts_with("play:")) { for k in &seats { let c = e.data.find_country(k).unwrap(); e.world.country_mut(c).controller = Controller::Player { player: 1 }; } }
    let mut asked = BTreeMap::<String, BTreeMap<String, u32>>::new();
    let (mut notes, mut demands) = (vec![vec![]; pairs_watched.len()], BTreeMap::<(String, String), u32>::new());
    for _ in 0..years {
        let y = e.world.date.year();
        for _ in 0..12 {
            e.step_month(&[]);
            diary(&e.world, &mut seen, &pairs_watched, &mut notes, &mut demands);
            addressed(&e.world, &seats, &mut asked);
            for m in e.world.conflict.movements.iter().filter(|m| counted(m) && m.alive()) { if m.backing.iter().any(|b| b.state && b.troops > 0.0) { civil.entry(key(&e.world, m)).or_default().guests = true; } }
        }
        let w = &e.world;
        for m in w.conflict.movements.iter().filter(|m| counted(m)) {
            let t = civil.entry(key(w, m)).or_default();
            let now = m.killed();
            *t.years.entry(y).or_default() += now - was.insert(m.id, now).unwrap_or(0.0);
            t.seeded |= m.seeded;
            if !t.members.contains(&m.id) { t.members.push(m.id); }
        }
        for (k, t) in &civil { let last = t.years.iter().rev().find(|x| *x.1 >= ACTIVE).map(|x| *x.0); if let Some(l) = last.filter(|l| y - l == 1) { closed.insert((k.clone(), l), finish(w, t, l)); } }
        for q in &w.conflict.disputes {
            let old = lost.insert((q.by, q.holder, q.kind.clone()), q.dead).unwrap_or(0.0);
            *states.entry(pair(w, q.by, q.holder)).or_default().years.entry(y).or_default() += (q.dead - old).max(0.0);
        }
        for (i, x) in w.wars.iter().enumerate() {
            let now = FALLEN * x.losses.iter().sum::<f64>() + x.civilian;
            let new = now - fought.insert(i, now).unwrap_or(0.0);
            let t = states.entry(pair(w, x.attackers[0], x.defenders[0])).or_default();
            t.seeded |= i < begun;
            *t.years.entry(y).or_default() += new;
        }
        let list = stock(w);
        moved[2] += w.climate.disasters.iter().filter(|g| g.started.year() == y).map(|g| g.displaced).sum::<f64>();
        let sum = |m: &BTreeMap<String, Track>, f: &dyn Fn(f64) -> bool| m.values().filter(|t| t.years.get(&y).is_some_and(|d| f(*d))).count();
        let dead: f64 = civil.values().filter_map(|t| t.years.get(&y)).sum();
        let other: f64 = states.values().filter_map(|t| t.years.get(&y)).sum();
        println!("{y}: civil active {} wars {} dead {:.0} | interstate active {} wars {} dead {:.0} | displaced {:.1} m | open wars {}", sum(&civil, &|d| d >= ACTIVE), sum(&civil, &|d| d >= WAR), dead, sum(&states, &|d| d >= ACTIVE), sum(&states, &|d| d >= WAR), other, list.iter().sum::<f64>() / 1000.0, w.wars.iter().filter(|x| x.until.is_none()).count());
        shown.push(list);
        for m in w.conflict.movements.iter().filter(|m| m.alive() && watch.contains(&w.country(m.home).iso3)) {
            let r = w.region(m.bases[0].region);
            let s = w.conflict.stances.get(&m.against()).copied().unwrap_or_default();
            println!("  {} {} {} men {:.0} x {:.2} support {:.3} held {:.3} toll {:.0} room {:.2} lean {:+.2} funded {:.2} arms {:.2} | {} hearts {:.2} militias {:.2} effort {:.2} men {:.0} | radical {:.3} approval {:.3} unrest {:.3}", w.country(m.home).iso3, m.band.id(), m.phase.id(), m.fighters, m.odds, ni_conflict::fight::backing(r, &m.bases[0].support), m.held, m.toll(), m.room, m.lean, m.funded, m.arms, s.approach.id(), s.hearts, s.militias, s.effort, s.men, r.groups[0].radicalism, r.groups[0].approval, r.unrest);
        }
    }
    let w = &e.world;
    let end = w.date.year();
    let decades = years as f64 / 10.0;
    let mut all: Vec<Episode> = civil.iter().flat_map(|(k, t)| cut(k, t, if t.guests { Sort::Internationalised } else { Sort::Civil }, start, end)).chain(states.iter().flat_map(|(k, t)| cut(k, t, Sort::Interstate, start, end))).collect();
    for x in &mut all { x.end = if x.running { "running" } else { closed.get(&(x.key.clone(), x.to)).copied().unwrap_or("low activity") }; }
    println!("== seed {seed}, {years} years from {start}");
    for k in &seats { println!("asked of {k}: {}", asked.get(k).map_or("nothing".into(), |m| m.iter().map(|(a, n)| format!("{a} {n}")).collect::<Vec<_>>().join(", "))); }
    for s in [Sort::Civil, Sort::Internationalised, Sort::Interstate] {
        let list: Vec<&Episode> = all.iter().filter(|x| x.sort == s && x.new).collect();
        let done = list.iter().filter(|x| !x.running).count().max(1) as f64;
        let n = list.len().max(1) as f64;
        let mut dead: Vec<f64> = list.iter().map(|x| x.dead).collect();
        dead.sort_by(f64::total_cmp);
        let share = |f: &dyn Fn(&Episode) -> bool| list.iter().filter(|x| f(x)).count() as f64 / n;
        let short = |f: &dyn Fn(&Episode) -> bool| list.iter().filter(|x| !x.running && f(x)).count() as f64 / done;
        println!("{s:?}: begun a decade {:.1} (first ever {:.1}), reach 1000 a year {:.2}, one year {:.2}, five years or more {:.2} | dead p25 {:.0} p50 {:.0} p75 {:.0} p90 {:.0}, over 1000 {:.2}, over 10000 {:.2}", list.len() as f64 / decades, list.iter().filter(|x| x.first).count() as f64 / decades, share(&|x| x.worst >= WAR), short(&|x| x.to == x.from), short(&|x| x.to - x.from >= 4), at(&dead, 0.25), at(&dead, 0.5), at(&dead, 0.75), at(&dead, 0.9), share(&|x| x.dead >= 1000.0), share(&|x| x.dead >= 10_000.0));
    }
    for (name, only) in [("all", false), ("reached 1000 a year", true)] {
        let list: Vec<&Episode> = all.iter().filter(|x| x.sort != Sort::Interstate && !x.running && (!only || x.worst >= WAR)).collect();
        let mut n = BTreeMap::<&str, usize>::new();
        for x in &list { *n.entry(x.end).or_default() += 1; }
        println!("outcomes, {name}: {} | {}", list.len(), n.iter().map(|(k, v)| format!("{k} {:.2}", *v as f64 / list.len().max(1) as f64)).collect::<Vec<_>>().join(", "));
    }
    for s in ["civil", "interstate"] {
        for h in [5, 10] {
            let mut hit = [0, 0];
            for x in all.iter().filter(|x| (x.sort == Sort::Interstate) == (s == "interstate") && !x.running && x.to + h < end) { hit[0] += 1; if all.iter().any(|y| y.key == x.key && y.sort == x.sort && y.from > x.to && y.from - x.to <= h) { hit[1] += 1; } }
            println!("restart, {s}, within {h} years: {} of {} ({:.2})", hit[1], hit[0], hit[1] as f64 / hit[0].max(1) as f64);
        }
    }
    let mut pairs = BTreeMap::<String, Vec<i32>>::new();
    for x in w.wars.iter().skip(begun) { pairs.entry(pair(w, x.attackers[0], x.defenders[0])).or_default().push(x.since.year()); }
    println!("wars declared {}, pairs {}, repeated: {}", w.wars.len() - begun, pairs.len(), pairs.iter().filter(|x| x.1.len() > 1).map(|(k, v)| format!("{k} {v:?}")).collect::<Vec<_>>().join(", "));
    for x in w.wars.iter() { println!("  war {}+{} {} {}-{} months {} dead {:.0} civilian {:.0} {}", pair(w, x.attackers[0], x.defenders[0]), x.attackers.len() + x.defenders.len() - 2, x.goal, x.since.year(), x.until.map_or(String::new(), |d| d.year().to_string()), x.until.unwrap_or(w.date).months_since(x.since), FALLEN * x.losses.iter().sum::<f64>(), x.civilian, x.outcome.as_deref().unwrap_or("")); }
    println!("ultimatums a decade: {}", demands.iter().map(|((d, m), n)| format!("{d} under {m} {:.1}", *n as f64 / decades)).collect::<Vec<_>>().join(", "));
    for ((a, b), list) in pairs_watched.iter().zip(&notes) {
        let mut spells: Vec<Vec<&Note>> = vec![];
        for n in list { match spells.last_mut() { Some(s) if n.date.months_since(s.last().unwrap().date) <= 12 => s.push(n), _ => spells.push(vec![n]) } }
        println!("pair {a}-{b}: {} spells of crisis, {:.1} a decade", spells.len(), spells.len() as f64 / decades);
        for s in &spells { println!("  {}-{:02}: {}", s[0].date.year(), s[0].date.month(), s.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join("; ")); }
    }
    let mut ratio: Vec<(f64, String)> = vec![];
    for c in w.countries.iter() {
        let killed: f64 = civil.iter().filter(|x| x.0.starts_with(&c.iso3)).flat_map(|x| x.1.years.values()).sum::<f64>() + states.iter().filter(|x| x.0.contains(&c.iso3)).flat_map(|x| x.1.years.values()).sum::<f64>() / 2.0;
        let top = shown.iter().filter_map(|v| v.get(c.id.i())).fold(0.0, |a: f64, b| a.max(*b));
        let grown = top - shown[0].get(c.id.i()).copied().unwrap_or(0.0);
        if killed < 1000.0 { moved[1] += grown.max(0.0); continue; }
        moved[0] += grown.max(0.0);
        ratio.push((grown * 1000.0 / killed, format!("{} {:.0}k/{:.0}k dead", c.iso3, grown, killed / 1000.0)));
    }
    ratio.sort_by(|a, b| a.0.total_cmp(&b.0));
    let v: Vec<f64> = ratio.iter().map(|x| x.0).collect();
    println!("displaced at the peak over the start per death, countries with 1000 dead: n {} p25 {:.1} p50 {:.1} p75 {:.1} | at war {:.1} m, elsewhere {:.1} m | homeless of disasters {:.1} m a year", v.len(), at(&v, 0.25), at(&v, 0.5), at(&v, 0.75), moved[0] / 1000.0, moved[1] / 1000.0, moved[2] / 1000.0 / years as f64);
    println!("  {}", ratio.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join("; "));
    for x in all.iter().filter(|x| x.new) { println!("  episode {:?} {} {}-{} dead {:.0} worst {:.0} {}", x.sort, x.key, x.from, x.to, x.dead, x.worst, x.end); }
    let f = facts::learn(w, &e.data, &facts::neighbours(w));
    for (k, band) in onset::KINDS.iter().enumerate() {
        let mut list: Vec<(f64, &str)> = f.iter().filter(|x| x.alive).map(|x| (onset::hazard(ni_conflict::rules::rules(&e.data), book::book(&e.data), x, k), x.iso.as_str())).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{} a year {:.2}: {}", band.id(), list.iter().map(|x| x.0).sum::<f64>(), list.iter().take(14).map(|x| format!("{} {:.3}", x.1, x.0)).collect::<Vec<_>>().join(" "));
    }
    let mut spent: Vec<(String, f64)> = e.spent().into_iter().map(|(k, v)| (k.to_string(), *v)).collect();
    spent.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("time per year, ms: {}", spent.iter().map(|(k, v)| format!("{k} {:.0}", v / years as f64)).collect::<Vec<_>>().join(", "));
}
