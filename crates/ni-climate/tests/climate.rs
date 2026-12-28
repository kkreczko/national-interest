use ni_climate::{ClimateSystem, disaster, loss, money, stat, weather};
use ni_core::{model::climate::*, prelude::*};
use std::{collections::{BTreeMap, BTreeSet}, sync::{Arc, OnceLock}, time::Instant};
use DisasterKind::*;

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { let mut e = ni_server::new_engine(data(), seed, "pl"); e.paranoid = true; e }
fn world() -> World { static W: OnceLock<World> = OnceLock::new(); W.get_or_init(|| engine(1).world).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn region(k: &str) -> usize { data().find_region(k).unwrap().i() }
fn turn(w: &mut World, seed: u64) {
    let d = data();
    ClimateSystem.month(w, &Ctx { data: &d, seed, tick: w.date.0 as u64 * 4 + 4, systems: &[] });
    w.date = w.date.plus(1);
    w.impacts.clear();
    for c in &mut w.countries { c.econ.x.month_budget.clear(); for r in &mut c.regions { r.damage = (r.damage - 0.006).max(0.0); r.unrest *= 0.7; } }
}
fn order(e: &mut Engine, c: &str, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(id(c), Source::System, action, params)) }
fn hit(e: &mut Engine, c: &str, kind: DisasterKind, force: f64) -> u32 {
    let d = data();
    let st = ni_climate::stat(&d);
    let r = e.world.country(id(c)).capital;
    let t = loss::toll(kind, force, 1.0, &st.zones[r.i()], &disaster::place(&e.world, &d, r, 0.0));
    let now = e.world.date;
    let i = disaster::open(&mut e.world, id(c), kind, r, now, None);
    disaster::strike(&mut e.world, i, r, force, t, 0.0);
    let n = disaster::need(&e.world, &e.world.climate.disasters[i]);
    e.world.climate.disasters[i].need = n;
    e.world.climate.disasters[i].id
}
fn mean(v: &[f64]) -> f64 { v.iter().sum::<f64>() / v.len().max(1) as f64 }
fn sd(v: &[f64]) -> f64 { let m = mean(v); (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt() }
fn corr(a: &[f64], b: &[f64]) -> f64 { let (x, y) = (mean(a), mean(b)); a.iter().zip(b).map(|(p, q)| (p - x) * (q - y)).sum::<f64>() / a.len() as f64 / (sd(a) * sd(b)).max(1e-9) }
fn run(seed: u64, years: usize) -> Vec<Vec<Weather>> {
    let st = ni_climate::stat(&data());
    let c = world().climate;
    let (mut modes, mut rest, mut now) = (c.modes.clone(), c.rest.clone(), c.now.clone());
    let start = world().date;
    (1..=years * 12).map(|n| { now = weather::advance(st, seed, start.plus(n as i32), &mut modes, &mut rest, &now, 0.0); now.clone() }).collect()
}

#[test]
fn twenty_years_stay_close_to_the_norm() {
    let st = ni_climate::stat(&data());
    let v = run(3, 20);
    let first = world().date.plus(1).month() as usize - 1;
    let (mut bias, mut rain, mut spread) = (vec![], vec![], vec![]);
    for (i, z) in st.zones.iter().enumerate() {
        bias.push(mean(&v.iter().enumerate().map(|(n, x)| x[i].temp as f64 - z.t[(first + n) % 12]).collect::<Vec<_>>()));
        rain.push(v.iter().map(|x| x[i].rain as f64).sum::<f64>() / 20.0 / z.p.iter().sum::<f64>().max(30.0));
        let anomaly: Vec<f64> = v.iter().enumerate().map(|(n, x)| (x[i].temp as f64 - z.t[(first + n) % 12]) / z.ts[(first + n) % 12].max(0.1)).collect();
        spread.push(sd(&anomaly));
    }
    let worst = bias.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    println!("temperature: mean deviation {:+.2}, largest {worst:.2}, spread against data {:.2}; rainfall to norm {:.2} (from {:.2} to {:.2})", mean(&bias), mean(&spread), mean(&rain), rain.iter().copied().fold(9.0, f64::min), rain.iter().copied().fold(0.0, f64::max));
    assert!(mean(&bias).abs() < 0.25 && worst < 1.5);
    assert!((0.8..1.2).contains(&mean(&spread)));
    assert!((0.92..1.08).contains(&mean(&rain)));
    let month = |m: usize, r: usize| mean(&v.iter().enumerate().filter(|(n, _)| (first + n) % 12 == m).map(|(_, x)| x[r].temp as f64).collect::<Vec<_>>());
    for (i, z) in st.zones.iter().enumerate() {
        let lat = data().regions[i].lat;
        if lat.abs() > 28.0 { assert_eq!(month(6, i) > month(0, i), lat > 0.0, "{} {lat} {:?}", data().regions[i].id, z.t); }
    }
    let warsaw = region("POL-MZ");
    println!("Mazowsze: January {:.1}, July {:.1}", month(0, warsaw), month(6, warsaw));
    assert!((-6.0..2.0).contains(&month(0, warsaw)) && (16.0..23.0).contains(&month(6, warsaw)));
}

#[test]
fn droughts_last_and_cover_neighbours() {
    let d = data();
    let st = ni_climate::stat(&d);
    let (v, land) = (run(5, 40), world().region_loc);
    let at = |i: usize, f: &dyn Fn(&Weather) -> f64| v.iter().map(|x| f(&x[i])).collect::<Vec<f64>>();
    let odd: Vec<Vec<f64>> = (0..st.zones.len()).map(|i| at(i, &|x| (x.temp - x.temp_norm) as f64)).collect();
    let wet: Vec<Vec<f64>> = (0..st.zones.len()).map(|i| at(i, &|x| (x.rain / x.rain_norm.max(5.0)).ln().max(-3.0) as f64)).collect();
    let (mut near, mut far, mut rain) = (vec![], vec![], vec![]);
    for i in (0..st.zones.len()).step_by(7) { for j in (i + 1)..st.zones.len() {
        let km = stat::km(&st.zones[i], &st.zones[j]);
        if km < 500.0 { near.push(corr(&odd[i], &odd[j])); rain.push(corr(&wet[i], &wet[j])); } else if (9000.0..9400.0).contains(&km) { far.push(corr(&odd[i], &odd[j]).abs()); }
    } }
    let memory = mean(&(0..st.zones.len()).step_by(5).map(|i| { let x = at(i, &|x| x.dry as f64); corr(&x[1..], &x[..x.len() - 1]) }).collect::<Vec<_>>());
    let (mut longest, mut widest) = (0, (0, 0));
    let (mut length, mut runs) = (vec![0; st.zones.len()], vec![]);
    for x in &v {
        let mut lands: BTreeMap<CountryId, usize> = BTreeMap::new();
        for i in 0..st.zones.len() { if x[i].dry > 1.35 && st.zones[i].p.iter().sum::<f64>() >= 120.0 { length[i] += 1; *lands.entry(land[i].0).or_default() += 1; } else if length[i] > 0 { runs.push(length[i] as f64); length[i] = 0; } }
        longest = longest.max(length.iter().copied().max().unwrap());
        if lands.len() > widest.0 { widest = (lands.len(), lands.values().sum()); }
    }
    println!("neighbours: temperature {:.2}, rainfall {:.2}; on the other side of the world {:.2}; drought memory {memory:.2}; lasts on average {:.1} months, longest {longest}; widest {widest:?} (countries, regions)", mean(&near), mean(&rain), mean(&far), mean(&runs));
    assert!(mean(&near) > 0.65 && mean(&rain) > 0.4 && mean(&far) < 0.2);
    assert!(memory > 0.5 && longest >= 6 && widest.0 >= 5);
}

#[test]
fn same_seed_same_world_also_after_loading() {
    let (mut a, mut b) = (engine(11), engine(11));
    for _ in 0..3 { a.step_month(&[]); b.step_month(&[]); }
    assert_eq!(a.fingerprint(), b.fingerprint());
    let mut c = Engine::load(data(), ni_server::systems(), ni_server::brain(), &a.save().unwrap()).unwrap();
    for _ in 0..3 { a.step_month(&[]); c.step_month(&[]); }
    assert_eq!(serde_json::to_string(&a.world.climate).unwrap(), serde_json::to_string(&c.world.climate).unwrap());
    assert_eq!(a.fingerprint(), c.fingerprint());
    let mut other = engine(12);
    other.step_month(&[]);
    assert_ne!(serde_json::to_string(&other.world.climate.now).unwrap(), serde_json::to_string(&engine(11).world.climate.now).unwrap());
}

#[test]
fn neutral_climate_changes_nothing() {
    let mut calm = engine(4);
    calm.world.climate.calm = true;
    let mut list = ni_server::systems();
    let all = list.len();
    list.retain(|s| s.id() != "climate");
    assert_eq!(list.len() + 1, all);
    let mut without = Engine::new(data(), list, ni_server::brain(), 4, "pl");
    for _ in 0..4 { calm.step_month(&[]); without.step_month(&[]); }
    calm.world.climate = Climate::default();
    without.world.climate = Climate::default();
    assert_eq!(calm.fingerprint(), without.fingerprint());
    assert_eq!(Climate::default().effect(RegionId(0)), Effects::default());
    assert!(Effects::default().items().iter().all(|x| x.1 == 1.0));
}

#[test]
fn old_saves_without_climate_still_load() {
    let e = engine(6);
    let mut v = serde_json::to_value(&e.world).unwrap();
    v.as_object_mut().unwrap().remove("climate");
    let mut w: World = serde_json::from_value(v).unwrap();
    assert!(w.climate.now.is_empty());
    turn(&mut w, 6);
    assert_eq!(w.climate.now.len(), data().regions.len());
}

#[test]
fn actions_move_money_and_never_create_it() {
    let mut e = engine(2);
    let g = hit(&mut e, "POL", Flood, 2.5);
    let q = hit(&mut e, "UKR", Earthquake, 7.2);
    let r = EntityRef::Region(e.world.country(id("POL")).capital);
    let sum = |e: &Engine| -> Vec<f64> { e.world.countries.iter().map(|c| c.econ.ledger.issued()).collect() };
    let gov = |e: &Engine, k: &str| { let c = &e.world.country(id(k)).econ; c.ledger.balance(c.gov) };
    let before = sum(&e);
    let try_it = |e: &mut Engine, action: &str, params: Value| {
        let cost = e.preview(&Command::new(id("POL"), Source::System, action, params.clone())).unwrap_or_else(|x| panic!("{action}: {x}")).cost.money;
        let had = gov(e, "POL");
        order(e, "POL", action, params).unwrap_or_else(|x| panic!("{action}: {x}"));
        e.check().unwrap();
        (cost, had - gov(e, "POL"))
    };
    for (a, p) in [("climate.evacuate", json!({"region": r, "share": 0.6})), ("climate.army", json!({"disaster": g, "troops": 5.0})), ("climate.relief", json!({"disaster": g, "budget": 0.0005})), ("climate.aid", json!({"disaster": q, "budget": 0.0002}))] {
        let (cost, paid) = try_it(&mut e, a, p);
        println!("{a}: announced {cost:.1}, from the budget {paid:.1}");
        assert!(cost > 0.0 && (cost - paid).abs() < 0.01 * cost + 1e-3, "{a} {cost} {paid}");
    }
    for (a, p) in [("climate.rebuild", json!({"region": r, "budget": 0.001, "months": 6})), ("climate.prepare", json!({"kind": "levees", "level": 0.9})), ("climate.appeal", json!({"disaster": g})), ("climate.message", json!({"disaster": g, "tone": "truth"})), ("climate.investigate", json!({"disaster": g}))] { let (_, paid) = try_it(&mut e, a, p); assert!(paid.abs() < 1e-6, "{a} {paid}"); }
    assert_eq!(sum(&e), before);
    let ours = gov(&e, "UKR");
    let d = data();
    let i = e.world.climate.disasters.iter().position(|x| x.id == q).unwrap();
    let sent = money::abroad(&mut e.world, &d, i, id("DEU"), 10.0);
    assert!(sent > 0.0 && (gov(&e, "UKR") - ours).abs() < 1e-3);
    e.check().unwrap();
    for _ in 0..3 { turn(&mut e.world, 2); e.check().unwrap(); }
    assert_eq!(sum(&e), before);
}

#[test]
fn preparation_cuts_losses() {
    let d = data();
    let st = ni_climate::stat(&d);
    let mut w = world();
    let mut both = |k: &str, kind: DisasterKind| -> [loss::Toll; 2] {
        let r = w.country(id(k)).capital;
        [0.1, 0.9].map(|l| {
            let x = &mut w.climate.works[r.i()];
            x.levees.level = l;
            x.reservoirs.level = l;
            let c = &mut w.climate.care[id(k).i()];
            c.rescue.level = l;
            c.warning.level = l;
            let p = disaster::place(&w, &d, r, if l > 0.5 { 0.5 } else { 0.05 });
            let force = if kind == Flood { 4.0 - loss::guard(&p) } else if kind == Earthquake { 7.2 } else { 1.5 };
            loss::toll(kind, force, 1.0, &st.zones[r.i()], &p)
        })
    };
    for (k, kind) in [("BGD", Flood), ("DEU", Flood), ("PHL", Hurricane), ("TUR", Earthquake), ("IND", HeatWave), ("GRC", Wildfire)] {
        let [bad, good] = both(k, kind);
        println!("{k} {}: dead {:.0} -> {:.0}, losses {:.4} -> {:.4}", kind.id(), bad.dead, good.dead, bad.damage, good.damage);
        assert!(good.dead < bad.dead * 0.85 && good.damage <= bad.damage, "{k} {kind:?}");
    }
    let years = |l: f64| {
        let mut w = world();
        for x in &mut w.climate.works { x.levees = Level { level: l, base: l, goal: l, cause: None }; x.reservoirs = x.levees; }
        for x in &mut w.climate.care { x.rescue = Level { level: l, base: l, goal: l, cause: None }; x.warning = x.rescue; }
        let mut all: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
        for _ in 0..60 { turn(&mut w, 8); for g in w.climate.disasters.iter().filter(|g| !matches!(g.kind, Epidemic | Accident)) { all.insert(g.id, (g.dead, g.loss / w.country(g.country).econ.m.fx)); } }
        all.values().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    };
    let (bad, good) = (years(0.15), years(0.85));
    println!("5 years of the same weather: dead {:.0} -> {:.0}, losses m USD {:.0} -> {:.0}", bad.0, good.0, bad.1, good.1);
    assert!(good.0 < bad.0 * 0.75 && good.1 < bad.1 * 0.9);
}

#[test]
fn help_and_speed_matter() {
    let play = |help: bool| {
        let mut e = engine(9);
        let g = hit(&mut e, "PHL", Hurricane, 3.0);
        if help { for (a, p) in [("army", json!({"disaster": g, "troops": 30.0})), ("relief", json!({"disaster": g, "budget": 0.004}))] { order(&mut e, "PHL", &format!("climate.{a}"), p).unwrap(); } }
        for _ in 0..5 { turn(&mut e.world, 9); }
        let x = e.world.climate.find(g).unwrap();
        (x.dead, x.displaced, x.grade)
    };
    let (none, helped) = (play(false), play(true));
    println!("without help {none:?}, with help {helped:?}");
    assert!(helped.0 < none.0 && helped.1 < none.1 && helped.2 > none.2 + 0.05);
}

#[test]
fn quarantine_slows_an_epidemic() {
    let play = |level: f64| {
        let d = data();
        let mut w = world();
        let mut fresh = vec![];
        let now = w.date;
        let r = w.country(id("FRA")).capital;
        disaster::seed(&mut w, r, (900_000, 2.6, 0.002), 5.0, now, &mut fresh);
        let g = fresh[0];
        w.climate.disasters.iter_mut().find(|x| x.id == g).unwrap().measures = level;
        for _ in 0..8 { let ctx = Ctx { data: &d, seed: 1, tick: w.date.0 as u64 * 4 + 4, systems: &[] }; disaster::ongoing(&mut w, &ctx, ni_climate::stat(&d)); w.date = w.date.plus(1); }
        w.climate.find(g).unwrap().dead
    };
    let (open, shut) = (play(0.0), play(0.8));
    println!("dead without quarantine {open:.0}, with quarantine {shut:.0}");
    assert!(open > 500.0 && shut < open * 0.3);
}

#[test]
fn foreign_help_is_asked_for_offered_and_accepted() {
    let mut e = engine(13);
    let g = hit(&mut e, "PHL", Earthquake, 7.8);
    e.world.country_mut(id("PHL")).controller = Controller::Player { player: 0 };
    order(&mut e, "PHL", "climate.appeal", json!({"disaster": g})).unwrap();
    turn(&mut e.world, 13);
    let list: Vec<AidOffer> = e.world.climate.find(g).unwrap().offers.clone();
    println!("offers: {:?}", list.iter().map(|o| (data().countries[o.from.i()].iso3.clone(), o.amount)).collect::<Vec<_>>());
    assert!(list.len() >= 3);
    let (a, b) = (list[0].from, list[1].from);
    let me = id("PHL");
    let (sa, sb) = (e.world.diplomacy.score(me, a), e.world.diplomacy.score(me, b));
    let iso = |c: CountryId| data().countries[c.i()].iso3.clone();
    order(&mut e, "PHL", "climate.answer", json!({"disaster": g, "country": iso(a), "accept": true})).unwrap();
    order(&mut e, "PHL", "climate.answer", json!({"disaster": g, "country": iso(b), "accept": false})).unwrap();
    assert!(e.world.climate.find(g).unwrap().foreign > 0.0);
    assert!(e.world.diplomacy.score(me, a) > sa && e.world.diplomacy.score(me, b) < sb);
    assert!(order(&mut e, "PHL", "climate.answer", json!({"disaster": g, "country": iso(a), "accept": true})).is_err());
    e.check().unwrap();
}

#[test]
fn lies_about_victims_can_come_out() {
    let mut e = engine(21);
    let g = hit(&mut e, "TUR", Earthquake, 7.6);
    order(&mut e, "TUR", "climate.message", json!({"disaster": g, "tone": "silence"})).unwrap();
    let see = |e: &Engine, c: &str| e.query(Viewer { country: Some(id(c)), omniscient: false }, "climate.disasters", &json!({"id": g})).unwrap()["active"][0].clone();
    let (own, other) = (see(&e, "TUR"), see(&e, "GRC"));
    assert!(own["dead"].as_f64().unwrap() > 5.0 * other["dead"].as_f64().unwrap());
    assert!(own["response"].is_object() && other["response"].is_null() && other["stolen"].is_null());
    let op = e.world.climate.find(g).unwrap().op.unwrap();
    let known = &e.world.ops[op.0 as usize].insiders;
    assert!(!known.is_empty() && known.iter().all(|x| e.world.person(x.person).country == id("TUR")));
    let trust = e.world.climate.care[id("TUR").i()].trust;
    e.world.ops[op.0 as usize].published = serde_json::from_value(json!(0)).ok();
    assert!(e.world.ops[op.0 as usize].published.is_some());
    let d = data();
    money::secrets(&mut e.world, &Ctx { data: &d, seed: 21, tick: 1, systems: &[] });
    assert!(e.world.climate.find(g).unwrap().revealed && e.world.climate.care[id("TUR").i()].trust < trust);
    assert!(e.world.events.iter().any(|x| x.key == "climate.cover_up"));
    assert_eq!(see(&e, "GRC")["dead"], see(&e, "TUR")["dead"]);
}

#[test]
fn only_a_tempted_person_steals_aid() {
    let d = data();
    let play = |greed: f64, honest: f64| {
        let mut e = engine(5);
        let c = id("NGA");
        for p in e.world.people.iter_mut().filter(|p| p.country == c) { p.traits.greed = greed; p.traits.integrity = honest; }
        let g = hit(&mut e, "NGA", Flood, 3.0);
        order(&mut e, "NGA", "climate.relief", json!({"disaster": g, "budget": 0.001})).unwrap();
        e.check().unwrap();
        e
    };
    let honest = play(0.2, 0.9);
    assert!(honest.world.climate.disasters.iter().all(|g| g.thief.is_none() && g.stolen == 0.0));
    let mut e = play(1.0, 0.05);
    let g = e.world.climate.disasters.last().unwrap().clone();
    let (p, n) = g.thief.expect("nobody stole");
    let s = &e.world.person(p).secrets[n as usize];
    println!("{} stole {:.1} of {:.1}: {}", e.world.name(&d, EntityRef::Person(p), "pl"), g.stolen, g.spent, e.world.render(&d, "pl", "secret.disaster_aid", &s.args));
    assert!(g.stolen > 0.0 && g.stolen < g.spent * 0.31 && s.key == "disaster_aid" && !s.public);
    let i = d.policy("judicial_independence").i();
    e.world.country_mut(id("NGA")).policies[i] = 1.0;
    e.world.person_mut(p).traits.cunning = 0.0;
    order(&mut e, "NGA", "climate.investigate", json!({"disaster": g.id})).unwrap();
    money::secrets(&mut e.world, &Ctx { data: &d, seed: 5, tick: 1, systems: &[] });
    assert!(e.world.person(p).secrets[n as usize].public && e.world.events.iter().any(|x| x.key == "climate.probe_found"));
    e.check().unwrap();
}

#[test]
fn a_failed_harvest_leads_to_an_export_ban_bill() {
    let mut e = engine(3);
    let c = id("IND");
    let ban = |e: &Engine| e.candidates(c).into_iter().find(|x| x.key == "option.climate.food_ban");
    assert!(ban(&e).is_none());
    hit(&mut e, "IND", Drought, 1.5);
    let regions: Vec<usize> = e.world.country(c).regions.iter().map(|r| r.id.i()).collect();
    for i in regions { e.world.climate.effects[i].crops = 0.7; }
    println!("harvest {:.2}", ni_climate::harvest(&e.world, ni_climate::stat(&e.data), c));
    let x = ban(&e).expect("the government does not consider an export ban");
    let bills = e.world.country(c).politics.bills.len();
    e.execute(Command::new(c, Source::Algorithm, &x.action, x.params)).unwrap();
    assert_eq!(e.world.country(c).politics.bills.len(), bills + 1);
}

#[test]
fn queries_answer_and_hide_foreign_details() {
    let mut e = engine(1);
    for _ in 0..3 { e.step_month(&[]); }
    let v = Viewer { country: Some(id("POL")), omniscient: false };
    let map = e.query(v, "climate.map", &json!({})).unwrap();
    for k in ["temp", "rain", "drought", "crops", "hazard", "warning", "damage"] { let x = map["layers"][k].as_array().unwrap(); assert_eq!(x.len(), data().regions.len()); assert!(x.iter().all(|x| x.is_number()), "{k}"); }
    assert_eq!(e.query(v, "climate.map", &json!({"layer": "temp"})).unwrap()["layers"].as_object().unwrap().len(), 1);
    assert!(e.query(v, "climate.map", &json!({"layer": "x"})).is_err());
    let r = e.query(v, "climate.region", &json!({"region": "POL-MZ"})).unwrap();
    assert!(r["works"]["levees"]["goal"].is_number() && r["effects"]["crops"].is_number());
    assert!(e.query(v, "climate.region", &json!({"region": "DEU-BE"})).is_err() || e.query(v, "climate.region", &json!({"region": "DEU-BE"})).unwrap()["works"]["levees"]["goal"].is_null());
    let (own, other) = (e.query(v, "climate.preparedness", &json!({})).unwrap(), e.query(v, "climate.preparedness", &json!({"country": "DEU"})).unwrap());
    assert!(own["trust"].is_number() && other["trust"].is_null() && other["kinds"][0]["goal"].is_null());
    let f = e.query(v, "climate.forecast", &json!({})).unwrap();
    assert_eq!(f["regions"].as_array().unwrap().len(), e.world.country(id("POL")).regions.len());
    for m in ["map", "region", "disasters", "preparedness", "forecast"] {
        let t = Instant::now();
        let x = e.query(v, &format!("climate.{m}"), &json!({"region": "POL-MZ"})).unwrap();
        println!("climate.{m}: {:?}, {} kB", t.elapsed(), x.to_string().len() / 1000);
    }
}

#[test]
fn better_warnings_miss_less() {
    let q = |k, x| ni_climate::sigma(k, x);
    assert!(q(Flood, 0.9) < 0.5 * q(Flood, 0.1));
    let play = |level: f64| {
        let mut w = world();
        for c in &mut w.climate.care { c.warning = Level { level, base: level, goal: level, cause: None }; }
        let (mut right, mut wrong) = (0.0, 0.0);
        for _ in 0..120 {
            turn(&mut w, 17);
            let d = data();
            let st = ni_climate::stat(&d);
            for x in w.climate.warnings.iter().filter(|x| x.kind == Flood) {
                let real = disaster::guess_force(Flood, &w.climate.next[x.region.i()], &st.zones[x.region.i()], &disaster::place(&w, &d, x.region, 0.0)) > 0.0;
                if real { right += 1.0; } else { wrong += 1.0; }
            }
        }
        (right, wrong)
    };
    let (bad, good) = (play(0.05), play(0.95));
    println!("warnings true/false: weak system {bad:?}, good {good:?}");
    assert!(good.0 / (good.0 + good.1) > bad.0 / (bad.0 + bad.1) + 0.1);
}

#[test]
fn great_disasters_are_as_frequent_as_in_history() {
    let years = 40;
    let (mut n, mut spent) = (BTreeMap::<&str, Vec<f64>>::new(), 0.0);
    for seed in [1, 2] {
        let mut w = world();
        let mut all: BTreeMap<u32, (DisasterKind, f64)> = BTreeMap::new();
        let t = Instant::now();
        for _ in 0..years * 12 { turn(&mut w, seed); for g in &w.climate.disasters { all.insert(g.id, (g.kind, g.dead)); } }
        spent += t.elapsed().as_secs_f64();
        for (k, x) in all.values() { n.entry(k.id()).or_default().push(*x); }
    }
    let y = 2.0 * years as f64;
    let over = |k: &str, x: f64| n[k].iter().filter(|d| **d >= x).count() as f64 / y;
    let dead = |k: &str| n[k].iter().sum::<f64>() / y;
    for (k, v) in &n { println!("{k:11} per year {:5.1}, from 100 dead {:5.2}, from 1000 {:5.2}, from 10000 {:5.2}, dead per year {:8.0}", v.len() as f64 / y, over(k, 100.0), over(k, 1000.0), over(k, 10000.0), dead(k)); }
    println!("earthquakes in the NOAA catalogue 1965-2024: from 100 dead 2.67, from 1000 1.05, from 10000 0.30 per year; module {:.3} s per year", spent / y);
    assert!((1.8..5.5).contains(&over("earthquake", 100.0)));
    assert!((0.6..1.8).contains(&over("earthquake", 1000.0)));
    assert!((0.03..0.6).contains(&over("earthquake", 10000.0)));
    let nature: f64 = ["earthquake", "flood", "hurricane", "heat_wave", "cold_wave", "wildfire", "drought"].iter().map(|k| dead(k)).sum();
    println!("dead from natural hazards per year {nature:.0}, in the EM-DAT database 2000-2019 about 61500 on average");
    assert!((15000.0..120000.0).contains(&nature));
    if !cfg!(debug_assertions) { assert!(spent / y < 1.5, "{}", spent / y); }
}

#[test]
fn governments_react_by_themselves() {
    let mut e = engine(31);
    for _ in 0..12 { e.step_month(&[]); }
    let n = |k: &str| e.world.causes.iter().filter(|c| c.key == format!("cause.climate.{k}")).count();
    println!("aid {}, army {}, preparations {}, evacuations {}, requests {}", n("relief"), n("army"), n("prepare"), n("evacuate"), n("appeal"));
    assert!(n("relief") > 5 && n("army") > 2 && n("prepare") > 20);
    let q = e.query(Viewer { country: None, omniscient: true }, "people.newspaper", &json!({"country": "POL"})).unwrap();
    assert!(q["articles"].as_array().unwrap().len() > 5);
    let used: Vec<String> = e.world.events.iter().filter(|x| x.key.starts_with("climate.")).take(400).flat_map(|x| ["title", "body"].map(|p| e.world.render(&data(), "pl", &format!("event.{}.{p}", x.key), &x.args))).collect();
    assert!(used.iter().all(|x| !x.contains('{') && !x.starts_with("event.")), "{:?}", used.iter().find(|x| x.contains('{') || x.starts_with("event.")));
}

#[test]
fn every_text_exists_in_both_languages() {
    let d = data();
    let mut missing = BTreeSet::new();
    let mut need = |k: String| if !d.has_text(&k) { missing.insert(k); };
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let s = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for lit in s.split('"').skip(1).step_by(2) {
            if !lit.contains('.') || lit.ends_with('.') || !lit.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_') { continue; }
            match lit.split('.').next().unwrap() { "warn" | "why" | "cause" | "result" | "option" | "secret" => need(lit.into()), _ => {} }
            if s.contains(&format!("i, \"{lit}\"")) || s.contains(&format!("Event::new(\"{lit}\"")) { need(format!("event.{lit}.title")); need(format!("event.{lit}.body")); }
        }
        for lit in s.split("add(\"").skip(1).filter_map(|x| x.split('"').next()) { need(format!("option.climate.{lit}")); }
        for lit in s.split("fx(\"").skip(1).filter_map(|x| x.split('"').next()) { need(format!("effect.{lit}")); }
    }
    for a in ClimateSystem.actions(&data()) {
        need(format!("action.{}", a.id));
        need(format!("action.{}.desc", a.id));
        let short = a.id.split('.').nth(1).unwrap();
        for p in &a.params {
            if !d.has_text(&format!("param.{}.{}", a.id, p.id)) && !client_has(&p.id) { need(format!("param.{}", p.id)); }
            if let ParamKind::Choice { options } = &p.kind { for o in options { need(format!("choice.{short}.{}.{o}", p.id)); } }
        }
        if short != "message" && short != "answer" { need(format!("cause.climate.{short}")); need(format!("result.climate.{short}")); }
    }
    for k in DisasterKind::ALL.map(DisasterKind::id) { for t in ["disaster.", "cause.climate.", "climate.cover.title."] { need(format!("{t}{k}")); } need(format!("event.climate.start.{k}.title")); need(format!("event.climate.start.{k}.body")); }
    for k in money::KINDS { need(format!("climate.prepare.{}", k.0)); }
    for t in ["truth", "calm", "silence"] { need(format!("result.climate.message_{t}")); need(format!("cause.climate.message_{t}")); if t != "truth" { need(format!("climate.cover.{t}")); } }
    for (k, _) in Effects::default().items() { need(format!("climate.effect.{k}")); }
    for k in ["temp", "temp_anomaly", "rain", "rain_anomaly", "soil", "drought", "crops", "river", "hazard", "warning", "damage"] { need(format!("climate.layer.{k}")); }
    for k in ["epidemic_grows", "toll", "confession", "truth", "quarantine", "quarantine_end", "probe_neglect", "probe_clean"] { need(format!("event.climate.{k}.title")); need(format!("event.climate.{k}.body")); }
    need("budget.climate".into());
    need("story.disaster_aid".into());
    assert!(missing.is_empty(), "missing: {missing:#?}");
}
fn client_has(p: &str) -> bool {
    ["pl", "en"].iter().all(|l| std::fs::read_dir(format!("{}/../../client/i18n/{l}", env!("CARGO_MANIFEST_DIR"))).unwrap().any(|f| std::fs::read_to_string(f.unwrap().path()).unwrap().contains(&format!("\"param.{p}\""))))
}

#[test]
fn a_warmer_world_grows_less_and_takes_lives() {
    let d = data();
    let st = ni_climate::stat(&d);
    let (cool, mut hot) = (world(), world());
    let mut cool = cool;
    hot.climate.warming += 3.0;
    for _ in 0..24 { turn(&mut cool, 1); turn(&mut hot, 1); hot.climate.warming = hot.climate.warming.max(cool.climate.warming + 3.0); }
    let yields = |w: &World, k: &str, f: &dyn Fn(&Effects) -> f32| { let r = &w.country(id(k)).regions; mean(&r.iter().map(|r| f(&w.climate.effects[r.id.i()]) as f64).collect::<Vec<_>>()) };
    for k in ["POL", "IND", "USA", "BRA", "EGY"] {
        let grain = yields(&hot, k, &|e| e.crops * e.grain) / yields(&cool, k, &|e| e.crops * e.grain);
        let rice = yields(&hot, k, &|e| e.rice) / yields(&cool, k, &|e| e.rice);
        println!("{k}: grain {grain:.3}, rice {rice:.3}, heat {:?}, sweat {:?}", hot.climate.heat[id(k).i()], hot.country(id(k)).econ.x.sweat);
        assert!(grain < 0.93 && rice < 1.0);
    }
    let of = |w: &World, k: &str| w.climate.heat[id(k).i()];
    assert!(of(&hot, "IND").dead > 20.0 * of(&hot, "DEU").dead && of(&hot, "IND").lost > 0.03);
    assert!(of(&cool, "IND").dead < 0.1 * of(&hot, "IND").dead);
    let body = &hot.country(id("IND")).society.ills.body;
    let risk = |band: usize, cause: &str| body.hot[band][CAUSES.iter().position(|x| *x == cause).unwrap()];
    println!("IND deaths by cause on hot days, at 25 {:.3?}, at 75 {:.3?}", body.hot[5], body.hot[15]);
    assert!(risk(15, "lungs") > 3.0 * risk(15, "cancer") && risk(5, "injury") > 2.0 * risk(15, "injury") && risk(5, "injury") < 1.5);
    let (mut all, mut n) = (0.0, 0.0);
    for c in &cool.countries { let p = c.population(); all += p * cool.climate.heat[c.id.i()].hours / (1.0 - 11f64.powi(24) / 12f64.powi(24)); n += p; }
    println!("hours lost in the world at the start {:.4}, zones {}", all / n, st.zones.len());
    assert!((0.012..0.035).contains(&(all / n)));
}
