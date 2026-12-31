use ni_core::prelude::*;
use ni_politics::{government, tenure};
use std::sync::Arc;

fn names(p: &Politics, set: &[u8]) -> String { set.iter().map(|i| p.parties[*i as usize].short.clone()).collect::<Vec<_>>().join("+") }
fn trace(e: &Engine, c: CountryId, wide: bool) {
    let p = &e.world.country(c).politics;
    let k = &tenure::book(&e.data).w;
    println!("    need {} of {}, failed {}, fall {:?}", government::majority(p), p.seats_total, p.tenure.failed, p.anchors.get("fall"));
    for (i, q) in p.parties.iter().enumerate().filter(|x| x.1.seats > 0) {
        println!("    {:5} seats {:3} vote {:.3} polls {:.3} relation {:+.2} gain {:+.2} outcast {} list {:?} views {:?} core {:?}", q.short, q.seats, q.vote, q.polls, q.relation, tenure::gain(p, i as u8), q.outcast, q.list, q.views.map(|x| (x * 100.0).round() / 100.0), q.core.map(|x| (x * 100.0).round() / 100.0));
    }
    if !wide { return; }
    let ids: Vec<u8> = (0..p.parties.len() as u8).filter(|i| p.parties[*i as usize].seats > 0).collect();
    let mut all: Vec<(f64, Vec<u8>, f64, u32, Vec<(u8, f64, f64)>)> = vec![];
    for mask in 1u32..(1 << ids.len()) {
        let mut set: Vec<u8> = ids.iter().enumerate().filter(|(b, _)| mask >> b & 1 == 1).map(|x| *x.1).collect();
        set.sort_by_key(|i| (std::cmp::Reverse(p.parties[*i as usize].seats), *i));
        let seats: u32 = set.iter().map(|i| p.parties[*i as usize].seats).sum();
        if seats < government::majority(p) || set.iter().any(|i| seats - p.parties[*i as usize].seats >= government::majority(p)) { continue; }
        let mut spread: f64 = 0.0;
        for a in &set { for b in &set { spread = spread.max(view_distance(&p.parties[*a as usize].views, &p.parties[*b as usize].views)); } }
        let mine = tenure::line(p, &set);
        let say: Vec<(u8, f64, f64)> = set.iter().skip(1).map(|i| (*i, view_distance(&p.parties[*i as usize].views, &mine), k.office - tenure::costs(p, k, &set, *i, &mine).iter().map(|x| x.value).sum::<f64>())).collect();
        let worst = say.iter().map(|x| x.2).fold(9.0, f64::min);
        all.push((worst, set, spread, seats, say));
    }
    all.sort_by(|a, b| a.2.total_cmp(&b.2));
    println!("    minimal winning sets: {}", all.len());
    for x in all.iter().take(8) { println!("      {:24} seats {:3} spread {:.3} consent {}", names(p, &x.1), x.3, x.2, x.4.iter().map(|y| format!("{} far {:.2} {:+.2}", p.parties[y.0 as usize].short, y.1, y.2)).collect::<Vec<_>>().join(", ")); }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, months): (u64, i32) = (a[0].parse().expect("seed"), a[1].parse().expect("months"));
    let watch: Vec<String> = a[2].split(',').map(String::from).collect();
    let wide = a.get(3).is_some_and(|x| x == "wide");
    let mut e = ni_server::new_engine(Arc::new(GameData::load_start(&GameData::locate(), ni_core::genesis::START_YEAR).expect("data")), seed, "en");
    let ids: Vec<CountryId> = watch.iter().map(|x| e.data.find_country(x).expect("state")).collect();
    let mut last: Vec<String> = vec![String::new(); ids.len()];
    let mut votes: Vec<Option<Date>> = vec![None; ids.len()];
    for _ in 0..months {
        let seen = e.world.events.len();
        e.step_month(&[]);
        let now = e.world.date;
        for (n, c) in ids.iter().enumerate() {
            let p = &e.world.country(*c).politics;
            let tag = format!("seed {seed} {} {}-{:02}", watch[n], now.year(), now.month());
            for x in e.world.events[seen.min(e.world.events.len())..].iter().filter(|x| x.countries.first() == Some(c) && ["election", "talks_failed", "snap_election", "government_fall", "support_agreed", "partner_terms", "talks", "talks_passed", "talks_done", "talks_minority", "support_withdrawn", "coalition_exit", "coalition_join", "motion_carried", "confidence_lost", "early_election", "dissolved_by_president", "party_split", "party_merged", "party_founded"].iter().any(|k| x.key == format!("politics.{k}"))) { println!("{tag} {}", e.world.render(&e.data, "en", &format!("event.{}.{}", x.key, if x.key.starts_with("politics.talks") { "body" } else { "title" }), &x.args)); }
            let vote = p.elections.iter().rev().find(|x| x.kind == ElectionKind::Parliament).map(|x| x.date);
            if vote != votes[n] { votes[n] = vote; println!("{tag} VOTE"); trace(&e, *c, false); }
            let state = format!("cabinet {} seats {} of {}, backers {}, forming {}, next vote {:?}", names(p, &p.government.coalition), p.coalition_seats(), p.seats_total, names(p, &p.tenure.backers.keys().copied().collect::<Vec<_>>()), p.forming.is_some(), p.next_election.map(|d| (d.year(), d.month())));
            if state != last[n] { println!("{tag} {state}"); last[n] = state; }
            if p.forming.is_some() { trace(&e, *c, wide); }
        }
    }
}
