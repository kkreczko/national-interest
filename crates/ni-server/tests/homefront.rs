use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

const MONTHS: usize = 18;
fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }

#[derive(Clone, Copy, Debug, Default)]
struct Mark { approval: f64, war: f64, rally: f64, mood: f64, people: f64, men: f64, labour: f64, births: f64, fallen: f64, maimed: f64, dead: f64 }
fn mark(e: &Engine, k: &str) -> Mark {
    let c = e.world.country(id(k));
    let sum = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>();
    let (all, mood) = c.regions.iter().flat_map(|r| &r.groups).fold((0.0, 0.0), |a, g| (a.0 + g.size, a.1 + g.size * g.mood));
    Mark { approval: c.politics.approval, war: c.society.drivers.iter().find(|x| x.0 == "why.war").map_or(0.0, |x| *x.1), rally: c.society.wars.iter().map(|x| x.1).sum(), mood: mood / f64::max(all, 1e-9), people: c.population(), men: sum(&|r| r.pop.aged(20, 45)), labour: c.econ.x.labor_force, births: sum(&|r| r.pop.births_y), fallen: sum(&|r| r.pop.fallen), maimed: sum(&|r| r.pop.maimed.iter().sum()), dead: c.forces.dead }
}
fn run(seed: u64, war: bool) -> Vec<[Mark; 4]> {
    let mut e = ni_server::new_engine(data(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if war { e.execute(Command::new(id("DZA"), Source::Editor, "nations.war", json!({"country": "MAR", "goal": "regions"}))).unwrap(); }
    (0..MONTHS).map(|_| { e.step_month(&[]); ["MAR", "DZA", "BRA", "UKR"].map(|k| mark(&e, k)) }).collect()
}
struct Pair { calm: Vec<[Mark; 4]>, war: Vec<[Mark; 4]> }
fn pair() -> &'static Pair {
    static P: OnceLock<Pair> = OnceLock::new();
    P.get_or_init(|| std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| run(1, false)), s.spawn(|| run(1, true)));
        let p = Pair { calm: a.join().unwrap(), war: b.join().unwrap() };
        for (i, k) in ["Morocco", "Algeria", "Brazil", "Ukraine"].iter().enumerate() { for m in [0, 2, 5, 11, 17] { println!("{k} month {}: calm {:.3?}\n    war {:.3?}", m + 1, p.calm[m][i], p.war[m][i]); } }
        p
    }))
}

#[test]
fn an_attacked_state_rallies_and_the_attacker_less() {
    let p = pair();
    let up = |i: usize, m: usize| p.war[m][i].approval - p.calm[m][i].approval;
    assert!(up(0, 5) > 0.05 && up(0, 5) > up(1, 5), "{:.3} and {:.3}", up(0, 5), up(1, 5));
}

#[test]
fn the_rally_wears_off() {
    let p = pair();
    for i in 0..2 {
        let peak = p.war.iter().map(|m| m[i].rally).fold(f64::MIN, f64::max);
        println!("peak {peak:.3}, after {MONTHS} months {:.3}", p.war[MONTHS - 1][i].rally);
        assert!(p.war[MONTHS - 1][i].rally < 0.95 * peak);
    }
}

#[test]
fn the_dead_leave_the_population_and_the_maimed_stay_in_it() {
    let p = pair();
    for i in 0..2 {
        let (a, b) = (p.calm[17][i], p.war[17][i]);
        assert!(b.dead > a.dead + 100.0 && b.fallen > a.fallen && b.maimed > a.maimed && b.men < a.men, "{a:?} {b:?}");
        assert!((b.fallen * 1000.0 - b.dead).abs() < 0.05 * b.dead + 50.0);
    }
}

#[test]
fn fewer_hands_fewer_births_and_a_darker_mood_in_both_states() {
    let p = pair();
    for i in 0..2 {
        let (a, b) = (p.calm[17][i], p.war[17][i]);
        assert!(b.labour < 0.99 * a.labour && b.births < 0.97 * a.births && b.mood < a.mood - 0.05, "{a:?} {b:?}");
    }
}

#[test]
fn a_far_state_hardly_notices() {
    let p = pair();
    let (a, b) = (p.calm[17][2], p.war[17][2]);
    assert!((a.approval - b.approval).abs() < 0.03 && (a.people / b.people - 1.0).abs() < 0.002 && (b.fallen / a.fallen - 1.0).abs() < 0.01 && b.war.abs() < 0.01);
}
