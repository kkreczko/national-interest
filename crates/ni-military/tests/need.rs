use ni_core::prelude::*;
use ni_military::{MilitarySystem, book, need};
use ni_nations::{NationsSystem, Strategist};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let mut e = Engine::new(data(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
        for _ in 0..2 { e.step_month(&[]); }
        e.world.clone()
    })
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn class(n: &need::Need, k: &str) -> f64 { n.bill[need::CLASSES.iter().position(|x| *x == k).unwrap()] }
fn reckon(c: &Country) -> need::Need { need::reckon(c, &data(), &book::book(&data())) }

#[test]
fn the_bill_is_the_goods_at_their_price_and_the_pay() {
    let d = data();
    for c in &world().countries {
        let n = reckon(c);
        let goods: f64 = n.goods.iter().zip(&c.econ.price).map(|(q, p)| q * p).sum();
        let sum = (goods + n.cash) / c.econ.m.fx;
        assert!(n.total().is_finite() && n.bill.iter().all(|x| *x >= 0.0) && n.goods.iter().all(|x| *x >= 0.0), "{}", c.iso3);
        assert!((sum - n.total()).abs() < 1e-6 * sum.max(1.0), "{}: {sum} {}", c.iso3, n.total());
        let lasting: f64 = n.lasting.iter().zip(&c.econ.price).map(|(q, p)| q * p).sum::<f64>() / c.econ.m.fx;
        let kinds: f64 = need::LASTING.iter().map(|k| class(&n, k)).sum();
        assert!((lasting - kinds).abs() < 1e-6 * sum.max(1.0) && n.lasting.iter().zip(&n.goods).all(|(a, b)| a <= b), "{}", c.iso3);
        assert!(c.military.personnel < 1000.0 || n.total() > 0.0, "{} keeps soldiers for nothing", c.iso3);
    }
    for k in need::CLASSES { assert!(d.has_text(&format!("army.need.{k}")), "{k}"); }
}

#[test]
fn fighting_burns_fuel_wears_gear_and_fires_shells() {
    let war = world().country(id("UKR")).clone();
    let mut calm = war.clone();
    for u in &mut calm.forces.units { u.duty = Duty::Garrison; }
    for x in &mut calm.forces.wings { x.war = None; }
    calm.forces.ammo_used = 0.0;
    let mut fired = war.clone();
    fired.forces.ammo_used = 2.0 * war.forces.ammo_used + 10.0;
    let (a, b, f) = (reckon(&war), reckon(&calm), reckon(&fired));
    println!("fuel of the ground forces {:.0} t against {:.0}, upkeep {:.0} against {:.0}, ammunition {:.0} against {:.0}", a.fuel[0], b.fuel[0], class(&a, "upkeep"), class(&b, "upkeep"), class(&f, "ammunition"), class(&a, "ammunition"));
    assert!(a.fuel[0] > 1.5 * b.fuel[0] && class(&a, "upkeep") > 1.2 * class(&b, "upkeep") && class(&a, "pay") > class(&b, "pay"));
    assert!(class(&f, "ammunition") > class(&a, "ammunition"));
}

#[test]
fn lost_gear_and_wounded_men_are_asked_for() {
    let c = world().country(id("POL")).clone();
    let mut hurt = c.clone();
    for u in &mut hurt.forces.units { for g in &mut u.gear { *g *= 0.5; } }
    hurt.forces.stock = [0.0; 8];
    hurt.forces.wounded += 10_000.0;
    hurt.forces.dead += 10_000.0;
    let (a, b) = (reckon(&c), reckon(&hurt));
    assert!(class(&b, "losses") > class(&a, "losses") + 10.0 && class(&b, "care") > class(&a, "care") + 1.0, "{:?} {:?}", a.bill, b.bill);
    assert!(class(&b, "replacement") < class(&a, "replacement"));
}

#[test]
fn a_state_pays_above_its_ceiling_for_what_it_can_lose_and_only_while_it_can_borrow() {
    let d = data();
    let b = book::book(&d);
    let run = |edit: &dyn Fn(&mut World)| { let mut w = world().clone(); edit(&mut w); need::month(&mut w, &d, &b); w };
    let (ukr, policy) = (id("UKR"), d.policy("spend_military"));
    let low = |w: &mut World| w.country_mut(ukr).policies[policy.i()] = 0.02;
    let tight = run(&low);
    let peace = run(&|w| { low(w); for x in &mut w.wars { if x.until.is_none() { x.until = Some(w.date); } } });
    let broke = run(&|w| { low(w); w.country_mut(ukr).econ.x.funding = 0.5; });
    let f = |w: &World| { let f = &w.country(ukr).forces; (f.asked, f.granted, f.stake) };
    println!("war {:?}, peace {:?}, no lender {:?}", f(&tight), f(&peace), f(&broke));
    assert!(f(&tight).2 > 0.005 && f(&tight).1 > f(&broke).1 && f(&tight).1 > f(&peace).1);
    assert!(f(&peace).2 < 1e-9 && f(&broke).2 < 1e-9 && f(&peace).1 < 1.0);
    let s = need::stakes(&tight, &d, ukr);
    assert!(s.iter().any(|x| x.1.lose > 0.0 && x.1.against > 0.0));
}

#[test]
fn a_richer_prize_and_a_stronger_enemy_are_worth_more_effort_until_the_enemy_is_out_of_reach() {
    let s = |worth: f64, against: f64, beside: f64| need::useful(&need::Stake { worth, against, beside, ..Default::default() });
    assert!(s(2000.0, 100.0, 0.0) > s(1000.0, 100.0, 0.0));
    assert!(s(1000.0, 100.0, 50.0) < s(1000.0, 100.0, 0.0));
    assert!(s(1000.0, 250.0, 0.0) > s(1000.0, 50.0, 0.0) && s(1000.0, 1000.0, 0.0) == 0.0);
}

#[test]
fn a_save_from_before_the_reckoning_takes_its_level_from_what_it_has() {
    let d = data();
    let b = book::book(&d);
    let mut w = world().clone();
    let pol = id("POL");
    w.country_mut(pol).forces.level.clear();
    need::month(&mut w, &d, &b);
    let f = &w.country(pol).forces;
    assert!(f.level.len() == 8 && f.level[0] > 0.0 && f.asked > 0.0 && f.order.len() == d.goods.len());
}
