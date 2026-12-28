use crate::editorial::{numbers, stranger_name};
use ni_core::prelude::*;

pub const KINDS: [&str; 3] = ["fact", "opinion", "speech"];

const QUOTE: usize = 8;
pub struct Ground<'a> { pub report: &'a Value, pub said: &'a str, pub known: String, pub stem: usize, pub spoken: bool, pub broad: bool }
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Part { pub text: String, pub kind: String, pub facts: Vec<String> }
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Fault { pub text: String, pub why: String }

pub fn node<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').filter(|k| !k.is_empty()).try_fold(v, |v, k| match v { Value::Array(a) => match k.parse::<usize>() { Ok(i) => a.get(i), Err(_) => a.iter().find(|x| ["name", "country", "title"].iter().any(|f| x[*f] == k)) }, Value::Object(o) => o.get(k), _ => None }).filter(|x| !x.is_null())
}
fn bare(s: &str) -> String { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }
fn quoted(v: &Value, words: &str, path: &str) -> Option<String> {
    let under = |k: String, x: &Value| quoted(x, words, &if path.is_empty() { k } else { format!("{path}.{k}") });
    match v {
        Value::String(s) => format!(" {} ", bare(s)).contains(&format!(" {words} ")).then(|| path.to_string()),
        Value::Array(a) => a.iter().enumerate().find_map(|(i, x)| under(i.to_string(), x)),
        Value::Object(o) => o.iter().filter(|(k, _)| !k.contains('.')).find_map(|(k, x)| under(k.clone(), x)),
        _ => None,
    }
}
fn trend<'a>(v: &'a Value, path: &str) -> Option<&'a str> {
    node(v, path)?["trend"].as_str().or_else(|| node(v, path.rsplit_once('.')?.0)?["trend"].as_str())
}
fn rounded(x: f64, digits: i32) -> f64 { if x == 0.0 { return 0.0; } let k = 10f64.powi(digits - 1 - x.abs().log10().floor() as i32); (x * k).round() / k }
pub fn near(said: f64, known: f64) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1e-9);
    [1.0, 100.0, 1000.0, 1e-3, 1e-6].iter().any(|k| { let y = known * k; same(said, y) || (same(said, y.round()) || same(said, y.trunc())) && y.abs() >= 1.0 || (1..=4).any(|d| same(said, rounded(y, d))) })
}

impl Ground<'_> {
    fn figures(&self, text: &str, sources: &str) -> Option<String> {
        let known = numbers(sources);
        let own = numbers(self.said);
        numbers(text).into_iter().find(|x| !own.contains(x) && !known.contains(x) && !(self.spoken && x.parse::<f64>().is_ok_and(|a| known.iter().filter_map(|k| k.parse().ok()).any(|k| near(a, k)))))
    }
    pub fn read(&self, x: &Value) -> Result<Part, Fault> {
        let text = x["text"].as_str().unwrap_or_default().trim().to_string();
        let fault = |why: String| Fault { text: text.clone(), why };
        let mut facts = vec![];
        let mut sources = String::new();
        for r in x["rests_on"].as_array().into_iter().flatten() {
            let id = r["fact"].as_str().unwrap_or_default().trim();
            if id.is_empty() { continue; }
            let id = id.split_once(": ").map(|x| x.0).filter(|p| node(self.report, id).is_none() && node(self.report, p).is_some()).unwrap_or(id);
            let words = bare(id);
            let found = if node(self.report, id).is_none() && words.len() >= QUOTE { quoted(self.report, &words, "") } else { None };
            let id = found.as_deref().unwrap_or(id);
            let Some(v) = node(self.report, id) else { return Err(fault(format!("there is no fact {id}"))) };
            if let Some(says) = r["says"].as_str().filter(|s| *s != "none") {
                let real = trend(self.report, id);
                let figure = v.is_number() || v.is_object() && !v["now"].is_null() || v.as_str().is_some_and(|s| s.split_whitespace().count() <= 3 && !numbers(s).is_empty());
                if real.is_some_and(|t| t != says) { return Err(fault(format!("{id} went {}, not {says}", real.unwrap_or_default()))); }
                if real.is_none() && figure { return Err(fault(format!("nothing says how {id} has moved"))); }
            }
            sources += &format!("{} ", if self.broad { node(self.report, id.split('.').next().unwrap_or_default()).unwrap_or(v) } else { v });
            facts.push(id.to_string());
        }
        if let Some(n) = self.figures(&text, &sources) { return Err(fault(if facts.is_empty() { format!("{n} is a figure without a fact") } else { format!("{n} is not in the facts named") })); }
        if let Some(n) = stranger_name(&text, &format!("{} {}", self.known, self.said), self.stem) { return Err(fault(format!("{n} is not in the report"))); }
        let kind = match x["kind"].as_str() { _ if !facts.is_empty() => "fact", Some("speech") => "speech", _ => "opinion" };
        Ok(Part { text, kind: kind.into(), facts })
    }
    pub fn all(&self, parts: &Value) -> (Vec<Part>, Vec<Fault>) {
        let (mut good, mut bad) = (vec![], vec![]);
        for x in parts.as_array().into_iter().flatten().filter(|x| x["text"].as_str().is_some_and(|t| !t.trim().is_empty())) { match self.read(x) { Ok(p) => good.push(p), Err(f) => bad.push(f) } }
        (good, bad)
    }
}
pub fn joined<'a>(parts: impl IntoIterator<Item = &'a Part>) -> String { parts.into_iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ") }
pub fn complaint(faults: &[Fault]) -> String {
    let list: String = faults.iter().map(|f| format!("- “{}”: {}\n", f.text, f.why)).collect();
    format!("These parts do not agree with the report:\n{list}Send the whole answer again. Correct these parts from the report or leave them out; keep the rest.")
}

pub fn moved(now: f64, before: f64, steady: f64) -> &'static str {
    let d = now - before;
    if d.abs() <= steady * now.abs().max(before.abs()) { "steady" } else if d > 0.0 { "up" } else { "down" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_part_stands_only_on_what_it_names() {
        let report = json!({"inflation": {"now": "3.8%", "a_year_ago": "5.1%", "trend": "down"}, "debt": "61.2%", "news": ["Jan Nowak resigned after 14 months."]});
        let g = Ground { report: &report, said: "Will you give me 20 people?", known: report.to_string(), stem: 4, spoken: true, broad: false };
        let read = |text: &str, facts: &[(&str, &str)], kind: &str| g.read(&json!({"text": text, "kind": kind, "rests_on": facts.iter().map(|f| json!({"fact": f.0, "says": f.1})).collect::<Vec<_>>()}));
        assert_eq!(read("Prices rise by almost 4 percent.", &[("inflation", "down")], "fact").unwrap().kind, "fact");
        assert_eq!(read("Inflation keeps climbing.", &[("inflation", "up")], "fact").unwrap_err().why, "inflation went down, not up");
        assert_eq!(read("Inflation keeps climbing.", &[("inflation.now", "up")], "fact").unwrap_err().why, "inflation.now went down, not up");
        assert_eq!(read("Debt is growing.", &[("debt", "up")], "fact").unwrap_err().why, "nothing says how debt has moved");
        assert_eq!(read("Debt is at 61 percent.", &[("debt", "none")], "fact").unwrap().facts, ["debt"]);
        assert_eq!(read("Debt is at 61 percent.", &[("inflation", "none")], "fact").unwrap_err().why, "61 is not in the facts named");
        assert_eq!(read("Half the budget, 48 percent, is wasted.", &[], "opinion").unwrap_err().why, "48 is a figure without a fact");
        assert!(near(385.0, 385.5) && near(10060.0, 10058.4) && !near(386.9, 385.5) && near(4.2, 4_210_000.0) && near(10.0, 9_990_000.0) && !near(5.0, 4_210_000.0));
        assert_eq!(node(&json!({"countries": [{"country": "Rosja", "strength": 3.2}]}), "countries.Rosja.strength"), Some(&json!(3.2)));
        assert!(read("You ask for 20 people.", &[], "speech").is_ok());
        assert_eq!(read("He left after 14 months.", &[("news.0", "none")], "fact").unwrap().kind, "fact");
        assert_eq!(read("He left after 14 months.", &[("„Jan Nowak resigned after 14 months”", "none")], "fact").unwrap().facts, ["news.0"]);
        assert!(read("He left after 14 months.", &[("Jan Nowak was sacked after 14 months", "none")], "fact").is_err());
        assert_eq!(read("Inflation is 3.8%.", &[("inflation.now: 3.8%", "down")], "fact").unwrap().facts, ["inflation.now"]);
        assert_eq!(read("Things are going badly.", &[], "fact").unwrap().kind, "opinion");
        assert!(read("As Piotr Kowalski says.", &[], "opinion").is_err() && read("x", &[("wages", "none")], "fact").is_err());
    }
}
