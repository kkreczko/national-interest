use super::{format::*, run, shelf, step};
use super::format::Step;
use crate::game::Shared;
use ni_core::prelude::*;
use ni_llm::{Hub, Reply, Task, Turn, prompts};
use std::{collections::BTreeSet, sync::Arc};

pub const ROUNDS: usize = 4;
const MAX_PREMISE: usize = 4000;
const MAX_PAST: usize = 60_000;
const SHOWN: usize = 14;
const NO_MODEL: &str = "drafting a scenario from a question needs a language model; the editor works without one";

#[derive(Clone, Debug, Default)]
pub struct Drafted { pub scenario: Scenario, pub reading: String, pub choices: Vec<Value>, pub impossible: Vec<Value>, pub faults: Vec<(usize, String)>, place: Vec<Option<(Option<usize>, usize)>>, acts: Vec<Value> }

fn number(x: f64) -> String { let t = format!("{x:.4}"); t.trim_end_matches('0').trim_end_matches('.').to_string() }
fn kind(p: &ParamDef) -> String {
    let what = match &p.kind {
        ParamKind::Number { min, max, unit } => format!("{}..{}{}", number(*min), number(*max), if unit == "share" { " (share, 0.1 = 10%)".to_string() } else if unit.is_empty() { String::new() } else { format!(" {unit}") }),
        ParamKind::Choice { options } => options.join("|"),
        ParamKind::Bool => "true|false".into(),
        ParamKind::Country => "state".into(),
        ParamKind::Region => "region".into(),
        ParamKind::Good => "good".into(),
        ParamKind::Industry => "industry".into(),
        ParamKind::Policy => "policy".into(),
        ParamKind::Entity { kinds } => kinds.join("/"),
        ParamKind::Law | ParamKind::Text | ParamKind::Insiders => "text".into(),
    };
    format!("{}{}: {what}", p.id, if p.optional { "?" } else { "" })
}
fn powers(d: &GameData) -> String {
    use ni_god::power::{self, Kind as K};
    let mut out = String::new();
    for p in power::all(d) {
        let mut fields: Vec<String> = if p.scope == power::Scope::World { vec![] } else { vec![format!("target: {}", p.scope.id())] };
        for f in &p.fields {
            let what = match &f.kind {
                K::Number { min, max, unit } => format!("{}..{} {}", number(*min), number(*max), if *unit == "share" { "(share, 0.1 = 10%)" } else { unit }),
                K::Choice(v) => v.join("|"), K::Good => "good".into(), K::Tech => "technology".into(), K::Place => "region".into(), K::State => "state".into(),
                K::Person => "person".into(), K::Policy => "policy".into(), K::Bloc => "bloc".into(), K::Flag => "true|false".into(), K::Text => "text".into(),
            };
            fields.push(format!("{}{}: {}", f.id, if f.optional { "?" } else { "" }, what.trim()));
        }
        out += &format!("god.{} {{{}}} {}\n", p.id, fields.join("; "), d.text("en", &format!("action.god.{}.desc", p.id)));
    }
    out
}
pub fn lines(e: &Engine, wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    e.actions().filter(|a| !a.editor && wanted(&a.id)).map(|a| (a.id.clone(), format!("{} {{{}}} {}\n", a.id, a.params.iter().map(kind).collect::<Vec<_>>().join("; "), e.data.text("en", &format!("action.{}", a.id))))).collect()
}
fn decisions(e: &Engine) -> String {
    step::catalogue(e).iter().filter(|a| !a.id.starts_with("god.")).map(|a| format!("{} {{{}}} {}\n", a.id, a.params.iter().map(kind).collect::<Vec<_>>().join("; "), e.data.text("en", &format!("action.{}", a.id)))).collect()
}
pub fn vocabulary(e: &Engine, small: bool) -> String {
    let d = &e.data;
    let list = |v: Vec<String>| v.join(", ");
    let mut out = format!("Interventions:\n{}", powers(d));
    if !small {
        out += &format!("\nDecisions of a state (need “by”):\n{}", decisions(e));
        let straits: Vec<String> = d.extra("military/navy.json").and_then(|v| Some(v["straits"].as_array()?.iter().filter_map(|s| s["id"].as_str().map(str::to_string)).collect())).unwrap_or_default();
        out += &format!("\nStraits and canals: {}\n", list(straits));
    }
    out += &format!("\nPolicies (smallest..largest value): {}\n", list(d.policies.iter().map(|p| format!("{} {}..{}", p.id, number(p.min), number(p.max))).collect()));
    out += &format!("Goods: {}\nIndustries: {}\n", list(d.goods.iter().map(|g| g.id.clone()).collect()), list(d.industries.iter().map(|g| g.id.clone()).collect()));
    out += &format!("Figures for conditions: {}\nRegimes for conditions: {}\n", run::FIGURES.join(", "), run::regimes().join(", "));
    out
}
fn iso(e: &Engine, c: CountryId) -> String { ni_god::target::portable(&e.world, &e.data, EntityRef::Country(c)) }
pub fn facts(e: &Engine) -> String {
    let (w, d) = (&e.world, &e.data);
    let mut out = format!("The game begins in {}. A model of the world as it is on that day; do not add later news of your own.\nStates (code, name, regime, blocs):\n", d.start);
    for c in w.countries.iter().filter(|c| c.alive()) {
        let x = EntityRef::Country(c.id);
        let (en, pl) = (w.name(d, x, "en"), w.name(d, x, "pl"));
        out += &format!("{} {en}{}, {}{}{}\n", iso(e, c.id), if pl == en { String::new() } else { format!("|{pl}") }, ni_politics::laws::regime_id(c.politics.regime), if c.blocs.is_empty() { String::new() } else { format!(", {}", c.blocs.join(" ")) }, if c.military.nukes > 0 { format!(", {} nuclear warheads", c.military.nukes) } else { String::new() });
    }
    out += "Wars under way:\n";
    for x in w.wars.iter().filter(|x| x.until.is_none()) {
        let side = |v: &[CountryId]| v.iter().map(|c| iso(e, *c)).collect::<Vec<_>>().join(", ");
        out += &format!("{} against {}\n", side(&x.attackers), side(&x.defenders));
    }
    let held: Vec<String> = w.countries.iter().filter(|c| c.alive()).flat_map(|c| &c.regions).filter_map(|r| r.occupied_by.map(|o| format!("{} held by {}", ni_god::target::portable(w, d, EntityRef::Region(r.id)), iso(e, o)))).collect();
    out += &format!("Regions under occupation: {}\n", if held.is_empty() { "none".into() } else { held.join(", ") });
    out
}
pub fn regions(e: &Engine, of: &BTreeSet<CountryId>) -> String {
    let (w, d) = (&e.world, &e.data);
    let mut out = String::new();
    for c in of.iter().take(SHOWN).map(|c| w.country(*c)).filter(|c| c.alive()) {
        out += &format!("{}: {}\n", iso(e, c.id), c.regions.iter().map(|r| format!("{} {}", ni_god::target::portable(w, d, EntityRef::Region(r.id)), w.name(d, EntityRef::Region(r.id), "en"))).collect::<Vec<_>>().join(", "));
        out += &format!("  parties: {}\n", c.politics.parties.iter().enumerate().filter(|x| x.1.live()).map(|(i, p)| format!("{} {}", ni_god::target::portable(w, d, EntityRef::Party(c.id, i as u8)), p.name_en)).collect::<Vec<_>>().join(", "));
    }
    out
}
fn alike(word: &str, name: &str) -> bool {
    let same = word.chars().zip(name.chars()).take_while(|(a, b)| a == b).count();
    let n = name.chars().count();
    n >= 4 && same >= (n - (n / 3).min(2)).max(if n == 4 { 3 } else { 4 }) && word.chars().count() <= n + 5
}
pub fn mentioned(e: &Engine, text: &str) -> BTreeSet<CountryId> {
    let (w, d) = (&e.world, &e.data);
    let said = slug_words(text);
    let raw: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    let hit = |x: EntityRef| ["pl", "en"].iter().any(|l| { let v = slug_words(&w.name(d, x, l)); v.first().is_some_and(|k| said.iter().any(|s| alike(s, k))) });
    w.countries.iter().filter(|c| c.alive()).filter(|c| raw.contains(&iso(e, c.id).as_str()) || hit(EntityRef::Country(c.id)) || c.regions.iter().any(|r| hit(EntityRef::Region(r.id)))).map(|c| c.id).collect()
}
fn slug_words(s: &str) -> Vec<String> {
    let flat = |c: char| match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', c => c };
    s.to_lowercase().chars().map(flat).collect::<String>().split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

fn loose(s: &str) -> Result<Value, String> {
    let t = s.trim();
    if t.is_empty() || t == "null" { return Ok(Value::Null); }
    serde_json::from_str(t).map_err(|e| format!("this is not valid JSON: {e}"))
}
fn whom(s: &str) -> Value { let t = s.trim(); if t.is_empty() || t == "null" { Value::Null } else { serde_json::from_str::<Value>(t).ok().filter(|v| v.is_object() || v.is_array()).unwrap_or(json!(t)) } }
pub fn read(raw: &Value, start: i32) -> Drafted {
    let text = |k: &str| raw[k].as_str().unwrap_or_default().to_string();
    let words = |a: &str, b: &str| Words { pl: text(a), en: text(b) };
    let list = |k: &str| raw[k].as_array().cloned().unwrap_or_default();
    let mut s = Scenario { format: FORMAT, name: words("name_pl", "name_en"), about: words("about_pl", "about_en"), start, country: Some(text("country")).filter(|c| !c.trim().is_empty()), ..Default::default() };
    if s.name.empty() { s.name = Words { pl: "Scenariusz bez nazwy".into(), en: "Unnamed scenario".into() }; }
    let mut out = Drafted { reading: text("reading"), choices: list("choices"), impossible: list("impossible"), acts: list("steps"), ..Default::default() };
    let mut later: Vec<(String, Moment)> = vec![];
    for (i, x) in out.acts.iter().take(MAX_STEPS).enumerate() {
        let part = |k: &str| x[k].as_str().unwrap_or_default().trim().to_string();
        let made = (|| -> Result<(Step, Vec<Condition>), String> {
            let when = match loose(&part("when")).map_err(|e| format!("“when”: {e}"))? { Value::Null => vec![], v @ Value::Object(_) => vec![v], Value::Array(v) => v, _ => return Err("“when” must be a list of conditions".into()) };
            let when = when.into_iter().map(|v| serde_json::from_value::<Condition>(v).map_err(|e| format!("“when”: {e}"))).collect::<Result<Vec<_>, _>>()?;
            let law = Words { pl: part("law_pl"), en: part("law_en") };
            let act = Some(part("do")).filter(|a| !a.is_empty() && a != "law");
            let with = loose(&part("with")).map_err(|e| format!("“with”: {e}"))?;
            if !with.is_null() && !with.is_object() { return Err("the parameters of a step must be named".into()); }
            let empty = with.as_object().is_none_or(|m| m.is_empty());
            Ok((Step { with: if act.is_none() && empty { Value::Null } else { with }, law: (act.is_none() && !law.empty()).then_some(law), by: if act.as_deref().is_some_and(|a| a.starts_with("god.")) { Value::Null } else { whom(&part("by")) }, pin: false, note: Words { pl: part("why_pl"), en: part("why_en") }, act }, when))
        })();
        let after = x["after"].as_i64().unwrap_or(0).clamp(0, 1200) as i32;
        match made {
            Err(e) => { out.faults.push((i, e)); out.place.push(None); }
            Ok((step, when)) if after == 0 && when.is_empty() => { s.steps.push(step); out.place.push(Some((None, s.steps.len() - 1))); }
            Ok((step, when)) => {
                let key = format!("{after} {}", json!(when));
                let at = later.iter().position(|m| m.0 == key).unwrap_or_else(|| { later.push((key, Moment { after: (after > 0).then_some(after), when, ..Default::default() })); later.len() - 1 });
                later[at].1.steps.push(step);
                out.place.push(Some((Some(at), later[at].1.steps.len() - 1)));
            }
        }
    }
    s.timeline = later.into_iter().map(|x| x.1).collect();
    if let Err(e) = clean(&mut s) { out.faults.push((usize::MAX, e)); }
    out.scenario = s;
    out
}
impl Drafted {
    fn flat(&self, moment: Option<usize>, step: usize) -> usize { self.place.iter().position(|p| *p == Some((moment, step))).unwrap_or(usize::MAX) }
    pub fn test(&mut self, data: Arc<GameData>, seed: u64, lang: &str) -> Option<run::Report> {
        if self.scenario.steps.is_empty() && self.scenario.timeline.is_empty() { return None; }
        match shelf::trial(data, &self.scenario, seed, lang) {
            Err(e) => { self.faults.push((usize::MAX, e)); None }
            Ok((_, r, _)) => {
                let mut found: Vec<(usize, String)> = r.steps.iter().filter_map(|v| v.error.clone().map(|e| (self.flat(None, v.index), e))).collect();
                for m in &r.moments {
                    let i = m["index"].as_u64().map(|x| x as usize);
                    if let Some(e) = m["error"].as_str() { for k in 0..i.and_then(|i| self.scenario.timeline.get(i)).map_or(0, |m| m.steps.len()) { found.push((self.flat(i, k), e.into())); } }
                    for v in m["steps"].as_array().into_iter().flatten() { if let Some(e) = v["error"].as_str() { found.push((self.flat(i, v["index"].as_u64().unwrap_or(0) as usize), e.into())); } }
                }
                found.extend(r.problems.iter().map(|e| (usize::MAX, e.clone())));
                self.faults.extend(found);
                self.faults.sort();
                self.faults.dedup();
                Some(r)
            }
        }
    }
    fn without_faulty(&self, start: i32) -> Drafted {
        let bad: BTreeSet<usize> = self.faults.iter().map(|f| f.0).collect();
        let mut v = json!({"steps": self.acts.iter().enumerate().filter(|(i, _)| !bad.contains(i)).map(|x| x.1).collect::<Vec<_>>(), "choices": self.choices, "impossible": self.impossible, "reading": self.reading,
            "name_pl": self.scenario.name.pl, "name_en": self.scenario.name.en, "about_pl": self.scenario.about.pl, "about_en": self.scenario.about.en, "country": self.scenario.country.clone().unwrap_or_default()});
        for (i, why) in &self.faults { if let Some(x) = self.acts.get(*i) { let what = x["why_en"].as_str().filter(|t| !t.is_empty()).or(x["do"].as_str()).unwrap_or_default(); if let Some(l) = v["impossible"].as_array_mut() { l.push(json!({"what": what, "why": why, "step": x["do"], "note_pl": x["why_pl"], "note_en": x["why_en"]})); } } }
        read(&v, start)
    }
    fn complaint(&self) -> String {
        let said: String = self.faults.iter().map(|(i, e)| match self.acts.get(*i) { Some(x) => format!("- step {} ({}): {e}\n", i + 1, x["do"].as_str().filter(|t| !t.is_empty()).unwrap_or("law")), None => format!("- the whole scenario: {e}\n") }).collect();
        format!("The checker of the game refused parts of this draft:\n{said}Send the whole draft again with these faults repaired. A step that cannot be repaired is left out and described in “impossible”.")
    }
}

pub struct Brief { pub known: BTreeSet<CountryId>, pub vocabulary: String, pub facts: String, pub regions: String, pub all_regions: Vec<String> }
pub fn brief(e: &Engine, premise: &str, small: bool) -> Brief {
    let mut known = mentioned(e, premise);
    for x in e.world.wars.iter().filter(|x| x.until.is_none()) { known.extend(x.attackers.iter().chain(&x.defenders)); }
    Brief { vocabulary: vocabulary(e, small), facts: facts(e), regions: regions(e, &known), all_regions: e.world.country_ids().map(|c| regions(e, &BTreeSet::from([c]))).collect(), known }
}
pub fn missing(scenario: &Value, want: &Value) -> Vec<String> {
    let have: Vec<&Value> = scenario["steps"].as_array().into_iter().flatten().chain(scenario["timeline"].as_array().into_iter().flatten().flat_map(|m| m["steps"].as_array().into_iter().flatten())).collect();
    let fits = |w: &Value, h: &Value| match w["law"].as_str() {
        Some(k) => h["law"].to_string().contains(k),
        None => h["do"] == w["do"] && w["with"].as_object().is_none_or(|m| m.iter().all(|(k, v)| h["with"][k] == *v || v.as_f64().is_some_and(|x| h["with"][k].as_f64() == Some(x)))),
    };
    want.as_array().into_iter().flatten().filter(|w| !have.iter().any(|h| fits(w, h))).map(Value::to_string).collect()
}

pub fn draft(hub: &Hub, data: Arc<GameData>, b: Brief, premise: &str, past: Option<(&str, &[Value])>, lang: &str) -> Result<Value, String> {
    let premise: String = premise.trim().chars().take(MAX_PREMISE).collect();
    if premise.is_empty() { return Err("write what the scenario should be about".into()); }
    if !hub.ready(Task::Scenario) { return Err(NO_MODEL.into()); }
    let seed = 1;
    let start = data.start;
    let mut known = b.known;
    let mut q = prompts::scenario(lang, &premise, &b.vocabulary, &b.facts, &b.regions);
    if let Some((before, answers)) = past.filter(|x| x.0.len() <= MAX_PAST) {
        q.turns.push(Turn { user: false, text: before.to_string() });
        let said: String = answers.iter().take(20).map(|a| format!("- {} {}\n", a["question"].as_str().unwrap_or_default().chars().take(400).collect::<String>(), a["answer"].as_str().unwrap_or_default().chars().take(400).collect::<String>())).collect();
        q.turns.push(Turn { user: true, text: format!("The player answers your questions:\n{said}Send the whole draft again with these answers in place.") });
    }
    let mut best: Option<(Drafted, Option<run::Report>, Reply)> = None;
    let (mut rounds, mut unaided) = (0, false);
    let mut stopped = Value::Null;
    while rounds < ROUNDS {
        let r = match hub.ask(Task::Scenario, None, &q) { Ok(r) => r, Err(e) if best.is_none() => return Err(e.to_string()), Err(e) => { stopped = json!(e.to_string()); break; } };
        rounds += 1;
        let mut d = read(&r.json, start);
        let report = d.test(data.clone(), seed, lang);
        let clean = d.faults.is_empty();
        unaided |= clean && rounds == 1;
        if !clean && rounds < ROUNDS {
            let used = r.json["steps"].to_string();
            let codes: Vec<&str> = used.split(|c: char| !c.is_ascii_uppercase()).filter(|x| x.len() == 3).collect();
            let seen: BTreeSet<CountryId> = data.countries.iter().enumerate().filter(|(_, c)| codes.contains(&c.iso3.as_str())).map(|(i, _)| CountryId(i as u16)).filter(|c| !known.contains(c)).take(SHOWN).collect();
            q.turns.push(Turn { user: false, text: r.json.to_string() });
            q.turns.push(Turn { user: true, text: format!("{}{}", d.complaint(), if seen.is_empty() { String::new() } else { format!("\nRegions of the states you used:\n{}", seen.iter().filter_map(|c| b.all_regions.get(c.i())).cloned().collect::<String>()) }) });
            known.extend(seen);
        }
        if best.as_ref().is_none_or(|b| d.faults.len() < b.0.faults.len()) { best = Some((d, report, r)); }
        if clean { break; }
    }
    let (mut d, mut report, reply) = best.ok_or("the model gave no answer")?;
    for _ in 0..ROUNDS {
        if d.faults.is_empty() { break; }
        let general = d.faults.iter().all(|f| f.0 == usize::MAX);
        let mut next = d.without_faulty(start);
        if general { if next.scenario.country.take().is_none() { break; } }
        report = next.test(data.clone(), seed, lang);
        d = next;
    }
    let sound = d.faults.is_empty() && !(d.scenario.steps.is_empty() && d.scenario.timeline.is_empty());
    Ok(json!({"scenario": d.scenario, "reading": d.reading, "choices": d.choices, "impossible": d.impossible, "sound": sound, "report": report, "rounds": rounds, "unaided": unaided, "stopped": stopped, "provider": reply.provider, "past": reply.json.to_string()}))
}
pub fn handle(s: &Shared, p: &Value) -> Result<Value, String> {
    let data = s.era(p["start"].as_i64().map_or(ni_core::genesis::START_YEAR, |x| x as i32))?;
    if !s.hub.ready(Task::Scenario) { return Err(NO_MODEL.into()); }
    let small = s.hub.first(Task::Scenario).as_deref() == Some(ni_llm::config::LOCAL_ID);
    let premise = p["premise"].as_str().unwrap_or_default();
    let lang = p["lang"].as_str().unwrap_or("en");
    let b = brief(&crate::new_engine(data.clone(), 1, lang), premise, small);
    let none = vec![];
    let answers = p["answers"].as_array().unwrap_or(&none);
    draft(&s.hub, data, b, premise, p["past"].as_str().map(|x| (x, answers.as_slice())), lang)
}
