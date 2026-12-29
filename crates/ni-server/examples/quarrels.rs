use ni_core::prelude::*;
use ni_nations::{diplomacy, power};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const FORCE: [&str; 3] = ["conflict.clash", "war_declared", "military.blockade"];
const TOLD: [&str; 27] = ["armed", "ultimatum", "bluff_called", "threat_obeyed", "defiance", "war_declared", "war_joined", "war_left", "peace", "sanctions", "sanctions_lifted", "treaty_signed", "treaty_broken", "relations_broken", "ties_restored", "bloc_applied", "bloc_joined", "aid", "arms_sent", "trade_case_opened", "politics.coup", "politics.revolution", "nuke_ready", "trade.barrier", "trade.answer", "trade.truce", "arming"];

struct Dyad { asked: u32, armed: u32, clashes: u32, wars: u32 }

struct Forced { from: CountryId, to: CountryId, text: String, traits: [bool; 3] }
fn pair(a: &str, b: &str) -> (String, String) { if a < b { (a.into(), b.into()) } else { (b.into(), a.into()) } }
fn percent(n: f64, of: f64) -> f64 { if of > 0.0 { 100.0 * n / of } else { 0.0 } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: i64| args.get(i).map_or(d, |x| x.parse().expect("a number"));
    let (seed, years, start) = (num(1, 1) as u64, num(2, 10), num(3, i64::from(ni_core::genesis::START_YEAR)) as i32);
    let record: BTreeMap<(String, String), u32> = args.get(4).filter(|p| *p != "-").map(|p| std::fs::read_to_string(p).expect("the record of pairs")).map_or_else(BTreeMap::new, |t| t.lines().filter_map(|l| { let v: Vec<&str> = l.split(',').collect(); Some((pair(v.first()?, v.get(1)?), v.get(2)?.parse().ok()?)) }).collect());
    let watch: Vec<(String, String)> = args.get(5).map_or_else(Vec::new, |x| x.split(',').filter_map(|p| p.split_once('-')).map(|(a, b)| (a.into(), b.into())).collect());
    let loud = args.get(6).is_some_and(|x| x == "all");
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let spend = data.policy("spend_military").i();
    let iso = |w: &World, c: CountryId| w.country(c).iso3.clone();
    let mut dyads = BTreeMap::<(String, String), Dyad>::new();
    let mut sent = BTreeMap::<String, BTreeMap<String, u32>>::new();
    let mut kinds = BTreeMap::<String, u32>::new();
    let mut ends = BTreeMap::<String, u32>::new();
    let mut hot = BTreeSet::<(String, String, i32)>::new();
    let mut counts = BTreeMap::<String, u32>::new();
    let fears = |w: &World| -> Vec<String> { watch.iter().filter_map(|(a, b)| Some(format!("{a}<{b} {:.2}", w.diplomacy.threat(data.find_country(a)?, data.find_country(b)?)))).collect() };
    println!("start fears: {}", fears(&e.world).join(", "));
    if args.get(6).is_some_and(|x| x == "fears") {
        let w = &e.world;
        for a in w.country_ids() { for b in w.country_ids().filter(|b| *b != a) { let t = w.diplomacy.threat(a, b); if t > 0.0 { println!("fear {} {} {t:.4} {:.0}", iso(w, a), iso(w, b), w.diplomacy.score(a, b)); } } }
        return;
    }
    let first = e.world.wars.len();
    let mut seen = e.world.events.len();
    let mut last = e.world.diplomacy.threats.iter().map(|t| t.id).max().unwrap_or(0);
    let mut open = BTreeMap::<u32, Forced>::new();
    let mut fates = BTreeMap::<(String, [bool; 3]), u32>::new();
    for _ in 0..years {
        for _ in 0..12 {
            e.step_month(&[]);
            let w = &e.world;
            let near = power::neighbors(w);
            for t in w.diplomacy.threats.iter().filter(|t| t.id > last) {
                let (a, b) = (iso(w, t.from), iso(w, t.to));
                *kinds.entry(format!("{} under {}", t.demand, t.action)).or_default() += 1;
                *sent.entry(a.clone()).or_default().entry(b.clone()).or_default() += 1;
                let d = dyads.entry(pair(&a, &b)).or_insert(Dyad { asked: 0, armed: 0, clashes: 0, wars: 0 });
                d.asked += 1;
                if matches!(t.action.as_str(), "war" | "nuclear") { d.armed += 1; let (x, y) = pair(&a, &b); hot.insert((x, y, w.date.year())); }
                if t.action == "war" {
                    let arms = |c: CountryId| w.country(c).policies[spend] * w.country(c).econ.m.gdp;
                    let nukes = |c: CountryId| w.country(c).military.nukes > 0;
                    let shown = serde_json::to_value(t).ok().and_then(|v| v["shown"].as_f64()).unwrap_or(0.0) > 0.0;
                    let traits = [shown, arms(t.from) > arms(t.to), nukes(t.from) && !nukes(t.to)];
                    open.insert(t.id, Forced { from: t.from, to: t.to, text: format!("{}-{:02} {a}>{b} {}", w.date.year(), w.date.month(), t.demand), traits });
                }
                if near[t.from.i()].contains(&t.to) { *ends.entry("to a neighbour".into()).or_default() += 1; }
            }
            last = w.diplomacy.threats.iter().map(|t| t.id).fold(last, u32::max);
            open.retain(|id, f| {
                if w.diplomacy.threats.iter().any(|t| t.id == *id && !t.resolved) { return true; }
                let told = |key: &str| w.events[seen..].iter().any(|x| x.key == key && x.countries.first() == Some(&f.from) && x.countries.get(1) == Some(&f.to));
                let fate = if told("threat_obeyed") { "obeyed" } else if told("bluff_called") { "backed_down" } else if told("war_declared") { "attacked" } else { "overtaken" };
                println!("force {} {fate} shown={} stronger={} nuclear={} ended {}-{:02}", f.text, f.traits[0], f.traits[1], f.traits[2], w.date.year(), w.date.month());
                *fates.entry((fate.into(), f.traits)).or_default() += 1;
                false
            });
            for x in &w.events[seen..] {
                if TOLD.contains(&x.key.as_str()) || x.key.starts_with("trade") { *counts.entry(x.key.clone()).or_default() += 1; }
                if matches!(x.key.as_str(), "threat_obeyed" | "bluff_called") { *ends.entry(x.key.clone()).or_default() += 1; }
                if x.countries.len() > 1 && FORCE.contains(&x.key.as_str()) {
                    let (a, b) = (iso(w, x.countries[0]), iso(w, x.countries[1]));
                    let d = dyads.entry(pair(&a, &b)).or_insert(Dyad { asked: 0, armed: 0, clashes: 0, wars: 0 });
                    if x.key == "war_declared" { d.wars += 1; } else { d.clashes += 1; }
                    let (p, q) = pair(&a, &b);
                    hot.insert((p, q, x.date.year()));
                }
                if loud && (TOLD.contains(&x.key.as_str()) || x.key.starts_with("trade_") || x.key == "arming") {
                    let words = ["demand", "means", "kind", "scope", "terms", "goal", "bloc", "good", "goods", "rate", "stance", "how", "worth", "way", "count", "old", "new"].iter().filter_map(|k| x.args.get(*k)).map(|v| v.as_str().map_or_else(|| v.to_string(), String::from)).collect::<Vec<_>>().join(" ");
                    println!("  {}-{:02} {} {} {words}", x.date.year(), x.date.month(), x.key, x.countries.iter().map(|c| iso(w, *c)).collect::<Vec<_>>().join(">"));
                }
            }
            seen = w.events.len();
        }
        let w = &e.world;
        println!("{} fears: {} | wars open {}", w.date.year(), fears(w).join(", "), w.wars.iter().filter(|x| x.until.is_none()).count());
        if !watch.is_empty() { let mut who: Vec<&String> = watch.iter().flat_map(|(a, b)| [a, b]).collect(); who.sort(); who.dedup(); println!("  defence: {}", who.iter().filter_map(|k| { let c = w.country(data.find_country(k)?); Some(format!("{k} {:.2}% strength {:.1}", 100.0 * c.policies[spend], power::strength(c))) }).collect::<Vec<_>>().join(", ")); }
    }
    let w = &e.world;
    let decades = years as f64 / 10.0;
    println!("== seed {seed}, {years} years from {start}");
    println!("ultimatums a decade: {}", kinds.iter().map(|(k, n)| format!("{k} {:.1}", f64::from(*n) / decades)).collect::<Vec<_>>().join(", "));
    let total: u32 = kinds.values().sum();
    println!("ultimatums {total}: {}", ends.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    let count = |f: &dyn Fn(&str, &[bool; 3]) -> bool| fates.iter().filter(|(k, _)| f(&k.0, &k.1)).map(|(_, n)| *n).sum::<u32>();
    println!("threats of force ended {}: obeyed {}, attacked {}, backed down {}, overtaken by another war {}; still open {}", count(&|_, _| true), count(&|k, _| k == "obeyed"), count(&|k, _| k == "attacked"), count(&|k, _| k == "backed_down"), count(&|k, _| k == "overtaken"), open.len());
    for (i, name) in ["with a show of force", "by the side that spends more on arms", "by a nuclear state on one without"].iter().enumerate() {
        println!("  {name}: obeyed {} of {}; others {} of {}", count(&|k, t| k == "obeyed" && t[i]), count(&|_, t| t[i]), count(&|k, t| k == "obeyed" && !t[i]), count(&|_, t| !t[i]));
    }
    let mut list: Vec<(u32, String)> = sent.iter().map(|(a, m)| { let n = m.values().sum(); let mut v: Vec<(&String, &u32)> = m.iter().collect(); v.sort_by(|x, y| y.1.cmp(x.1).then(x.0.cmp(y.0))); (n, format!("  {a} {n}: {}", v.iter().map(|(b, n)| format!("{b} {n}")).collect::<Vec<_>>().join(" "))) }).collect();
    list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, l) in &list { println!("{l}"); }
    let known = |d: &(String, String)| record.contains_key(d);
    let sum = |f: &dyn Fn(&Dyad) -> u32, only: bool| -> f64 { dyads.iter().filter(|(k, _)| !only || known(k)).map(|(_, d)| f64::from(f(d))).sum() };
    if !record.is_empty() {
        println!("in pairs with a dispute on record: ultimatums {:.0}%, those under threat of force {:.0}%, clashes and blockades {:.0}%, wars {:.0}%", percent(sum(&|d| d.asked, true), sum(&|d| d.asked, false)), percent(sum(&|d| d.armed, true), sum(&|d| d.armed, false)), percent(sum(&|d| d.clashes, true), sum(&|d| d.clashes, false)), percent(sum(&|d| d.wars, true), sum(&|d| d.wars, false)));
    }
    let pairs: BTreeSet<(&String, &String)> = hot.iter().map(|(a, b, _)| (a, b)).collect();
    println!("pairs of states in a militarised crisis: {} pair-years a decade, {} pairs", (hot.len() as f64 / decades).round(), pairs.len());
    let mut by: BTreeMap<(&String, &String), u32> = BTreeMap::new();
    for (a, b, _) in &hot { *by.entry((a, b)).or_default() += 1; }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("  {}", by.iter().take(60).map(|((a, b), n)| format!("{a}-{b} {n}{}", if known(&pair(a, b)) { "" } else { "*" })).collect::<Vec<_>>().join(", "));
    for x in w.wars.iter().skip(first) {
        let why = w.causes.get(x.cause.0 as usize).map_or("", |c| c.key.as_str());
        println!("  war {} by {} on {} {}-{:02} to {} {} because {why}; losses {:.0} {:.0}; {}", x.goal, x.attackers.iter().map(|c| iso(w, *c)).collect::<Vec<_>>().join("+"), x.defenders.iter().map(|c| iso(w, *c)).collect::<Vec<_>>().join("+"), x.since.year(), x.since.month(), x.until.map_or("now".into(), |d| format!("{}-{:02}", d.year(), d.month())), x.outcome.as_deref().unwrap_or(""), x.losses[0], x.losses[1], if known(&pair(&iso(w, x.attackers[0]), &iso(w, x.defenders[0]))) { "on record" } else { "not on record" });
    }
    println!("wars declared a decade {:.1}", (w.wars.len() - first) as f64 / decades);
    println!("events a decade: {}", counts.iter().map(|(k, n)| format!("{k} {:.1}", f64::from(*n) / decades)).collect::<Vec<_>>().join(", "));
    let _ = diplomacy::DEMANDS;
}
