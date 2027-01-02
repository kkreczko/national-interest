use ni_core::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years, iso): (u64, i32, &str) = (args[1].parse().expect("seed"), args[2].parse().expect("years"), &args[3]);
    let loud = std::env::var("LOUD").is_ok();
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let me = data.find_country(iso).expect("state");
    e.world.country_mut(me).controller = Controller::Player { player: 0 };
    let name = |w: &World, x: EntityRef| w.name(&data, x, "en");
    let first = e.query(Viewer { country: Some(me), omniscient: false }, "people.files", &json!({})).expect("files");
    let mut kinds = BTreeMap::<String, usize>::new();
    for f in first.as_array().into_iter().flatten().filter(|f| f["strength"].as_f64().unwrap_or(0.0) > 0.0) { *kinds.entry(format!("{} {} {}", f["group"].as_str().unwrap_or_default(), f["leaves"][0]["key"].as_str().unwrap_or_default(), if f["gravest"].as_f64().unwrap_or(0.0) > 0.5 { "grave" } else { "light" })).or_default() += 1; }
    println!("{iso} first day: {} files with material, {} teams, counter {:.2}, {kinds:?}", kinds.values().sum::<usize>(), ni_people::crew::teams(&e.world, &data, me), e.world.country(me).services.counter);
    let (mut ways, mut ours, mut passed) = (BTreeMap::<String, [usize; 3]>::new(), 0, 0);
    let mut seen = e.world.ops.len();
    let mut told = e.world.events.len();
    let began = std::time::Instant::now();
    for month in 0..years * 12 {
        let (ctx, w) = (e.ctx(), &e.world);
        let mut best: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        if loud && month % 12 == 0 { for c in w.countries.iter().filter(|c| c.full() && c.id != me) { for o in ctx.systems.iter().find(|s| s.id() == "people").expect("people").candidates(w, &ctx, c.id).iter().filter(|o| o.action == "people.give_file") { let x = best.entry(o.params["way"].as_str().unwrap_or_default().to_string()).or_insert((0.0, f64::MIN)); x.0 += 1.0; x.1 = x.1.max(ni_nations::worth(c, o)); } } println!("month {month}: offered {best:?}"); }
        if loud && month % 6 == 0 {
            use ni_people::files::{choose, proof, share};
            let full: Vec<CountryId> = w.countries.iter().filter(|c| c.full() && c.alive()).map(|c| c.id).collect();
            let (mut grips, mut firm, mut top) = (0, 0, (0.0, String::new()));
            for a in &full { for t in full.iter().filter(|t| *t != a) { if let Some(g) = proof::grip(w, &data, *a, *t) { grips += 1; let net = g.fear - proof::pride(w, &data, *t); firm += usize::from(net > 0.0); if g.fear > top.0 { top = (g.fear, format!("{} on {} pride {:.2} {} threat {:.2}", w.country(*a).iso3, w.country(*t).iso3, proof::pride(w, &data, *t), name(w, g.file), w.diplomacy.threat(*a, *t))); } } } }
            let known: Vec<String> = choose::cabinet(w, me).into_iter().flat_map(|p| { let x = w.person(p); x.secrets.iter().filter(|s| !s.public).flat_map(|s| s.known_by.iter().filter_map(|k| if let EntityRef::Country(c) = k { Some(w.country(*c).iso3.clone()) } else { None })).chain(w.ties.of(EntityRef::Person(p)).filter(|t| t.hidden).flat_map(|t| t.known_to.iter().map(|c| w.country(*c).iso3.clone())).collect::<Vec<_>>()).collect::<Vec<_>>() }).collect();
            let offers = w.diplomacy.offers.iter().filter(|o| o.to == me && matches!(o.what, OfferKind::Treaty { treaty: TreatyKind::IntelSharing, .. })).count();
            let mut x = w.clone();
            let t = std::time::Instant::now();
            share::month(&mut x, &ctx);
            let shared = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            for c in &full { ni_nations::proof::candidates(w, &ctx, *c); }
            println!("month {month}: grips {grips}, above pride {firm}, best {top:?}; our cabinet known to {known:?}; offers of sharing to us {offers}; share {shared:.3} s, offers {:.3} s", t.elapsed().as_secs_f64());
        }
        e.step_month(&[]);
        let w = &e.world;
        for o in &w.ops[seen..] {
            if o.kind != "hand_over" { continue; }
            let way = o.params["way"].as_str().unwrap_or_default();
            let to = o.params["to"].as_str().and_then(|s| s.parse::<EntityRef>().ok()).unwrap_or(o.target);
            let at = ni_people::ops::target_country(w, o.target);
            let gift = w.diplomacy.shared.iter().any(|s| s.op == Some(o.id)) && way == "state" && w.diplomacy.treaty(o.actor, ni_people::ops::target_country(w, to).unwrap_or(o.actor), TreatyKind::IntelSharing);
            let key = format!("{}{way}{}", if gift { "partners: " } else { "" }, if at == Some(o.actor) { " at home" } else { " abroad" });
            let x = ways.entry(key).or_default();
            x[0] += 1;
            x[1] += usize::from(o.detected_by.iter().any(|c| Some(*c) == at));
            let hits = at == Some(me) || ni_people::ops::target_country(w, to) == Some(me);
            ours += usize::from(hits);
            if hits || loud { println!("month {month}: {} gives a file on {} ({}) {way} to {}", w.country(o.actor).iso3, name(w, o.target), at.map_or(String::new(), |c| w.country(c).iso3.clone()), name(w, to)); }
        }
        seen = w.ops.len();
        for x in &w.events[told.min(w.events.len())..] { if x.key.starts_with("people.file") || x.key.starts_with("people.evidence") || ["people.share_month", "people.source_burnt"].contains(&x.key.as_str()) { passed += 1; if x.countries.contains(&me) { println!("month {month}: news {}", w.render(&data, "en", &format!("event.{}.title", x.key), &x.args)); } } }
        told = w.events.len();
    }
    println!("{iso} seed {seed}, {years} years in {:.1} s, {} operations", began.elapsed().as_secs_f64(), seen);
    for (k, v) in &ways { println!("  {k}: {} handed, {} noticed by the state concerned", v[0], v[1]); }
    println!("  touching the player: {ours}; news of files: {passed}");
    let other = e.world.causes.iter().filter(|c| c.key.starts_with("cause.people.files_")).fold(BTreeMap::<String, usize>::new(), |mut m, c| { *m.entry(c.key.clone()).or_default() += 1; m });
    let d = &e.world.diplomacy;
    println!("  shared: {} findings, {} to the player; on the table at the end: {} own, {} of rivals", d.shared.len(), d.shared.iter().filter(|s| s.to == me).count(), d.tabled.iter().filter(|x| x.own).count(), d.tabled.iter().filter(|x| !x.own).count());
    println!("  treaties of sharing: {:?}", d.treaties.iter().filter(|t| t.kind == TreatyKind::IntelSharing).map(|t| (t.members.iter().map(|c| e.world.country(*c).iso3.clone()).collect::<Vec<_>>().join("-"), t.scope.map(Sharing::id))).collect::<Vec<_>>());
    println!("  threats with evidence: {}", d.threats.iter().filter(|t| t.action == "evidence").count());
    println!("  by cause: {other:?}");
}
