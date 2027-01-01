use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const ANSWERS: [&str; 15] = ["person_listed", "person_charged", "talks_broken", "envoy_expelled", "relations_broken", "sanctions", "ultimatum", "war_declared", "treaty_broken", "conflict.exposed", "conflict.intervention", "people.arrested", "people.spy_found", "mobilization", "trade_barrier"];
const SHOWN: usize = 15;

#[derive(Default)]
struct Tally { ordered: usize, won: usize, failed: usize, dropped: usize, seen: usize, routes: BTreeMap<String, usize>, inquiry: usize, delay: Vec<i32>, actors: BTreeMap<String, usize>, score: f64, war: usize }
struct Order { id: usize, actor: CountryId, target: CountryId, kind: String, date: Date }
struct Patron { movement: u32, by: CountryId, home: CountryId, band: Band, since: Date, seeded: bool, known: Option<Date>, open: Option<Date>, last: Date, score: f64 }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start: i32 = args.get(3).map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("start year"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let iso = |w: &World, c: CountryId| w.country(c).iso3.clone();
    let (mut kinds, mut orders, mut table, mut patrons, mut met, mut fed) = (BTreeMap::<String, Tally>::new(), Vec::<Order>::new(), BTreeMap::<(String, String), usize>::new(), Vec::<Patron>::new(), 0, [0usize; 3]);
    let mut heard: BTreeSet<usize> = BTreeSet::new();
    let mut ended: BTreeMap<usize, Date> = BTreeMap::new();
    if years == 0 {
        let (w, d) = (&e.world, &data);
        for a in w.countries.iter().filter(|c| c.full()) {
            let mut v: Vec<(f64, f64, &str)> = w.countries.iter().filter(|x| x.id != a.id && x.full()).map(|x| { let k = w.diplomacy.design(a.id, x.id); (k[0], k[1], x.iso3.as_str()) }).collect();
            v.sort_by(|x, y| y.0.total_cmp(&x.0));
            println!("{} money {:.2} means {:.2}: {}", a.iso3, ni_people::crew::share(w, d, a.id), ni_people::ops::means(w, d, a.id), v.iter().take(5).map(|x| format!("{} {:.2}/{:.2}", x.2, x.0, x.1)).collect::<Vec<_>>().join(", "));
            for o in e.candidates(a.id).iter().filter(|o| o.action == "people.cyberattack" || o.action == "people.recruit") {
                let Ok(p) = e.preview(&Command::new(a.id, Source::Algorithm, &o.action, o.params.clone())) else { continue };
                let gain = ni_nations::worth(a, o);
                println!("    {} {}: worth {gain:.3}, success {:.2}, of the worth {:.3} is left, price in points {:.0} of {:.0} ({:.3}); services foreign {:.2} cyber {:.2}", o.action, o.args.get("country").and_then(|v| v.as_str()?.parse().ok()).map_or(String::new(), |x| match x { EntityRef::Country(c) => iso(w, c), _ => String::new() }), p.success.unwrap_or(1.0), gain * (0.15 + 0.85 * p.success.unwrap_or(1.0)), p.cost.covert, a.services.points, 0.15 * p.cost.covert / (a.services.points + 5.0), a.services.foreign, a.services.cyber);
            }
        }
    }
    let mut fear: BTreeMap<(&str, &str), [usize; 2]> = BTreeMap::new();
    let mut weighed: BTreeMap<String, (usize, usize, f64, f64)> = BTreeMap::new();
    let mut stood: BTreeMap<String, usize> = BTreeMap::new();
    let mut omens: Vec<(Date, Omen)> = vec![];
    let mut posts = [0.0f64; 3];
    for month in 0..years * 12 {
        {
            let (ctx, w) = (e.ctx(), &e.world);
            for c in w.countries.iter().filter(|c| c.full()) {
                for o in ni_nations::answers::candidates(w, &ctx, c.id) {
                    let worth = ni_nations::worth(c, &o);
                    let slot = weighed.entry(o.key.clone()).or_insert((0, 0, 0.0, f64::MIN));
                    slot.0 += 1;
                    slot.2 += worth;
                    slot.3 = slot.3.max(worth);
                    slot.1 += usize::from(!ni_nations::pick(w, &ctx, c.id, vec![o], ni_nations::Purse { capital: c.politics.capital, covert: c.services.points, most: 2 }).is_empty());
                }
            }
        }
        e.step_month(&[]);
        for (i, _) in e.world.ops.iter().enumerate().filter(|(_, o)| !ni_people::hold::live(o)) { ended.entry(i).or_insert(e.world.date); }
        omens.extend(e.world.diplomacy.warnings.iter().filter(|x| x.kind != Peal::Unrest).map(|x| (e.world.date, x.clone())));
        for a in e.world.countries.iter().filter(|c| c.full()) { for c in e.world.countries.iter().filter(|c| c.id != a.id && c.full()) { let x = ni_people::station::at(&e.world, &data, a.id, c.id); posts[0] += 1.0; posts[1] += f64::from(u8::from(x < 0.995)); posts[2] += x; } }
        for o in e.world.ops.iter().filter(|o| ni_people::hold::live(o) && o.case.hold.is_some()) { *stood.entry(o.kind.clone()).or_default() += 1; }
        if month % 12 == 11 {
            let kept = std::mem::take(&mut e.world.diplomacy.dreads);
            let ids: Vec<CountryId> = e.world.countries.iter().filter(|c| c.full()).map(|c| c.id).collect();
            let worthy = |e: &ni_core::engine::Engine| -> BTreeSet<(CountryId, String)> { ids.iter().flat_map(|c| e.candidates(*c).into_iter().filter(|o| o.action == "people.cyberattack" && ni_nations::worth(e.world.country(*c), o) > 0.05).map(|o| (*c, o.params.to_string())).collect::<Vec<_>>()).collect() };
            let without = worthy(&e);
            e.world.diplomacy.dreads = kept;
            let with = worthy(&e);
            for x in &without {
                let t = serde_json::from_str::<Value>(&x.1).ok().and_then(|v| v["country"].as_str().and_then(|s| s.parse::<EntityRef>().ok()));
                let Some(EntityRef::Country(t)) = t else { continue };
                let lose = e.world.diplomacy.design(x.0, t)[1];
                let (seen, given) = ni_nations::answers::record(&e.world, &data, t);
                let stakes = if lose < 0.05 { "nothing to lose" } else if lose > 0.2 { "much to lose" } else { "little to lose" };
                let habit = if seen == 0 { "no record" } else if given.iter().max().is_some_and(|n| n * 2 >= seen) { "answers" } else { "seldom answers" };
                let slot = fear.entry((stakes, habit)).or_default();
                slot[0] += 1;
                slot[1] += usize::from(!with.contains(x));
            }
        }
        let w = &e.world;
        while met < w.ops.len() {
            let o = &w.ops[met];
            met += 1;
            let Some(t) = ni_people::ops::target_country(w, o.target).filter(|t| *t != o.actor) else { continue };
            let k = kinds.entry(o.kind.clone()).or_default();
            k.ordered += 1;
            k.score += w.diplomacy.score(o.actor, t);
            k.war += usize::from(w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&o.actor) && x.defenders.contains(&t) || x.attackers.contains(&t) && x.defenders.contains(&o.actor))));
            *k.actors.entry(iso(w, o.actor)).or_default() += 1;
            *table.entry((iso(w, o.actor), iso(w, t))).or_default() += 1;
            orders.push(Order { id: met - 1, actor: o.actor, target: t, kind: o.kind.clone(), date: o.started });
        }
        for q in w.countries.iter().flat_map(|c| c.media.iter()).flat_map(|m| m.inquiries.iter()).filter_map(|q| q.op) { heard.insert(q.0 as usize); }
        for m in w.conflict.movements.iter().filter(|m| m.alive()) {
            for b in m.backing.iter().filter(|b| !b.state) {
                let k = patrons.iter().position(|p| p.movement == m.id && p.by == b.country && p.since == b.since).unwrap_or_else(|| { patrons.push(Patron { movement: m.id, by: b.country, home: m.against(), band: m.band, since: b.since, seeded: month == 0, known: None, open: None, last: w.date, score: w.diplomacy.score(b.country, m.against()) }); patrons.len() - 1 });
                let p = &mut patrons[k];
                p.last = w.date;
                if p.known.is_none() && b.known.contains(&m.against()) { p.known = Some(w.date); }
                if p.open.is_none() && b.public { p.open = Some(w.date); }
            }
        }
        if month % 12 == 11 { for m in w.conflict.movements.iter().filter(|m| m.alive() && m.phase.armed() && m.band.rebel()) { let n = m.backing.iter().filter(|b| !b.state && !b.empty()).count(); fed[0] += 1; fed[1] += usize::from(n > 0); fed[2] += n; } }
    }
    let w = &e.world;
    let mut answers: BTreeMap<String, BTreeMap<&str, [usize; 2]>> = BTreeMap::new();
    let mut learned: BTreeMap<String, usize> = BTreeMap::new();
    let mut open: BTreeMap<(String, bool), [usize; 13]> = BTreeMap::new();
    for x in &orders {
        let o = &w.ops[x.id];
        let k = kinds.get_mut(&x.kind).expect("counted");
        match o.status { OpStatus::Succeeded => k.won += 1, OpStatus::Failed => k.failed += 1, OpStatus::Aborted => k.dropped += 1, _ => {} }
        k.seen += usize::from(o.detected_by.contains(&x.target));
        k.inquiry += usize::from(heard.contains(&x.id));
        if let Some(d) = o.published {
            k.delay.push(d.months_since(x.date));
            let way = w.events.iter().rev().find(|v| v.cause == Some(o.cause) && v.args.contains_key("route")).and_then(|v| v.args["route"].as_str().map(|s| s.trim_start_matches("#route.").to_string())).unwrap_or("other".into());
            *k.routes.entry(way).or_default() += 1;
            *learned.entry(x.kind.clone()).or_default() += 1;
            if w.events.iter().any(|v| v.cause == Some(o.cause) && v.key.starts_with("politics.inquiry")) { answers.entry(x.kind.clone()).or_default().entry("home inquiry").or_default()[0] += 1; }
            let held = w.country(x.target).measures.iter().any(|m| m.since <= d && matches!(&m.op, LawOp::Embargo { country, on: true, .. } if *country == iso(w, x.actor)));
            let near = |keys: &[&str], r: std::ops::Range<i32>| w.events.iter().any(|v| keys.contains(&v.key.as_str()) && v.countries.first() == Some(&x.target) && v.countries.contains(&x.actor) && r.contains(&v.date.months_since(d)));
            let slot = open.entry((x.kind.clone(), held)).or_default();
            slot[0] += 1;
            for (n, keys) in [&["sanctions", "person_listed"][..], &["sanctions"], &["person_listed"], &["person_charged"], &["talks_broken"], &["envoy_expelled"]].iter().enumerate() { slot[1 + 2 * n] += usize::from(near(keys, 0..12)); slot[2 + 2 * n] += usize::from(near(keys, -12..0)); }
            for a in ANSWERS {
                let near = |r: std::ops::Range<i32>| w.events.iter().any(|v| v.key == a && v.countries.first() == Some(&x.target) && v.countries.contains(&x.actor) && r.contains(&v.date.months_since(d)));
                let (after, before) = (near(0..12), near(-12..0));
                let slot = answers.entry(x.kind.clone()).or_default().entry(a).or_default();
                slot[0] += usize::from(after);
                slot[1] += usize::from(before);
            }
            if ni_nations::power::embargoed(w, x.target, x.actor) > 0 { answers.entry(x.kind.clone()).or_default().entry("embargo in force at the end").or_default()[0] += 1; }
        }
    }
    println!("kind | ordered won failed dropped | seen by target, published, ways, press inquiry, median months to print | mean relation, at war | actors");
    for (k, t) in &mut kinds {
        t.delay.sort_unstable();
        let mut a: Vec<_> = t.actors.iter().collect();
        a.sort_by_key(|x| std::cmp::Reverse(*x.1));
        println!("{k} | {} {} {} {} | {} {} {:?} {} {} | {:.0} {} | {} actors: {}", t.ordered, t.won, t.failed, t.dropped, t.seen, t.delay.len(), t.routes, t.inquiry, t.delay.get(t.delay.len() / 2).map_or("-".into(), |v| v.to_string()), t.score / t.ordered as f64, t.war, a.len(), a.iter().take(12).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(", "));
    }
    println!("published operations with an answer of the target within 12 months after / before:");
    for (k, v) in &answers { println!("  {k} ({}): {}", learned[k], v.iter().map(|(a, n)| format!("{a} {}/{}", n[0], n[1])).collect::<Vec<_>>().join(", ")); }
    println!("kind, embargo held when it was printed: published | after/before: any sanction, embargo, person listed, charge, talks, envoy");
    for ((k, held), v) in &open { println!("OPEN {k} {held}: {} | {}", v[0], v[1..].chunks(2).map(|x| format!("{}/{}", x[0], x[1])).collect::<Vec<_>>().join(" ")); }
    for ((a, b), v) in &fear { println!("FEAR {a}, victim {b}: worth ordering {}, given up for the answers {}", v[0], v[1]); }
    for (k, v) in &weighed { println!("ANSWER {k}: weighed {} times, worth doing on its own {}, mean worth {:.3}, best {:.3}", v.0, v.1, v.2 / v.0 as f64, v.3); }
    let count = |k: &str| w.events.iter().filter(|e| e.key == k).count();
    println!("in the whole world: {}", ["envoy_expelled", "person_listed", "person_charged", "talks_broken", "talks_resumed", "sanctions"].map(|k| format!("{k} {}", count(k))).join(", "));
    let sum = |by: bool| { let mut v = BTreeMap::<&String, usize>::new(); for ((a, t), n) in &table { *v.entry(if by { a } else { t }).or_default() += n; } let mut v: Vec<_> = v.into_iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); v };
    println!("actor (all orders abroad): targets");
    for (a, n) in sum(true).into_iter().take(SHOWN) {
        let mut l: Vec<_> = table.iter().filter(|x| &x.0.0 == a).map(|x| (&x.0.1, *x.1)).collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("  {a} ({n}): {}", l.iter().take(10).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(", "));
    }
    let full: Vec<&Country> = w.countries.iter().filter(|c| c.alive() && c.full()).collect();
    for (k, _) in &kinds {
        let mut v = BTreeMap::<(String, String), usize>::new();
        for x in orders.iter().filter(|x| &x.kind == k) { *v.entry((iso(w, x.actor), iso(w, x.target))).or_default() += 1; }
        println!("pairs {k}: {}", v.iter().map(|(p, n)| format!("{}>{} {n}", p.0, p.1)).collect::<Vec<_>>().join(", "));
    }
    for k in kinds.keys() {
        let mut told = [0usize; 3];
        let (mut most, mut out, mut by) = (BTreeMap::<(CountryId, CountryId, i32), usize>::new(), BTreeMap::<i32, usize>::new(), BTreeMap::<String, usize>::new());
        for x in orders.iter().filter(|x| &x.kind == k) {
            *most.entry((x.actor, x.target, x.date.year())).or_default() += 1;
            if let Some(p) = w.ops[x.id].published { if let Some((c, _)) = w.ops[x.id].intercepted { told[if c == x.target { 0 } else if ni_people::crew::BOUND.iter().any(|t| w.diplomacy.treaty(c, x.target, *t)) { 1 } else { 2 }] += 1; } *out.entry(p.year()).or_default() += 1; *by.entry(iso(w, x.actor)).or_default() += 1; }
        }
        println!("TOLD {k}: overheard and printed by the target {}, by its ally {}, by another state {}", told[0], told[1], told[2]);
        let top = most.iter().max_by_key(|x| x.1).map_or(String::new(), |(p, n)| format!("{}>{} {} in {}", iso(w, p.0), iso(w, p.1), n, p.2));
        println!("YEARS {k}: published a year {out:?}, by {by:?}, most by one on another {top}");
    }
    println!("full states {}, of them never an actor: {}", full.len(), full.iter().filter(|c| !table.keys().any(|k| k.0 == c.iso3)).map(|c| c.iso3.clone()).collect::<Vec<_>>().join(" "));
    println!("targets: {}", sum(false).into_iter().take(30).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(", "));
    println!("armed rebel movement-years {}, with a patron {:.2}, patrons per supported {:.2}", fed[0], fed[1] as f64 / fed[0].max(1) as f64, fed[2] as f64 / fed[1].max(1) as f64);
    for old in [true, false] {
        let l: Vec<&Patron> = patrons.iter().filter(|p| p.seeded == old).collect();
        println!("patrons {}: {}, known to the victim {}, public {}", if old { "from the start" } else { "taken on in play" }, l.len(), l.iter().filter(|p| p.known.is_some()).count(), l.iter().filter(|p| p.open.is_some()).count());
        for p in l { println!("  {} -> {:?} in {} since {} until {} relation {:.0} known after {:?} public after {:?}", iso(w, p.by), p.band, iso(w, p.home), p.since.year(), p.last.year(), p.score, p.known.map(|d| d.months_since(p.since)), p.open.map(|d| d.months_since(p.since))); }
    }
    let median = |v: &mut Vec<i32>| { v.sort_unstable(); v.get(v.len() / 2).copied().unwrap_or(-1) };
    for k in ["implant", "rouse", "source"] {
        let l: Vec<&Operation> = orders.iter().filter(|x| x.kind == k).map(|x| &w.ops[x.id]).filter(|o| o.case.hold.is_some()).collect();
        let mut lives: Vec<i32> = l.iter().filter(|o| k != "implant" || o.status == OpStatus::Failed).filter_map(|o| Some(o.case.noticed?.months_since(o.case.hold.as_ref()?.since))).collect();
        let mean = f64::from(lives.iter().sum::<i32>()) / lives.len().max(1) as f64;
        println!("STAND {k}: in place {}, found by the target {}, months until then: mean {mean:.1}, median {}; turned {}, used {}, still there {}, months in place {}, for each one found {:.1}", l.len(), lives.len(), median(&mut lives), l.iter().filter(|o| o.case.hold.as_ref().is_some_and(|h| h.turned.is_some())).count(), l.iter().filter(|o| o.status == OpStatus::Succeeded).count(), l.iter().filter(|o| ni_people::hold::live(o)).count(), stood.get(k).copied().unwrap_or(0), stood.get(k).copied().unwrap_or(0) as f64 / lives.len().max(1) as f64);
    }
    let open: Vec<&Order> = orders.iter().filter(|x| x.kind == "cyberattack" && w.ops[x.id].published.is_some() && w.ops[x.id].leak.is_none()).collect();
    let mut lag: Vec<i32> = open.iter().filter_map(|x| Some(w.ops[x.id].published?.months_since(*ended.get(&x.id)?).max(0))).collect();
    let part = |n: usize, of: usize| n as f64 / of.max(1) as f64;
    println!("LAG cyberattacks named in public {}: within a month {:.2}, a year or later {:.2}, median {}", lag.len(), part(lag.iter().filter(|m| **m <= 1).count(), lag.len()), part(lag.iter().filter(|m| **m >= 12).count(), lag.len()), median(&mut lag));
    let (known, said) = orders.iter().filter(|x| x.kind == "cyberattack" && w.ops[x.id].detected_by.contains(&x.target)).fold((0, 0), |n, x| (n.0 + 1, n.1 + usize::from(w.ops[x.id].published.is_some())));
    println!("SILENT the victim knows of {known} cyberattacks, the world of {said} of them");
    let mut offers: BTreeMap<(CountryId, PersonId), (usize, usize)> = BTreeMap::new();
    let (mut doubles, mut persons) = (0, BTreeMap::<PersonId, usize>::new());
    for x in orders.iter().filter(|x| ni_people::hold::offer(&w.ops[x.id])) {
        let EntityRef::Person(p) = w.ops[x.id].target else { continue };
        *persons.entry(p).or_default() += 1;
        doubles += usize::from(w.ops[x.id].case.hold.is_some());
        let slot = offers.entry((x.actor, p)).or_default();
        slot.1 += usize::from(slot.0 > 0);
        slot.0 += usize::from(w.ops[x.id].status == OpStatus::Failed);
    }
    println!("FILES persons approached {}, by more than one state or more than once {}, again by a state that was refused {}, doubles {doubles}", persons.len(), persons.values().filter(|n| **n > 1).count(), offers.values().map(|x| x.1).sum::<usize>());
    println!("KINDS abroad: {}", ["people.op_passed_on", "people.op_turned", "people.op_closed", "people.access_found", "people.turned_seen", "people.hold_lapsed"].map(|k| format!("{k} {}", w.events.iter().filter(|e| e.key == k).count())).join(", "));
    let posted: Vec<&Operation> = orders.iter().filter(|x| x.kind == "source").map(|x| &w.ops[x.id]).collect();
    let mut by: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    for o in &posted { let s = by.entry(o.params["place"].as_str().unwrap_or("")).or_default(); s[0] += 1; s[1] += usize::from(o.case.hold.is_some()); s[2] += usize::from(o.case.noticed.is_some()); s[3] += usize::from(o.published.is_some()); }
    println!("POSTS approached {}, by place (asked, won, seen, public) {by:?}", posted.len());
    println!("STATIONS pair-months {:.0}, not full {:.3}, mean {:.3}", posts[0], posts[1] / posts[0], posts[2] / posts[0]);
    let home: Vec<&Operation> = w.ops.iter().filter(|o| ni_people::ops::target_country(w, o.target) == Some(o.actor) && ni_people::oversight::minds(&data, &o.kind)).collect();
    let bad: Vec<&&Operation> = home.iter().filter(|o| ni_people::oversight::breach(o) > 0.0).collect();
    println!("HOME orders a court has a say in {}, outside the law {}, gravely (over 0.3) {}, of them public {}, actors {:?}", home.len(), bad.len(), bad.iter().filter(|o| ni_people::oversight::breach(o) > 0.3).count(), bad.iter().filter(|o| o.published.is_some()).count(), bad.iter().map(|o| iso(w, o.actor)).collect::<BTreeSet<_>>());
    for (kind, key) in [(Peal::Attack, "war_declared"), (Peal::Coup, "politics.coup politics.coup_failed politics.plot_foiled")] {
        let hit: Vec<(Date, Vec<CountryId>)> = w.events.iter().filter(|e| key.split(' ').any(|k| e.key == k) && w.date.months_since(e.date) < years * 12).map(|e| (e.date, e.countries.clone())).collect();
        let came = |x: &Omen, t: Date| hit.iter().any(|(at, who)| *at > t && at.months_since(t) <= 12 && who.first() == Some(&x.about) && (kind == Peal::Coup || who.contains(&x.on)));
        for (foreign, name) in [(true, "abroad"), (false, "at home")] {
            if kind == Peal::Attack && !foreign { continue; }
            for band in 0..4u8 {
                let l: Vec<&(Date, Omen)> = omens.iter().filter(|(t, x)| x.kind == kind && (x.about != x.by) == foreign && x.band == band && w.date.months_since(*t) >= 12).collect();
                let n = l.iter().filter(|(t, x)| came(x, *t)).count();
                println!("WARN {} {name} band {band}: reading-months {}, came within a year {n} ({:.3}), mean sure {:.2}", kind.id(), l.len(), part(n, l.len()), l.iter().map(|x| x.1.sure).sum::<f64>() / l.len().max(1) as f64);
            }
        }
        for (at, who) in &hit {
            let l: Vec<String> = omens.iter().filter(|(t, x)| at.months_since(*t) == 1 && x.kind == kind && who.first() == Some(&x.about) && (kind == Peal::Coup || who.contains(&x.on))).map(|(_, x)| format!("{} {:.2}/{:.2}", iso(w, x.by), x.level, x.sure)).collect();
            println!("CAME {} {:?} {}-{:02}: a month before, level and certainty by watcher: {}", kind.id(), who.iter().map(|c| iso(w, *c)).collect::<Vec<_>>(), at.year(), at.month(), l.join(", "));
        }
    }
    println!("PROTECTED {}", w.countries.iter().map(|c| c.services.guarded.len()).sum::<usize>());
    println!("seed {seed}, {years} years from {}", data.start);
}
