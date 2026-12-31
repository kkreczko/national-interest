use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

const CALM: usize = 6;
const MONTHS: usize = 54;
const WORST: f64 = 0.008;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }

fn starved(seed: u64) -> f64 {
    let (a, b) = (id("COD"), id("RWA"));
    let mut e = ni_server::new_engine(data(), seed, "en");
    let mut worst: f64 = 0.0;
    for n in 0..MONTHS {
        if n == CALM { e.execute(Command::new(a, Source::Editor, "nations.war", json!({"country": "RWA", "goal": "regions"}))).unwrap(); }
        for x in e.world.wars.iter_mut().filter(|x| x.until.is_none() && x.attackers.contains(&a) && x.defenders.contains(&b)) { x.exhaustion = [0.0; 2]; x.score = 0.0; }
        e.step_month(&[]);
        let c = e.world.country(a);
        worst = worst.max(c.society.ills.body.starved / c.population());
    }
    assert!(e.world.wars.iter().any(|x| x.until.is_none() && x.attackers.contains(&a) && x.defenders.contains(&b)), "the war ended");
    worst
}

#[test]
fn a_poor_state_at_war_abroad_starves_no_more_than_the_worst_on_record() {
    let all = std::thread::scope(|s| [1, 2, 3].map(|seed| (seed, s.spawn(move || starved(seed)))).map(|(seed, x)| (seed, x.join().unwrap())));
    for (seed, war) in all { println!("seed {seed}: starved in the worst year, Congo at war in Rwanda {:.4}%", war * 100.0); }
    for (_, war) in all { assert!(war < WORST, "{war}"); }
}

#[test]
fn people_under_occupation_eat_less_the_harsher_the_rule_and_keep_their_fields() {
    let run = |seed: u64, rule: Option<Grip>| {
        let mut e = ni_server::new_engine(data(), seed, "en");
        for _ in 0..3 { e.step_month(&[]); }
        let region = e.world.country(id("UKR")).regions.iter().filter(|r| r.occupied_by.is_none()).max_by(|a, b| a.pop.total().total_cmp(&b.pop.total())).unwrap().id;
        let own = e.world.region(region).econ.own.people;
        let at_war = |w: &World| w.wars.iter().rposition(|x| x.until.is_none() && x.attackers.contains(&id("RUS")) && x.defenders.contains(&id("UKR")));
        if let Some(war) = at_war(&e.world) { ni_nations::god::end(&mut e.world, &data(), war, "status_quo", id("RUS")); }
        for _ in 0..12 {
            e.step(&[]);
            if let Some(g) = rule {
                e.world.region_mut(region).occupied_by = Some(id("RUS"));
                for o in e.world.warfare.occupations.iter_mut().filter(|o| o.region == region) { o.rule = g; }
            }
            e.step_month(&[]);
            assert!(at_war(&e.world).is_none(), "seed {seed}: the war began again");
        }
        if rule.is_some() { assert!(e.world.region(region).occupied_by == Some(id("RUS")) && e.world.warfare.occupations.iter().any(|o| o.region == region), "seed {seed}: the region is not held"); }
        let r = e.world.region(region);
        let (mut a, mut n) = (0.0, 0.0);
        for (k, g) in r.groups.iter().enumerate() { if r.econ.fed0[k] > 0.0 { a += r.econ.fed[k] / r.econ.fed0[k] * g.size; n += g.size; } }
        let kept = r.econ.own.people[0].max(r.econ.own.kept[0]) / own[0].max(1e-9);
        (a / n, kept)
    };
    let all = [10, 11, 12].map(|seed| {
        let [free, mild, harsh] = std::thread::scope(|s| [None, Some(Grip::Mild), Some(Grip::Harsh)].map(|g| { let run = &run; s.spawn(move || run(seed, g)) }).map(|x| x.join().unwrap()));
        println!("seed {seed}: plates {:.3} free, {:.3} under a mild rule, {:.3} under a harsh one; own farmers {:.2}, {:.2}, {:.2} of the start", free.0, mild.0, harsh.0, free.1, mild.1, harsh.1);
        [free, mild, harsh]
    });
    for [free, mild, harsh] in all {
        assert!(harsh.0 < mild.0 && mild.0 < free.0, "{free:?} {mild:?} {harsh:?}");
        assert!(harsh.0 > 0.3 && mild.0 > 0.6, "{mild:?} {harsh:?}");
        assert!(harsh.1 > 0.5 && mild.1 > 0.5, "{mild:?} {harsh:?}");
    }
}
