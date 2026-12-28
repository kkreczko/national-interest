use crate::{content::Content, grounds::{Ground, joined}};
use ni_core::prelude::*;
use ni_llm::{Request, prompts};

pub struct Sheet { pub articles: Vec<usize>, pub question: Request }

pub fn numbers(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() { i += 1; continue; }
        let mut n = String::new();
        while i < c.len() {
            let next = c.get(i + 1).is_some_and(char::is_ascii_digit);
            let three = (1..=3).all(|k| c.get(i + k).is_some_and(char::is_ascii_digit)) && !c.get(i + 4).is_some_and(char::is_ascii_digit);
            match c[i] {
                d if d.is_ascii_digit() => n.push(d),
                ' ' | '\u{a0}' | '\u{202f}' if three => {}
                ',' if three && !n.contains('.') && n != "0" => {}
                ',' | '.' if next => n.push('.'),
                _ => break,
            }
            i += 1;
        }
        out.push(n);
    }
    out
}
fn kin(a: &str, b: &str, n: usize) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let same = a.iter().zip(&b).take_while(|x| x.0 == x.1).count();
    same >= n.min(a.len().min(b.len()).saturating_sub(1).max(3))
}
fn words(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()) }
fn names(body: &str) -> Vec<String> {
    let mut out = vec![];
    let mut fresh = true;
    for token in body.split_whitespace() {
        let opens = token.starts_with(['„', '“', '"', '«', '(']);
        let w = token.trim_matches(|c: char| !c.is_alphanumeric());
        if !fresh && !opens && w.chars().count() > 3 && w.chars().next().is_some_and(char::is_uppercase) { out.extend(words(w).filter(|x| x.chars().count() > 3 && x.chars().next().is_some_and(char::is_uppercase)).map(String::from)); }
        fresh = token.trim_end_matches(['”', '"', '»', ')']).ends_with(['.', '!', '?', ':', '…', '–', '—']);
    }
    out
}
pub fn stranger(title: &str, body: &str, known: &str, n: usize) -> Option<String> {
    let figures = numbers(known);
    if let Some(x) = numbers(title).into_iter().chain(numbers(body)).find(|x| !figures.contains(x)) { return Some(x); }
    stranger_name(body, known, n)
}
pub fn stranger_name(body: &str, known: &str, n: usize) -> Option<String> {
    let all: Vec<&str> = words(known).collect();
    names(body).into_iter().find(|x| !all.iter().any(|k| kin(k, x, n)))
}
pub fn linked(body: &str, rich: &str) -> String {
    let mut out = body.to_string();
    for part in rich.split("[[").skip(1) {
        let Some((id, name)) = part.split("]]").next().and_then(|x| x.split_once('|')) else { continue };
        let mark = format!("[[{id}|{name}]]");
        if let Some(i) = out.find(name).filter(|_| !out.contains(&mark)) { if !out[..i].rsplit("[[").next().is_some_and(|x| out[..i].contains("[[") && !x.contains("]]")) { out.replace_range(i..i + name.len(), &mark); } }
    }
    out
}

fn sentences(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut fresh = true;
    for word in s.split_whitespace() {
        if fresh { out.push(String::new()); }
        if let Some(x) = out.last_mut() { if !x.is_empty() { x.push(' '); } x.push_str(word); }
        fresh = word.len() > 3 && word.trim_end_matches(['”', '"', ')']).ends_with(['.', '!', '?']);
    }
    out
}
fn material(e: &Engine, c: CountryId, lang: &str, a: &Value) -> Value {
    let (w, d) = (&e.world, &e.data);
    let event = a["event"].as_u64().and_then(|i| w.events.get(i as usize));
    let cause = event.and_then(|x| x.cause).and_then(|x| w.causes.get(x.i())).filter(|x| !x.secret).map(|x| w.render(d, lang, &x.key, &x.args));
    let outlet = a["media"].as_str().and_then(|m| match m.parse::<EntityRef>() { Ok(EntityRef::Media(x, i)) => w.countries.get(x.i())?.media.get(i as usize), _ => None });
    let tone = match outlet { Some(m) if m.quality < 0.4 => "tabloid", Some(m) if m.quality > 0.7 => "serious", _ => "ordinary" };
    let mut beside = event.map_or(json!({}), |x| crate::affairs::beside(e, c, lang, &x.key));
    if lang == "pl" { comma(&mut beside); }
    json!({"figures_of_the_matter": beside, "outlet": a["outlet"], "stance_to_the_government": a["slant"], "kind_of_paper": tone, "owned_by_the_state": outlet.is_some_and(|m| m.owner == Some(EntityRef::Country(c))), "section": a["section"], "title": a["title"], "facts": sentences(a["body"].as_str().unwrap_or_default()), "behind_it": cause, "people_and_firms": a["who"].as_array().into_iter().flatten().map(|x| format!("{} – {}", x["name"].as_str().unwrap_or_default(), x["line"].as_str().unwrap_or_default())).collect::<Vec<_>>()})
}
fn backdrop(e: &Engine, c: CountryId, lang: &str) -> Value {
    let (w, d) = (&e.world, &e.data);
    let co = w.country(c);
    let code = &co.currency.code;
    let all = crate::dialogue::figures(e, c, |v: f64| format!("{:.0} {code}", v * co.currency.per_usd));
    let mut out = json!({"country": w.name(d, EntityRef::Country(c), lang), "capital": co.regions.iter().find(|r| r.id == co.capital).map(|r| w.name(d, EntityRef::Region(r.id), lang)), "leader": w.people.get(co.politics.leader().i()).map(|p| p.called(lang)),
        "ruling_parties": co.politics.government.coalition.iter().map(|i| w.name(d, EntityRef::Party(c, *i), lang)).collect::<Vec<_>>(),
        "government": ni_politics::briefing(w, d, lang, c), "months_to_election": co.politics.next_election.map(|q| q.months_since(w.date)), "what_people_worry_about": co.society.issues.iter().take(3).map(|i| d.text(lang, &i.0)).collect::<Vec<_>>()});
    for k in ["support_for_the_government", "inflation", "unemployment", "growth_a_year", "pay_after_prices"] { out[k] = all[k].clone(); }
    if lang == "pl" { comma(&mut out); }
    out
}
fn comma(v: &mut Value) {
    match v {
        Value::String(s) if s.starts_with(|c: char| c.is_ascii_digit() || c == '-') => *s = s.replace('.', ","),
        Value::Array(a) => a.iter_mut().for_each(comma),
        Value::Object(o) => o.values_mut().for_each(comma),
        _ => {}
    }
}

pub fn sheets(e: &Engine, c: CountryId, lang: &str, issue: &Value) -> (Vec<Sheet>, Vec<Value>) {
    let r = &Content::of(&e.data).press;
    let back = backdrop(e, c, lang);
    let list: Vec<Value> = issue["articles"].as_array().into_iter().flatten().take(r.articles).enumerate().map(|(i, a)| { let mut m = material(e, c, lang, a); m["id"] = json!(i); m }).collect();
    let known = list.iter().map(|m| { let mut m = m.clone(); m["background"] = back.clone(); m }).collect();
    let parts = list.chunks(r.part.max(1)).map(|p| Sheet { articles: p.iter().filter_map(|m| m["id"].as_u64().map(|i| i as usize)).collect(), question: prompts::press(lang, &back, &json!(p), r.answer) }).collect();
    (parts, known)
}

pub fn take(issue: &mut Value, sheet: &Sheet, known: &[Value], answer: &Value, by: &str, stem: usize) -> usize {
    let mut n = 0;
    for a in answer["articles"].as_array().into_iter().flatten() {
        let Some(i) = a["id"].as_u64().map(|i| i as usize).filter(|i| sheet.articles.contains(i)) else { continue };
        let Some(title) = a["title"].as_str().map(str::trim).filter(|x| !x.is_empty()) else { continue };
        let Some(slot) = issue["articles"].get_mut(i) else { continue };
        let all = known[i].to_string();
        let (parts, bad) = Ground { report: &known[i], said: "", known: all.clone(), stem, spoken: false, broad: false }.all(&a["parts"]);
        if !bad.is_empty() { slot["dropped"] = json!(bad); }
        let body = joined(parts.iter().filter(|p| p.kind == "fact"));
        if let Some(x) = stranger(title, "", &all, stem) { slot["unfounded"] = json!(x); continue; }
        if body.is_empty() { slot["unfounded"] = json!("no part of the article rests on a fact"); continue; }
        let view = joined(parts.iter().filter(|p| p.kind != "fact"));
        let rich = linked(&body, slot["rich"].as_str().unwrap_or_default());
        slot["title"] = json!(title);
        slot["body"] = json!(body);
        slot["rich"] = json!(rich);
        slot["written_by"] = json!(by);
        if !view.is_empty() { slot["opinion"] = json!(view); }
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_rewritten_article_brings_no_new_figures_and_no_new_names() {
        let known = "Rosja wygrywa bitwę i przesuwa front o 49 km. Straty: Rosja – 5800, Ukraina – 7800. Inflacja 3,8%. Tomasz Zalewny";
        assert_eq!(stranger("Front", "Straty Rosji to 5 800 ludzi, a front drgnął o 49 km. Inflacja: 3,8%.", known, 4), None);
        assert_eq!(stranger("Front", "Zginęło 6000 ludzi.", known, 4), Some("6000".into()));
        assert_eq!(stranger("Front", "Jak mówi Janusz Kowalski, front drgnął.", known, 4), Some("Janusz".into()));
        assert_eq!(stranger("Front", "Walki pod Sumami trwają.", "Rosja. Sumy: natarcie", 4), None);
        assert_eq!(stranger("Front", "Tak uważa Tomasza Zalewnego rząd.", known, 4), None);
        assert_eq!(numbers("245 to 190, 18,000 and 18000, 3.5, 1 234 567"), ["245", "190", "18000", "18000", "3.5", "1234567"]);
    }
    #[test]
    fn names_of_the_first_version_stay_links() {
        assert_eq!(linked("Rosja i Ukraina. Rosja atakuje.", "[[country:3|Rosja]] bije, [[country:4|Ukraina]] broni"), "[[country:3|Rosja]] i [[country:4|Ukraina]]. Rosja atakuje.");
    }
}
