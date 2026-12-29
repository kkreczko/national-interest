use ni_core::prelude::*;
use std::sync::Arc;
mod held;

const STATES: [&str; 3] = ["POL", "BRA", "JPN"];

type Row = [f64; 9];
type World = (Vec<Vec<Row>>, held::Watch);
const LEVERS: [&str; 2] = ["spend_health", "private_healthcare"];

fn run(d: &Arc<GameData>, seed: u64, law: Option<&str>) -> World {
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    if let Some(text) = law { for iso in STATES {
        let (points, _) = ni_server::programme::enact(&mut e, d.find_country(iso).unwrap(), text).unwrap();
        for p in &points { assert!(p["lost"].as_array().is_none_or(|l| l.is_empty()), "{iso} could not read: {text}: {p}"); }
    } }
    held::play(&mut e, &STATES, &["policy:spend_health", "policy:private_healthcare", "law:institution.health"]);
    let mut watch = held::Watch::new(&e, &STATES, &LEVERS, Some("health"));
    let mut out = vec![];
    for month in 1..=48 {
        let phased = watch.phased(&e);
        held::quiet(&mut e, &STATES);
        e.step_month(&[]);
        watch.look(&e, month, &phased);
        out.push(STATES.iter().map(|iso| {
            let c = e.world.country(d.find_country(iso).unwrap());
            let (x, h) = (&c.society.insurers, &c.society.hospitals);
            if x.open { let held = c.econ.ledger.balance(x.acc.unwrap()); assert!((held - x.balance).abs() < 1e-6 * held.abs().max(1.0) && held >= -1e-9, "{iso}: the reserve is {held}, the insurers report {}", x.balance); }
            let size: [f64; 10] = std::array::from_fn(|g| c.regions.iter().map(|r| r.groups[g].size).sum());
            let mean = |f: &dyn Fn(usize) -> f64| (0..10).map(|g| size[g] * f(g)).sum::<f64>() / size.iter().sum::<f64>();
            [c.society.ills.body.life, if x.open { x.claims / c.econ.m.gdp } else { 0.0 }, x.months(), mean(&|g| 1.0 - h.covered[g]), mean(&|g| (1.0 - h.covered[g]) * (1.0 - h.pays[g])), c.policy(d.policy("spend_health")), h.pool[0] / c.population(), h.lost() / c.population() * 1e5, c.institutions.list["health"].quality]
        }).collect());
    }
    (out, watch)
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

#[test]
fn a_market_for_insurance_harms_over_years_and_not_months() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let all = |seeds: &[u64]| -> Vec<[World; 3]> { std::thread::scope(|s| {
        let runs: Vec<_> = seeds.iter().map(|&seed| { let d = &d; s.spawn(move || [run(d, seed, None), run(d, seed, Some("Increase lobbying transparency.")), run(d, seed, Some("Privatise health care."))]) }).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    }) };
    let mut seeds = vec![9, 10, 11];
    let mut arms = all(&seeds);
    let clean = |arms: &Vec<[World; 3]>, i: usize, k: &str| { let first = arms[i].iter().zip(["untouched", "placebo", "law"]).min_by_key(|(w, _)| w.1.clean(k, 48)).unwrap(); (first.0.1.clean(k, 48), first.0.1.broken.get(k).map_or(String::new(), |b| format!("{} world, {}", first.1, b.1))) };
    let mut found = held::choose(&STATES, &seeds, 24, |i, k| clean(&arms, i, k));
    for extra in [12, 13] { if found.1 { arms.extend(all(&[extra])); seeds.push(extra); found = held::choose(&STATES, &seeds, 24, |i, k| clean(&arms, i, k)); } }
    for (i, seed) in seeds.iter().enumerate() { for (k, iso) in STATES.iter().enumerate() { for m in [2usize, 6, 12, 24, 36, 48] {
        let [a, _, c] = &arms[i];
        let (x, y) = (&a.0[m - 1][k], &c.0[m - 1][k]);
        println!("seed {seed} {iso} month {m}: life {:+.3}, uninsured {:.3}, neither {:.3}, public money {:.4} to {:.4}, doctors {:+.2}%, avoidable {:+.1}, quality {:+.3}", y[0] - x[0], y[3] - x[3], y[4] - x[4], x[5], y[5], 100.0 * (y[6] / x[6] - 1.0), y[7] - x[7], y[8] - x[8]);
    } } }
    let mut faults: Vec<String> = vec![];
    let mut shares = vec![];
    let (mut gaps, mut moved) = (vec![], vec![]);
    for (k, iso) in STATES.iter().enumerate() {
        if found.0[*iso].len() < 3 { println!("{iso}: cannot be measured this way, {} clean seeds of {}", found.0[*iso].len(), seeds.len()); continue; }
        for &(i, month) in &found.0[*iso] {
            let [base, same, with] = &arms[i];
            let life = |v: &World, m: i32| v.0[m as usize - 1][k][0] - base.0[m as usize - 1][k][0];
            let (early, harm, placebo, last) = (life(with, 6) / life(with, month), life(with, month), life(same, month), with.0[month as usize - 1][k]);
            println!("seed {} {iso}: life {:+.3} after half a year, {harm:+.3} after {month} months, share {early:.3}, placebo {placebo:+.3}; claims {:.3} of GDP, reserve {:.1} months", seeds[i], life(with, 6), last[1], last[2]);
            let mut fault = |what: &str| faults.push(format!("seed {} {iso}: {what}", seeds[i]));
            if harm >= placebo { fault("no harm"); }
            gaps.push(harm - placebo);
            moved.push(placebo.abs());
            if early > 0.5 { fault("more than half of the harm came in the first half year"); }
            if last[1] <= 0.005 || last[2] <= 0.5 { fault("insurers without money"); }
            shares.push(early);
        }
    }
    assert!(!shares.is_empty(), "no state could be measured");
    let mean = shares.iter().sum::<f64>() / shares.len() as f64;
    println!("mean share of the harm in the first half year {mean:.3} over {}", shares.len());
    let n = gaps.len() as f64;
    let (gap, noise) = (gaps.iter().sum::<f64>() / n, moved.iter().sum::<f64>() / n);
    let error = (gaps.iter().map(|x| (x - gap).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
    println!("law against placebo {gap:+.3} with an error of {error:.3} over {n} runs; the placebo moves {noise:.3}");
    if gaps.len() < 9 { faults.push(format!("only {n} runs")); }
    if gap.abs() < 3.0 * error { faults.push("the harm is within three errors of zero".into()); }
    if gap.abs() < 3.0 * noise { faults.push("the harm is below three times what the placebo moves".into()); }
    if mean > 0.35 { faults.push(format!("{mean:.2} of the harm comes in the first half year")); }
    assert!(faults.is_empty(), "{faults:?}");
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
