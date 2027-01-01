use ni_core::prelude::*;
use ni_people::near::{Circle, Near};
use ni_server::{game::Shared, views::handle};
use std::{collections::BTreeSet, path::Path, sync::{Arc, OnceLock}};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap())).clone() }
fn id(iso: &str) -> CountryId { data().find_country(iso).unwrap() }
fn game(name: &str) -> Arc<Shared> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("news-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    s
}
fn ask(s: &Arc<Shared>, m: &str, p: Value) -> Vec<Value> { handle(s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}")).as_array().cloned().unwrap_or_default() }
fn delivery(c: CountryId, count: i64) -> Event { Event::new("arms_done", 26.0).country(c).args(args! {"country" => EntityRef::Country(c), "class" => "#arms.tank", "count" => count}) }
fn flood(s: &Arc<Shared>) -> usize {
    s.with_idle(|g| {
        let w = &mut g.engine.world;
        let states: Vec<CountryId> = w.country_ids().collect();
        for n in 1..=12 { w.emit(delivery(id("POL"), n)); }
        for c in states { for n in 1..=3 { w.emit(delivery(c, 100 + n)); } }
        w.emit(Event::new("exercise", 36.0).country(id("DEU")).args(args! {"from" => EntityRef::Country(id("DEU"))}));
        w.emit(Event::new("exercise", 90.0).country(id("BRA")).args(args! {"from" => EntityRef::Country(id("BRA"))}));
        Ok(w.events.len())
    }).unwrap()
}

#[test]
fn deliveries_of_one_state_are_one_entry_and_the_chronicle_still_holds_every_event() {
    let s = game("one");
    flood(&s);
    let now = s.with(|g| Ok(g.engine.world.date.0)).unwrap();
    let list = ask(&s, "world.events", json!({"since": now, "min": 0, "country": null, "joined": true}));
    let ours: Vec<&Value> = list.iter().filter(|e| e["key"] == "arms_done" && e["near"] == "own").collect();
    assert_eq!(ours.len(), 1, "{ours:?}");
    assert_eq!((ours[0]["alike"].as_array().unwrap().len(), ours[0]["same"].as_bool()), (14, Some(true)));
    let ids = ours[0]["alike"].clone();
    let inside = ask(&s, "world.events", json!({"ids": ids}));
    assert_eq!(inside.len(), 14);
    let bodies: BTreeSet<&str> = inside.iter().filter_map(|e| e["body"].as_str()).collect();
    assert_eq!(bodies.len(), 14, "every delivery keeps its own words");
    let reached: BTreeSet<u64> = list.iter().flat_map(|e| e["alike"].as_array().unwrap().iter().chain([&e["id"]]).filter_map(Value::as_u64)).collect();
    let all: BTreeSet<u64> = s.with(|g| Ok(g.engine.world.events.iter().filter(|e| e.date.0 >= now && e.visible_to(id("POL"))).map(|e| u64::from(e.id)).collect())).unwrap();
    assert!(all.len() > 400 && reached == all, "{} of {}", reached.len(), all.len());
}

#[test]
fn our_matters_come_first_then_those_near_us_then_the_rest_of_the_world() {
    let s = game("near");
    flood(&s);
    let now = s.with(|g| Ok(g.engine.world.date.0)).unwrap();
    let list = ask(&s, "world.events", json!({"since": now, "min": 0, "country": null, "joined": true}));
    let ring = |e: &Value| match e["near"].as_str().unwrap() { "own" => 0, "world" => 2, _ => 1 };
    assert!(list.iter().map(ring).is_sorted(), "{:?}", list.iter().map(ring).collect::<Vec<_>>());
    let at = |iso: &str| list.iter().position(|e| e["key"] == "exercise" && e["countries"][0] == json!(id(iso))).unwrap();
    assert!(at("DEU") < at("BRA"), "an ally of Poland comes before a far state however loud the news");
    s.with(|g| {
        let w = &g.engine.world;
        let c = Circle::of(w, id("POL"));
        println!("near Poland: {:?}", w.country_ids().filter(|x| c.state(*x).concerns()).map(|x| (w.country(x).iso3.clone(), c.state(x))).collect::<Vec<_>>());
        for (iso, near) in [("POL", Near::Own), ("DEU", Near::Ally), ("USA", Near::Ally), ("RUS", Near::Enemy), ("UKR", Near::Neighbour), ("BRA", Near::World)] { assert_eq!(c.state(id(iso)), near, "{iso}"); }
        Ok(())
    }).unwrap();
}

#[test]
fn a_finished_order_stands_in_the_summary_of_the_turn_and_not_in_the_press() {
    let s = game("press");
    s.with_idle(|g| { let w = &g.engine.world; s.office.lock().unwrap().begin(w); Ok(()) }).unwrap();
    flood(&s);
    s.with_idle(|g| {
        let e = &mut g.engine;
        for iso in ["RUS", "DEU"] { for n in 0..3 { e.world.emit(Event::new("exercise", 60.0 + f64::from(n)).country(id(iso)).args(args! {"from" => EntityRef::Country(id(iso))})); } }
        let rs = ni_people::rules::rules(&e.data);
        let govs: Vec<_> = e.world.country_ids().collect::<Vec<_>>().into_iter().map(|c| ni_people::attitude::gov(&e.world, c, rs)).collect();
        let mut w = e.world.clone();
        for m in &mut w.country_mut(id("POL")).media { m.articles.clear(); }
        ni_people::press::issue(&mut w, &e.ctx(), &govs);
        let told: Vec<&Article> = w.country(id("POL")).media.iter().flat_map(|m| &m.articles).collect();
        assert!(told.iter().all(|a| a.key != "event.arms_done"), "a delivery of our own order is in the press");
        let away: Vec<(CountryId, usize, &str)> = told.iter().filter(|a| a.section == "world" || a.section == "front").filter_map(|a| Some((w.events[a.event? as usize].countries[0], a.alike.len(), a.section.as_str()))).filter(|x| x.0 != id("POL")).collect();
        for a in &told { println!("{} {} {:.0} {:?} {}", a.section, a.key, a.importance, a.event.map(|e| &w.events[e as usize].countries), a.alike.len()); }
        for iso in ["RUS", "DEU"] { assert_eq!(away.iter().filter(|x| x.0 == id(iso)).map(|x| x.1).collect::<Vec<_>>(), [2], "three exercises of {iso} are one article"); }
        assert!(away.iter().any(|x| x.0 == id("BRA")), "the place kept for the rest of the world");
        e.world.date = e.world.date.plus(1);
        Ok(())
    }).unwrap();
    let t = handle(&s, 0, "guide.turn", &json!({})).unwrap();
    let done: Vec<&Value> = t["completed"].as_array().unwrap().iter().filter(|e| e["title"] == "Order completed: Poland").collect();
    assert_eq!((done.len(), done[0]["alike"].as_array().unwrap().len()), (1, 14), "{done:?}");
}
