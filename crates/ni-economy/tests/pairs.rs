use ni_core::{engine::{Engine, Idle}, prelude::*};
use ni_economy::{calib::gwh_gas, customs::customs, stat::Stat, trade};
use std::sync::Arc;

const STARTS: [i32; 5] = [2000, 2008, 2014, 2022, 2027];
const ASTRAY: f64 = 0.2;
const STRANGE: f64 = 0.02;
const BAND: [f64; 2] = [0.75, 1.3];

fn open(start: i32) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 1, "en");
    (d, e)
}

fn astray(start: i32) -> f64 {
    let (d, e) = open(start);
    let (book, n) = (customs(&d), d.countries.len());
    let (mut game, mut record) = (vec![0.0; n * n], vec![0.0; n * n]);
    for g in (0..d.goods.len()).filter(|g| d.goods[*g].id != "electricity") {
        let Some(flow) = &book.goods[g] else { continue };
        for c in &e.world.countries {
            let i = c.id.i();
            for ((s, _), q) in e.world.trade.shares[i][g].iter().zip(&e.world.trade.plan[i][g]) { let x = &e.world.country(*s).econ; game[i * n + s.i()] += f64::from(*q) * x.x.pd[g] / x.m.fx; }
            if flow.group == g { for (s, q) in &flow.from[i] { record[i * n + s] += flow.bought[i] * q; } }
        }
    }
    let (a, b): (f64, f64) = (game.iter().sum(), record.iter().sum());
    let off = 0.5 * game.iter().zip(&record).map(|(x, y)| (x / a - y / b).abs()).sum::<f64>();
    println!("{start}: {off:.3} of trade in goods on another pair than on record");
    off
}

#[test]
fn goods_start_between_the_states_the_customs_record_names() {
    let off: Vec<f64> = STARTS.into_iter().map(astray).collect();
    assert!(off.iter().all(|v| *v < ASTRAY), "{off:?}");
}

#[test]
fn gas_starts_from_the_sellers_on_record_by_the_way_on_record() {
    let (d, e) = open(2027);
    let (st, book, w) = (Stat::new(&d), customs(&d), &e.world);
    let g = st.id.gas;
    let flow = book.goods[g].as_ref().unwrap();
    for c in w.countries.iter().filter(|c| !flow.from[c.id.i()].is_empty() && flow.open[c.id.i()] <= 0.0) {
        let strange: f64 = w.trade.shares[c.id.i()][g].iter().filter(|(s, _)| !flow.from[c.id.i()].iter().any(|v| v.0 == s.i())).map(|v| f64::from(v.1)).sum();
        assert!(strange < STRANGE, "{} starts with {strange:.3} of its gas from states its record does not name", c.iso3);
    }
    let pol = d.find_country("POL").unwrap();
    let mut ways = [0.0; 2];
    for ((s, _), q) in w.trade.shares[pol.i()][g].iter().zip(&w.trade.plan[pol.i()][g]) {
        let (heat, ship) = (f64::from(*q) * WEEKS_PER_YEAR * gwh_gas(&d) / 1e3, trade::way(&st, w, *s, pol, g).lng);
        ways[0] += heat * (1.0 - ship);
        ways[1] += heat * ship;
        println!("POL from {} {heat:.1} TWh a year, {ship:.2} of it by ship", w.country(*s).iso3);
    }
    for (way, heat) in ways.into_iter().enumerate() {
        let record: f64 = book.gas[way][pol.i()].iter().map(|v| v.1).sum();
        println!("{} {heat:.1}, on record {record:.1}", ["by pipe", "by ship"][way]);
        assert!(heat > BAND[0] * record && heat < BAND[1] * record, "{way}: {heat:.1} against {record:.1}");
    }
}
