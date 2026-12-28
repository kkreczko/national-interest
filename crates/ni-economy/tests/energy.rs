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
fn made(e: &Engine, k: &str, i: &str) -> f64 { econ(e, k).x.output[data().industry(i).i()] }
fn good(k: &str) -> usize { data().good(k).i() }
fn ban(subject: &str) -> LawOp { LawOp::Ban { subject: subject.into(), label: String::new(), on: true, penalty: Default::default(), enforcement: 0.6, months: 0 } }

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

#[test]
fn plants_without_coal_stand_still() {
    let (a, mut b) = (calm(), engine());
    let mut usual = engine();
    enact(&mut b, "POL", ban("coal"));
    let price = |e: &Engine| econ(e, "POL").price[good("electricity")];
    let dear: Vec<f64> = (0..12).map(|_| { months(&mut b, 1); months(&mut usual, 1); price(&b) / price(&usual) }).collect();
    let coal = made(&b, "POL", "power_coal") / made(a, "POL", "power_coal");
    let gas = made(&b, "POL", "power_gas") / made(a, "POL", "power_gas");
    println!("coal power {coal:.2}, gas power {gas:.2}, price of power by month {dear:.2?}");
    assert!(coal < 0.5 && gas > 1.05 && dear.iter().any(|v| *v > 1.1));
}

#[test]
fn missing_power_is_dear_and_stops_factories() {
    let (a, mut b) = (calm(), engine());
    let plants: Vec<IndustryId> = ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| data().industry(k)).collect();
    for p in b.world.country_mut(id("JPN")).econ.plants.iter_mut().filter(|p| plants.contains(&p.industry)) { p.capacity *= 0.5; }
    let g = good("electricity");
    let mut lit = 1.0f64;
    for _ in 0..12 { months(&mut b, 1); lit = lit.min(econ(&b, "JPN").x.fill[g]); }
    let price = econ(&b, "JPN").price[g] / econ(a, "JPN").price[g];
    let steel = made(&b, "JPN", "steelmaking") / made(a, "JPN", "steelmaking");
    println!("least filled {lit:.2}, price {price:.2}, steel {steel:.2}");
    assert!(lit < 0.9 && price > 1.5 && steel < 0.95);
    assert!(b.world.events.iter().any(|x| x.key == "blackout" && x.countries.contains(&id("JPN"))));
}

#[test]
fn missing_power_brings_new_plants() {
    let plants: Vec<IndustryId> = ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| data().industry(k)).collect();
    for who in ["JPN", "EGY", "PAK"] {
        let mut b = engine();
        for p in b.world.country_mut(id(who)).econ.plants.iter_mut().filter(|p| plants.contains(&p.industry)) { p.capacity *= 0.5; }
        let mut gap = vec![];
        for _ in 0..12 { months(&mut b, 3); gap.push(econ(&b, who).x.short[good("electricity")].max(0.0)); }
        let worst = gap.iter().copied().fold(0.0, f64::max);
        println!("{who}: missing {gap:.3?}");
        assert!(worst > 0.05 && gap[11] < 0.5 * worst, "{who}: {gap:?}");
    }
}
