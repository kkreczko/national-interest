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
    let mut c = world().country(id("POL")).clone();
    c.econ.x.arms.orders.clear();
    let mut hurt = c.clone();
    for u in &mut hurt.forces.units { for g in &mut u.gear { *g *= 0.5; } }
    hurt.forces.stock = [0.0; 8];
    hurt.forces.wounded += 10_000.0;
    hurt.forces.dead += 10_000.0;
    let (a, b) = (reckon(&c), reckon(&hurt));
    assert!(class(&b, "losses") > class(&a, "losses") + 10.0 && class(&b, "care") > class(&a, "care") + 1.0, "{:?} {:?}", a.bill, b.bill);
    println!("Poland without orders asks for replacement of {:.1} M USD whole and {:.1} hurt", class(&a, "replacement"), class(&b, "replacement"));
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
    let size = |e: &Engine, c: CountryId| order(e, c).map(|o| (o.params["class"].as_str().unwrap().to_string(), o.params["count"].as_f64().unwrap()));
    let afraid = size(&e, pol).map(|x| { let k = ni_economy::arms::classes(&d).into_iter().find(|k| k.id == x.0).unwrap(); x.1 * k.price });
    println!("Poland {:?} {:?}, Germany {:?} {:?}", t(&e, pol), order(&e, pol).map(|o| o.params), t(&e, deu), order(&e, deu).map(|o| o.params));
    assert!(order(&e, pol).is_some());
    let was = std::mem::replace(&mut e.world.country_mut(pol).policies[spend], 0.01);
    assert!(order(&e, pol).is_none(), "arms ordered without room under the ceiling");
    e.world.country_mut(pol).policies[spend] = was;
    for x in e.world.country_ids().collect::<Vec<_>>() { if x != pol { *e.world.diplomacy.threat_mut(pol, x) = 0.0; } }
    if let Some((class, count)) = size(&e, pol) {
        let (k, worn) = ni_economy::arms::renewal(&d, e.world.country(pol), e.world.date).into_iter().find(|x| x.0.id == class).unwrap();
        println!("afraid of nobody Poland renews {count} {class} of {worn:.1} wearing out, before {afraid:?} M USD");
        assert!(count <= worn && count * k.price < afraid.unwrap(), "arms ordered against nobody beyond what wears out");
    }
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

#[test]
fn an_army_without_an_enemy_replaces_what_wears_out_and_no_more() {
    let d = data();
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(ni_tech::TechSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
    e.step_month(&[]);
    let states = ["USA", "GBR", "FRA", "AUS", "KOR", "DEU"].map(id);
    let ids: Vec<CountryId> = e.world.country_ids().collect();
    for c in states {
        for x in &ids { if *x != c { *e.world.diplomacy.threat_mut(c, *x) = 0.0; } }
        let x = &mut e.world.country_mut(c).econ.x;
        x.funding = 1.0;
        x.arms.orders.clear();
    }
    for c in states {
        let o = e.candidates(c).into_iter().find(|o| o.action == "economy.arms_order").unwrap_or_else(|| panic!("{} lets its forces wear out", e.world.country(c).iso3));
        let worn = ni_economy::arms::renewal(&d, e.world.country(c), e.world.date).into_iter().find(|x| x.0.id == o.params["class"].as_str().unwrap()).unwrap().1;
        println!("{}: {} of {worn:.1} {}", e.world.country(c).iso3, o.params["count"], o.params["class"]);
        assert!(o.params["count"].as_f64().unwrap() <= worn);
        let c = e.world.country(c);
        let kit = ni_economy::arms::establishment(&d, c);
        let (sum, all) = ni_economy::arms::renewal(&d, c, e.world.date).iter().zip(&kit).filter(|x| !x.0.0.id.contains('.')).fold((0.0, 0.0), |a, ((k, n), (_, full, _))| (a.0 + n * k.price, a.1 + full * k.price));
        println!("{}: land kit to renew {:.1}% of the establishment", c.iso3, 100.0 * sum / all);
        assert!(sum < 0.2 * all, "{} renews {sum:.0} of {all:.0} M USD of land kit in one round", c.iso3);
    }
}

#[test]
fn pay_below_the_usual_costs_soldiers_and_is_bought_back_by_a_budget() {
    let d = data();
    let spend = d.policy("spend_military").i();
    let run = |pay: f64, budget: f64, months: usize| {
        let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "en");
        e.world = world().clone();
        let share = budget * e.world.country(id("PRT")).policies[spend];
        e.world.country_mut(id("PRT")).forces.salary = pay;
        (0..months).map(|_| {
            e.world.country_mut(id("PRT")).policies[spend] = share;
            e.step_month(&[]);
            let c = e.world.country(id("PRT"));
            (c.forces.salary, c.forces.reservists, c.military.morale)
        }).collect::<Vec<_>>()
    };
    let (full, short) = (run(1.0, 0.3, 6), run(0.67, 0.3, 6));
    println!("usual pay {full:?}\ntwo thirds {short:?}");
    assert!(short.iter().all(|x| x.0 < 0.68), "a poor budget does not raise pay");
    assert!(short[5].1 > full[5].1 && short[5].2 < full[5].2, "poorly paid men leave and lose heart");
    let rich = run(0.67, 3.0, 24);
    assert!(rich.windows(2).all(|x| x[1].0 >= x[0].0) && rich[11].0 > 0.85 && rich[23].0 > 0.95, "{rich:?}");
    let c = world().country(id("PRT"));
    let mut poor = c.clone();
    poor.forces.salary = 0.67;
    let mut whole = c.clone();
    whole.forces.salary = 1.0;
    assert!(class(&reckon(&poor), "pay") < 0.75 * class(&reckon(&whole), "pay"));
}

#[test]
fn guards_on_record_without_a_defence_budget_are_not_paid_twice() {
    let c = world().country(id("VAT"));
    assert!(c.military.spend0 == 0.0 && c.military.personnel > 50.0, "{}", c.military.personnel);
    assert!(c.forces.extra_cost < 1e-6 * c.econ.m.gdp, "{} of {}", c.forces.extra_cost, c.econ.m.gdp);
}
