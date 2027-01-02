use super::briefing::{self, Reader, Rules};
use crate::game::Game;
use ni_core::prelude::*;
use ni_people::press::{face, plain};

fn shown(x: f64, unit: &str, lang: &str) -> String {
    let s = match unit { "percent" | "rate" | "signed" | "index" => format!("{:.1}%", 100.0 * x), "percent0" => format!("{:.0}%", 100.0 * x), "number" => format!("{x:.0}"), _ => format!("{x:.1}") };
    if lang == "pl" { s.replace('.', ",").replace('%', "\u{a0}%") } else { s }
}

pub fn articles(g: &Game, v: Viewer, c: CountryId, lang: &str) -> Vec<Value> {
    let (w, d) = (&g.engine.world, &g.engine.data);
    let (co, rule) = (w.country(c), Rules::of(d));
    if !co.full() { return vec![]; }
    let (p, leader) = (&co.politics, co.politics.leader());
    let print = |i: usize, section: &str, kind: &str, title: String, rich: String, photo: Value| {
        let m = (!co.media.is_empty()).then(|| i % co.media.len());
        json!({"outlet": m.map_or_else(|| d.text(lang, "press.review").to_string(), |m| co.media[m].name.clone()), "media": m.map(|m| EntityRef::Media(c, m as u8)), "kind": kind, "slant": "neutral", "section": section, "title": title, "body": plain(&rich), "rich": rich,
            "author": null, "journalist": null, "importance": 1.0, "event": null, "photo": photo, "place": EntityRef::Country(c), "by_model": false, "who": [], "abroad": null, "alike": []})
    };
    let mut args = args! {"country" => EntityRef::Country(c), "year" => w.date.year(), "seats" => p.coalition_seats(), "total" => p.seats_total, "need" => ni_politics::government::majority(p)};
    let list = |v: Vec<String>| v.join(", ");
    args.insert("parties".into(), json!(list(p.government.coalition.iter().map(|i| w.name(d, EntityRef::Party(c, *i), lang)).collect())));
    args.insert("worries".into(), json!(list(co.society.issues.iter().take(3).map(|i| d.text(lang, &i.0).to_string()).collect())));
    let known = w.people.get(leader.i()).is_some();
    if known { args.insert("leader".into(), json!(EntityRef::Person(leader))); }
    if let Some(q) = p.next_election { args.insert("months".into(), json!(q.months_since(w.date))); }
    let parts = [("leader", known), ("parties", !p.government.coalition.is_empty()), ("seats", p.seats_total > 0 && p.regime.democratic()), ("election", p.next_election.is_some_and(|q| q.months_since(w.date) > 0)), ("worries", !co.society.issues.is_empty())];
    let body: Vec<String> = parts.iter().filter(|x| x.1).map(|x| w.render_linked(d, lang, &format!("press.opening.{}", x.0), &args)).collect();
    let mut out = vec![print(0, "front", "press.opening", w.render(d, lang, "press.opening.title", &args), body.join(" "), if known { face(w, leader, w.date, lang) } else { Value::Null })];
    let r = Reader::new(g, v, c, lang);
    for (i, (f, _)) in briefing::rank(&g.engine, c).iter().take(rule.shown).enumerate() {
        let (x, unit) = (f.what, briefing::unit(d, f.what));
        let whose = r.whose(f);
        let figure = args! {"figure" => d.text(lang, &format!("guide.problem.{}.figure", x.id)), "now" => shown(f.now, unit, lang), "line" => shown(f.line, unit, lang), "whose" => whose};
        let count = w.render(d, lang, if f.line == 0.0 { "press.opening.figure" } else { "press.opening.measured" }, &figure);
        let section = rule.sections.get(&x.family).map_or("politics", String::as_str);
        out.push(print(i + 1, section, &format!("guide.problem.{}", x.id), r.say(x, ""), format!("{count} {} {}", r.say(x, ".about"), r.say(x, ".left")), Value::Null));
    }
    out
}
