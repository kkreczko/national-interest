use ni_core::prelude::*;
use std::sync::Arc;
mod held;

const STATES: [&str; 3] = ["POL", "BRA", "JPN"];

type Row = [f64; 5];
type World = (Vec<Vec<Row>>, held::Watch);
const LEVERS: [&str; 2] = ["spend_health", "private_healthcare"];
const LAW: &str = "Privatise health care.";
const PLACEBO: &str = "Increase lobbying transparency.";
const GUARD: [(&str, f64, f64); 3] = [("POL", -0.20, 0.20), ("BRA", -0.50, -0.10), ("JPN", -0.30, -0.02)];
const EARLY: f64 = 0.03;
struct Arm { name: &'static str, law: Option<&'static str>, cover: bool, work: bool, quality: bool }
const ARMS: [Arm; 7] = [
    Arm { name: "untouched", law: None, cover: false, work: false, quality: false },
    Arm { name: "placebo", law: Some(PLACEBO), cover: false, work: false, quality: false },
    Arm { name: "law", law: Some(LAW), cover: false, work: false, quality: false },
    Arm { name: "cover held", law: Some(LAW), cover: true, work: false, quality: false },
    Arm { name: "work held", law: Some(LAW), cover: false, work: true, quality: false },
    Arm { name: "both held", law: Some(LAW), cover: true, work: true, quality: false },
    Arm { name: "all three held", law: Some(LAW), cover: true, work: true, quality: true },
];

fn start(d: &Arc<GameData>, seed: u64, law: Option<&str>) -> (Engine, held::Watch) {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if let Some(text) = law { for iso in STATES {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()), "{iso} could not read: {text}: {p}"); }
    } }
    held::play(&mut e, &STATES, &["policy:spend_health", "policy:private_healthcare", "law:institution.health"]);
    let watch = held::Watch::new(&e, &STATES, &LEVERS, Some("health"));
    (e, watch)
}
fn row(c: &Country) -> Row {
    let (x, h) = (&c.society.insurers, &c.society.hospitals);
    if x.open { let held = c.econ.ledger.balance(x.acc.unwrap()); assert!((held - x.balance).abs() < 1e-6 * held.abs().max(1.0) && held >= -1e-9, "{}: the reserve is {held}, the insurers report {}", c.iso3, x.balance); }
    let size: [f64; 10] = std::array::from_fn(|g| c.regions.iter().map(|r| r.groups[g].size).sum());
    let bare = (0..10).map(|g| size[g] * (1.0 - h.covered[g])).sum::<f64>() / size.iter().sum::<f64>();
    [c.society.ills.body.life, if x.open { x.claims / c.econ.m.gdp } else { 0.0 }, x.months(), bare, h.lost() / c.population() * 1e5]
}
fn worlds(d: &Arc<GameData>, seed: u64) -> Vec<World> {
    let mut all: Vec<(Engine, held::Watch)> = std::thread::scope(|s| {
        let runs: Vec<_> = ARMS.iter().map(|a| s.spawn(move || start(d, seed, a.law))).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let mut out: Vec<Vec<Vec<Row>>> = vec![vec![]; ARMS.len()];
    for month in 1..=48 {
        std::thread::scope(|s| for (e, watch) in &mut all { s.spawn(move || {
            let phased = watch.phased(e);
            held::quiet(e, &STATES);
            e.step_month(&[]);
            watch.look(e, month, &phased);
        }); });
        for iso in STATES {
            let id = d.find_country(iso).unwrap();
            let (base, rest) = all.split_first_mut().unwrap();
            let from = &base.0.world.country(id).society.hospitals;
            for ((e, _), arm) in rest.iter_mut().zip(&ARMS[1..]) {
                let h = &mut e.world.country_mut(id).society.hospitals;
                if arm.cover { (h.open, h.reach) = (from.open, from.reach); }
                if arm.work { h.upset = from.upset; }
                if arm.quality { let usual = h.at("quality_now") * from.at("quality") / from.at("quality_now"); h.start.insert("quality".into(), usual); }
            }
        }
        for ((e, _), list) in all.iter().zip(&mut out) { list.push(STATES.iter().map(|iso| row(e.world.country(d.find_country(iso).unwrap()))).collect()); }
    }
    out.into_iter().zip(all).map(|(rows, (_, watch))| (rows, watch)).collect()
}

#[test]
fn states_with_insurance_start_with_the_uninsured_they_have() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    for _ in 0..2 { e.step_month(&[]); }
    let without = |iso: &str| {
        let c = e.world.country(d.find_country(iso).unwrap());
        assert!(c.society.insurers.open, "{iso}");
        let mut size = [0.0; 10];
        for r in &c.regions { for (g, x) in r.groups.iter().enumerate().take(10) { size[g] += x.size; } }
        (0..10).map(|g| size[g] * (1.0 - c.society.insurers.covered(g))).sum::<f64>() / size.iter().sum::<f64>()
    };
    let (usa, che, nld) = (without("USA"), without("CHE"), without("NLD"));
    println!("without cover: USA {usa:.3}, CHE {che:.3}, NLD {nld:.3}");
    assert!((0.05..0.12).contains(&usa) && che < 0.04 && nld < 0.04);
}

fn spread(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    (mean, (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt())
}

#[test]
fn selling_health_care_acts_by_lost_cover_lost_work_and_better_service_alone() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut seeds = vec![9, 10, 11];
    let mut all: Vec<Vec<World>> = seeds.iter().map(|s| worlds(&d, *s)).collect();
    let clean = |all: &[Vec<World>], i: usize, k: &str| { let (w, a) = all[i].iter().zip(&ARMS).min_by_key(|(w, _)| w.1.clean(k, 48)).unwrap(); (w.1.clean(k, 48), w.1.broken.get(k).map_or(String::new(), |b| format!("{} world, {}", a.name, b.1))) };
    let mut found = held::choose(&STATES, &seeds, 24, |i, k| clean(&all, i, k));
    for extra in [12, 13] { if found.1 { all.push(worlds(&d, extra)); seeds.push(extra); found = held::choose(&STATES, &seeds, 24, |i, k| clean(&all, i, k)); } }
    let mut faults: Vec<String> = vec![];
    let (mut covers, mut works, mut betters, mut table) = (vec![], vec![], vec![], vec![]);
    for (k, iso) in STATES.iter().enumerate() {
        let list = &found.0[*iso];
        if list.len() < 3 { faults.push(format!("{iso}: {} clean seeds of {}", list.len(), seeds.len())); continue; }
        let (mut rest, mut two, mut cover, mut work, mut better, mut harm, mut early, mut bare) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        for &(i, month) in list {
            let at = |arm: usize, m: i32| all[i][arm].0[m as usize - 1][k];
            let life = |arm: usize| at(arm, month)[0] - at(0, month)[0];
            for (n, arm) in ARMS.iter().enumerate() { let v = at(n, month); println!("seed {} {iso} month {month} {}: life {:+.3}, uninsured {:.3}, avoidable {:.1}, claims {:.4} of GDP, reserve {:.1} months", seeds[i], arm.name, life(n), v[3], v[4], v[1], v[2]); }
            rest.push(life(6) - life(1));
            two.push(life(5) - life(1));
            better.push(life(5) - life(6));
            cover.push(life(4) - life(5));
            work.push(life(3) - life(5));
            harm.push(life(2) - life(1));
            early.push(at(2, 6)[0] - at(1, 6)[0]);
            bare.push(at(2, month)[3] - at(0, month)[3]);
            if at(2, month)[1] <= 0.005 || at(2, month)[2] <= 0.5 { faults.push(format!("seed {} {iso}: insurers without money", seeds[i])); }
        }
        let (left, error) = spread(&rest);
        let (both, wide) = spread(&two);
        println!("{iso}: with lost cover and lost work held {both:+.3} against the placebo, error {wide:.3}; with better service held too {left:+.3}, error {error:.3}; better service {:+.3}, lost cover {:+.3}, lost work {:+.3}, whole law {:+.3}, after half a year {:+.3}, uninsured {:+.3}", spread(&better).0, spread(&cover).0, spread(&work).0, spread(&harm).0, spread(&early).0, spread(&bare).0);
        if left.abs() > 3.0 * error { faults.push(format!("A {iso}: {left:+.3} is left with all three causes held, error {error:.3}")); }
        for (name, v, sign) in [("lost cover", &cover, -1.0), ("lost work", &work, -1.0), ("better service", &better, 1.0)] { if sign * spread(v).0 <= 0.0 { faults.push(format!("A {iso}: {name} moves life by {:+.3}", spread(v).0)); } }
        table.push((*iso, spread(&harm).0, spread(&cover).0, spread(&bare).0, spread(&early).0));
        covers.extend(cover);
        works.extend(work);
        betters.extend(better);
    }
    for (name, v, sign) in [("lost cover", &covers, -1.0), ("lost work", &works, -1.0), ("better service", &betters, 1.0)] {
        let (mean, error) = spread(v);
        println!("{name}: {mean:+.3}, error {error:.3} over {} runs, {} of them with the sign", v.len(), v.iter().filter(|x| sign * **x > 0.0).count());
        if v.len() < 9 || sign * mean < 3.0 * error { faults.push(format!("A: {name} {mean:+.3} is within three errors of zero")); }
    }
    let of = |iso: &str| table.iter().find(|x| x.0 == iso);
    if let (Some(b), Some(p)) = (of("BRA"), of("POL")) && b.1 >= p.1 { faults.push(format!("B: Brazil {:+.3} is not harmed more than Poland {:+.3}", b.1, p.1)); }
    let order = |f: &dyn Fn(&(&str, f64, f64, f64, f64)) -> f64| { let mut v: Vec<_> = table.iter().collect(); v.sort_by(|x, y| f(y).total_cmp(&f(x))); v.iter().map(|x| x.0).collect::<Vec<_>>() };
    let (bare, cost) = (order(&|x| x.3), order(&|x| -x.2));
    println!("most people without cover {bare:?}, most life lost to it {cost:?}");
    if bare != cost { faults.push(format!("B: the uninsured {bare:?}, the life lost to it {cost:?}")); }
    for (iso, low, high) in GUARD { if let Some(x) = of(iso) && !(low..=high).contains(&x.1) { faults.push(format!("C {iso}: {:+.3} is outside {low} to {high}, the range of seeds 1 and 2", x.1)); } }
    for x in &table { if x.4.abs() >= EARLY { faults.push(format!("C {}: {:+.3} in the first half year", x.0, x.4)); } }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_part_that_leaves_takes_its_share_of_the_reserve() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 1, "en");
    e.paranoid = true;
    for _ in 0..4 { e.step_month(&[]); }
    let usa = d.find_country("USA").unwrap();
    let c = e.world.country(usa);
    let region = c.regions.iter().filter(|r| r.id != c.capital).max_by(|a, b| a.pop.total().total_cmp(&b.pop.total())).unwrap();
    let (id, share) = (region.id, region.pop.total() / c.population());
    let before = c.econ.ledger.balance(c.society.insurers.acc.unwrap());
    let n = e.world.countries.len();
    e.execute(Command::new(CountryId(0), Source::Editor, "editor.border", serde_json::json!({"regions": [d.regions[id.i()].id], "state": "Nowe|New", "coin": "keep", "basis": "consent", "army": 0.5, "support": 0.6}))).unwrap();
    e.step_month(&[]);
    assert_eq!(e.world.countries.len(), n + 1);
    let old = e.world.country(usa).society.insurers.clone();
    let new = e.world.countries[n].society.insurers.clone();
    let held = e.world.countries[n].econ.ledger.balance(new.acc.unwrap());
    let left = e.world.country(usa).econ.ledger.balance(old.acc.unwrap());
    println!("reserve {before:.1}: {left:.1} stays, {held:.1} leaves with {:.1}% of the people", 100.0 * share);
    assert!(held > 0.0 && (held / (held + left) - share).abs() < 0.03 && (new.claims / (new.claims + old.claims) - share).abs() < 0.03);
    for _ in 0..3 { e.step_month(&[]); }
    let c = &e.world.countries[n];
    assert!(c.society.insurers.open && (c.econ.ledger.balance(c.society.insurers.acc.unwrap()) - c.society.insurers.balance).abs() < 1e-3);
}
