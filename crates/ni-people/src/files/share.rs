use super::{give::{self, Plan}, *};
use crate::{crew, hold};
use ni_core::prelude::*;

pub fn scope(w: &World, a: CountryId, b: CountryId) -> Option<Sharing> { w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::IntelSharing && t.members.contains(&a) && t.members.contains(&b)).map(|t| t.scope.unwrap_or(Sharing::Threats)).max() }
pub struct Item { pub file: E, pub stain: Stain, pub worth: f64 }

fn within(w: &World, k: Sharing, from: CountryId, to: CountryId, e: E, x: &Stain) -> bool {
    let third = |c: Option<E>| matches!(c, Some(E::Country(z)) if z != from && z != to);
    match (e, x.op) {
        (_, Some(i)) => { let o = &w.ops[i]; o.actor != to && o.actor != from && (k >= Sharing::Rivals || ops::target_country(w, o.target) == Some(to)) }
        (E::Person(p), None) => { let c = w.person(p).country; if c == to { third(x.with) } else if c == from { k >= Sharing::All && third(x.with) } else { k >= Sharing::Rivals } }
        _ => false,
    }
}
pub fn holds(w: &World, d: &GameData, from: CountryId, to: CountryId, k: Sharing) -> Vec<Item> {
    let mut v: Vec<Item> = all(w, d, from).into_iter().filter(|(e, _)| proof::lent(w, from, *e).is_none()).flat_map(|(e, f)| deeds(w, d, e, &f).into_iter().map(move |x| (e, x))).filter(|(e, x)| within(w, k, from, to, *e, x))
        .map(|(e, x)| Item { file: e, worth: trade::worth(w, to, e, std::slice::from_ref(&x)), stain: x }).filter(|i| i.worth > 0.0).collect();
    v.sort_by(|a, b| b.worth.total_cmp(&a.worth).then(a.file.cmp(&b.file)).then(a.stain.at.cmp(&b.stain.at)).then(a.stain.op.cmp(&b.stain.op)));
    v
}
pub fn leaky(w: &World, d: &GameData, c: CountryId) -> f64 {
    let rs = book(d);
    let out = 1.0 - w.ops.iter().filter(|o| o.actor != c && o.published.is_some_and(|p| w.date.months_since(p) < rs.leak.old[0]) && o.leak.is_some_and(|l| w.person(l.0).country == c)).map(|o| 1.0 - ops::gravity(o, rs)).product::<f64>();
    (1.0 - w.country(c).services.loyalty).max(out).clamp(0.0, 1.0)
}
pub fn terms(w: &World, d: &GameData, t: CountryId, f: CountryId, k: Sharing) -> Vec<(&'static str, f64)> {
    let most = w.diplomacy.trust(f, t);
    let gain = together(holds(w, d, f, t, k).iter().map(|i| i.worth).filter(|x| *x <= most));
    let give = together(holds(w, d, t, f, k).iter().map(|i| i.worth));
    vec![("why.share_gain", gain), ("why.share_leaks", -give * leaky(w, d, f))]
}

fn plan(to: CountryId, i: &Item) -> Plan {
    Plan { file: i.file, way: "state", to: E::Country(to), person: if let E::Person(p) = i.file { Some(p) } else { None }, deeds: vec![i.stain.clone()], insiders: vec![], required: vec![], outside: 0.0 }
}
fn deliver(w: &mut World, ctx: &Ctx, from: CountryId, to: CountryId, list: &[Item]) {
    let (d, date) = (ctx.data, w.date);
    let plans: Vec<(Plan, Vec<usize>, f64)> = list.iter().map(|i| { let p = plan(to, i); let at = p.person.and_then(|x| lay(w, from, x, &i.stain)).into_iter().collect(); (p, at, i.worth) }).collect();
    let about: Vec<PersonId> = plans.iter().filter_map(|p| p.0.person).collect();
    let op = about.first().map(|x| {
        let rs = book(d);
        let k = ops::kind(give::KIND, rs).expect("hand_over");
        let mut p = plan(to, list.iter().find(|i| i.file == E::Person(*x)).expect("a person's file"));
        p.insiders = ops::required(w, from, k).into_iter().chain(ops::agency_head(w, to, 0)).filter(|q| !about.contains(q)).collect();
        p.insiders.sort_unstable();
        p.insiders.dedup();
        let cause = w.cause(Some(from), "cause.people.files_state", args! {"who" => p.file, "to" => E::Country(to)}, true);
        let secrets = plans.iter().find(|y| y.0.person == Some(*x)).map_or(vec![], |y| y.1.clone());
        let op = give::order(w, ctx, from, &p, &secrets, cause);
        for z in w.country_ids().filter(|z| *z != from && *z != to && hold::source(w, *z, to, "service")).collect::<Vec<_>>() {
            ops::notice(w, d, op.0 as usize, z);
            crate::intel::finding(w, z, E::Country(from), "finding.people.foreign_op", args! {"actor" => E::Country(from), "target" => p.file, "kind" => format!("#op.{}", give::KIND)}, rs.ops.overheard, true, rs);
        }
        op
    });
    for (p, at, worth) in &plans {
        trade::pass(w, ctx, from, to, p, at);
        w.diplomacy.shared.push(PassedOn { date, by: from, to, file: p.file, worth: *worth, op });
    }
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let mut got: std::collections::BTreeMap<(CountryId, CountryId), (usize, E)> = Default::default();
    let mut pairs: Vec<(CountryId, CountryId)> = w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::IntelSharing).flat_map(|t| t.members.iter().flat_map(|a| t.members.iter().filter(move |b| *b != a).map(move |b| (*a, *b)))).collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (a, b) in pairs {
        if !w.country(a).alive() || !w.country(b).alive() { continue; }
        let Some(k) = scope(w, a, b) else { continue };
        let (most, teams) = (w.diplomacy.trust(a, b), crew::teams(w, ctx.data, a));
        let list: Vec<Item> = holds(w, ctx.data, a, b, k).into_iter().filter(|i| i.worth <= most).take(teams).collect();
        if !list.is_empty() { deliver(w, ctx, a, b, &list); }
        if let Some(i) = list.first().filter(|_| w.country(b).played()) { got.insert((a, b), (list.len(), i.file)); }
    }
    for ((a, b), (n, file)) in got { ops::secret_event(w, b, "people.share_month", book(ctx.data).ops.loud_uncovered, args! {"country" => E::Country(a), "n" => n, "who" => file}, &[E::Country(a), file]); }
}
pub fn view(w: &World, d: &GameData, a: CountryId, lang: &str) -> Value {
    let name = |e: E| w.name(d, e, lang);
    let mut with: Vec<CountryId> = w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::IntelSharing && t.members.contains(&a)).flat_map(|t| t.members.clone()).filter(|c| *c != a).collect();
    with.extend(w.diplomacy.shared.iter().filter_map(|s| if s.by == a { Some(s.to) } else if s.to == a { Some(s.by) } else { None }));
    with.sort_unstable();
    with.dedup();
    let row = |s: &PassedOn| json!({"date": s.date, "file": s.file, "name": name(s.file), "worth": s.worth, "out": s.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.published.is_some())});
    json!(with.into_iter().map(|b| {
        let k = scope(w, a, b);
        let treaty = w.diplomacy.treaties.iter().find(|t| t.kind == TreatyKind::IntelSharing && t.members.contains(&a) && t.members.contains(&b));
        let list = |by: CountryId| w.diplomacy.shared.iter().rev().filter(|s| s.by == by && (s.to == a || s.to == b) && s.to != by).collect::<Vec<_>>();
        let (ours, theirs) = (list(a), list(b));
        let ready = k.map_or(0, |k| holds(w, d, a, b, k).iter().filter(|i| i.worth <= w.diplomacy.trust(a, b)).count());
        let back = k.map_or(0, |k| holds(w, d, a, b, k).iter().filter(|i| i.worth > w.diplomacy.trust(a, b)).count());
        json!({
            "country": E::Country(b), "name": name(E::Country(b)), "scope": k.map(Sharing::id), "scope_name": k.map(|k| d.text(lang, &format!("sharing.{}", k.id())).to_string()), "since": treaty.map(|t| t.since), "secret": treaty.is_some_and(|t| t.secret), "many": treaty.is_some_and(|t| t.members.len() > 2), "group": treaty.and_then(|t| t.name.clone()),
            "trust": w.diplomacy.trust(a, b), "theirs_in_us": w.diplomacy.trust(b, a), "teams": [crew::teams(w, d, a), crew::teams(w, d, b)], "leaky": leaky(w, d, b), "ready": ready, "held_back": back,
            "gave": ours.len(), "got": theirs.len(), "gave_worth": ours.iter().map(|s| s.worth).sum::<f64>(), "got_worth": theirs.iter().map(|s| s.worth).sum::<f64>(),
            "last_gave": ours.iter().take(5).map(|s| row(s)).collect::<Vec<_>>(), "last_got": theirs.iter().take(5).map(|s| row(s)).collect::<Vec<_>>(),
        })
    }).collect::<Vec<_>>())
}
