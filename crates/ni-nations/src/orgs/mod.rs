pub mod agenda;
mod ai;
pub mod atom;
pub mod council;
pub mod court;
pub mod fund;
pub mod member;
pub mod mission;
pub mod sanctions;
mod view;
pub mod vote;

pub use ai::candidates;
pub use view::query;

use crate::{diplomacy::*, power::*};
use ni_core::model::orgs::*;
use ni_core::prelude::*;

pub const KINDS: [&str; 11] = ["condemn", "arms", "sanctions", "no_fly", "force", "peacekeeping", "referral", "inspections", "suspend", "expel", "lift"];
pub const IDS: [&str; 17] = ["resolution", "vote", "lobby", "veto_threat", "candidacy", "org", "dues", "regime_policy", "fund_program", "fund_comply", "bank_loan", "peacekeepers", "observers", "inspectors", "evidence", "surrender_suspect", "trade_case"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("nations.")) }

pub(crate) fn who(d: &GameData, v: &Value) -> Option<CountryId> { v.as_str().and_then(|k| d.find_country(k)) }
pub(crate) fn when(v: &Value) -> Option<Date> { let (y, m) = v.as_str()?.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok()?)) }
pub(crate) fn epoch(v: &Value, year: i32) -> &Value {
    let best = v.as_object().into_iter().flatten().filter_map(|(k, x)| Some(((k.parse::<i32>().ok()? - year).abs(), x))).min_by_key(|x| x.0);
    best.map_or(&Value::Null, |x| x.1)
}
pub(crate) fn person(w: &World, p: Option<PersonId>) -> Option<&Person> { p.and_then(|p| w.people.get(p.i())) }
pub(crate) fn leader(w: &World, c: CountryId) -> Option<PersonId> { let p = w.country(c).politics.leader(); w.people.get(p.i()).filter(|x| x.country == c && x.active()).map(|_| p) }
pub(crate) fn gdp_usd(w: &World, c: CountryId) -> f64 { usd(w.country(c), w.country(c).econ.m.gdp) }
pub(crate) fn isolate(w: &mut World, c: CountryId, x: f64) { if let Some(v) = w.orgs.isolation.get_mut(c.i()) { *v = (*v + x).clamp(0.0, 1.0); } }
pub(crate) fn standing_loss(w: &mut World, c: CountryId, x: f64) { let p = &mut w.country_mut(c).politics; p.legitimacy = (p.legitimacy - x).clamp(0.0, 1.0); }
pub(crate) fn members(w: &World, body: &str) -> Vec<CountryId> { w.country_ids().filter(|c| w.orgs.member(body, *c)).collect() }
pub(crate) fn fresh(w: &mut World) -> u32 { w.orgs.next += 1; w.orgs.next }
pub(crate) fn head_trait(w: &World, body: &str, f: impl Fn(&Traits) -> f64) -> f64 { person(w, w.orgs.bodies.get(body).and_then(|b| b.head)).map_or(0.6, |p| f(&p.traits)) }
pub(crate) fn head_skill(w: &World, body: &str, s: Skill) -> f64 { person(w, w.orgs.bodies.get(body).and_then(|b| b.head)).map_or(0.6, |p| p.skill(s)) }

pub fn bound(w: &World, by: CountryId, on: CountryId) -> usize {
    let live = causes_on(w, on);
    if live.is_empty() { return 0; }
    let k = &w.country(on).iso3;
    w.country(by).measures.iter().filter(|m| live.contains(&m.cause) && matches!(&m.op, LawOp::Embargo { country, on: true, .. } if country == k)).count()
}
pub fn causes_on(w: &World, on: CountryId) -> Vec<CauseId> { w.orgs.regimes.iter().filter(|r| r.target == on && r.ended.is_none()).map(|r| r.cause).collect() }
pub fn war_price(w: &World, on: CountryId) -> f64 { if w.orgs.mandated(on, "force", w.date).is_some() { 0.6 } else { 1.0 } }
pub fn judge_war(w: &mut World, me: CountryId, on: CountryId) {
    if let Some(m) = w.orgs.mandated(on, "force", w.date).cloned() {
        for x in w.country_ids().collect::<Vec<_>>() { if x != me && x != on { let s = w.diplomacy.score(x, on); shift(w, me, x, 4.0 + 0.3 * s.max(0.0), 0.5); } }
        for b in m.backers { if b != on { shift(w, me, b, 3.0, 0.5); } }
        w.emit(Event::new("war_mandated", 70.0).country(me).country(on).cause(m.cause).args(args! {"from" => cref(me), "to" => cref(on)}));
    } else {
        let guarded = w.orgs.missions.iter().any(|m| m.host == on && m.ended.is_none());
        isolate(w, me, if guarded { 0.2 } else { 0.1 });
    }
}
pub fn own_sanctions(w: &World, by: CountryId, on: CountryId) -> usize { embargoed(w, by, on) - bound(w, by, on) }
pub fn is_bound(w: &World, m: &Measure) -> bool { matches!(m.op, LawOp::Embargo { .. }) && w.orgs.regimes.iter().any(|r| r.ended.is_none() && r.cause == m.cause) }
pub fn standing_reason(w: &World, c: CountryId, with: CountryId) -> f64 { -0.35 * w.orgs.isolated(with) * if w.orgs.isolated(c) > 0.4 { 0.2 } else { 1.0 } }

pub fn init(w: &mut World, ctx: &Ctx) {
    let raw = ctx.data.extra("nations/orgs.json").unwrap_or_default();
    let d = ctx.data;
    let n = w.countries.len();
    let (now, year) = (w.date, w.date.year());
    let o = &mut w.orgs;
    o.isolation = vec![0.0; n];
    o.vetoes = vec![0; n];
    o.arrears = vec![0.0; n];
    o.withheld = vec![false; n];
    o.safeguards = vec![Safeguard { since: now, ..Default::default() }; n];
    o.treasury = 900.0;
    for b in BODIES {
        let mut standing = vec![Standing::Out; n];
        for (k, v) in raw["bodies"][b]["members"].as_object().into_iter().flatten() {
            let Some(c) = d.find_country(k) else { continue };
            let left = when(&raw["bodies"][b]["left"][k]);
            if when(v).is_some_and(|x| x <= now) && left.is_none_or(|x| x > now) { standing[c.i()] = Standing::Member; }
        }
        o.bodies.insert(b.into(), Body { standing, head: None, head_since: now });
    }
    o.accepted = raw["bodies"]["court"]["accepts"].as_object().into_iter().flatten().filter(|(_, v)| when(v).is_some_and(|x| x <= now)).filter_map(|(k, _)| d.find_country(k)).collect();
    o.closed_polls = w.countries.iter().map(|c| !c.politics.regime.democratic()).collect();
    o.permanent = raw["permanent"].as_array().into_iter().flatten().filter_map(|k| who(d, k)).collect();
    let group = |c: &str| raw["groups"].as_object().into_iter().flatten().find(|(_, v)| v.as_array().is_some_and(|v| v.iter().any(|x| x == c))).map(|x| x.0.clone()).unwrap_or_default();
    for (until, list) in epoch(&raw["council"], year).as_object().into_iter().flatten() {
        let Ok(y) = until.parse::<i32>() else { continue };
        for k in list.as_array().into_iter().flatten() { if let Some(c) = who(d, k) {
            o.seats.push(Seat { country: c, group: group(k.as_str().unwrap_or_default()), from: Date::new(y - 1, 1), until: Date::new(y, 12) });
            o.served.insert(c, Date::new(y, 12));
        } }
    }
    fund::weigh(w);
    let cause = w.cause(None, "cause.history", args! {}, false);
    for x in epoch(&raw["regimes"], year).as_array().into_iter().flatten() {
        let (Some(t), Some(since)) = (who(d, &x["target"]), when(&x["since"])) else { continue };
        let c = w.cause(None, "cause.un_sanctions", args! {"to" => cref(t)}, false);
        sanctions::open(w, ctx, t, x["scope"].as_str().unwrap_or("arms"), since, &[], c, true);
        isolate(w, t, if sanctions::breadth(x["scope"].as_str().unwrap_or("arms")) >= 6 { 0.5 } else { 0.2 });
    }
    for x in epoch(&raw["missions"], year).as_array().into_iter().flatten() {
        let (Some(h), Some(since)) = (who(d, &x["host"]), when(&x["since"])) else { continue };
        let from: Vec<CountryId> = x["from"].as_array().into_iter().flatten().filter_map(|k| who(d, k)).filter(|c| *c != h).collect();
        let troops = x["troops"].as_f64().unwrap_or(0.0);
        let id = fresh(w);
        let share = troops / from.len().max(1) as f64;
        w.orgs.missions.push(Mission { id, host: h, since, review: now.plus(12), wanted: troops, troops: from.into_iter().map(|c| (c, share)).collect(), cause: Some(cause), ..Default::default() });
    }
    for x in epoch(&raw["cases"], year).as_array().into_iter().flatten() {
        let (Some(c), Some(since)) = (who(d, &x["country"]), when(&x["since"])) else { continue };
        if since > now { continue; }
        let id = fresh(w);
        let evidence = x["evidence"].as_f64().unwrap_or(0.0);
        let indicted = when(&x["indicted"]).filter(|x| *x <= now);
        w.orgs.dossiers.push(Dossier { id, country: c, victim: who(d, &x["victim"]), since, stage: if indicted.is_some() { Trial::Indicted } else if evidence > court::INQUIRY { Trial::Inquiry } else { Trial::Watch }, evidence, limit: evidence, referred: x["referred"] == true, indicted, facts: vec![("why.court.past".into(), evidence)], cause: Some(cause), ..Default::default() });
        if indicted.is_some() { isolate(w, c, 0.2); }
    }
    for (k, x) in epoch(&raw["atom"], year).as_object().into_iter().flatten() { if let Some(c) = d.find_country(k) {
        w.orgs.safeguards[c.i()] = Safeguard { access: match x[0].as_str() { Some("full") => Entry::Full, Some("limited") => Entry::Limited, _ => Entry::Barred }, doubt: x[1].as_f64().unwrap_or(0.0), reported: None, since: now };
    } }
    w.orgs.ready = true;
    agenda::refresh(w, ctx);
}

pub fn month(w: &mut World, ctx: &Ctx) {
    if !w.orgs.ready { init(w, ctx); }
    member::heads(w);
    court::month(w, ctx);
    atom::month(w, ctx);
    agenda::refresh(w, ctx);
    council::month(w, ctx);
    sanctions::month(w, ctx);
    mission::month(w, ctx);
    fund::month(w, ctx);
    member::month(w, ctx);
    agenda::refresh(w, ctx);
}

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let num = |min, max, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let id = || num(0.0, 1e9, "id");
    let f = "foreign";
    vec![
        action("nations.resolution", f, false, vec![param("country", ParamKind::Country), param("kind", choice(&KINDS)), optional("scope", choice(&["technology", "energy", "finance", "everything"])), optional("forum", choice(&["council", "assembly"]))]),
        action("nations.vote", f, false, vec![param("draft", id()), param("vote", choice(&["yes", "no", "abstain"]))]),
        action("nations.lobby", f, false, vec![param("draft", id()), param("country", ParamKind::Country), param("side", choice(&["for", "against"])), param("means", choice(&["persuade", "promise", "aid", "pressure"])), optional("share", num(0.0001, 0.005, "gdp"))]),
        action("nations.veto_threat", f, false, vec![param("draft", id())]),
        action("nations.candidacy", f, false, vec![]),
        action("nations.org", f, false, vec![param("body", choice(&BODIES)), param("step", choice(&["join", "leave"]))]),
        action("nations.dues", f, false, vec![param("step", choice(&["pay", "withhold"]))]),
        action("nations.regime_policy", f, false, vec![param("regime", id()), param("step", choice(&["enforce", "evade"]))]),
        action("nations.fund_program", f, false, vec![param("share", num(0.005, 0.15, "gdp"))]),
        action("nations.fund_comply", f, false, vec![param("condition", choice(&fund::CONDITIONS))]),
        action("nations.bank_loan", f, false, vec![param("sector", choice(&fund::SECTORS)), param("share", num(0.002, 0.04, "gdp"))]),
        action("nations.peacekeepers", f, false, vec![param("mission", id()), param("troops", num(0.0, 20_000.0, "people"))]),
        action("nations.observers", f, false, vec![param("step", choice(&["invite", "refuse"]))]),
        action("nations.inspectors", f, false, vec![param("access", choice(&["full", "limited", "expel"]))]),
        action("nations.evidence", f, true, vec![param("country", ParamKind::Country)]),
        action("nations.surrender_suspect", f, false, vec![param("person", ParamKind::Entity { kinds: vec!["person".into()] })]),
        action("nations.trade_case", f, false, vec![param("country", ParamKind::Country)]),
    ]
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    match cmd.action.trim_start_matches("nations.") {
        "resolution" | "vote" | "lobby" | "veto_threat" | "candidacy" => council::preview(w, ctx, cmd),
        "regime_policy" => sanctions::preview(w, cmd),
        "fund_program" | "fund_comply" | "bank_loan" => fund::preview(w, ctx, cmd),
        "peacekeepers" => mission::preview(w, cmd),
        "inspectors" => atom::preview(w, cmd),
        "evidence" | "surrender_suspect" => court::preview(w, ctx, cmd),
        _ => member::preview(w, ctx, cmd),
    }
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    preview(w, ctx, cmd)?;
    match cmd.action.trim_start_matches("nations.") {
        "resolution" | "vote" | "lobby" | "veto_threat" | "candidacy" => council::apply(w, ctx, cmd),
        "regime_policy" => sanctions::apply(w, ctx, cmd),
        "fund_program" | "fund_comply" | "bank_loan" => fund::apply(w, ctx, cmd),
        "peacekeepers" => mission::apply(w, cmd),
        "inspectors" => atom::apply(w, cmd),
        "evidence" | "surrender_suspect" => court::apply(w, ctx, cmd),
        _ => member::apply(w, ctx, cmd),
    }
}
pub(crate) fn done(key: &str, cause: CauseId, a: Args) -> Result<Outcome, String> { Ok(Outcome { args: a, ..Outcome::ok(key, cause) }) }
