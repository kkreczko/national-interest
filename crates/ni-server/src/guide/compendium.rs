use crate::{cards::{self, Desk}, content::Content, counsel::stems, game::Game, office::Office};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Deserialize)]
pub struct Rules { pub skipped: BTreeMap<String, String>, pub laws: Vec<String>, kinds: BTreeMap<String, String>, shown: usize, months: usize, ending: usize }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| serde_json::from_value(d.extra("guide/compendium.json").expect("data/guide/compendium.json is missing")).expect("data/guide/compendium.json does not hold what the compendium leaves out")) } }

struct Entry { id: String, kind: &'static str, name: String, family: String, about: String }

pub fn op_id(op: &LawOp) -> String { json!(op)["op"].as_str().unwrap_or_default().to_string() }
fn matter_of(op: &LawOp) -> Option<String> {
    let v = json!(op);
    let key = match op { LawOp::Ban { .. } => "subject", LawOp::Levy { .. } => "base", LawOp::Benefit { .. } => "who", LawOp::Limit { .. } | LawOp::Declaration { .. } => "matter", _ => return None };
    Some(format!("matter.{}/{}", v["op"].as_str()?, v[key].as_str()?))
}
fn topics_of(op: &LawOp) -> Vec<String> {
    let mut out = vec![format!("law.{}", op_id(op))];
    match op {
        LawOp::SetPolicy { policy, .. } => out.push(format!("policy.{policy}")),
        LawOp::Institution { institution, .. } => out.push(format!("institution.{institution}")),
        _ => out.extend(matter_of(op)),
    }
    out
}

fn entries(desk: &Desk) -> Vec<Entry> {
    let (g, lang) = (desk.g, desk.lang);
    let d = &g.engine.data;
    let rule = Rules::of(d);
    let mut out: Vec<Entry> = vec![];
    for (id, c) in d.concepts.iter().filter(|(k, _)| !rule.skipped.contains_key(*k)) {
        let Some(family) = id.strip_suffix(".*") else {
            out.push(Entry { id: id.clone(), kind: "concept", name: desk.title(id).unwrap_or_default(), family: String::new(), about: desk.told(id) });
            continue;
        };
        let Some((before, after)) = c.name.split_once("{}") else { continue };
        let own = format!("concept.{family}");
        let of = if d.has_text(&own) { desk.t(&own) } else { String::new() };
        let Some(texts) = d.texts().get("en") else { continue };
        for item in texts.keys().filter_map(|k| k.strip_prefix(before)?.strip_suffix(after)).filter(|k| !k.is_empty() && !k.contains('.')) {
            let topic = format!("{family}.{item}");
            if d.concepts.find(&topic).is_none_or(|x| x.0 != id) { continue; }
            let Some(name) = desk.title(&topic) else { continue };
            out.push(Entry { kind: if family == "policy" { "policy" } else { "concept" }, name, family: of.clone(), about: desk.told(&topic), id: topic });
        }
    }
    for k in &rule.laws { out.push(Entry { id: format!("law.{k}"), kind: "law", name: desk.t(&format!("guide.law.{k}")), family: String::new(), about: desk.t(&format!("guide.law.{k}.about")) }); }
    for m in &d.book.matters {
        let Some(op) = rule.kinds.get(&m.kind) else { continue };
        out.push(Entry { id: format!("matter.{}/{}", m.kind, m.id), kind: "matter", name: if lang == "pl" { m.name_pl.clone() } else { m.name_en.clone() }, family: desk.t(&format!("guide.law.{op}")), about: desk.t(&format!("guide.law.{op}.about")) });
    }
    for a in g.engine.actions().filter(|a| !a.editor) {
        let key = format!("action.{}", a.id);
        out.push(Entry { name: desk.t(&key), about: desk.t(&format!("{key}.desc")), kind: "action", family: String::new(), id: key });
    }
    out
}

fn touched(g: &Game, c: CountryId, cause: CauseId) -> BTreeSet<String> {
    let (co, d) = (g.engine.world.country(c), &g.engine.data);
    let months = Rules::of(d).months;
    let mut out: BTreeSet<String> = co.politics.laws.iter().filter(|l| l.cause == cause).flat_map(|l| &l.ops).flat_map(topics_of).collect();
    let moved: BTreeSet<&str> = co.explain.topics().filter(|t| co.explain.sum(t, months).iter().any(|p| p.cause == Some(cause))).collect();
    out.extend(d.concepts.iter().filter(|(_, x)| !x.changes.is_empty() && moved.contains(x.changes.as_str())).map(|x| x.0.clone()));
    out.extend(co.why.trails.iter().filter(|(k, t)| t.keys.iter().any(|x| x.1 == Some(cause)) && d.concepts.find(k).is_some()).map(|x| x.0.clone()));
    out
}
fn causes(g: &Game, c: CountryId, topic: &str, laws: &[&Law]) -> BTreeSet<CauseId> {
    let (co, d) = (g.engine.world.country(c), &g.engine.data);
    let mut out: BTreeSet<CauseId> = laws.iter().map(|l| l.cause).collect();
    if let Some((id, x, _)) = d.concepts.find(topic) {
        if !x.changes.is_empty() { out.extend(co.explain.sum(&x.changes, Rules::of(d).months).iter().filter_map(|p| p.cause)); }
        if let Some(t) = co.why.trails.get(id) { out.extend(t.keys.iter().filter_map(|x| x.1)); }
    }
    out
}
fn uses(d: &GameData, l: &Law, id: &str) -> bool {
    let levers: Vec<&str> = d.concepts.find(id).map(|x| x.1.levers.iter().filter_map(|k| k.strip_prefix("policy:")).collect()).unwrap_or_default();
    l.ops.iter().any(|o| topics_of(o).iter().any(|t| t == id) || matches!(o, LawOp::SetPolicy { policy, .. } if levers.contains(&policy.as_str())))
}

pub struct Ties { causes: BTreeSet<CauseId>, names: Vec<(String, Vec<String>)>, stem: usize, ending: usize }
impl Ties {
    pub fn of(g: &Game, v: Viewer, lang: &str) -> Ties {
        let stem = Content::of(&g.engine.data).why.stem;
        let names = entries(&Desk { g, v, lang, months: 12 }).into_iter().filter(|e| matches!(e.kind, "concept" | "policy") && e.family.is_empty() | (e.kind == "policy")).map(|e| (e.id, stems(&e.name, usize::MAX))).filter(|x| !x.1.is_empty()).collect();
        Ties { causes: v.country.map(|c| explained(g, c)).unwrap_or_default(), names, stem, ending: Rules::of(&g.engine.data).ending }
    }
    fn same(&self, a: &str, b: &str) -> bool {
        let shared = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
        let (a, b) = (a.chars().count(), b.chars().count());
        shared >= a.min(self.stem) && shared + self.ending >= a.max(b)
    }
    fn named<'a>(&'a self, text: &str) -> impl Iterator<Item = &'a String> + use<'a> {
        let mut said: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in stems(text, usize::MAX) { said.entry(w.chars().take(self.stem).collect()).or_default().push(w); }
        self.names.iter().filter(move |(_, n)| n.iter().all(|w| {
            let head: String = w.chars().take(self.stem).collect();
            said.range(head.clone()..).take_while(|(k, _)| k.starts_with(&head)).flat_map(|x| x.1).any(|x| self.same(w, x))
        })).map(|x| &x.0)
    }
    pub fn any(&self, e: &Event, text: &str) -> bool { e.cause.is_some_and(|k| self.causes.contains(&k)) || self.named(text).next().is_some() }
}

pub fn index(g: &Game, v: Viewer, lang: &str, p: &Value) -> Result<Value, String> {
    let desk = Desk { g, v, lang, months: 12 };
    let w = &g.engine.world;
    let sees = |e: &Event| v.omniscient || v.country.is_some_and(|c| e.visible_to(c));
    let (only, of) = if let Some(id) = p["event"].as_u64() {
        let e = w.events.iter().rev().find(|e| u64::from(e.id) == id && sees(e)).ok_or(format!("there is no entry “{id}”"))?;
        let c = v.country.ok_or("choose a country")?;
        let say = |part: &str| w.render(&g.engine.data, lang, &format!("event.{}.{part}", e.key), &e.args);
        let mut out = e.cause.map(|k| touched(g, c, k)).unwrap_or_default();
        out.extend(Ties::of(g, v, lang).named(&format!("{} {}", say("title"), say("body"))).cloned());
        (Some(out), say("title"))
    } else if let Some(id) = p["law"].as_u64() {
        let c = v.country.ok_or("choose a country")?;
        let l = w.country(c).politics.laws.iter().find(|l| u64::from(l.cause.0) == id).ok_or(format!("there is no entry “{id}”"))?;
        (Some(touched(g, c, l.cause)), l.title.clone())
    } else { (None, String::new()) };
    let list: Vec<Value> = entries(&desk).into_iter().filter(|e| only.as_ref().is_none_or(|o| o.contains(&e.id))).map(|e| json!({"id": e.id, "kind": e.kind, "name": e.name, "family": e.family, "about": e.about})).collect();
    Ok(json!({"of": of, "entries": list}))
}

pub fn entry(g: &Game, v: Viewer, lang: &str, id: &str, o: &Office) -> Result<Value, String> {
    let desk = Desk { g, v, lang, months: 12 };
    let (w, d) = (&g.engine.world, &g.engine.data);
    let rule = Rules::of(d);
    let all = entries(&desk);
    let e = all.iter().find(|e| e.id == id).ok_or(format!("there is no entry “{id}”"))?;
    let plain = || json!({"id": e.id, "kind": "term", "name": e.name, "about": e.about, "unit": "", "facts": [], "parts": [], "changes": [], "affects": [], "levers": []});
    let card = if matches!(e.kind, "law" | "matter") { plain() } else { cards::card_in(g, v, lang, &json!({"topic": id})).unwrap_or_else(|_| plain()) };
    let kin: Vec<Value> = match e.kind {
        "law" => { let op = id.trim_start_matches("law."); all.iter().filter(|x| x.kind == "matter" && x.id.starts_with(&format!("matter.{op}/")) || op == "set_policy" && x.kind == "policy" || op == "institution" && x.id.starts_with("institution.")).map(|x| json!({"id": x.id, "name": x.name})).collect() }
        "matter" => { let op = id.trim_start_matches("matter.").split('/').next().unwrap_or_default(); vec![json!({"id": format!("law.{op}"), "name": e.family})] }
        "policy" => vec![json!({"id": "law.set_policy", "name": desk.t("guide.law.set_policy")})],
        _ => vec![],
    };
    let (mut laws, mut events, mut given) = (vec![], vec![], 0);
    if let Some(c) = v.country {
        let list: Vec<&Law> = w.country(c).politics.laws.iter().rev().filter(|l| !l.repealed && uses(d, l, id)).collect();
        let why = causes(g, c, id, &list);
        laws = list.iter().take(rule.shown).map(|l| json!({"id": l.cause.0, "title": l.title, "date": l.date})).collect();
        events = w.events.iter().rev().filter(|x| x.cause.is_some_and(|k| why.contains(&k)) && (v.omniscient || x.visible_to(c))).take(rule.shown).map(|x| json!({"id": x.id, "date": x.date, "title": w.render(d, lang, &format!("event.{}.title", x.key), &x.args)})).collect();
        if o.country == Some(c) { given = o.given.get(id.trim_start_matches("action.")).copied().unwrap_or(0); }
    }
    Ok(json!({"id": id, "kind": e.kind, "family": e.family, "card": card, "kin": kin, "laws": laws, "events": events, "given": given}))
}

pub fn door(d: &GameData, topic: &str) -> Option<Value> {
    if topic.starts_with("action.") { return Some(json!({"entry": topic})); }
    if let Some(id) = topic.strip_prefix("law/") { return Some(json!({"law": id.parse::<u32>().ok()?})); }
    let (id, c, item) = d.concepts.find(topic)?;
    if Rules::of(d).skipped.contains_key(id) { return None; }
    if !id.ends_with(".*") { return Some(json!({"entry": id})); }
    (!item.contains(['/', '.']) && !c.name.contains(':') && d.has_text(&c.name.replace("{}", &item))).then(|| json!({"entry": topic}))
}

fn explained(g: &Game, c: CountryId) -> BTreeSet<CauseId> {
    let (co, d) = (g.engine.world.country(c), &g.engine.data);
    let mut out: BTreeSet<CauseId> = co.politics.laws.iter().map(|l| l.cause).collect();
    let shown: BTreeSet<&str> = d.concepts.iter().map(|x| x.1.changes.as_str()).filter(|k| !k.is_empty()).collect();
    for t in co.explain.topics().filter(|t| shown.contains(t)) { out.extend(co.explain.sum(t, Rules::of(d).months).iter().filter_map(|p| p.cause)); }
    out.extend(co.why.trails.iter().filter(|(k, _)| d.concepts.find(k).is_some()).flat_map(|(_, t)| t.keys.iter().filter_map(|x| x.1)));
    out
}
