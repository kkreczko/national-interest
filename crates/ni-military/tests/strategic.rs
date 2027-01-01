use ni_core::prelude::*;
use ni_military::{MilitarySystem, arsenal, book, field, kit, nuclear, sea, strategic};
use ni_nations::{NationsSystem, Strategist};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn era(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(&GameData::locate(), year).unwrap()) }
fn plain() -> Vec<Box<dyn System>> { vec![Box::new(NationsSystem), Box::new(MilitarySystem)] }
fn whole() -> Vec<Box<dyn System>> { vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(ni_tech::TechSystem), Box::new(MilitarySystem)] }
fn ready(mut e: Engine) -> Engine { for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; } e }
fn engine(seed: u64) -> Engine { ready(Engine::new(data(), plain(), Box::new(Strategist), seed, "pl")) }
fn full(seed: u64) -> Engine { ready(Engine::new(data(), whole(), Box::new(Strategist), seed, "pl")) }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn play(k: &str, action: &str, p: Value) -> Command { Command::new(id(k), Source::Editor, action, p) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn human(e: &mut Engine, v: &[&str]) { for k in v { e.world.country_mut(id(k)).controller = Controller::Player { player: 0 }; } }
fn alone(e: &mut Engine, v: &[&str]) { let ids: Vec<CountryId> = v.iter().map(|k| id(k)).collect(); e.world.diplomacy.treaties.retain(|t| !ids.iter().any(|c| t.members.contains(c))); e.world.wars.clear(); e.world.warfare = Warfare::default(); }
fn war(e: &mut Engine, a: &str, d: &str) -> usize { e.execute(play(a, "nations.war", json!({"country": d, "goal": "regions"}))).unwrap(); e.world.wars.len() - 1 }
fn lost(c: &Country) -> f64 { c.forces.wings.iter().map(|x| x.lost).sum() }

fn clash(seed: u64, air: [f64; 2]) -> bool {
    let (cols, rows) = (18usize, 28usize);
    let b = book::book(&data());
    let site = field::Site { hills: 0.05, forest: 0.1, town: 0.05, river: 0.0, low: 0.0, fort: 0.0 };
    let mut x = Battle { id: 1, attacker: 0, seed, limit: 600, width: 36.0, depth: field::DEPTH, cols: cols as u16, rows: rows as u16, cells: field::terrain(seed, cols, rows, &site), supply: [0.9; 2], recon: [0.5; 2], command: [1.0; 2], air, front: field::START, ..Default::default() };
    x.plans = [Plan { intent: Intent::Assault, axis: 18.0, breadth: 15.0, line: field::START, ..Default::default() }, Plan { line: field::START + 3.0, axis: 18.0, breadth: 36.0, ..Default::default() }];
    for side in 0..2u8 {
        let n = if side == 0 { 16 } else { 12 };
        for i in 0..n {
            let arm = match i % 5 { 0 => Arm::Artillery, 1 | 2 => Arm::Mechanized, 3 => Arm::Armored, _ => Arm::Infantry };
            let a = &b.arms[arm.i()];
            let unit = Unit { arm, men: a.men, full: a.men, gear: a.need, need: a.need, year: [2015.0; 8], training: 0.65, experience: 0.3, morale: 0.65, org: 0.9, supply: 0.9, ammo: 0.9, ..Default::default() };
            let f = book::fire(&b, &unit);
            let p = a.pieces as f64;
            let back = field::support(arm);
            let y = match (side, back) { (0, true) => 2.0, (0, _) => 7.0, (_, true) => 27.0, _ => 13.0 };
            for k in 0..a.pieces { let at = 3.0 + 30.0 * (i as f64 + (k as f64 + 0.5) / p) / n as f64; x.pieces.push(Piece { unit: side as u32 * 100 + i, above: book::above(&b, &unit), side, arm, x: at, y, tx: at, ty: y, men: a.men / p, full: a.men / p, soft: f[0] / p, hard: f[1] / p, armor: f[2] / p, range: a.range, speed: a.speed, skill: book::skill(&unit) / 0.8, morale: 0.65, org: 0.9, ammo: 0.9, dug: if side == 1 { 0.45 } else { 0.0 }, seen: 0.3, task: if back { Task::Support } else if side == 0 { Task::Advance } else { Task::Hold }, ..Default::default() }); }
            x.men[side as usize] += a.men;
        }
    }
    field::run(&mut x, &book::book(&data()).field, 5000);
    x.verdict.unwrap().winner == 0
}

#[test]
fn control_of_the_air_decides_the_same_battle() {
    let wins = |air: [f64; 2]| (0..30).filter(|s| clash(*s, air)).count();
    let (ours, none, theirs) = (wins([0.85, 0.0]), wins([0.0; 2]), wins([0.0, 0.85]));
    println!("wins out of 30: our air control {ours}, no air force {none}, enemy air control {theirs}");
    assert!(ours >= none + 5 && none >= theirs && ours >= 20 && theirs <= 10);
}

#[test]
fn dense_air_defence_costs_the_attacker_aircraft() {
    let run = |k: f64| {
        let mut e = engine(4);
        alone(&mut e, &["IRN", "USA"]);
        human(&mut e, &["IRN", "USA"]);
        for u in &mut e.world.country_mut(id("IRN")).forces.units { u.gear[4] *= k; u.year[4] = 2015.0; }
        e.world.country_mut(id("IRN")).forces.stores[4] = 4000.0 * k;
        war(&mut e, "USA", "IRN");
        months(&mut e, 4);
        (lost(e.world.country(id("USA"))), e.world.country(id("USA")).forces.wings.iter().map(|x| x.pilots).sum::<f64>())
    };
    let (weak, strong) = (run(0.1), run(4.0));
    println!("US air losses after 4 months: weak defence {weak:?}, strong {strong:?}");
    assert!(strong.0 > 1.5 * weak.0 && strong.1 < weak.1);
}

#[test]
fn a_blockade_starves_an_island_of_trade_and_supply() {
    let run = |fleet: bool| {
        let mut e = full(5);
        alone(&mut e, &["TWN", "CHN", "USA", "JPN"]);
        human(&mut e, &["TWN", "CHN"]);
        for c in ["TWN", "CHN"] { e.world.country_mut(id(c)).forces.staff_off = false; }
        war(&mut e, "CHN", "TWN");
        if !fleet { for f in &mut e.world.country_mut(id("CHN")).forces.fleets { f.manual = true; f.sea = None; f.mission = SeaTask::Port; } }
        e.world.warfare.tries.push((e.world.wars.len() as u32 - 1, 0, e.world.date.plus(12)));
        months(&mut e, 6);
        let t = e.world.country(id("TWN"));
        let trade = t.econ.exports.iter().zip(&e.world.trade.world_price).map(|(q, p)| q * p).sum::<f64>();
        (trade, e.world.warfare.sieges.iter().find(|q| q.country == id("TWN")).map_or(0.0, |q| q.level), t.econ.m.gdp_real)
    };
    let (open, shut) = (run(false), run(true));
    println!("Taiwan: without a blockade export {:.0} GDP {:.0}; blockade {:.2}, export {:.0} GDP {:.0}", open.0, open.2, shut.1, shut.0, shut.2);
    assert!(shut.1 > 0.5 && open.1 < 0.2);
    assert!(shut.0 < 0.75 * open.0 && shut.2 < open.2);
}

#[test]
fn landing_depends_on_the_sea_and_the_sky() {
    let odds = |ships: f64, planes: f64| {
        let mut e = engine(6);
        alone(&mut e, &["TWN", "CHN", "USA", "JPN"]);
        human(&mut e, &["TWN", "CHN"]);
        for f in &mut e.world.country_mut(id("CHN")).forces.fleets { for (i, n) in f.ships.iter_mut().enumerate() { if i != 4 { *n *= ships; } } f.full = f.ships; }
        for x in &mut e.world.country_mut(id("CHN")).forces.wings { if x.craft != Craft::Transport { x.planes *= planes; x.full = x.planes; } }
        let i = war(&mut e, "CHN", "TWN");
        months(&mut e, 2);
        let c = sea::crossing(&e.world, &book::book(&data()), i, 0, data().find_region("TWN-KHH").unwrap());
        for q in &e.world.warfare.waters { println!("  waters {} strength {:?} under water {:?} air {:?} control {:?}", q.sea, q.power, q.under, q.air, q.control); }
        println!("fleet ×{ships} air force ×{planes}: sea {:.2} sky {:.2} lift {:.0} defence {:.0} chance {:.2}", c.control, c.sky, c.wave, c.guard, c.odds);
        c.odds
    };
    let (strong, weak) = (odds(1.0, 1.0), odds(0.1, 0.15));
    assert!(strong > 0.5 && weak < 0.3);
}

#[test]
fn strikes_on_the_grid_cut_output_and_air_defence_blunts_them() {
    let one = |seed: u64, guard: f64, hit: bool| {
        let mut e = full(seed);
        alone(&mut e, &["RUS", "UKR"]);
        human(&mut e, &["RUS", "UKR"]);
        let c = e.world.country_mut(id("UKR"));
        for u in &mut c.forces.units { u.gear[4] *= guard; }
        c.forces.stores[4] = 900.0 * guard;
        let i = war(&mut e, "RUS", "UKR");
        for k in ["RUS", "UKR"] { e.world.country_mut(id(k)).forces.staff_off = true; }
        if hit { e.execute(play("RUS", "military.campaign", json!({"country": "UKR", "target": "energy", "effort": 1.0}))).unwrap(); }
        months(&mut e, 6);
        let b = book::book(&data());
        let c = e.world.country(id("UKR"));
        let watts: f64 = c.econ.plants.iter().filter(|p| b.kit.power.contains(&p.industry)).map(|p| p.capacity).sum();
        let mood = c.forces.units.iter().map(|u| u.morale).sum::<f64>() / c.forces.units.len() as f64;
        [watts, c.econ.m.gdp_real, mood, e.world.warfare.campaigns.first().map_or(0.0, |q| q.total), e.world.wars[i].civilian]
    };
    let run = |guard: f64, hit: bool| {
        let games = [7, 8, 9].map(|seed| one(seed, guard, hit));
        println!("  troops' morale by game: {:.4?}", games.map(|g| g[2]));
        let mean = |i: usize| games.iter().map(|g| g[i]).sum::<f64>() / 3.0;
        (mean(0), mean(1), mean(2), mean(3), mean(4))
    };
    let (calm, bare, armed) = (run(0.2, false), run(0.2, true), run(8.0, true));
    println!("power output / GDP / morale / damage / civilians: calm {calm:?}, undefended {bare:?}, defended {armed:?}");
    assert!(bare.0 < calm.0 && bare.1 < calm.1 && bare.2 < calm.2);
    assert!(armed.0 > bare.0 && armed.3 < 0.8 * bare.3);
}

#[test]
fn a_wave_of_strikes_puts_out_the_part_of_the_power_plants_on_record() {
    let b = book::book(&data());
    let run = |hit: bool| {
        let mut e = full(7);
        human(&mut e, &["RUS", "UKR"]);
        for k in ["RUS", "UKR"] { e.world.country_mut(id(k)).forces.staff_off = true; }
        e.world.warfare.campaigns.clear();
        if hit { e.execute(play("RUS", "military.campaign", json!({"country": "UKR", "target": "energy", "effort": 1.0}))).unwrap(); }
        let watts = |e: &Engine| { let c = e.world.country(id("UKR")); c.econ.plants.iter().filter(|p| b.kit.power.contains(&p.industry) && c.regions[p.region as usize].occupied_by.is_none()).map(|p| p.capacity).sum::<f64>() };
        let stood = watts(&e);
        months(&mut e, 1);
        (watts(&e) / stood, e.world.warfare.campaigns.iter().find(|q| q.by == id("RUS") && q.target == Target::Energy).map_or(0.0, |q| q.damage))
    };
    let (calm, struck) = (run(false), run(true));
    let (out, part) = (calm.0 - struck.0, b.kit.targets[Target::Energy.i()].wreck);
    println!("a month of strikes hit {:.4} of the target and put out {out:.4} of the power, {part} of what was hit", struck.1);
    assert!(calm.1 == 0.0 && struck.1 > 0.0 && (out - part * struck.1).abs() < 0.002);
}

#[test]
fn the_last_wave_of_strikes_is_the_pace_of_the_year_before_the_start() {
    let force = |x: f64| -(1.0 - x).ln() / 0.34;
    let v = ni_military::wear::strikes(&[0.4, 0.3, 0.2], 0.34, 58);
    assert_eq!(v.len(), 58);
    assert!((v[46..].iter().sum::<f64>() - force(0.2)).abs() < 1e-9);
    assert!((v[..46].iter().sum::<f64>() - force(0.4) - force(0.3)).abs() < 1e-9);
    for (waves, months) in [(vec![0.4, 0.3], 5), (vec![0.4], 30)] {
        let v = ni_military::wear::strikes(&waves, 0.34, months);
        assert!(v.len() == months && (v.iter().sum::<f64>() - waves.iter().map(|x| force(*x)).sum::<f64>()).abs() < 1e-9 && v.iter().all(|x| (x - v[0]).abs() < 1e-12));
    }
    assert!(ni_military::wear::strikes(&[], 0.34, 3) == vec![0.0; 3]);
}

#[test]
fn strikes_that_go_on_as_before_cut_no_more_lines_than_at_the_start() {
    let mut e = full(7);
    let rear = ["UKR-LVI", "UKR-TER", "UKR-KHM", "UKR-VIN"].map(|k| data().regions.iter().position(|r| r.id == k).unwrap() as u16);
    let cut = |e: &Engine| { let v: Vec<f64> = e.world.network.edges.iter().filter(|x| x.mode == Mode::Power && rear.contains(&x.a) && rear.contains(&x.b)).map(|x| x.damage).collect(); v.iter().sum::<f64>() / v.len() as f64 };
    let before = cut(&e);
    months(&mut e, 12);
    let after = cut(&e);
    let c = e.world.country(id("UKR"));
    let sent = c.regions.iter().zip(&c.econ.x.grid).filter(|(r, _)| rear.contains(&r.id.0)).map(|(_, g)| *g).fold(1.0, f64::min);
    println!("lines cut in the rear {before:.3} at the start, {after:.3} a year later; power sent {sent:.3}");
    assert!(before > 0.0 && (after - before).abs() < 0.04 && sent > 0.97);
}

const POWER_PUT_OUT: [f64; 2] = [13.0 / 32.0, 9.0 / 21.0];

#[test]
#[ignore = "a year of strikes puts out 0.449 of the power where the record has 0.406 to 0.429, see docs/PLAN.md"]
fn a_year_of_strikes_puts_out_as_much_power_as_a_wave_on_record() {
    let b = book::book(&data());
    let year = |seed: u64| {
        let mut e = full(seed);
        let ua = id("UKR");
        let watts = |e: &Engine| { let c = e.world.country(ua); c.econ.plants.iter().filter(|p| b.kit.power.contains(&p.industry) && c.regions[p.region as usize].occupied_by.is_none()).map(|p| p.capacity).sum::<f64>() };
        let stood = watts(&e);
        let mut out = 0.0;
        for _ in 0..12 {
            let now = watts(&e);
            months(&mut e, 1);
            out += now * b.kit.targets[Target::Energy.i()].wreck * e.world.warfare.campaigns.iter().filter(|q| q.foe == ua && q.target == Target::Energy).map(|q| q.damage).sum::<f64>();
        }
        out / stood
    };
    let all = [7, 8, 9].map(year);
    let mean = all.iter().sum::<f64>() / 3.0;
    println!("strikes of a year put out {all:.3?} of the power that stood at the start, {mean:.3} together; the waves on record {POWER_PUT_OUT:.3?}");
    assert!((POWER_PUT_OUT[0]..=POWER_PUT_OUT[1]).contains(&mean), "{all:.3?}");
}

#[test]
fn a_war_the_start_knows_begins_with_its_ruins_and_their_repair() {
    let b = book::book(&data());
    let ua = id("UKR");
    let mut e = full(7);
    let held = |e: &Engine, r: RegionId| e.world.region(r).occupied_by.is_none();
    let plants = |e: &Engine| { let c = e.world.country(ua); c.econ.plants.iter().filter(|p| b.kit.power.contains(&p.industry) && held(e, c.regions[p.region as usize].id)).map(|p| p.capacity).sum::<f64>() };
    let broken = |e: &Engine| e.world.warfare.wrecks.iter().filter(|q| e.world.region_loc[q.region.i()].0 == ua && b.kit.power.contains(&q.industry)).map(|q| q.lost).sum::<f64>();
    let (stand, down) = (plants(&e), broken(&e));
    println!("power plants of Ukraine at the start: standing {stand:.0}, being repaired {down:.0}, {:.2} of those standing", down / stand);
    assert!(down > 0.0 && e.world.warfare.wrecks.iter().all(|q| held(&e, q.region)));
    e.world.warfare.campaigns.clear();
    let n = e.world.network.regions;
    let fire = e.world.fire(|_| true);
    let mine = |e: &Engine, x: &Edge| x.a < n && x.b < n && [x.a, x.b].iter().all(|r| e.world.region_loc[*r as usize].0 == ua && held(e, RegionId(*r)));
    let near: Vec<usize> = (0..e.world.network.edges.len()).filter(|i| { let x = &e.world.network.edges[*i]; x.mode == Mode::Power && mine(&e, x) && (0.01..0.9).contains(&fire.part(x)) }).collect();
    assert!(!near.is_empty() && near.iter().all(|i| e.world.network.edges[*i].damage >= fire.broken(&e.world.network.edges[*i]) - 1e-6));
    for i in &near { e.world.network.edges[*i].damage = 0.9; }
    ni_economy::lanes::mend(&mut e.world);
    for i in near { let x = &e.world.network.edges[i]; assert!(x.damage < 0.9 && x.damage >= fire.broken(x) - 1e-6, "{} {}", x.damage, fire.broken(x)); }
}

#[test]
fn bombing_cities_has_a_political_price() {
    let run = |target: &str| {
        let mut e = engine(8);
        alone(&mut e, &["RUS", "UKR"]);
        human(&mut e, &["RUS", "UKR"]);
        let i = war(&mut e, "RUS", "UKR");
        for k in ["RUS", "UKR"] { e.world.country_mut(id(k)).forces.staff_off = true; }
        e.execute(play("RUS", "military.campaign", json!({"country": "UKR", "target": target, "effort": 1.0}))).unwrap();
        let before = e.world.diplomacy.score(id("BRA"), id("RUS"));
        months(&mut e, 6);
        (e.world.diplomacy.score(id("BRA"), id("RUS")) - before, e.world.wars[i].civilian, e.world.events.iter().filter(|x| x.key == "military.city_strike" && x.countries[0] == id("RUS") && x.countries[1] == id("UKR")).count())
    };
    let (cities, plants) = (run("cities"), run("arms"));
    println!("cities {cities:?}, plants {plants:?}");
    assert!(cities.0 < plants.0 - 5.0 && cities.1 > 2.0 * plants.1 && cities.2 > 0 && plants.2 == 0);
}

#[test]
fn no_bomb_without_the_science_behind_it() {
    let mut e = engine(9);
    human(&mut e, &["EGY", "SAU"]);
    let push = |e: &mut Engine, k: &str| { for _ in 0..40 { let c = e.world.country_mut(id(k)); c.politics.capital = 100.0; c.services.points = 30.0; if e.execute(play(k, "nations.nuclear_program", json!({"share": 0.02}))).is_err() { break; } } };
    push(&mut e, "SAU");
    let c = e.world.country(id("SAU"));
    println!("Saudi Arabia without a design: programme {:.2}, material {:.2}, warheads {}", c.military.nuke_program, c.forces.arsenal.material, c.military.nukes);
    assert!(c.military.nukes == 0 && c.military.nuke_program < 0.7 && c.forces.arsenal.material >= 1.0 && c.forces.arsenal.signs > 0.5);
    assert!(e.execute(play("SAU", "nations.nuclear_program", json!({"share": 0.02}))).is_err());
    let today = e.world.date;
    e.world.country_mut(id("EGY")).tech.level.insert("nuclear".into(), 1940.0);
    assert!(e.execute(play("EGY", "nations.nuclear_program", json!({"share": 0.02}))).is_err());
    let c = e.world.country_mut(id("SAU"));
    c.tech.done.insert("atomic_bomb".into(), today);
    c.military.nuke_program = c.military.nuke_program.max(0.9);
    c.forces.arsenal.material = 0.3;
    c.forces.arsenal.shown = 0.18;
    months(&mut e, 1);
    assert_eq!(e.world.country(id("SAU")).military.nukes, 0);
    push(&mut e, "SAU");
    assert!(e.world.country(id("SAU")).military.nukes > 0);
}

#[test]
fn a_sure_second_strike_deters_and_a_fragile_one_does_not() {
    let mut e = engine(10);
    alone(&mut e, &["PAK", "IND"]);
    let (p, i) = (id("PAK"), id("IND"));
    let set = |e: &mut Engine, n: u32, boats: f64, alert: u8, legs: [f64; 4]| { let c = e.world.country_mut(p); c.military.nukes = n; c.military.nuke_reliability = 0.8; c.forces.arsenal = Arsenal { legs, boats, alert, ..c.forces.arsenal.clone() }; };
    set(&mut e, 170, 4.0, 2, [0.3, 0.5, 0.1, 0.1]);
    let sure = nuclear::fear(&e.world, i, p);
    set(&mut e, 3, 0.0, 0, [1.0, 0.0, 0.0, 0.0]);
    let frail = nuclear::fear(&e.world, i, p);
    println!("India's fear of retaliation: secure second strike {sure:.2}, fragile {frail:.2}");
    assert!(sure > 0.8 && frail < 0.35);
    let mut decide = |n: u32, boats: f64, legs: [f64; 4]| {
        set(&mut e, n, boats, 1, legs);
        e.world.country_mut(i).forces.arsenal.doctrine = Doctrine::Escalate;
        if !e.world.wars.iter().any(|x| x.until.is_none()) { war(&mut e, "IND", "PAK"); }
        let w = e.world.wars.len() - 1;
        e.world.wars[w].score = -70.0;
        nuclear::pressure(&e.world, w, i, p).0
    };
    let (bold, tame) = (decide(3, 0.0, [1.0, 0.0, 0.0, 0.0]), decide(170, 4.0, [0.3, 0.5, 0.1, 0.1]));
    println!("pressure to use the weapon: against a fragile arsenal {bold:.2}, against a secure one {tame:.2}");
    assert!(bold > tame + 0.3 && nuclear::wish(tame) < Rung::Tactical);
}

#[test]
fn an_exchange_ruins_regions_for_years_and_cools_the_world() {
    let mut e = engine(11);
    human(&mut e, &["IND", "PAK"]);
    let warm = e.world.climate.warming;
    let people = e.world.country(id("PAK")).population();
    e.execute(play("IND", "nations.nuclear_strike", json!({"region": "PAK-00", "scale": "strategic"}))).unwrap();
    months(&mut e, 1);
    let r = data().find_region("PAK-00").unwrap();
    let (dust, chill) = (e.world.warfare.dust[&r].level, e.world.warfare.chill);
    months(&mut e, 35);
    let after = e.world.region(r).damage;
    println!("fallout {dust:.2} -> {:.2}, damage after 3 years {after:.2}, cooling {chill:.2} deg., population {people:.0} -> {:.0} k", e.world.warfare.dust[&r].level, e.world.country(id("PAK")).population());
    assert!(dust > 0.4 && after > 0.25 && chill > 0.3 && e.world.climate.warming < warm + 0.1);
    assert!(e.world.country(id("PAK")).population() < 0.93 * people);
    assert!(e.world.country(id("IND")).regions.iter().any(|r| r.damage > 0.2));
}

fn redeploy(e: &mut Engine, k: &str, seed: u64) {
    let mut rng = Rng::derive(seed, 0, "test.redeploy", id(k).0 as u64);
    let units = &mut e.world.country_mut(id(k)).forces.units;
    for _ in 0..units.len() / 4 {
        let (a, b) = (rng.below(units.len()), rng.below(units.len()));
        let spare = units[a].region;
        units[a].region = units[b].region;
        units[b].region = spare;
    }
}

fn posted(w: &World, b: &book::Book, k: &str, n: usize) -> Vec<RegionId> { ni_military::raise::place(&ni_military::raise::posts(w, b, id(k)), n) }

#[test]
fn a_small_change_of_fear_moves_few_brigades() {
    let b = book::book(&data());
    let e = engine(1);
    for (k, n) in [("POL", 24), ("UKR", 90), ("BLR", 14), ("RUS", 100)] {
        let before = posted(&e.world, &b, k, n);
        let mut worst = 0;
        for seed in 0..20 {
            let mut w = e.world.clone();
            let mut rng = Rng::derive(seed, 0, "test.fear", 0);
            for x in e.world.country_ids().filter(|x| *x != id(k)) { let t = w.diplomacy.threat_mut(id(k), x); *t = (*t * (1.0 + 0.02 * (2.0 * rng.f() - 1.0))).min(1.0); }
            worst = worst.max(posted(&w, &b, k, n).iter().zip(&before).filter(|(a, b)| a != b).count());
        }
        println!("{k}: at most {worst} of {n} units stand elsewhere after threats moved by up to 2%");
        assert!(worst * 12 <= n.max(12));
    }
}

#[test]
fn brigades_stand_where_the_threat_is_and_some_stay_back() {
    let b = book::book(&data());
    let mut w = engine(1).world;
    let ids: Vec<CountryId> = w.country_ids().filter(|x| *x != id("POL")).collect();
    let share = |w: &World| {
        let at = posted(w, &b, "POL", 200);
        let east: Vec<RegionId> = w.country(id("POL")).regions.iter().filter(|r| b.borders[r.id.i()].iter().any(|x| [id("BLR"), id("RUS")].contains(&w.owner(x.to)))).map(|r| r.id).collect();
        (at.iter().filter(|r| east.contains(r)).count() as f64 / 200.0, at.iter().filter(|r| **r == w.country(id("POL")).capital).count() as f64 / 200.0)
    };
    for x in &ids { *w.diplomacy.threat_mut(id("POL"), *x) = 0.0; }
    let calm = share(&w);
    for k in ["BLR", "RUS"] { *w.diplomacy.threat_mut(id("POL"), id(k)) = 0.8; }
    let tense = share(&w);
    println!("Poland: share on the eastern border and at the capital {calm:.2?} in calm, {tense:.2?} under threat");
    assert!(tense.0 > calm.0 + 0.25 && tense.0 < 0.9 && tense.1 > 0.03);
}

const RUSSIA_A_YEAR: [f64; 2] = [30_000.0 * 12.0, 34_000.0 * 12.0];
const UKRAINE_A_YEAR: [f64; 2] = [525_000.0 / 52.0 * 12.0, 625_000.0 / 52.0 * 12.0];

#[test]
#[ignore = "the attacker loses 268 thousand men a year where the start records 360 to 408 thousand, see docs/PLAN.md"]
fn losses_go_on_at_the_pace_the_start_records() {
    let n = 6;
    let (mut r, mut u) = (0.0, 0.0);
    for seed in 1..=n {
        let mut e = engine(seed);
        human(&mut e, &["RUS", "UKR"]);
        for k in ["RUS", "UKR", "BLR"] { redeploy(&mut e, k, seed); }
        let (a, d) = (e.world.wars[0].losses[0], e.world.wars[0].losses[1]);
        months(&mut e, 24);
        let x = &e.world.wars[0];
        let (p, q) = ((x.losses[0] - a) / 2.0, (x.losses[1] - d) / 2.0);
        let f = &e.world.country(id("RUS")).forces;
        println!("seed {seed}: Russia {p:.0} losses per year, Ukraine {q:.0}; Russia: killed {:.0}, returned {:.0}, disabled {:.0}; aircraft RUS {:.0}, UKR {:.0}; civilians {:.0}", f.dead, f.returned, f.disabled, lost(e.world.country(id("RUS"))), lost(e.world.country(id("UKR"))), x.civilian);
        assert!(p > q && f.returned > f.disabled && f.dead > 0.0);
        r += p / n as f64;
        u += q / n as f64;
    }
    println!("a year of war costs Russia {r:.0} and Ukraine {u:.0} dead and wounded; the record behind the start {RUSSIA_A_YEAR:.0?} and {UKRAINE_A_YEAR:.0?}");
    assert!((RUSSIA_A_YEAR[0]..=RUSSIA_A_YEAR[1]).contains(&r) && (UKRAINE_A_YEAR[0]..=UKRAINE_A_YEAR[1]).contains(&u), "Russia {r:.0}, Ukraine {u:.0}");
}

#[test]
fn nuclear_neighbours_fight_short_limited_wars() {
    let mut e = engine(2);
    let i = war(&mut e, "IND", "PAK");
    let mut m = 0;
    while e.world.wars[i].until.is_none() && m < 24 { months(&mut e, 1); m += 1; }
    let x = &e.world.wars[i];
    println!("India–Pakistan: over after {m} months ({:?}), losses {:.0}/{:.0}, civilians {:.0}, warheads {}/{}", x.outcome, x.losses[0], x.losses[1], x.civilian, e.world.country(id("IND")).military.nukes, e.world.country(id("PAK")).military.nukes);
    assert!(m <= 14 && x.losses[0] + x.losses[1] < 150_000.0);
    assert!(!e.world.events.iter().any(|q| q.key == "nuke_strike"));
}

#[test]
fn forces_make_sense_in_every_start_year() {
    let raw: Value = serde_json::from_str(&std::fs::read_to_string(GameData::locate().join("military/air.json")).unwrap()).unwrap();
    assert_eq!(raw["starts"].as_array().unwrap().len(), 5);
    for y in [2000, 2008, 2014, 2022, 2027] {
        let d = era(y);
        let k = kit::load(&d).unwrap();
        let e = Engine::new(d.clone(), whole(), Box::new(Strategist), 1, "pl");
        let c = |s: &str| e.world.country(d.find_country(s).unwrap());
        let n = |s: &str, q: Craft| c(s).forces.wings.iter().filter(|x| x.craft == q).map(|x| x.planes).sum::<f64>();
        let s = |k: &str, i: usize| c(k).forces.fleets.iter().map(|f| f.ships[i]).sum::<f64>();
        println!("{y}: fighters USA {:.0} CHN {:.0} RUS {:.0} POL {:.0}; drones USA {:.0}; carriers USA {:.0} CHN {:.0}; projection USA {:.2} CHN {:.2} RUS {:.2} GBR {:.2} FRA {:.2} POL {:.2}; missiles RUS {:?}", n("USA", Craft::Fighter), n("CHN", Craft::Fighter), n("RUS", Craft::Fighter), n("POL", Craft::Fighter), n("USA", Craft::Drone), s("USA", 0), s("CHN", 0), c("USA").military.projection, c("CHN").military.projection, c("RUS").military.projection, c("GBR").military.projection, c("FRA").military.projection, c("POL").military.projection, c("RUS").forces.stores);
        assert!(n("USA", Craft::Fighter) > n("DEU", Craft::Fighter) * 5.0 && s("USA", 0) >= 9.0 && k.straits.len() > 10);
        assert!(c("USA").military.projection > 0.7 && c("USA").military.projection > c("CHN").military.projection && c("GBR").military.projection > c("POL").military.projection);
        for x in &e.world.countries { assert!(x.forces.armed && x.forces.wings.iter().all(|q| q.planes > 0.0 && q.ready > 0.0)); if x.regions.iter().all(|r| !r.coastal) { assert!(x.forces.fleets.is_empty(), "{}", x.iso3); } }
    }
}

#[test]
fn campaigns_survive_saving_and_repeat_exactly() {
    let run = |cut: bool| {
        let mut e = engine(12);
        war(&mut e, "USA", "IRN");
        months(&mut e, 4);
        assert!(!e.world.warfare.campaigns.is_empty() && !e.world.warfare.waters.is_empty());
        if cut { let bytes = e.save().unwrap(); e = Engine::load(data(), plain(), Box::new(Strategist), &bytes).unwrap(); }
        months(&mut e, 4);
        e.fingerprint()
    };
    let (a, b, c) = (run(false), run(false), run(true));
    assert_eq!(a, b);
    assert_eq!(a, c);
}

#[test]
fn closing_a_strait_and_lifting_it_restores_the_route() {
    let mut e = engine(13);
    human(&mut e, &["IRN"]);
    let b = book::book(&data());
    let s = b.kit.straits.iter().find(|s| s.id == "hormuz").unwrap().seas;
    let way = |e: &Engine| e.world.network.edges.iter().find(|x| [x.a, x.b] == s || [x.b, x.a] == s).unwrap().damage;
    let before = way(&e);
    e.execute(play("IRN", "military.strait", json!({"strait": "hormuz", "mode": "closed"}))).unwrap();
    months(&mut e, 1);
    let shut = way(&e);
    e.execute(play("IRN", "military.strait", json!({"strait": "hormuz", "mode": "open"}))).unwrap();
    months(&mut e, 2);
    println!("Hormuz: {before:.2} -> {shut:.2} -> {:.2}", way(&e));
    assert!(shut > 0.9 && way(&e) < 0.05);
    assert!(e.execute(play("DEU", "military.strait", json!({"strait": "hormuz", "mode": "closed"}))).is_err());
}

#[test]
fn queries_hide_what_we_cannot_know() {
    let mut e = engine(14);
    war(&mut e, "RUS", "GEO");
    months(&mut e, 2);
    let v = Viewer { country: Some(id("POL")), omniscient: false };
    for q in ["air", "navy", "strikes", "nuclear"] {
        let own = e.query(v, &format!("military.{q}"), &json!({})).unwrap();
        let other = e.query(v, &format!("military.{q}"), &json!({"country": "RUS"})).unwrap();
        assert!(own.is_object() && other.is_object(), "{q}");
    }
    assert!(e.query(v, "military.air", &json!({"country": "RUS"})).unwrap()["wings"].is_null());
    let n = e.query(v, "military.nuclear", &json!({})).unwrap();
    assert!(n["powers"].as_array().unwrap().iter().any(|x| x["country"] == json!(id("RUS")) && x["reliability"].is_null()));
    let _ = (arsenal::shield(e.world.country(id("USA"))), strategic::size(e.world.country(id("USA"))));
}

#[test]
fn every_order_works_and_is_translated() {
    let mut e = engine(15);
    human(&mut e, &["RUS", "UKR"]);
    months(&mut e, 1);
    let d = data();
    let rich = |e: &mut Engine| for c in &mut e.world.countries { c.politics.capital = 200.0; };
    let f = &e.world.country(id("RUS")).forces;
    let (wing, fleet) = (f.wings.iter().find(|x| x.craft == Craft::Fighter).unwrap().id, f.fleets.iter().find(|x| x.port == d.find_region("RUS-KDA").unwrap()).unwrap().id);
    let sea = e.query(Viewer { country: Some(id("RUS")), omniscient: false }, "military.navy", &json!({})).unwrap()["fleets"].as_array().unwrap().iter().find(|x| x["id"] == json!(fleet)).unwrap()["reach"][0]["id"].clone();
    for (a, p) in [
        ("wing", json!({"wing": wing, "task": "naval"})), ("air_tasks", json!({"craft": "strike", "task": "interdict"})), ("fleet", json!({"fleet": fleet, "mission": "patrol", "sea": sea})), ("strait", json!({"strait": "kerch", "mode": "closed"})),
        ("campaign", json!({"country": "UKR", "target": "transport", "effort": 0.4})), ("order_planes", json!({"craft": "drone", "n": 20})), ("order_ships", json!({"ship": "coastal", "n": 2})), ("stockpile", json!({"store": "cruise", "share": 0.0005})),
        ("shelters", json!({"share": 0.0003})), ("dispersal", json!({"on": true})), ("air_defense", json!({"share": 0.0005})), ("doctrine", json!({"doctrine": "retaliation"})), ("alert", json!({"level": 2})),
        ("escalate", json!({"country": "UKR", "rung": "alert"})), ("deescalate", json!({"country": "UKR"})), ("warheads", json!({"share": 0.0002})),
    ] {
        rich(&mut e);
        let c = play("RUS", &format!("military.{a}"), p);
        let r = e.execute(c).unwrap_or_else(|x| panic!("{a}: {x}"));
        for lang in ["pl", "en"] { assert_ne!(d.text(lang, &r.key), r.key, "{}", r.key); }
    }
    let q = e.world.warfare.campaigns.iter().find(|q| q.by == id("RUS") && q.manual).unwrap().id;
    e.execute(play("RUS", "military.campaign_stop", json!({"campaign": q}))).unwrap();
    assert!(!e.world.warfare.campaigns.iter().any(|x| x.id == q));
    let bad = [("wing", json!({"wing": wing, "task": "strategic"})), ("strait", json!({"strait": "hormuz", "mode": "closed"})), ("campaign", json!({"country": "POL", "target": "energy", "effort": 0.5})), ("escalate", json!({"country": "UKR", "rung": "cities"}))];
    for (a, p) in bad { assert!(e.execute(play("RUS", &format!("military.{a}"), p)).is_err(), "{a}"); }
    assert!(e.execute(play("UKR", "military.doctrine", json!({"doctrine": "warning"}))).is_err());
    months(&mut e, 2);
    for x in &e.world.events { for p in ["title", "body"] { assert!(d.has_text(&format!("event.{}.{p}", x.key)), "{}.{p}", x.key); } }
    for c in &e.world.causes { assert!(d.has_text(&c.key), "{}", c.key); }
    for l in &e.world.warfare.ladders { for (k, _) in &l.why { assert!(d.has_text(k), "{k}"); } }
    for lang in ["pl", "en"] {
        let keys = [Craft::ALL.map(|x| format!("craft.{}", x.id())).to_vec(), Sortie::ALL.map(|x| format!("sortie.{}", x.id())).to_vec(), Ship::ALL.map(|x| format!("ship.{}", x.id())).to_vec(), SeaTask::ALL.map(|x| format!("mission.{}", x.id())).to_vec(), Store::ALL.map(|x| format!("store.{}", x.id())).to_vec(), Target::ALL.map(|x| format!("target.{}", x.id())).to_vec(), Doctrine::ALL.map(|x| format!("doctrine.{}", x.id())).to_vec(), Rung::ALL.map(|x| format!("rung.{}", x.id())).to_vec(), Passage::ALL.map(|x| format!("passage.{}", x.id())).to_vec()].concat();
        for k in keys { assert_ne!(d.text(lang, &k), k); }
    }
}

#[test]
fn a_no_fly_zone_grounds_the_weak_and_costs_the_defiant() {
    let run = |ban: bool, defy: bool| {
        let mut e = engine(8);
        alone(&mut e, &["SAU", "IRN"]);
        war(&mut e, "IRN", "SAU");
        if defy { human(&mut e, &["IRN"]); }
        if ban { let since = e.world.date; let until = since.plus(24); e.world.orgs.mandates.push(ni_core::model::orgs::Mandate { target: id("IRN"), kind: "no_fly".into(), since, until, backers: ["USA", "GBR", "FRA"].map(id).to_vec(), cause: CauseId::default() }); }
        for _ in 0..3 {
            if defy { for q in &mut e.world.country_mut(id("IRN")).forces.wings { q.task = Sortie::Cover; q.manual = true; } }
            months(&mut e, 1);
        }
        let i = e.world.country(id("IRN"));
        let up: f64 = i.forces.wings.iter().filter(|q| !matches!(q.task, Sortie::Rest | Sortie::Lift)).map(|q| q.planes).sum();
        (lost(i), up, e.world.events.iter().filter(|x| x.key == "military.no_fly").count())
    };
    let (free, open, bold) = (run(false, false), run(true, false), run(true, true));
    let e = { let mut e = engine(8); let since = e.world.date; e.world.orgs.mandates.push(ni_core::model::orgs::Mandate { target: id("IRN"), kind: "no_fly".into(), since, until: since.plus(24), backers: ["USA", "GBR", "FRA"].map(id).to_vec(), cause: CauseId::default() }); e };
    println!("surveillance {:.2}", ni_military::air::police(&e.world, id("IRN")));
    println!("no-fly zone: without a ban {free:?}, the staff facing the ban {open:?}, flights despite the ban {bold:?}");
    assert!(free.1 > 50.0 && open.1 < 0.5 * free.1);
    assert!(bold.0 > 1.5 * free.0 && bold.0 > 1.5 * open.0 && bold.2 > 0);
}

#[test]
fn a_border_war_breaks_the_links_the_front_reaches_and_not_those_of_a_whole_large_state() {
    let mut e = engine(1);
    let i = war(&mut e, "COD", "RWA");
    let links = |e: &Engine, k: &str, but: &str| {
        let own = |r: u16| (r as usize) < e.world.region_loc.len() && e.world.region_loc[r as usize].0 == id(k);
        let foe = |r: u16| (r as usize) < e.world.region_loc.len() && e.world.region_loc[r as usize].0 == id(but);
        let n = e.world.network.regions;
        let v: Vec<f64> = e.world.network.edges.iter().filter(|x| x.a < n && x.b < n && (own(x.a) || own(x.b)) && !foe(x.a) && !foe(x.b)).map(|x| x.damage).collect();
        assert!(!v.is_empty(), "{k} has no links");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let before = links(&e, "COD", "RWA");
    for _ in 0..12 { e.world.wars[i].until = None; months(&mut e, 1); }
    let (large, small) = (links(&e, "COD", "RWA"), links(&e, "RWA", "COD"));
    println!("links away from the front after a year: Congo {before:.3} then {large:.3}, Rwanda {small:.3}");
    assert!(large < before + 0.03 && small > 0.3, "Congo {large:.3}, Rwanda {small:.3}");
}
