use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

const MONTHS: usize = 18;
fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }

#[derive(Clone, Copy, Debug, Default)]
struct Mark { approval: f64, war: f64, rally: f64, mood: f64, people: f64, men: f64, labour: f64, births: f64, fallen: f64, maimed: f64, dead: f64, adults: f64, lame: f64, army: f64, home: f64, fled: f64, unfit: f64, guests: f64, pay: f64, late: f64, buried: f64, left: f64 }
fn mark(e: &Engine, k: &str) -> Mark {
    let c = e.world.country(id(k));
    let sum = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>();
    let (all, mood) = c.regions.iter().flat_map(|r| &r.groups).fold((0.0, 0.0), |a, g| (a.0 + g.size, a.1 + g.size * g.mood));
    Mark { approval: c.politics.approval, war: c.society.drivers.iter().find(|x| x.0 == "why.war").map_or(0.0, |x| *x.1), rally: c.society.wars.iter().map(|x| x.1).sum(), mood: mood / f64::max(all, 1e-9), people: c.population(), men: sum(&|r| r.pop.aged(20, 45)), labour: c.econ.x.labor_force, births: sum(&|r| r.pop.births_y), fallen: sum(&|r| r.pop.fallen), maimed: sum(&|r| r.pop.maimed.iter().sum()), dead: c.forces.dead, adults: sum(&|r| r.pop.aged(15, 65)), lame: sum(&|r| r.pop.lame()), army: c.military.personnel / 1000.0, home: ni_society::homefront::apart(c, home_rules(&data())), fled: c.society.refuge.abroad(), unfit: c.econ.x.unfit, guests: c.society.refuge.guests(), pay: c.econ.x.part_wage, late: c.econ.x.supply.late * sum(&|r| r.pop.aged(65, 75)), buried: sum(&|r| r.pop.tally[1]), left: c.society.folk.left - c.society.folk.came }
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
        let h = home_rules(&data());
        let (c, w) = (p.calm[16][i], p.war[16][i]);
        let rate = a.labour / c.adults;
        let [gone, called, lame, unfit] = [rate * (c.adults - w.adults), rate * h.prime * (w.army - c.army), rate * h.idle * (w.lame - c.lame), a.labour * (w.unfit - c.unfit)];
        let drawn = a.labour * ni_economy::state::DRAWN * (w.pay - c.pay) + w.late - c.late;
        let taken = gone + called + lame + unfit - drawn;
        let unborn = (p.calm.iter().zip(&p.war).take(18).map(|(a, b)| a[i].births - b[i].births).sum::<f64>() + 5.0 * (a.births - b.births)) / 12.0;
        let ordinary = (b.buried - b.fallen) - (a.buried - a.fallen);
        let work = (p.calm.iter().zip(&p.war).take(18).map(|(a, b)| b[i].left - a[i].left).sum::<f64>() + 11.0 * (b.left - a.left)) / 12.0;
        let known = b.fallen - a.fallen + b.fled - a.fled + unborn + a.guests - b.guests + ordinary + work;
        let away = p.calm.iter().zip(&p.war).take(18).fold(1.0, |s, (a, b)| s + (b[i].home / a[i].home - s) / 6.0);
        println!("hands: {:.1} thousand fewer at work, {taken:.1} by the war: adults gone {gone:.1}, called up {called:.1}, maimed {lame:.1}, unfit {unfit:.1}, drawn to work by better pay and smaller pensions {drawn:.1}", a.labour - b.labour);
        println!("people: {:.1} thousand fewer, {known:.1} in the books: fallen {:.1}, fled abroad {:.1}, unborn {unborn:.1}, guests gone {:.1}, more ordinary deaths {ordinary:.1}, more gone than come for work and family {work:.1}", a.people - b.people, b.fallen - a.fallen, b.fled - a.fled, a.guests - b.guests);
        println!("births {:.4} of the calm, {away:.4} by the men away; mood {:.3} lower", b.births / a.births, a.mood - b.mood);
        assert!(called > 0.0 && ((a.labour - b.labour) / taken - 1.0).abs() < 0.1, "{a:?} {b:?}");
        assert!(((a.people - b.people) / known - 1.0).abs() < 0.1, "{a:?} {b:?}");
        assert!(away < 1.0 && 1.0 - b.births / a.births > 0.9 * (1.0 - away) && b.mood < a.mood - 0.05, "{a:?} {b:?}");
    }
}

#[test]
fn a_far_state_hardly_notices() {
    let p = pair();
    let (a, b) = (p.calm[17][2], p.war[17][2]);
    assert!((a.approval - b.approval).abs() < 0.03 && (a.people / b.people - 1.0).abs() < 0.002 && (b.fallen / a.fallen - 1.0).abs() < 0.01 && b.war.abs() < 0.01);
}
