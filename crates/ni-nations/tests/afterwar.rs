use ni_core::prelude::*;
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }

struct Small { e: Engine, war: usize, north: RegionId, south: RegionId }
fn small_war(share: f64) -> Small {
    let mut e = Engine::new(data(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 5, "en");
    let (chile, peru) = (id("CHL"), id("PER"));
    let mut x = e.world.wars.iter().find(|x| x.until.is_none()).unwrap().clone();
    (x.attackers, x.defenders, x.since, x.targets, x.losses, x.score) = (vec![chile], vec![peru], e.world.date, vec![], [0.0; 2], 0.0);
    x.front.clear();
    e.world.wars.push(x);
    let war = e.world.wars.len() - 1;
    let b = ni_military::book::book(&data());
    ni_military::front::rebuild(&mut e.world, &b);
    let s = e.world.warfare.sectors.iter().find(|s| s.war == war as u32).expect("the two states share a border");
    let (south, north) = (s.ends[0], s.ends[1]);
    e.world.warfare.gains.insert(north, Hold { war: war as u32, side: 0, share });
    Small { e, war, north, south }
}

#[test]
fn a_peace_that_keeps_the_line_leaves_the_part_of_a_region_with_its_holder() {
    for (terms, stays) in [("status_quo", true), ("cession", true), ("white", false), ("demand", false)] {
        let Small { mut e, war, north, .. } = small_war(0.4);
        let chile = id("CHL");
        let ground = e.world.region(north).pop.total();
        war::settle(&mut e.world, &data(), war, terms, chile, 0.0);
        assert!(!e.world.warfare.gains.contains_key(&north));
        assert_eq!(e.world.warfare.lines.get(&north).map(|l| (l.by, l.share)), stays.then_some((chile, 0.4)), "{terms}");
        assert_eq!((e.world.region(north).occupied_by, e.world.owner(north)), (None, id("PER")));
        let shown = e.query(Viewer { country: None, omniscient: true }, "military.lines", &json!({})).unwrap();
        assert_eq!(shown.as_array().unwrap().iter().filter(|x| x["region"] == json!(north) && x["by"] == json!(chile) && x["share"] == 0.4 && !x["beside"].as_array().unwrap().is_empty()).count(), usize::from(stays));
        months(&mut e, 14);
        assert_eq!(e.world.warfare.lines.get(&north).map(|l| (l.by, l.share)), stays.then_some((chile, 0.4)), "{terms} a year later");
        assert!(e.world.region(north).pop.total() > 0.9 * ground);
    }
}

#[test]
fn a_state_remembers_the_army_and_the_outlays_of_the_day_of_the_peace() {
    let Small { mut e, war, .. } = small_war(0.4);
    let (peru, spend) = (id("PER"), data().policy("spend_military").i());
    months(&mut e, 2);
    e.world.country_mut(peru).policies[spend] = 0.2;
    months(&mut e, 1);
    war::settle(&mut e.world, &data(), war, "status_quo", id("CHL"), 0.0);
    let men = e.world.country(peru).military.personnel;
    months(&mut e, 1);
    let [share, then] = e.world.diplomacy.guards[peru.i()].army.expect("the budget comes down from the war");
    assert!((share - 0.2).abs() < 1e-9 && (then / men - 1.0).abs() < 0.15, "{share} {then} {men}");
}

#[test]
fn a_new_war_starts_from_the_line_the_last_one_left() {
    let Small { mut e, war, north, .. } = small_war(0.4);
    let (chile, peru) = (id("CHL"), id("PER"));
    war::settle(&mut e.world, &data(), war, "status_quo", chile, 0.0);
    let mut x = e.world.wars[war].clone();
    (x.attackers, x.defenders, x.since, x.until, x.outcome) = (vec![peru], vec![chile], e.world.date, None, None);
    e.world.wars.push(x);
    ni_military::front::rebuild(&mut e.world, &ni_military::book::book(&data()));
    let h = e.world.warfare.gains[&north];
    assert_eq!((h.war as usize, h.side, h.share), (war + 1, 1, 0.4));
    assert!(e.world.warfare.lines.is_empty());
}

#[test]
fn a_line_ends_when_the_land_goes_to_its_holder_or_its_holder_is_gone() {
    let Small { mut e, war, north, south } = small_war(0.4);
    war::settle(&mut e.world, &data(), war, "status_quo", id("CHL"), 0.0);
    let b = ni_military::book::book(&data());
    let kept = e.world.warfare.lines.clone();
    e.world.region_mut(north).occupied_by = Some(id("CHL"));
    ni_military::front::rebuild(&mut e.world, &b);
    assert!(e.world.warfare.lines.is_empty() && e.world.owner(south) == id("CHL"));
    e.world.region_mut(north).occupied_by = None;
    e.world.warfare.lines = kept;
    for r in &mut e.world.warfare.lines.values_mut() { r.by = id("PER"); }
    ni_military::front::rebuild(&mut e.world, &b);
    assert!(e.world.warfare.lines.is_empty());
}

#[test]
fn a_peace_that_keeps_the_line_counts_what_it_keeps_inside_a_region() {
    let part = |share: f64| {
        let Small { mut e, war, north, .. } = small_war(share);
        e.world.wars[war].targets = vec![north];
        war::met(&e.world, war, "status_quo").unwrap()
    };
    assert!(part(0.0) == 0.0 && (part(0.4) - 0.4).abs() < 1e-9 && (part(0.9) - 0.9).abs() < 1e-9);
}

#[test]
fn a_state_asked_to_pay_reparations_signs_less_gladly() {
    let Small { e, .. } = small_war(0.4);
    let reasons = |share: f64| e.preview(&Command::new(id("PER"), Source::Player, "nations.peace", json!({"country": "CHL", "terms": "white", "reparations": share}))).unwrap();
    let (free, paid) = (reasons(0.0), reasons(0.05));
    let cost = |p: &Preview| p.losers.iter().filter(|x| x.0 == EntityRef::Country(id("CHL")) && x.2 == "why.reparations").map(|x| x.1).sum::<f64>();
    assert!((cost(&paid) + peace::rules(&data()).paid(0.05)).abs() < 1e-9 && cost(&free).abs() < 1e-9, "{} {}", cost(&free), cost(&paid));
}

#[test]
fn the_end_of_aid_hurts_by_what_the_aid_was_worth() {
    let mut e = Engine::new(data(), vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 203, "en");
    let (from, to) = (id("DEU"), id("UKR"));
    let near = menace::Field::new(&e.world, &data()).near;
    let harm = |e: &Engine| diplomacy::harm(&e.world, &data(), &near, from, to, "end_aid");
    let set = |e: &mut Engine, k: f64| for t in e.world.diplomacy.treaties.iter_mut().filter(|t| t.members == [from, to]) { if let Some(p) = &mut t.pays { p.share *= k; } };
    let given = power::given(&e.world, from, to);
    let now = harm(&e);
    set(&mut e, 0.1);
    let small = harm(&e);
    set(&mut e, 100.0);
    let large = harm(&e);
    println!("Germany gives {given:.0} m a year: the end of it hurts {now:.3}, of a tenth {small:.3}, of ten times as much {large:.3}");
    assert!(given > 0.0 && small < now && now < large);
}
