use crate::{power::*, rules::rules, target::{Aim, Target}};
use ni_core::prelude::*;

pub fn powers(w: &World, d: &GameData) -> Value {
    let list: Vec<Value> = all(d).iter().map(|p| json!({"id": format!("god.{}", p.id), "group": p.group, "scope": p.scope.id(), "brush": matches!(p.scope, Scope::Regions | Scope::States), "fields": p.fields.iter().map(field).collect::<Vec<_>>()})).collect();
    json!({"groups": GROUPS, "powers": list, "blocs": ni_nations::god::blocs(w), "techs": ni_tech::stat(d).breaks.iter().map(|b| b.id.clone()).collect::<Vec<_>>()})
}
fn field(f: &Field) -> Value {
    let mut v = json!({"id": f.id, "optional": f.optional, "value": f.given});
    let more = match &f.kind {
        Kind::Number { min, max, unit } => json!({"type": "number", "min": min, "max": max, "unit": unit}),
        Kind::Choice(o) => json!({"type": "choice", "options": o}),
        k => json!({"type": match k { Kind::Good => "good", Kind::Tech => "tech", Kind::Place => "place", Kind::State => "country", Kind::Person => "person", Kind::Policy => "policy", Kind::Bloc => "bloc", Kind::Flag => "flag", _ => "text" }}),
    };
    if let (Some(a), Value::Object(b)) = (v.as_object_mut(), more) { a.extend(b); }
    v
}
pub fn aim(w: &World, a: &Aim) -> Value {
    let people: f64 = a.regions.iter().map(|r| w.region(*r).pop.total()).sum();
    json!({"regions": a.regions.iter().map(|r| r.0).collect::<Vec<_>>(), "states": a.states.iter().map(|c| c.0).collect::<Vec<_>>(), "subject": a.subject, "people": (people * 1000.0).round()})
}
fn deed(w: &World, ctx: &Ctx, x: &Deed) -> Value {
    let active = x.ended.is_none() && (w.god.spells.iter().any(|s| s.deed == x.id) || x.until.is_some_and(|u| u > w.date) && x.power == "god.border");
    let party = x.params["party"].as_str().and_then(|p| p.parse::<u8>().ok()).zip(x.states.first()).filter(|(i, c)| usize::from(*i) < w.country(**c).politics.parties.len()).map(|(i, c)| EntityRef::Party(*c, i));
    json!({"party": party.map(|e| json!({"id": e, "pl": w.name(ctx.data, e, "pl"), "en": w.name(ctx.data, e, "en")})), "id": x.id, "date": x.date, "power": x.power, "group": find(ctx.data, &x.power).map(|p| p.group), "params": x.params, "regions": x.regions.iter().map(|r| r.0).collect::<Vec<_>>(), "states": x.states.iter().map(|c| c.0).collect::<Vec<_>>(), "subject": x.subject, "who": x.subject.map(|e| json!({"pl": w.name(ctx.data, e, "pl"), "en": w.name(ctx.data, e, "en")})), "until": x.until, "ended": x.ended, "active": active && w.god.spells.iter().any(|s| s.deed == x.id), "cause": x.cause, "out": x.out})
}
pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    if !matches!(method, "powers" | "log" | "aim") { return None; }
    if !v.omniscient { return Some(Err("only an observer or an editor may look here".into())); }
    Some(match method {
        "powers" => Ok(powers(w, ctx.data)),
        "log" => { let n = p["limit"].as_u64().unwrap_or(rules(ctx.data).log.shown) as usize; Ok(json!({"deeds": w.god.list.iter().rev().take(n).map(|x| deed(w, ctx, x)).collect::<Vec<_>>(), "active": w.god.spells.len()})) }
        _ => Target::read(&p["target"]).and_then(|t| t.aim(w, ctx.data)).map(|a| aim(w, &a)),
    })
}
