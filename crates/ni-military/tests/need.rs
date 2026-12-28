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
fn reckon(c: &Country) -> need::Need { need::reckon(c, &data(), &book::book(&data()), world().date, book::fights(world(), c.id).next().is_some()) }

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
    let s = need::stakes(&tight, &d, &b, ukr);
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

#[test]
fn a_state_orders_arms_against_a_stronger_neighbour_and_not_because_it_has_the_money() {
    let d = data();
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(ni_tech::TechSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
    e.step_month(&[]);
    let (pol, deu, spend) = (id("POL"), id("DEU"), d.policy("spend_military").i());
    for c in [pol, deu] { let x = &mut e.world.country_mut(c).econ.x; x.funding = 1.0; x.arms.orders.clear(); }
    let order = |e: &Engine, c: CountryId| e.candidates(c).into_iter().find(|o| o.action == "economy.arms_order");
    let t = |e: &Engine, c: CountryId| { let t = ni_economy::arms::threat(&e.world, &data(), c); (t.fear, t.short()) };
    println!("Poland {:?} {:?}, Germany {:?} {:?}", t(&e, pol), order(&e, pol).map(|o| o.params), t(&e, deu), order(&e, deu).map(|o| o.params));
    assert!(order(&e, pol).is_some());
    let was = std::mem::replace(&mut e.world.country_mut(pol).policies[spend], 0.01);
    assert!(order(&e, pol).is_none(), "arms ordered without room under the ceiling");
    e.world.country_mut(pol).policies[spend] = was;
    for x in e.world.country_ids().collect::<Vec<_>>() { if x != pol { *e.world.diplomacy.threat_mut(pol, x) = 0.0; } }
    assert!(order(&e, pol).is_none(), "arms ordered against nobody");
}

#[test]
fn allies_cover_the_enemy_and_not_the_ranks_a_state_has_let_run_down() {
    let d = data();
    let deu = id("DEU");
    let mut w = world().clone();
    let t = ni_economy::arms::threat(&w, &d, deu);
    println!("Germany has {:.0}, its ranks filled {:.0}, its neighbours in the pact {:.0}, the enemy {:.0}; it lacks {:.0} M USD", t.mine, t.duty, t.beside, t.against, t.unfilled);
    assert!(t.against - t.beside < t.mine, "the pact does not cover Germany");
    assert!(t.short() > 0.0 && (t.lacking(w.country(deu).military.equipment) - t.unfilled).abs() < 1e-9);
    let year = w.date.year() as f64 + 50.0;
    let f = &mut w.country_mut(deu).forces;
    let level = f.level.clone();
    for u in &mut f.units { for i in 0..8 { u.gear[i] = u.need[i] * level[i]; u.year[i] = year; } }
    for x in &mut f.wings { x.planes = x.full; x.year = year; }
    for x in &mut f.fleets { x.ships = x.full; x.year = year; }
    let t = ni_economy::arms::threat(&w, &d, deu);
    assert!(t.short() < 1e-9 && t.lacking(w.country(deu).military.equipment) < 1e-6, "{} {}", t.short(), t.unfilled);
    let pacts = |k: &Treaty| !(k.members.contains(&deu) && matches!(k.kind, TreatyKind::Alliance | TreatyKind::DefensePact));
    let foe = t.foe.unwrap();
    w.country_mut(foe).military.projection = 1.0;
    let near = ni_economy::arms::threat(&w, &d, deu).short();
    w.diplomacy.treaties.retain(pacts);
    let alone = ni_economy::arms::threat(&w, &d, deu).short();
    assert!(alone > near + 0.1, "without its pact Germany is short by {alone:.2}, with it by {near:.2}");
}

#[test]
fn a_contract_of_several_years_is_weighed_by_its_year() {
    let d = data();
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(ni_tech::TechSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
    e.step_month(&[]);
    let pol = id("POL");
    e.world.country_mut(pol).politics.capital = 100.0;
    let y = e.world.country(pol).econ.m.gdp;
    let offer = |count: i32| Candidate { action: "economy.arms_order".into(), params: json!({"class": "tanks", "count": count}), key: "option.arms_order".into(), args: args! {}, value: [("security".to_string(), 3.0)].into_iter().collect() };
    let look = |count: i32| { let o = offer(count); let p = e.preview(&Command::new(pol, Source::Algorithm, &o.action, o.params.clone())).unwrap(); (p.cost.money / y, p.effects["yearly_cost"] / y, Strategist.choose(&e.world, &e.ctx(), pol, vec![o]).len()) };
    let whole = (1..200).map(|k| k * 20).map(|k| (k, look(k))).find(|x| x.1.0 > 0.004).unwrap();
    let year = (1..200).map(|k| k * 200).map(|k| (k, look(k))).find(|x| x.1.1 > 0.004);
    println!("tanks, whole cost, cost of a year, taken: {whole:?}; {year:?}");
    assert!(whole.1.1 < 0.004 && whole.1.2 == 1);
    if let Some(x) = year { assert_eq!(x.1.2, 0); }
}

#[test]
fn the_front_the_dead_and_the_drafted_are_paid_differently() {
    let (d, b) = (data(), book::book(&data()));
    let rus = world().country(id("RUS")).clone();
    let mut home = rus.clone();
    for u in &mut home.forces.units { u.duty = Duty::Garrison; }
    let mut dead = rus.clone();
    dead.forces.dead += 1000.0;
    let wage = rus.econ.m.wage / 1e6 / rus.econ.m.fx;
    let lump = class(&reckon(&dead), "care") - class(&reckon(&rus), "care");
    assert!(class(&reckon(&rus), "pay") > class(&reckon(&home), "pay"));
    assert!(lump > 100.0 * 1000.0 * wage, "a thousand dead cost {lump} M USD");
    let policy = d.policy("conscription").i();
    let mut free = world().country(id("EGY")).clone();
    let drafted = need::conscripts(&free, &d, &b);
    let before = class(&reckon(&free), "pay");
    free.policies[policy] = 0.0;
    assert!(drafted > 0.5 && need::conscripts(&free, &d, &b) == 0.0 && class(&reckon(&free), "pay") > 1.5 * before);
}

#[test]
fn a_state_behind_in_technology_replaces_its_tanks_with_cheaper_ones() {
    let old = world().country(id("PAK")).clone();
    let mut new = old.clone();
    for k in ["land", "missiles", "air", "naval"] { *new.tech.level.entry(k.into()).or_insert(2000.0) += 15.0; }
    let (a, b) = (class(&reckon(&old), "replacement"), class(&reckon(&new), "replacement"));
    assert!(a > 0.0 && b > 1.1 * a, "{a} {b}");
}

fn line(w: &World, c: CountryId) -> f64 { w.country(c).econ.x.budget.spending.iter().find(|i| i.key == "military").map_or(0.0, |i| i.month) / w.country(c).econ.m.fx }

#[test]
fn an_army_called_up_costs_the_treasury_what_it_eats_and_is_paid() {
    let pol = id("POL");
    let run = |call: bool| {
        let mut e = Engine::new(data(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
        e.step_month(&[]);
        e.world.country_mut(pol).controller = Controller::Player { player: 0 };
        if call { e.execute(Command::new(pol, Source::Editor, "nations.mobilize", json!({"level": "full"}))).unwrap(); }
        for _ in 0..9 { e.step_month(&[]); }
        let c = e.world.country(pol);
        (line(&e.world, pol), c.forces.asked, c.military.personnel, c.econ.m.debt / c.econ.m.gdp, c.econ.ledger.check())
    };
    let (calm, full) = (run(false), run(true));
    println!("military line, need, men, debt: {calm:?} then {full:?}");
    assert!(calm.4.is_ok() && full.4.is_ok());
    let (paid, asked) = (full.0 - calm.0, full.1 - calm.1);
    assert!(full.2 > 1.4 * calm.2 && paid > 0.4 * asked && paid < 1.6 * asked && full.3 > calm.3, "{paid:.0} paid for {asked:.0}");
}

#[test]
fn arms_that_were_not_bought_are_not_delivered() {
    let mut c = world().country(id("POL")).clone();
    let (d, b) = (data(), book::book(&data()));
    let whole = ni_military::upkeep::deliveries(&c, &d, &b);
    for o in c.econ.x.army.orders() { o.got.fill(0.0); }
    let none = ni_military::upkeep::deliveries(&c, &d, &b);
    println!("{whole:?} then {none:?}");
    assert!(whole.1 > 0.0 && whole.0.iter().sum::<f64>() > 0.0 && none.1 == 0.0 && none.0.iter().all(|x| *x == 0.0));
}
