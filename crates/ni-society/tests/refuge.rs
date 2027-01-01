use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e
}
const FOUGHT: f64 = 0.51;
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn wreck(e: &mut Engine, k: &str, hit: f64) {
    let n = e.world.country(id(k)).regions.len();
    for (i, r) in e.world.country_mut(id(k)).regions.iter_mut().enumerate() {
        if n > 2 && i % 3 == 0 { r.damage = 0.0; continue; }
        r.damage = hit;
        r.unrest = (r.unrest + 0.3 * hit).min(1.0);
    }
}
fn hosts(e: &Engine, k: &str) -> Vec<(String, f64)> {
    let from = id(k);
    let mut v: Vec<(String, f64)> = e.world.countries.iter().filter_map(|c| c.society.refuge.hosted.iter().find(|x| x.0 == from).map(|x| (c.iso3.clone(), x.1))).filter(|x| x.1 > 1e-4).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}
fn fled(e: &Engine, k: &str) -> [f64; 2] {
    let r = &e.world.country(id(k)).society.refuge;
    [r.displaced, r.abroad() - e.world.countries.iter().map(|c| c.society.refuge.early(id(k))).sum::<f64>()]
}
fn got(e: &Engine, host: &str, from: &str) -> f64 {
    e.world.country(id(host)).society.refuge.hosted.iter().find(|x| x.0 == id(from)).map_or(0.0, |x| x.1)
}

#[test]
fn a_war_pushes_people_out_in_step_with_the_fighting() {
    let run = |hit: f64| {
        let mut e = engine(31);
        for _ in 0..18 { wreck(&mut e, "POL", hit); months(&mut e, 1); }
        let c = e.world.country(id("POL"));
        (c.society.refuge.abroad(), c.society.refuge.displaced, hosts(&e, "POL"))
    };
    let (small, _, _) = run(0.3);
    let (big, inside, who) = run(0.8);
    println!("moderate damage {small:.0}k, heavy damage {big:.0}k, displaced at home {inside:.0}k\nhosts: {:?}", &who[..who.len().min(6)]);
    assert!(big > small * 1.8 && small > 0.0, "{small} {big}");
    assert!(inside > 0.0 && big > 300.0, "{inside} {big}");
    let names: Vec<&str> = who.iter().map(|x| x.0.as_str()).collect();
    assert!(names[..4].iter().any(|k| ["DEU", "CZE", "SVK", "UKR", "BLR", "LTU", "AUT", "HUN"].contains(k)), "{names:?}");
}

#[test]
fn a_closed_border_bends_the_stream_to_the_others() {
    let run = |shut: bool| {
        let mut e = engine(32);
        for _ in 0..14 {
            if shut { e.world.country_mut(id("DEU")).society.refuge.closed = 0.9; }
            wreck(&mut e, "POL", 0.5);
            months(&mut e, 1);
        }
        (got(&e, "DEU", "POL"), e.world.country(id("POL")).society.refuge.abroad())
    };
    let (open_pl, open_all) = run(false);
    let (shut_pl, shut_all) = run(true);
    println!("open border: DEU {open_pl:.0}k of {open_all:.0}k; closed: DEU {shut_pl:.0}k of {shut_all:.0}k");
    assert!(shut_pl < open_pl * 0.4, "{shut_pl} {open_pl}");
    assert!(shut_all > open_all * 0.75, "closing one border does not stop the flight: {shut_all} {open_all}");
}

#[test]
fn after_the_peace_part_of_them_go_home() {
    let mut e = engine(33);
    for _ in 0..12 { wreck(&mut e, "POL", 0.55); months(&mut e, 1); }
    let fled = e.world.country(id("POL")).society.refuge.abroad();
    for r in &mut e.world.country_mut(id("POL")).regions { r.damage = 0.0; r.unrest = 0.1; }
    months(&mut e, 24);
    let c = e.world.country(id("POL"));
    let (left, back) = (c.society.refuge.abroad(), c.society.refuge.back_y);
    println!("{fled:.0}k fled, after two years of peace {left:.0}k are still abroad, {back:.0}k returned in the last year");
    assert!(fled > 0.0 && left < fled * 0.8 && left > 0.0, "{fled} {left}");
    assert!(back > 0.0);
}

#[test]
fn hosting_costs_money_strains_the_country_and_can_be_steered() {
    let mut e = engine(34);
    for _ in 0..16 { wreck(&mut e, "POL", 0.7); months(&mut e, 1); }
    let pl = e.world.country(id("DEU"));
    println!("Germany: guests {:.0}k, strain {:.2}, cost {:.1}", pl.society.refuge.guests(), pl.society.refuge.strain, pl.society.refuge.cost);
    assert!(pl.society.refuge.guests() > 0.0 && pl.society.refuge.strain > 0.0);
    let before = e.world.country(id("DEU")).society.refuge.strain;
    let order = Command::new(id("DEU"), Source::Player, "society.refugees", json!({"method": "camps", "budget": 0.004}));
    let said = e.preview(&order).unwrap().cost.money;
    let keep = data().extra("conflict/displacement.json").unwrap()["keep"]["camps"].as_f64().unwrap();
    let de = e.world.country(id("DEU"));
    let due = de.econ.m.gdp / de.population() * de.society.refuge.guests() * keep * (0.004 / 0.006) / 12.0;
    println!("better reception costs {said:.1} a month more where the bill gives {due:.1}");
    assert!((said / due - 1.0).abs() < 1e-6);
    e.execute(order).unwrap();
    months(&mut e, 10);
    let after = e.world.country(id("DEU"));
    println!("after support: strain {:.2} (was {before:.2}), housing {:.2}, cost {:.1}", after.society.refuge.strain, after.society.refuge.camps, after.society.refuge.cost);
    assert!(after.society.refuge.camps > 0.5 && after.society.refuge.cost > 0.0);
    let d = data();
    for k in ["refuge.flight", "refuge.wave", "refuge.strain", "refuge.return", "refuge.policy_close", "refuge.policy_open", "refuge.policy_camps"] {
        for lang in ["pl", "en"] {
            assert!(!d.text(lang, &format!("event.{k}.title")).is_empty() && !d.text(lang, &format!("event.{k}.body")).is_empty(), "{k} {lang}");
        }
    }
    for k in ["action.society.refugees", "choice.refugees.method.close", "option.refuge_close", "why.refugees", "warn.border_shut"] {
        for lang in ["pl", "en"] { assert!(!d.text(lang, k).is_empty(), "{k} {lang}"); }
    }
}

#[test]
fn flight_survives_a_save_and_a_quiet_world_stays_put() {
    let mut e = engine(35);
    for _ in 0..8 { wreck(&mut e, "POL", 0.5); months(&mut e, 1); }
    let text = serde_json::to_string(&e.world).unwrap();
    let back: World = serde_json::from_str(&text).unwrap();
    let a = e.world.country(id("POL")).society.refuge.abroad();
    let b = back.country(id("POL")).society.refuge.abroad();
    assert!((a - b).abs() < 1e-9, "{a} {b}");
    let mut q = engine(36);
    months(&mut q, 36);
    let known = |o: CountryId| q.world.countries.iter().map(|c| c.society.refuge.early(o)).sum::<f64>();
    let later = |c: &Country| c.society.refuge.guests() - c.society.refuge.counted.iter().map(|x| x.1).sum::<f64>();
    let worst = q.world.countries.iter().map(|c| (c.society.refuge.abroad() - known(c.id)) / c.population().max(1e-9)).fold(0.0, f64::max);
    let moved: f64 = q.world.countries.iter().map(later).sum();
    let mut guests: Vec<(String, f64)> = q.world.countries.iter().map(|c| (c.iso3.clone(), later(c) / c.population().max(1e-9))).collect();
    guests.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("quiet world: {moved:.0}k new refugees in total, worst sender {:.2}% of its people, biggest hosts {:?}", worst * 100.0, &guests[..4]);
    assert!(worst < 0.03, "{worst}");
    assert!(guests[0].1 < 0.02, "{:?}", &guests[..3]);
}

#[test]
fn a_small_neighbour_is_never_buried_under_a_great_exodus() {
    let mut e = engine(35);
    let before = e.world.country(id("BGD")).population();
    let mut worst: f64 = 0.0;
    for _ in 0..180 {
        wreck(&mut e, "BGD", 0.9);
        let toll: Vec<(RegionId, f64)> = e.world.country(id("BGD")).regions.iter().map(|r| (r.id, 0.0002 * 1000.0 * r.pop.total())).collect();
        for (r, dead) in toll { e.world.warfare.spill(r, FOUGHT * dead, (1.0 - FOUGHT) * dead); }
        months(&mut e, 1);
        for c in &e.world.countries {
            let people = c.population();
            if people > 1e-6 { worst = worst.max(c.society.refuge.guests() / people); }
            assert!(c.regions.iter().flat_map(|r| r.pop.ages.iter().flatten()).all(|x| x.is_finite() && *x >= 0.0), "{} has a broken age band", c.iso3);
        }
    }
    let c = e.world.country(id("BGD"));
    let (abroad, left) = (c.society.refuge.abroad(), c.population());
    let who = hosts(&e, "BGD");
    println!("of {before:.0}k: abroad {abroad:.0}k, at home {left:.0}k, largest share of guests in any host {worst:.3}\nhosts: {:?}", &who[..who.len().min(8)]);
    assert!(worst < 0.215, "{worst}");
    assert!(abroad > 0.03 * before && abroad < 0.4 * before, "{abroad} {before}");
    let btn = got(&e, "BTN", "BGD");
    assert!(btn < 0.22 * e.world.country(id("BTN")).population(), "{btn}");
    for _ in 0..120 { months(&mut e, 1); }
    assert!(e.world.countries.iter().all(|c| c.regions.iter().flat_map(|r| r.pop.ages.iter().flatten()).all(|x| x.is_finite() && *x >= 0.0)));
    let later = e.world.country(id("BGD")).society.refuge.abroad();
    println!("ten quiet years later: abroad {later:.0}k");
    assert!(later < abroad * 0.6, "{later} {abroad}");
}

#[test]
fn killing_moves_people_in_step_with_the_dead() {
    let run = |dead: f64| {
        let mut e = engine(37);
        let r = e.world.country(id("SDN")).regions[0].id;
        for _ in 0..24 { e.world.warfare.spill(r, FOUGHT * dead, (1.0 - FOUGHT) * dead); months(&mut e, 1); }
        let [home, abroad] = fled(&e, "SDN");
        ((home + abroad) * 1000.0, abroad / (home + abroad).max(1e-9))
    };
    let ((few, _), (many, out)) = (run(100.0), run(1000.0));
    println!("2400 dead move {few:.0}, 24000 dead move {many:.0} ({:.0} and {:.0} per death), abroad {out:.2}", few / 2400.0, many / 24_000.0);
    assert!((13.0..120.0).contains(&(few / 2400.0)) && (13.0..120.0).contains(&(many / 24_000.0)), "UNHCR against UCDP: a quarter of wars below 13, a quarter above 119");
    assert!((0.07..0.6).contains(&out));
}

#[test]
fn soldiers_who_die_at_a_standing_front_move_few_people() {
    let run = |dead: [f64; 2]| {
        let mut e = world(2027);
        let ua = e.data.find_country("UKR").unwrap();
        assert!(e.world.wars.iter().any(|x| x.until.is_none() && x.defenders.contains(&ua)));
        let front: Vec<RegionId> = e.world.country(ua).regions.iter().filter(|r| r.occupied_by.is_none() && r.damage > 0.3).map(|r| r.id).collect();
        for _ in 0..12 {
            for r in &front { let n = front.len() as f64 * 12.0; e.world.warfare.spill(*r, dead[0] / n, dead[1] / n); }
            months(&mut e, 1);
        }
        let r = &e.world.country(ua).society.refuge;
        (r.displaced + r.abroad()) * 1000.0
    };
    let least = run([2_000.0, 0.0]);
    let (war, soldiers, civilians) = (run([89_700.0, 2_640.0]) - least, run([12_000.0, 0.0]) - least, run([2_000.0, 10_000.0]) - least);
    println!("the dead of 2025 move {war:.0}, ten thousand soldiers {soldiers:.0}, ten thousand civilians {civilians:.0}");
    assert!((675_000.0 / 1.5..869_000.0 * 1.5).contains(&war), "675, 758 and 869 thousand on record in 2023 to 2025, UNHCR with returns: {war}");
    assert!(civilians > 4.0 * soldiers && soldiers > 0.0, "{soldiers} {civilians}");
}

#[test]
fn lost_harvests_move_few_people_and_mostly_at_home() {
    let run = |crops: f32| {
        let mut e = engine(39);
        for _ in 0..60 {
            for r in e.world.country(id("NER")).regions.iter().map(|r| r.id).collect::<Vec<_>>() { let n = r.i(); if e.world.climate.effects.len() <= n { e.world.climate.effects.resize(n + 1, Default::default()); } e.world.climate.effects[n].crops = crops; }
            months(&mut e, 1);
        }
        let [home, abroad] = fled(&e, "NER");
        ((home + abroad) / e.world.country(id("NER")).population(), abroad / (home + abroad).max(1e-9))
    };
    let ((none, _), (some, out)) = (run(1.0), run(0.8));
    println!("five years of harvests a fifth lower move {:.2}% of the people, {:.0}% of them abroad; good harvests {:.2}%", 100.0 * some, 100.0 * out, 100.0 * none);
    assert!(some > none + 0.002 && some < 0.05 && out < 0.3);
}

#[test]
fn a_refugee_costs_most_in_the_first_year_and_a_poor_host_pays_little_of_it() {
    let k: refuge::Keep = serde_json::from_value(data().extra("conflict/displacement.json").unwrap()["keep"].clone()).unwrap();
    let new = refuge::upkeep(&k, 1000.0, 1000.0, 0.0, 1.5);
    assert!((new / 1000.0 - k.first).abs() < 1e-9, "{new}");
    assert!((refuge::upkeep(&k, 1000.0, 0.0, 0.0, 1.5) / 1000.0 - k.later).abs() < 1e-9);
    let poor = refuge::upkeep(&k, 1000.0, 1000.0, 0.0, 0.05);
    assert!(poor < 0.1 * new && poor > k.later * 1000.0, "{poor}");
    assert_eq!(refuge::upkeep(&k, 1000.0, 5000.0, 0.0, 1.0), refuge::upkeep(&k, 1000.0, 1000.0, 0.0, 1.0));
    assert!(refuge::upkeep(&k, 1000.0, 0.0, 1.0, 1.0) > refuge::upkeep(&k, 1000.0, 0.0, 0.0, 1.0));
}

fn world(year: i32) -> Engine {
    let d = if year == 2027 { data() } else { Arc::new(GameData::load_start(&GameData::locate(), year).unwrap()) };
    Engine::new(d, vec![Box::new(SocietySystem)], Box::new(Idle), 41, "en")
}

#[test]
fn every_start_opens_with_the_refugees_on_record() {
    for year in [2000, 2008, 2014, 2022, 2027] {
        let e = world(year);
        let (w, d) = (&e.world, &e.data);
        let there = |k: &str| w.countries.iter().find(|c| c.iso3 == k && c.alive());
        let mut pairs: Vec<(&String, &String, f64)> = refuge_book(d).starts[&year].iter().flat_map(|(h, v)| v.iter().map(move |(o, x)| (h, o, x.people))).collect();
        pairs.sort_by(|a, b| b.2.total_cmp(&a.2));
        let all: f64 = pairs.iter().map(|x| x.2).sum();
        let held: f64 = w.countries.iter().map(|c| c.society.refuge.guests()).sum::<f64>() * 1000.0;
        println!("{year}: {held:.0} of {all:.0}; largest {:?}", &pairs[..5]);
        for (h, o, n) in &pairs { if let (Some(h), Some(o)) = (there(h), there(o)) { assert!((h.society.refuge.early(o.id) * 1000.0 / n - 1.0).abs() < 0.001, "{year} {} {}", h.iso3, o.iso3); } }
        assert!(held > 0.97 * all, "{year}: {held} of {all}");
        for c in &w.countries {
            assert!(c.society.refuge.above() < 1e-9 && c.society.refuge.strain == 0.0, "{}", c.iso3);
            assert!((c.society.refuge.abroad() - w.countries.iter().map(|h| h.society.refuge.early(c.id)).sum::<f64>()).abs() < 1e-6, "{}", c.iso3);
        }
    }
}

#[test]
fn refugees_the_record_leaves_out_are_added_and_nobody_else_is() {
    for year in [2000, 2008, 2014, 2022, 2027] {
        let e = world(year);
        let book = refuge_book(&e.data);
        let beyond = book.beyond.get(&year);
        let era = e.data.root.join(format!("scenarios/{year}/countries.json"));
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(if year == 2027 { e.data.root.join("world/countries.json") } else { era }).unwrap()).unwrap();
        let was = |iso: &str, k: &str| { let v = match &raw { Value::Array(a) => a.iter().find(|x| x["iso3"] == iso).cloned().unwrap_or_default(), v => v[iso].clone() }; v["ind"][k].as_f64().or(v[k].as_f64()) };
        let mut seen = 0;
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let Some(people) = was(&c.iso3, "population") else { continue };
            let more: f64 = beyond.and_then(|b| b.get(&c.iso3)).into_iter().flatten().map(|(home, _)| book.pair(year, &c.iso3, home).unwrap().people).sum();
            assert!((c.population() * 1000.0 / (people + more) - 1.0).abs() < 1e-3, "{year} {}: {} and {people} + {more}", c.iso3, c.population());
            let d = &e.data.countries[c.id.i()];
            let (Some(force), Some(idle), Some(head)) = (was(&c.iso3, "labor_force"), was(&c.iso3, "unemployment"), was(&c.iso3, "gdp_pc_ppp")) else { continue };
            let sum = |f: &dyn Fn(&Beyond) -> f64| beyond.and_then(|b| b.get(&c.iso3)).into_iter().flatten().map(|(home, b)| book.pair(year, &c.iso3, home).unwrap().people * f(b)).sum::<f64>();
            let (hands, waiting) = (sum(&|b| b.grown * b.active), sum(&|b| b.grown * b.active * b.jobless));
            assert!((d.ind("labor_force") / (force + hands) - 1.0).abs() < 1e-6, "{year} {}", c.iso3);
            assert!((d.ind("unemployment") * d.ind("labor_force") - idle * force - waiting).abs() < 1.0, "{year} {}", c.iso3);
            assert!((d.ind("gdp_pc_ppp") * d.ind("population") / (head * people) - 1.0).abs() < 1e-6, "{year} {}", c.iso3);
            if more > 0.0 { seen += 1; println!("{year} {}: {people:.0} on record and {more:.0} beside it, {hands:.0} of them in the labour force", c.iso3); }
        }
        assert_eq!(seen, beyond.map_or(0, |b| b.len()), "{year}");
    }
}

#[test]
fn refugees_of_the_start_go_home_slowly_and_once() {
    for year in [2000, 2008, 2014, 2022, 2027] {
        let (mut a, mut b) = (world(year), world(year));
        for c in &mut b.world.countries { let r = &mut c.society.refuge; r.hosted.clear(); r.counted.clear(); r.out.clear(); (r.known, r.came_y) = (0.0, 0.0); }
        let sum = |e: &Engine| e.world.countries.iter().flat_map(|c| &c.society.refuge.counted).map(|x| x.1).sum::<f64>();
        let before = sum(&a);
        months(&mut a, 12);
        months(&mut b, 12);
        let left = sum(&a) / before;
        let mut far: Vec<(f64, String)> = a.world.countries.iter().zip(&b.world.countries).filter(|x| x.0.alive() && x.1.alive()).map(|(x, y)| (x.population() / y.population() - 1.0, x.iso3.clone())).collect();
        far.sort_by(|x, y| y.0.abs().total_cmp(&x.0.abs()));
        let strain = a.world.countries.iter().zip(&b.world.countries).map(|(x, y)| x.society.refuge.strain - y.society.refuge.strain).fold(0.0, f64::max);
        println!("{year}: {:.1}% still counted after a year, strain up by at most {strain:.3}, population moved most in {:?}", left * 100.0, &far[..5]);
        assert!((0.90..0.925).contains(&left), "{year}: {left}");
        assert!(strain < 0.01, "{year}: {strain}");
    }
}

#[test]
fn a_peace_sends_refugees_home_faster_at_once() {
    let mut e = world(2022);
    let (ua, ru) = (e.data.find_country("UKR").unwrap(), e.data.find_country("RUS").unwrap());
    assert!(e.world.wars.iter().any(|x| x.until.is_none() && x.defenders.contains(&ua) && x.attackers.contains(&ru)), "the start of 2022 has no war in Ukraine");
    let place = e.world.country(ua).regions[0].id;
    let mut path = vec![];
    for m in 0..24 {
        if m < 13 { e.world.warfare.spill(place, 3000.0 * FOUGHT, 3000.0 * (1.0 - FOUGHT)); }
        if m >= 12 { for x in e.world.wars.iter_mut().filter(|x| x.defenders.contains(&ua) || x.attackers.contains(&ua)) { x.until = x.until.or(Some(e.world.date)); } }
        let was = e.world.country(ua).society.refuge.back_y;
        months(&mut e, 1);
        let r = &e.world.country(ua).society.refuge;
        path.push((r.back_y - 0.92 * was) / r.abroad());
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (war, peace) = (mean(&path[6..12]), mean(&path[12..18]));
    println!("share of refugees going home in a month: {:.2}% at war, {:.2}% in the half-year after the peace; {path:.4?}", war * 100.0, peace * 100.0);
    assert!(peace > 2.0 * war, "{war} {peace}");
}

#[test]
fn a_war_under_way_has_its_displaced_people_at_the_start() {
    let e = world(2027);
    let r = &e.world.country(id("UKR")).society.refuge;
    println!("Ukraine at the start: {:.0}k displaced inside, {:.0}k abroad", r.displaced, r.abroad());
    assert!((r.displaced - 3871.0).abs() < 1e-6);
    assert!(e.world.country(id("POL")).society.refuge.displaced == 0.0);
}

#[test]
fn nobody_vanishes_on_the_way_out_or_on_the_way_home() {
    let mut e = engine(9);
    let count = |e: &Engine| e.world.countries.iter().flat_map(|c| &c.regions).map(|r| r.pop.balance()).sum::<f64>();
    let start = count(&e);
    wreck(&mut e, "SYR", 0.5);
    let mut home = 0.0;
    for m in 0..24 {
        if m == 6 { for r in &mut e.world.country_mut(id("SYR")).regions { r.damage = 0.9; } }
        months(&mut e, 1);
        let c = &e.world.country(id("SYR")).society.refuge;
        if c.danger.iter().all(|d| *d >= 0.25) { home += c.back_y; }
        assert!((count(&e) - start).abs() < 1e-3, "month {m}: {} thousand people appeared", count(&e) - start);
    }
    let fled: f64 = e.world.country(id("SYR")).society.refuge.abroad();
    println!("{fled:.0} thousand abroad, came back while nowhere was safe: {home:.1}");
    assert!(fled > 100.0 && home > 1.0, "{fled} {home}");
}
