use ni_core::prelude::*;
use ni_economy::{frontier, lanes::Risk, net, stat::Stat};
use serde_json::json;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn game(seed: u64) -> Engine { ni_server::new_engine(data(), seed, "en") }
fn calm(seed: u64) -> Engine { let mut e = game(seed); e.world.borders.quiet = true; e }
fn settled(seed: u64) -> Engine {
    let mut e = calm(seed);
    for i in 0..e.world.wars.len() { if e.world.wars[i].until.is_none() { let winner = e.world.wars[i].attackers[0]; ni_nations::war::settle(&mut e.world, i, "status_quo", winner, 0.0); } }
    e
}
fn id(iso: &str) -> CountryId { data().find_country(iso).unwrap_or_else(|| panic!("{iso}")) }
fn good(k: &str) -> usize { data().find_good(k).unwrap_or_else(|| panic!("{k}")).i() }
fn run(e: &mut Engine, n: usize) { for _ in 0..n { e.step_month(&[]); } }
fn act(e: &mut Engine, me: CountryId, action: &str, v: Value) -> Outcome { e.world.country_mut(me).politics.capital = 100.0; e.execute(Command::new(me, Source::Player, action, v)).unwrap_or_else(|x| panic!("{action}: {x}")) }
fn flows(e: &Engine, me: CountryId) -> (f64, f64) { let m = &e.world.country(me).econ.m; (m.exports / m.fx, m.imports / m.fx) }
fn all_neighbours(e: &mut Engine, me: CountryId, action: &str, v: Value) -> usize {
    let near = e.world.neighbours(me);
    for t in &near { let mut p = v.clone(); p["country"] = json!(data().countries[me.i()].iso3); act(e, *t, action, p); }
    near.len()
}
fn landed(e: &Engine, me: CountryId) -> Vec<f64> { let c = e.world.country(me); c.econ.x.landed.iter().map(|x| x / c.econ.m.fx).collect() }
fn dearer(a: &[f64], b: &[f64]) -> f64 { let v: Vec<f64> = a.iter().zip(b).filter(|(x, y)| **x > 0.0 && **y > 0.0).map(|(x, y)| (y / x).ln()).collect(); (v.iter().sum::<f64>() / v.len().max(1) as f64).exp() }
fn events(e: &Engine, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key).count() }
fn fingerprint(e: &Engine) -> Vec<(u64, u64, u64, u64)> { e.world.countries.iter().map(|c| (c.econ.m.gdp.to_bits(), c.econ.m.exports.to_bits(), c.politics.approval.to_bits(), c.population().to_bits())).collect() }

struct Rerouted { dearer: usize, same: usize, value: f64 }
fn shut_railway(seed: u64) -> Rerouted {
    let mut e = calm(seed);
    run(&mut e, 2);
    let (pl, by) = (id("POL"), id("BLR"));
    let lines: Vec<u32> = e.world.crossings(pl, by).filter(|(_, x)| x.mode == Mode::Rail && x.capacity > 0.0).map(|x| x.0).collect();
    assert!(!lines.is_empty(), "no railway between Poland and Belarus");
    let uses = |e: &Engine| -> Vec<(CountryId, CountryId, Cargo, f64, f64, f64)> { e.world.trade.routes.iter().filter(|r| r.load > 0.0 && r.edges.iter().any(|x| lines.contains(x))).map(|r| (r.from, r.to, r.cargo, r.cost, r.open, r.value)).collect() };
    let before = uses(&e);
    assert!(!before.is_empty(), "nothing runs over the Polish-Belarusian railway");
    for x in &lines { act(&mut e, pl, "nations.crossing", json!({"crossing": x, "step": "shut"})); }
    assert!(lines.iter().all(|x| e.world.network.edges[*x as usize].closed));
    run(&mut e, 1);
    assert!(uses(&e).is_empty());
    let (mut dearer, mut same, mut hit) = (0, 0, 0.0);
    let all: f64 = before.iter().map(|x| x.5).sum();
    for (a, b, cargo, cost, open, value) in &before {
        let r = e.world.trade.routes.iter().find(|r| r.from == *a && r.to == *b && r.cargo == *cargo).unwrap();
        if r.edges.is_empty() || r.cost > cost * 1.001 || r.open < open * 0.98 { dearer += 1; hit += value; } else { same += 1; }
    }
    let value = hit / all;
    println!("game {seed}: {} pairs used the railway, {dearer} pay more or lost the link, {same} found a route as good; {:.2}% of {all:.0} by value pays more", before.len(), value * 100.0);
    for x in &lines { act(&mut e, pl, "nations.crossing", json!({"crossing": x, "step": "open"})); }
    run(&mut e, 2);
    assert!(lines.iter().all(|x| !e.world.network.edges[*x as usize].closed) && !uses(&e).is_empty());
    Rerouted { dearer, same, value }
}

const VALUE_MEASURED: [f64; 6] = [0.9583, 0.9305, 0.9311, 0.9569, 0.9584, 0.9583];

#[test]
fn a_shut_crossing_reroutes_land_trade_and_makes_it_dearer() {
    let games = std::thread::scope(|s| [1, 2, 3, 4, 5, 6].map(|seed| s.spawn(move || shut_railway(seed))).map(|r| r.join().unwrap()));
    let (dearer, same) = games.iter().fold((0, 0), |a, g| (a.0 + g.dearer, a.1 + g.same));
    assert!(dearer > 3 * same.max(1), "{dearer} against {same} over the games");
    let (low, high) = VALUE_MEASURED.iter().fold((1.0, 0.0), |a: (f64, f64), x| (a.0.min(*x), a.1.max(*x)));
    let least = low - (high - low);
    for (i, g) in games.iter().enumerate() { assert!(g.value > least, "game {}: {:.4} of the trade by value pays more, at least {least:.4} expected", i + 1, g.value); }
}

#[test]
fn landlocked_states_suffer_when_neighbours_ban_transit() {
    const INNER: [&str; 6] = ["MNG", "RWA", "PRY", "LAO", "ETH", "MWI"];
    let play = |ban: bool| {
        let mut e = calm(1);
        run(&mut e, 2);
        let usual: Vec<Vec<(CountryId, Cargo, f64)>> = INNER.iter().map(|k| { let me = id(k); e.world.trade.routes.iter().filter(|r| r.to == me && r.load > 0.0 && r.cargo == Cargo::General).map(|r| (r.from, r.cargo, r.value)).collect() }).collect();
        if ban { for k in INNER { assert!(all_neighbours(&mut e, id(k), "nations.transit", json!({"level": "closed"})) > 0); } }
        run(&mut e, 12);
        INNER.iter().zip(usual).map(|(k, list)| {
            let me = id(k);
            let (out, inn) = flows(&e, me);
            let m = &e.world.country(me).econ.m;
            let (mut cost, mut all) = (0.0, 0.0);
            for (from, cargo, v) in list { if let Some(r) = e.world.trade.routes.iter().find(|r| r.from == from && r.to == me && r.cargo == cargo) { cost += v * r.cost.min(5000.0); all += v; } }
            (out, inn, cost / all.max(1e-9), landed(&e, me), m.gdp_real, m.cpi, m.fx)
        }).collect::<Vec<_>>()
    };
    let (free, shut) = (play(false), play(true));
    let mut worse = 0;
    for ((k, a), b) in INNER.iter().zip(&free).zip(&shut) {
        println!("{k}: exports ×{:.2}, imports ×{:.2}, carriage from usual suppliers {:.0} → {:.0} USD a tonne, landed price ×{:.3} in dollars and ×{:.3} in its own money, real GDP ×{:.3}, prices ×{:.3}, dollar ×{:.3}", b.0 / a.0, b.1 / a.1, a.2, b.2, dearer(&a.3, &b.3), dearer(&a.3, &b.3) * b.6 / a.6, b.4 / a.4, b.5 / a.5, b.6 / a.6);
        assert!(b.0 < 0.95 * a.0 && b.2 > 1.2 * a.2 && dearer(&a.3, &b.3) * b.6 / a.6 > 1.02, "{k}");
        if b.4 < 0.99 * a.4 { worse += 1; }
    }
    assert!(worse >= 4, "{worse} of 6 are poorer");
}

#[test]
fn a_shut_gas_pipeline_hurts_both_ends() {
    let g = good("natural_gas");
    let mut e = settled(1);
    run(&mut e, 2);
    let w = &e.world;
    let (seller, buyer, _) = w.trade.routes.iter().filter(|r| r.cargo == Cargo::PipeGas && r.load > 0.0 && !r.edges.is_empty() && r.edges.iter().all(|x| w.network.edges[*x as usize].mode == Mode::PipelineGas) && w.crossings(r.from, r.to).any(|(_, x)| x.mode == Mode::PipelineGas))
        .map(|r| (r.from, r.to, ni_nations::borders::effects::gas_dependence(w, &e.data, r.to, r.from))).max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
    let play = |shut: bool| {
        let mut e = settled(1);
        run(&mut e, 2);
        if shut { act(&mut e, seller, "nations.pipeline", json!({"country": data().countries[buyer.i()].iso3, "level": "closed"})); }
        run(&mut e, 6);
        let c = e.world.country(buyer);
        (c.econ.x.pd[g] / c.econ.m.cpi, e.world.trade.routes.iter().filter(|r| r.from == seller && r.to == buyer && r.cargo == Cargo::PipeGas).map(|r| r.load).sum::<f64>(), flows(&e, seller).0)
    };
    let (free, shut) = (play(false), play(true));
    println!("gas from {} to {}: price {:.3} → {:.3}, piped gas between them {:.0} → {:.0}, all the exports of the supplier {:.0} → {:.0}", data().countries[seller.i()].iso3, data().countries[buyer.i()].iso3, free.0, shut.0, free.1, shut.1, free.2, shut.2);
    assert!(shut.0 > 1.03 * free.0 && shut.1 < 0.75 * free.1 && shut.2 < 1.01 * free.2);
}

const STAYS: f64 = 0.97;

fn way(w: &World, r: &Route) -> f64 {
    let risk = Risk::new(w);
    let toll = frontier::charge(w, &risk, (r.from, r.to), &r.edges, frontier::density(r), &w.borders.passage(r.from, r.to), &frontier::crowding(w)).map_or(f64::INFINITY, |x| x.1);
    r.edges.iter().map(|e| net::price(w, &risk, r.cargo, *e).unwrap_or(f64::INFINITY)).sum::<f64>() + toll
}

fn tolled(seed: u64) -> [f64; 2] {
    let pl = id("POL");
    let stat = Stat::new(&data());
    let through = |w: &World| -> Vec<Route> { w.trade.routes.iter().filter(|r| r.load > 0.0 && r.from != pl && r.to != pl && w.hosts(r).contains(&pl)).cloned().collect() };
    let sent = |w: &World| { let mut w = w.clone(); let risk = Risk::new(&w); net::reroute(&stat, &mut w, net::Scope::All, &risk); w };
    let mut e = settled(seed);
    run(&mut e, 2);
    let start = e.save().unwrap();
    let play = |rate: f64| {
        let mut e = Engine::load(data(), ni_server::systems(), ni_server::brain(), &start).unwrap();
        act(&mut e, pl, "nations.transit", json!({"level": "fee", "rate": rate}));
        let at_once = sent(&e.world);
        run(&mut e, 6);
        let paid = e.world.country(pl).econ.x.budget.revenue.iter().find(|x| x.key == "transit_fees").map_or(0.0, |x| x.year);
        (at_once, e.world.borders.haul[pl.i()], paid)
    };
    let usual = through(&sent(&e.world));
    let ((_, low, line), (taxed, high, _)) = (play(0.01), play(0.25));
    let all: f64 = usual.iter().map(|r| r.value).sum();
    let (mut gone, mut dearer) = (0.0, vec![]);
    for r in &usual {
        let new = taxed.trade.routes.iter().find(|x| (x.from, x.cargo, x.to) == (r.from, r.cargo, r.to)).unwrap();
        if taxed.hosts(new).contains(&pl) { continue; }
        gone += r.value;
        let (stay, leave) = (way(&taxed, r), way(&taxed, new));
        if new.edges.is_empty() || leave > STAYS * stay { dearer.push(format!("{} to {} {:?}: {stay:.1} through Poland with the fee, {leave:.1} round it", data().countries[r.from.i()].iso3, data().countries[r.to.i()].iso3, r.cargo)); }
    }
    let lost = 1.0 - high.value / low.value;
    println!("game {seed}: {} flows cross Poland; a fee of 25% sends {:.1}% of their value another way at once; after half a year traffic is {:.1}% under that at 1%, {:.2} m USD a month against {:.2}, budget line {line:.1}", usual.len(), 100.0 * gone / all, 100.0 * lost, high.fees, low.fees);
    assert!(low.fees > 0.0 && line > 0.0, "game {seed}: no revenue");
    assert!(dearer.is_empty(), "game {seed}: cargo left for a dearer way, {dearer:?}");
    assert!(high.fees > low.fees && lost > 0.0, "game {seed}");
    assert!((high.fees / high.value / (low.fees / low.value) / 25.0 - 1.0).abs() < 1e-9, "game {seed}: the fee is not taken on all that crosses");
    [gone / all, lost]
}

#[test]
fn a_transit_fee_pays_until_it_drives_cargo_away() {
    let games = std::thread::scope(|s| [4, 5, 6].map(|seed| s.spawn(move || tolled(seed))).map(|r| r.join().unwrap()));
    let more = games.map(|g| g[1] - g[0]);
    let mean = more.iter().sum::<f64>() / 3.0;
    let error = (more.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 2.0 / 3.0).sqrt();
    println!("traffic lost in half a year less the cargo that has a cheaper way round at once: {:+.1} points, standard error {:.1}", 100.0 * mean, 100.0 * error);
    assert!(games.iter().all(|g| g[0] > 0.0), "no cargo has a cheaper way: {games:?}");
    assert!(mean > -3.0 * error, "less cargo left than had a cheaper way: {games:?}");
}

#[test]
fn permits_cap_transit_and_closed_ports_and_sky_cut_trade() {
    let kz = id("KAZ");
    let (gb, jp) = (id("GBR"), id("JPN"));
    let play = |on: bool| {
        let mut e = calm(1);
        run(&mut e, 2);
        let usual = ni_nations::borders::effects::permitted(&e.world, kz, None);
        if on {
            act(&mut e, kz, "nations.transit", json!({"level": "quota", "quota": 0.3 * usual}));
            act(&mut e, jp, "nations.closure", json!({"country": "GBR", "matter": "ports", "level": "closed"}));
            act(&mut e, jp, "nations.closure", json!({"country": "GBR", "matter": "air", "level": "closed"}));
        }
        run(&mut e, 6);
        (ni_nations::borders::effects::permitted(&e.world, kz, None) / usual, ni_nations::trade_share(&e.world, jp, gb))
    };
    let (free, held) = (play(false), play(true));
    println!("transit across Kazakhstan against its usual level: {:.2} freely, {:.2} on permits for 0.30; Britain in Japanese trade {:.4} → {:.4}", free.0, held.0, free.1, held.1);
    assert!(held.0 < 0.5 && free.0 > 0.7);
    assert!(held.1 < 0.8 * free.1);
}

#[test]
fn a_neighbour_answers_in_kind_and_later_stands_down() {
    let mut e = game(1);
    run(&mut e, 1);
    let (me, on) = (id("THA"), id("KHM"));
    e.world.diplomacy.rel_mut(me, on).score = -40.0;
    e.world.diplomacy.rel_mut(me, on).base = -40.0;
    e.world.country_mut(on).politics.capital = 60.0;
    e.world.country_mut(me).controller = Controller::Player { player: 1 };
    act(&mut e, me, "nations.border", json!({"country": "KHM", "matter": "goods", "level": "closed"}));
    let answered = |e: &Engine| e.world.borders.live().any(|o| o.by == on && o.on == Some(me) && o.why == "answer");
    let mut when = None;
    for m in 1..=6 { e.world.country_mut(on).politics.capital = 60.0; run(&mut e, 1); if answered(&e) { when = Some(m); break; } }
    println!("Cambodia answered after {when:?} months: {:?}", e.world.borders.live().filter(|o| o.by == on).map(|o| (o.matter, o.level, o.why.clone())).collect::<Vec<_>>());
    assert!(when.is_some(), "no answer");
    act(&mut e, me, "nations.border", json!({"country": "KHM", "matter": "goods", "level": "open"}));
    let mut gone = None;
    for m in 1..=8 { run(&mut e, 1); if !answered(&e) { gone = Some(m); break; } }
    println!("stood down after {gone:?} months");
    assert!(gone.is_some(), "the answer outlived its reason");
    assert!(e.world.borders.past.iter().any(|p| p.order.by == on && p.how == "stood_down"));
}

struct Leaned { leverage: f64, pressed: bool }
fn provoked(seed: u64, score: f64, temper: f64) -> Vec<Leaned> {
    let mut e = game(seed);
    run(&mut e, 2);
    let presses = |w: &World, s: CountryId, b: CountryId| w.borders.live().any(|o| o.by == s && o.on == Some(b) && o.matter == Lane::Pipes && o.why == "pressure");
    let w = &e.world;
    let mut list = vec![];
    for s in w.country_ids() {
        for b in w.neighbours(s) {
            let need = ni_nations::borders::effects::lever(w, &e.data, b, s);
            if need > 0.0 && !ni_nations::borders::union(w, s, b) && !ni_nations::power::at_war(w, s, b) && !presses(w, s, b) { list.push((s, b, Leaned { leverage: need - 4.0 * ni_nations::trade_share(w, s, b), pressed: false })); }
        }
    }
    for (s, b, _) in &list {
        let iso = data().countries[s.i()].iso3.clone();
        let ops: Vec<LawOp> = data().goods.iter().filter(|g| !["natural_gas", "crude_oil", "electricity"].contains(&g.id.as_str())).map(|g| LawOp::Embargo { country: iso.clone(), good: Some(g.id.clone()), on: true }).collect();
        let cause = e.world.cause(Some(*b), "cause.law", Default::default(), false);
        ni_core::laws::enact(&mut e.world, &data(), *b, &ops, cause);
    }
    for _ in 0..6 {
        for (s, b, _) in &list {
            let r = e.world.diplomacy.rel_mut(*s, *b);
            (r.score, r.base) = (score, score);
            let c = e.world.country_mut(*s);
            c.politics.capital = 80.0;
            let leader = c.politics.leader();
            if let Some(p) = e.world.people.get_mut(leader.i()) { p.traits.aggression = temper; }
        }
        run(&mut e, 1);
        for (s, b, x) in &mut list { x.pressed |= presses(&e.world, *s, *b); }
    }
    for (s, b, x) in list.iter().filter(|x| x.2.pressed) { println!("game {seed}, relations {score}, temper {temper}: {} on {}, leverage {:.3}", data().countries[s.i()].iso3, data().countries[b.i()].iso3, x.leverage); }
    list.into_iter().map(|x| x.2).collect()
}

#[test]
fn provoked_suppliers_lean_on_those_who_depend_on_them() {
    let seeds = std::env::var("NI_SEEDS").map_or(vec![21, 22, 23], |x| x.split(',').map(|y| y.parse().unwrap()).collect());
    let games = |score: f64, temper: f64| -> Vec<Leaned> { seeds.iter().flat_map(|s| provoked(*s, score, temper)).collect() };
    let (bold, mild, friends) = (games(-80.0, 0.9), games(-80.0, 0.1), games(40.0, 0.9));
    let count = |v: &[Leaned]| v.iter().filter(|x| x.pressed).count();
    let mut order: Vec<f64> = bold.iter().chain(&mild).map(|x| x.leverage).collect();
    order.sort_by(f64::total_cmp);
    let middle = order[order.len() / 2];
    let (strong, weak): (Vec<&Leaned>, Vec<&Leaned>) = bold.iter().chain(&mild).partition(|x| x.leverage > middle);
    let share = |v: &[&Leaned]| v.iter().filter(|x| x.pressed).count() as f64 / v.len().max(1) as f64;
    println!("leverage above {middle:.3}: {} pairs, {:.3} press; the others: {} pairs, {:.3} press", strong.len(), share(&strong), weak.len(), share(&weak));
    println!("bold leaders: {} of {} press; mild ones: {} of {}; bold ones in good relations: {} of {}", count(&bold), bold.len(), count(&mild), mild.len(), count(&friends), friends.len());
    let least = strong.len().min(weak.len());
    assert!(least >= 8, "too few pairs to judge");
    assert!(share(&strong) - share(&weak) >= 3.0 / least as f64);
    assert!(count(&bold) >= count(&mild) + 3);
    assert!(!friends.is_empty() && count(&friends) == 0);
}

#[test]
fn a_long_closure_inside_the_union_draws_a_warning_and_a_fine() {
    let mut e = game(1);
    let (de, pl) = (id("DEU"), id("POL"));
    e.world.country_mut(de).controller = Controller::Player { player: 1 };
    act(&mut e, de, "nations.border", json!({"country": "POL", "matter": "people", "level": "checks"}));
    run(&mut e, 7);
    assert!(events(&e, "border_breach") >= 1, "no warning after seven months");
    assert_eq!(events(&e, "border_fine"), 0);
    run(&mut e, 6);
    assert!(e.world.events.iter().any(|x| x.key == "border_fine" && x.countries.contains(&de)), "no fine after a year");
    assert!(e.world.borders.get(de, Some(pl), Lane::People).is_some_and(|o| o.warned.is_some()));
}

#[test]
fn a_border_closed_to_people_slows_an_epidemic_and_cuts_refugee_arrivals() {
    let w = game(1).world;
    let mut b = w.borders.clone();
    let (pl, ua) = (id("POL"), id("UKR"));
    let (contact, entry) = (b.contact(pl, ua), b.entry(pl, ua));
    b.put(BorderOrder::new(pl, Some(ua), Lane::People, Bar::Closed, w.date, "decision"));
    assert!(b.contact(pl, ua) < 0.3 * contact && b.entry(pl, ua) < 0.3 * entry);
    let play = |shut: bool| {
        let mut e = calm(1);
        run(&mut e, 1);
        if shut { act(&mut e, pl, "nations.border", json!({"country": "UKR", "matter": "people", "level": "closed"})); }
        for r in &mut e.world.country_mut(ua).regions { r.damage = 0.5; }
        let host = |e: &Engine| e.world.country(pl).society.refuge.hosted.iter().find(|x| x.0 == ua).map_or(0.0, |x| x.1);
        let start = host(&e);
        run(&mut e, 6);
        host(&e) - start
    };
    let (open, shut) = (play(false), play(true));
    println!("refugees from Ukraine in Poland over half a year: {open:.1}k with an open border, {shut:.1}k with a closed one");
    assert!(shut < open - 0.3 * open.abs(), "{open:.1} → {shut:.1}");
}

#[test]
fn a_blockade_grows_from_a_grievance_and_ends_in_three_ways() {
    let mut first = game(1);
    run(&mut first, 2);
    let rights = data().policy("assembly_rights");
    let (pl, on, usual) = first.world.borders.meals.iter().filter(|(c, _)| first.world.country(**c).policy(rights) > 0.7 && first.world.country(**c).population() > 5000.0).flat_map(|(c, v)| v.iter().map(|x| (*c, x.0, x.1))).filter(|x| x.2 < 0.6).max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
    println!("{} buys food in {} worth {usual:.2} of its own farm income", data().countries[pl.i()].iso3, data().countries[on.i()].iso3);
    let begin = || {
        let mut e = game(1);
        run(&mut e, 2);
        e.world.country_mut(pl).controller = Controller::Player { player: 1 };
        let mut months = 0;
        while !e.world.borders.blockades.iter().any(|b| b.country == pl && b.ended.is_none()) {
            if let Some(v) = e.world.borders.meals.get_mut(&pl) { for x in v.iter_mut().filter(|x| x.0 == on) { x.1 = 0.4 * usual; } }
            for r in &mut e.world.country_mut(pl).regions { r.groups[GroupKind::Farmers.i()].approval = 0.15; }
            run(&mut e, 1);
            months += 1;
            assert!(months < 24, "two years of anger without a blockade: {:?}", e.world.borders.anger.iter().filter(|x| x.0 == pl).collect::<Vec<_>>());
        }
        let b = e.world.borders.blockades.iter().find(|b| b.country == pl && b.ended.is_none()).unwrap().clone();
        (e, b, months)
    };
    let (mut e, b, months) = begin();
    println!("blockade towards {} after {months} months: {} crossings, grievance {}", data().countries[b.on.i()].iso3, b.edges.len(), b.grievance);
    assert_eq!(b.grievance, "imports");
    assert!(b.edges.iter().all(|x| e.world.network.edges[*x as usize].closed) && events(&e, "blockade_started") > 0);
    let how = |e: &Engine| e.world.borders.blockades.iter().find(|x| x.id == b.id).and_then(|x| x.ended.clone()).map(|x| x.1);
    act(&mut e, pl, "nations.blockade", json!({"blockade": b.id, "answer": "talk"}));
    assert_eq!(how(&e).as_deref(), Some("agreed"));
    assert!(b.edges.iter().all(|x| !e.world.network.edges[*x as usize].closed));
    assert_eq!(e.world.borders.level(pl, b.on, Lane::Goods), Bar::Checks);
    let (mut e, b, _) = begin();
    let powers = data().policy("police_powers");
    e.world.country_mut(pl).policies[powers.i()] = 1.0;
    for r in &mut e.world.country_mut(pl).regions { r.groups[GroupKind::Farmers.i()].radicalism = 0.05; }
    act(&mut e, pl, "nations.blockade", json!({"blockade": b.id, "answer": "police"}));
    assert_eq!(e.world.borders.blockades.iter().find(|x| x.id == b.id).and_then(|x| x.ended.clone()).map(|x| x.1).as_deref(), Some("cleared"));
    let (mut e, b, _) = begin();
    e.world.country_mut(pl).policies[powers.i()] = 0.0;
    for r in &mut e.world.country_mut(pl).regions { r.groups[GroupKind::Farmers.i()].radicalism = 0.8; }
    act(&mut e, pl, "nations.blockade", json!({"blockade": b.id, "answer": "police"}));
    assert_eq!(events(&e, "blockade_grew"), 1);
    act(&mut e, pl, "nations.blockade", json!({"blockade": b.id, "answer": "wait"}));
    run(&mut e, 12);
    assert_eq!(e.world.borders.blockades.iter().find(|x| x.id == b.id).and_then(|x| x.ended.clone()).map(|x| x.1).as_deref(), Some("tired"));
}

#[test]
fn the_same_seed_gives_the_same_borders() {
    let play = || { let mut e = game(2); run(&mut e, 2); act(&mut e, id("POL"), "nations.border", json!({"country": "BLR", "matter": "goods", "level": "closed"})); act(&mut e, id("TUR"), "nations.transit", json!({"level": "fee", "rate": 0.05})); act(&mut e, id("KAZ"), "nations.transit", json!({"level": "quota"})); run(&mut e, 12); e };
    let (a, b) = (play(), play());
    assert_eq!(fingerprint(&a), fingerprint(&b));
    assert_eq!(serde_json::to_string(&a.world.borders).unwrap(), serde_json::to_string(&b.world.borders).unwrap());
}

#[test]
fn a_law_in_the_players_words_reaches_the_border() {
    let mut e = calm(1);
    let pl = id("POL");
    let hear = |e: &Engine, s: &str| ni_politics::draft_from_text(&e.world, &e.data, pl, s).0;
    let want = |country: Option<&str>, matter: &str, level: &str| (country.map(str::to_string), matter.to_string(), level.to_string());
    let got = |ops: &[LawOp]| -> Vec<(Option<String>, String, String)> { ops.iter().filter_map(|o| match o { LawOp::Border { country, matter, level, .. } => Some((country.clone(), matter.clone(), level.clone())), _ => None }).collect() };
    for s in ["Zamknąć granicę z Białorusią", "Close the border with Belarus"] { assert_eq!(got(&hear(&e, s)), vec![want(Some("BLR"), "people", "closed"), want(Some("BLR"), "goods", "closed")], "{s}"); }
    for s in ["Zakaz tranzytu dla rosyjskich towarów", "Zakaz tranzytu z Rosji", "Ban transit from Russia"] { assert_eq!(got(&hear(&e, s)), vec![want(Some("RUS"), "transit", "closed")], "{s}"); }
    for s in ["Opłata tranzytowa 5%", "Transit fee of 5%"] {
        let ops = hear(&e, s);
        assert_eq!(got(&ops), vec![want(None, "transit", "fee")], "{s}");
        assert!(matches!(&ops[0], LawOp::Border { rate, .. } if (rate - 0.05).abs() < 1e-9), "{s}: {ops:?}");
    }
    assert_eq!(got(&hear(&e, "Zamknąć przestrzeń powietrzną dla Rosji")), vec![want(Some("RUS"), "air", "closed")]);
    for s in ["Zamknąć granice", "Mur na granicy z Białorusią"] { assert!(got(&hear(&e, s)).is_empty(), "{s}: {:?}", hear(&e, s)); }
    let ops = hear(&e, "Zamknąć granicę z Białorusią");
    let cause = e.world.cause(Some(pl), "cause.law", Default::default(), false);
    let undo = ni_core::laws::enact(&mut e.world, &e.data.clone(), pl, &ops, cause);
    assert_eq!(e.world.borders.level(pl, id("BLR"), Lane::Goods), Bar::Closed);
    assert_eq!(e.world.borders.level(pl, id("BLR"), Lane::People), Bar::Closed);
    ni_core::laws::enact(&mut e.world, &e.data.clone(), pl, &undo, cause);
    assert_eq!(e.world.borders.level(pl, id("BLR"), Lane::Goods), Bar::Open);
}

#[test]
fn every_text_of_the_borders_exists_in_both_languages() {
    let d = data();
    let mut keys: Vec<String> = vec![];
    for m in Lane::ALL { for b in m.levels() { keys.push(format!("border.{}.{}", m.id(), b.id())); keys.push(format!("law.op.border.{}.{}", m.id(), b.id())); } }
    for b in Bar::ALL { keys.push(format!("border.level.{}", b.id())); }
    for k in ["decision", "law", "war", "tension", "plague", "refugees", "trade", "pressure", "answer", "sanctions", "exclave", "promise", "ruling"] { keys.push(format!("border.why.{k}")); }
    for k in ["border_order", "border_lifted", "crossing_shut", "crossing_open", "border_breach", "border_fine", "blockade_started", "blockade_ended", "blockade_grew"] { keys.push(format!("event.{k}.title")); keys.push(format!("event.{k}.body")); }
    for k in ["border_order", "border_lifted", "crossing_shut", "crossing_open", "border_breach", "border_fine", "blockade", "blockade_answer"] { keys.push(format!("cause.{k}")); }
    for k in ["border_order", "border_lifted", "crossing_shut", "crossing_open", "blockade_agreed", "blockade_cleared", "blockade_grew", "blockade_wait"] { keys.push(format!("result.{k}")); }
    for k in ["relief", "trade", "haulage", "less_competition", "dearer_food", "region", "people", "families", "guests", "safer", "transit", "fees", "exclave", "energy", "sky", "conceded", "cleared"] { keys.push(format!("why.border.{k}")); }
    for k in ["border_ally", "border_union", "border_answer", "border_treaty", "border_fee", "blockade_checks", "blockade_force", "blockade_wait"] { keys.push(format!("warn.{k}")); }
    for k in ["tired", "agreed", "cleared"] { keys.push(format!("border.ended.{k}")); }
    for k in ["lifted", "changed", "expired", "stood_down", "ruling", "law"] { keys.push(format!("border.how.{k}")); }
    for k in ["crossing", "goods", "pipes", "protest", "derelict", "other"] { keys.push(format!("border.shut.{k}")); }
    for k in ["road", "rail", "sea", "oil", "gas", "power"] { keys.push(format!("border.mode.{k}")); }
    for a in ni_nations::borders::defs() { keys.push(format!("action.{}", a.id)); keys.push(format!("action.{}.desc", a.id)); }
    for k in ["budget.transit_fees", "budget.border_fine", "border.everyone", "border.ai.ordered", "border.ai.lifted", "option.border_order", "option.border_lift", "option.blockade_talk", "option.blockade_police"] { keys.push(k.into()); }
    let gone: Vec<&String> = keys.iter().filter(|k| !d.has_text(k)).collect(); assert!(gone.is_empty(), "{gone:?}");
}
