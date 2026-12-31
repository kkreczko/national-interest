use crate::{blocs, diplomacy::*, power::*};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Rules { pub apart: f64, pub chapters: Vec<String>, pub news: News }
#[derive(Deserialize)]
pub struct News { pub agreed: f64, pub ended: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/deals.json").expect("nations/deals.json")).expect("nations/deals.json")) }

pub fn covers(k: TreatyKind) -> bool { matches!(k, TreatyKind::FreeTrade | TreatyKind::CustomsUnion) }
pub fn between(w: &World, a: CountryId, b: CountryId) -> Option<&Talks> { w.diplomacy.talks.iter().find(|t| t.between(a, b)) }

pub fn apart(w: &World, d: &GameData, a: CountryId, b: CountryId) -> f64 {
    let list = &rules(d).chapters;
    list.iter().map(|k| { let p = d.policy(k); let def = &d.policies[p.i()]; (w.country(a).policy(p) - w.country(b).policy(p)).abs() / (def.max - def.min) }).sum::<f64>() / list.len().max(1) as f64
}
pub fn months(w: &World, d: &GameData, a: CountryId, b: CountryId) -> f64 { rules(d).apart * apart(w, d, a, b) }

pub fn open(w: &mut World, d: &GameData, a: CountryId, b: CountryId, kind: TreatyKind, secret: bool) {
    if between(w, a, b).is_some() || w.diplomacy.treaty(a, b, kind) { return; }
    let (since, work) = (w.date, months(w, d, a, b));
    w.diplomacy.talks.push(Talks { sides: [a, b], kind, secret, since, work, done: 0.0, agreed: None, bills: [None; 2], assent: [false; 2], refused: None });
}
fn over(w: &World, t: &Talks) -> Option<&'static str> {
    let [a, b] = t.sides;
    if !w.country(a).alive() || !w.country(b).alive() || w.diplomacy.treaty(a, b, t.kind) { return Some(""); }
    if at_war(w, a, b) { return Some("why.deal.war"); }
    if crate::pacts::broken(w, a, b) || w.diplomacy.silent(a, b) { return Some("why.deal.ties"); }
    if !blocs::trades_alone(w, a, b) { return Some("why.deal.union"); }
    t.sides.iter().zip([b, a]).zip(t.assent).filter(|((c, _), done)| !done && !answers_himself(w, **c)).find_map(|((c, x), _)| {
        let v = willing(w, *c, x, t.kind);
        (sum(&v) <= 0.0).then(|| v.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map_or("", |x| x.0))
    })
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let k = rules(ctx.data);
    let today = w.date;
    let mut kept = vec![];
    for mut t in std::mem::take(&mut w.diplomacy.talks) {
        let [a, b] = t.sides;
        let args = args! {"a" => cref(a), "b" => cref(b), "kind" => format!("#treaty.{}", kind_id(t.kind))};
        let tell = |w: &mut World, e: Event| { let e = e.country(a).country(b); w.emit(if t.secret { e.secret(vec![a, b]) } else { e }); };
        if let Some((c, since)) = t.refused { if w.country(c).alive() && w.country(c).politics.government.since <= since { kept.push(t); } continue; }
        if let Some(why) = over(w, &t) {
            if !why.is_empty() { let mut args = args; args.insert("why".into(), json!(format!("#{why}"))); tell(w, Event::new("treaty_talks_ended", k.news.ended).args(args)); }
            continue;
        }
        if t.assent == [true; 2] { conclude(w, a, b, t.kind, t.secret, None, "treaty_in_force"); continue; }
        if t.agreed.is_none() {
            t.done += 1.0;
            if t.done >= t.work { t.agreed = Some(today); tell(w, Event::new("treaty_agreed", k.news.agreed).args(args)); }
        }
        kept.push(t);
    }
    w.diplomacy.talks = kept;
}
