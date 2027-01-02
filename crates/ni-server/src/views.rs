use crate::game::*;
use crate::game::Mode;
use crate::live::Tell;
use ni_core::prelude::*;
use std::sync::{Arc, atomic::Ordering};

pub fn envelope(id: Value, r: Result<Value, String>) -> Value { match r { Ok(v) => json!({"id": id, "ok": true, "result": v}), Err(e) => json!({"id": id, "ok": false, "error": e}) } }
fn address(q: &ni_llm::Provider) -> Result<(), String> {
    let fits = q.base_url.is_empty() || ["https://", "http://127.0.0.1", "http://localhost"].iter().any(|x| q.base_url.starts_with(x));
    if fits { Ok(()) } else { Err(format!("{}: the address must start with https://", q.label)) }
}
pub fn slow(m: &str) -> bool { matches!(m, "talk.send" | "law.translate" | "why.ask" | "why.study" | "speech.read" | "minds.estimate" | "llm.test" | "llm.models" | "llm.download" | "llm.local" | "game.new" | "game.load" | "game.rewind" | "lesson.open" | "lesson.next" | "lesson.free" | "lesson.result" | "lab.report" | "scenario.check" | "scenario.draft" | "save.read" | "save.write") }

fn who(g: &Game, player: u8) -> Result<(&Player, Viewer), String> {
    let p = g.meta.players.iter().find(|p| p.id == player).ok_or("unknown player")?;
    Ok((p, Viewer { country: p.country, omniscient: g.meta.mode != Mode::Play }))
}
fn country(g: &Game, p: &Value, v: Viewer) -> Result<CountryId, String> {
    match &p["country"] {
        Value::String(s) => g.engine.data.find_country(s).ok_or(format!("unknown country {s}")),
        Value::Number(n) => n.as_u64().filter(|i| (*i as usize) < g.engine.world.countries.len()).map(|i| CountryId(i as u16)).ok_or("unknown country".into()),
        _ => v.country.ok_or("choose a country".into()),
    }
}
fn command(g: &Game, player: u8, p: &Value) -> Result<Command, String> {
    let (me, v) = who(g, player)?;
    let (actor, source) = match g.meta.mode {
        Mode::Play => (me.country.ok_or("you do not run a country")?, Source::Player),
        Mode::Editor | Mode::Observer if p["action"].as_str().is_some_and(|a| a.starts_with("god.")) => (country(g, p, v).ok().or_else(|| g.engine.world.country_ids().next()).ok_or("choose a country")?, Source::Editor),
        Mode::Editor => (country(g, p, v)?, Source::Editor),
        Mode::Observer => return Err("an observer gives no orders".into()),
    };
    let action = p["action"].as_str().ok_or("no action given")?;
    if matches!(action, "editor.control" | "editor.minds") && g.meta.mode == Mode::Play { return Err("only in editor mode".into()); }
    let mut params = p.get("params").cloned().unwrap_or(json!({}));
    for def in g.engine.actions().filter(|a| a.id == action).flat_map(|a| &a.params) {
        let Some(i) = params.get(&def.id).and_then(Value::as_u64).map(|i| i as usize) else { continue };
        match def.kind {
            ParamKind::Country if i < g.engine.data.countries.len() => params[&def.id] = json!(g.engine.data.countries[i].iso3),
            ParamKind::Region if i < g.engine.world.region_loc.len() => params[&def.id] = json!(EntityRef::Region(RegionId(i as u16))),
            _ => {}
        }
    }
    Ok(Command::new(actor, source, action, params))
}

pub fn handle(s: &Arc<Shared>, player: u8, method: &str, p: &Value) -> Result<Value, String> { handle_live(s, player, method, p, &|_, _| {}) }
pub fn handle_live(s: &Arc<Shared>, player: u8, method: &str, p: &Value, say: &(dyn Fn(&str, Value) + Sync)) -> Result<Value, String> {
    let tell = |of: &str| Tell { say, stop: s.asking.begin(player, of) };
    let text = |k: &str| p[k].as_str().ok_or(format!("missing “{k}”"));
    let hub = &s.hub;
    match method {
        "hello" => Ok(json!({"game": "National Interest", "version": env!("CARGO_PKG_VERSION")})),
        "static.defs" => Ok(defs(s)),
        "static.era" => { let d = s.era(p["start"].as_i64().map_or(s.data.start, |y| y as i32))?; Ok(json!({"start": d.start, "countries": countries(&d)})) }
        "game.new" => s.new_game(p),
        "game.load" => s.load(text("file")?),
        "game.saves" => Ok(s.list_saves()),
        "game.save" => { s.played(p); if s.busy() { return Err("the turn is being calculated".into()); } s.with(|g| s.save(g, text("name")?)).map(|_| json!({})) }
        "game.times" => s.with(|g| Ok(s.times(g))),
        "game.rewind" => s.rewind(text("file")?),
        m if m.starts_with("scenario.") || m.starts_with("save.") => crate::scenario::shelf::handle(s, m, p),
        "office.alone" => crate::office::alone(s, |g| Ok(who(g, player)?.1)),
        "office.attempt" => crate::office::attempt(s, |g| Ok(who(g, player)?.1), p),
        m if m.starts_with("office.") => crate::office::handle(s, |g| Ok(who(g, player)?.1), m, p),
        m if m.starts_with("guide.") => crate::guide::handle(s, |g| Ok(who(g, player)?.1), m, p),
        m if m.starts_with("wall.") => crate::wall::handle(s, |g| Ok(who(g, player)?.0.id), m, p),
        m if m.starts_with("record.") => crate::annals::handle(s, m, p),
        m if m.starts_with("lesson.") => crate::lesson::handle(s, m, p),
        m if m.starts_with("minds.") => crate::minds::view::handle(s, |g| Ok(who(g, player)?.1), player == 0, m, p),
        "lab.start" => crate::lab::start(s, p),
        "lab.compare" => crate::lab::start_family(s, p),
        "lab.status" => Ok(crate::lab::status(s)),
        "lab.cancel" => Ok(crate::lab::cancel(s)),
        "lab.list" => Ok(crate::lab::list(s)),
        "lab.report" => crate::lab::report(s, text("name")?),
        "lab.remove" => crate::lab::remove(s, text("name")?),
        "game.leave" => { s.played(p); s.leaving(); if s.private.load(std::sync::atomic::Ordering::SeqCst) { crate::net::farewell(s); } Ok(json!({})) }
        "game.status" => s.with(|g| Ok(s.status(g))),
        "game.end_turn" => { s.played(p); s.end_turn(player) }
        "game.settings" => {
            if p["lang"].is_string() { s.papers().clear(); }
            s.with_idle(|g| {
            if let Some(l) = p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)) { g.meta.lang = l.into(); g.engine.world.settings.lang = l.into(); }
            let q = g.meta.players.iter_mut().find(|q| q.id == player).ok_or("unknown player")?;
            if let Some(m) = p["turn_months"].as_u64() { if ![1, 3, 6, 12].contains(&m) { return Err("a turn lasts 1, 3, 6 or 12 months".into()); } q.turn_months = m as u32; }
            if let Some(x) = p["interrupt"].as_f64() { q.interrupt = x.clamp(0.0, 101.0); }
            Ok(json!(q))
        })}
        "game.auto" => {
            s.with(|g| if g.meta.mode == Mode::Play { Err("available in observer and editor modes".into()) } else { Ok(()) })?;
            if let Some(d) = p["delay_ms"].as_u64() { s.delay_ms.store(d.min(10_000) as u32, Ordering::SeqCst); }
            if let Some(on) = p["on"].as_bool() { s.auto.store(on, Ordering::SeqCst); s.notify(); }
            Ok(json!({"auto": s.auto.load(Ordering::SeqCst)}))
        }
        "chat.send" => { s.push("chat", json!({"player": player, "text": text("text")?.chars().take(500).collect::<String>()})); Ok(json!({})) }

        "action.preview" => s.with(|g| Ok(json!(g.engine.preview(&command(g, player, p)?)?))),
        "action.execute" => s.with_idle(|g| { let c = command(g, player, p)?; if c.action.starts_with("god.") { s.mark(g); } let step = if g.meta.mode == Mode::Play { None } else { crate::scenario::step::record(&g.engine, &c.action, &c.params, c.actor, None).ok() }; let deed = c.clone(); let o = g.engine.execute(c)?; crate::lesson::heard(s, &deed); if g.meta.mode == Mode::Play { s.office.lock().unwrap_or_else(|e| e.into_inner()).heard(&g.engine.data, &g.engine.world, &deed, &o); } Ok(json!({"step": step, "text": g.engine.world.render(&g.engine.data, &g.meta.lang, &o.key, &o.args), "outcome": o})) }),
        "talk.send" => { let a = s.with(|g| who(g, player)?.1.country.ok_or("you do not run a country".into()))?; s.talk_live(a, p, &tell("talk")) }
        "law.translate" => { let a = s.with(|g| { let v = who(g, player)?.1; country(g, p, v) })?; s.translate_law_live(a, text("text")?, &tell("law")) }
        "ask.stop" => Ok(json!({"stopped": s.asking.stop(player, text("of")?)})),
        "why.ask" => { let v = s.with(|g| Ok(who(g, player)?.1))?; s.why(v, text("question")?) }
        "why.study" => { let v = s.with(|g| Ok(who(g, player)?.1))?; s.study(v, text("question")?) }
        "speech.read" => { let a = s.with(|g| who(g, player)?.1.country.ok_or("you do not run a country".into()))?; s.read_speech(a, text("text")?) }
        "press.issue" => {
            let (v, d) = s.with(|g| {
                let mut v = who(g, player)?.1;
                if v.omniscient { v.country = Some(country(g, p, v)?); }
                Ok((v, p["date"].as_i64().map_or(g.engine.world.date.plus(-1), |d| Date(d as i32))))
            })?;
            s.newspaper(v, d)
        }

        "llm.info" => Ok(hub.describe()),
        "llm.config" => { let c: ni_llm::Config = serde_json::from_value(p["config"].clone()).map_err(|e| e.to_string())?; for q in &c.providers { address(q)?; } hub.set_config(c)?; s.reprint(); Ok(hub.describe()) }
        "llm.key" => { hub.set_key(text("provider")?, p["key"].as_str().unwrap_or(""))?; s.reprint(); Ok(json!({})) }
        "llm.test" => { let q: ni_llm::Provider = serde_json::from_value(p["provider"].clone()).map_err(|e| e.to_string())?; address(&q)?; hub.test(&q, p["key"].as_str()).map(|t| { s.reprint(); json!(t) }) }
        "llm.models" => hub.list(text("provider")?).map(|l| json!(l)),
        "llm.local" => { let mut c = hub.config(); c.local = serde_json::from_value(p["local"].clone()).map_err(|e| e.to_string())?; if c.local.enabled { hub.local.start(&c.local)?; if let Err(e) = hub.local.wait(&c.local, 150) { hub.local.stop(); return Err(e); } } else { hub.local.stop(); } hub.set_config(c)?; Ok(hub.describe()) }
        "llm.download" => hub.local.download(text("url")?).map(|f| json!({"file": f})),

        "compare.start" => crate::batch::compare_in_background(s, p),
        "compare.report" => Ok(s.report.lock().unwrap().clone()),

        "world.lands" => s.with(|g| Ok(lands(g))),
        "world.map" => s.with(|g| map(g, who(g, player)?.1, p)),
        "world.flows" => s.with(|g| flows(g, who(g, player)?.1, p)),
        "world.countries" => s.with(|g| { let v = who(g, player)?.1; Ok(json!(g.engine.world.countries.iter().filter(|c| c.alive()).map(|c| json!({
            "id": c.id, "iso3": c.iso3, "gdp": c.econ.m.gdp / c.econ.m.fx.max(1e-9), "population": c.population(), "growth": c.econ.m.growth, "inflation": c.econ.m.inflation, "unemployment": c.econ.m.unemployment, "approval": known(g, v, c.id, "approval"),
            "stability": known(g, v, c.id, "stability"), "estimated": !v.sees(c.id), "regime": c.politics.regime, "leader": g.engine.world.people.get(c.politics.leader().i()).map(|p| p.called(&g.meta.lang)), "controller": c.controller })).collect::<Vec<_>>())) }),
        "world.country" => s.with(|g| country_view(g, who(g, player)?.1, p)),
        "world.region" => s.with(|g| region_view(g, p)),
        "world.history" => s.with(|g| {
            let v = who(g, player)?.1;
            let c = g.engine.world.country(country(g, p, v)?);
            let keys = measures(p, v, &[c.id])?;
            Ok(json!({"start": g.engine.world.settings.start, "series": keys.iter().filter_map(|k| Some((k.to_string(), c.history.get(*k)?))).collect::<std::collections::BTreeMap<_, _>>()}))
        }),
        "world.histories" => s.with(|g| histories(g, who(g, player)?.1, p)),
        "world.explain" => s.with(|g| {
            let w = &g.engine.world;
            let v = who(g, player)?.1;
            let id = country(g, p, v)?;
            if !v.omniscient && v.country != Some(id) { return Err("only that state's government knows the reasons".into()); }
            let parts = w.country(id).explain.sum(text("metric")?, p["months"].as_u64().unwrap_or(12) as usize);
            Ok(json!(parts.iter().take(12).map(|x| {
                let cause = x.cause.and_then(|c| w.causes.get(c.i())).filter(|c| !c.secret || v.omniscient || c.actor == v.country);
                json!({"text": g.engine.data.text(&g.meta.lang, &x.key), "value": x.value, "cause": cause.map(|c| w.render(&g.engine.data, &g.meta.lang, &c.key, &c.args)), "by_model": cause.is_some() && x.cause.is_some_and(|c| w.minds.behind_cause(c).is_some())})
            }).collect::<Vec<_>>()))
        }),
        "explain.why" => s.with(|g| crate::why::read(g, who(g, player)?.1, p, false)),
        "explain.chain" => s.with(|g| crate::why::read(g, who(g, player)?.1, p, true)),
        "explain.card" => s.with(|g| crate::cards::card(g, who(g, player)?.1, p)),
        "world.events" => s.with(|g| {
            let w = &g.engine.world;
            let v = who(g, player)?.1;
            let since = p["since"].as_i64().map_or(w.date.plus(-12), |d| Date(d as i32));
            let only = match p.get("country") { Some(x) if !x.is_null() => Some(country(g, p, v)?), _ => None };
            let min = p["min"].as_f64().unwrap_or(0.0);
            let open = |e: &&Event| v.omniscient || v.country.is_some_and(|c| e.visible_to(c));
            if let Some(ids) = p["ids"].as_array() {
                let ids: std::collections::BTreeSet<u64> = ids.iter().filter_map(Value::as_u64).collect();
                return Ok(json!(ids.into_iter().filter_map(|i| w.events.get(i as usize)).filter(open).map(|e| event_view(g, v, e)).collect::<Vec<_>>()));
            }
            let from = w.events.partition_point(|e| e.date < since);
            let to = p["until"].as_i64().map_or(w.events.len(), |d| w.events.partition_point(|e| i64::from(e.date.0) < d)).max(from);
            let mut out: Vec<&Event> = w.events[from..to].iter().filter(|e| e.importance >= min && open(e) && only.is_none_or(|c| e.countries.contains(&c))).collect();
            if p["joined"] == true {
                let ties = crate::guide::compendium::Ties::of(g, v, &g.meta.lang);
                let circle = v.country.or(only).map(|c| ni_people::near::Circle::of(w, c));
                return Ok(json!(crate::digest::months(circle.as_ref(), out).iter().map(|x| {
                    let mut e = event_view(g, v, x.head);
                    e["explained"] = json!(ties.any(x.head, &format!("{} {}", e["title"].as_str().unwrap_or_default(), e["body"].as_str().unwrap_or_default())));
                    e["near"] = json!(x.near.id());
                    e["alike"] = json!(x.ids());
                    e["same"] = json!(x.rest.iter().all(|y| y.about(&g.engine.data) == x.head.about(&g.engine.data)));
                    e
                }).collect::<Vec<_>>()));
            }
            if out.len() > 400 { out.sort_by(|a, b| b.importance.total_cmp(&a.importance)); out.truncate(400); out.sort_by_key(|e| e.id); }
            let ties = crate::guide::compendium::Ties::of(g, v, &g.meta.lang);
            Ok(json!(out.iter().map(|e| { let mut x = event_view(g, v, e); x["explained"] = json!(ties.any(e, &format!("{} {}", x["title"].as_str().unwrap_or_default(), x["body"].as_str().unwrap_or_default()))); x }).collect::<Vec<_>>()))
        }),
        "world.name" => s.with(|g| Ok(json!(g.engine.world.name(&g.engine.data, text("entity")?.parse()?, &g.meta.lang)))),
        "world.search" => s.with(|g| {
            let w = &g.engine.world;
            let v = who(g, player)?.1;
            let only = match p.get("country") { Some(x) if !x.is_null() => Some(country(g, p, v)?), _ => None };
            let kinds: Vec<&str> = p["kinds"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let find = p["search"].as_str().unwrap_or("").to_lowercase();
            let mut all: Vec<(EntityRef, f64)> = vec![];
            for c in w.countries.iter().filter(|c| c.alive() && only.is_none_or(|o| o == c.id)) {
                if kinds.contains(&"country") { all.push((EntityRef::Country(c.id), 1e6)); }
                if kinds.contains(&"firm") { all.extend(c.firms.iter().filter(|f| !f.bankrupt).map(|f| (EntityRef::Firm(f.id), f.revenue_y / c.econ.m.fx.max(1e-9)))); }
                if kinds.contains(&"party") { all.extend((0..c.politics.parties.len()).filter(|i| c.politics.parties[*i].dissolved.is_none()).map(|i| (EntityRef::Party(c.id, i as u8), c.politics.parties[i].polls))); }
                if kinds.contains(&"media") { all.extend((0..c.media.len()).map(|i| (EntityRef::Media(c.id, i as u8), c.media[i].reach))); }
            }
            if kinds.contains(&"person") { all.extend(w.people.iter().filter(|x| x.status != LifeStatus::Dead && only.is_none_or(|o| o == x.country)).map(|x| (EntityRef::Person(x.id), x.influence))); }
            if kinds.contains(&"gang") { all.extend(w.gangs.iter().filter(|x| only.is_none_or(|o| o == x.home)).map(|x| (EntityRef::Gang(x.id), x.power))); }
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            let home = |e: EntityRef| match e { EntityRef::Country(c) | EntityRef::Party(c, _) | EntityRef::Media(c, _) => Some(c), EntityRef::Firm(f) => Some(f.country()), EntityRef::Person(x) => Some(w.person(x).country), EntityRef::Gang(x) => w.gangs.get(x.i()).map(|x| x.home), _ => None };
            Ok(json!(all.into_iter().map(|(e, _)| (e, g.engine.world.name(&g.engine.data, e, &g.meta.lang))).filter(|x| find.is_empty() || x.1.to_lowercase().contains(&find)).take(60).map(|(e, n)| json!({"id": e, "name": n, "country": home(e)})).collect::<Vec<_>>()))
        }),
        "ai.options" => s.with(|g| {
            let v = who(g, player)?.1;
            let c = country(g, p, v)?;
            if !v.sees(c) { return Err("you do not know this country's plans".into()); }
            Ok(json!(g.engine.candidates(c).iter().map(|o| json!({"text": g.engine.world.render(&g.engine.data, &g.meta.lang, &o.key, &o.args), "action": o.action, "params": o.params, "value": o.value})).collect::<Vec<_>>()))
        }),
        "politics.government" => s.with(|g| government(g, who(g, player)?.1, p)),
        m => s.with(|g| { let v = who(g, player)?.1; g.engine.query(v, m, p) }),
    }
}

const GUARDED: [&str; 4] = ["approval", "stability", "legitimacy", "coup_risk"];

fn measures<'a>(p: &'a Value, v: Viewer, of: &[CountryId]) -> Result<Vec<&'a str>, String> {
    let keys: Vec<&str> = p["metrics"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    match keys.iter().find(|k| GUARDED.contains(k)) {
        Some(k) if of.iter().any(|c| !v.sees(*c)) => Err(format!("“{k}” of another state is known only as an estimate")),
        _ => Ok(keys),
    }
}

pub(crate) fn known(g: &Game, v: Viewer, id: CountryId, k: &str) -> Option<f64> {
    let w = &g.engine.world;
    match v.country {
        Some(me) if !v.sees(id) => ni_people::intel::estimate(w, me, id, k, ni_people::rules::rules(&g.engine.data)).map(|e| e.value),
        _ => { let p = &w.country(id).politics; match k { "approval" => Some(p.approval), "stability" => Some(p.stability), "legitimacy" => Some(p.legitimacy), _ => None } }
    }
}

pub fn government(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let mut out = g.engine.query(v, "politics.government", p)?;
    let id = country(g, p, v)?;
    if !v.sees(id) { for k in ["approval", "stability", "legitimacy"] { out[k] = json!(known(g, v, id, k)); } }
    Ok(out)
}

fn histories(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let states: Vec<CountryId> = match p["countries"].as_array() {
        Some(list) => list.iter().map(|x| country(g, &json!({"country": x}), Viewer { country: None, ..v })).collect::<Result<_, _>>()?,
        None => w.countries.iter().filter(|c| c.alive()).map(|c| c.id).collect(),
    };
    let keys = measures(p, v, &states)?;
    let start = p["from"].as_i64().map_or(w.settings.start, |d| Date(d as i32).max(w.settings.start));
    let known = w.countries.iter().flat_map(|c| c.history.values().map(Vec::len)).max().unwrap_or(0);
    let months = known.saturating_sub((start.0 - w.settings.start.0) as usize);
    let short = |x: f32| format!("{x:.5e}").parse::<f64>().ok().filter(|x| x.is_finite());
    let row = |c: CountryId, k: &str| -> Vec<Option<f64>> {
        let past = w.country(c).history.get(k).map(Vec::as_slice).unwrap_or_default();
        (0..months).map(|m| past.len().checked_sub(months - m).and_then(|i| short(past[i]))).collect()
    };
    let series: std::collections::BTreeMap<&str, Vec<Vec<Option<f64>>>> = keys.into_iter().map(|k| (k, states.iter().map(|c| row(*c, k)).collect())).collect();
    Ok(json!({"start": start, "months": months, "states": states, "series": series}))
}

fn event_view(g: &Game, v: Viewer, e: &Event) -> Value {
    let w = &g.engine.world;
    let mind = w.minds.behind_event(e);
    let r = |part: &str| w.render(&g.engine.data, &g.meta.lang, &format!("event.{}.{part}", e.key), &e.args);
    json!({"id": e.id, "date": e.date, "key": e.key, "title": r("title"), "body": r("body"), "importance": e.importance, "countries": e.countries, "entities": e.entities, "region": e.region, "secret": e.visibility != Visibility::Public, "by_model": mind.is_some(), "decision": mind.and_then(|i| crate::minds::view::open_to(w, v, i))})
}

fn countries(d: &GameData) -> Value {
    let names = |pl: &str, en: &str| json!({"pl": pl, "en": en});
    json!(d.countries.iter().map(|x| json!({"iso3": x.iso3, "iso2": x.iso2, "name": names(&x.name_pl, &x.name_en), "tier": x.tier, "color": x.color, "currency": x.currency, "blocs": x.blocs, "gdp": x.ind("gdp_musd"), "population": x.ind("population"), "continent": x.continent})).collect::<Vec<_>>())
}
fn lands(g: &Game) -> Value {
    let w = &g.engine.world;
    let mut list = countries(&g.engine.data);
    for (x, c) in list.as_array_mut().into_iter().flatten().zip(&w.countries) {
        x["alive"] = json!(c.alive());
        x["blocs"] = json!(c.blocs);
        x["currency"] = json!(c.currency);
        if let Some(s) = w.territory.statehood(c.id) { x["parent"] = json!(s.parent); x["since"] = json!(s.since); }
    }
    json!({"stamp": w.territory.stamp, "countries": list, "owner": w.region_loc.iter().map(|l| l.0).collect::<Vec<_>>()})
}
fn defs(s: &Shared) -> Value {
    let d = &s.data;
    let names = |pl: &str, en: &str| json!({"pl": pl, "en": en});
    let actions: Vec<ActionDef> = crate::systems().iter().flat_map(|x| x.actions(&s.data)).collect();
    json!({
        "goods": d.goods.iter().map(|x| json!({"id": x.id, "name": names(&x.name_pl, &x.name_en), "category": x.category})).collect::<Vec<_>>(),
        "industries": d.industries.iter().map(|x| json!({"id": x.id, "name": names(&x.name_pl, &x.name_en), "sector": x.sector, "outputs": x.outputs, "inputs": x.inputs})).collect::<Vec<_>>(),
        "policies": d.policies,
        "countries": countries(d), "start": d.start, "starts": GameData::starts(&d.root),
        "regions": d.regions.iter().map(|x| json!({"id": x.id, "iso3": x.iso3, "name": names(&x.name_pl, &x.name_en), "lat": x.lat, "lon": x.lon, "city": names(&x.city_pl, &x.city_en)})).collect::<Vec<_>>(),
        "actions": actions, "texts": d.texts(),
        "groups": GroupKind::ALL.map(|x| x.id()), "metrics": metrics_keys(),
        "programmes": crate::programme::catalogue(d).iter().map(|x| json!({"id": x["id"], "country": x["country"], "text": crate::programme::text(x), "points": x["points"].as_array().into_iter().flatten().map(|y| names(y["text"].as_str().unwrap_or_default(), y["en"].as_str().unwrap_or_default())).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}
fn metrics_keys() -> Vec<&'static str> { vec!["gdp", "gdp_real", "growth", "inflation", "unemployment", "wage", "policy_rate", "bond_yield", "fx", "exports", "imports", "revenue", "spending", "debt", "reserves", "stock_index", "gini", "shadow_share", "population", "mood", "trust", "health", "education", "crime", "approval", "stability", "legitimacy", "coup_risk", "unrest"] }

fn map(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let layer = p["layer"].as_str().unwrap_or("political");
    let good = p["good"].as_str().map(|k| g.engine.data.find_good(k).ok_or(format!("unknown good {k}"))).transpose()?;
    let me = v.country;
    let f = |c: &Country, r: &Region| -> f64 {
        let people = r.pop.total().max(1e-9);
        let by_group = |f: fn(&Group) -> f64| { let n: f64 = r.groups.iter().map(|x| x.size).sum(); r.groups.iter().map(|x| f(x) * x.size).sum::<f64>() / n.max(1e-9) };
        match layer {
            "population" => people / r.area.max(1.0),
            "gdp" => r.econ.gdp_y / c.econ.m.fx.max(1e-9) / people * 1000.0,
            "approval" => by_group(|x| x.approval), "mood" => by_group(|x| x.mood), "radicalism" => by_group(|x| x.radicalism),
            "unrest" => r.unrest, "damage" => r.damage,
            "faith_practice" => r.pop.faith.practice, "faith_tension" => r.pop.faith.tension,
            "epidemic" => w.plagues.list.iter().filter(|x| x.over.is_none() && (me.is_none() || x.known.is_some())).map(|x| x.spots.get(r.id.i()).map_or(0.0, |s| s.i)).sum(),
            "flight" => c.regions.iter().position(|x| x.id == r.id).and_then(|k| c.society.refuge.danger.get(k)).copied().unwrap_or(0.0),
            "refugees" => c.society.refuge.hosted.iter().map(|x| x.1).sum::<f64>() / c.population().max(1e-9),
            "transport" => r.econ.transport, "power" => r.econ.power, "digital" => r.econ.digital, "housing" => r.econ.housing,
            "unemployment" => c.econ.m.unemployment, "growth" => c.econ.m.growth, "inflation" => c.econ.m.inflation, "stability" => c.politics.stability,
            "shadow" => c.econ.m.shadow_share, "press_freedom" => c.policy(g.engine.data.policy("press_freedom")),
            "borders" => ni_nations::borders::view::strain(w, c.id, r.id),
            "relations" => me.map_or(0.0, |m| w.diplomacy.score(m, c.id)),
            "price" => good.map_or(0.0, |k| r.econ.price[k.i()] / c.econ.m.cpi.max(1e-9)), "stock" => good.map_or(0.0, |k| r.econ.stock[k.i()]),
            _ => c.id.0 as f64,
        }
    };
    const LAYERS: [&str; 28] = ["borders", "political", "population", "gdp", "approval", "mood", "radicalism", "unrest", "damage", "faith_practice", "faith_tension", "epidemic", "flight", "refugees", "transport", "power", "digital", "housing", "unemployment", "growth", "inflation", "stability", "shadow", "press_freedom", "relations", "price", "stock", "owner"];
    if !LAYERS.contains(&layer) { return Err(format!("unknown layer {layer}")); }
    let mut vals = vec![0.0f32; w.region_loc.len()];
    let mut owner = vec![0u16; w.region_loc.len()];
    for c in &w.countries { for r in &c.regions { vals[r.id.i()] = f(c, r) as f32; owner[r.id.i()] = r.occupied_by.unwrap_or(c.id).0; } }
    Ok(json!({"layer": layer, "values": vals, "owner": owner}))
}

fn flows(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let me = country(g, p, v)?;
    if !v.sees(me) { return Err("no access to the data of this state".into()); }
    let kind = p["kind"].as_str().unwrap_or("trade");
    let from = |c: CountryId, o: CountryId| w.country(c).society.folk.kin.iter().find(|k| k.from == o).map_or([0.0; 2], |k| [k.came, k.back]);
    let held = |v: &[(CountryId, f64)], o: CountryId| v.iter().filter(|x| x.0 == o).map(|x| x.1).sum::<f64>();
    let refuge = &w.country(me).society.refuge;
    let pair = |o: CountryId| -> Result<[f64; 2], String> {
        Ok(match kind {
            "trade" => { let at = |a: CountryId, b: CountryId| w.trade.flow.get(a.i()).and_then(|l| l.get(b.i())).copied().unwrap_or(0.0) as f64; [at(o, me), at(me, o)] }
            "people" => { let (there, here) = (from(o, me), from(me, o)); [there[0] + here[1], here[0] + there[1]] }
            "refugees" => [held(&refuge.out, o), held(&refuge.hosted, o)],
            _ => return Err(format!("unknown flow {kind}")),
        })
    };
    let mut list = vec![];
    for c in w.countries.iter().filter(|c| c.alive() && c.id != me) { let [out, into] = pair(c.id)?; if out + into > 0.0 { list.push((c.id, out, into)); } }
    list.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)).then(a.0.cmp(&b.0)));
    Ok(json!({"country": me, "kind": kind, "unit": if kind == "trade" { "usd" } else { "people" }, "out": list.iter().map(|x| x.1).sum::<f64>(), "in": list.iter().map(|x| x.2).sum::<f64>(), "list": list.iter().map(|(c, a, b)| json!({"country": c, "out": a, "in": b})).collect::<Vec<_>>()}))
}

fn country_view(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let id = country(g, p, v)?;
    let c = w.country(id);
    let m = &c.econ.m;
    let mut out = json!({
        "id": id, "iso3": c.iso3, "name": w.name(&g.engine.data, EntityRef::Country(id), &g.meta.lang), "full": c.full(), "controller": c.controller, "blocs": c.blocs, "currency": c.currency, "capital_region": c.capital,
        "macro": m, "population": c.population(), "society": {"mood": c.society.mood, "trust": c.society.trust, "education": c.society.education, "health": c.society.health, "crime": c.society.crime, "issues": c.society.issues, "strikes": c.society.strikes},
        "politics": {"regime": c.politics.regime, "approval": c.politics.approval, "stability": c.politics.stability, "legitimacy": c.politics.legitimacy, "next_election": c.politics.next_election, "since": c.politics.government.since,
            "leader": Some(c.politics.leader()).filter(|x| x.i() < w.people.len()), "leader_name": w.people.get(c.politics.leader().i()).map(|p| p.called(&g.meta.lang))},
        "policies": c.policies, "military": {"personnel": c.military.personnel}, "own": v.sees(id),
    });
    if v.sees(id) {
        out["politics"]["capital"] = json!(c.politics.capital);
        out["politics"]["capital_gain"] = json!(c.politics.capital_gain);
        out["politics"]["coup_risk"] = json!(w.late().country(id).politics.coup_risk);
        out["gov_account"] = json!(c.econ.gov);
        out["treasury"] = json!(c.econ.ledger.balance(c.econ.gov));
        out["services"] = json!({"points": c.services.points, "points_gain": c.services.points_gain, "foreign": c.services.foreign, "counter": c.services.counter, "cyber": c.services.cyber});
        out["military"] = json!(c.military);
        out["ai"] = json!(w.late().country(id).ai);
    } else if let Some(me) = v.country {
        out["relation"] = json!(w.diplomacy.score(me, id));
        out["intel"] = json!(w.country(me).services.intel.get(id.i()));
        for k in ["approval", "stability", "legitimacy"] { out["politics"][k] = json!(known(g, v, id, k)); }
        out["politics"]["estimated"] = json!(true);
    }
    Ok(out)
}
fn part(w: &World, r: RegionId) -> Value {
    if let Some(l) = w.warfare.lines.get(&r) { return json!({"by": l.by, "share": l.share, "since": l.since}); }
    w.warfare.gains.get(&r).filter(|h| h.share > 0.0).and_then(|h| w.wars.get(h.war as usize).map(|x| (x, h))).map_or(Value::Null, |(x, h)| json!({"by": if h.side == 0 { x.attackers[0] } else { x.defenders[0] }, "share": h.share.min(1.0), "since": null}))
}
fn region_view(g: &Game, p: &Value) -> Result<Value, String> {
    let w = &g.engine.world;
    let id = p["region"].as_u64().map(|i| RegionId(i as u16)).or_else(|| g.engine.data.find_region(p["region"].as_str()?)).filter(|r| r.i() < w.region_loc.len()).ok_or("unknown region")?;
    let (c, _) = w.region_loc[id.i()];
    let r = w.region(id);
    Ok(json!({"id": id, "country": c, "name": w.name(&g.engine.data, EntityRef::Region(id), &g.meta.lang), "population": r.pop.total(), "area": r.area, "coastal": r.coastal, "occupied_by": r.occupied_by, "part": part(w, id), "unrest": r.unrest, "damage": r.damage,
        "ages": r.pop.ages, "gdp": r.econ.gdp_y, "gdp_usd": r.econ.gdp_y / w.country(c).econ.m.fx.max(1e-9), "transport": r.econ.transport, "power": r.econ.power, "digital": r.econ.digital, "housing": r.econ.housing,
        "groups": r.groups.iter().zip(GroupKind::ALL).map(|(x, k)| json!({"kind": k.id(), "size": x.size, "income": x.income, "views": x.views, "approval": x.approval, "mood": x.mood, "radicalism": x.radicalism, "party_support": x.party_support})).collect::<Vec<_>>()}))
}
