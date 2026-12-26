use crate::{fields, inbox::{self, rein_on}, levers, orders, stakes};
use ni_core::prelude::*;
use ni_nations::{Purse, pick, worth};
use std::collections::BTreeMap;

pub const PRIORITIES: [&str; 8] = ["growth", "prices", "jobs", "order", "army", "alliances", "election", "programme"];
pub const RESERVE: f64 = 20.0;
pub const MOST_OPEN: usize = 8;
const RANK: [f64; 3] = [1.0, 0.6, 0.35];
const WHIM: f64 = 0.1;

pub struct Ministers(pub Box<dyn Brain>);
impl Brain for Ministers {
    fn choose(&self, w: &World, ctx: &Ctx, actor: CountryId, options: Vec<Candidate>) -> Vec<Command> { if w.country(actor).played() { plan(w, ctx, actor, options) } else { self.0.choose(w, ctx, actor, options) } }
    fn governs(&self, c: &Country) -> bool { c.played() && (!c.politics.cabinet.left.is_empty() || FIELDS.iter().any(|f| c.politics.cabinet.rein(f.0) != Rein::Mine)) }
}

pub fn holder(w: &World, c: CountryId, field: &str) -> Option<PersonId> { ni_politics::valid(w, c, holder_of(field).and_then(|o| w.country(c).politics.holder(o))) }
pub fn skill(w: &World, data: &GameData, c: CountryId, field: &str) -> f64 { holder_of(field).map_or(0.5, |o| ni_politics::competence(w, data, c, o)) }

fn lean(p: &str, o: &Candidate, ops: &[LawOp], data: &GameData) -> f64 {
    let v = |k: &str| o.value.get(k).copied().unwrap_or(0.0);
    let issue = o.args.get("issue").and_then(Value::as_str).unwrap_or_default().trim_start_matches('#').trim_start_matches("issue.").to_string();
    let act = o.action.as_str();
    let domain = |d: &[&str]| ops.iter().any(|x| matches!(x, LawOp::SetPolicy { policy, .. } if data.find_policy(policy).is_some_and(|p| d.contains(&data.policies[p.i()].domain.as_str()) || d.contains(&policy.as_str()))));
    match p {
        "growth" => 0.6 * v("growth") + 0.3 * v("wealth") + if act == "economy.project" { 0.12 } else { 0.0 },
        "prices" => (if matches!(issue.as_str(), "prices" | "energy" | "housing") || matches!(act, "economy.set_rate" | "cabinet.pact" | "economy.reserve") { 0.25 } else { 0.0 }) + 0.2 * v("wealth") - if act == "economy.print_money" { 0.4 } else { 0.0 },
        "jobs" => (if matches!(issue.as_str(), "jobs" | "incomes") || matches!(act, "economy.rescue_firm" | "economy.crisis_shield" | "economy.project") { 0.25 } else { 0.0 }) + 0.3 * v("growth"),
        "order" => (if matches!(issue.as_str(), "crime" | "migration" | "corruption") || matches!(act, "society.calm" | "people.arrest" | "conflict.strategy" | "conflict.amnesty" | "conflict.offer" | "conflict.militia") { 0.25 } else { 0.0 }) + 0.3 * v("stability"),
        "army" => 0.5 * v("security") + 0.2 * v("power") + if domain(&["spend_military", "conscription"]) || act.starts_with("military.") || act == "economy.arms_order" { 0.15 } else { 0.0 },
        "alliances" => (if matches!(act, "nations.treaty" | "nations.bloc" | "nations.contract" | "nations.aid" | "nations.exercise" | "nations.reply" | "tech.share" | "tech.partner") { 0.25 } else { 0.0 }) + 0.4 * v("prestige"),
        "election" => 0.5 * v("survival") + if act == "politics.address" { 0.15 } else { 0.0 },
        "programme" => if o.key == "why.ai.pledge" { 0.45 } else { 0.5 * v("ideology") },
        _ => 0.0,
    }
}

const WARM: [&str; 12] = ["nations.aid", "nations.treaty", "nations.contract", "nations.lift_sanctions", "nations.arms", "nations.exercise", "economy.rescue_firm", "economy.swap_line", "tech.share", "tech.license", "tech.partner", "climate.aid"];
const COLD: [&str; 7] = ["nations.sanction", "nations.demand", "people.arrest", "economy.inspect_firm", "people.blackmail", "people.disclose", "people.cyberattack"];
pub fn warmth(action: &str) -> f64 { if WARM.contains(&action) { 1.0 } else if COLD.contains(&action) { -1.0 } else { 0.0 } }
pub fn target(data: &GameData, params: &Value) -> Option<EntityRef> {
    ["country", "person", "firm", "party"].iter().find_map(|k| { let s = params[*k].as_str()?; s.parse().ok().or_else(|| data.find_country(s).map(EntityRef::Country)) })
}

fn tilt(w: &World, ctx: &Ctx, c: CountryId, field: &str, who: Option<PersonId>, o: &mut Candidate, rng: &mut Rng) {
    let co = w.country(c);
    let b = &co.politics.cabinet;
    let ops = fields::ops_in(&o.params);
    let mut steer = 0.0;
    for (k, p) in b.priorities.iter().enumerate().take(3) { steer += RANK[k] * lean(p, o, &ops, ctx.data); }
    if steer.abs() > 1e-6 { o.value.insert("priority".into(), steer / 0.4); }
    if let (Some(x), Some(t)) = (who.map(|x| w.person(x)), target(ctx.data, &o.params)) {
        let v = warmth(&o.action) * 0.3 * (1.0 - 0.7 * x.traits.integrity) * x.opinion_of(t);
        if v.abs() > 1e-3 { o.value.insert("own_interest".into(), v / 0.4); }
    }
    o.value.insert("whim".into(), rng.normal() * WHIM * (1.0 - skill(w, ctx.data, c, field)) / 0.4);
}

pub struct Case { pub field: &'static str, pub who: Option<PersonId>, pub levers: Vec<String>, pub ask: bool }

fn best(v: &mut BTreeMap<&'static str, (f64, Candidate, String)>, f: &'static str, x: f64, o: &Candidate, lever: &str) { if v.get(f).is_none_or(|y| x > y.0) { v.insert(f, (x, o.clone(), lever.into())); } }

pub fn plan(w: &World, ctx: &Ctx, me: CountryId, options: Vec<Candidate>) -> Vec<Command> {
    let data = ctx.data;
    let co = w.country(me);
    let b = &co.politics.cabinet;
    let mut list = vec![];
    let mut cases: Vec<(String, Value, Case)> = vec![];
    let mut barred = BTreeMap::new();
    let mut rngs: BTreeMap<&'static str, Rng> = BTreeMap::new();
    for mut o in options {
        let Some(field) = fields::of(data, &o.action, &o.params) else { continue };
        if rein_on(b, field, &o.action) == Rein::Mine { continue; }
        let keys = levers::of(w, data, me, &o.action, &o.params);
        let ops = fields::ops_in(&o.params);
        if let Some(pin) = b.pins.iter().find(|p| levers::touches(&keys, &p.lever)) { best(&mut barred, field, worth(co, &o), &o, &pin.lever); continue; }
        if keys.iter().any(|k| b.shut(k, w.date)) || b.matters.iter().any(|m| m.action == o.action && same(&m.params, &o.params) && (m.state == ReferralState::Open || matches!(m.state, ReferralState::Declined | ReferralState::Lapsed) && m.closed.is_some_and(|d| w.date.months_since(d) < 12))) { continue; }
        let (stop, ask) = orders::check(co, data, &o.action, &o.params, &ops, &keys);
        if stop.is_some() { best(&mut barred, field, worth(co, &o), &o, "order"); continue; }
        let who = holder(w, me, field);
        let rng = rngs.entry(field).or_insert_with(|| ctx.rng("cabinet.whim", (me.0 as u64) << 8 | FIELDS.iter().position(|f| f.0 == field).unwrap_or(0) as u64));
        tilt(w, ctx, me, field, who, &mut o, rng);
        cases.push((o.action.clone(), o.params.clone(), Case { field, who, levers: keys, ask: ask.is_some() }));
        list.push(o);
    }
    let purse = Purse { capital: (co.politics.capital - b.reserve).max(0.0), covert: co.services.points, most: 2 };
    let mut open = b.open().count();
    let mut out = inbox::clerk(w, ctx, me);
    for (mut cmd, mut o) in pick(w, ctx, me, list, purse) {
        let Some((_, _, case)) = cases.iter().find(|x| x.0 == o.action && x.1 == o.params) else { continue };
        o.value.remove("whim");
        for k in ["priority", "own_interest"] { if let Some(v) = o.value.get_mut(k) { *v *= 0.4; } }
        let Some(p) = ctx.systems.iter().find(|s| o.action.split('.').next() == Some(s.id())).and_then(|s| s.preview(w, ctx, &cmd).ok()) else { continue };
        let mut s = stakes::judge(w, data, me, case.who, &o.action, &o.params, &p);
        if case.ask { s.why.insert(0, "order".into()); }
        let run = rein_on(b, case.field, &o.action) == Rein::Run;
        let ask = case.ask || s.sole || !run && !s.why.is_empty();
        let story = json!({"key": o.key, "args": o.args, "value": o.value, "field": case.field, "who": case.who, "cost": p.cost, "levers": case.levers});
        if ask {
            let mailed = matches!(o.action.as_str(), "nations.answer" | "nations.reply");
            if open >= MOST_OPEN && !mailed { continue; }
            open += 1;
            let go = !s.never && !case.ask && (run || !s.grave || mailed);
            out.push(Command::new(me, Source::Algorithm, "cabinet.raise", json!({"action": o.action, "params": o.params, "story": story, "why": s.why, "grave": s.grave, "go": go, "due": due(w, me, &o).0})));
        } else {
            if let Some(m) = cmd.params.as_object_mut() { m.insert("_case".into(), story); }
            out.push(cmd);
        }
    }
    for (field, (x, o, lever)) in barred {
        if x > 0.2 { if let Some(who) = holder(w, me, field) { out.push(Command::new(me, Source::Algorithm, "cabinet.object", json!({"who": who, "field": field, "weight": x, "lever": lever, "action": o.action, "key": o.key, "args": o.args, "value": o.value}))); } }
    }
    out
}

pub fn same(a: &Value, b: &Value) -> bool {
    let words = |v: &Value| -> BTreeMap<String, String> { v.as_object().into_iter().flatten().filter(|(k, v)| !k.starts_with('_') && (v.is_string() || v.is_boolean())).map(|(k, v)| (k.clone(), v.to_string())).collect() };
    words(a) == words(b) && a["ops"].is_null() == b["ops"].is_null() && (a["ops"].is_null() || a["ops"] == b["ops"]) && ["offer", "threat", "disaster", "crisis", "bill", "movement"].iter().all(|k| a[*k] == b[*k])
}

fn due(w: &World, me: CountryId, o: &Candidate) -> Date {
    let id = |k: &str| o.params[k].as_f64().map(|x| x as u32);
    let usual = w.date.plus(w.country(me).politics.cabinet.pace.clamp(2, 12));
    let end = match o.action.as_str() {
        "nations.answer" => id("threat").and_then(|n| w.diplomacy.threats.iter().find(|t| t.id == n)).map(|t| t.deadline.plus(-1)),
        "nations.reply" => id("offer").and_then(|n| w.diplomacy.offers.iter().find(|t| t.id == n)).map(|t| t.until.plus(-1)),
        _ => None,
    };
    end.unwrap_or(usual).min(usual).max(w.date)
}
