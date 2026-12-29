use ni_core::prelude::*;
use ni_economy::{state, stat::Stat, upkeep, Economy};
use std::sync::{Arc, OnceLock};

const TREAT: [&str; 6] = ["POL", "BRA", "IND", "ITA", "USA", "ZAF"];

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn stat() -> &'static Stat { static S: OnceLock<Stat> = OnceLock::new(); S.get_or_init(|| Stat::new(&data())) }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn policy(k: &str) -> usize { data().policy(k).i() }

fn cut(w: &mut World, c: CountryId, k: f64) {
    let (infra, share) = (policy("spend_infrastructure"), policy("upkeep_share"));
    let p = &mut w.country_mut(c).policies;
    let (i, s) = (p[infra], p[share]);
    p[infra] = i * (1.0 - s + s * k);
    p[share] = s * k / (1.0 - s + s * k);
}

#[derive(Clone, Copy, Debug, Default)]
struct Seen { freight: f64, dark: f64, failed: f64, dead: f64, paid: f64, backlog: f64, timely: f64, late: f64, haul: f64, cut: f64 }

fn live(w: &mut World, seed: u64, months: u32, each: impl Fn(&mut World)) -> Vec<Seen> {
    let (d, st) = (data(), stat());
    let ids: Vec<CountryId> = TREAT.iter().map(|k| id(k)).collect();
    let mut out = vec![Seen::default(); ids.len()];
    let first = w.date;
    for n in 0..months {
        w.date = first.plus(n as i32 + 1);
        each(w);
        upkeep::month(st, &d, w, &Ctx { data: &d, seed, tick: n as u64 * 4 + 4, systems: &[] });
        for (c, x) in ids.iter().zip(&mut out) {
            let u = &w.country(*c).econ.x.upkeep;
            let c = w.country(*c);
            x.paid += u.paid / 12.0;
            x.timely += u.timely / 12.0;
            x.late += u.late / 12.0;
            x.haul += c.econ.x.dem[st.id.freight] * c.econ.price[st.id.freight] * c.haulage(upkeep_rules(&d)) / u.unit;
            x.cut += c.econ.x.plan_gdp / u.unit * c.darkness(upkeep_rules(&d)) / 12.0;
            for b in u.list.iter().filter(|b| b.date == w.date) { x.failed += 1.0; x.dead += b.dead; }
        }
    }
    for (c, x) in ids.iter().zip(&mut out) {
        let c = w.country_mut(*c);
        state::infrastructure(st, &d, c, false);
        x.freight = c.econ.x.logistics / c.econ.x.logistics0;
        x.dark = c.darkness(upkeep_rules(&d));
        x.backlog = c.backlog(upkeep_rules(&d));
    }
    out
}

fn arm(seed: u64, k: f64, months: u32) -> (World, Vec<Seen>) {
    let mut w = engine().world;
    for c in TREAT { cut(&mut w, id(c), k); }
    let seen = live(&mut w, seed, months, |_| {});
    (w, seen)
}

#[test]
fn works_start_as_the_records_say_and_present_money_holds_them() {
    let d = data();
    let (w, _) = arm(3, 1.0, 0);
    let row = |k: &str| upkeep_start(&d).starts[&d.start.to_string()][k];
    for k in TREAT {
        let c = w.country(id(k));
        assert!((c.asset(ROADS).condition() - row(k)[0]).abs() < 0.02, "{k}: roads {} against {}", c.asset(ROADS).condition(), row(k)[0]);
        assert!(c.regions.iter().all(|r| r.econ.transport == 1.0 && r.econ.power == 1.0), "{k}");
    }
    assert!(w.country(id("USA")).asset(GRID).condition() > w.country(id("IND")).asset(GRID).condition() + 0.2);
    let (after, _) = arm(3, 1.0, 120);
    let moved: Vec<f64> = TREAT.iter().flat_map(|k| (0..5).map(|n| after.country(id(k)).asset(n).condition() - w.country(id(k)).asset(n).condition()).collect::<Vec<_>>()).collect();
    println!("ten years at the present rate: {moved:.3?}");
    assert!(moved.iter().all(|v| v.abs() < 0.05), "{moved:?}");
}

#[test]
fn half_the_upkeep_for_ten_years_makes_freight_dearer_lights_fail_and_works_break() {
    let mut worse = [0.0; 4];
    let mut quiet = [0.0; 4];
    for seed in [1, 2, 3] {
        let (none, half, other) = (arm(seed, 1.0, 120).1, arm(seed, 0.5, 120).1, arm(seed + 10, 1.0, 120).1);
        let sum = |v: &[Seen], f: fn(&Seen) -> f64| v.iter().map(f).sum::<f64>();
        for (i, f) in [(|x: &Seen| x.freight) as fn(&Seen) -> f64, |x| x.dark, |x| x.failed, |x| x.dead].into_iter().enumerate() {
            let (a, b, c) = (sum(&none, f), sum(&half, f), sum(&other, f));
            println!("seed {seed} measure {i}: held {a:.4} halved {b:.4} another draw {c:.4}");
            assert!(b > a, "seed {seed} measure {i}: {b} against {a}");
            worse[i] += b / a - 1.0;
            quiet[i] += c / a - 1.0;
        }
        for (k, (a, b)) in TREAT.iter().zip(none.iter().zip(&half)) { assert!(b.freight > a.freight + 0.01 && b.dark > a.dark, "{k}, seed {seed}: {b:?} against {a:?}"); }
    }
    println!("mean change {:.3?}, between draws {:.3?}", worse.map(|v| v / 3.0), quiet.map(|v| v / 3.0));
    for i in 0..3 { assert!(worse[i] > 3.0 * quiet[i].abs(), "measure {i}: {worse:?} against {quiet:?}"); }
}

#[test]
fn repairs_put_off_cost_more_than_they_saved() {
    for years in [10, 20, 30] {
        let (none, half) = (arm(1, 1.0, years * 12).1, arm(1, 0.5, years * 12).1);
        for (k, (a, b)) in TREAT.iter().zip(none.iter().zip(&half)) {
            let (saved, owed, users) = (a.paid - b.paid, b.backlog - a.backlog, b.haul - a.haul + b.cut - a.cut);
            println!("{k} after {years} years, for each unit saved: {:.2} owed for repairs, {:.2} paid by users (haulage {:.2}, hours without power {:.2}); of the money saved {:.0}% was timely repair and {:.0}% late", owed / saved, users / saved, (b.haul - a.haul) / saved, (b.cut - a.cut) / saved, 100.0 * (a.timely - b.timely) / saved, 100.0 * (a.late - b.late) / saved);
            assert!(years > 10 || saved > 0.0 && owed > saved, "{k}: saved {saved}, owes {owed}");
        }
    }
}

#[test]
fn a_road_past_its_time_costs_several_times_more_and_prevention_pays_best() {
    let r = upkeep_rules(&data());
    let whole = |good: f64, fair: f64| Built { stock: 1.0, good, fair, broken: 0.0, start: 0.0 };
    let mut a = whole(0.0, 1.0);
    let timely = a.backlog(r);
    let mut half = 0;
    for m in 1..=360 { upkeep::turn(r, &mut a, ROADS, 1.0, 0.0, 0.0); if half == 0 && a.poor() > 0.5 { half = m; } }
    println!("a worn road left alone: half of it ruined after {:.1} years, restoring it costs {:.2} times the timely repair", half as f64 / 12.0, a.backlog(r) / timely);
    assert!((3.0..=5.0).contains(&(a.backlog(r) / timely)));
    let late_only = { let mut x = r.clone(); x.timely = 0.0; x };
    let (plan, kept) = upkeep::settle(r, ROADS, 0.015, 0.6);
    let ratio = |cut: &dyn Fn(&mut Built) -> upkeep::Done, years: usize| {
        let (mut a, mut b) = (whole(kept[0], kept[1]), whole(kept[0], kept[1]));
        let mut saved = 0.0;
        for _ in 0..years * 12 {
            let (x, y) = (upkeep::turn(r, &mut a, ROADS, 1.0, plan, 1.0), cut(&mut b));
            saved += x.timely + x.late - y.timely - y.late;
            for z in [&mut a, &mut b] { z.grow(0.015 / 12.0); z.stock = 1.0; }
        }
        (b.backlog(r) - a.backlog(r)) / r.restore / saved
    };
    let show = |cut: &dyn Fn(&mut Built) -> upkeep::Done| [10, 20, 30].map(|y| ratio(cut, y));
    let prevention = show(&|b| upkeep::turn(&late_only, b, ROADS, 1.0, plan * (1.0 - r.timely), 1.0));
    let evenly = show(&|b| upkeep::turn(r, b, ROADS, 1.0, plan, 0.5));
    println!("owed for each unit saved after 10, 20 and 30 years: prevention alone {prevention:.2?}, half of all upkeep {evenly:.2?}");
    assert!((0..3).all(|k| prevention[k] > evenly[k]) && prevention[0] > 1.0);
}

#[test]
fn floods_and_poor_offices_wear_works_down() {
    let d = data();
    let calm = arm(1, 1.0, 24).0;
    let flood = |w: &mut World| { let n = w.region_loc.len(); if w.climate.effects.len() != n { w.climate.effects = vec![Default::default(); n]; } for e in &mut w.climate.effects { e.infra = 0.9; } };
    let mut wet = engine().world;
    live(&mut wet, 1, 24, flood);
    let mut slack = engine().world;
    for c in &mut slack.countries { c.bureaus.staffed = true; c.bureaus.desks[REGIONS].work = 0.5; }
    live(&mut slack, 1, 24, |_| {});
    for k in TREAT {
        let at = |w: &World| w.country(id(k)).asset(ROADS).condition();
        println!("{k}: calm {:.3}, floods {:.3}, half the skill {:.3}", at(&calm), at(&wet), at(&slack));
        assert!(at(&wet) < at(&calm) - 0.05 && at(&slack) < at(&calm) - 0.01);
        assert!(wet.country(id(k)).regions[0].damage == calm.country(id(k)).regions[0].damage);
    }
    assert!(upkeep::ahead(&d, slack.country(id("POL")))[ROADS] < upkeep::ahead(&d, calm.country(id("POL")))[ROADS]);
}

#[test]
fn a_finished_road_joins_the_stock_that_must_be_kept() {
    let (st, d) = (stat(), data());
    let mut w = engine().world;
    let c = w.country_mut(id("POL"));
    let (stock, good, spent) = (c.regions[0].econ.assets[ROADS].stock, c.regions[0].econ.assets[ROADS].good, 0.01 * c.econ.m.gdp);
    upkeep::ends(st, c, 0, ROADS, spent);
    let a = c.regions[0].econ.assets[ROADS];
    assert!(a.stock > stock && a.good > good);
    let bill = c.econ.x.upkeep.bill;
    upkeep::month(st, &d, &mut w, &Ctx { data: &d, seed: 1, tick: 4, systems: &[] });
    assert!(w.country(id("POL")).econ.x.upkeep.bill > bill);
}
