use super::format::{Step, Words};
use ni_core::prelude::*;
use ni_god::{Target, target::{portable, subject}};
use std::collections::BTreeMap;

const LOCAL: [&str; 18] = ["bill", "law", "deal", "offer", "threat", "crisis", "case", "blockade", "crossing", "talk", "probe", "order", "project", "deed", "index", "insiders", "contract", "plague"];
const LIVE: [&str; 12] = ["cabinet.council", "editor.", "crisis.", "engine.", "people.talk", "god.stop", "cabinet.pact", "cabinet.pace", "cabinet.raise", "cabinet.object", "cabinet.hold", "cabinet.study"];

#[derive(Clone, Debug, Default)]
pub struct Done { pub warnings: Vec<String>, pub later: Vec<(CountryId, Value)>, pub report: Vec<Value> }

fn local(p: &ParamDef) -> bool { match &p.kind { ParamKind::Insiders => true, ParamKind::Number { unit, max, .. } => unit == "id" && *max > 100.0 || LOCAL.contains(&p.id.as_str()), _ => false } }
pub fn allowed(a: &ActionDef) -> bool { !LIVE.iter().any(|x| a.id.starts_with(x)) && !a.params.iter().any(|p| !p.optional && local(p)) }
pub fn catalogue(e: &Engine) -> Vec<&ActionDef> { e.actions().filter(|a| allowed(a)).collect() }

fn bilingual(v: &mut Value, lang: &str) {
    match v {
        Value::String(s) => { let t = spelled(s, lang); if t.len() != s.len() { *s = t.to_string(); } }
        Value::Array(l) => l.iter_mut().for_each(|x| bilingual(x, lang)),
        Value::Object(m) => m.values_mut().for_each(|x| bilingual(x, lang)),
        _ => {}
    }
}
fn shape(d: &GameData, p: &ParamDef, v: &Value, god: bool) -> Result<(), String> {
    let id = &p.id;
    let text = || v.as_str().ok_or(format!("“{id}” must be text"));
    match &p.kind {
        ParamKind::Number { min, max, .. } => { let x = v.as_f64().filter(|x| x.is_finite()).ok_or(format!("“{id}” must be a number"))?; if x < min - 1e-9 || x > max + 1e-9 { return Err(format!("“{id}” must lie between {min} and {max}")); } }
        ParamKind::Choice { options } => { let s = text()?; if !options.iter().any(|o| o == s) { return Err(format!("“{id}” has no option {s}")); } }
        ParamKind::Bool => { v.as_bool().ok_or(format!("“{id}” must be yes or no"))?; }
        ParamKind::Good => { let s = text()?; d.find_good(s).ok_or(format!("unknown good {s}"))?; }
        ParamKind::Industry => { let s = text()?; d.find_industry(s).ok_or(format!("unknown industry {s}"))?; }
        ParamKind::Policy => { let s = text()?; d.find_policy(s).ok_or(format!("unknown parameter {s}"))?; }
        ParamKind::Region => { let s = text()?; d.find_region(s).ok_or(format!("unknown region {s}"))?; }
        ParamKind::Country | ParamKind::Entity { .. } => { text()?; }
        ParamKind::Law => { serde_json::from_value::<Vec<LawOp>>(v.clone()).map_err(|e| format!("“{id}”: {e}"))?; }
        ParamKind::Text if god => {}
        ParamKind::Text => { if !v.is_string() && !v.is_array() { return Err(format!("“{id}” must be text")); } }
        ParamKind::Insiders => return Err(format!("“{id}” cannot be used in a scenario")),
    }
    Ok(())
}
fn check_shape(e: &Engine, s: &Step) -> Result<(), String> {
    match (&s.act, &s.law) {
        (Some(_), Some(_)) => return Err("a step is either an action or a law, not both".into()),
        (None, None) => return Err("this step does nothing".into()),
        (None, Some(l)) => { if l.empty() { return Err("write the law".into()); } if !s.with.is_null() { return Err("a law takes no parameters".into()); } return Target::read(&s.by).map(|_| ()); }
        _ => {}
    }
    let id = s.act.as_deref().unwrap_or_default();
    let def = e.actions().find(|a| a.id == id).ok_or(format!("unknown action {id}"))?;
    if !allowed(def) { return Err(format!("the action {id} cannot be used in a scenario")); }
    let god = id.starts_with("god.");
    let empty = serde_json::Map::new();
    let with = match &s.with { Value::Object(m) => m, Value::Null => &empty, _ => return Err("the parameters of a step must be named".into()) };
    for k in with.keys() { if !def.params.iter().any(|p| p.id == *k) { return Err(format!("this action has no parameter “{k}”")); } }
    for p in &def.params {
        let v = with.get(&p.id).filter(|v| !v.is_null() && *v != "");
        match v { Some(v) => { if local(p) { return Err(format!("“{}” cannot be used in a scenario", p.id)); } shape(&e.data, p, v, god)?; } None if p.optional => {} None if p.id == "target" => return Err("name the regions".into()), None => return Err(format!("missing parameter “{}”", p.id)) }
    }
    if god && !s.by.is_null() { return Err("an intervention has no author; leave out “by”".into()); }
    Target::read(&s.by)?;
    if let Some(t) = with.get("target").filter(|_| god) { Target::read(t)?; }
    Ok(())
}
fn doers(e: &Engine, s: &Step, lead: Option<CountryId>) -> Result<Vec<CountryId>, String> {
    if s.by.is_null() { return lead.map(|c| vec![c]).ok_or("say which state acts in this step".into()); }
    let v = Target::read(&s.by)?.aim(&e.world, &e.data)?.states;
    if v.is_empty() { Err("nobody there fits this description".into()) } else { Ok(v) }
}
fn commands(e: &Engine, s: &Step, lead: Option<CountryId>) -> Result<Vec<Command>, String> {
    let id = s.act.as_deref().unwrap_or_default();
    let mut with = if s.with.is_null() { json!({}) } else { s.with.clone() };
    bilingual(&mut with, &e.world.settings.lang);
    if id.starts_with("god.") { return Ok(vec![Command::new(e.world.country_ids().next().ok_or("choose a country")?, Source::Editor, id, with)]); }
    let def = e.actions().find(|a| a.id == id).ok_or(format!("unknown action {id}"))?;
    for p in &def.params {
        let Some(v) = with[&p.id].as_str().map(str::to_string) else { continue };
        match p.kind {
            ParamKind::Entity { .. } => with[&p.id] = json!(subject(&e.world, &e.data, &v)?),
            ParamKind::Region => with[&p.id] = json!(EntityRef::Region(ni_god::target::region(&e.world, &e.data, &v)?)),
            ParamKind::Country => with[&p.id] = json!(EntityRef::Country(ni_god::target::state(&e.world, &e.data, &v)?)),
            _ => {}
        }
    }
    let same = |c: &CountryId| with["country"].as_str().is_some_and(|k| k == EntityRef::Country(*c).to_string());
    let who = doers(e, s, lead)?;
    let many = who.len() > 1;
    Ok(who.into_iter().filter(|c| !many || !same(c)).map(|c| Command::new(c, Source::Editor, id, with.clone())).collect())
}
fn mild(id: &str, why: &str) -> bool { id.starts_with("god.") && matches!(why, "nothing would change in these states" | "nothing would change between these states") }

fn keeps(e: &Engine, s: &Step, lead: Option<CountryId>) -> Result<(), String> {
    if !s.pin { return Ok(()); }
    let c = lead.ok_or("only what the led state sets can be kept in place")?;
    let fits = if s.law.is_some() { doers(e, s, lead).is_ok_and(|v| v.contains(&c)) } else { commands(e, s, lead).is_ok_and(|v| v.iter().any(|x| ni_cabinet::holdable(&e.world, &e.data, c, x))) };
    if fits { Ok(()) } else { Err(ni_cabinet::NOTHING.into()) }
}
fn hold(e: &mut Engine, c: CountryId, action: &str, params: &Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Editor, "cabinet.hold", json!({"action": action, "params": params}))) }

pub fn check(e: &Engine, s: &Step, lead: Option<CountryId>) -> Result<Vec<String>, String> {
    check_shape(e, s)?;
    if s.act.is_some() { if let Err(x) = commands(e, s, lead) { return Ok(vec![x]); } }
    keeps(e, s, lead)?;
    if s.act.is_none() { return Ok(doers(e, s, lead).err().into_iter().collect()); }
    Ok(match commands(e, s, lead) { Err(x) => vec![x], Ok(v) => { let mut why = None; for c in &v { match e.preview(c) { Ok(_) => return Ok(vec![]), Err(x) => why = why.or(Some(x)) } } why.into_iter().collect() } })
}
pub fn perform(e: &mut Engine, s: &Step, lead: Option<CountryId>) -> Result<Done, String> {
    check_shape(e, s)?;
    let mut done = Done::default();
    if s.act.is_some() { commands(e, s, lead)?; }
    keeps(e, s, lead)?;
    let kept = lead.filter(|_| s.pin);
    if let Some(l) = &s.law {
        let laws = |e: &Engine| kept.map_or(0, |c| e.world.country(c).politics.laws.len());
        let before = laws(e);
        let mut first: Option<String> = None;
        let mut acted = 0;
        for c in doers(e, s, lead)? {
            match decree(e, c, l) { Ok(d) => { acted += 1; done.warnings.extend(d.warnings); done.later.extend(d.later); done.report.extend(d.report); } Err(x) => { first.get_or_insert(x); } }
        }
        if acted == 0 { return Err(first.unwrap_or("nobody there fits this description".into())); }
        done.warnings.extend(first);
        if let Some(c) = kept {
            let ops: Vec<LawOp> = e.world.country(c).politics.laws.iter().skip(before).flat_map(|l| l.ops.clone()).collect();
            if let Err(x) = hold(e, c, "politics.bill", &json!({"ops": ops})) { done.warnings.push(x); }
        }
        return Ok(done);
    }
    let id = s.act.clone().unwrap_or_default();
    let list = commands(e, s, lead)?;
    let mut failed: BTreeMap<String, usize> = BTreeMap::new();
    let mut ok = 0;
    for c in list {
        let (whose, params) = (c.actor, c.params.clone());
        match e.execute(c) { Ok(_) => {
            ok += 1;
            if let Some(led) = kept.filter(|k| *k == whose || id.starts_with("god.")) { if let Err(x) = hold(e, led, &id, &params) { done.warnings.push(x); } }
        } Err(x) => *failed.entry(x).or_default() += 1 }
    }
    if !e.world.territory.queue.is_empty() { let c = e.world.country_ids().next().unwrap_or_default(); e.execute(Command::new(c, Source::Editor, "editor.settle", json!({})))?; }
    if ok == 0 {
        let why = failed.into_iter().max_by_key(|x| x.1).map_or("nobody there fits this description".to_string(), |x| x.0);
        if mild(&id, &why) { done.warnings.push(why); return Ok(done); }
        return Err(why);
    }
    done.warnings.extend(failed.into_keys());
    Ok(done)
}
fn decree(e: &mut Engine, c: CountryId, l: &Words) -> Result<Done, String> {
    let mut why = "the law was not understood".to_string();
    let mut said: Vec<&str> = vec![];
    for t in [&l.pl, &l.en] {
        if t.trim().is_empty() || said.contains(&t.as_str()) { continue; }
        said.push(t);
        let plan = e.query(Viewer { country: Some(c), omniscient: true }, "politics.plan", &json!({"text": t}))?;
        let any = plan["points"].as_array().into_iter().flatten().any(|p| p["laws"].as_array().is_some_and(|x| !x.is_empty()) && p["problem"].is_null() || p["actions"].as_array().is_some_and(|x| x.iter().any(|a| a["available"] == true)));
        if !any { if let Some(p) = plan["points"].as_array().into_iter().flatten().find_map(|p| p["problem"].as_str()) { why = p.into(); } continue; }
        let (report, later) = crate::programme::enact(e, c, t)?;
        let parts = |bad: bool| report.iter().flat_map(|p| p["done"].as_array().into_iter().flatten()).filter(move |x| x["error"].is_null() != bad);
        if parts(false).next().is_none() { why = parts(true).find_map(|x| x["error"].as_str().map(str::to_string)).unwrap_or(why); continue; }
        let mut warnings: Vec<String> = parts(true).filter_map(|x| x["error"].as_str().map(str::to_string)).collect();
        warnings.extend(report.iter().flat_map(|p| p["lost"].as_array().into_iter().flatten()).filter_map(Value::as_str).map(|x| format!("not understood: {x}")));
        return Ok(Done { warnings, later: later.into_iter().map(|x| (c, x)).collect(), report });
    }
    Err(why)
}

fn aim(e: &Engine, v: &Value) -> Value {
    let Ok(mut t) = Target::read(v) else { return v.clone() };
    let name = |s: &String| s.parse::<EntityRef>().map_or(s.clone(), |x| portable(&e.world, &e.data, x));
    for l in [&mut t.regions, &mut t.states, &mut t.except] { *l = l.iter().map(name).collect(); }
    t.groups = t.groups.iter().map(|g| match g.split_once(':') { Some((k, c)) if c.starts_with("country:") => format!("{k}:{}", name(&c.to_string())), _ => g.clone() }).collect();
    t.subject = t.subject.as_ref().map(name);
    json!(t)
}
pub fn record(e: &Engine, action: &str, params: &Value, actor: CountryId, lead: Option<CountryId>) -> Result<Step, String> {
    let def = e.actions().find(|a| a.id == action).ok_or(format!("unknown action {action}"))?;
    if !allowed(def) { return Err(format!("the action {action} cannot be used in a scenario")); }
    let god = action.starts_with("god.");
    let mut with = params.as_object().cloned().unwrap_or_default();
    with.retain(|_, v| !v.is_null() && *v != "");
    for p in &def.params {
        let Some(v) = with.get_mut(&p.id) else { continue };
        match p.kind {
            ParamKind::Country => { let c = v.as_u64().map(|i| CountryId(i as u16)).filter(|c| c.i() < e.world.countries.len()); if let Some(x) = c.map(EntityRef::Country).or_else(|| v.as_str().and_then(|s| s.parse().ok())) { *v = json!(portable(&e.world, &e.data, x)); } }
            ParamKind::Region => { let r = v.as_u64().map(|i| RegionId(i as u16)).filter(|r| r.i() < e.world.region_loc.len()); if let Some(x) = r.map(EntityRef::Region).or_else(|| v.as_str().and_then(|s| s.parse().ok())) { *v = json!(portable(&e.world, &e.data, x)); } }
            ParamKind::Entity { .. } => if let Some(x) = v.as_str().and_then(|s| s.parse().ok()) { *v = json!(portable(&e.world, &e.data, x)); },
            _ if god && (p.id == "target" || v.is_object()) => *v = aim(e, v),
            ParamKind::Text if god => { if let Some(x) = v.as_str().and_then(|s| s.parse().ok()) { *v = json!(portable(&e.world, &e.data, x)); } }
            _ => {}
        }
    }
    let by = if god || lead == Some(actor) { Value::Null } else { json!(e.data.countries[actor.i()].iso3) };
    Ok(Step { act: Some(action.into()), with: Value::Object(with), by, ..Default::default() })
}
pub fn compose(e: &Engine, v: &Value, actor: Option<CountryId>) -> Result<Step, String> {
    let x: Step = serde_json::from_value(v.clone()).map_err(|e| format!("the scenario cannot be read: {e}"))?;
    let by = if x.by.is_null() { Value::Null } else { let t = aim(e, &x.by); if t["states"].as_array().is_some_and(|l| l.len() == 1) && t.as_object().is_some_and(|m| m.len() == 1) { t["states"][0].clone() } else { t } };
    let Some(id) = x.act.clone() else { return Ok(Step { by, ..x }) };
    let y = record(e, &id, &x.with, actor.or(e.world.country_ids().next()).ok_or("choose a country")?, None)?;
    Ok(Step { by, ..Step { note: x.note, pin: x.pin, ..y } })
}
pub fn personal(s: &Step) -> bool {
    fn find(v: &Value) -> bool { match v { Value::String(s) => s.strip_prefix("person:").or(s.strip_prefix("firm:")).is_some_and(|x| x.parse::<u32>().is_ok()), Value::Array(l) => l.iter().any(find), Value::Object(m) => m.values().any(find), _ => false } }
    find(&s.with) || find(&s.by)
}
