use crate::{fields, inbox::{self, mailed, rein_on}, levers, orders, rules::{Rules, rules}, stakes};
use ni_core::prelude::*;
use ni_nations::{Purse, pick, worth};
use std::collections::BTreeMap;

pub const PRIORITIES: [&str; 8] = ["growth", "prices", "jobs", "order", "army", "alliances", "election", "programme"];
pub const RATE_LEVER: &str = "rate";

pub struct Ministers(pub Box<dyn Brain>);
impl Brain for Ministers {
    fn choose(&self, w: &World, ctx: &Ctx, actor: CountryId, options: Vec<Candidate>) -> Vec<Command> { if w.country(actor).played() { plan(w, ctx, actor, options) } else { self.0.choose(w, ctx, actor, options) } }
    fn governs(&self, c: &Country) -> bool { c.played() && (!c.politics.cabinet.left.is_empty() || FIELDS.iter().any(|f| c.politics.cabinet.rein(f.0) != Rein::Mine)) }
}

pub fn holder(w: &World, c: CountryId, field: &str) -> Option<PersonId> { ni_politics::valid(w, c, holder_of(field).and_then(|o| w.country(c).politics.holder(o))) }
pub fn skill(w: &World, data: &GameData, c: CountryId, field: &str) -> f64 { let rule = rules(data); holder_of(field).map_or(rule.steer.no_office, |o| ni_politics::competence(w, data, c, o)) }

fn lean(p: &str, o: &Candidate, ops: &[LawOp], data: &GameData) -> f64 {
    let rule = rules(data);
    let v = |k: &str| o.value.get(k).copied().unwrap_or(0.0);
    let issue = o.args.get("issue").and_then(Value::as_str).unwrap_or_default().trim_start_matches('#').trim_start_matches("issue.").to_string();
    let act = o.action.as_str();
    let domain = |d: &[&str]| ops.iter().any(|x| matches!(x, LawOp::SetPolicy { policy, .. } if data.find_policy(policy).is_some_and(|p| d.contains(&data.policies[p.i()].domain.as_str()) || d.contains(&policy.as_str()))));
    match p {
        "growth" => rule.steer.growth[0] * v("growth") + rule.steer.growth[1] * v("wealth") + if act == "economy.project" { rule.steer.growth[2] } else { 0.0 },
        "prices" => (if matches!(issue.as_str(), "prices" | "energy" | "housing") || matches!(act, "economy.set_rate" | "cabinet.pact" | "economy.reserve") { rule.steer.prices[0] } else { 0.0 }) + rule.steer.prices[1] * v("wealth") - if act == "economy.print_money" { rule.steer.prices[2] } else { 0.0 },
        "jobs" => (if matches!(issue.as_str(), "jobs" | "incomes") || matches!(act, "economy.rescue_firm" | "economy.crisis_shield" | "economy.project") { rule.steer.jobs[0] } else { 0.0 }) + rule.steer.jobs[1] * v("growth"),
        "order" => (if matches!(issue.as_str(), "crime" | "migration" | "corruption") || matches!(act, "society.calm" | "people.arrest" | "conflict.strategy" | "conflict.amnesty" | "conflict.offer" | "conflict.militia") { rule.steer.order[0] } else { 0.0 }) + rule.steer.order[1] * v("stability"),
        "army" => rule.steer.army[0] * v("security") + rule.steer.army[1] * v("power") + if domain(&["spend_military", "conscription"]) || act.starts_with("military.") || act == "economy.arms_order" || act == "economy.force_plan" { rule.steer.army[2] } else { 0.0 },
        "alliances" => (if matches!(act, "nations.treaty" | "nations.bloc" | "nations.contract" | "nations.aid" | "nations.exercise" | "nations.reply" | "tech.share" | "tech.partner") { rule.steer.alliances[0] } else { 0.0 }) + rule.steer.alliances[1] * v("prestige"),
        "election" => rule.steer.election[0] * v("survival") + if act == "politics.address" { rule.steer.election[1] } else { 0.0 },
        "programme" => if o.key == "why.ai.pledge" { rule.steer.programme[0] } else { rule.steer.programme[1] * v("ideology") },
        _ => 0.0,
    }
}

const WARM: [&str; 12] = ["nations.aid", "nations.treaty", "nations.contract", "nations.lift_sanctions", "nations.arms", "nations.exercise", "economy.rescue_firm", "economy.swap_line", "tech.share", "tech.license", "tech.partner", "climate.aid"];
const COLD: [&str; 7] = ["nations.sanction", "nations.demand", "people.arrest", "economy.inspect_firm", "people.blackmail", "people.disclose", "people.cyberattack"];
pub fn warmth(action: &str) -> f64 { if WARM.contains(&action) { 1.0 } else if COLD.contains(&action) { -1.0 } else { 0.0 } }
pub fn target(data: &GameData, params: &Value) -> Option<EntityRef> {
    ["country", "person", "firm", "party"].iter().find_map(|k| { let s = params[*k].as_str()?; s.parse().ok().or_else(|| data.find_country(s).map(EntityRef::Country)) })
}

fn tilt(w: &World, ctx: &Ctx, c: CountryId, who: Option<PersonId>, o: &mut Candidate) {
    let rule = rules(ctx.data);
    let co = w.country(c);
    let b = &co.politics.cabinet;
    let ops = fields::ops_in(&o.params);
    let mut steer = 0.0;
    for (k, p) in b.priorities.iter().enumerate().take(rule.steer.rank.len()) { steer += rule.steer.rank[k] * lean(p, o, &ops, ctx.data); }
    if steer.abs() > 1e-6 { o.value.insert("priority".into(), steer / rule.steer.scale); }
    if let (Some(x), Some(t)) = (who.map(|x| w.person(x)), target(ctx.data, &o.params)) {
        let v = warmth(&o.action) * rule.steer.bias * (1.0 - rule.steer.bias_honest * x.traits.integrity) * x.opinion_of(t);
        if v.abs() > 1e-3 { o.value.insert("own_interest".into(), v / rule.steer.scale); }
    }
}

pub fn overlook(rule: &Rules, field: &str, skill: f64, value: &mut BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let own = rule.steer.own.get(field);
    value.iter_mut().filter(|(k, _)| !own.is_some_and(|o| o.contains(k))).map(|(k, v)| { let missed = *v * (1.0 - skill); *v -= missed; (k.clone(), missed) }).filter(|x| x.1 != 0.0).collect()
}

pub struct Case { pub field: &'static str, pub who: Option<PersonId>, pub levers: Vec<String>, pub ask: bool, pub missed: BTreeMap<String, f64> }
type Barred = BTreeMap<&'static str, (f64, Candidate, String)>;
pub struct Desk { list: Vec<Candidate>, cases: Vec<(String, Value, Case)>, barred: Barred }
impl Desk {
    pub fn case(&self, o: &Candidate) -> Option<&Case> { self.cases.iter().find(|x| x.0 == o.action && x.1 == o.params).map(|x| &x.2) }
    pub fn free_of(&self, o: &Candidate, lever: &str) -> bool { self.case(o).is_some_and(|c| c.levers.iter().all(|l| l != lever)) }
    pub fn open(&self, field: &str) -> impl Iterator<Item = &Candidate> { self.list.iter().zip(&self.cases).filter(move |x| x.1.2.field == field).map(|x| x.0) }
}

fn best(v: &mut Barred, f: &'static str, x: f64, o: &Candidate, lever: &str) { if v.get(f).is_none_or(|y| x > y.0) { v.insert(f, (x, o.clone(), lever.into())); } }

pub fn desk(w: &World, ctx: &Ctx, me: CountryId, options: Vec<Candidate>) -> Desk {
    let rule = rules(ctx.data);
    let data = ctx.data;
    let co = w.country(me);
    let b = &co.politics.cabinet;
    let mut list = vec![];
    let mut cases: Vec<(String, Value, Case)> = vec![];
    let mut barred = BTreeMap::new();
    let asked = inbox::asked(w, ctx, me);
    for mut o in options {
        if asked.iter().any(|x| x.0 == o.action && same(&x.1, &o.params)) { continue; }
        let Some(field) = fields::of(data, &o.action, &o.params) else { continue };
        if rein_on(b, field, &o.action) == Rein::Mine { continue; }
        let missed = overlook(rule, field, skill(w, data, me, field), &mut o.value);
        let keys = levers::of(w, data, me, &o.action, &o.params);
        let ops = fields::ops_in(&o.params);
        if let Some(pin) = b.pins.iter().find(|p| levers::touches(&keys, &p.lever)) { best(&mut barred, field, worth(co, &o), &o, &pin.lever); continue; }
        if keys.iter().any(|k| b.shut(k, w.date)) || b.matters.iter().any(|m| m.action == o.action && same(&m.params, &o.params) && (m.state == ReferralState::Open || matches!(m.state, ReferralState::Declined | ReferralState::Lapsed) && m.closed.is_some_and(|d| w.date.months_since(d) < rule.steer.again))) { continue; }
        let (stop, ask) = orders::check(co, data, &o.action, &o.params, &ops, &keys);
        if stop.is_some() { best(&mut barred, field, worth(co, &o), &o, "order"); continue; }
        let who = holder(w, me, field);
        tilt(w, ctx, me, who, &mut o);
        cases.push((o.action.clone(), o.params.clone(), Case { field, who, levers: keys, ask: ask.is_some(), missed }));
        list.push(o);
    }
    Desk { list, cases, barred }
}

pub fn choose(w: &World, ctx: &Ctx, me: CountryId, desk: &Desk, fits: impl Fn(&Candidate, &Case) -> bool) -> Vec<(Command, Candidate)> {
    let rule = rules(ctx.data);
    let co = w.country(me);
    let purse = Purse { capital: (co.politics.capital - co.politics.cabinet.reserve).max(0.0), covert: co.services.points, most: rule.steer.most_moves };
    let voted = w.minds.rate(me, w.date).is_some();
    let list = desk.list.iter().zip(&desk.cases).filter(|x| fits(x.0, &x.1.2) && !w.minds.took(me, x.1.2.field) && !(voted && x.1.2.levers.iter().any(|l| l == RATE_LEVER))).map(|x| x.0.clone()).collect();
    pick(w, ctx, me, list, purse)
}

pub fn send(w: &World, ctx: &Ctx, me: CountryId, case: &Case, mut cmd: Command, mut o: Candidate, open: &mut usize) -> Option<Command> {
    let rule = rules(ctx.data);
    let b = &w.country(me).politics.cabinet;
    for k in ["priority", "own_interest"] { if let Some(v) = o.value.get_mut(k) { *v *= rule.steer.scale; } }
    let p = ctx.systems.iter().find(|s| o.action.split('.').next() == Some(s.id())).and_then(|s| s.preview(w, ctx, &cmd).ok())?;
    let mut s = stakes::judge(w, ctx.data, me, case.who, &o.action, &o.params, &p);
    if case.ask { s.why.insert(0, "order".into()); }
    let run = rein_on(b, case.field, &o.action) == Rein::Run;
    let post = mailed(&o.action);
    let ask = case.ask || s.sole || !run && (b.council && !post || !s.why.is_empty());
    let mut story = json!({"key": o.key, "args": o.args, "value": o.value, "field": case.field, "who": case.who, "cost": p.cost, "levers": case.levers, "missed": case.missed});
    if ask {
        if *open >= if b.council { rule.steer.most_moves } else { rule.steer.most_open } && !post { return None; }
        *open += 1;
        let go = !s.never && !case.ask && (run || !s.grave || post);
        return Some(Command::new(me, cmd.source, "cabinet.raise", json!({"action": o.action, "params": cmd.params, "story": story, "why": s.why, "grave": s.grave, "go": go, "due": due(rule, w, me, &o).0})));
    }
    if cmd.source == Source::Llm { story["by"] = json!("model"); }
    if let Some(m) = cmd.params.as_object_mut() { m.insert("_case".into(), story); }
    Some(cmd)
}

pub fn plan(w: &World, ctx: &Ctx, me: CountryId, options: Vec<Candidate>) -> Vec<Command> {
    let rule = rules(ctx.data);
    let desk = desk(w, ctx, me, options);
    let b = &w.country(me).politics.cabinet;
    let mut open: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = inbox::clerk(w, ctx, me);
    for (cmd, o) in choose(w, ctx, me, &desk, |o, case| !b.council || mailed(&o.action) || b.rein(case.field) == Rein::Run) {
        let Some(case) = desk.case(&o) else { continue };
        let full = open.entry(if b.council { case.field } else { "" }).or_insert_with(|| waiting(b, case.field));
        out.extend(send(w, ctx, me, case, cmd, o, full));
    }
    for (field, (x, o, lever)) in desk.barred {
        if x > rule.steer.object { if let Some(who) = holder(w, me, field) { out.push(Command::new(me, Source::Algorithm, "cabinet.object", json!({"who": who, "field": field, "weight": x, "lever": lever, "action": o.action, "key": o.key, "args": o.args, "value": o.value}))); } }
    }
    out
}

pub fn waiting(b: &Cabinet, field: &str) -> usize { b.open().filter(|m| !b.council || m.field == field && m.kind == "option" && !mailed(&m.action)).count() }

pub fn council(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Command> {
    let rule = rules(ctx.data);
    let co = w.country(me);
    let b = &co.politics.cabinet;
    let desk = desk(w, ctx, me, ctx.systems.iter().flat_map(|s| s.candidates(w, ctx, me)).collect());
    let mut out = vec![];
    for (field, _) in FIELDS {
        let mut open = waiting(b, field);
        if b.rein(field) != Rein::Ask || open >= rule.steer.most_moves { continue; }
        let list = desk.open(field).filter(|o| !mailed(&o.action)).cloned().collect();
        let purse = Purse { capital: co.politics.capital, covert: co.services.points, most: rule.steer.most_moves };
        for (cmd, o) in pick(w, ctx, me, list, purse) { if let Some(case) = desk.case(&o) { out.extend(send(w, ctx, me, case, cmd, o, &mut open)); } }
    }
    out
}

pub fn same(a: &Value, b: &Value) -> bool {
    let words = |v: &Value| -> BTreeMap<String, String> { v.as_object().into_iter().flatten().filter(|(k, v)| !k.starts_with('_') && (v.is_string() || v.is_boolean())).map(|(k, v)| (k.clone(), v.to_string())).collect() };
    words(a) == words(b) && a["ops"].is_null() == b["ops"].is_null() && (a["ops"].is_null() || a["ops"] == b["ops"]) && ["offer", "threat", "disaster", "crisis", "bill", "movement"].iter().all(|k| a[*k] == b[*k])
}

fn due(rule: &Rules, w: &World, me: CountryId, o: &Candidate) -> Date {
    let id = |k: &str| o.params[k].as_f64().map(|x| x as u32);
    let usual = w.date.plus(w.country(me).politics.cabinet.pace.clamp(rule.desk.answer[0], rule.desk.answer[1]));
    let end = match o.action.as_str() {
        "nations.answer" => id("threat").and_then(|n| w.diplomacy.threats.iter().find(|t| t.id == n)).map(|t| t.deadline.plus(-1)),
        "nations.reply" => id("offer").and_then(|n| w.diplomacy.offers.iter().find(|t| t.id == n)).map(|t| t.until.plus(-1)),
        _ => None,
    };
    end.unwrap_or(usual).min(usual).max(w.date)
}
