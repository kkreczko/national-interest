use crate::content::Content;
use ni_core::{laws::LawOp, prelude::*};
use ni_llm::{Request, prompts};
use ni_politics::drafting;

pub struct Reading { pub title: Value, pub explanation: Value, pub ops: Vec<LawOp>, pub actions: Vec<Value>, pub unsupported: Vec<String>, pub faults: Vec<Fault> }
#[derive(Clone, Debug)]
pub struct Fault { pub at: usize, pub quote: String, pub why: String }

fn stems(s: &str, n: usize) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(|x| x.chars().take(n).collect()).collect() }
pub fn bare(quote: &str) -> &str { quote.trim().trim_end_matches(['.', ',', ';', ' ']) }
pub fn found(quote: &str, text: &str, r: &Content) -> bool {
    let (q, t) = (stems(quote, r.law.stem), stems(text, r.law.stem));
    !q.is_empty() && q.iter().filter(|x| t.contains(x)).count() as f64 >= r.law.quoted * q.len() as f64
}
pub fn naming(words: &str, r: &Content) -> bool {
    let border: Vec<&str> = r.law.border.split('|').collect();
    let left = border.iter().filter(|b| b.contains(' ')).fold(words.to_lowercase(), |s, b| s.replace(b, " "));
    left.split(|c: char| !c.is_alphanumeric()).any(|x| x.chars().any(char::is_alphabetic) && !border.contains(&x))
}

pub fn question(e: &Engine, c: CountryId, lang: &str, text: &str) -> Request {
    let r = Content::of(&e.data);
    let known = crate::scenario::draft::lines(e, |a| r.law.decisions.iter().any(|d| d == a));
    let ids: Vec<String> = known.iter().map(|x| x.0.clone()).collect();
    let now = drafting::present(&e.world, &e.data, c, lang, r.law.firms) + &offices(e, c, lang, text);
    prompts::law(lang, text, &drafting::catalog(&e.data, lang), &now, &known.into_iter().map(|x| x.1).collect::<String>(), drafting::schema(&e.data, &ids), r.law.answer)
}

fn named(e: &Engine, c: CountryId, lang: &str, text: &str) -> Vec<PersonId> {
    let said: Vec<String> = text.split(|x: char| !x.is_alphanumeric()).filter(|x| x.chars().next().is_some_and(char::is_uppercase)).map(str::to_lowercase).collect();
    let stem = |s: &str| { let n = s.chars().count(); s.chars().take(if n > 5 { n - 2 } else if s.ends_with(['a', 'o', 'e', 'y', 'i']) { n - 1 } else { n }).collect::<String>() };
    e.world.people.iter().filter(|p| p.country == c && p.active()).filter(|p| { let last = spelled(&p.last, lang).to_lowercase(); let (k, n) = (stem(&last), last.chars().count()); k.chars().count() > 2 && said.iter().any(|w| w.starts_with(&k) && w.chars().count() <= n + 4) }).map(|p| p.id).collect()
}
fn offices(e: &Engine, c: CountryId, lang: &str, text: &str) -> String {
    let (w, n) = (&e.world, Content::of(&e.data).law.nominees);
    let own = Viewer { country: Some(c), omniscient: false };
    let line = |x: &Value| format!("{} {}", x["id"].as_str().unwrap_or_default(), x["name"].as_str().unwrap_or_default());
    let mut out = "\nOFFICES NOW (id: who holds it; who could take it, the ablest first)\n".to_string();
    for o in Office::ALL.into_iter().filter(|o| ni_politics::filled(*o)) {
        let Ok(v) = e.query(own, "politics.candidates", &json!({"office": o.id(), "limit": n, "lang": lang})) else { continue };
        out += &format!("{}: {}; {}\n", o.id(), if v["holder"].is_null() { "vacant".into() } else { line(&v["holder"]) }, v["list"].as_array().into_iter().flatten().map(line).collect::<Vec<_>>().join(", "));
    }
    let list: Vec<String> = named(e, c, lang, text).into_iter().take(4 * n).map(|p| format!("{} {}{}", EntityRef::Person(p), w.person(p).called(lang), w.person(p).office.map_or(String::new(), |o| format!(" ({})", o.id())))).collect();
    if !list.is_empty() { out += &format!("\nPERSONS WHOSE NAMES MAY STAND IN THE TEXT\n{}\n", list.join(", ")); }
    out
}

fn decision(e: &Engine, c: CountryId, lang: &str, x: &Value) -> Result<(Value, Option<String>), String> {
    let id = x["action"].as_str().ok_or("missing field “action”")?;
    let mut params = match serde_json::from_str::<Value>(x["params"].as_str().unwrap_or("{}")) { Ok(v) if v.is_object() => v, _ => return Err("params must be a JSON object written as text".into()) };
    if id == "politics.appoint" {
        let said = params["person"].as_str().unwrap_or_default().to_string();
        let real = |p: &EntityRef| matches!(p, EntityRef::Person(p) if p.i() < e.world.people.len());
        if !said.parse::<EntityRef>().is_ok_and(|p| real(&p)) {
            let same: Vec<PersonId> = e.world.people.iter().filter(|p| p.country == c && p.active() && p.called(lang).to_lowercase() == said.trim().to_lowercase()).map(|p| p.id).collect();
            let [one] = same.as_slice() else { return Err(format!("there is no such person in this state: {said}")) };
            params["person"] = json!(EntityRef::Person(*one));
        }
    }
    let refused = x["refused"] == true;
    let trouble = e.preview(&Command::new(c, Source::Player, id, params.clone())).err();
    Ok((json!({"action": id, "params": params, "name": ni_politics::called(&e.world, &e.data, lang, id, &params), "when": if refused { "refused" } else { "now" }, "available": true, "problem": trouble}), trouble.filter(|_| !refused)))
}

pub fn interpret(e: &Engine, c: CountryId, lang: &str, text: &str, answer: &Value) -> Reading {
    let (w, d, r) = (&e.world, &e.data, Content::of(&e.data));
    let empty = vec![];
    let quote = |x: &Value| x["quote"].as_str().unwrap_or_default().trim().to_string();
    let mut out = Reading { title: answer["title"].clone(), explanation: answer["explanation"].clone(), ops: vec![], actions: vec![], unsupported: vec![], faults: vec![] };
    for u in answer["unsupported"].as_array().unwrap_or(&empty) { out.unsupported.push(format!("{} — {}", quote(u), u["why"].as_str().unwrap_or_default()).trim_matches([' ', '—']).to_string()); }
    let changes = answer["changes"].as_array().unwrap_or(&empty);
    let vain = |x: &Value| drafting::read(w, d, c, x).is_ok_and(|op| ni_politics::lifts(&op) && ni_politics::in_force(w.country(c), d, &op));
    for (i, x) in changes.iter().enumerate() {
        let q = quote(x);
        if vain(x) && changes.iter().any(|y| quote(y) == q && !vain(y)) { continue; }
        let mut fault = |why: String| out.faults.push(Fault { at: i, quote: q.clone(), why });
        if !found(&q, text, r) { fault("the quote is not in the text of the law, so nobody asked for this change".into()); continue; }
        let names = x["names"].as_str().map_or(q.as_str(), str::trim);
        if !found(names, text, r) { fault("the text does not name what this change sets, so it stays as it is".into()); continue; }
        if !naming(&q, r) || !naming(names, r) { fault("these words only say how far another measure reaches; what they do not name stays as it is".into()); continue; }
        if x["op"] == "decision" {
            match decision(e, c, lang, x) { Ok((a, trouble)) => { if let Some(t) = trouble { fault(t); } out.actions.push(a); } Err(t) => fault(t) }
            continue;
        }
        let with = |op: LawOp| { let mut l = out.ops.clone(); if !l.contains(&op) { l.push(op); } ni_core::laws::validate(w, d, c, &l) };
        match drafting::read(w, d, c, x).and_then(with) { Ok(l) => out.ops = l, Err(t) => fault(t) }
    }
    out
}

pub fn complaint(faults: &[Fault]) -> String {
    let list: String = faults.iter().map(|f| format!("- change {} (“{}”): {}\n", f.at + 1, f.quote, f.why)).collect();
    format!("The simulation refused parts of this draft:\n{list}Send the whole draft again with these repaired. Keep the changes that were not refused. What cannot be repaired goes to “unsupported” with the reason in the player's language.")
}

pub fn shown(e: &Engine, c: CountryId, lang: &str, text: &str, r: &Reading, by: &str) -> Value {
    let (w, d) = (&e.world, &e.data);
    let mut unsupported = r.unsupported.clone();
    for f in &r.faults { if !r.actions.iter().any(|a| a["problem"] == f.why.as_str()) { unsupported.push(d.text(lang, "reader.refused").replace("{what}", bare(&f.quote))); } }
    json!({"title": r.title, "explanation": r.explanation, "parts": ni_politics::parts(w, d, c, lang, &r.ops), "ops": r.ops, "described": ni_politics::laws::describe_ops_for(w, d, Some(c), lang, &r.ops), "unsupported": unsupported,
        "actions": r.actions, "faults": r.faults.iter().map(|f| json!({"quote": f.quote, "why": f.why})).collect::<Vec<_>>(), "text": text, "by": by, "note": null})
}
fn sentences(text: &str) -> String {
    let mut out = String::new();
    let mut words = text.split(' ').peekable();
    while let Some(w) = words.next() {
        out.push_str(w);
        let ends = w.ends_with(['.', '!', '?', ';']) && w.trim_end_matches(['.', '!', '?', ';']).chars().filter(|c| c.is_alphabetic()).count() > 3 || w.trim_end_matches('.').ends_with(|c: char| c.is_ascii_digit()) && w.ends_with('.') && w.len() > 3 || w.ends_with("%.");
        let begins = words.peek().and_then(|n| n.chars().next()).is_some_and(char::is_uppercase);
        if words.peek().is_some() { out.push(if ends && begins { '\n' } else { ' ' }); }
    }
    out
}

pub fn by_rules(e: &Engine, c: CountryId, lang: &str, text: &str, trouble: Option<String>) -> Result<Value, String> {
    let plan = e.query(Viewer { country: Some(c), omniscient: true }, "politics.plan", &json!({"text": sentences(text), "lang": lang}))?;
    let all = |k: &str| plan["points"].as_array().into_iter().flatten().flat_map(|p| p[k].as_array().cloned().unwrap_or_default()).collect::<Vec<Value>>();
    let ops: Vec<LawOp> = all("laws").into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    let title = plan["title"].as_str().filter(|t| !t.is_empty()).map(str::to_string).or_else(|| plan["points"].as_array()?.iter().find_map(|p| p["title"].as_str().filter(|t| !t.is_empty()).map(str::to_string))).unwrap_or_default();
    let ops = if ops.is_empty() { ops } else { ni_core::laws::validate(&e.world, &e.data, c, &ops)? };
    Ok(json!({"title": title, "explanation": "", "parts": ni_politics::parts(&e.world, &e.data, c, lang, &ops), "described": ni_politics::laws::describe_ops_for(&e.world, &e.data, Some(c), lang, &ops), "ops": ops, "unsupported": all("unsupported"), "unread": all("unread"), "actions": all("actions"), "faults": [], "text": text, "by": "rules", "note": trouble}))
}
