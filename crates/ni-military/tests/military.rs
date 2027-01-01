use ni_core::prelude::*;
use ni_military::{MilitarySystem, battle, book, field, front};
use ni_nations::{NationsSystem, Strategist};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn systems() -> Vec<Box<dyn System>> { vec![Box::new(NationsSystem), Box::new(MilitarySystem)] }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), systems(), Box::new(Strategist), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; c.services.points = 20.0; }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn region(k: &str) -> RegionId { data().find_region(k).unwrap() }
fn play(k: &str, action: &str, p: Value) -> Command { Command::new(id(k), Source::Editor, action, p) }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn human(e: &mut Engine, k: &str) { e.world.country_mut(id(k)).controller = Controller::Player { player: 0 }; }
fn player(k: &str) -> Viewer { Viewer { country: Some(id(k)), omniscient: false } }

fn clash(seed: u64, site: field::Site, change: impl Fn(&mut Battle)) -> Battle {
    let (cols, rows) = (18usize, 28usize);
    let b = book::book(&data());
    let mut x = Battle { id: 1, attacker: 0, seed, limit: 600, width: 36.0, depth: field::DEPTH, cols: cols as u16, rows: rows as u16, cells: field::terrain(seed, cols, rows, &site), supply: [0.9; 2], recon: [0.5; 2], command: [1.0; 2], fort: site.fort, front: field::START, ..Default::default() };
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
            for k in 0..a.pieces { let at = 3.0 + 30.0 * (i as f64 + (k as f64 + 0.5) / p) / n as f64; x.pieces.push(Piece { unit: side as u32 * 100 + i, above: book::above(&b, &unit), side, arm, x: at, y, tx: at, ty: y, men: a.men / p, full: a.men / p, soft: f[0] / p, hard: f[1] / p, armor: f[2] / p, range: a.range, speed: a.speed, skill: book::skill(&unit) / 0.8, morale: 0.65, org: 0.9, ammo: 0.9, dug: if side == 1 { 0.45 + 0.5 * site.fort } else { 0.0 }, seen: 0.3, task: if back { Task::Support } else if side == 0 { Task::Advance } else { Task::Hold }, ..Default::default() }); }
            x.men[side as usize] += a.men;
        }
    }
    change(&mut x);
    x
}
fn plain() -> field::Site { field::Site { hills: 0.05, forest: 0.1, town: 0.05, river: 0.0, low: 0.0, fort: 0.0 } }
fn finish(mut x: Battle) -> Battle { field::run(&mut x, &book::book(&data()).field, 5000); x }
fn tell(name: &str, site: impl Fn() -> field::Site, change: impl Fn(&mut Battle) + Copy) {
    let all: Vec<Battle> = (0..30).map(|s| finish(clash(s, site(), change))).collect();
    let mut why = std::collections::BTreeMap::new();
    for b in &all { *why.entry(b.verdict.as_ref().unwrap().reason.clone()).or_insert(0) += 1; }
    println!("{name}: {why:?} hours {:.0} km {:.1}", all.iter().map(|b| b.hour as f64).sum::<f64>() / 30.0, all.iter().map(|b| b.front - field::START).sum::<f64>() / 30.0);
}
fn tally(site: impl Fn() -> field::Site, change: impl Fn(&mut Battle) + Copy) -> (usize, f64, f64) {
    let all: Vec<Battle> = (0..30).map(|s| finish(clash(s, site(), change))).collect();
    (all.iter().filter(|b| b.verdict.as_ref().unwrap().winner == 0).count(), all.iter().map(|b| b.losses[0]).sum::<f64>() / 30.0, all.iter().map(|b| b.losses[1]).sum::<f64>() / 30.0)
}

#[test]
fn stronger_and_better_supplied_side_wins() {
    let even = tally(plain, |_| ());
    let strong = tally(plain, |b| for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.soft *= 1.8; p.hard *= 1.8; });
    let hungry = tally(plain, |b| { b.supply[0] = 0.1; for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.ammo = 0.35; } });
    tell("even", plain, |_| ());
    tell("hungry", plain, |b| { b.supply[0] = 0.1; for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.ammo = 0.35; } });
    println!("attacker wins out of 30: even {even:?}, strong {strong:?}, without supply {hungry:?}");
    assert!(strong.0 > even.0 && even.0 > hungry.0);
    assert!(strong.0 >= 22 && hungry.0 <= 8);
}

#[test]
fn defence_is_cheaper_in_mountains_and_towns_than_in_the_open() {
    let press = |b: &mut Battle| for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.soft *= 1.35; p.hard *= 1.35; };
    let open = tally(plain, press);
    let hills = tally(|| field::Site { hills: 0.9, forest: 0.4, ..plain() }, press);
    let town = tally(|| field::Site { town: 0.95, ..plain() }, press);
    let works = tally(|| field::Site { fort: 0.8, ..plain() }, press);
    tell("mountains", || field::Site { hills: 0.9, forest: 0.4, ..plain() }, |_| ());
    println!("open field {open:?} mountains {hills:?} town {town:?} fortifications {works:?}");
    for x in [hills, town, works] { assert!(x.0 < open.0, "wins {} against {}", x.0, open.0); assert!(x.2 / x.1 < open.2 / open.1, "loss ratio {:.2} against {:.2}", x.2 / x.1, open.2 / open.1); }
}

#[test]
fn a_dug_in_side_loses_less_and_shells_reach_it_least() {
    let rules = field::Rules { dig: field::Digging { pace: 0.0, ..book::book(&data()).field.dig.clone() }, ..book::book(&data()).field.clone() };
    let fight = |dug: bool, above: Option<f64>, hours: u32| {
        let all: Vec<Battle> = (0..30).map(|s| {
            let mut x = clash(s, plain(), |b| for p in &mut b.pieces { if p.side == 1 { p.dug = if dug { 0.8 } else { 0.0 }; p.y = if p.task == Task::Support { 26.0 } else { 13.0 + 4.0 * (p.unit & 1) as f64 }; p.ty = p.y; } if let Some(k) = above { p.above = [k; 2]; } });
            field::run(&mut x, &rules, hours);
            x
        }).collect();
        [0, 1].map(|s| all.iter().map(|b| b.losses[s]).sum::<f64>() / 30.0)
    };
    let day = |k: f64| { let (open, hole) = (fight(false, Some(k), 24), fight(true, Some(k), 24)); println!("fire from above {k}: open {open:.0?} dug in {hole:.0?}"); hole[1] / open[1] };
    let (rifles, shells) = (day(0.0), day(1.0));
    assert!(shells < rifles && rifles < 1.0, "part of the losses that is left in a position: rifles {rifles:.2} shells {shells:.2}");
    let (open, hole) = (fight(false, None, 5000), fight(true, None, 5000));
    println!("whole battle: open {open:.0?} dug in {hole:.0?}");
    assert!(hole[0] / hole[1] > open[0] / open[1]);
}

#[test]
fn guns_of_the_defender_stay_in_their_emplacements() {
    let mut x = clash(3, plain(), |_| ());
    let was: Vec<f64> = x.pieces.iter().map(|p| p.dug).collect();
    field::run(&mut x, &book::book(&data()).field, 48);
    let guns: Vec<usize> = (0..x.pieces.len()).filter(|i| x.pieces[*i].side == 1 && x.pieces[*i].task == Task::Support).collect();
    assert!(!guns.is_empty());
    for i in guns { assert!(x.pieces[i].dug > was[i], "{:.2} after {:.2}", x.pieces[i].dug, was[i]); }
}

#[test]
fn men_under_attack_do_not_walk_out_of_works() {
    let rules = &book::book(&data()).field;
    let mut x = clash(3, field::Site { fort: 0.8, ..plain() }, |_| ());
    x.plans[1].manual = true;
    field::run(&mut x, rules, 24);
    x.plans[1] = Plan { commit: true, reserve_x: 18.0, ..x.plans[1] };
    let held: Vec<(usize, f64)> = x.pieces.iter().enumerate().filter(|(_, p)| p.side == 1 && p.task == Task::Hold && p.dug > rules.dig.field && x.pieces.iter().any(|q| q.side == 0 && q.fate == Fate::Fighting && (p.x - q.x).hypot(p.y - q.y) < p.range)).map(|(i, p)| (i, p.x)).collect();
    assert!(!held.is_empty());
    field::run(&mut x, rules, 4);
    for (i, was) in held { let p = &x.pieces[i]; if p.task == Task::Hold { assert!((p.x - was).abs() < 0.01, "from {was:.1} to {:.1}", p.x); } }
}

#[test]
fn same_seed_gives_the_same_battle_however_it_is_played() {
    let whole = finish(clash(7, plain(), |_| ()));
    let mut parts = clash(7, plain(), |_| ());
    while parts.active() { field::run(&mut parts, &book::book(&data()).field, 8); }
    assert_eq!(serde_json::to_string(&whole).unwrap(), serde_json::to_string(&parts).unwrap());
    assert_ne!(whole.losses, finish(clash(8, plain(), |_| ())).losses);
}

#[test]
fn order_of_battle_looks_like_the_real_one() {
    let e = engine(1);
    let sum = |k: &str, i: usize| { let f = &e.world.country(id(k)).forces; f.units.iter().map(|u| u.gear[i]).sum::<f64>() + f.stock[i] };
    println!("tanks: USA {:.0} CHN {:.0} RUS {:.0} UKR {:.0} POL {:.0} DEU {:.0}", sum("USA", 0), sum("CHN", 0), sum("RUS", 0), sum("UKR", 0), sum("POL", 0), sum("DEU", 0));
    assert!(sum("CHN", 0) > sum("DEU", 0) * 5.0 && sum("RUS", 2) > sum("DEU", 2) * 10.0);
    for c in &e.world.countries {
        let (m, f) = (&c.military, &c.forces);
        let start = data().countries[c.id.i()].ind("mil_personnel");
        assert!((m.personnel - start).abs() < 1.0 + start * 0.001, "{} {} {}", c.iso3, m.personnel, start);
        assert!(f.units.len() <= 130 && f.units.iter().all(|u| u.men > 0.0 && u.men <= u.full * 1.01));
    }
    let front = e.world.country(id("UKR")).forces.units.iter().filter(|u| u.duty == Duty::Front).count();
    assert!(front > 40, "{front}");
}

#[test]
fn encircled_formations_collapse() {
    let mut e = engine(3);
    human(&mut e, "UKR");
    human(&mut e, "RUS");
    let pocket = region("UKR-ODE");
    let ring: Vec<RegionId> = book::book(&data()).borders[pocket.i()].iter().map(|b| b.to).filter(|r| e.world.region_loc[r.i()].0 == id("UKR")).collect();
    for c in ["MDA", "ROU"] { e.world.diplomacy.treaties.retain(|t| !t.members.contains(&id(c))); }
    for r in ring { e.world.region_mut(r).occupied_by = Some(id("RUS")); }
    e.world.network.edges.retain(|x| x.a != pocket.0 && x.b != pocket.0);
    for k in ["UKR", "RUS"] { e.world.country_mut(id(k)).forces.staff_off = true; }
    months(&mut e, 1);
    let s = e.world.warfare.sectors.iter().find(|s| s.ends[1] == pocket).unwrap().id;
    e.world.country_mut(id("UKR")).forces.units[0].battle = None;
    let c = e.world.country(id("UKR")).forces.units[0].id;
    e.execute(play("UKR", "military.move", json!({"unit": c, "sector": s}))).unwrap();
    for u in e.world.country_mut(id("UKR")).forces.units.iter_mut().take(6) { u.region = pocket; u.duty = Duty::Front; u.sector = Some(s); u.travel = 0.0; u.goal = None; u.manual = true; u.battle = None; }
    let see = |e: &Engine| { let u = e.world.country(id("UKR")).forces.units.iter().find(|u| u.id == c).cloned(); u.map(|u| (u.org, u.supply, u.ammo, u.cut)) };
    let before = see(&e).unwrap();
    months(&mut e, 3);
    let after = see(&e);
    println!("{before:?} -> {after:?}");
    assert!(after.is_none_or(|a| a.3 >= 1 && a.0 < before.0 * 0.75 && a.1 < 0.3 || a.0 < 0.3));
}

#[test]
fn mobilization_takes_time_and_costs_money() {
    let mut e = Engine::new(data(), vec![Box::new(ni_economy::Economy), Box::new(NationsSystem), Box::new(MilitarySystem)], Box::new(Strategist), 5, "pl");
    human(&mut e, "POL");
    let men = |e: &Engine| e.world.country(id("POL")).military.personnel;
    let ready = |e: &Engine| { let f = &e.world.country(id("POL")).forces; f.units.iter().map(|u| u.men).sum::<f64>() + f.other };
    months(&mut e, 1);
    let (m0, r0) = (men(&e), ready(&e));
    e.execute(play("POL", "nations.mobilize", json!({"level": "full"}))).unwrap();
    months(&mut e, 1);
    let (m1, r1) = (men(&e), ready(&e));
    months(&mut e, 7);
    let (m8, r8) = (men(&e), ready(&e));
    let paid = e.world.country(id("POL")).forces.extra_cost;
    assert!(paid > 0.0);
    println!("men {m0:.0} -> {m1:.0} -> {m8:.0}; trained {r0:.0} -> {r1:.0} -> {r8:.0}; cost {paid:.1}");
    assert!(m1 < m0 * 1.7 && m8 > m0 * 1.4 && r1 < m1);
    assert!(r8 > r0 * 1.2);
    e.execute(play("POL", "nations.mobilize", json!({"level": "peace"}))).unwrap();
    months(&mut e, 12);
    assert!(men(&e) < m8 * 0.85, "{} {}", men(&e), m8);
}

#[test]
fn harsh_occupation_breeds_more_resistance() {
    let run = |policy: &str| {
        let mut e = engine(9);
        human(&mut e, "RUS");
        for r in ["UKR-CRI", "UKR-DON", "UKR-LUH"] { let _ = e.execute(play("RUS", "military.occupation", json!({"region": r, "policy": policy}))); }
        months(&mut e, 18);
        let o = e.world.warfare.occupations.iter().find(|o| o.region == region("UKR-CRI")).cloned().unwrap();
        (o.resistance, o.collaboration)
    };
    let (mild, harsh) = (run("mild"), run("harsh"));
    println!("mild {mild:?} harsh {harsh:?}");
    assert!(harsh.0 > mild.0 + 0.15 && harsh.1 < mild.1);
}

#[test]
fn a_battle_survives_saving_and_answers_the_client() {
    let mut e = engine(11);
    human(&mut e, "UKR");
    months(&mut e, 1);
    let x = e.world.warfare.battles.iter().find(|b| b.active() && b.men[0] > 0.0 && b.men[1] > 0.0).cloned().expect("a battle under way");
    let id = x.id;
    let seen = e.query(player("UKR"), "military.battle", &json!({"battle": id})).unwrap();
    assert_eq!(seen["field"]["cells"].as_array().unwrap().len(), x.cells.len());
    assert!(seen["units"].as_array().unwrap().iter().any(|u| u["side"] == 1 && u["morale"].is_number()));
    assert!(seen["units"].as_array().unwrap().iter().filter(|u| u["side"] == 0).all(|u| u["morale"].is_null() && u["seen"].as_f64().unwrap() >= 0.25));
    let other = e.query(player("POL"), "military.battle", &json!({"battle": id})).unwrap();
    assert!(other["units"].is_null());
    e.execute(play("UKR", "military.battle_order", json!({"battle": id, "order": "artillery", "x": 10.0, "y": 12.0}))).unwrap();
    e.execute(play("UKR", "military.battle_order", json!({"battle": id, "order": "line", "y": 20.0}))).unwrap();
    e.execute(play("UKR", "military.battle_advance", json!({"battle": id, "hours": 48}))).unwrap();
    assert!(e.world.warfare.battle(id).unwrap().plans[1].manual);
    assert!(e.execute(play("POL", "military.battle_order", json!({"battle": id, "order": "retreat"}))).is_err());
    let raw = e.save().unwrap();
    let mut f = Engine::load(data(), systems(), Box::new(Strategist), &raw).unwrap();
    assert_eq!(e.fingerprint(), f.fingerprint());
    months(&mut e, 2);
    months(&mut f, 2);
    assert_eq!(e.fingerprint(), f.fingerprint());
}

#[test]
fn retreat_order_ends_the_battle_and_saves_the_army() {
    let stay = finish(clash(4, plain(), |b| { for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.soft *= 2.0; } }));
    let mut go = clash(4, plain(), |b| { for p in b.pieces.iter_mut().filter(|p| p.side == 0) { p.soft *= 2.0; } });
    go.plans[1].intent = Intent::Retreat;
    go.plans[1].manual = true;
    let go = finish(go);
    println!("{:?} {:?} losses {:.0} and {:.0}", stay.verdict, go.verdict, stay.losses[1], go.losses[1]);
    assert_eq!(go.verdict.as_ref().unwrap().winner, 0);
    assert!(go.losses[1] < stay.losses[1]);
}

#[test]
fn player_controls_the_army_and_everything_is_translated() {
    let mut e = engine(13);
    for k in ["UKR", "RUS"] { human(&mut e, k); }
    let all = e.query(player("UKR"), "military.forces", &json!({})).unwrap();
    let corps = all["corps"][0]["id"].clone();
    let fronts = e.query(player("UKR"), "military.fronts", &json!({})).unwrap();
    let s = fronts[0]["sectors"].as_array().unwrap().iter().find(|s| s["men"][1].as_f64().unwrap_or(0.0) > 0.0).unwrap()["id"].clone();
    assert!(e.query(player("POL"), "military.forces", &json!({"country": "UKR"})).is_err());
    assert_eq!(e.query(player("POL"), "military.overview", &json!({"country": "UKR"})).unwrap()["estimated"], true);
    for (a, p) in [
        ("deploy", json!({"corps": corps, "sector": s})), ("sector", json!({"sector": s, "posture": "limited"})), ("staff", json!({"on": false})), ("staff", json!({"on": true})), ("fortify", json!({"region": "UKR-KYI", "share": 0.001})),
        ("raise", json!({"arm": "infantry"})), ("disband", json!({"unit": e.world.country(id("UKR")).forces.units[3].id})),
    ] { let r = e.execute(play("UKR", &format!("military.{a}"), p)).unwrap_or_else(|x| panic!("{a}: {x}")); assert!(data().has_text(&r.key), "{}", r.key); }
    e.execute(play("RUS", "military.release", json!({"region": "UKR-LUH"}))).unwrap();
    assert!(e.world.region(region("UKR-LUH")).occupied_by.is_none());
    assert!(e.execute(play("RUS", "military.annex", json!({"region": "UKR-DON"}))).is_err());
    months(&mut e, 8);
    let d = data();
    for x in &e.world.events { for p in ["title", "body"] { assert!(d.has_text(&format!("event.{}.{p}", x.key)), "{}.{p}", x.key); } }
    for c in &e.world.causes { assert!(d.has_text(&c.key), "{}", c.key); }
    for x in e.actions().filter(|x| x.id.starts_with("military.")) { for k in [format!("action.{}", x.id), format!("action.{}.desc", x.id), format!("cause.{}", x.id), format!("result.{}", x.id)] { assert!(d.has_text(&k), "{k}"); } }
    for b in &e.world.warfare.battles { if let Some(v) = &b.verdict { assert!(d.has_text(&format!("battle.reason.{}", v.reason)), "{}", v.reason); for f in &v.factors { assert!(d.has_text(&f.0), "{}", f.0); } } for l in &b.log { assert!(d.has_text(&l.1), "{}", l.1); } }
    for o in &e.world.warfare.occupations { for f in &o.why { assert!(d.has_text(&f.0), "{}", f.0); } }
    for lang in ["pl", "en"] { for a in Arm::ALL { for k in ["arm.", "unit.brigade.", "unit.division."] { assert_ne!(d.text(lang, &format!("{k}{}", a.id())), format!("{k}{}", a.id())); } } }
}

#[test]
fn a_puppet_state_pays_and_follows() {
    let mut e = engine(15);
    e.execute(play("RUS", "nations.war", json!({"country": "GEO", "goal": "regime"}))).unwrap();
    let i = e.world.wars.len() - 1;
    human(&mut e, "GEO");
    human(&mut e, "RUS");
    e.execute(play("RUS", "nations.peace", json!({"country": "GEO", "terms": "puppet"}))).unwrap();
    let o = e.world.diplomacy.offers.iter().find(|o| o.to == id("GEO")).unwrap().id;
    e.execute(play("GEO", "nations.reply", json!({"offer": o, "accept": true}))).unwrap();
    assert!(e.world.wars[i].until.is_some());
    assert!(e.world.warfare.puppets.iter().any(|p| p.country == id("GEO") && p.master == id("RUS")));
    assert!(e.world.diplomacy.treaty(id("GEO"), id("RUS"), TreatyKind::Alliance));
    months(&mut e, 3);
    e.execute(play("RUS", "military.free_puppet", json!({"country": "GEO"}))).unwrap();
    assert!(e.world.warfare.puppets.is_empty());
}

#[test]
fn a_great_power_overruns_a_small_neighbour_but_not_in_a_week() {
    let mut e = engine(17);
    e.world.diplomacy.treaties.retain(|t| !t.members.contains(&id("GEO")));
    e.execute(play("RUS", "nations.war", json!({"country": "GEO", "goal": "regions"}))).unwrap();
    let i = e.world.wars.len() - 1;
    months(&mut e, 1);
    assert!(e.world.wars[i].until.is_none());
    months(&mut e, 30);
    let w = &e.world.wars[i];
    println!("score {:.0} peace {:?} {:?} losses {:?} gains {:?}", w.score, w.until, w.outcome, w.losses, w.front);
    assert!(w.until.is_some() && w.outcome.as_deref() != Some("white") || w.score > 25.0);
}

fn first(e: &Engine, k: &str) -> Option<u32> { let c = id(k); e.world.warfare.battles.iter().find(|b| b.active() && b.lead.contains(&c) && b.men[1 - b.attacker as usize] > 0.0).map(|b| b.id) }

#[test]
fn the_field_reports_what_happened_and_waits_for_the_player() {
    let mut e = engine(21);
    for k in ["UKR", "RUS"] { human(&mut e, k); }
    let mut n = 0;
    while first(&e, "UKR").is_none() && n < 12 { months(&mut e, 1); n += 1; }
    let b = first(&e, "UKR").expect("battle");
    let see = |e: &Engine, who: &str| e.query(player(who), "military.battle", &json!({"battle": b})).unwrap();
    let side = { let x = e.world.warfare.battle(b).unwrap(); usize::from(x.lead[1] == id("UKR")) };
    let own: Vec<Value> = see(&e, "UKR")["units"].as_array().unwrap().iter().filter(|u| u["side"] == json!(side) && !["artillery", "air_defense", "logistics"].contains(&u["arm"].as_str().unwrap())).take(4).map(|u| u["id"].clone()).collect();
    e.execute(play("UKR", "military.battle_order", json!({"battle": b, "order": "line", "y": 30.0, "units": own}))).unwrap();
    assert!(e.execute(play("UKR", "military.battle_order", json!({"battle": b, "order": "line", "y": 30.0, "units": [9999]}))).is_err());
    let list = e.world.warfare.battle(b).unwrap().pieces.iter().filter(|p| p.own.is_some()).count();
    assert_eq!(list, own.len());
    assert!(!e.world.warfare.battle(b).unwrap().plans[side].manual);
    e.execute(play("UKR", "military.battle_advance", json!({"battle": b, "hours": 24}))).unwrap();
    let v = see(&e, "UKR");
    assert!(v["events"].as_array().unwrap().iter().any(|x| x["kind"] == "fire" || x["kind"] == "shell"), "{}", v["events"]);
    assert!(!v["field"]["roads"].as_array().unwrap().is_empty() && v["held"] == true);
    let seen = |v: &Value| -> std::collections::BTreeMap<u64, (f64, f64, f64)> { v["units"].as_array().unwrap().iter().filter(|u| u["side"] != json!(side)).map(|u| (u["id"].as_u64().unwrap(), (u["x"].as_f64().unwrap(), u["y"].as_f64().unwrap(), u["seen"].as_f64().unwrap()))).collect() };
    let (one, two) = (seen(&v), seen(&see(&e, "UKR")));
    assert_eq!(one, two);
    if e.world.warfare.battle(b).unwrap().active() {
        let hour = e.world.warfare.battle(b).unwrap().hour;
        months(&mut e, 1);
        let x = e.world.warfare.battle(b).unwrap();
        assert!(x.active() && x.hour == hour);
        assert!(see(&e, "UKR")["advance_left"].as_u64().unwrap() >= 600);
    }
    let bytes = e.save().unwrap();
    let mut e = Engine::load(data(), systems(), Box::new(Strategist), &bytes).unwrap();
    e.execute(play("UKR", "military.battle_order", json!({"battle": b, "order": "auto", "units": own}))).ok();
    for _ in 0..4 { if e.world.warfare.battle(b).unwrap().active() { e.execute(play("UKR", "military.battle_advance", json!({"battle": b, "hours": 600}))).unwrap(); months(&mut e, 1); } }
    let v = see(&e, "UKR");
    assert!(!v["verdict"].is_null() && !v["units"].as_array().unwrap().is_empty() && !v["field"]["cells"].as_array().unwrap().is_empty());
}

#[test]
fn roads_speed_up_and_rivers_slow_down() {
    let run = |ways: u8, wet: bool| {
        let mut x = clash(3, plain(), |b| b.pieces.retain(|p| p.side == 0));
        x.pieces.truncate(6);
        for c in &mut x.cells { *c = if wet { field::WATER } else { field::FOREST }; }
        x.ways = vec![ways; x.cells.len()];
        for p in &mut x.pieces { p.y = 2.0; p.task = Task::Hold; }
        x.plans[0] = Plan { intent: Intent::Defend, line: 40.0, manual: true, ..Default::default() };
        x.pieces.push(Piece { side: 1, arm: Arm::Infantry, men: 900.0, full: 900.0, x: 1.0, y: 55.0, tx: 1.0, ty: 55.0, org: 0.9, ..Default::default() });
        field::run(&mut x, &book::book(&data()).field, 24);
        x.pieces[..6].iter().map(|p| p.y).sum::<f64>() / 6.0
    };
    let (road, wood, river, bridge) = (run(1, false), run(0, false), run(0, true), run(1, true));
    println!("after a day: road {road:.1} km, forest {wood:.1} km, river {river:.1} km, bridge {bridge:.1} km");
    assert!(road > 1.1 * wood && wood > 1.2 * river && bridge > 1.5 * river);
}

#[test]
fn fresh_men_and_help_from_abroad_rest_a_side_that_would_wear_down() {
    let mut e = engine(5);
    months(&mut e, 1);
    let (b, spend, ua) = (book::book(&data()), data().policy("spend_military").i(), id("UKR"));
    let i = e.world.wars.iter().position(|x| x.until.is_none() && x.defenders.contains(&ua)).unwrap();
    let month = |e: &Engine, joined: f64, aided: f64| {
        let mut w = e.world.clone();
        let c = w.country_mut(ua);
        let bill = c.policies[spend] * c.econ.m.gdp / 12.0 + c.forces.extra_cost;
        (c.forces.lost, c.forces.joined, c.forces.aided) = (10000.0, 10000.0 * joined, bill * aided);
        let was = w.wars[i].exhaustion;
        front::score(&mut w, &b, i, spend);
        front::settle(&mut w, spend, b.home.rest);
        assert!(w.country(ua).forces.aided <= (bill * (aided - 1.0)).max(0.0) && w.country(ua).forces.lost == 0.0);
        [w.wars[i].exhaustion[0] - was[0], w.wars[i].exhaustion[1] - was[1]]
    };
    let (alone, manned, helped, both) = (month(&e, 0.0, 0.0), month(&e, 1.0, 0.0), month(&e, 0.0, 1.0), month(&e, 2.0, 2.0));
    println!("a month of war, of the attacker and the defender: alone {alone:.4?}, ranks filled {manned:.4?}, cost met {helped:.4?}, twice both {both:.4?}");
    assert!(alone[1] > 0.0 && manned[1] < alone[1] && helped[1] < alone[1] && both[1] < 0.0);
    assert!([manned, helped, both].iter().all(|x| x[0] == alone[0]));
    e.world.country_mut(ua).forces.aided = 0.0;
    e.execute(play("USA", "nations.aid", json!({"country": "UKR", "share": 0.001}))).unwrap();
    let money = e.world.country(ua).forces.aided;
    e.execute(play("USA", "nations.arms", json!({"country": "UKR", "share": 0.01}))).unwrap();
    assert!(money > 0.0 && e.world.country(ua).forces.aided > money);
}

#[test]
fn a_war_under_way_starts_as_worn_as_its_own_record_makes_it() {
    let (d, ua, ru) = (data(), id("UKR"), id("RUS"));
    let typed = d.extra("nations/setup.json").unwrap();
    assert!(typed["wars"].as_array().unwrap().iter().all(|x| x["exhaustion"].is_null()));
    let mut e = engine(5);
    let b = book::book(&d);
    let i = e.world.wars.iter().position(|x| x.until.is_none() && x.attackers.contains(&ru) && x.defenders.contains(&ua)).unwrap();
    let worn = |change: &dyn Fn(&mut World)| { let mut w = e.world.clone(); change(&mut w); ni_military::wear::past(&mut w, &d, &b); w.wars[i].exhaustion };
    let now = worn(&|_| {});
    let bloodier = worn(&|w| w.wars[i].losses[0] *= 3.0);
    let shorter = worn(&|w| { let x = &mut w.wars[i]; x.since = x.since.plus(24); });
    println!("worn at the start {now:.4?}, with three times the attacker's dead and wounded {bloodier:.4?}, begun two years later {shorter:.4?}");
    assert!(now.iter().all(|x| *x > 0.0 && *x < 1.0) && now[1] > now[0]);
    assert!(bloodier[0] > now[0] && bloodier[1] == now[1]);
    assert!(shorter[0] < now[0]);
    for c in [ru, ua] {
        let f = &e.world.country(c).forces;
        assert!(f.wounded > 0.0 && f.school[..3].iter().all(|n| *n > 0.0), "nobody was in training at the start");
    }
    for c in [ru, ua] {
        let (f, had) = (&e.world.country(c).forces, d.countries[c.i()].ind("mil_personnel"));
        let men = f.units.iter().map(|u| u.men).sum::<f64>() + f.other + f.pool + f.school.iter().sum::<f64>() + f.wounded;
        assert!((men / had - 1.0).abs() < 0.001, "the wounded and the recruits are not among the men the record counts: {men:.0} of {had:.0}");
    }
    months(&mut e, 1);
    for c in [ru, ua] { assert!(e.world.country(c).forces.joined > 1000.0, "nobody joined the ranks in the first month"); }
}

fn offensive(seed: u64, ratio: f64, reserves: bool) -> Battle {
    let mut e = engine(seed);
    let (a, d) = (id("RUS"), id("UKR"));
    let ends = [region("RUS-SMO"), region("UKR-CHN")];
    let n = e.world.warfare.sectors.iter().find(|s| s.ends == ends).unwrap().id;
    let w = &mut e.world;
    for c in [a, d] { w.country_mut(c).forces.staff_off = true; }
    for s in &mut w.warfare.sectors { s.manual = [true; 2]; s.posture = [if s.id == n { Posture::Attack } else { Posture::Hold }, Posture::Hold]; }
    for r in ends { w.warfare.works.remove(&r); }
    let most = w.country(a).forces.units.iter().filter(|u| u.sector == Some(n)).map(|u| u.men).sum::<f64>() / ratio;
    let mut left = 0.0;
    for u in w.country_mut(d).forces.units.iter_mut().filter(|u| u.sector == Some(n)) { if left + u.men <= most { left += u.men; } else { u.sector = None; u.duty = Duty::Reserve; u.region = region("UKR-KYI"); } }
    months(&mut e, 1);
    let k = e.world.warfare.sector(n).unwrap().battle.expect("the offensive opens");
    e.world.country_mut(d).forces.staff_off = !reserves;
    months(&mut e, 1);
    e.world.warfare.battles.iter().find(|b| b.id == k).unwrap().clone()
}

#[test]
fn a_front_breaks_where_no_reserve_can_come_in_time() {
    for seed in 1..=3 {
        let [open, held] = [false, true].map(|r| offensive(seed, 3.5, r));
        let [a, b] = [&open, &held].map(|x| x.verdict.as_ref().unwrap());
        println!("seed {seed}: {:.0} men against {:.0}, no reserves: {} {:.0} km; against {:.0} with them: {} {:.0} km", open.men[0], open.men[1], a.reason, a.km, held.men[1], b.reason, b.km);
        assert!(a.reason == "breakthrough" && (5.6 * 30.0..20.0 * 30.0).contains(&a.km), "{} {:.0} km", a.reason, a.km);
        assert!(held.men[1] > open.men[1] && b.reason != "breakthrough" && b.km < a.km / 3.0, "{} {:.0} km", b.reason, b.km);
    }
}

#[test]
fn a_quiet_front_sends_only_what_it_can_spare() {
    let mut e = engine(3);
    let b = book::book(&data());
    let (ends, far) = ([region("RUS-SMO"), region("UKR-CHN")], region("UKR-CRI"));
    let w = &mut e.world;
    let u = w.country_mut(id("UKR")).forces.units.iter_mut().find(|u| u.duty == Duty::Reserve && u.org > 0.5).unwrap();
    u.region = far;
    let cut = u.id;
    let s = w.warfare.sectors.iter().find(|s| s.ends == ends).unwrap();
    let x = Battle { sector: s.id, war: s.war, region: ends[1], width: 48.0, ..Default::default() };
    let help = battle::help(w, &b, &x, 1);
    assert!(!help.is_empty() && help.windows(2).all(|h| h[0].hour <= h[1].hour) && help[0].hour > 0.0);
    assert!(help.iter().all(|h| w.country(h.owner).forces.units[h.unit].id != cut), "a formation on ground of the enemy cannot come");
    let power = |k: usize, n: u32| [id("RUS"), id("UKR")].map(|c| { let c = w.country(c); book::edge(c) * c.forces.units.iter().filter(|u| u.sector == Some(n) && u.duty == Duty::Front).map(|u| book::power(&b, u)).sum::<f64>() })[k];
    for q in w.warfare.sectors.iter().filter(|q| q.war == s.war) {
        let gone: f64 = help.iter().filter(|h| w.country(h.owner).forces.units[h.unit].sector == Some(q.id)).map(|h| h.power).sum();
        let (ours, theirs) = (power(1, q.id), power(0, q.id));
        println!("{} km: {theirs:.1} against {ours:.1}, can spare {gone:.1}", q.km);
        assert!(gone == 0.0 || (ours - gone) * b.field.through.hold >= theirs - 1e-6);
    }
}

#[test]
fn land_taken_is_the_ground_the_attackers_stand_on() {
    let mut x = clash(1, plain(), |_| {});
    for p in &mut x.pieces { if p.side == 0 { p.y = field::START - 1.0; } }
    assert!(field::taken(&x) == 0.0);
    let p = x.pieces.iter_mut().find(|p| p.side == 0 && !field::support(p.arm)).unwrap();
    (p.y, p.task) = (field::START + 15.0, Task::Advance);
    let lane = x.width / field::LANES as f64;
    assert!((field::taken(&x) - 15.0 * lane).abs() < 1e-9 && field::breach(&x) == lane);
}

#[test]
fn rounds_kill_by_the_people_who_still_live_there() {
    let harm = &book::book(&data()).field.harm;
    let mut e = engine(1);
    let (r, i) = (region("UKR-KHA"), 0);
    let (people, area) = (e.world.region(r).pop.total() * 1000.0, e.world.region(r).area);
    let dead = front::bomb(&mut e.world, harm, i, r, 1e5);
    assert!((dead / (0.1 * harm.kill * people / area) - 1.0).abs() < 1e-6, "{dead}");
    for b in &mut e.world.region_mut(r).pop.ages { for x in b { *x *= 0.5; } }
    let (was, left) = (e.world.region(r).damage, front::bomb(&mut e.world, harm, i, r, 1e5));
    assert!((left / dead - 0.5).abs() < 0.01, "half the people, half the dead: {left} of {dead}");
    assert!(e.world.region(r).damage > was);
}

#[test]
fn a_side_without_shells_does_less_harm() {
    let harm = |share: f64| {
        let mut e = engine(1);
        for c in ["RUS", "UKR"] { let f = &mut e.world.country_mut(id(c)).forces; f.staff_off = true; f.ammo *= share; }
        for s in &mut e.world.warfare.sectors { s.manual = [true; 2]; s.posture = [Posture::Hold; 2]; }
        let was = e.world.wars[0].civilian;
        months(&mut e, 1);
        let struck: f64 = e.world.warfare.campaigns.iter().map(|q| q.civilian).sum();
        (e.world.wars[0].civilian - was - struck, e.world.warfare.sectors.iter().map(|s| s.fired[0] + s.fired[1]).sum::<f64>())
    };
    let (full, dry) = (harm(1.0), harm(0.05));
    println!("civilians killed and rounds fired on a quiet line: {full:?}, short of shells {dry:?}");
    assert!(dry.0 < 0.9 * full.0 && dry.1 < 0.9 * full.1);
}

#[test]
fn ruins_are_repaired_with_money_and_not_under_occupation() {
    let infra = data().policy("spend_infrastructure").i();
    let left = |share: f64| {
        let mut e = engine(1);
        e.world.country_mut(id("UKR")).policies[infra] *= share;
        let (rear, lost) = (region("UKR-POL"), region("UKR-LUH"));
        let was = [rear, lost].map(|r| e.world.region(r).damage);
        front::mend(&mut e.world, book::book(&data()), infra);
        [rear, lost].iter().zip(was).map(|(r, x)| x - e.world.region(*r).damage).collect::<Vec<_>>()
    };
    let (none, some, twice) = (left(0.0), left(1.0), left(2.0));
    println!("repaired in a month without money, with Ukraine's and with twice as much: {none:?}, {some:?}, {twice:?}");
    assert!(none[0] == 0.0 && some[0] > 0.0 && (twice[0] / some[0] - 2.0).abs() < 1e-6);
    assert!(twice[1] == 0.0);
}
