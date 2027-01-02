mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

#[test]
fn every_text_exists_in_both_languages() {
    let d = data();
    let mut missing = std::collections::BTreeSet::new();
    let mut need = |k: String| if !d.has_text(&k) { missing.insert(k); };
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let Ok(s) = std::fs::read_to_string(f.unwrap().path()) else { continue };
        for lit in s.split('"').skip(1).step_by(1) {
            let ok = lit.contains('.') && lit.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_') && !lit.ends_with('.') && !lit.starts_with('.');
            if !ok { continue; }
            match lit.split('.').next().unwrap() {
                "memory" | "reason" | "finding" | "warn" | "why" | "cause" | "result" | "opres" | "plot" | "post" | "unit" | "pending" => need(lit.to_string()),
                "press" if lit.matches('.').count() == 1 || lit.starts_with("press.head") => need(lit.to_string()),
                "press" => { need(format!("{lit}.title")); need(format!("{lit}.body")); }
                "people" if s.contains(&format!("_event(w, a, \"{lit}\"")) || s.contains(&format!("_event(w, c, \"{lit}\"")) || s.contains(&format!("], \"{lit}\"")) => { need(format!("event.{lit}.title")); need(format!("event.{lit}.body")); }
                _ => {}
            }
        }
    }
    for a in PeopleSystem.actions(&data()) {
        need(format!("action.{}", a.id));
        need(format!("action.{}.desc", a.id));
    }
    for k in ops::KINDS { for t in ["op.", "cause.people."] { need(format!("{t}{}", k)); } for r in ["ok", "fail"] { need(format!("opres.{}.{r}", k)); } need(format!("why.ai.people.{}", if ["plan", "trap", "surveil", "bribe", "threaten", "fabricate", "kidnap", "interrogate"].contains(&k) { "deal" } else { k })); }
    for a in ["lobby", "support", "finance", "capital", "strike", "speak", "defect", "flee"] { need(format!("event.people.act_{a}.title")); need(format!("event.people.act_{a}.body")); }
    for m in ops::METRICS { need(format!("metric.{m}")); }
    for m in ops::DEMANDS { need(format!("demand.people.{m}")); }
    for s in make::secret_keys() { need(format!("secret.{s}")); need(format!("story.{s}")); }
    for g in make::GOALS { need(format!("goal.{g}")); }
    for t in TIES { let k = attitude::tie_id(t); need(format!("tie.{k}")); need(format!("reason.tie_{k}")); need(format!("why.people.tie_{k}")); if t != TieKind::Rival { need(format!("reason.tie_{k}_bad")); } }
    for r in ["impact_via", "impact_self", "unknown", "views", "opposition", "duty", "conditions", "outlook"] { for s in ["good", "bad"] { need(format!("reason.{r}_{s}")); } }
    for s in ["friendly", "neutral", "hostile"] { for g in ["politics", "economy", "world", "crime"] { for n in 0..3 { need(format!("press.comment.{g}.{s}.{n}")); } } }
    for s in ["friendly", "hostile", "tabloid"] { for n in 0..4 { need(format!("press.head.{s}.{n}")); } }
    for s in ["friendly", "hostile", "high", "low"] { for n in 0..4 { need(format!("press.opinion.{s}.{n}.title")); need(format!("press.opinion.{s}.{n}.body")); } }
    for s in ["good", "bad", "view_good", "view_bad"] { for n in 0..3 { need(format!("press.voice.{s}.{n}.title")); need(format!("press.voice.{s}.{n}.body")); } }
    for i in ["inflation", "unemployment", "growth", "bond_yield", "stock_index", "fx"] { for u in ["up", "down"] { need(format!("press.econ.{i}_{u}.title")); need(format!("press.econ.{i}_{u}.body")); } }
    for n in 0..2 {
        for i in ["greet", "opinion", "praise", "insult", "other"] { for m in ["warm", "cool", "hostile"] { need(format!("talk.{i}.{m}.{n}")); } }
        for i in ["support", "silence", "information", "resign"] { for m in ["agree", "price", "refuse"] { need(format!("talk.{i}.{m}.{n}")); } }
        for i in ["agent", "treaty"] { for m in ["agree", "refuse"] { need(format!("talk.{i}.{m}.{n}")); } }
        for m in ["scared", "defiant"] { need(format!("talk.threat.{m}.{n}")); }
        for m in ["good", "bad"] { need(format!("talk.tail.{m}.{n}")); }
    }
    for s in ["none", "interception", "victim", "certain", "suspects", "service"] { need(format!("source.people.{s}")); }
    for s in ["opinion", "support", "silence", "information", "treaty", "agent", "resign", "threat"] { need(format!("suggest.people.{s}")); }
    for s in ["leak", "intercept", "caught", "victim", "fake", "court", "committee", "open"] { need(format!("route.{s}")); }
    for x in files::WAYS { need(format!("files.way.{x}")); need(format!("choice.give_file.way.{x}")); need(format!("cause.people.files_{x}")); }
    for x in ["court", "leak", "party", "committee", "person", "state", "tribunal", "none"] { need(format!("table.effect.file.{x}")); if x != "none" { need(format!("pending.people.give_file.{x}")); } }
    for x in ["bill.votes", "bill.none", "warning.ours", "warning.caught", "warning.target", "warning.given", "figure"] { need(format!("table.effect.{x}")); }
    for x in ["file.which", "file.court.good", "file.court.part", "file.court.none", "file.leak.yes", "file.party.used", "file.party.held", "file.state.yes", "file.committee.yes", "file.tribunal.yes", "file.person.yields", "file.person.defies", "file.no", "file.weak", "file.clean", "file.dirty", "file.empty", "file.abroad", "bill.for", "bill.against", "bill.unsure", "warning.home.grave", "warning.home.calm", "warning.ours.grave", "warning.ours.calm", "warning.caught", "warning.known", "warning.target", "warning.given", "figure.moved", "figure.flat"] { for n in 0..rules::rules(&d).talk.answers { need(format!("talk.{x}.{n}")); } }
    for x in &files::rules(&d).figures { need(format!("concept.{x}")); }
    for l in &files::rules(&d).links { need(format!("secret.{}", l.deed)); need(format!("story.{}", l.deed)); }
    for i in 0..8 { need(format!("trap.detail.{i}")); if i < 7 { need(format!("agency.{i}")); } }
    for p in &engine(1).world.people {
        need(make::role_key(p));
        for r in &p.family { need(format!("relation.{}", r.relation)); }
    }
    assert!(missing.is_empty(), "missing: {missing:#?}");
}

#[test]
fn everything_shown_to_the_player_is_rendered() {
    let mut e = engine(21);
    let c = id("RUS");
    rich(&mut e, c);
    for x in e.world.country_ids().collect::<Vec<_>>() { rich(&mut e, x); }
    let date = e.world.date;
    let causes: Vec<CauseId> = (0..3).map(|i| e.world.cause(Some(c), "cause.people.focus", args! {"country" => E::Country(CountryId(i))}, false)).collect();
    for p in e.world.people.iter_mut() { if p.id.0 % 3 == 0 { p.memories.push(Memory { cause: Some(causes[p.id.i() % 2]), ..Memory::new(date, E::Country(p.country), -0.8, "memory.dismissed") }); p.traits.loyalty *= 0.4; } }
    let mut rng = Rng::derive(3, 0, "test", 0);
    for month in 0..14 {
        for x in e.world.country_ids().filter(|x| e.world.country(*x).full()).collect::<Vec<_>>() {
            let list = e.candidates(x);
            if let Some(k) = rng.pick(&list) { let _ = e.execute(cmd(x, &k.action, k.params.clone())); }
        }
        let people: Vec<PersonId> = e.world.people.iter().filter(|p| p.active() && p.influence > 0.3).map(|p| p.id).collect();
        for a in ["intimidate", "kidnap", "assassinate", "fabricate", "bribe", "threaten", "surveil", "disclose", "interrogate", "arrest"] {
            let p = *rng.pick(&people).unwrap();
            let mut prm = json!({"person": E::Person(p), "against": "person", "text": "Połamiemy ci ręce.", "amount": 1.0, "story": "affair", "audience": "public", "demand": "support"});
            if month % 3 == 0 { prm["relative"] = json!(0); }
            let _ = e.execute(cmd(c, &format!("people.{a}"), prm));
        }
        e.step_month(&[]);
    }
    let w = &e.world;
    let ctx = e.ctx();
    let bad = |s: &str| s.contains(['{', '}', '#']) || ["person:", "country:", "media:"].iter().any(|k| s.contains(k)) || s.split_whitespace().any(|x| x.find('.').is_some_and(|i| i > 1 && x[i + 1..].starts_with(|c: char| c.is_ascii_lowercase()) && x[..i].chars().all(|c| c.is_ascii_lowercase() || c == '_')));
    let mut seen = std::collections::BTreeSet::new();
    for lang in ["pl", "en"] {
        for x in w.events.iter().filter(|x| x.key.starts_with("people.")) {
            seen.insert(x.key.clone());
            for part in ["title", "body"] { let s = w.render(&data(), lang, &format!("event.{}.{part}", x.key), &x.args); assert!(!bad(&s), "{lang} {}: {s} {:?}", x.key, x.args); }
        }
        for co in w.countries.iter().filter(|c| c.full()) {
            for m in 1..=12 {
                for a in newspaper(w, &ctx, me(co.id), w.date.plus(-m), lang)["articles"].as_array().unwrap() {
                    let s = format!("{} {}", a["title"].as_str().unwrap(), a["body"].as_str().unwrap());
                    assert!(!bad(&s), "{lang}: {s}");
                    assert!(["front", "politics", "economy", "world", "crime", "opinion"].contains(&a["section"].as_str().unwrap()));
                }
            }
        }
        for p in w.people.iter().filter(|p| p.country == c) {
            for r in reasons(w, me(c), p.id, ni_people::rules::rules(&data())) { let s = w.render(&data(), lang, &r.key, &r.args); assert!(!bad(&s), "{s}"); }
        }
        for f in &w.country(c).services.findings { if f.key != "finding.people.metric" { let s = w.render(&data(), lang, &f.key, &f.args); assert!(!bad(&s), "{s}"); } }
    }
    assert!(seen.len() > 20, "{seen:?}");
    for m in ["operations", "findings", "services", "conversations", "media"] { e.query(me(c), &format!("people.{m}"), &json!({})).unwrap(); }
    assert!(e.query(me(id("POL")), "people.operations", &json!({"country": E::Country(c)})).unwrap().as_array().unwrap().iter().all(|o| o["actor"] == json!(id("POL"))));
    let p = w.country(c).politics.leader();
    assert!(e.query(me(c), "people.person", &json!({"person": E::Person(p)})).unwrap()["reasons"].is_array());
    let n = e.query(me(c), "people.network", &json!({"entity": E::Person(p), "depth": 2, "limit": 50})).unwrap();
    assert!(n["nodes"].as_array().unwrap().len() <= 50 && !n["edges"].as_array().unwrap().is_empty());
    let hidden = |v: &Value| v["edges"].as_array().unwrap().iter().filter(|x| x["secret"] == true).count();
    let all = e.query(Viewer { country: None, omniscient: true }, "people.network", &json!({"entity": E::Agency(c, 1), "depth": 2, "limit": 200})).unwrap();
    let ours = e.query(me(id("NOR")), "people.network", &json!({"entity": E::Agency(c, 1), "depth": 2, "limit": 200})).unwrap();
    assert!(hidden(&all) > hidden(&ours));
}
