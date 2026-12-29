use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

const KINDS: [&str; 5] = ["single_maj", "mwc", "surplus", "single_min", "coal_min"];

struct Spell { iso: String, full: bool, known: bool, start: i32, kind: &'static str, party: Vec<u8>, head: PersonId, vote: usize, planned: Option<i32>, closing: Option<&'static str>, aid: &'static str }
struct Done { full: bool, known: bool, kind: &'static str, months: i32, end: &'static str, whole: bool, why: String, aid: &'static str }

fn kind(p: &Politics) -> &'static str {
    let half = p.seats_total as f64 / 2.0;
    let set: Vec<f64> = p.government.coalition.iter().map(|i| p.parties[*i as usize].seats as f64).filter(|s| *s > 0.0).collect();
    let all: f64 = set.iter().sum();
    match (set.len(), all > half) { (0 | 1, false) => "single_min", (_, false) => "coal_min", (0 | 1, true) => "single_maj", _ => if set.iter().all(|s| all - s <= half) { "mwc" } else { "surplus" } }
}
fn aid(p: &Politics) -> &'static str {
    let seats = |i: &u8| p.parties.get(*i as usize).map_or(0, |q| q.seats);
    let all = p.coalition_seats() + p.tenure.backers.keys().map(seats).sum::<u32>();
    if p.tenure.backers.is_empty() { "no agreement" } else if all * 2 > p.seats_total { "agreements to a majority" } else { "agreements short of one" }
}
fn votes(p: &Politics) -> usize { p.elections.iter().filter(|e| e.kind == ElectionKind::Parliament).count() }
fn set(p: &Politics) -> Vec<u8> { let mut v = p.government.coalition.clone(); v.sort_unstable(); v }
fn spell(c: &Country, known: bool, now: i32, planned: Option<i32>) -> Spell { let p = &c.politics; Spell { iso: c.iso3.clone(), full: c.full(), known, start: now, kind: kind(p), party: set(p), head: p.government.leader, vote: votes(p), planned, closing: None, aid: aid(p) } }

fn table(done: &[Done], open: &[(String, bool, bool, &'static str, i32)], name: &str, pick: impl Fn(bool, bool) -> bool) {
    println!("{name}\n  {:11} {:>5} {:>7} {:>6} {:>8} {:>8} {:>6} {:>7}", "type", "n", "months", "median", "replaced", "earlyel", "early", "per yr");
    for k in KINDS.iter().copied().chain(["all"]) {
        let v: Vec<&Done> = done.iter().filter(|d| pick(d.full, d.known) && (k == "all" || d.kind == k)).collect();
        let years = (v.iter().map(|d| d.months).sum::<i32>() + open.iter().filter(|o| pick(o.1, o.2) && (k == "all" || o.3 == k)).map(|o| o.4).sum::<i32>()) as f64 / 12.0;
        let mut m: Vec<i32> = v.iter().filter(|d| d.whole).map(|d| d.months).collect();
        m.sort_unstable();
        let n = v.len().max(1) as f64;
        let of = |e: &str| v.iter().filter(|d| d.end == e).count() as f64;
        println!("  {k:11} {:5} {:7.1} {:6} {:8.2} {:8.2} {:6.2} {:7.3}  over {years:.0} years", v.len(), m.iter().sum::<i32>() as f64 / m.len().max(1) as f64, m.get(m.len() / 2).copied().unwrap_or(0), of("replaced") / n, of("early_election") / n, (of("replaced") + of("early_election")) / n, (of("replaced") + of("early_election")) / years.max(1e-9));
    }
}

const CAMPS: [&str; 3] = ["own camp", "neutral", "cohabitation"];
#[derive(Default)]
struct Camp { months: usize, signed: usize, refused: usize, overridden: usize, eased: usize, hard: [usize; 3], scores: Vec<f64>, reasons: BTreeMap<String, f64> }
struct Paper { camp: usize, score: f64, reasons: Vec<(String, f64)> }

fn camp(p: &Politics) -> Option<usize> {
    let pr = p.presidency.as_ref().filter(|x| x.veto_override > 0.0 && p.regime.democratic() && !p.government.coalition.is_empty())?;
    Some(match pr.party { None => 1, Some(i) if p.governing(i) => 0, Some(i) if p.tenure.backers.contains_key(&i) => 1, _ => 2 })
}
fn papers(e: &Engine, desk: &mut BTreeMap<(u16, u32), Paper>) {
    for c in e.world.countries.iter().filter(|c| c.alive() && c.full()) {
        let Some(k) = camp(&c.politics) else { continue };
        for b in c.politics.bills.iter().filter(|b| b.stage == BillStage::Debate) {
            let Ok(v) = e.query(Viewer { country: Some(c.id), omniscient: true }, "politics.bill", &json!({"bill": b.id})) else { continue };
            let s = &v["forecast"]["president"];
            let Some(score) = s["score"].as_f64() else { continue };
            let reasons = s["reasons"].as_array().into_iter().flatten().map(|r| (r["text"].as_str().unwrap_or_default().to_string(), r["value"].as_f64().unwrap_or(0.0))).collect();
            desk.insert((c.id.0, b.id), Paper { camp: k, score, reasons });
        }
    }
}
fn signatures(e: &Engine, desk: &mut BTreeMap<(u16, u32), Paper>, camps: &mut [Camp; 3]) {
    for c in e.world.countries.iter().filter(|c| c.alive() && c.full()) {
        if let Some(k) = camp(&c.politics) { camps[k].months += 1; }
        for b in c.politics.bills.iter().filter(|b| b.stage != BillStage::Debate) {
            let Some(x) = desk.remove(&(c.id.0, b.id)) else { continue };
            let Some(signed) = b.path.signed else { continue };
            let t = &mut camps[x.camp];
            t.signed += usize::from(signed);
            t.refused += usize::from(!signed);
            t.overridden += usize::from(!signed && b.stage == BillStage::Passed);
            t.eased += usize::from(signed && x.score < 0.0);
            if c.politics.presidency.as_ref().is_some_and(|x| x.veto_override > 0.55) { t.hard[0] += 1; t.hard[1] += usize::from(!signed); t.hard[2] += usize::from(!signed && b.stage == BillStage::Passed); }
            t.scores.push(x.score);
            for (k, v) in x.reasons { *t.reasons.entry(k).or_default() += v; }
        }
    }
}
#[derive(Default)]
struct Bench { laws: BTreeMap<(bool, bool), [usize; 3]>, grounds: BTreeMap<String, [usize; 3]>, seen: std::collections::BTreeSet<(u16, u32)>, held: BTreeMap<(u16, u32), (bool, bool)>, fell: BTreeMap<String, usize> }
fn courts(e: &Engine, t: &mut Bench) {
    for c in e.world.countries.iter().filter(|c| c.alive() && c.full()) {
        let Some(k) = &c.politics.powers.court else { continue };
        for l in c.politics.laws.iter().rev().take_while(|l| e.world.date.months_since(l.date) <= 2) {
            if !t.seen.insert((c.id.0, l.cause.0)) { continue; }
            t.held.insert((c.id.0, l.cause.0), (l.decree, k.doctrine));
            t.laws.entry((l.decree, k.doctrine)).or_default()[0] += 1;
        }
        for x in &k.cases {
            let id = (c.id.0, x.law.0);
            let Some(kind) = t.held.get(&id).copied() else { continue };
            let why = if x.grounds.is_empty() { "views of the bench".to_string() } else { x.grounds.join("+") };
            if t.seen.insert((c.id.0 | 0x4000, x.law.0)) { t.laws.entry(kind).or_default()[1] += 1; t.grounds.entry(why.clone()).or_default()[1] += 1; }
            if matches!(x.state, CaseState::Struck | CaseState::Obeyed | CaseState::Defied) && t.seen.insert((c.id.0 | 0x8000, x.law.0)) { t.laws.entry(kind).or_default()[2] += 1; t.grounds.entry(why).or_default()[2] += 1; let what = c.politics.laws.iter().find(|l| l.cause == x.law).and_then(|l| l.ops.first()).map_or("unknown".into(), |o| match o { LawOp::SetPolicy { policy, .. } => policy.clone(), o => serde_json::to_value(o).ok().and_then(|v| v["op"].as_str().map(String::from)).unwrap_or_else(|| "other".into()) }); *t.fell.entry(what).or_default() += 1; }
        }
    }
}
fn bench(t: &Bench) {
    for ((decree, doctrine), n) in &t.laws { println!("courts, full states, {}{}: {} new laws, {} brought before the court, {} struck down ({:.1}%)", if *decree { "decrees" } else { "laws of parliament" }, if *doctrine { ", council of doctrine" } else { "" }, n[0], n[1], n[2], 100.0 * n[2] as f64 / n[0].max(1) as f64); }
    for (k, n) in &t.grounds { println!("   grounds {k}: {} cases, {} struck down", n[1], n[2]); }
    println!("   first measure of what was struck down: {:?}", t.fell);
}
fn presidents(camps: &mut [Camp; 3]) {
    for (name, t) in CAMPS.iter().zip(camps) {
        let (n, y) = ((t.signed + t.refused) as f64, t.months as f64 / 12.0);
        t.scores.sort_by(f64::total_cmp);
        let at = |q: f64| t.scores.get((q * n) as usize).copied().unwrap_or(0.0);
        println!("presidents, full states, {name}: {y:.0} years, {n} bills, refused {} ({:.1}% , {:.2} a year), overridden {}, signed against the score {}; margin at tenths 1 3 5 7 9: {:.2} {:.2} {:.2} {:.2} {:.2}", t.refused, 100.0 * t.refused as f64 / n.max(1.0), t.refused as f64 / y.max(1e-9), t.overridden, t.eased, at(0.1), at(0.3), at(0.5), at(0.7), at(0.9));
        println!("   where more than half of the seats is needed to override: {} bills, refused {}, overridden {}", t.hard[0], t.hard[1], t.hard[2]);
        let mut r: Vec<_> = t.reasons.iter().collect();
        r.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        println!("   mean of each reason: {}", r.iter().take(9).map(|(k, v)| format!("{k} {:+.3}", *v / n.max(1.0))).collect::<Vec<_>>().join("; "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start: i32 = args.get(3).filter(|x| x.as_str() != "-").map_or(ni_core::genesis::START_YEAR, |x| x.parse().expect("start year"));
    let watch: Vec<String> = args.get(4).map_or(vec![], |x| x.split(',').map(String::from).collect());
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let known = ["AUS", "AUT", "BEL", "BGR", "CAN", "CZE", "DEU", "DNK", "ESP", "EST", "FIN", "FRA", "GBR", "GRC", "HRV", "HUN", "IRL", "ISL", "ISR", "ITA", "JPN", "LTU", "LUX", "LVA", "MLT", "NLD", "NOR", "NZL", "POL", "PRT", "ROU", "SVK", "SVN", "SWE"];
    let mut e = ni_server::new_engine(data, seed, "en");
    if args.get(5).is_some_and(|x| x == "nudge") { for g in e.world.countries.iter_mut().flat_map(|c| &mut c.regions).flat_map(|r| &mut r.groups) { g.approval = (g.approval + 1e-6).min(1.0); } }
    let mut spells: BTreeMap<u16, Spell> = BTreeMap::new();
    let mut done: Vec<Done> = vec![];
    let (mut talks, mut empty) = ((vec![], vec![]), BTreeMap::<u16, (i32, bool)>::new());
    let (mut months, mut early, mut polls, mut failed) = ([0; 2], [0; 2], [0; 2], [0; 2]);
    let (mut desk, mut camps, mut hall) = (BTreeMap::new(), <[Camp; 3]>::default(), Bench::default());
    for month in 0..years * 12 {
        let seen = e.world.events.len();
        papers(&e, &mut desk);
        e.step_month(&[]);
        signatures(&e, &mut desk, &mut camps);
        courts(&e, &mut hall);
        let now = month + 1;
        for x in &e.world.events[seen.min(e.world.events.len())..] {
            let Some(c) = x.countries.first().map(|c| e.world.country(*c)) else { continue };
            if watch.contains(&c.iso3) && x.key.starts_with("politics.") && x.importance >= 30.0 * if c.full() { 1.0 } else { 0.55 } { println!("{}-{:02} {} {}", x.date.year(), x.date.month(), c.iso3, e.world.render(&e.data, "en", &format!("event.{}.title", x.key), &x.args)); }
        }
        for c in &e.world.countries {
            let p = &c.politics;
            let id = c.id.0;
            if !c.alive() || !p.regime.needs_majority() || p.parties.is_empty() { spells.remove(&id); empty.remove(&id); continue; }
            let f = usize::from(c.full());
            months[f] += 1;
            let plan = |d: Option<Date>| d.map(|d| now + d.months_since(e.world.date));
            let known = known.contains(&c.iso3.as_str());
            let Some(s) = spells.get_mut(&id) else { spells.insert(id, Spell { start: -1, ..spell(c, known, now, plan(p.next_election)) }); continue };
            let n = votes(p);
            let held = n > s.vote;
            let ahead = held && s.planned.is_some_and(|d| now < d - 6);
            if held { polls[f] += 1; early[f] += usize::from(ahead); if p.forming.is_some() { empty.insert(id, (now, true)); } else { talks.0.push(0); } }
            if !empty.contains_key(&id) && p.forming.is_some() { empty.insert(id, (now, false)); }
            if p.forming.is_none() { if let Some((d, after)) = empty.remove(&id) { if after { talks.0.push(now - d); } else { talks.1.push(now - d); } } }
            failed[f] += e.world.events[seen.min(e.world.events.len())..].iter().filter(|x| x.key == "politics.talks_failed" && x.countries.first() == Some(&c.id)).count();
            if held { s.closing = Some(if ahead { "early_election" } else { "election" }); s.vote = n; s.planned = Some(now + p.term_months); }
            if p.forming.is_some() { continue; }
            let same = s.party == set(p) && s.head == p.government.leader;
            if s.closing.is_none() && same { continue; }
            let end = s.closing.unwrap_or("replaced");
            let why = if s.closing.is_some() { "election".to_string() } else if s.party != set(p) && p.government.since.months_since(e.world.date) < -1 { let t = set(p); if s.party.iter().all(|x| t.contains(x)) { "joined" } else if t.iter().all(|x| s.party.contains(x)) { "left" } else { "changed" }.into() } else { p.past.last().and_then(|g| g.fall.clone()).unwrap_or_default() };
            if watch.contains(&s.iso) { println!("   {} {} cabinet of {} months ends: {end} ({why})", s.iso, s.kind, now - s.start.max(0)); }
            done.push(Done { full: s.full, known: s.known, kind: s.kind, months: now - s.start.max(0), end, whole: s.start >= 0, why, aid: s.aid });
            let planned = s.planned;
            spells.insert(id, spell(c, known, now, planned));
        }
    }
    let now = years * 12;
    let open: Vec<(String, bool, bool, &'static str, i32)> = spells.values().map(|s| (s.iso.clone(), s.full, s.known, s.kind, now - s.start.max(0))).collect();
    println!("seed {seed}, {years} years from {start}");
    table(&done, &open, "states with full detail", |f, _| f);
    table(&done, &open, "states of ParlGov among them", |f, k| f && k);
    table(&done, &open, "small states", |f, _| !f);
    for (i, k) in ["small", "full"].iter().enumerate() {
        let y = months[i] as f64 / 12.0;
        println!("{k}: {y:.0} democracy-years, elections {}, early {}, early a year {:.3}, share early {:.2}, talks failed {}", polls[i], early[i], early[i] as f64 / y.max(1e-9), early[i] as f64 / polls[i].max(1) as f64, failed[i]);
    }
    for (k, v) in [("after an election", &mut talks.0), ("after a fall", &mut talks.1)] {
        v.sort_unstable();
        println!("months to form a government {k}: n {}, mean {:.2}, median {:?}, nine in ten {:?}, longest {:?}", v.len(), v.iter().sum::<i32>() as f64 / v.len().max(1) as f64, v.get(v.len() / 2), v.get(v.len() * 9 / 10), v.last());
    }
    for k in KINDS {
        let mut why = BTreeMap::<String, usize>::new();
        for d in done.iter().filter(|d| d.full && d.kind == k) { *why.entry(if d.end == "replaced" { d.why.clone() } else { d.end.to_string() }).or_default() += 1; }
        println!("ends, full states, {k}: {why:?}");
    }
    for k in ["no agreement", "agreements short of one", "agreements to a majority"] {
        let v: Vec<&Done> = done.iter().filter(|d| d.full && d.kind.ends_with("_min") && d.aid == k).collect();
        let mut why = BTreeMap::<&str, usize>::new();
        for d in &v { *why.entry(if d.end == "replaced" { &d.why } else { d.end }).or_default() += 1; }
        println!("minorities, full states, {k}: n {}, mean months {:.1}, {why:?}", v.len(), v.iter().map(|d| d.months).sum::<i32>() as f64 / v.len().max(1) as f64);
    }
    let mut left = BTreeMap::<String, usize>::new();
    for x in e.world.events.iter().filter(|x| x.key == "politics.coalition_exit" && x.countries.first().is_some_and(|c| e.world.country(*c).full())) { *left.entry(x.args.get("reason").map_or(String::new(), |r| r.to_string())).or_default() += 1; }
    println!("partners left over: {left:?}");
    presidents(&mut camps);
    bench(&hall);
    let count = |k: &str| e.world.events.iter().filter(|x| x.key == k && x.countries.first().is_some_and(|c| e.world.country(*c).full())).count();
    println!("{}", ["coalition_exit", "coalition_join", "government_fall", "confidence_won", "confidence_lost", "motion_tabled", "motion_failed", "motion_carried", "motion_deal", "snap_election", "budget_at_risk", "budget_defeated", "budget_passed", "dissolved_by_president", "early_election", "partner_heard", "partner_soothed", "partner_refused", "pledge_kept_partner", "pledge_broken", "support_agreed", "support_withdrawn", "talks_failed", "party_split_majority", "law_passed", "law_rejected"].map(|k| format!("{k} {}", count(&format!("politics.{k}")))).join(", "));
}
