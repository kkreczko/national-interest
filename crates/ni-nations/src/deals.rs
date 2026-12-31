use crate::{blocs, diplomacy::*, power::*, view::round};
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
fn named(t: &Talks) -> Args { args! {"a" => cref(t.sides[0]), "b" => cref(t.sides[1]), "kind" => format!("#treaty.{}", kind_id(t.kind))} }
fn tell(w: &mut World, t: &Talks, e: Event) { let e = e.country(t.sides[0]).country(t.sides[1]); w.emit(if t.secret { e.secret(t.sides.to_vec()) } else { e }); }
fn ended(w: &mut World, ctx: &Ctx, t: &Talks, why: Value) { let mut args = named(t); args.insert("why".into(), why); tell(w, t, Event::new("treaty_talks_ended", rules(ctx.data).news.ended).args(args)); }
pub fn leaves(w: &World, me: CountryId, t: CountryId) -> Result<(), String> {
    match between(w, me, t) {
        None => Err("no talks on a trade treaty are under way with this country".into()),
        Some(x) if x.refused.is_some() => Err("a legislature has refused this treaty; there is nothing left to talk about".into()),
        _ => Ok(()),
    }
}
pub fn leave(w: &mut World, ctx: &Ctx, me: CountryId, t: CountryId) {
    let Some(i) = w.diplomacy.talks.iter().position(|x| x.between(me, t)) else { return };
    let x = w.diplomacy.talks.remove(i);
    ended(w, ctx, &x, json!([{"text": "why.deal.left", "who": cref(me)}]));
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let k = rules(ctx.data);
    let today = w.date;
    let mut kept = vec![];
    for mut t in std::mem::take(&mut w.diplomacy.talks) {
        let [a, b] = t.sides;
        let args = named(&t);
        if let Some((c, since)) = t.refused { if w.country(c).alive() && w.country(c).politics.government.since <= since { kept.push(t); } continue; }
        if let Some(why) = over(w, &t) {
            if !why.is_empty() { ended(w, ctx, &t, json!(format!("#{why}"))); }
            continue;
        }
        if t.assent == [true; 2] { conclude(w, a, b, t.kind, t.secret, None, "treaty_in_force"); continue; }
        if t.agreed.is_none() {
            t.done += 1.0;
            if t.done >= t.work { t.agreed = Some(today); tell(w, &t, Event::new("treaty_agreed", k.news.agreed).args(args)); }
        }
        kept.push(t);
    }
    w.diplomacy.talks = kept;
}

pub fn view(w: &World, ctx: &Ctx, v: Viewer, me: CountryId) -> Value {
    let (d, lang) = (ctx.data, &w.settings.lang);
    let r2 = |x: f64| round(x, 3);
    let kind = |k: TreatyKind| json!({"id": kind_id(k), "name": d.text(lang, &format!("treaty.{}", kind_id(k)))});
    let refused = |t: &Talks| t.refused.map(|(by, since)| json!({"by": by, "since": since}));
    let seen = |t: &&Talks| !t.secret || t.sides.iter().any(|c| v.sees(*c));
    let list = &rules(d).chapters;
    let ours: Vec<Value> = w.diplomacy.talks.iter().filter(|t| t.sides.contains(&me)).filter(seen).map(|t| {
        let mine = usize::from(t.sides[1] == me);
        let with = t.sides[1 - mine];
        let mut chapters: Vec<(f64, Value)> = list.iter().map(|k| {
            let p = d.policy(k);
            let def = &d.policies[p.i()];
            let (a, b) = (w.country(me).policy(p), w.country(with).policy(p));
            let gap = (a - b).abs() / (def.max - def.min);
            (gap, json!({"policy": k, "name": if lang == "pl" { &def.name_pl } else { &def.name_en }, "ours": r2((a - def.min) / (def.max - def.min)), "theirs": r2((b - def.min) / (def.max - def.min)), "gap": r2(gap)}))
        }).collect();
        chapters.sort_by(|a, b| b.0.total_cmp(&a.0));
        let will = (t.refused.is_none() && !t.assent[1 - mine] && !answers_himself(w, with)).then(|| { let x = willing(w, with, me, t.kind); json!({"value": r2(sum(&x)), "why": x.iter().map(|(k, y)| json!({"text": d.text(lang, k), "value": r2(*y)})).collect::<Vec<_>>()}) });
        json!({"with": with, "kind": kind(t.kind), "secret": t.secret, "since": t.since, "done": t.done, "work": t.work.ceil().max(1.0), "agreed": t.agreed, "assent": [t.assent[mine], t.assent[1 - mine]], "refused": refused(t), "apart": r2(apart(w, d, me, with)), "chapters": chapters.into_iter().map(|x| x.1).collect::<Vec<_>>(), "will": will, "trade": r2(trade_share(w, me, with))})
    }).collect();
    let world: Vec<Value> = w.diplomacy.talks.iter().filter(|t| !t.sides.contains(&me)).filter(seen).map(|t| json!({"sides": t.sides, "kind": kind(t.kind), "since": t.since, "done": t.done, "work": t.work.ceil().max(1.0), "agreed": t.agreed, "assent": t.assent, "refused": refused(t)})).collect();
    let union = blocs::union_of(w, me);
    let mut force: Vec<Value> = w.diplomacy.treaties.iter().filter(|t| covers(t.kind) && t.members.contains(&me) && (!t.secret || t.members.iter().any(|m| v.sees(*m)))).map(|t| {
        let shared = union.is_some_and(|u| u.members.iter().all(|m| t.members.contains(m)));
        let own = union.is_some_and(|u| u.name == t.name && u.kind == t.kind);
        let with: Vec<CountryId> = t.members.iter().copied().filter(|m| *m != me && (own || !union.is_some_and(|u| u.members.contains(m)))).collect();
        json!({"kind": kind(t.kind), "title": title(d, lang, t), "name": t.name, "with": with, "since": t.since, "until": t.until, "shared": shared && !own, "union": own, "trade": r2(with.iter().map(|x| trade_share(w, me, *x)).sum())})
    }).collect();
    force.sort_by(|a, b| b["trade"].as_f64().unwrap_or(0.0).total_cmp(&a["trade"].as_f64().unwrap_or(0.0)));
    json!({"talks": ours, "world": world, "force": force, "union": union.map(|u| json!({"name": u.name, "title": title(d, lang, u)}))})
}
