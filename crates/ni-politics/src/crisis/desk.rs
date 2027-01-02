use super::{book::{self, Branch, Choice, GAUGES}, play::{self, favourite, hero, holds, odds, raw}, spark};
use crate::{government, succession::calling};
use ni_core::prelude::*;
use EntityRef as E;

const TOPICS: [&str; 5] = ["ask", "press", "offer", "threaten", "reassure"];
const HOME: [&str; 3] = ["ask", "press", "reassure"];

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    vec![
        action("crisis.choose", "crisis", false, vec![param("option", ParamKind::Text)]),
        action("crisis.wait", "crisis", false, vec![param("hours", ParamKind::Number { min: 1.0, max: 72.0, unit: "hours".into() })]),
        action("crisis.talk", "crisis", false, vec![param("role", ParamKind::Text), param("topic", choice(&TOPICS))]),
        action("crisis.stall", "crisis", false, vec![]),
        action("crisis.bluff", "crisis", false, vec![]),
        action("crisis.channel", "crisis", true, vec![]),
        action("crisis.delegate", "crisis", false, vec![]),
        ActionDef { editor: true, ..action("crisis.launch", "crisis", false, vec![param("kind", choice(&spark::ORDER)), optional("foe", ParamKind::Country)]) },
    ]
}
fn open<'a>(w: &'a World, c: CountryId) -> Result<&'a Crisis, String> { w.country(c).politics.crisis.open.as_ref().ok_or("there is no crisis under way".into()) }
fn pick<'a>(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, id: &str) -> Result<&'static Choice, String> {
    let ph = book::get(ctx.data, &cr.kind).and_then(|s| s.phase(&cr.phase)).ok_or("unknown crisis phase")?;
    let o = ph.options.iter().find(|o| o.id == id).ok_or("there is no such option")?;
    if cr.used.contains(&format!("{}.{id}", cr.phase)) { return Err("we have already tried that".into()); }
    if !holds(w, ctx, c, cr, &o.needs) { return Err("circumstances do not allow it".into()); }
    Ok(o)
}
fn foreign(w: &World, c: CountryId, x: PersonId) -> bool { w.person(x).country != c }
fn dodge(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis) -> f64 { (0.45 + 0.5 * (raw(w, ctx, c, cr, "me.cunning") - 0.5) + 0.4 * (cr.gauges["trust"] - 0.4) - 0.3 * (cr.gauges["tension"] - 0.4)).clamp(0.05, 0.95) }
fn bluff(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis) -> f64 { (0.42 + 0.6 * (raw(w, ctx, c, cr, "me.cunning") - 0.5) + 0.35 * (raw(w, ctx, c, cr, "force") - 0.5) + 0.35 * (raw(w, ctx, c, cr, "precedent") - 0.5) - 0.25 * (cr.gauges["public"] - 0.4)).clamp(0.05, 0.92) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    if cmd.action == "crisis.launch" {
        let s = book::get(ctx.data, cmd.str("kind")?).ok_or("unknown kind of crisis")?;
        if s.cast.values().any(|x| x == "foe") && cmd.country(ctx.data, "foe").ok().filter(|f| *f != c).is_none() { return Err("name the country on the other side".into()); }
        if w.country(c).politics.crisis.open.is_some() { return Err("a crisis is already under way".into()); }
        return Ok(Preview::default());
    }
    let cr = open(w, c)?;
    let mut p = Preview::default();
    let once = |k: &str| if cr.used.contains(&format!("{k}.{}", cr.phase)) { Err::<(), String>("we have already tried that at this stage".into()) } else { Ok(()) };
    match cmd.action.as_str() {
        "crisis.choose" => {
            let o = pick(w, ctx, c, cr, cmd.str("option")?)?;
            p.cost = Cost { capital: o.capital, covert: o.covert, money: o.gdp * w.country(c).econ.m.gdp };
            p.success = Some(guess(w, ctx, c, cr, o).0);
            p.effects.insert("hours".into(), o.hours);
        }
        "crisis.wait" => { p.effects.insert("hours".into(), cmd.num("hours")?.clamp(1.0, 72.0)); if cr.hour + cmd.num("hours")? >= cr.due { p.warnings.push("warn.crisis.late".into()); } }
        "crisis.talk" => {
            let x = *cr.cast.get(cmd.str("role")?).ok_or("this person cannot be reached right now")?;
            let t = cmd.str("topic")?;
            if !TOPICS.contains(&t) { return Err("unknown topic of conversation".into()); }
            if !foreign(w, c, x) && !HOME.contains(&t) { return Err("this is no way to talk to your own people".into()); }
            if w.person(x).status == LifeStatus::Dead { return Err("this person is dead".into()); }
            if cr.used.contains(&format!("talk.{}.{}.{t}", cr.phase, cmd.str("role")?)) { return Err("you have already discussed this".into()); }
            p.effects.insert("hours".into(), 1.0);
            p.required = vec![x];
        }
        "crisis.stall" => { once("stall")?; p.success = Some(dodge(w, ctx, c, cr)); p.warnings.push("warn.crisis.stall".into()); }
        "crisis.bluff" => { once("bluff")?; if cr.foe.is_none() && cr.made.is_empty() && !cr.cast.contains_key("plotter") { return Err("there is nobody to bluff".into()); } p.success = Some(bluff(w, ctx, c, cr)); p.warnings.push("warn.crisis.bluff".into()); }
        "crisis.channel" => { if cr.channel { return Err("the back channel is already open".into()); } if cr.foe.is_none() { return Err("there is no country on the other side to talk to quietly".into()); } p.cost.covert = 2.0; p.warnings.push("warn.crisis.channel".into()); }
        _ => { p.warnings.push("warn.crisis.delegate".into()); }
    }
    Ok(p)
}
fn shift(w: &mut World, c: CountryId, v: &[(&str, f64)]) -> Vec<(String, f64)> {
    let Some(o) = &mut w.country_mut(c).politics.crisis.open else { return vec![] };
    v.iter().filter(|x| x.1.abs() > 0.001).filter_map(|(k, d)| o.gauges.get_mut(*k).map(|g| { let was = *g; *g = (*g + d).clamp(0.0, 1.0); (k.to_string(), *g - was) })).collect()
}
fn used(w: &mut World, c: CountryId, tag: String) { if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.used.push(tag); } }
fn say(w: &mut World, c: CountryId, key: &str, a: Args, source: &str, kind: &str) { if let Some(o) = &mut w.country_mut(c).politics.crisis.open { let hour = o.hour; o.feed.push(Dispatch { hour, key: key.into(), args: a, source: source.into(), sure: 1.0, kind: kind.into() }); } }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    preview(w, ctx, cmd)?;
    if cmd.action == "crisis.launch" {
        let s = book::get(ctx.data, cmd.str("kind")?).ok_or("unknown kind of crisis")?;
        play::begin(w, ctx, c, s, play::Spark { foe: cmd.country(ctx.data, "foe").ok(), stake: 0.65, hold: true, ..Default::default() });
        return Ok(Outcome { key: "result.crisis.launched".into(), args: args! {"title" => format!("#crisis.{}.title", s.id)}, ..Default::default() });
    }
    let cr = open(w, c)?.clone();
    let roll = |salt: u64| ctx.rng("crisis.desk", (c.0 as u64) << 24 | (cr.id as u64) << 12 | (cr.steps.len() as u64) << 4 | salt).f();
    let result = |k: &str, d: Value| Outcome { cause: Some(cr.cause), key: format!("result.crisis.{k}"), args: args! {}, data: d };
    let out = match cmd.action.as_str() {
        "crisis.choose" => {
            let id = cmd.str("option")?.to_string();
            used(w, c, format!("{}.{id}", cr.phase));
            let ok = play::choose(w, ctx, c, &id).ok_or("the decision could not be carried out")?;
            result(if ok { "worked" } else { "failed" }, json!({"ok": ok}))
        }
        "crisis.wait" => { play::wait(w, ctx, c, cmd.num("hours")?.clamp(1.0, 72.0)); result("waited", Value::Null) }
        "crisis.talk" => {
            let (role, topic) = (cmd.str("role")?.to_string(), cmd.str("topic")?.to_string());
            let x = cr.cast[&role];
            let abroad = foreign(w, c, x);
            let q = w.person(x).clone();
            let feel = q.opinion_of(E::Country(c)) + if abroad { 0.6 * (cr.gauges["trust"] - 0.45) } else { 0.0 };
            let mood = if feel > 0.12 { "warm" } else if feel > -0.2 { "cool" } else { "hostile" };
            let credible = raw(w, ctx, c, &cr, "force") * 0.6 + raw(w, ctx, c, &cr, "precedent") * 0.4;
            let v: Vec<(&str, f64)> = if abroad { match topic.as_str() {
                "ask" => vec![("intel", 0.05 + 0.08 * (feel + 0.3).max(0.0)), ("trust", 0.02)],
                "press" => vec![("edge", 0.12 * (0.75 - q.traits.courage)), ("tension", 0.04 + 0.05 * q.traits.aggression)],
                "offer" => vec![("trust", 0.06 + 0.08 * q.traits.empathy), ("edge", -0.05), ("tension", -0.05)],
                "threaten" => vec![("edge", 0.3 * (credible - q.traits.courage * 0.75)), ("tension", 0.09 + 0.08 * q.traits.aggression), ("trust", -0.09)],
                _ => vec![("tension", -0.07 * (0.6 + q.traits.empathy)), ("trust", 0.04)],
            } } else { match topic.as_str() {
                "ask" => vec![("intel", if mood == "hostile" { -0.03 } else { 0.03 + 0.09 * q.skill(Skill::Expertise) })],
                "press" => vec![("edge", 0.03 * (q.skill(Skill::Speech) + q.fear)), ("intel", 0.02)],
                _ => vec![("tension", -0.03), ("edge", 0.02)],
            } };
            let moved = shift(w, c, &v);
            used(w, c, format!("talk.{}.{role}.{topic}", cr.phase));
            let love = match topic.as_str() { "threaten" => -0.14, "press" => -0.05, "reassure" => 0.06, "offer" => 0.05, _ => 0.0 };
            if love != 0.0 { let date = w.date; w.person_mut(x).memories.push(Memory { cause: Some(cr.cause), args: args! {"title" => format!("#crisis.{}.title", cr.kind)}, ..Memory::new(date, E::Country(c), love, "memory.crisis_talk") }); }
            if topic == "press" && !abroad { let q = w.person_mut(x); q.fear = (q.fear + 0.06).min(1.0); q.stress = (q.stress + 0.05).min(1.0); }
            let n = (roll(1 + role.len() as u64) * 2.0) as u32;
            let key = format!("crisis.say.{}.{topic}.{mood}.{n}", if abroad { "foe" } else { "home" });
            let a = play::args(w, c, &cr);
            if let Some(o) = &mut w.country_mut(c).politics.crisis.open { let hour = o.hour; o.words.push(CrisisWord { hour, role: role.clone(), topic, key: key.clone(), args: a.clone(), shift: moved }); }
            let text = w.render(ctx.data, &w.settings.lang.clone(), &key, &a);
            play::wait(w, ctx, c, 1.0);
            result("talked", json!({"reply": text, "role": role}))
        }
        "crisis.stall" => {
            used(w, c, format!("stall.{}", cr.phase));
            let ok = roll(3) < dodge(w, ctx, c, &cr);
            if ok { let more = 6.0 + (6.0 * cr.gauges["trust"]).round(); if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.due += more; } shift(w, c, &[("tension", 0.03)]); } else { shift(w, c, &[("tension", 0.1), ("trust", -0.07)]); }
            say(w, c, if ok { "crisis.stall.ok" } else { "crisis.stall.fail" }, play::args(w, c, &cr), "desk", if ok { "result" } else { "setback" });
            result(if ok { "stalled" } else { "not_stalled" }, json!({"ok": ok}))
        }
        "crisis.bluff" => {
            used(w, c, format!("bluff.{}", cr.phase));
            let ok = roll(5) < bluff(w, ctx, c, &cr);
            shift(w, c, if ok { &[("edge", 0.2), ("tension", 0.05)] } else { &[("edge", -0.16), ("trust", -0.14), ("tension", 0.1)] });
            say(w, c, if ok { "crisis.bluff.ok" } else { "crisis.bluff.fail" }, play::args(w, c, &cr), "desk", if ok { "result" } else { "setback" });
            result(if ok { "bluffed" } else { "exposed" }, json!({"ok": ok}))
        }
        "crisis.channel" => {
            if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.channel = true; }
            let quiet = roll(7) < 0.55 + 0.4 * w.country(c).services.counter;
            shift(w, c, if quiet { &[("trust", 0.14), ("intel", 0.08), ("tension", -0.05)] } else { &[("trust", 0.08), ("public", 0.15), ("intel", 0.04)] });
            say(w, c, if quiet { "crisis.channel.ok" } else { "crisis.channel.leak" }, play::args(w, c, &cr), "envoy", if quiet { "result" } else { "setback" });
            result("channel", json!({"quiet": quiet}))
        }
        _ => { if let Some(o) = &mut w.country_mut(c).politics.crisis.open { o.auto = true; } play::settle(w, ctx, c); result("delegated", Value::Null) }
    };
    Ok(out)
}

fn guess(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, o: &Choice) -> (f64, f64, f64) {
    let p = odds(w, ctx, c, cr, o);
    if p >= 1.0 { return (1.0, 1.0, 1.0); }
    let blind = 1.0 - cr.gauges["intel"];
    let salt = o.id.bytes().chain(cr.phase.bytes()).fold((cr.id as u64) << 16 | c.0 as u64, |a, b| ni_core::rng::mix(a ^ b as u64));
    let miss = (Rng::derive(ctx.seed, cr.since.0 as u64, "crisis.guess", salt).f() - 0.5) * 0.5 * blind;
    let half = 0.05 + 0.2 * blind;
    let mid = (p + miss).clamp(0.03, 0.97);
    (mid, (mid - half).max(0.0), (mid + half).min(1.0))
}
fn traces(d: &GameData, lang: &str, kind: &str, b: &Branch) -> Vec<Value> {
    let ending = book::get(d, kind).and_then(|s| s.ending(&b.end));
    let mut all: std::collections::BTreeMap<String, f64> = Default::default();
    for (k, v) in b.fx.values().chain(ending.into_iter().flat_map(|e| e.fx.values())) { *all.entry(k.to_string()).or_default() += v; }
    let scale = |k: &str| match k { "rel" => 40.0, "money" => 0.01, "dead" => 200.0, "capital" => 15.0, "legitimacy" | "approval" | "stability" => 0.1, _ => 0.25 };
    let bad = |k: &str| matches!(k, "tension" | "public" | "revolt" | "scandal" | "dead" | "money" | "strike" | "protest");
    let mut v: Vec<(f64, Value)> = all.iter().filter(|x| x.1.abs() > 1e-4).map(|(k, x)| { let s = x / scale(k); (s.abs(), json!({"id": k, "name": d.text(lang, &format!("crisis.fx.{}", k.replace(':', "."))), "size": if s.abs() > 0.8 { 3 } else if s.abs() > 0.3 { 2 } else { 1 }, "up": *x > 0.0, "good": (*x > 0.0) != bad(k)})) }).collect();
    let deeds = b.fx.deeds.iter().chain(ending.into_iter().flat_map(|e| e.fx.deeds.iter()));
    v.extend(deeds.filter_map(|x| { let (verb, rest) = x.split_once(':').unwrap_or((x, "")); let id = match verb { "order" => rest.split(':').next().unwrap_or("").replace('.', "_"), "plot" | "foe_order" | "coup" | "foil" | "law" | "credit" | "blame" => return None, other => other.to_string() }; Some((1.0, json!({"id": id, "name": d.text(lang, &format!("crisis.deed.{id}")), "size": 0, "up": true, "good": !matches!(verb, "fall" | "wound")}))) }));
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(5).map(|x| x.1).collect()
}
fn temper(p: &Person) -> &'static str { let t = &p.traits; if t.aggression > 0.6 && t.aggression >= t.cunning { "sharp" } else if t.cunning > 0.62 { "sly" } else if t.integrity > 0.6 { "plain" } else { "calm" } }

fn show(w: &World, ctx: &Ctx, c: CountryId, cr: &Crisis, all: bool, lang: &str) -> Value {
    let d = ctx.data;
    let t = |k: &str| d.text(lang, k).to_string();
    let a = play::args(w, c, cr);
    let say = |k: &str| w.render(d, lang, k, &a);
    let script = book::get(d, &cr.kind);
    let live = cr.ending.is_none();
    let ph = script.and_then(|s| s.phase(&cr.phase));
    let spite = |x: PersonId| { let q = w.person(x); q.country == c && (q.opinion_of(E::Country(c)) < -0.3 || w.country(c).politics.plot.as_ref().is_some_and(|p| p.members.contains(&x))) };
    let mut people: Vec<Value> = cr.cast.iter().map(|(role, x)| { let q = w.person(*x); json!({"role": role, "role_name": t(&format!("crisis.role.{role}")), "person": x, "ref": E::Person(*x), "name": q.called(lang), "face": q.face, "female": q.female, "age": q.age(w.date), "country": q.country, "calling": calling(q), "foreign": q.country != c, "office": q.office.map(|o| t(&format!("office.{}", o.id()))), "dead": q.status == LifeStatus::Dead, "opinion": if q.country == c || all { Some(q.opinion_of(E::Country(c))) } else { None },
        "topics": if live && q.status != LifeStatus::Dead { let ts: &[&str] = if q.country != c { &TOPICS } else { &HOME }; ts.iter().filter(|k| !cr.used.contains(&format!("talk.{}.{role}.{k}", cr.phase))).map(|k| json!({"id": k, "name": t(&format!("crisis.topic.{k}"))})).collect::<Vec<_>>() } else { vec![] }}) }).collect();
    people.extend(cr.made.iter().filter(|x| !x.1.starts_with('#')).map(|(role, n)| json!({"role": role, "role_name": t(&format!("crisis.role.{role}")), "person": null, "name": spelled(n, lang), "country": c, "calling": "civilian", "face": n.bytes().fold(17u32, |h, b| (h * 31 + b as u32) % 99991), "foreign": true, "topics": []})));
    let options: Vec<Value> = if let (true, Some(ph)) = (live, ph) { ph.options.iter().map(|o| {
        let base = format!("crisis.{}.{}.{}", cr.kind, cr.phase, o.id);
        let fit = pick(w, ctx, c, cr, &o.id);
        let g = guess(w, ctx, c, cr, o);
        json!({"id": o.id, "name": say(&base), "about": say(&format!("{base}.desc")), "lean": o.lean, "lean_name": t(&format!("crisis.lean.{}", o.lean)), "hours": o.hours, "capital": o.capital, "covert": o.covert, "money": o.gdp * w.country(c).econ.m.gdp, "blocked": fit.err(),
            "sure": g.0 >= 1.0, "low": g.1, "high": g.2, "odds": if all { Some(odds(w, ctx, c, cr, o)) } else { None }, "good": traces(d, lang, &cr.kind, &o.ok), "bad": if g.0 >= 1.0 { vec![] } else { traces(d, lang, &cr.kind, &o.fail) }})
    }).collect() } else { vec![] };
    let advice: Vec<Value> = if let (true, Some(ph)) = (live, ph) {
        let mut team: Vec<PersonId> = cr.cast.values().copied().filter(|x| w.person(*x).country == c && w.person(*x).fit(w.date)).collect();
        for o in [Office::Foreign, Office::Defense, Office::Interior, Office::IntelligenceChief, Office::Finance] { if let Some(x) = government::valid(w, c, w.country(c).politics.holder(o)) { if !team.contains(&x) && team.len() < 5 && w.person(x).fit(w.date) { team.push(x); } } }
        team.retain(|x| Some(*x) != hero(w, c) && cr.cast.get("plotter") != Some(x) && cr.cast.get("rival") != Some(x));
        let mut said: Vec<String> = vec![];
        team.into_iter().filter_map(|x| { let bad = spite(x); let (i, _) = favourite(w, ctx, c, Some(x), bad)?; let o = &ph.options[i]; let q = w.person(x);
            let text = { let way = temper(q); let k = std::iter::once(way).chain(["calm", "plain", "sly", "sharp"]).map(|z| format!("crisis.advice.{}.{z}", o.lean)).find(|k| !said.contains(k)).unwrap_or_else(|| format!("crisis.advice.{}.{way}", o.lean)); said.push(k.clone()); t(&k) };
            Some(json!({"person": x, "ref": E::Person(x), "name": q.called(lang), "face": q.face, "female": q.female, "country": q.country, "role": calling(q), "age": q.age(w.date), "office": q.office.map(|o| t(&format!("office.{}", o.id()))).unwrap_or_else(|| cr.cast.iter().find(|r| *r.1 == x).map_or(String::new(), |r| t(&format!("crisis.role.{}", r.0)))), "option": o.id, "option_name": say(&format!("crisis.{}.{}.{}", cr.kind, cr.phase, o.id)), "text": text, "opinion": q.opinion_of(E::Country(c)), "honest": if all { Some(!bad) } else { None }})) }).collect()
    } else { vec![] };
    let feed: Vec<Value> = cr.feed.iter().map(|f| json!({"hour": f.hour, "text": w.render(d, lang, &f.key, &f.args), "source": f.source, "source_name": t(&format!("crisis.source.{}", f.source)), "sure": f.sure, "kind": f.kind})).collect();
    let words: Vec<Value> = cr.words.iter().map(|x| json!({"hour": x.hour, "role": x.role, "topic": x.topic, "topic_name": t(&format!("crisis.topic.{}", x.topic)), "text": w.render(d, lang, &x.key, &x.args), "shift": x.shift.iter().map(|(k, v)| json!({"id": k, "name": t(&format!("crisis.gauge.{k}")), "value": v})).collect::<Vec<_>>()})).collect();
    let mut v = json!({"id": cr.id, "kind": cr.kind, "icon": script.map(|s| s.icon.clone()), "title": say(&format!("crisis.{}.title", cr.kind)), "brief": say(&format!("crisis.{}.brief", cr.kind)), "phase": cr.phase, "phase_name": say(&format!("crisis.{}.{}", cr.kind, cr.phase)), "phase_text": say(&format!("crisis.{}.{}.text", cr.kind, cr.phase)), "since": cr.since,
        "hour": cr.hour, "due": cr.due, "opened": cr.opened, "stake": cr.stake, "country": c, "place": d.regions[cr.region.unwrap_or(w.country(c).capital).i()].id, "currency": w.country(c).currency.code, "foe": cr.foe.map(|f| json!({"id": f, "name": w.name(d, E::Country(f), lang)})), "region": cr.region.map(|r| json!({"id": r, "name": w.name(d, E::Region(r), lang)})), "dead": cr.dead, "channel": cr.channel, "auto": cr.auto,
        "gauges": GAUGES.iter().map(|k| json!({"id": k, "name": t(&format!("crisis.gauge.{k}")), "about": t(&format!("crisis.gauge.{k}.desc")), "value": cr.gauges[*k], "start": cr.start[*k]})).collect::<Vec<_>>(),
        "cast": people, "options": options, "advice": advice, "feed": feed, "words": words, "steps": cr.steps.iter().map(|s| json!({"phase": s.phase, "option": s.option, "name": if s.option == "late" { t("crisis.late") } else { say(&format!("crisis.{}.{}.{}", cr.kind, s.phase, s.option)) }, "hour": s.hour, "ok": s.ok})).collect::<Vec<_>>()});
    if live {
        v["stall"] = json!(if cr.used.contains(&format!("stall.{}", cr.phase)) { None } else { Some(dodge(w, ctx, c, cr)) });
        v["bluff"] = json!(if cr.used.contains(&format!("bluff.{}", cr.phase)) || cr.foe.is_none() && cr.made.is_empty() && !cr.cast.contains_key("plotter") { None } else { Some(bluff(w, ctx, c, cr)) });
        v["can_channel"] = json!(!cr.channel && cr.foe.is_some());
    }
    if let Some(e) = &cr.ending {
        let end = script.and_then(|s| s.ending(e));
        v["ending"] = json!({"id": e, "title": say(&format!("event.crisis.{}.end.{e}.title", cr.kind)), "text": say(&format!("event.crisis.{}.end.{e}.body", cr.kind)), "tone": end.map(|e| e.tone.clone()), "date": cr.ended,
            "marks": cr.marks.iter().filter(|m| m.1.abs() > 1e-4).map(|(k, x)| json!({"id": k, "name": t(&format!("crisis.fx.{}", k.replace(':', "."))), "value": x})).collect::<Vec<_>>()});
    }
    v
}
pub fn query(w: &World, ctx: &Ctx, viewer: Viewer, method: &str) -> Option<Result<Value, String>> {
    let c = viewer.country?;
    let lang = w.settings.lang.as_str();
    let b = &w.country(c).politics.crisis;
    match method {
        "current" => Some(Ok(json!({"open": b.open.as_ref().map(|x| show(w, ctx, c, x, viewer.omniscient, lang)), "last": b.last.as_ref().map(|x| show(w, ctx, c, x, viewer.omniscient, lang))}))),
        "history" => Some(Ok(json!({"past": b.past.iter().rev().map(|p| json!({"kind": p.kind, "title": ctx.data.text(lang, &format!("crisis.{}.title", p.kind)), "ending": p.ending, "ending_name": w.render(ctx.data, lang, &format!("event.crisis.{}.end.{}.title", p.kind, p.ending), &args! {"country" => E::Country(c), "foe" => p.foe.map_or(json!("#crisis.nobody"), |f| json!(E::Country(f)))}), "tone": p.tone, "date": p.date, "foe": p.foe})).collect::<Vec<_>>(), "precedent": b.precedent(w.date)}))),
        _ => None,
    }
}

fn points(v: f64) -> f64 { (v * 100.0).round() }
pub fn calls(w: &World, c: CountryId) -> Vec<Call> {
    let Some(x) = &w.country(c).politics.crisis.open else { return vec![] };
    if x.ending.is_some() { return vec![]; }
    let mut a = play::args(w, c, x);
    a.insert("phase".into(), json!(format!("#crisis.{}.{}", x.kind, x.phase)));
    a.insert("hours".into(), json!((x.due - x.hour).max(0.0).round()));
    let mut k = Call::new(format!("crisis:{}", x.id), "crisis", &format!("crisis.{}.brief", x.kind), a.clone(), x.since, w.date).because("call.why.crisis", a).room("crisis", json!({})).reply(Answer::new("delegate", "reply.delegate", "crisis.delegate", json!({}))).lapses("lapse.crisis");
    k.args.insert("what".into(), json!(format!("#crisis.{}.title", x.kind)));
    let worst = GAUGES.iter().filter(|g| x.gauges.contains_key(**g)).map(|g| (x.gauges[*g] - x.start.get(*g).copied().unwrap_or(x.gauges[*g]), *g)).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    let state: Vec<Value> = GAUGES.iter().filter(|g| x.gauges.contains_key(**g)).map(|g| json!({"text": "call.gauge", "what": format!("#crisis.gauge.{g}"), "n": points(x.gauges[*g])})).collect();
    k = k.stake("call.stake.gauges", args! {"list" => state});
    if let Some((_, g)) = worst.filter(|x| points(x.0) != 0.0) { k = k.stake("call.stake.crisis", args! {"what" => format!("#crisis.gauge.{g}"), "old" => points(x.start.get(g).copied().unwrap_or(x.gauges[g])), "new" => points(x.gauges[g])}); }
    k = k.titled(if x.foe.is_some() { "call.crisis.foe" } else if x.region.is_some() { "call.crisis.place" } else { "call.crisis.plain" });
    k.asks = x.foe.map(E::Country);
    k.grave = true;
    vec![k]
}
