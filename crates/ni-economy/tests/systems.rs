use ni_core::prelude::*;
use ni_economy::{act, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn calm() -> &'static (Vec<Vec<u8>>, Vec<f64>) {
    static C: OnceLock<(Vec<Vec<u8>>, Vec<f64>)> = OnceLock::new();
    C.get_or_init(|| {
        let (mut e, mut snaps, mut sold) = (engine(), vec![], vec![]);
        for n in 1..=18 {
            months(&mut e, 1);
            sold.push(sent(&e));
            snaps.push(if [3, 4, 6, 13, 18].contains(&n) { e.save().unwrap() } else { vec![] });
        }
        (snaps, sold)
    })
}
fn calm_after(n: usize) -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), &calm().0[n - 1]).unwrap() }
fn sent(e: &Engine) -> f64 { (e.world.trade.flow[id("KOR").i()][id("POL").i()] + e.world.trade.flow[id("POL").i()][id("KOR").i()]) as f64 }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn run(e: &mut Engine, who: &str, action: &str, p: Value) -> Result<Outcome, String> { e.world.country_mut(id(who)).politics.capital = 100.0; e.execute(Command::new(id(who), Source::Player, action, p)) }
fn econ<'a>(e: &'a Engine, k: &str) -> &'a Econ { &e.world.country(id(k)).econ }
fn made(e: &Engine, k: &str, i: &str) -> f64 { econ(e, k).x.output[data().industry(i).i()] }
fn price(e: &Engine, k: &str, g: &str) -> f64 { econ(e, k).x.pd[data().good(g).i()] / econ(e, k).m.cpi }
fn real(e: &Engine, k: &str) -> f64 { econ(e, k).x.gdp_real_months.last().copied().unwrap() }

#[test]
fn better_technology_makes_more_for_less() {
    let (a, mut b) = (calm_after(18), engine());
    let up = |c: &mut Country, k: &str, v: f64| { c.tech.effects.insert(k.into(), v); };
    let c = b.world.country_mut(id("POL"));
    up(c, "industry.steelmaking", 1.3);
    up(c, "agri.yield", 1.25);
    up(c, "energy.efficiency", 1.25);
    months(&mut b, 18);
    let steel = price(&b, "POL", "steel") / price(&a, "POL", "steel");
    let skill = |e: &Engine, i: &str| { let n = data().industry(i); let v: Vec<f64> = econ(e, "POL").plants.iter().filter(|p| p.industry == n).map(|p| p.tfp).collect(); v.iter().sum::<f64>() / v.len() as f64 };
    let gain = skill(&b, "steelmaking") / skill(&a, "steelmaking");
    let cost = |e: &Engine, i: &str| econ(e, "POL").x.cost[data().industry(i).i()] / econ(e, "POL").m.cpi;
    let bread = cost(&b, "grain_farming") / cost(&a, "grain_farming");
    let power = |e: &Engine| econ(e, "POL").x.dem[data().good("electricity").i()] / real(e, "POL");
    println!("steel: productivity {gain:.3} price {steel:.3}, grain cost {bread:.3}, power per GDP {:.3}", power(&b) / power(&a));
    assert!(gain > 1.05 && steel < 1.0 && bread < 0.99 && power(&b) < 0.985 * power(&a));
}

#[test]
fn neutral_technology_changes_nothing() {
    let (a, mut b) = (calm_after(3), engine());
    for c in &mut b.world.countries { for i in &data().industries { c.tech.effects.insert(format!("industry.{}", i.id), 1.0); } for k in ["energy.efficiency", "agri.yield", "transport.cost", "energy.nuclear", "energy.renewable", "energy.emissions"] { c.tech.effects.insert(k.into(), 1.0); } }
    months(&mut b, 3);
    for (x, y) in a.world.countries.iter().zip(&b.world.countries) { assert_eq!((x.econ.m.gdp_real, x.econ.m.cpi, x.econ.m.fx), (y.econ.m.gdp_real, y.econ.m.cpi, y.econ.m.fx), "{}", x.iso3); }
}

#[test]
fn poor_countries_catch_up_and_closed_ones_do_not() {
    let mut e = engine();
    months(&mut e, 2);
    let pull = |k: &str| econ(&e, k).x.chase.catchup;
    println!("catching up: {}", ["VNM", "IND", "CHN", "POL", "PRK", "DEU", "USA", "COD"].map(|k| format!("{k} {:.2}", pull(k) * 100.0)).join(" "));
    assert!(pull("VNM") > pull("POL") && pull("POL") > pull("DEU") && pull("USA") < 0.004 && pull("PRK") < 0.5 * pull("VNM"));
}

#[test]
fn arms_orders_take_time_and_reach_the_depot() {
    let mut e = engine();
    run(&mut e, "POL", "economy.arms_order", json!({"class": "guns", "count": 40})).unwrap();
    run(&mut e, "POL", "economy.arms_order", json!({"class": "tanks", "count": 60, "seller": "KOR", "offset": 0.2, "licence": true})).unwrap();
    let (mut early, mut trade, mut plain) = (0.0, 0.0, 0.0);
    let mut got = std::collections::BTreeMap::<String, f64>::new();
    for n in 0..60 {
        months(&mut e, 1);
        if n < 12 { trade += sent(&e); plain += calm().1[n]; }
        for (k, v) in e.world.country_mut(id("POL")).econ.x.collect_arms() { *got.entry(k).or_default() += v; }
        if n == 2 { early = got.values().sum(); }
        if econ(&e, "POL").x.arms.orders.iter().all(|o| o.state == OrderState::Done) { break; }
    }
    let paid: Vec<f64> = econ(&e, "POL").x.arms.orders.iter().map(|o| o.paid).collect();
    println!("delivered {got:?}, paid {paid:?}, trade with Korea {plain:.1} -> {trade:.1}, state {:?}", econ(&e, "POL").x.arms.orders.iter().map(|o| (o.ready, o.handed, o.months, o.state)).collect::<Vec<_>>());
    assert_eq!(early, 0.0);
    assert!(got["guns"] == 40.0 && got["tanks"] == 60.0 && paid.iter().all(|p| *p > 0.0) && trade > plain);
    assert!(econ(&e, "POL").x.arms.licences.contains(&"tanks".to_string()));
}

#[test]
fn an_embargo_stops_foreign_arms() {
    let mut e = engine();
    run(&mut e, "POL", "economy.arms_order", json!({"class": "tanks", "count": 200, "seller": "KOR"})).unwrap();
    months(&mut e, 4);
    let before = econ(&e, "POL").x.arms.orders[0].ready;
    let c = id("KOR");
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &data(), c, &[LawOp::Embargo { country: "POL".into(), good: None, on: true }], cause);
    months(&mut e, 3);
    let o = &econ(&e, "POL").x.arms.orders[0];
    println!("before the embargo {before:.1}, after {:.1}, {:?}", o.ready, o.state);
    assert!(o.state == OrderState::Blocked && o.ready < before + 0.2 * o.count);
}

#[test]
fn war_economy_trades_cars_for_guns() {
    let (a, mut b) = (calm_after(18), engine());
    run(&mut b, "DEU", "economy.war_economy", json!({"level": 0.8})).unwrap();
    months(&mut b, 18);
    let room = |e: &Engine, i: &str| econ(e, "DEU").plants.iter().filter(|p| p.industry == data().industry(i)).map(|p| p.capacity).sum::<f64>();
    let (cars, guns) = (room(&b, "car_ind") / room(&a, "car_ind"), room(&b, "arms_ind") / room(&a, "arms_ind"));
    println!("capacity: cars {cars:.2}, arms {guns:.2}");
    assert!(cars < 0.8 && guns > 2.0 && made(&b, "DEU", "car_ind") < 0.9 * made(&a, "DEU", "car_ind"));
    run(&mut b, "DEU", "economy.war_economy", json!({"level": 0.0})).unwrap();
    months(&mut b, 18);
    assert!(econ(&b, "DEU").x.arms.shift == 0.0);
}

#[test]
fn a_blockaded_island_runs_out_of_fuel() {
    let (a, mut b) = (calm_after(6), engine());
    let me = id("TWN");
    let regions = b.world.network.regions;
    let loc = b.world.region_loc.clone();
    let mine = |v: u16| v < regions && loc[v as usize].0 == me;
    for x in b.world.network.edges.iter_mut().filter(|x| x.mode == Mode::Sea && (mine(x.a) || mine(x.b))) { x.closed = true; }
    months(&mut b, 6);
    let oil = data().good("crude_oil").i();
    let (ia, ib) = (econ(&a, "TWN").imports[oil], econ(&b, "TWN").imports[oil]);
    let all = |e: &Engine| econ(e, "TWN").m.imports;
    println!("oil imports {ia:.1} -> {ib:.1}, imports {:.0} -> {:.0}, GDP {:.3}, prices {:.3}", all(&a), all(&b), real(&b, "TWN") / real(&a, "TWN"), econ(&b, "TWN").m.cpi / econ(&a, "TWN").m.cpi);
    assert!(ib < 0.1 * ia && real(&b, "TWN") < 0.8 * real(&a, "TWN") && econ(&b, "TWN").m.cpi > 1.05 * econ(&a, "TWN").m.cpi);
}

#[test]
fn a_broken_grid_cuts_output_until_repaired() {
    let (a, later, mut b) = (calm_after(4), calm_after(13), engine());
    months(&mut b, 1);
    let me = id("UKR");
    let regions = b.world.network.regions;
    let loc = b.world.region_loc.clone();
    let mine = |v: u16| v < regions && loc[v as usize].0 == me;
    let set = |e: &mut Engine, v: f64| for x in e.world.network.edges.iter_mut().filter(|x| x.mode == Mode::Power && (mine(x.a) || mine(x.b))) { x.damage = v; };
    set(&mut b, 0.9);
    months(&mut b, 3);
    let dark = real(&b, "UKR") / real(&a, "UKR");
    set(&mut b, 0.0);
    months(&mut b, 9);
    let light = real(&b, "UKR") / real(&later, "UKR");
    println!("GDP without the grid {dark:.3}, after repair {light:.3}");
    assert!(dark < 0.95 && light > dark + 0.02);
}

#[test]
fn an_occupier_takes_part_of_the_output() {
    let mut e = engine();
    let (me, foe) = (id("UKR"), id("RUS"));
    let r = e.world.country(me).regions.iter().position(|r| r.occupied_by.is_none()).unwrap();
    let region = e.world.country(me).regions[r].id;
    e.world.country_mut(me).regions[r].occupied_by = Some(foe);
    e.world.warfare.occupations.push(ni_core::model::forces::Occupation { region, by: foe, rule: ni_core::model::forces::Grip::Harsh, ..Default::default() });
    months(&mut e, 3);
    println!("taken {:.1}, lost {:.1}", econ(&e, "RUS").x.spoils[0], econ(&e, "UKR").x.spoils[1]);
    assert!(econ(&e, "RUS").x.spoils[0] > 0.0 && econ(&e, "UKR").x.spoils[1] > 0.0);
    for c in &e.world.countries { c.econ.ledger.check().unwrap(); }
}

#[test]
fn people_of_a_freed_region_buy_food_from_the_first_week() {
    let mut e = engine();
    let (me, foe) = (id("UKR"), id("RUS"));
    let r = e.world.country(me).regions.iter().position(|r| r.occupied_by.is_none()).unwrap();
    let region = e.world.country(me).regions[r].id;
    e.world.country_mut(me).regions[r].occupied_by = Some(foe);
    e.world.warfare.occupations.push(ni_core::model::forces::Occupation { region, by: foe, rule: ni_core::model::forces::Grip::Mild, ..Default::default() });
    months(&mut e, 3);
    let plate = |e: &Engine| { let r = &e.world.country(me).regions[r]; r.econ.fed.iter().zip(&r.groups).map(|(f, g)| f * g.size).sum::<f64>() / r.groups.iter().map(|g| g.size).sum::<f64>() };
    let under = plate(&e);
    e.world.country_mut(me).regions[r].occupied_by = None;
    e.world.warfare.occupations.clear();
    let mut spent = vec![];
    while !e.step(&[]) { if e.world.week > spent.len() as u32 { spent.push(e.world.country(me).regions[r].econ.spent.iter().sum::<f64>()); } }
    println!("calories {under:.0} under the occupier, {:.0} a month after; spent by the week {spent:.1?}", plate(&e));
    assert!(spent.len() == 4 && spent[0] > 0.0 && spent.windows(2).all(|w| w[1] > w[0]), "{spent:?}");
    assert!(plate(&e) > under * 0.85f64.powi(4), "as if the shops had stayed shut for a month");
}

#[test]
fn official_credit_is_repaid_with_interest_and_survives_default() {
    let mut e = engine();
    let y = econ(&e, "EGY").m.gdp / econ(&e, "EGY").m.fx;
    let debt = econ(&e, "EGY").m.debt / econ(&e, "EGY").m.gdp;
    let quick = Terms { rate: 0.05, grace: 2, months: 12, senior: true };
    let got = e.world.lend(id("EGY"), 0.02 * y, &[(id("USA"), 1.0)], Lender::Fund, 5, quick, None);
    let bank = e.world.lend(id("EGY"), 0.02 * y, &[(id("CHN"), 1.0)], Lender::State, 6, Terms::state(), None);
    months(&mut e, 1);
    assert!(econ(&e, "EGY").m.debt / econ(&e, "EGY").m.gdp > debt + 0.03);
    months(&mut e, 8);
    let half = e.world.owed_on(id("EGY"), Lender::Fund, 5);
    ni_economy::credit::restructure(&mut e.world.country_mut(id("EGY")).econ.x, 0.5);
    println!("borrowed {got:.0} and {bank:.0}, after 9 months {half:.0}, after restructuring {:.0}", e.world.owed_on(id("EGY"), Lender::State, 6));
    assert!(half < 0.7 * got && e.world.owed_on(id("EGY"), Lender::Fund, 5) == half && e.world.owed_on(id("EGY"), Lender::State, 6) < 0.6 * bank);
    months(&mut e, 8);
    assert!(e.world.owed_on(id("EGY"), Lender::Fund, 5) < 0.05 * got);
    for c in &e.world.countries { c.econ.ledger.check().unwrap(); }
}

#[test]
fn lockdown_hits_contact_services_and_the_shield_saves_jobs() {
    let (a, mut b, mut s) = (calm_after(6), engine(), engine());
    for e in [&mut b, &mut s] { e.world.country_mut(id("ITA")).econ.x.curb = Curb::lockdown(0.65, 0.04, 1.0); }
    months(&mut b, 1);
    months(&mut s, 1);
    run(&mut s, "ITA", "economy.crisis_shield", json!({"furlough": 0.7, "grants": 0.3})).unwrap();
    months(&mut b, 5);
    months(&mut s, 5);
    let fall = |e: &Engine, i: &str| made(e, "ITA", i) / made(&a, "ITA", i) - 1.0;
    let jobs = |e: &Engine| econ(e, "ITA").m.unemployment * 100.0;
    let gap = |e: &Engine| (econ(e, "ITA").m.revenue - econ(e, "ITA").m.spending) / econ(e, "ITA").m.gdp * 100.0;
    println!("hotels {:.2}, steel {:.2}, GDP {:.3}, unemployment {:.1} / {:.1} / with shield {:.1}, balance {:.1} / {:.1}", fall(&b, "hospitality_ind"), fall(&b, "steelmaking"), real(&b, "ITA") / real(&a, "ITA"), jobs(&a), jobs(&b), jobs(&s), gap(&b), gap(&s));
    assert!(fall(&b, "hospitality_ind") < fall(&b, "steelmaking") - 0.1 && real(&b, "ITA") < 0.95 * real(&a, "ITA") && jobs(&s) < jobs(&b) && gap(&s) < gap(&b));
}

#[test]
fn a_lockdown_leaves_the_food_shops_open_and_broken_shops_starve() {
    let (mut calm, mut shut, mut broken) = (engine(), engine(), engine());
    let shops = data().industry("retail_ind");
    let plate = |e: &Engine, iso: &str| { let c = e.world.country(id(iso)); let (a, n) = c.regions.iter().flat_map(|r| (0..10).map(move |k| (r.econ.fed[k] * r.groups[k].size, r.groups[k].size))).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1)); a / n };
    let sold = |e: &Engine, iso: &str, g: &str| { let c = e.world.country(id(iso)); let g = data().good(g).i(); c.econ.x.book.used[g] };
    for iso in ["CAN", "TWN"] { for p in broken.world.country_mut(id(iso)).econ.plants.iter_mut().filter(|p| p.industry == shops) { p.capacity *= 0.4; } }
    for _ in 0..4 {
        for iso in ["CAN", "TWN"] { shut.world.country_mut(id(iso)).econ.x.curb = Curb::lockdown(0.5, 0.0, 0.0); }
        for e in [&mut calm, &mut shut, &mut broken] { months(e, 1); }
    }
    for iso in ["CAN", "TWN"] {
        let fill = |e: &Engine| econ(e, iso).x.fill[data().good("retail").i()];
        let food = |e: &Engine| plate(e, iso) / plate(&calm, iso);
        let clothes = |e: &Engine| sold(e, iso, "clothing") / sold(&calm, iso, "clothing");
        println!("{iso}: shops {:.2} in a lockdown and {:.2} broken, food {:.3} and {:.3} of the calm world, clothing {:.2} and {:.2}", fill(&shut), fill(&broken), food(&shut), food(&broken), clothes(&shut), clothes(&broken));
        assert!(food(&shut) > 0.95 && clothes(&shut) < 0.7);
        assert!(food(&broken) < food(&shut) && food(&broken) < 1.0 && clothes(&broken) < food(&broken));
    }
}

#[test]
fn a_boom_in_oil_is_paid_by_its_owners_and_not_by_the_jobless() {
    let (mut calm, mut boom) = (engine(), engine());
    for iso in ["IRQ", "KWT"] { let x = &mut boom.world.country_mut(id(iso)).econ.x; x.ore *= 0.5; assert!(x.other_rev > 0.04 && x.ore > 0.08, "{iso} lives off the ground: {} {}", x.other_rev, x.ore); }
    for e in [&mut calm, &mut boom] { months(e, 12); }
    for iso in ["IRQ", "KWT"] {
        let of = |e: &Engine, k: GroupKind| { let c = e.world.country(id(iso)); let (a, n) = c.regions.iter().fold((0.0, 0.0), |s, r| (s.0 + r.econ.steady[k.i()], s.1 + r.groups[k.i()].size)); a / n / c.econ.m.cpi };
        let state = |e: &Engine| econ(e, iso).x.budget.revenue.iter().find(|i| i.key == "resource_income").map_or(0.0, |i| i.month) / econ(e, iso).m.gdp * 12.0;
        let (poor, rich) = (of(&boom, GroupKind::Jobless) / of(&calm, GroupKind::Jobless), of(&boom, GroupKind::Entrepreneurs) / of(&calm, GroupKind::Entrepreneurs));
        println!("{iso}: the state takes {:.3} of output from the ground instead of {:.3}, income of the jobless {poor:.3}, of the owners {rich:.3}", state(&boom), state(&calm));
        assert!(state(&boom) > 1.4 * state(&calm) && of(&calm, GroupKind::Jobless) > 0.0 && poor > 0.8);
    }
}

#[test]
fn long_restrictions_hurt_less_with_time() {
    let mut c = EconX { curb: Curb::lockdown(0.7, 0.02, 0.8), ..Default::default() };
    let fresh = c.felt();
    c.coped = 0.8;
    let later = c.felt();
    assert!(fresh.contact == c.curb.contact && later.contact < 0.3 * fresh.contact && later.absent == fresh.absent && later.borders < fresh.borders);
    let mut e = engine();
    for _ in 0..12 { e.world.country_mut(id("ITA")).econ.x.curb = Curb::lockdown(0.75, 0.0, 0.0); months(&mut e, 1); }
    let k = econ(&e, "ITA").x.coped;
    println!("adaptation after a year {k:.2}");
    assert!((0.4..0.8).contains(&k));
}

#[test]
fn numbers_stay_finite_and_books_balance() {
    let mut e = engine();
    for _ in 0..6 { months(&mut e, 1); ni_economy::sound(&e.world).unwrap(); }
    assert!(act::defs().iter().any(|a| a.id == "economy.arms_order"));
}

#[test]
fn a_cut_internet_costs_output_and_a_bank_rumour_empties_deposits() {
    let a = calm_after(6);
    let (mut dark, mut scared) = (engine(), engine());
    for e in [&mut dark, &mut scared] { let n = e.world.countries.len(); e.world.info.lands.resize_with(n, Default::default); }
    dark.world.info.lands[id("ITA").i()].digital_loss = 0.5;
    scared.world.info.lands[id("ITA").i()].sway.whole[Feel::Deposits as usize] = -0.5;
    months(&mut dark, 6);
    months(&mut scared, 6);
    let fall = |i: &str| made(&dark, "ITA", i) / made(&a, "ITA", i) - 1.0;
    println!("telecom {:.2}, steel {:.2}, GDP {:.3}; panic {:.2} / {:.2}, credit {:.2} / {:.2}", fall("telecom_ind"), fall("steelmaking"), real(&dark, "ITA") / real(&a, "ITA"), econ(&a, "ITA").x.panic, econ(&scared, "ITA").x.panic, econ(&a, "ITA").x.credit, econ(&scared, "ITA").x.credit);
    assert!(fall("telecom_ind") < -0.1 && fall("steelmaking") > fall("telecom_ind") + 0.1 && real(&dark, "ITA") < real(&a, "ITA"));
    assert!(econ(&scared, "ITA").x.panic > econ(&a, "ITA").x.panic + 0.1 && econ(&scared, "ITA").x.credit < econ(&a, "ITA").x.credit);
}

#[test]
fn a_state_with_its_own_money_prints_and_pays_in_prices_while_a_euro_state_defaults() {
    let a = calm_after(18);
    let mut e = calm_after(3);
    for k in ["GBR", "ITA"] {
        let c = e.world.country_mut(id(k));
        let room = 4.5 * c.econ.m.gdp / (c.econ.m.debt - c.econ.x.bonds.central).max(1e-9);
        for v in [&mut c.econ.x.bonds.bank, &mut c.econ.x.bonds.foreign, &mut c.econ.x.bonds.domestic] { *v *= room; }
        let real = 0.09 - c.econ.x.expected.max(0.0);
        for r in &mut c.regions {
            for k in 0..10 {
                let more = r.econ.bonds[k] * (room - 1.0);
                r.econ.bonds[k] += more;
                let usual = r.econ.steady[k];
                if usual <= 0.0 { continue; }
                let income = usual + more * real / 12.0;
                for v in [&mut r.econ.nest[k], &mut r.econ.nest0[k]] { *v = (*v * usual + more) / income; }
                r.econ.steady[k] = income;
            }
        }
        c.econ.x.avg_yield = 0.09;
    }
    let seen = |e: &Engine, key: &str, k: &str| e.world.events.iter().any(|x| x.key == key && x.countries.contains(&id(k)));
    let owed = econ(&e, "GBR").m.gdp * 4.5;
    months(&mut e, 15);
    let (b, c) = (econ(&e, "GBR"), econ(&a, "GBR"));
    println!("Britain: prices {:.3} against {:.3}, pound {:.3} against {:.3}, rate {:.3}, GDP {:.3}, debt {:.2} of {:.2}", b.m.cpi, c.m.cpi, b.m.fx, c.m.fx, b.m.policy_rate, real(&e, "GBR") / real(&a, "GBR"), b.m.debt / b.m.gdp, owed / c.m.gdp);
    let i = econ(&e, "ITA");
    println!("Italy: debt {:.2}, interest {:.3}, funding {:.2}, spread {:.3}, alarm {}, taxes {:.2}", i.m.debt / i.m.gdp, i.x.avg_yield, i.x.funding, i.x.spread, i.x.alarm, i.m.revenue / i.m.gdp);
    assert!(seen(&e, "debt_monetised", "GBR") && !seen(&e, "default", "GBR"));
    assert!(seen(&e, "default", "ITA") && !seen(&e, "debt_monetised", "ITA"));
    assert!(b.m.cpi > c.m.cpi * 1.03 && b.m.fx > c.m.fx * 1.05);
}

#[test]
fn a_currency_board_is_left_only_when_the_state_is_bankrupt_too() {
    let left = |ruined: bool| {
        let mut e = calm_after(6);
        for _ in 0..6 {
            let date = e.world.date;
            let c = e.world.country_mut(id("BIH"));
            c.econ.m.reserves = 0.0;
            c.econ.x.cur.assets = [0.0; 5];
            c.econ.x.cur.gap = 0.4;
            c.econ.x.cur.broke = Some(date.plus(-20));
            c.econ.x.default_months = if ruined { 110 } else { 0 };
            months(&mut e, 1);
        }
        econ(&e, "BIH").x.cur.regime
    };
    assert_eq!(left(false), FxRegime::Board);
    assert_eq!(left(true), FxRegime::Float);
}

#[test]
fn a_pegged_union_with_reserves_calms_down_after_a_scare() {
    let mut e = calm_after(6);
    let islands = ["KNA", "VCT", "LCA", "DMA", "ATG", "GRD"];
    for k in islands { let cur = &mut e.world.country_mut(id(k)).econ.x.cur; cur.gap = 0.4; cur.threat = 0.8; }
    months(&mut e, 18);
    let (a, us) = (econ(&e, "KNA"), econ(&e, "USA"));
    println!("Caribbean dollar: gap {:.2}, threat {:.2}, rate {:.3} against {:.3}", a.x.cur.gap, a.x.cur.threat, a.m.policy_rate, us.m.policy_rate);
    assert!(a.x.cur.gap < 0.35 && a.m.policy_rate < us.m.policy_rate + 0.12);
}

#[test]
fn cutting_zeros_from_the_currency_changes_no_real_quantity() {
    let mut plain = calm_after(6);
    let mut cut = calm_after(6);
    let shown = |e: &Engine| { let c = e.world.country(id("IRN")); c.currency.per_usd * c.econ.m.fx };
    let before = shown(&cut);
    run(&mut cut, "IRN", "economy.redenominate", json!({"zeros": 6})).unwrap();
    assert!((shown(&cut) * 1e6 / before - 1.0).abs() < 1e-6 && econ(&cut, "IRN").m.fx > 0.05);
    months(&mut plain, 12);
    months(&mut cut, 12);
    let share = |e: &Engine, k: &str| econ(e, k).m.imports / econ(e, k).m.gdp;
    println!("Iran: GDP {:.4}, imports {:.4} against {:.4}; Emirates GDP {:.4}", real(&cut, "IRN") / real(&plain, "IRN"), share(&cut, "IRN"), share(&plain, "IRN"), real(&cut, "ARE") / real(&plain, "ARE"));
    assert!((real(&cut, "IRN") / real(&plain, "IRN") - 1.0).abs() < 0.03 && (share(&cut, "IRN") / share(&plain, "IRN") - 1.0).abs() < 0.05);
    assert!((real(&cut, "ARE") / real(&plain, "ARE") - 1.0).abs() < 0.01);
    assert!(!cut.world.events.iter().any(|x| ["currency_rise", "housing_boom"].contains(&x.key.as_str()) && x.countries.contains(&id("IRN"))));
}

#[test]
fn a_rescaled_country_keeps_its_records_in_step() {
    let mut e = calm_after(18);
    let c = |e: &Engine| { let c = e.world.country(id("TUR")); (c.econ.x.homes.history.last().unwrap()[1] * c.econ.m.cpi, c.econ.x.cur.history.last().unwrap()[0] / c.econ.m.fx) };
    let a = c(&e);
    ni_economy::money::rescale(&mut e.world, id("TUR"), 1000.0);
    let b = c(&e);
    assert!((a.0 / b.0 - 1.0).abs() < 1e-9 && (a.1 / b.1 - 1.0).abs() < 1e-9);
}

#[test]
fn a_currency_union_shares_its_reserves() {
    let mut e = calm_after(6);
    let islands = ["KNA", "VCT", "LCA", "DMA", "ATG", "GRD"];
    let held = |e: &Engine, k: &str| econ(e, k).m.reserves / (econ(e, k).m.imports / econ(e, k).m.fx / 12.0);
    { let x = &mut e.world.country_mut(id("GRD")).econ; x.x.cur.assets = x.x.cur.assets.map(|v| v * 0.02); x.m.reserves *= 0.02; }
    let before = held(&e, "GRD");
    months(&mut e, 12);
    println!("Grenada: {:.2} -> {:.2} months of imports, Saint Kitts {:.2}, gap {:.2}", before, held(&e, "GRD"), held(&e, "KNA"), econ(&e, "KNA").x.cur.gap);
    assert!(before < 0.5 && held(&e, "GRD") > 1.0 && held(&e, "KNA") > held(&e, "GRD"));
    assert!(islands.iter().all(|k| econ(&e, k).x.cur.regime == FxRegime::Union));
}

#[test]
fn money_handed_to_households_ends_in_prices_and_dollars() {
    let plain = calm_after(13);
    let mut rich = engine();
    for k in ["TUR", "POL"] {
        let c = rich.world.country_mut(id(k));
        let heads: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum();
        for g in c.regions.iter().flat_map(|r| &r.groups) { c.econ.ledger.issue(g.acc, 0.4 * c.econ.m.gdp * g.size / heads, Flow::Other); }
    }
    months(&mut rich, 13);
    let gap = |k: &str| (econ(&rich, k).m.cpi / econ(&plain, k).m.cpi - 1.0, econ(&rich, k).m.fx / econ(&plain, k).m.fx - 1.0);
    let (tur, pol) = (gap("TUR"), gap("POL"));
    println!("a gift of 40% of GDP after a year: Turkey prices {:+.3} dollar {:+.3}, Poland prices {:+.3} dollar {:+.3}", tur.0, tur.1, pol.0, pol.1);
    assert!(tur.0 > 0.09 && tur.1 > 0.06);
    assert!(pol.0 > 0.02 && pol.0 < tur.0);
}
