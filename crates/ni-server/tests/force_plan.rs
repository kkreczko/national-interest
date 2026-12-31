use ni_core::prelude::*;
use ni_economy::{arms, buildup, stat::Stat};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn world() -> World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| { let mut e = ni_server::new_engine(data(), 1, "en"); e.step_month(&[]); e.world.clone() }).clone()
}
fn goal(w: &World, k: &str) -> buildup::Goal { let d = data(); buildup::goal(&Stat::new(&d), &d, w, id(k)) }
fn fear(w: &mut World, k: &str, x: f64) { for o in w.country_ids().filter(|o| *o != id(k)).collect::<Vec<_>>() { let t = w.diplomacy.threat_mut(id(k), o); *t = t.min(x); } }
fn spend(w: &World, k: &str) -> f64 { w.country(id(k)).policies[data().policy("spend_military").i()] }

#[test]
fn a_state_that_fears_nobody_and_promised_nothing_stays_as_it_is() {
    let mut w = world();
    for k in ["POL", "DEU", "JPN", "IND"] {
        fear(&mut w, k, 0.0);
        w.country_mut(id(k)).blocs.clear();
        let g = goal(&w, k);
        assert!((g.spend - spend(&w, k)).abs() < 1e-9 && g.men <= 1.0 + 1e-9, "{k}: {g:?}");
    }
}

#[test]
fn a_pledge_and_fear_each_make_the_plan_larger() {
    let mut w = world();
    let both = goal(&w, "DEU");
    fear(&mut w, "DEU", 0.0);
    let pledge = goal(&w, "DEU");
    w.country_mut(id("DEU")).blocs.clear();
    let none = goal(&w, "DEU");
    println!("Germany would spend {:.2}% afraid and pledged, {:.2}% pledged, {:.2}% neither", both.spend * 100.0, pledge.spend * 100.0, none.spend * 100.0);
    assert!(both.spend > pledge.spend + 0.001 && pledge.spend > none.spend + 0.001 && both.duty);
}

#[test]
fn debt_people_and_factories_hold_the_plan_back() {
    let w = world();
    let free = goal(&w, "POL");
    let mut poor = w.clone();
    let c = poor.country_mut(id("POL"));
    c.econ.m.debt = 2.0 * c.econ.m.gdp;
    let mut old = w.clone();
    for r in &mut old.country_mut(id("POL")).regions { for b in &mut r.pop.ages[4..8] { for x in b { *x *= 0.05; } } }
    let mut idle = w.clone();
    for c in &mut idle.countries { for p in &mut c.econ.plants { p.capacity *= 0.02; } }
    let (poor, old, idle) = (goal(&poor, "POL"), goal(&old, "POL"), goal(&idle, "POL"));
    println!("free {free:?}\npoor {poor:?}\nold {old:?}\nidle {idle:?}");
    assert!(poor.spend < free.spend - 0.001 && poor.limit == "purse");
    assert!(old.men <= 1.0 && old.men <= free.men);
    assert!(idle.kit < free.kit - 0.05 && idle.spend <= free.spend + 1e-9 && idle.months >= free.months);
}

#[test]
fn the_forces_grow_with_the_money_voted_and_not_with_the_announcement() {
    let d = data();
    let k = d.policy("spend_military").i();
    let run = |paid: bool| {
        let (systems, _) = ni_server::chosen(&["economy", "nations", "military"].map(String::from)).unwrap();
        let mut e = Engine::new(d.clone(), systems, Box::new(Idle), 1, "en");
        e.step_month(&[]);
        let start = e.world.country(id("DEU")).policies[k];
        e.world.country_mut(id("DEU")).politics.capital = 100.0;
        e.execute(Command::new(id("DEU"), Source::Editor, "economy.force_plan", json!({"share": 1.5 * start, "years": 4.0, "kit": 1.5}))).unwrap();
        for m in 1..=30 { if paid { e.world.country_mut(id("DEU")).policies[k] = start * (1.0 + 0.5 * m as f64 / 48.0); } e.step_month(&[]); }
        let c = e.world.country(id("DEU"));
        let full: f64 = arms::establishment(&d, c).iter().map(|(k, full, _)| full * k.price).sum();
        (full, c.forces.units.len(), c.military.personnel, c.forces.plan.clone().unwrap())
    };
    let (word, deed) = (run(false), run(true));
    println!("announced only: kit worth {:.0}, {} brigades, {:.0} soldiers; paid for: {:.0}, {}, {:.0}", word.0, word.1, word.2, deed.0, deed.1, deed.2);
    assert!((word.3.grown - 1.0).abs() < 1e-9 && (word.3.kitted - 1.0).abs() < 1e-9);
    assert!(deed.0 > 1.25 * word.0 && deed.1 >= word.1 && deed.2 > word.2);
}

#[test]
fn a_game_starts_with_orders_already_running() {
    let d = data();
    let e = ni_server::new_engine(d.clone(), 1, "en");
    let w = &e.world;
    let history = d.extra("military/needs.json").unwrap()["orders"]["history"].as_i64().unwrap() as i32;
    let ages = |k: &str| w.country(id(k)).econ.x.arms.orders.iter().map(|o| w.date.months_since(o.placed)).collect::<Vec<_>>();
    for k in ["POL", "DEU", "FRA", "JPN", "IND"] {
        let a = ages(k);
        println!("{k}: months since signing {a:?}");
        assert!(a.len() >= 3 && a.iter().max().unwrap() - a.iter().min().unwrap() >= 12, "{k}: {a:?}");
    }
    for c in &w.countries {
        for o in &c.econ.x.arms.orders {
            let age = w.date.months_since(o.placed);
            assert!((1..=history).contains(&age) && o.handed < o.count && o.handed <= o.ready + 1e-9 && o.ready <= o.count && o.rate.is_finite(), "{}: {} {}", c.iso3, o.class, o.count);
        }
        let mut ids: Vec<u32> = c.econ.x.arms.orders.iter().map(|o| o.id).collect();
        ids.dedup();
        assert!(ids.len() == c.econ.x.arms.orders.len() && ids.iter().all(|i| *i <= c.econ.x.arms.next));
    }
}

#[test]
fn a_book_of_orders_at_the_start_needs_no_enemy() {
    let d = data();
    let mut w = ni_server::new_engine(d.clone(), 1, "en").world.clone();
    for c in &mut w.countries { c.econ.x.arms.orders.clear(); }
    let all: Vec<String> = w.countries.iter().map(|c| c.iso3.clone()).collect();
    for k in &all { fear(&mut w, k, 0.0); }
    arms::running(&Stat::new(&d), &d, &mut w);
    for k in ["USA", "CHN", "GBR", "FRA", "TUR", "AUS"] {
        let ages: Vec<i32> = w.country(id(k)).econ.x.arms.orders.iter().map(|o| w.date.months_since(o.placed)).collect();
        println!("{k} afraid of nobody, months since signing: {ages:?}");
        assert!(ages.len() >= 3 && ages.iter().max().unwrap() - ages.iter().min().unwrap() >= 12, "{k}: {ages:?}");
    }
    for k in ["SAU", "ISR", "COL", "ESP", "CAN", "ARE", "SGP"] { assert!(!w.country(id(k)).econ.x.arms.orders.is_empty(), "{k} has no orders"); }
    let some = w.countries.iter().filter(|c| c.forces.armed).filter(|c| !c.econ.x.arms.orders.is_empty()).count();
    println!("{some} of {} armed states have orders", w.countries.iter().filter(|c| c.forces.armed).count());
}

#[test]
fn a_state_plans_its_forces_after_a_war_from_the_level_of_its_peace_years() {
    let (d, mut w) = (data(), world());
    let (c, st, policy) = (id("UKR"), Stat::new(&d), d.policy("spend_military").i());
    let at_war = spend(&w, "UKR");
    let now = w.date;
    for x in &mut w.wars { x.until = Some(now); }
    w.country_mut(c).econ.x.funding = 1.0;
    let ctx = Ctx { data: &d, seed: 1, tick: 0, systems: &[] };
    assert!(buildup::candidate(&st, &d, &w, c).is_none(), "a plan in the month of the peace");
    ni_nations::guard::month(&mut w, &ctx);
    assert!(w.diplomacy.guards[c.i()].falling && w.diplomacy.guards[c.i()].want < 0.5 * at_war);
    assert!(buildup::candidate(&st, &d, &w, c).is_none(), "a plan from the budget of the war");
    w.country_mut(c).policies[policy] = w.diplomacy.guards[c.i()].want;
    ni_nations::guard::month(&mut w, &ctx);
    assert!(!w.diplomacy.guards[c.i()].falling);
    let plan = buildup::candidate(&st, &d, &w, c);
    println!("war {at_war:.3} peace {:.3} plan {:?}", spend(&w, "UKR"), plan.as_ref().map(|x| &x.params));
    assert!(plan.is_none_or(|x| x.params["share"].as_f64().unwrap() < 0.5 * at_war));
}

#[test]
fn parties_measure_defence_after_a_war_from_the_level_of_its_peace_years() {
    let mut e = ni_server::new_engine(data(), 1, "en");
    let (c, policy) = (id("UKR"), data().policy("spend_military").i());
    e.step_month(&[]);
    let at_war = e.world.country(c).politics.norms[policy];
    let now = e.world.date;
    for x in &mut e.world.wars { x.until = Some(now); }
    for _ in 0..2 { e.step_month(&[]); }
    let (g, norm) = (&e.world.diplomacy.guards[c.i()], e.world.country(c).politics.norms[policy]);
    println!("in the war {at_war:.3}, after it {norm:.3}, wanted {:.3}", g.want);
    assert!(at_war > 0.3 && g.falling && norm < 0.5 * at_war);
}

#[test]
fn a_cut_after_a_war_that_wavers_on_its_way_is_no_decision_to_stop() {
    use ni_core::model::rollout::{RollStep, Rollout};
    let (d, mut w) = (data(), world());
    let (c, policy) = (id("UKR"), d.policy("spend_military").i());
    let from = spend(&w, "UKR");
    let now = w.date;
    for x in &mut w.wars { x.until = Some(now); }
    let ctx = Ctx { data: &d, seed: 1, tick: 0, systems: &[] };
    ni_nations::guard::month(&mut w, &ctx);
    let run = |lawful: bool| {
        let mut w = w.clone();
        if lawful { w.country_mut(c).politics.delivery.list.push(Rollout { steps: vec![RollStep::Policy { policy: "spend_military".into(), from, to: 0.75 * from, set: from, need: 1.0 }], ..Default::default() }); }
        for x in [0.8, 0.803] { w.country_mut(c).policies[policy] = x * from; ni_nations::guard::month(&mut w, &ctx); }
        w.diplomacy.guards[c.i()].falling
    };
    assert!(run(true), "a waver of the spending under a law on the cut ended the way to the peacetime level");
    assert!(!run(false), "a state that raises its spending of its own will is not on the way down");
}

#[test]
fn a_state_without_an_army_has_none_to_enlarge() {
    let d = data();
    let st = Stat::new(&d);
    let mut w = world();
    let frighten = |w: &mut World, k: &str| {
        let c = w.country_mut(id(k));
        c.forces.plan = None;
        c.econ.x.funding = 1.0;
        for o in w.country_ids().filter(|o| *o != id(k)).collect::<Vec<_>>() { *w.diplomacy.threat_mut(id(k), o) = 1.0; }
        buildup::candidate(&st, &d, w, id(k)).is_some()
    };
    for k in ["AND", "VAT", "CRI", "PAN", "MCO", "LIE"] { assert!(!frighten(&mut w, k), "{k}: {:.0} soldiers, {:.3}% of output", w.country(id(k)).military.personnel, 100.0 * spend(&w, k)); }
    let armed: Vec<&str> = ["ESP", "BEL", "NLD", "CHE", "AUT", "IRL", "JPN", "CZE"].into_iter().filter(|k| frighten(&mut w, k)).collect();
    println!("states with an army that plan when they are as afraid: {armed:?}");
    assert!(!armed.is_empty());
}
