use ni_core::prelude::*;
use ni_server::game::{Game, Meta, Mode};
use std::{collections::{BTreeMap, BTreeSet}, path::Path, sync::Arc, time::Instant};

fn data() -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), ni_core::genesis::START_YEAR).unwrap()) }
fn links(s: &str) -> Vec<String> { s.split("[[").skip(1).filter_map(|x| x.split_once('|').map(|y| y.0.to_string())).collect() }
fn raw(s: &str) -> bool { s.is_empty() || !s.contains(' ') && s.contains('.') && s.contains(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || "._0123456789".contains(c)) }

#[test]
fn every_concept_and_every_link_resolves_in_both_languages() {
    let d = data();
    let mut bad = vec![];
    let actions: BTreeSet<String> = ni_server::new_engine(d.clone(), 1, "en").actions().map(|a| a.id.clone()).collect();
    let known = |id: &str| d.concepts.find(id).is_some() || id.strip_prefix("action.").is_some_and(|a| actions.contains(a));
    for (id, c) in d.concepts.iter() {
        let family = id.trim_end_matches(".*");
        for k in [format!("concept.{family}.about"), format!("concept.{family}")] { if (c.name.is_empty() || k.ends_with("about")) && c.about.is_empty() && !d.has_text(&k) { bad.push(format!("{id}: no text {k}")); } }
        if c.kind == "metric" && c.name.contains("{}") && !id.ends_with('*') { bad.push(format!("{id}: a pattern needs a family")); }
        for a in &c.affects { if !known(a.trim_start_matches(['+', '-', '~'])) { bad.push(format!("{id}: affects {a}")); } }
        for l in &c.levers {
            let (kind, rest) = l.split_once(':').unwrap_or((l, ""));
            let rest = rest.split('?').next().unwrap_or_default();
            if !match kind { "policy" => d.find_policy(rest).is_some(), "action" => actions.contains(rest), "panel" => d.has_text(&format!("card.panel.{}", rest.replace('/', "."))), _ => false } { bad.push(format!("{id}: lever {l}")); }
        }
    }
    for lang in ["pl", "en"] {
        for (k, v) in d.texts()[lang].iter().filter(|(k, _)| k.starts_with("concept.") || k.starts_with("card.")) {
            if v.trim().is_empty() || !d.has_text(k) { bad.push(format!("{lang} {k}: missing")); }
            for l in links(v) { if !known(&l) { bad.push(format!("{lang} {k}: link {l}")); } }
        }
    }
    for p in &d.policies { if !d.has_text(&format!("concept.policy.{}.about", p.id)) { bad.push(format!("policy {}: no text", p.id)); } }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn items(d: &GameData, w: &World, c: &Country, id: &str, pattern: &str) -> Vec<String> {
    let texts = |p: &str| { let (a, b) = p.split_once("{}").unwrap_or((p, "")); d.texts()["en"].iter().filter_map(|(k, _)| k.strip_prefix(a).and_then(|k| k.strip_suffix(b)).filter(|k| !k.is_empty() && !k.contains('.')).map(String::from)).collect::<Vec<_>>() };
    match (id, pattern) {
        ("good.use", _) => ["households", "government", "investment", "industry"].map(|u| format!("steel:{u}")).to_vec(),
        ("industry.input", _) => vec!["steelmaking:iron_ore".into()],
        ("good.from" | "good.to" | "good.from_share", _) => {
            let name = if id == "good.from_share" { "crude_oil" } else { "steel" };
            let g = d.find_good(name).unwrap().i();
            let sells = |from: CountryId, to: CountryId| w.trade.shares[to.i()][g].iter().position(|s| s.0 == from).and_then(|k| w.trade.plan[to.i()][g].get(k)).copied().unwrap_or(0.0);
            let deal = |o: CountryId| if id == "good.to" { sells(c.id, o) } else { sells(o, c.id) };
            w.country_ids().filter(|o| *o != c.id && deal(*o) > 0.0).max_by(|a, b| deal(*a).total_cmp(&deal(*b))).map(|o| format!("{name}:{}", o.0)).into_iter().collect()
        }
        ("trade.exports_to" | "trade.imports_from", _) => w.country_ids().filter(|o| *o != c.id && w.trade.flow[o.i()][c.id.i()] > 0.0 && w.trade.flow[c.id.i()][o.i()] > 0.0).take(1).map(|o| o.0.to_string()).collect(),
        ("gang.influence" | "gang.power" | "gang.heat", _) => vec![c.id.0.to_string()],
        ("coin.holder", _) => vec![],
        (_, "coin") => w.crypto.iter().map(|k| k.code.clone()).collect(),
        (_, "project") => (0..w.network.projects.len()).map(|i| i.to_string()).collect(),
        (_, "law") => c.politics.laws.iter().rev().take(5).map(|l| l.cause.0.to_string()).collect(),
        (_, "rollout") => c.politics.delivery.list.iter().map(|r| r.law.0.to_string()).collect(),
        (_, "entity:country") => vec!["0".into(), "7".into()],
        (_, "entity:person") => vec![],
        ("generation" | "generation_trust" | "generation_protest", _) => c.society.generations.list.iter().map(|g| g.born.to_string()).collect(),
        ("disaster_force" | "disaster_dead", _) => w.climate.disasters.iter().filter(|g| g.country == c.id).flat_map(|g| [g.id.to_string(), format!("{}:{}", g.id, g.sites[0].region.0)]).collect(),
        (_, "disaster") => w.climate.disasters.iter().filter(|g| g.country == c.id).map(|g| g.id.to_string()).collect(),
        ("warning_chance" | "warning_force", _) => w.climate.warnings.iter().filter(|x| w.region_loc[x.region.i()].0 == c.id).map(|x| format!("{}:{}", x.region.0, x.kind.id())).collect(),
        (_, "plain") => vec![],
        (_, p) => texts(p),
    }
}

fn walk(g: &Game, v: Viewer, c: CountryId, bad: &mut Vec<String>, found: &mut BTreeMap<String, bool>) -> (usize, f64) {
    let (d, w) = (&g.engine.data, &g.engine.world);
    let iso = &w.country(c).iso3;
    let (mut n, mut slow) = (0, 0f64);
    for (id, k) in d.concepts.iter() {
        let co = w.country(c);
        let subjects: Vec<EntityRef> = match id.split('.').next().unwrap() {
            "firm" => co.firms.iter().take(1).map(|f| EntityRef::Firm(f.id)).collect(),
            "region" => vec![EntityRef::Region(co.capital)],
            "gang" => w.gangs.iter().enumerate().filter(|(_, g)| g.home == c).take(1).map(|(i, _)| EntityRef::Gang(GangId(i as u16))).collect(),
            "opinion" | "influence" | "trait" | "skill" => vec![EntityRef::Person(co.politics.government.leader)],
            _ => vec![EntityRef::Country(c)],
        };
        let family = id.strip_suffix(".*");
        let topics: Vec<String> = match family {
            Some("policy") => d.policies.iter().map(|p| format!("policy.{}", p.id)).collect(),
            Some(f) => items(d, w, co, id, &k.name).into_iter().map(|x| format!("{f}.{x}")).collect(),
            None if k.item.is_empty() => vec![id.clone()],
            None => items(d, w, co, id, &k.item).into_iter().map(|x| format!("{id}/{x}")).collect(),
        };
        for t in topics {
            for s in &subjects {
                let clock = Instant::now();
                let r = ni_server::cards::card(g, v, &json!({"topic": t, "subject": s}));
                slow = slow.max(clock.elapsed().as_secs_f64() * 1e3);
                n += 1;
                let r = match r { Ok(r) => r, Err(e) => { bad.push(format!("{iso} {t}: {e}")); continue } };
                for f in ["name", "about"] { if raw(r[f].as_str().unwrap_or_default()) { bad.push(format!("{iso} {t}: {f} is {}", r[f])); } }
                for list in ["parts", "facts", "changes", "affects", "levers"] {
                    for x in r[list].as_array().unwrap() { for f in ["name", "text"] { if x.get(f).is_some_and(|s| raw(s.as_str().unwrap_or_default()) ) { bad.push(format!("{iso} {t}: {list} {x}")); } } }
                }
                let sum: f64 = r["parts"].as_array().unwrap().iter().filter_map(|p| p["value"].as_f64()).sum();
                let whole = r["total"]["value"].as_f64().or(r["value"]["now"].as_f64());
                if let Some(x) = whole.filter(|_| !r["parts"].as_array().unwrap().is_empty()) {
                    if (sum - x).abs() > 0.01 * x.abs().max(1e-6) { bad.push(format!("{iso} {t}: parts give {sum}, the value is {x}")); }
                    let size: f64 = r["parts"].as_array().unwrap().iter().filter_map(|p| p["value"].as_f64()).map(f64::abs).sum();
                    if r["residual"].as_f64().is_some_and(|q| q.abs() > 0.25 * size) { bad.push(format!("{iso} {t}: most of it is unexplained, {} of {x}", r["residual"])); }
                }
                for x in r["changes"].as_array().into_iter().flatten().filter(|x| x["points"] != true) { if x["value"].as_f64().is_some_and(|q| q.abs() > 1.0) { bad.push(format!("{iso} {t}: a cause of {} is not a share", x["value"])); } }
                if r["value"]["now"].is_number() && r["unit"] == "" { bad.push(format!("{iso} {t}: a value without a unit")); }
                if k.kind == "metric" && v.sees(c) {
                    if r["knowledge"] == "unknown" { bad.push(format!("{iso} {t}: nothing known at home")); }
                    *found.entry(id.clone()).or_insert(false) |= r.get("value").is_some();
                }
            }
        }
    }
    for id in g.engine.actions().map(|a| a.id.clone()).collect::<Vec<_>>() {
        n += 1;
        match ni_server::cards::card(g, v, &json!({"topic": format!("action.{id}")})) {
            Ok(r) => {
                let texts = r["warnings"].as_array().into_iter().flatten().chain([&r["name"], &r["about"]]);
                for x in texts.filter(|x| raw(x.as_str().unwrap_or_default())) { bad.push(format!("{iso} action.{id}: {x}")); }
            }
            Err(e) => bad.push(format!("{iso} action.{id}: {e}")),
        }
    }
    (n, slow)
}

#[test]
fn cards_work_at_home_and_keep_foreign_secrets() {
    let d = data();
    let mut found = BTreeMap::new();
    let mut bad = vec![];
    for iso in ["POL", "MNG"] {
        let me = d.find_country(iso).unwrap();
        let meta: Meta = serde_json::from_value(json!({"name": "cards", "mode": "play", "lang": "en", "players": [{"id": 0, "name": "me", "country": me, "turn_months": 1, "ready": false, "online": true, "interrupt": 60.0}]})).unwrap();
        assert_eq!(meta.mode, Mode::Play);
        let mut g = Game { engine: ni_server::new_engine(d.clone(), 5, "en"), meta };
        for _ in 0..3 { g.engine.step(&[]); }
        let v = Viewer { country: Some(me), omniscient: false };
        let (n, slow) = walk(&g, v, me, &mut bad, &mut found);
        println!("{iso}: {n} cards, the slowest {slow:.1} ms");
        let other = d.find_country("DEU").unwrap();
        walk(&g, v, other, &mut bad, &mut found);
        for (id, c) in d.concepts.iter().filter(|(_, c)| c.secret && c.kind == "metric") {
            let topic = match id.as_str() { "pillar_loyalty" | "pillar_power" => format!("{id}/army"), "office_competence" => format!("{id}/finance"), "grievance" => format!("{id}/workers"), "good.reserve" => format!("{id}/crude_oil"), _ => id.clone() };
            let Ok(r) = ni_server::cards::card(&g, v, &json!({"topic": topic, "subject": EntityRef::Country(other)})) else { continue };
            let open = ["parts", "facts", "changes", "levers"].iter().any(|k| !r[*k].as_array().unwrap().is_empty());
            if open || r["knowledge"] == "exact" && c.kind == "metric" || r["knowledge"] == "unknown" && r.get("value").is_some() { bad.push(format!("{id} gives away {r}")); }
        }
        for (id, c) in d.concepts.iter().filter(|(_, c)| c.inside && !c.secret) {
            let Ok(r) = ni_server::cards::card(&g, v, &json!({"topic": id, "subject": EntityRef::Country(other)})) else { continue };
            if ["parts", "facts", "changes"].iter().any(|k| !r[*k].as_array().unwrap().is_empty()) { bad.push(format!("{id} ({}) shows a foreign breakdown", c.kind)); }
        }
    }
    println!("no value yet: {:?}", found.iter().filter(|x| !x.1).map(|x| x.0).collect::<Vec<_>>());
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} problems\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_card_of_a_foreign_state_says_only_what_our_services_think() {
    let d = data();
    let (me, other) = (d.find_country("POL").unwrap(), d.find_country("USA").unwrap());
    let g = Game { engine: ni_server::new_engine(d.clone(), 5, "en"), meta: serde_json::from_value(json!({"name": "cards", "mode": "play", "lang": "en", "players": []})).unwrap() };
    let v = Viewer { country: Some(me), omniscient: false };
    let w = &g.engine.world;
    for (of, viewer) in [(other, v), (me, v), (other, Viewer { country: Some(me), omniscient: true })] {
        let card = ni_server::cards::card(&g, viewer, &json!({"topic": EntityRef::Country(of)})).unwrap();
        let page = ni_server::views::government(&g, viewer, &json!({"country": of})).unwrap();
        for k in ["approval", "stability"] {
            let shown = card["facts"].as_array().unwrap().iter().find(|f| f["topic"] == k).unwrap()["value"].as_f64().unwrap();
            let truth = if k == "approval" { w.country(of).politics.approval } else { w.country(of).politics.stability };
            let right = if viewer.sees(of) { truth } else { ni_people::estimate(w, me, of, k, ni_people::rules::rules(&d)).unwrap().value };
            assert!((shown - right).abs() < 1e-9, "{k} on the card {shown}, known {right}");
            assert!((page[k].as_f64().unwrap() - right).abs() < 1e-9, "{k} on the page {}, known {right}", page[k]);
        }
    }
    assert!((ni_people::estimate(w, me, other, "stability", ni_people::rules::rules(&d)).unwrap().value - w.country(other).politics.stability).abs() > 1e-6);
}
