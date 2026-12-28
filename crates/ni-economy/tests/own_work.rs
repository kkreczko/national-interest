use ni_core::prelude::*;
use ni_economy::{Economy, own};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en").save().unwrap()) }
fn engine() -> Engine { let mut e = Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap(); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).unwrap() }
fn people(e: &Engine, iso: &str) -> [f64; 2] { e.world.country(id(iso)).regions.iter().fold([0.0; 2], |a, r| [a[0] + r.econ.own.people[0], a[1] + r.econ.own.people[1]]) }

#[test]
fn a_poor_state_starts_with_people_on_their_own_land_and_a_rich_one_does_not() {
    let e = engine();
    for iso in ["TCD", "COD", "BDI"] {
        let s = own::share(e.world.country(id(iso)));
        println!("{iso}: own farms {:.2}, own trade {:.2}, unemployment {:.3}", s[0], s[1], e.world.country(id(iso)).econ.m.unemployment);
        assert!(s[0] + s[1] > 0.5, "{iso} {s:?}");
    }
    for iso in ["DEU", "USA", "JPN"] {
        let s = own::share(e.world.country(id(iso)));
        println!("{iso}: own farms {:.3}, own trade {:.3}", s[0], s[1]);
        assert!(s[0] + s[1] < 0.2, "{iso} {s:?}");
    }
}

#[test]
fn people_without_a_job_go_to_the_land_and_the_street_and_come_back_when_firms_hire() {
    let lost = |cut: f64| {
        let mut e = engine();
        for p in &mut e.world.country_mut(id("NGA")).econ.plants { p.workers *= 1.0 - cut; p.capacity *= 1.0 - cut; }
        for _ in 0..12 { e.step_month(&[]); }
        people(&e, "NGA")
    };
    let (calm, small, big) = (lost(0.0), lost(0.0), lost(0.25));
    println!("own work after a year, thousands: calm {calm:.0?}, placebo {small:.0?}, a quarter of the plants gone {big:.0?}");
    let (all, same, more) = (calm[0] + calm[1], small[0] + small[1], big[0] + big[1]);
    assert!(more - all > 3.0 * (same - all).abs() && more > all * 1.01);
}

#[test]
fn people_leave_the_land_as_incomes_rise_and_go_back_in_a_slump() {
    let run = |first: f64| {
        let mut e = engine();
        e.world.country_mut(id("IND")).econ.x.own.plate[0] *= first;
        for _ in 0..24 { e.step_month(&[]); }
        people(&e, "IND")
    };
    let (calm, same, rich, slump) = (run(1.0), run(1.0), run(1.0 / 1.5), run(1.5));
    println!("own farms and trades of India after two years, thousands: calm {calm:.0?}, placebo {same:.0?}, incomes half as high again {rich:.0?}, a slump {slump:.0?}");
    let noise = 3.0 * (same[0] - calm[0]).abs();
    assert!(calm[0] - rich[0] > noise && rich[0] < 0.95 * calm[0] && rich[1] > calm[1]);
    assert!(slump[0] - calm[0] > noise && slump[0] > 1.03 * calm[0]);
}

#[test]
fn benefits_keep_people_off_the_street() {
    let run = |benefit: Option<f64>| {
        let mut e = engine();
        let k = data().policy("unemployment_benefit").i();
        let c = e.world.country_mut(id("EGY"));
        if let Some(b) = benefit { c.policies[k] = b; }
        c.econ.x.welfare_cov = 1.0;
        for _ in 0..18 { e.step_month(&[]); }
        people(&e, "EGY")
    };
    let (none, high) = (run(Some(0.0)), run(Some(0.9)));
    println!("own work after 18 months, thousands: no benefit {none:.0?}, high benefit {high:.0?}");
    assert!(none[0] + none[1] > high[0] + high[1]);
}

#[test]
fn the_tax_gap_follows_the_size_of_the_work_outside_the_books() {
    let mut e = engine();
    for _ in 0..3 { e.step_month(&[]); }
    let c = e.world.country_mut(id("IND"));
    let [hired, street] = own::gap(c);
    assert!(hired > 0.0 && street > 0.0);
    c.econ.x.own.year[1] *= 2.0;
    let more = own::gap(c)[1];
    println!("lost through hired people {hired:.0}, through street trade {street:.0}, with twice the trade {more:.0}");
    assert!(more > 1.9 * street);
}

fn after(iso: &str, months: usize, change: &[(&str, f64)]) -> Engine {
    let mut e = engine();
    for (k, v) in change { let i = data().policy(k).i(); e.world.country_mut(id(iso)).policies[i] = *v; }
    for _ in 0..months { e.step_month(&[]); }
    e
}
fn force(e: &Engine, iso: &str) -> f64 { let c = e.world.country(id(iso)); c.econ.x.labor_force / c.regions.iter().map(|r| r.pop.aged(15, 65)).sum::<f64>() }

#[test]
fn without_pensions_older_people_go_on_working() {
    for iso in ["DEU", "POL"] {
        let (now, same, gone) = (force(&after(iso, 36, &[]), iso), force(&after(iso, 36, &[("cannabis_legal", 1.0)]), iso), force(&after(iso, 36, &[("pension_level", 0.0)]), iso));
        println!("{iso}: labour force beside people aged 15-65: usual {now:.4}, placebo {same:.4}, no pensions {gone:.4}");
        assert!(gone - now > 3.0 * (same - now).abs() && gone > now * 1.01);
    }
}

#[test]
fn higher_taxes_on_work_draw_people_out_of_it() {
    for iso in ["DEU", "ESP"] {
        let (now, high) = (force(&after(iso, 36, &[]), iso), force(&after(iso, 36, &[("social_contributions", 0.6)]), iso));
        println!("{iso}: labour force beside people aged 15-65: usual {now:.4}, contributions of 60% {high:.4}");
        assert!(high < now * 0.995);
    }
}

#[test]
fn a_minimum_wage_lifts_the_lowest_pay_and_costs_some_jobs() {
    for iso in ["POL", "USA"] {
        let look = |v: Option<f64>| {
            let e = match v { Some(v) => after(iso, 24, &[("minimum_wage", v)]), None => after(iso, 24, &[]) };
            let c = e.world.country(id(iso));
            let x = &c.econ.x;
            let low = ni_economy::supply::lowest(x);
            let (jobs, few) = c.econ.plants.iter().fold((0.0, 0.0), |a, p| (a.0 + p.workers, a.1 + p.workers * data().industries[p.industry.i()].skills[0]));
            (low / c.econ.m.cpi, jobs, x.wage[2] / low, few, c.econ.m.gini)
        };
        let (none, now, half, high) = (look(Some(0.0)), look(None), look(Some(0.5)), look(Some(0.7)));
        println!("{iso}: lowest pay, jobs in firms, highest pay beside the lowest, low-paid jobs, inequality of households: no floor {none:.4?}, usual {now:.4?}, floor of 50% {half:.4?}, floor of 70% {high:.4?}");
        assert!(none.0 < now.0 && high.0 > now.0 * 1.04);
        assert!(high.1 < now.1);
        assert!(high.2 < half.2 && half.2 < none.2);
        let answer = (high.1 / now.1).ln() * now.1 / now.3 / (high.0 / now.0).ln();
        println!("{iso}: low-paid jobs lost for a rise of their pay by one, in logarithms {answer:.2}");
        assert!((-0.75..0.0).contains(&answer), "{answer}");
    }
}

#[test]
fn the_floor_under_pay_raises_the_mean_of_a_spread_group() {
    let (none, low, high) = (ni_economy::supply::raised(1.0, 0.0, 0.5), ni_economy::supply::raised(1.0, 0.4, 0.5), ni_economy::supply::raised(1.0, 1.0, 0.5));
    println!("no floor {none:.4}, low floor {low:.4}, floor at the mean {high:.4}");
    assert!((none - 1.0).abs() < 1e-9 && low > 1.0 && low < 1.02 && high > 1.15 && high < 1.25);
}
