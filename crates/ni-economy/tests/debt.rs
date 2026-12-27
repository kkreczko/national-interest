use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::Arc;

#[test]
fn the_growth_of_public_debt_is_the_deficit_and_named_terms() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let watch = ["TUR", "NGA", "JPN", "DEU"].map(|k| d.find_country(k).unwrap());
    let mut before = watch.map(|c| e.world.country(c).econ.x.owing.debt);
    let start = watch.map(|c| { let m = &e.world.country(c).econ.m; (m.spending - m.revenue) / m.gdp });
    let mut sums = [[0.0f64; 3]; 4];
    for month in 1..=120 {
        e.step_month(&[]);
        for (i, c) in watch.iter().enumerate() {
            let k = &e.world.country(*c).econ;
            let (m, y) = (&k.x.owing.month, k.m.gdp.max(1e-9));
            let budget = |v: &[BudgetItem]| v.iter().map(|b| b.month).sum::<f64>();
            assert!((m.debt - (k.x.owing.debt - before[i])).abs() < 1e-9 * y);
            assert!((m.deficit - budget(&k.x.budget.spending) + budget(&k.x.budget.revenue)).abs() < 1e-9 * y);
            if month == 1 { let now = 12.0 * m.deficit / y; println!("{} deficit of the start {:.4}, of the first month {now:.4}", e.world.country(*c).iso3, start[i]); assert!((now - start[i]).abs() < 0.02, "the first month carries no opening balance"); }
            before[i] = k.x.owing.debt;
            if (m.rest / y).abs() > 1e-7 { println!("{} month {month}: {:?}", e.world.country(*c).iso3, m); }
            for (s, v) in sums[i].iter_mut().zip([m.debt, m.rest, m.rest.abs()]) { *s += v / y; }
        }
    }
    for (c, s) in watch.iter().zip(&sums) {
        println!("{} debt grew {:.1} points of output in ten years, unexplained {:.6}, sum of monthly gaps {:.6}", e.world.country(*c).iso3, 100.0 * s[0], 100.0 * s[1], 100.0 * s[2]);
        assert!(s[2] < 1e-5);
    }
}
