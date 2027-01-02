use crate::{cards, content::Content, counsel, game::Game};
use ni_core::prelude::*;
use ni_people::files::{self, table::{self, Thing}};
use EntityRef as E;

#[derive(Default)]
pub struct Table { pub report: Vec<Value>, pub files: Vec<E>, pub figures: Value }

fn figure(g: &Game, actor: CountryId, id: &str) -> Option<Value> { cards::card_in(g, Viewer { country: Some(actor), omniscient: false }, &g.meta.lang, &json!({"topic": id})).ok() }
fn told(card: &Value) -> Value {
    let size = |x: &Value| x["value"].as_f64().unwrap_or(0.0).abs();
    let top = card["changes"].as_array().into_iter().flatten().max_by(|a, b| size(a).total_cmp(&size(b)));
    let name = card["name"].as_str().unwrap_or_default();
    let title: String = name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect();
    json!({"title": title, "what": top.map_or(Value::Null, |x| if x["cause"].is_string() { x["cause"].clone() } else { x["text"].clone() })})
}
pub fn table(g: &Game, actor: CountryId, who: PersonId, said: &str, cmd: &Command) -> Table {
    let (e, w, d) = (&g.engine, &g.engine.world, &g.engine.data);
    let ctx = e.ctx();
    let now = table::of(cmd);
    let before: Vec<Thing> = w.talks.iter().rev().find(|t| t.country == actor && t.with == who && !t.closed).into_iter().flat_map(|t| t.lines.iter().flat_map(|l| &l.laid)).filter_map(|s| Thing::parse(s)).filter(|x| !now.contains(x) && table::lies(w, d, actor, x)).collect();
    let mut all = now;
    for x in before.iter().rev() { if !all.contains(x) && all.len() < 2 * files::rules(d).table { all.push(x.clone()); } }
    let mut files: Vec<E> = all.iter().filter_map(|x| if let Thing::File(e) = x { Some(*e) } else { None }).collect();
    if let Some(Thing::File(e)) = table::named(w, d, actor, said, &[]) { if !files.contains(&e) { files.push(e); } }
    let mut figures = json!({});
    let report = all.iter().map(|x| match x {
        Thing::Figure(s) => {
            let Some(card) = figure(g, actor, s) else { return Value::Null };
            figures[x.id()] = told(&card);
            let mut v = counsel::brief(&card, Content::of(d).facts.steady);
            v["what_it_is"] = json!("the explanation of a figure of the leader's state");
            v
        }
        Thing::Bill(i) => w.country(actor).politics.bills.iter().find(|b| b.id == *i).map_or(Value::Null, |b| json!({"what_it_is": "a bill of the leader's state", "title": b.title, "what_it_changes": ni_politics::pledge_text(w, d, &g.meta.lang, actor, &PledgeKind::Law { ops: b.ops.clone() })})),
        _ => table::report(w, &ctx, actor, who, x),
    }).filter(|v| !v.is_null()).collect();
    Table { report, files, figures }
}

pub fn requests(e: &Engine, actor: CountryId, who: PersonId, actions: &Value) -> Vec<String> {
    let (w, d) = (&e.world, &e.data);
    let open = |id: &str| actions.as_array().into_iter().flatten().any(|a| a["action"] == id);
    let mut v = vec!["an answer to a question, in words".to_string()];
    let things = table::offered(w, d, &w.settings.lang, actor, who);
    for (kind, text) in [("file", "to see a file of the leader's services"), ("bill", "to see a bill that is before parliament"), ("warning", "to see a warning of the leader's services"), ("figure", "to see the explanation of a figure of the leader's state, such as prices, growth, unemployment, the debt or approval")] { if things.iter().any(|x| x["kind"] == kind) { v.push(text.into()); } }
    if w.person(who).country == actor { v.push("a promise to change a law, a tax, a wage, a benefit or public spending".into()); }
    for (id, text) in [("people.deal", "money for the favour the leader wants"), ("politics.appoint", "a post in the government for this person"), ("politics.negotiate", "a concession to the person's party for its votes on a bill"), ("politics.coalition", "a place for the person's party in the government"), ("nations.treaty", "an agreement between the two states, of the kinds on the list of commitments"), ("nations.contract", "a contract for goods between the two states"), ("nations.lift_sanctions", "the lifting of sanctions"), ("nations.aid", "aid for the person's state"), ("nations.peace", "terms of peace")] { if open(id) { v.push(text.into()); } }
    v
}
