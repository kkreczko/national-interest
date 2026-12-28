use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn calm() -> &'static Engine { static C: OnceLock<Engine> = OnceLock::new(); C.get_or_init(|| { let mut e = engine(); months(&mut e, 12); e }) }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn enact(e: &mut Engine, who: &str, op: LawOp) { let cause = e.world.cause(Some(id(who)), "cause.law", args! {}, false); ni_core::laws::enact(&mut e.world, &data(), id(who), &[op], cause); }
fn econ<'a>(e: &'a Engine, k: &str) -> &'a Econ { &e.world.country(id(k)).econ }

#[test]
fn every_state_burns_what_its_sectors_use() {
    let e = calm();
    let burnt = |k: &str| econ(e, k).x.burn;
    let all: f64 = e.world.countries.iter().map(|c| c.econ.x.burn.iter().sum::<f64>()).sum::<f64>() / 1000.0;
    println!("world {all:.1} Gt, Poland {:?}, Norway {:?}", burnt("POL"), burnt("NOR"));
    assert!((34.0..43.0).contains(&all));
    assert!(burnt("POL")[0] > 10.0 * burnt("NOR")[0]);
    for c in &e.world.countries { assert!(c.econ.x.burn.iter().all(|v| v.is_finite() && *v >= 0.0), "{}", c.iso3); }
}

#[test]
fn support_turns_the_fleet_and_costs_money() {
    let (a, mut b) = (calm(), engine());
    enact(&mut b, "POL", LawOp::SetPolicy { policy: "support_electric_cars".into(), value: 0.4 });
    months(&mut b, 12);
    let (x, y) = (econ(a, "POL").x.fleet, econ(&b, "POL").x.fleet);
    println!("share of sales {:.3} -> {:.3}, paid {:.1}", x.share, y.share, y.paid[0]);
    assert!(y.goal > x.goal && y.share > x.share && y.paid[0] > 0.0 && x.paid[0] == 0.0);
}
