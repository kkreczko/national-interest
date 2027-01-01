use ni_core::prelude::*;
use ni_politics::{
    PoliticsSystem,
    night::{Claim, Count},
};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "en") }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn call(e: &mut Engine, c: CountryId) { let d = e.world.date; e.world.country_mut(c).politics.next_election = Some(d.plus(1)); }
fn voted(seed: u64, c: CountryId) -> Engine {
    let mut e = engine(seed);
    call(&mut e, c);
    for _ in 0..2 { e.step_month(&[]); }
    e
}
fn last(e: &Engine, c: CountryId) -> &Election { e.world.country(c).politics.elections.iter().rev().find(|x| x.night.is_some()).expect("a night") }

#[test]
fn places_sum_to_the_result_and_the_last_picture_is_the_result() {
    for iso in ["POL", "DEU", "GBR", "USA"] {
        let c = id(iso);
        let e = voted(5, c);
        let x = last(&e, c);
        let n = x.night.as_ref().unwrap();
        let all: f64 = n.places.iter().map(Booth::cast).sum();
        for (j, v) in x.votes.iter().enumerate() { assert!((n.places.iter().map(|p| p.votes[j]).sum::<f64>() / all - v).abs() < 1e-9, "{iso} party {j}"); }
        let d = data();
        let count = Count::new(n, &d, &x.seats);
        let hours = count.hours();
        assert!(hours.windows(2).all(|h| h[0] < h[1]));
        let frames: Vec<_> = hours.iter().map(|h| count.frame(*h)).collect();
        assert!(frames.windows(2).all(|f| f[0].counted <= f[1].counted + 1e-12 && f[0].votes.iter().zip(&f[1].votes).all(|(a, b)| a <= &(b + 1e-9))), "{iso}: a vote was taken back");
        let end = frames.last().unwrap();
        assert!((end.counted - 1.0).abs() < 1e-9);
        for (a, b) in end.votes.iter().zip(&x.votes) { assert!((a / all - b).abs() < 1e-9); }
        let a = end.ahead.as_ref().expect("a projection");
        for (s, r) in x.seats.iter().zip(&a.seats) { assert_eq!([*s; 3], *r, "{iso}"); }
    }
}

#[test]
fn a_certain_thing_is_never_undone() {
    for iso in ["POL", "GBR", "FRA", "ESP", "CZE", "NLD"] {
        let c = id(iso);
        for seed in [3, 4] {
            let e = voted(seed, c);
            let x = last(&e, c);
            let n = x.night.as_ref().unwrap();
            let d = data();
            let count = Count::new(n, &d, &x.seats);
            let over = n.seats / 2 + 1;
            let ruled: u32 = n.ruled.iter().map(|i| x.seats[*i as usize]).sum();
            let top = (0..x.votes.len()).max_by(|a, b| x.votes[*a].total_cmp(&x.votes[*b])).unwrap() as u8;
            let moments = count.moments(&count.hours());
            assert!(!moments.is_empty());
            for (h, m) in moments {
                let right = match m { Claim::First(i) | Claim::Elected(i) => i == top, Claim::Majority(i) => x.seats[i as usize] >= over, Claim::Hung => x.seats.iter().all(|s| *s < over), Claim::Keeps => ruled >= over, Claim::Loses => ruled < over, Claim::Enters(i) => x.seats[i as usize] > 0 };
                assert!(right, "{iso}: {m:?} at {h}");
            }
        }
    }
}

#[test]
fn a_watched_night_changes_nothing() {
    let c = id("POL");
    let run = |watch: bool| {
        let mut e = engine(91);
        call(&mut e, c);
        for _ in 0..8 {
            e.step_month(&[]);
            if watch { let _ = e.query(Viewer { country: Some(c), omniscient: false }, "politics.night", &json!({})); }
        }
        serde_json::to_string(&e.world).unwrap()
    };
    assert!(run(true) == run(false), "a watched night changed the world");
}

#[test]
fn nobody_asks_voters_where_votes_are_not_free() {
    let c = id("RUS");
    let mut e = engine(7);
    assert!(!e.world.country(c).politics.regime.democratic());
    call(&mut e, c);
    for _ in 0..2 { e.step_month(&[]); }
    let v = e.query(Viewer { country: Some(c), omniscient: false }, "politics.night", &json!({})).unwrap();
    assert!(v["exit"].is_null() && v["frames"].as_array().unwrap().iter().all(|f| f["ahead"].is_null()));
}

#[test]
fn only_the_last_nights_are_kept() {
    let c = id("POL");
    let mut e = engine(8);
    for _ in 0..6 { call(&mut e, c); for _ in 0..2 { e.step_month(&[]); } }
    let kept = e.world.country(c).politics.elections.iter().filter(|x| x.night.is_some()).count();
    assert_eq!(kept, night_rules(&data()).kept);
}

#[test]
fn a_list_strong_in_one_region_sits_only_where_the_law_lets_it_in() {
    use ni_politics::elections::{Entry, allocate, entry};
    let mut e = engine(3);
    e.step_month(&[]);
    let votes = vec![vec![30.0, 16.0, 4.0], vec![470.0, 480.0, 0.0]];
    for (iso, sits) in [("POL", false), ("CZE", false), ("ESP", false), ("BEL", false)] {
        let ch = &e.world.country(id(iso)).politics.chamber;
        assert_eq!(entry(ch, &votes, 2) != Entry::Below, sits, "{iso}: under a fifth of the region");
    }
    let votes = vec![vec![20.0, 10.0, 20.0], vec![480.0, 470.0, 0.0]];
    for (iso, sits) in [("POL", false), ("CZE", false), ("ESP", true), ("BEL", true)] {
        let ch = &e.world.country(id(iso)).politics.chamber;
        assert_eq!(allocate(ch, &votes, 400)[2] > 0, sits, "{iso}");
        assert_eq!(entry(ch, &votes, 2), if sits { Entry::Region(0) } else { Entry::Below }, "{iso}");
    }
}

#[test]
fn a_list_under_the_threshold_says_why_it_sits() {
    let c = id("POL");
    let mut e = engine(5);
    let of = |e: &Engine, s: &str| e.world.country(c).politics.parties.iter().position(|q| q.short == s).unwrap() as u8;
    let (a, b) = (of(&e, "RLU"), of(&e, "CEN"));
    call(&mut e, c);
    e.step_month(&[]);
    for i in [a, b] { e.world.country_mut(c).politics.parties[i as usize].list = Some(a); }
    e.step_month(&[]);
    let x = last(&e, c).clone();
    let ask = |lang: &str| e.query(Viewer { country: Some(c), omniscient: false }, "politics.night", &json!({"lang": lang})).unwrap();
    let (pl, en) = (ask("pl"), ask("en"));
    let bar = x.night.as_ref().unwrap().chamber.threshold;
    let mut joint = 0;
    for (i, v) in x.votes.iter().enumerate() {
        let (said, told) = (&pl["parties"][i]["entry"], &en["parties"][i]["entry"]);
        assert_eq!(said.is_null(), *v >= bar && x.seats[i] > 0 || *v <= 0.0, "party {i} with {v}");
        if said.is_null() { continue; }
        for t in [&said["text"], &said["short"], &told["text"], &told["short"]] { let t = t.as_str().unwrap(); assert!(!t.contains('{') && !t.contains("entry."), "{t}"); }
        let share = said["share"].as_f64().unwrap();
        if x.seats[i] > 0 { assert!(share >= bar - 1e-4, "{said}"); }
        if [a, b].contains(&(i as u8)) { joint += 1; assert!(["list", "list_below"].contains(&said["rule"].as_str().unwrap())); assert_eq!(said["with"], json!([a, b])); }
        assert_eq!(said["rule"] == "list", x.seats[i] > 0, "{said}");
    }
    assert!(joint > 0, "{:?}", x.votes);
}
