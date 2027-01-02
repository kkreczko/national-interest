use crate::{content::Content, game::{self, *}, grounds::{Ground, moved}};
use ni_core::prelude::*;
use ni_llm::{Task, prompts};
use std::collections::BTreeMap;

pub(crate) fn stems(s: &str, n: usize) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(|w| w.chars().take(n).collect()).collect() }
fn plain(s: &str) -> String {
    let mut out = String::new();
    for (i, x) in s.split("[[").enumerate() { match x.split_once("]]").filter(|_| i > 0) { Some((link, rest)) => { out += link.split('|').next_back().unwrap_or(link); out += rest; } None => out += x } }
    out
}
fn whole(topic: &str) -> bool { !topic.contains(['*', '/', '.']) }

pub fn topics(e: &Engine, c: CountryId, lang: &str, question: &str) -> Vec<String> {
    let (d, r) = (&e.data, &Content::of(&e.data).why);
    let low = question.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let said = stems(&words.iter().filter(|w| !r.skipped.split('|').any(|k| k == **w)).copied().collect::<Vec<_>>().join(" "), r.stem);
    let mut hits: Vec<(f64, String)> = vec![];
    for (topic, list) in &r.words { if list.split('|').any(|k| if k.contains(' ') { low.contains(k) } else { words.iter().any(|w| w.starts_with(k)) }) { hits.push((2.0, topic.clone())); } }
    for (id, _) in d.concepts.iter().filter(|(id, x)| whole(id) && x.kind == "metric") {
        let name = stems(d.text(lang, &format!("concept.{id}")), r.stem);
        let n = name.iter().filter(|w| said.contains(w)).count();
        if n > 0 && n * 2 > name.len() && !hits.iter().any(|h| h.1 == *id) { hits.push((n as f64 / name.len() as f64, id.clone())); }
    }
    let asked = conditions(question, &r.supposed);
    let asked = if asked.is_empty() { vec![question.replace('?', " ")] } else { asked };
    for v in asked.iter().filter_map(|text| e.query(Viewer { country: Some(c), omniscient: true }, "politics.draft", &json!({"text": text})).ok()) {
        for o in v["ops"].as_array().into_iter().flatten() { if let Some(k) = o["policy"].as_str() { hits.push((1.5, format!("policy.{k}"))); } }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<String> = hits.into_iter().map(|x| x.1).fold(vec![], |mut v, k| { if !v.contains(&k) { v.push(k); } v });
    out.truncate(r.asked);
    let first = out.clone();
    let moves = |id: &str| first.iter().any(|t| d.concepts.find(id).is_some_and(|x| x.1.affects.iter().any(|a| a.trim_start_matches(['+', '-', '~']) == t)));
    let shift = |id: &str| { let h = e.world.country(c).history.get(id)?; let (a, b) = (f64::from(*h.last()?), f64::from(h[h.len().saturating_sub(13)])); Some((a - b).abs() / a.abs().max(b.abs()).max(1e-9)) };
    let mut near: Vec<(f64, &String)> = d.concepts.iter().filter(|(id, x)| whole(id) && x.kind == "metric" && !out.contains(id) && moves(id)).map(|(id, _)| (shift(id).unwrap_or(0.0), id)).collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    if !out.is_empty() { out.extend(near.into_iter().take(r.near).map(|x| x.1.clone())); }
    out
}

pub fn shown(x: f64, unit: &str, money: &Value) -> String {
    let (per, code) = (money["per_unit"].as_f64().unwrap_or(1.0), money["code"].as_str().unwrap_or("USD"));
    match unit {
        "percent" | "percent0" | "rate" | "index" | "signed" | "opinion" => format!("{:.1}%", 100.0 * x),
        "money" => format!("{:.1} billion {code}", x * per / 1000.0),
        "usd" => format!("{:.1} billion USD", x / 1000.0),
        "wage" | "price" => format!("{:.0} {code}", x * per),
        "people" => format!("{:.0} thousand", x),
        _ => format!("{}", (x * 100.0).round() / 100.0),
    }
}
pub(crate) fn brief(card: &Value, steady: f64) -> Value {
    let (unit, money) = (card["unit"].as_str().unwrap_or_default(), &card["money"]);
    let rows = |k: &str| card[k].as_array().into_iter().flatten().take(8).map(|p| json!([p["name"], p["text"].as_str().map(plain).unwrap_or_else(|| shown(p["value"].as_f64().unwrap_or(0.0), p["unit"].as_str().unwrap_or(unit), money))])).collect::<Vec<_>>();
    let mut v = json!({"name": card["name"], "what_it_is": plain(card["about"].as_str().unwrap_or_default()), "made_of": rows("parts"), "facts": rows("facts"),
        "why_it_moved_in_a_year": card["changes"].as_array().into_iter().flatten().map(|x| json!({"what": x["text"], "by": shown(x["value"].as_f64().unwrap_or(0.0), if x["points"] == true { "number" } else { "percent" }, money), "because": x["cause"]})).collect::<Vec<_>>(),
        "it_moves": card["affects"].as_array().into_iter().flatten().map(|x| format!("{}: {}", x["name"].as_str().unwrap_or_default(), x["how"].as_str().unwrap_or_default())).collect::<Vec<_>>()});
    let past = |k: &str| card["value"][k].as_f64();
    let before = past("year_ago").or_else(|| { let s = card["value"]["series"].as_array()?; s.get(s.len().checked_sub(13)?)?.as_f64() });
    if let Some(now) = past("now") {
        let mut x = json!({"now": shown(now, unit, money)});
        if let Some(b) = before { x["a_year_ago"] = json!(shown(b, unit, money)); x["trend"] = json!(moved(now, b, steady)); x["difference_in_a_year"] = json!(shown((now - b).abs(), unit, money)); }
        v["value"] = x;
    } else if card["value"]["text"].is_string() { v["value"] = card["value"]["text"].clone(); }
    v
}

fn metric(e: &Engine, c: CountryId) -> BTreeMap<String, f64> {
    let co = e.world.country(c);
    let m = &co.econ.m;
    let share = |x: f64| x / m.gdp.max(1e-9);
    let mut out: BTreeMap<String, f64> = ni_core::engine::metrics(co).into_iter().filter(|(k, _)| !matches!(*k, "capital" | "coup_risk" | "gdp" | "cpi" | "debt" | "revenue" | "spending" | "population" | "stock_index")).map(|(k, v)| (k.to_string(), v)).collect();
    out.extend([("debt_gdp".into(), share(m.debt)), ("balance_gdp".into(), share(m.revenue - m.spending)), ("real_wage/mid".into(), co.econ.x.wage[1] / m.cpi.max(1e-9) - 1.0)]);
    out
}
fn conditions(question: &str, markers: &str) -> Vec<String> {
    let low = format!(" {} ", question.to_lowercase().replace('?', " "));
    let mut cuts: Vec<(usize, usize)> = markers.split('|').filter(|k| !k.is_empty()).flat_map(|k| low.match_indices(k).map(|(i, m)| (i, i + m.len())).collect::<Vec<_>>()).collect();
    cuts.sort_unstable();
    let ends = cuts.iter().skip(1).map(|x| x.0).chain([low.len()]).collect::<Vec<_>>();
    cuts.iter().zip(ends).filter(|(a, b)| a.1 < *b).map(|(a, b)| low[a.1..b].trim_matches(|x: char| x.is_whitespace() || ",.;:!".contains(x)).to_string()).filter(|x| !x.is_empty()).collect()
}
pub struct Supposed { packed: Vec<u8>, start: i32, country: CountryId, ops: Value }
impl Supposed {
    fn of(g: &Game, c: CountryId, question: &str) -> Option<Supposed> {
        let v = conditions(question, &Content::of(&g.engine.data).why.supposed).into_iter().find_map(|text| {
            let v = g.engine.query(Viewer { country: Some(c), omniscient: true }, "politics.draft", &json!({"text": text})).ok()?;
            (!v["ops"].as_array()?.is_empty() && v["problem"].is_null()).then_some(v)
        })?;
        Some(Supposed { packed: Engine::pack(&g.engine.raw().ok()?).ok()?, start: g.meta.start, country: c, ops: v["ops"].clone() })
    }
    fn run(&self, data: &std::sync::Arc<GameData>, ops: Option<&Value>, months: u32, luck: u64) -> Result<BTreeMap<String, f64>, String> {
        let (systems, brain) = crate::chosen(&[])?;
        let mut e = Engine::load(data.clone(), systems, brain, &self.packed)?;
        e.world.seed = (e.world.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66_D1CE).wrapping_add(luck.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        if let Some(o) = ops { e.execute(Command::new(self.country, Source::Editor, "politics.decree", json!({"title": "forecast", "ops": o})))?; }
        for _ in 0..months { e.step_month(&[]); }
        Ok(metric(&e, self.country))
    }
    pub fn effects(&self, s: &Shared, copies: usize) -> Result<Vec<Effect>, String> {
        let data = s.era(self.start)?;
        let r = &Content::of(&data).why;
        let still = json!([{"op": "declaration", "matter": "holiday", "label": "forecast"}]);
        let mut runs: Vec<[BTreeMap<String, f64>; 3]> = vec![];
        for luck in 0..copies.max(1) as u64 {
            let [with, without, placebo] = std::thread::scope(|t| [Some(&self.ops), None, Some(&still)].map(|o| { let data = &data; t.spawn(move || self.run(data, o, r.ahead, luck)) }).map(|h| h.join().unwrap_or_else(|_| Err("the forecast failed".into()))));
            runs.push([with?, without?, placebo?]);
        }
        let of = |k: &str, arm: usize| runs.iter().map(|x| x[arm][k]).collect::<Vec<f64>>();
        let size = |k: &str, arm: usize| {
            let relative = data.concepts.find(k).is_none_or(|x| !matches!(x.1.unit.as_str(), "percent" | "percent0" | "rate" | "index" | "signed" | "opinion"));
            let scale = if relative { middle(of(k, 1)).abs().max(1e-9) } else { 1.0 };
            middle(runs.iter().map(|x| (x[arm][k] - x[1][k]).abs()).collect()) / scale
        };
        let mut out: Vec<(f64, String)> = runs[0][1].keys().filter(|k| data.concepts.find(k).is_some()).map(|k| (size(k, 0), k.clone())).filter(|(x, k)| *x >= r.least && *x > r.times * size(k, 2)).collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(out.into_iter().take(r.shown).map(|(_, k)| Effect { without: of(&k, 1), with: of(&k, 0), topic: k }).collect())
    }
}
pub struct Effect { pub topic: String, pub without: Vec<f64>, pub with: Vec<f64> }
impl Effect { pub fn moves(&self) -> Vec<f64> { self.with.iter().zip(&self.without).map(|(a, b)| a - b).collect() } }
fn middle(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); let n = v.len(); if n == 0 { 0.0 } else { (v[(n - 1) / 2] + v[n / 2]) / 2.0 } }
fn span(v: &[f64]) -> Value { json!([v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max)]) }

struct Adviser { field: &'static str, who: PersonId }
fn adviser(e: &Engine, c: CountryId, ops: &Value) -> Option<Adviser> {
    let first = ni_cabinet::fields::of_ops(&e.data, &ni_cabinet::fields::ops_in(&json!({"ops": ops})));
    [first, "economy", "finance"].into_iter().find_map(|f| ni_cabinet::holder(&e.world, c, f).map(|who| Adviser { field: f, who }))
}
fn study(c: CountryId, field: &str) -> Command { Command::new(c, Source::Player, "cabinet.study", json!({"field": field})) }
impl Supposed {
    fn sheet(&self, g: &Game) -> Value {
        let (e, c) = (&g.engine, self.country);
        let lang = g.meta.lang.as_str();
        let ops: Vec<LawOp> = serde_json::from_value(self.ops.clone()).unwrap_or_default();
        let mut v = json!({"months": Content::of(&e.data).why.ahead, "described": ni_politics::laws::describe_ops_for(&e.world, &e.data, Some(c), lang, &ops), "figures": [], "copies": 0, "problem": null, "adviser": null, "offer": null});
        if g.meta.mode != game::Mode::Play { return v; }
        let Some(a) = adviser(e, c, &self.ops) else { v["problem"] = json!("this post is vacant, so nobody can prepare the estimate"); return v };
        let office = holder_of(a.field).map(|o| e.data.text(lang, &format!("office.{}", o.id())).to_string());
        v["adviser"] = json!({"id": EntityRef::Person(a.who), "name": e.world.person(a.who).called(lang), "office": office, "field": a.field});
        let price = e.preview(&study(c, a.field)).map_or(0.0, |p| p.cost.capital);
        let own = e.world.country(c).politics.capital;
        v["offer"] = json!({"capital": price, "problem": if own < price { Some(format!("not enough political capital: {price:.0} needed, {own:.0} available")) } else { None }});
        v
    }
    fn fill(&self, g: &Game, sheet: &mut Value, found: Result<Vec<Effect>, String>, copies: usize) {
        match found {
            Err(why) => sheet["problem"] = json!(why),
            Ok(list) => {
                sheet["copies"] = json!(copies);
                sheet["figures"] = list.iter().map(|x| {
                    let card = crate::cards::card(g, v_of(self.country), &json!({"topic": x.topic, "months": 12})).unwrap_or_default();
                    json!({"topic": x.topic, "name": card["name"], "unit": card["unit"], "money": card["money"], "good": card["good"], "without": middle(x.without.clone()), "with": middle(x.with.clone()), "change": span(&x.moves()), "without_range": span(&x.without), "with_range": span(&x.with)})
                }).collect();
            }
        }
    }
}

pub struct Speech { pub topic: String, pub promises: Vec<Value>, pub views: BTreeMap<String, Value>, pub refused: Vec<Value> }
const AXES: [&str; 4] = ["econ", "social", "auth", "foreign"];
fn vow(e: &Engine, c: CountryId, lang: &str, quote: &str, order: &str, out: &mut Speech) {
    let read = e.query(Viewer { country: Some(c), omniscient: true }, "politics.draft", &json!({"text": order, "lang": lang})).ok().filter(|v| v["problem"].is_null() && v["ops"].as_array().is_some_and(|o| !o.is_empty()));
    match read {
        Some(v) => { let ops: Vec<LawOp> = serde_json::from_value(v["ops"].clone()).unwrap_or_default(); out.promises.push(json!({"quote": quote, "ops": v["ops"], "described": ni_politics::laws::describe_ops_for(&e.world, &e.data, Some(c), lang, &ops)})); }
        None => out.refused.push(json!({"summary": quote, "why": "no change of the law was found in this promise"})),
    }
}
pub fn heard(e: &Engine, c: CountryId, lang: &str, text: &str, answer: Option<&Value>) -> Speech {
    let content = Content::of(&e.data);
    let r = &content.speech;
    let mut out = Speech { topic: "unity".into(), promises: vec![], views: BTreeMap::new(), refused: vec![] };
    let low = text.to_lowercase();
    let has = |list: &str, s: &str| list.split('|').any(|k| s.contains(k));
    match answer {
        Some(a) => {
            if let Some(t) = a["topic"].as_str() { out.topic = t.into(); }
            for p in a["promises"].as_array().into_iter().flatten().take(r.promises) {
                let (q, o) = (p["quote"].as_str().unwrap_or_default(), p["order"].as_str().unwrap_or_default());
                if crate::reader::found(q, text, content) { vow(e, c, lang, q, o, &mut out); }
            }
            for p in a["positions"].as_array().into_iter().flatten() {
                let (q, k) = (p["quote"].as_str().unwrap_or_default(), p["axis"].as_str().unwrap_or_default());
                if AXES.contains(&k) && crate::reader::found(q, text, content) { out.views.insert(k.into(), json!({"value": p["direction"].as_f64().unwrap_or(0.0).clamp(-1.0, 1.0), "quote": q})); }
            }
        }
        None => {
            if let Some(t) = r.topics.iter().find(|t| has(t.1, &low)) { out.topic = t.0.clone(); }
            for s in text.split_inclusive(['.', '!', '?', ';', '\n']).map(str::trim).filter(|s| has(&r.vows, &s.to_lowercase())).take(r.promises) { let q = s.trim_end_matches(['.', '!', '?', ';']); vow(e, c, lang, q, q, &mut out); }
        }
    }
    out
}

fn v_of(c: CountryId) -> Viewer { Viewer { country: Some(c), omniscient: false } }

impl Shared {
    pub fn why(&self, v: Viewer, question: &str) -> Result<Value, String> {
        let c = v.country.ok_or("choose a country")?;
        let question: String = question.trim().chars().take(600).collect();
        if question.is_empty() { return Err("nothing was asked".into()); }
        let (lang, cards, mut report, r, supposed) = self.with(|g| {
            let lang = g.meta.lang.clone();
            let cards: Vec<Value> = topics(&g.engine, c, &lang, &question).iter().filter_map(|t| crate::cards::card(g, v, &json!({"topic": t, "months": 12})).ok()).collect();
            let steady = Content::of(&g.engine.data).facts.steady;
            let report = Value::Object(cards.iter().enumerate().map(|(i, x)| (format!("c{i}"), brief(x, steady))).collect());
            let supposed = Supposed::of(g, c, &question);
            Ok((lang, cards, report, Content::of(&g.engine.data), supposed))
        })?;
        let (mut forecast, played) = self.with(|g| Ok((supposed.as_ref().map_or(Value::Null, |x| x.sheet(g)), g.meta.mode == game::Mode::Play)))?;
        if let Some(x) = supposed.as_ref().filter(|_| !played) {
            let found = x.effects(self, 1);
            self.with(|g| { x.fill(g, &mut forecast, found, 1); Ok(()) })?;
            if forecast["problem"].is_null() {
                let money = Value::Null;
                report["forecast"] = json!({"what_is_supposed": forecast["described"], "months_ahead": r.why.ahead, "how": "worked out twice, once with the change and once without, all else left as it is; figures not listed hardly differ",
                    "figures": forecast["figures"].as_array().unwrap().iter().map(|f| { let (a, b, unit) = (f["without"].as_f64().unwrap_or(0.0), f["with"].as_f64().unwrap_or(0.0), f["unit"].as_str().unwrap_or_default()); let m = if f["money"].is_null() { &money } else { &f["money"] }; json!({"name": f["name"], "without_the_change": shown(a, unit, m), "with_the_change": shown(b, unit, m), "difference": shown((b - a).abs(), unit, m), "trend": if b > a { "up" } else { "down" }}) }).collect::<Vec<_>>()});
            }
        }
        let mut out = json!({"question": question, "parts": [], "missing": "", "by": "rules", "note": null, "forecast": forecast, "cards": cards.iter().map(|x| json!({"topic": x["id"], "name": x["name"], "about": x["about"], "value": x["value"], "unit": x["unit"], "money": x["money"], "good": x["good"], "changes": x["changes"].as_array().map(|l| l.iter().take(4).cloned().collect::<Vec<_>>())})).collect::<Vec<_>>()});
        if cards.is_empty() || !self.hub.ready(Task::Talk) { return Ok(out); }
        let ground = Ground { report: &report, said: &question, known: report.to_string(), stem: r.law.stem, spoken: true, broad: true };
        match self.hub.ask(Task::Talk, None, &prompts::why(&lang, &question, &report, r.why.answer)) {
            Err(e) => out["note"] = json!(e.to_string()),
            Ok(a) => {
                let (good, bad) = ground.all(&a.json["parts"]);
                let good: Vec<Value> = good.into_iter().filter(|p| p.kind == "fact").map(|p| json!({"text": p.text, "kind": p.kind, "topics": p.facts.iter().filter_map(|f| if f.starts_with("forecast") { f.split('.').nth(2).and_then(|i| i.parse::<usize>().ok()).and_then(|i| out["forecast"]["figures"][i]["topic"].as_str()).map(str::to_string) } else { cards.get(f.split('.').next()?.strip_prefix('c')?.parse::<usize>().ok()?)?["id"].as_str().map(str::to_string) }).collect::<std::collections::BTreeSet<_>>()})).collect();
                out["dropped"] = json!(bad);
                out["missing"] = a.json["not_modelled"].clone();
                if !good.is_empty() || out["missing"].as_str().is_some_and(|m| !m.trim().is_empty()) { out["parts"] = json!(good); out["by"] = json!(a.provider); }
            }
        }
        Ok(out)
    }
    pub fn study(&self, v: Viewer, question: &str) -> Result<Value, String> {
        let c = v.country.ok_or("choose a country")?;
        let question: String = question.trim().chars().take(600).collect();
        let (supposed, mut sheet, copies) = self.with(|g| {
            let x = Supposed::of(g, c, &question).ok_or("this question supposes no change of the law")?;
            let sheet = x.sheet(g);
            if let Some(p) = sheet["problem"].as_str().or(sheet["offer"]["problem"].as_str()) { return Err(p.into()); }
            Ok((x, sheet, if g.meta.mode == game::Mode::Play { Content::of(&g.engine.data).why.copies } else { 1 }))
        })?;
        let found = supposed.effects(self, copies);
        let done = found.is_ok();
        self.with(|g| { supposed.fill(g, &mut sheet, found, copies); Ok(()) })?;
        if let Some(f) = sheet["adviser"]["field"].as_str().filter(|_| done).map(str::to_string) {
            let mut order = study(c, &f);
            let what: Vec<&str> = sheet["described"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|x| x.trim_end_matches('.')).collect();
            order.params["_study"] = json!({"date": 0, "what": what.join("; "), "figures": sheet["figures"].as_array().into_iter().flatten().map(|x| json!({"topic": x["topic"], "without": x["without"], "with": x["with"]})).collect::<Vec<_>>()});
            self.with_idle(|g| g.engine.execute(order))?;
            sheet["offer"] = Value::Null;
        }
        Ok(json!({"question": question, "forecast": sheet}))
    }
    pub fn read_speech(&self, c: CountryId, text: &str) -> Result<Value, String> {
        let text: String = text.trim().chars().take(4000).collect();
        if text.is_empty() { return Err("nothing was said".into()); }
        let (lang, topics, answer) = self.with(|g| Ok((g.meta.lang.clone(), g.engine.actions().find(|a| a.id == "politics.address").and_then(|a| a.params.iter().find_map(|p| if let ParamKind::Choice { options } = &p.kind { Some(options.clone()) } else { None })).unwrap_or_default(), Content::of(&g.engine.data).speech.answer)))?;
        let got = self.hub.ready(Task::Talk).then(|| self.hub.ask(Task::Talk, None, &prompts::speech(&lang, &text, &topics, answer)));
        let (answer, by, note) = match got { Some(Ok(a)) => (Some(a.json), a.provider, Value::Null), Some(Err(e)) => (None, "rules".into(), json!(e.to_string())), None => (None, "rules".into(), Value::Null) };
        self.with(|g| {
            let s = heard(&g.engine, c, &lang, &text, answer.as_ref());
            let mut params = json!({"topic": s.topic});
            let ops: Vec<Value> = s.promises.iter().flat_map(|p| p["ops"].as_array().cloned().unwrap_or_default()).collect();
            if !ops.is_empty() { params["ops"] = json!(ops); }
            for (k, x) in &s.views { params[k] = x["value"].clone(); }
            let views: Vec<Value> = s.views.iter().map(|(k, x)| json!({"axis": k, "value": x["value"], "quote": x["quote"], "name": g.engine.data.text(&lang, &format!("axis.{k}.{}", if x["value"].as_f64().unwrap_or(0.0) < 0.0 { "down" } else { "up" }))})).collect();
            Ok(json!({"params": params, "promises": s.promises, "positions": views, "refused": s.refused, "by": by, "note": note}))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::conditions;
    #[test]
    fn the_supposed_change_is_cut_out_of_a_question() {
        let markers = "jeśli|gdyby|co będzie|what happens| if i ";
        assert_eq!(conditions("Co będzie, jeśli podniosę VAT do 30%?", markers), ["podniosę vat do 30%"]);
        assert_eq!(conditions("What happens to prices if I raise VAT to 30 percent?", markers), ["to prices", "raise vat to 30 percent"]);
        assert!(conditions("Dlaczego rosną ceny?", markers).is_empty());
    }
}
