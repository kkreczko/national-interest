use ni_core::prelude::*;
use std::sync::Arc;

#[test]
fn a_year_of_the_world_loses_and_finds_nobody() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(d, 4, "en");
    let sum = |e: &Engine, f: fn(&Population) -> f64| e.world.countries.iter().flat_map(|c| &c.regions).map(|r| f(&r.pop)).sum::<f64>();
    let (start, people) = (sum(&e, Population::balance), sum(&e, Population::total));
    let (born, dead) = (sum(&e, |p| p.tally[0]), sum(&e, |p| p.tally[1]));
    let mut worst = 0.0f64;
    for _ in 0..12 {
        e.step_month(&[]);
        worst = worst.max((sum(&e, Population::balance) - start).abs());
    }
    let (born, dead) = (sum(&e, |p| p.tally[0]) - born, sum(&e, |p| p.tally[1]) - dead);
    println!("{people:.3} thousand people at the start, {born:.3} born, {dead:.3} died, {:.3} at the end, {:.6} people unaccounted for", sum(&e, Population::total), worst * 1000.0);
    assert!(born > 0.01 * people && dead > 0.005 * people);
    assert!(worst < 1e-3, "{worst} thousand people vanished or appeared");
}
