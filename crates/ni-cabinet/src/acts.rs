use crate::{fields, inbox, levers, orders, rules::{Rules, rules}, steer::{self, holder}};
use ni_core::{calls::{CLASSES, class_field}, prelude::*};

fn classes() -> impl Iterator<Item = &'static str> { CLASSES.iter().filter(|c| !c.1.is_empty()).map(|c| c.0) }

fn ids(v: impl Iterator<Item = &'static str>) -> ParamKind { ParamKind::Choice { options: v.map(String::from).collect() } }
fn field_param() -> ParamDef { param("field", ids(FIELDS.iter().map(|f| f.0))) }

pub fn defs() -> Vec<ActionDef> {
    let act = |id: &str, p: Vec<ParamDef>| action(&format!("cabinet.{id}"), "power", false, p);
    let num = ParamKind::number;
    let ranks = || ids(steer::PRIORITIES.iter().copied());
    vec![
        act("field", vec![field_param(), param("rein", ids(Rein::ALL.iter().map(|r| r.id())))]),
        act("all", vec![param("rein", ids(["mine", "ask", "run", "usual"].into_iter()))]),
        act("release", vec![param("lever", ParamKind::Text)]),
        act("priorities", vec![optional("first", ranks()), optional("second", ranks()), optional("third", ranks())]),
        act("instruct", vec![param("order", ids(orders::PRESETS.iter().map(|p| p.id))), optional("value", num("share"))]),
        act("limit", vec![param("lever", ParamKind::Text), param("bound", ids(Bound::ALL.iter().map(|b| b.id()))), optional("value", num("number"))]),
        act("lift", vec![param("id", ParamKind::index("id"))]),
        act("answer", vec![param("matter", ParamKind::index("id")), param("accept", ParamKind::Bool), optional("figure", num("number"))]),
        act("council", vec![param("on", ParamKind::Bool)]),
        act("decide", vec![param("call", ParamKind::Text), param("reply", ParamKind::Text)]),
        act("leave", vec![param("class", ids(classes())), param("on", ParamKind::Bool)]),
        act("interrupt", vec![param("class", ids(CLASSES.iter().map(|c| c.0))), param("level", ids(["usual"].into_iter().chain(Press::ALL.iter().map(|p| p.id()))))]),
        act("reserve", vec![param("value", num("points"))]),
        act("pact", vec![]),
        act("study", vec![field_param()]),
        act("pace", vec![param("months", num("months"))]),
        act("raise", vec![param("action", ParamKind::Text), param("due", num("months"))]),
        act("hold", vec![param("action", ParamKind::Text)]),
        act("object", vec![param("action", ParamKind::Text), param("lever", ParamKind::Text), param("weight", num("number"))]),
    ]
}

fn matter<'a>(w: &'a World, cmd: &Command) -> Result<&'a Referral, String> {
    let id = cmd.num("matter")? as u32;
    w.country(cmd.actor).politics.cabinet.open().find(|m| m.id == id).ok_or("this matter is already closed".into())
}
fn meant(ctx: &Ctx, cmd: &Command, m: &Referral) -> Result<Value, String> { match cmd.num("figure") { Ok(x) => crate::figure::with(ctx, &m.action, &m.params, x), Err(_) => Ok(m.params.clone()) } }
pub fn council(w: &mut World, ctx: &Ctx, c: CountryId) { if w.country(c).politics.cabinet.council { for x in steer::council(w, ctx, c) { let _ = apply(w, ctx, &x); } } }
fn rein(cmd: &Command) -> Result<Rein, String> { Rein::parse(cmd.str("rein")?).ok_or("unknown setting".into()) }
fn system<'a>(ctx: &'a Ctx, action: &str) -> Result<&'a dyn System, String> { ctx.systems.iter().find(|s| action.split('.').next() == Some(s.id())).map(|s| s.as_ref()).ok_or(format!("unknown action {action}")) }
fn ranked(cmd: &Command) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = vec![];
    for k in ["first", "second", "third"] {
        let Ok(s) = cmd.str(k) else { continue };
        if !steer::PRIORITIES.contains(&s) { return Err(format!("unknown priority {s}")); }
        if !v.iter().any(|x| x == s) { v.push(s.into()); }
    }
    Ok(v)
}
fn standing(w: &World, data: &GameData, cmd: &Command) -> Result<StandingOrder, String> {
    let made = |preset: &str, lever: &str, bound: Bound, value: f64| StandingOrder { id: 0, preset: preset.into(), lever: lever.into(), bound, value, since: w.date };
    if cmd.action == "cabinet.instruct" {
        let k = cmd.str("order")?;
        let p = orders::PRESETS.iter().find(|p| p.id == k).ok_or(format!("unknown instruction {k}"))?;
        return Ok(made(p.id, p.lever, p.bound, cmd.opt_num("value", orders::level(rules(data), p.id))));
    }
    let lever = cmd.str("lever")?;
    let bound = Bound::parse(cmd.str("bound")?).ok_or("unknown kind of limit")?;
    let known = match lever.split_once(':') {
        Some(("policy", p)) => data.find_policy(p).is_some(),
        Some(("domain", d)) => data.policies.iter().any(|p| p.domain == d),
        Some(("action", _)) => matches!(bound, Bound::Forbid | Bound::Ask),
        Some(_) => matches!(bound, Bound::Forbid | Bound::Ask),
        None => lever == "deficit" && bound == Bound::Ceiling,
    };
    if !known { return Err("this limit does not fit this lever".into()); }
    if matches!(bound, Bound::Floor | Bound::Ceiling) { cmd.num("value")?; }
    Ok(made("", lever, bound, cmd.opt_num("value", 0.0)))
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    if !c.human() && cmd.source != Source::Editor { return Err("only a leader played by a human sets this".into()); }
    let own = matches!(cmd.source, Source::Algorithm | Source::System);
    match cmd.action.as_str() {
        "cabinet.field" => { let f = cmd.str("field")?; if holder_of(f).is_none() { return Err(format!("unknown field {f}")); } rein(cmd)?; }
        "cabinet.all" => if cmd.str("rein")? != "usual" { rein(cmd)?; },
        "cabinet.release" => { let l = cmd.str("lever")?; if l != "*" && !c.politics.cabinet.pinned(l) { return Err("you have not fixed this matter".into()); } }
        "cabinet.priorities" => { ranked(cmd)?; }
        "cabinet.instruct" | "cabinet.limit" => { standing(w, ctx.data, cmd)?; }
        "cabinet.lift" => { let id = cmd.num("id")? as u32; if !c.politics.cabinet.orders.iter().any(|o| o.id == id) { return Err("there is no such instruction".into()); } }
        "cabinet.reserve" => { cmd.num("value")?; }
        "cabinet.council" => {}
        "cabinet.pace" if own => { cmd.num("months")?; }
        "cabinet.answer" => {
            let m = matter(w, cmd)?;
            if !cmd.flag("accept") { return Ok(Preview::default()); }
            return system(ctx, &m.action)?.preview(w, ctx, &Command::new(cmd.actor, Source::Player, &m.action, meant(ctx, cmd, m)?));
        }
        "cabinet.decide" => {
            let (_, r) = inbox::find(w, ctx, cmd)?;
            return inbox::weigh(w, ctx, cmd.actor, cmd.source, &r);
        }
        "cabinet.leave" => { let k = cmd.str("class")?; if !classes().any(|c| c == k) { return Err("this kind of matter cannot be left to anyone".into()); } }
        "cabinet.interrupt" => { let (k, l) = (cmd.str("class")?, cmd.str("level")?); if !CLASSES.iter().any(|c| c.0 == k) { return Err("unknown kind of matter".into()); } if l != "usual" && Press::parse(l).is_none() { return Err("unknown setting".into()); } }
        "cabinet.pact" => {
            let x = &c.econ.x;
            if x.cur.pact > 0 { return Err("the stabilisation programme is already running".into()); }
            return Ok(Preview { cost: Cost { capital: rules(ctx.data).desk.pact_cost, ..Default::default() }, ..Default::default() });
        }
        "cabinet.study" => {
            holder(w, cmd.actor, cmd.str("field")?).ok_or("this post is vacant, so nobody can prepare the estimate")?;
            let price = ctx.data.table(|d| d.extra("llm/content.json").and_then(|v| v["why"]["study_capital"].as_f64()).expect("data/llm/content.json"));
            return Ok(Preview { cost: Cost { capital: *price, ..Default::default() }, ..Default::default() });
        }
        "cabinet.raise" | "cabinet.object" if own || cmd.source == Source::Llm => {}
        "cabinet.hold" if cmd.source == Source::Editor => if held(w, ctx.data, cmd)?.is_empty() { return Err(NOTHING.into()); },
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(Preview::default())
}

pub fn usual(field: &str) -> Rein { if matches!(field, "staff" | "energy" | "health" | "education" | "justice") { Rein::Run } else { Rein::Ask } }

fn told(key: &str, args: Args) -> Outcome { Outcome { cause: None, key: format!("result.cabinet.{key}"), args, data: Value::Null } }

pub fn carry(w: &mut World, ctx: &Ctx, cmd: &Command, pay: bool) -> Result<Outcome, String> {
    let s = system(ctx, &cmd.action)?;
    let p = s.preview(w, ctx, cmd)?;
    let c = w.country(cmd.actor);
    if c.politics.capital < p.cost.capital { return Err(format!("not enough political capital: {:.0} needed, {:.0} available", p.cost.capital, c.politics.capital)); }
    if c.services.points < p.cost.covert { return Err(format!("not enough covert points: {:.0} needed, {:.0} available", p.cost.covert, c.services.points)); }
    let from = w.told();
    let out = s.apply(w, ctx, cmd)?;
    for x in ctx.systems { x.on_command(w, ctx, cmd); }
    w.credit(&cmd.params, from);
    if pay { let c = w.country_mut(cmd.actor); c.politics.capital -= p.cost.capital; c.services.points -= p.cost.covert; }
    Ok(out)
}

pub fn story(m: &Referral, by: &str) -> Value { json!({"key": m.key, "args": m.args, "value": m.value, "field": m.field, "who": m.who, "cost": m.cost, "levers": m.levers, "by": by}) }
pub fn close(rule: &Rules, w: &mut World, c: CountryId, id: u32, state: ReferralState) {
    let date = w.date;
    let b = &mut w.country_mut(c).politics.cabinet;
    if let Some(m) = b.matters.iter_mut().find(|m| m.id == id) { m.state = state; m.closed = Some(date); }
    while b.matters.len() > rule.desk.kept_matters { let Some(i) = b.matters.iter().position(|m| m.state != ReferralState::Open) else { break }; b.matters.remove(i); }
}
pub fn act_on(w: &mut World, ctx: &Ctx, c: CountryId, m: &Referral, by: &str, pay: bool) -> Result<Outcome, String> {
    let mut params = m.params.clone();
    if let Some(o) = params.as_object_mut() { o.insert("_case".into(), story(m, by)); }
    carry(w, ctx, &Command::new(c, Source::Algorithm, &m.action, params), pay)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let date = w.date;
    let b = &mut w.country_mut(c).politics.cabinet;
    b.known = true;
    Ok(match cmd.action.as_str() {
        "cabinet.field" => { let (f, r) = (cmd.str("field")?, rein(cmd)?); if r == Rein::Mine { b.left.retain(|k| class_field(k) != f); } b.reins.insert(f.into(), r); told("field", args! {"field" => format!("#cabinet.field.{f}"), "rein" => format!("#cabinet.rein.{}", r.id())}) }
        "cabinet.all" => {
            let k = cmd.str("rein")?;
            if k == "mine" { b.left.clear(); }
            for (f, _) in FIELDS { if k != "usual" || cmd.source != Source::System || !b.reins.contains_key(f) { b.reins.insert(f.into(), Rein::parse(k).unwrap_or(if b.council { Rein::Ask } else { usual(f) })); } }
            if k == "usual" && b.reserve <= 0.0 { b.reserve = rules(ctx.data).steer.reserve; }
            if k == "usual" { council(w, ctx, c); }
            told("all", args! {"rein" => format!("#cabinet.rein.{k}")})
        }
        "cabinet.council" => { b.council = cmd.flag("on"); council(w, ctx, c); told("council", args! {}) }
        "cabinet.release" => { let l = cmd.str("lever")?; b.pins.retain(|p| l != "*" && p.lever != l); told("release", args! {}) }
        "cabinet.priorities" => { b.priorities = ranked(cmd)?; told("priorities", args! {}) }
        "cabinet.instruct" | "cabinet.limit" => {
            let mut s = standing(w, ctx.data, cmd)?;
            let b = &mut w.country_mut(c).politics.cabinet;
            s.id = b.next;
            b.next += 1;
            b.orders.retain(|o| o.lever != s.lever || o.bound != s.bound);
            b.orders.push(s);
            told("instruct", args! {})
        }
        "cabinet.lift" => { let id = cmd.num("id")? as u32; b.orders.retain(|o| o.id != id); told("lift", args! {}) }
        "cabinet.reserve" => { b.reserve = rules(ctx.data).forms.held("reserve", "value", cmd.num("value")?); told("reserve", args! {"value" => b.reserve.round()}) }
        "cabinet.pace" => { b.pace = rules(ctx.data).forms.held("pace", "months", cmd.num("months")?) as i32; told("pace", args! {}) }
        "cabinet.answer" => {
            let mut m = matter(w, cmd)?.clone();
            if matches!(m.action.as_str(), "nations.reply" | "nations.answer") {
                let b = &mut w.country_mut(c).politics.cabinet;
                b.pins.retain(|p| !m.levers.contains(&p.lever));
                for l in &m.levers { b.pins.push(Pin { lever: l.clone(), since: date, action: m.action.clone(), params: m.params.clone(), bill: None }); }
            }
            if !cmd.flag("accept") {
                close(rules(ctx.data), w, c, m.id, ReferralState::Declined);
                crate::minds::refused(w, ctx, c, &m);
                return Ok(told("declined", args! {}));
            }
            m.params = meant(ctx, cmd, &m)?;
            let out = act_on(w, ctx, c, &m, "leader", false)?;
            if let Some(x) = w.country_mut(c).politics.cabinet.matters.iter_mut().find(|x| x.id == m.id) { x.params = m.params.clone(); }
            close(rules(ctx.data), w, c, m.id, ReferralState::Approved);
            out
        }
        "cabinet.decide" => {
            let (k, r) = inbox::find(w, ctx, cmd)?;
            let post = levers::mail(w, c);
            let b = &mut w.country_mut(c).politics.cabinet;
            for x in post { if !b.mail.iter().any(|y| y.0 == x.0) { b.mail.push(x); } }
            let out = if r.action.is_empty() { told("decided", args! {"answer" => format!("#{}", r.key)}) } else { carry(w, ctx, &Command::new(c, cmd.source, &r.action, r.params.clone()), false)? };
            for (action, params) in &r.also { carry(w, ctx, &Command::new(c, cmd.source, action, params.clone()), false)?; }
            if k.situation || r.action.is_empty() || ctx.calls(w, c).iter().any(|x| x.id == k.id) { inbox::settle(rules(ctx.data), &mut w.country_mut(c).politics.cabinet, &k.id, &r.id, date); }
            out
        }
        "cabinet.leave" => { let k = cmd.str("class")?; if cmd.flag("on") { b.left.insert(k.into()); } else { b.left.remove(k); } told("leave", args! {}) }
        "cabinet.interrupt" => { let k = cmd.str("class")?; match Press::parse(cmd.str("level")?) { Some(p) => { b.press.insert(k.into(), p); } None => { b.press.remove(k); } } told("interrupt", args! {}) }
        "cabinet.pact" => crate::purse::pact(rules(ctx.data), w, c),
        "cabinet.study" => { let who = holder(w, c, cmd.str("field")?).ok_or("this post is vacant, so nobody can prepare the estimate")?;
            if let Ok(x) = serde_json::from_value::<Study>(cmd.params["_study"].clone()) {
                let b = &mut w.country_mut(c).politics.cabinet;
                let id = b.studies.last().map_or(0, |y| y.id + 1);
                b.studies.retain(|y| y.what != x.what);
                b.studies.push(Study { id, date, ..x });
                let kept = rules(ctx.data).desk.kept_studies;
                if b.studies.len() > kept { let n = b.studies.len() - kept; b.studies.drain(..n); }
            }
            told("study", args! {"who" => EntityRef::Person(who)}) }
        "cabinet.object" => { crate::minds::object(w, ctx, c, cmd)?; told("object", args! {}) }
        "cabinet.hold" => {
            let keys = held(w, ctx.data, cmd)?;
            let b = &mut w.country_mut(c).politics.cabinet;
            b.pins.retain(|p| !keys.contains(&p.lever));
            for lever in keys { b.pins.push(Pin { lever, since: date, action: cmd.str("action")?.into(), params: cmd.params["params"].clone(), bill: None }); }
            told("hold", args! {})
        }
        "cabinet.raise" => {
            let s = &cmd.params["story"];
            let read = |v: &Value| serde_json::from_value(v.clone()).ok();
            let id = b.next;
            b.next += 1;
            let m = Referral {
                id, kind: cmd.params["kind"].as_str().unwrap_or("option").into(), field: s["field"].as_str().unwrap_or_default().into(), who: serde_json::from_value(s["who"].clone()).unwrap_or(None), made: date, due: Date(cmd.num("due")? as i32),
                action: cmd.str("action")?.into(), params: cmd.params["params"].clone(), key: s["key"].as_str().unwrap_or_default().into(), args: read(&s["args"]).unwrap_or_default(),
                value: serde_json::from_value(s["value"].clone()).unwrap_or_default(), why: serde_json::from_value(cmd.params["why"].clone()).unwrap_or_default(), cost: serde_json::from_value(s["cost"].clone()).unwrap_or_default(),
                grave: cmd.flag("grave"), go: cmd.flag("go"), levers: serde_json::from_value(s["levers"].clone()).unwrap_or_default(), missed: serde_json::from_value(s["missed"].clone()).unwrap_or_default(), state: ReferralState::Open, closed: None,
            };
            let sole = m.why.iter().any(|x| x == "sole");
            let (field, who, due, quiet) = (m.field.clone(), m.who, m.due, b.council && m.why.is_empty());
            b.matters.push(m);
            if quiet { return Ok(told("raise", args! {})); }
            let mut a = args! {"country" => EntityRef::Country(c), "field" => format!("#cabinet.field.{field}"), "matter" => id, "due" => due.0};
            if let Some(x) = who { a.insert("who".into(), json!(EntityRef::Person(x))); }
            let news = &rules(ctx.data).desk.news;
            let mut e = Event::new("cabinet.matter", if sole { news[0] } else if cmd.flag("grave") { news[1] } else { news[2] }).country(c).args(a).secret(vec![c]);
            if let Some(x) = who { e = e.entity(EntityRef::Person(x)); }
            w.emit(e);
            told("raise", args! {})
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    })
}

fn pinnable(action: &str) -> bool { !action.starts_with("cabinet.") && !action.starts_with("editor.") && !matches!(action, "politics.negotiate" | "politics.sign_deal" | "politics.withdraw" | "politics.delegate") }

pub const NOTHING: &str = "this step sets nothing that could be kept in place";
fn held(w: &World, data: &GameData, cmd: &Command) -> Result<Vec<String>, String> {
    let done = Command::new(cmd.actor, Source::Editor, cmd.str("action")?, cmd.params["params"].clone());
    Ok(settings(w, data, cmd.actor, &done))
}
fn settings(w: &World, data: &GameData, c: CountryId, done: &Command) -> Vec<String> {
    if done.action.starts_with("god.") { return from_above(w, data, done).into_iter().filter(|x| x.0 == c).map(|x| x.1).collect(); }
    if pinnable(&done.action) { levers::of(w, data, c, &done.action, &done.params) } else { vec![] }
}
pub fn holdable(w: &World, data: &GameData, c: CountryId, cmd: &Command) -> bool {
    if cmd.action.starts_with("god.") { ABOVE.contains(&cmd.action.trim_start_matches("god.")) } else { cmd.actor == c && !settings(w, data, c, cmd).is_empty() }
}
const ABOVE: [&str; 12] = ["pact", "border", "policy", "sanctions", "walls", "bloc_join", "bloc_leave", "bloc_end", "bloc_found", "puppet", "throne", "regime"];

fn from_above(w: &World, data: &GameData, cmd: &Command) -> Vec<(CountryId, String)> {
    let text = |k: &str| cmd.params[k].as_str().unwrap_or_default();
    if cmd.action == "editor.set" {
        let parts: Vec<&str> = text("path").split('/').filter(|x| !x.is_empty()).collect();
        let ["countries", c, "policies", p] = parts[..] else { return vec![] };
        let (Ok(c), Some(p)) = (c.parse::<u16>(), p.parse::<usize>().ok().and_then(|i| data.policies.get(i))) else { return vec![] };
        return vec![(CountryId(c), format!("policy:{}", p.id))];
    }
    if !cmd.action.starts_with("god.") { return vec![]; }
    let Some(d) = w.god.list.last().filter(|d| d.power == cmd.action && d.date == w.date) else { return vec![] };
    let aimed: Vec<CountryId> = if d.states.is_empty() { w.country_ids().collect() } else { d.states.clone() };
    let other = |k: &str| data.find_country(text(k)).or_else(|| match text(k).parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None });
    let both = |k: &str, f: &dyn Fn(&str) -> String| -> Vec<(CountryId, String)> {
        let Some(x) = other(k) else { return vec![] };
        aimed.iter().filter(|c| **c != x).flat_map(|c| [(*c, f(&w.country(x).iso3)), (x, f(&w.country(*c).iso3))]).collect()
    };
    match cmd.action.as_str() {
        "god.pact" => both("with", &|k| format!("treaty:{k}:{}", text("treaty"))),
        "god.border" => both("by", &|k| match text("lane") { l @ ("people" | "goods") => format!("border:{k}:{l}"), "transit" => format!("transit:{k}"), "pipes" => format!("pipeline:{k}"), l => format!("closure:{k}:{l}") }),
        "god.policy" => aimed.into_iter().map(|c| (c, format!("policy:{}", text("policy")))).collect(),
        "god.sanctions" => { let by = ni_god::Target::read(&cmd.params["by"]).and_then(|t| t.aim(w, data)).map(|t| t.states).unwrap_or_default(); by.iter().flat_map(|b| aimed.iter().filter(move |c| *c != b).map(move |c| (*b, format!("sanction:{}", w.country(*c).iso3)))).collect() }
        "god.walls" => aimed.into_iter().flat_map(|c| if text("lane") == "everything" { vec!["border:*:people", "border:*:goods", "closure:*:ports", "closure:*:air"] } else { vec!["border:*:people", "closure:*:air"] }.into_iter().map(move |l| (c, l.to_string()))).collect(),
        "god.bloc_join" | "god.bloc_leave" | "god.bloc_end" => aimed.into_iter().map(|c| (c, format!("bloc:{}", text("bloc")))).collect(),
        "god.bloc_found" => aimed.into_iter().map(|c| (c, format!("bloc:{}", text("name")))).collect(),
        "god.puppet" => [TreatyKind::Alliance, TreatyKind::BasingRights].iter().flat_map(|t| both("master", &|k| format!("treaty:{k}:{}", ni_nations::diplomacy::kind_id(*t)))).collect(),
        "god.rebel_help" => other("by").into_iter().flat_map(|b| w.conflict.movements.iter().filter(|m| aimed.contains(&m.home)).map(move |m| (b, format!("backing:{}", m.id)))).collect(),
        "god.throne" => aimed.into_iter().map(|c| (c, "regime".to_string())).collect(),
        "god.regime" => aimed.into_iter().map(|c| (c, "regime".to_string())).collect(),
        _ => vec![],
    }
}

fn delivered(w: &mut World) {
    let d = &w.diplomacy;
    let fresh = [d.offers.last().map(|o| (o.to, format!("offer:{}", o.id), levers::offer(w, o))), d.threats.last().map(|t| (t.to, format!("threat:{}", t.id), levers::threat(w, t)))];
    for (to, id, keys) in fresh.into_iter().flatten() {
        if to.i() < w.countries.len() && w.country(to).played() && !w.country(to).politics.cabinet.mail.iter().any(|m| m.0 == id) { w.country_mut(to).politics.cabinet.mail.push((id, keys)); }
    }
}

pub fn seen(w: &mut World, ctx: &Ctx, cmd: &Command) {
    for (c, lever) in from_above(w, ctx.data, cmd) {
        if c.i() >= w.countries.len() || !w.country(c).played() { continue; }
        let since = w.date;
        let b = &mut w.country_mut(c).politics.cabinet;
        b.pins.retain(|p| p.lever != lever);
        b.pins.push(Pin { lever: lever.clone(), since, action: cmd.action.clone(), params: cmd.params.clone(), bill: None });
        let stale: Vec<u32> = b.open().filter(|m| m.levers.iter().any(|l| levers::clash(l, &lever))).map(|m| m.id).collect();
        for id in stale { close(rules(ctx.data), w, c, id, ReferralState::Void); }
    }
    if cmd.action.starts_with("god.") { return; }
    if cmd.action.starts_with("nations.") { delivered(w); }
    if cmd.actor.i() >= w.countries.len() || !w.country(cmd.actor).played() { return; }
    let (c, date) = (cmd.actor, w.date);
    if cmd.action == "nations.answer" && !cmd.flag("accept") { if let Ok(n) = cmd.num("threat") { inbox::settle(rules(ctx.data), &mut w.country_mut(c).politics.cabinet, &format!("threat:{}", n as u32), "no", date); } }
    if matches!(cmd.source, Source::Algorithm | Source::Llm) {
        let s = &cmd.params["_case"];
        if s.is_null() { return; }
        let mut params = cmd.params.clone();
        if let Some(o) = params.as_object_mut() { o.remove("_case"); }
        let b = &mut w.country_mut(c).politics.cabinet;
        let id = b.next;
        b.next += 1;
        b.deeds.push(Errand {
            id, date, field: s["field"].as_str().unwrap_or_default().into(), who: serde_json::from_value(s["who"].clone()).unwrap_or(None), action: cmd.action.clone(), params, key: s["key"].as_str().unwrap_or_default().into(),
            args: serde_json::from_value(s["args"].clone()).unwrap_or_default(), value: serde_json::from_value(s["value"].clone()).unwrap_or_default(), cost: serde_json::from_value(s["cost"].clone()).unwrap_or_default(), by: s["by"].as_str().unwrap_or("holder").into(),
        });
        let kept = rules(ctx.data).desk.kept_deeds;
        if b.deeds.len() > kept { let n = b.deeds.len() - kept; b.deeds.drain(..n); }
        return;
    }
    if !matches!(cmd.source, Source::Player | Source::Editor) || !pinnable(&cmd.action) { return; }
    let keys = levers::of(w, ctx.data, c, &cmd.action, &cmd.params);
    if keys.is_empty() { return; }
    let ops = fields::ops_in(&cmd.params);
    let bill = if ops.is_empty() { None } else { w.country(c).politics.bills.iter().rev().find(|b| b.stage == BillStage::Debate && b.introduced == date && b.government >= 1.0).map(|b| b.id) };
    let free = cmd.action == "economy.set_rate" && cmd.flag("free");
    let b = &mut w.country_mut(c).politics.cabinet;
    b.pins.retain(|p| !keys.contains(&p.lever));
    if !free { for k in &keys { b.pins.push(Pin { lever: k.clone(), since: date, action: cmd.action.clone(), params: cmd.params.clone(), bill }); } }
    let stale: Vec<u32> = b.open().filter(|m| m.levers.iter().any(|l| levers::touches(&keys, l))).map(|m| m.id).collect();
    for id in stale { close(rules(ctx.data), w, c, id, ReferralState::Void); }
    if let Some(f) = fields::of(ctx.data, &cmd.action, &cmd.params) { crate::minds::judged(w, ctx, c, f, cmd, &ops, &keys); }
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let gone: Vec<u32> = w.country(c).politics.bills.iter().filter(|b| matches!(b.stage, BillStage::Rejected | BillStage::Withdrawn)).map(|b| b.id).collect();
    let mail = levers::mail(w, c);
    let b = &mut w.country_mut(c).politics.cabinet;
    for p in &mut b.pins { if p.bill.is_some_and(|x| gone.contains(&x)) { p.bill = None; } }
    b.mail = mail;
    let mut open: Vec<Referral> = b.open().cloned().collect();
    let council = b.council;
    let rule = rules(ctx.data);
    let weigh = |w: &World, m: &Referral| ni_nations::worth(w.country(c), &Candidate { action: m.action.clone(), params: Value::Null, value: m.value.clone(), key: String::new(), args: Args::new() });
    if council { open.sort_by(|x, y| weigh(w, y).total_cmp(&weigh(w, x)).then(x.id.cmp(&y.id))); }
    let mut left = rule.steer.most_moves;
    for m in open {
        if m.due > date {
            let fits = system(ctx, &m.action).is_ok_and(|s| s.preview(w, ctx, &Command::new(c, Source::Algorithm, &m.action, m.params.clone())).is_ok());
            if !fits { close(rules(ctx.data), w, c, m.id, ReferralState::Void); }
            continue;
        }
        let pinned = w.country(c).politics.cabinet.pins.iter().any(|p| levers::touches(&m.levers, &p.lever));
        let own = council && m.kind == "option" && m.go && !inbox::mailed(&m.action);
        let free = w.country(c).politics.capital - w.country(c).politics.cabinet.reserve;
        let state = if pinned || own && (left == 0 || m.cost.capital > free) { ReferralState::Void } else if !m.go { ReferralState::Lapsed } else if act_on(w, ctx, c, &m, "silence", true).is_ok() { ReferralState::Defaulted } else { ReferralState::Void };
        if own && state == ReferralState::Defaulted { left -= 1; }
        close(rules(ctx.data), w, c, m.id, state);
    }
    situations(w, ctx, c);
}

fn situations(w: &mut World, ctx: &Ctx, c: CountryId) {
    let (date, rule) = (w.date, rules(ctx.data));
    let live: Vec<String> = ctx.calls(w, c).into_iter().filter(|k| k.situation).map(|k| k.id).collect();
    let b = &mut w.country_mut(c).politics.cabinet;
    let gone: Vec<String> = b.arisen.keys().filter(|k| !live.contains(k)).cloned().collect();
    b.arisen.retain(|k, _| !gone.contains(k));
    b.settled.retain(|s| !gone.contains(&s.call));
    for id in live { b.arisen.entry(id).or_insert(date.plus(1)); }
    for k in inbox::lapsed(w, ctx, c) {
        let pick = if k.lasting() { inbox::lean(w, ctx, c, &k, true) } else { None };
        let id = pick.as_ref().map_or("none", |r| r.id.as_str()).to_string();
        for (action, params) in pick.iter().flat_map(|r| r.orders()) {
            let Ok(p) = system(ctx, action).and_then(|s| s.preview(w, ctx, &Command::new(c, Source::Algorithm, action, params.clone()))) else { continue };
            let mut params = params.clone();
            let mut args = k.args.clone();
            args.insert("answer".into(), json!(format!("#{}", pick.as_ref().map_or("", |r| r.key.as_str()))));
            let keys = levers::of(w, ctx.data, c, action, &params);
            if let Some(o) = params.as_object_mut() { o.insert("_case".into(), json!({"key": format!("deed.{}", k.class), "args": args, "value": pick.as_ref().map(|r| &r.value), "field": k.field(), "who": holder(w, c, k.field()), "cost": p.cost, "levers": keys, "by": "silence"})); }
            let _ = carry(w, ctx, &Command::new(c, Source::Algorithm, action, params), true);
        }
        inbox::settle(rule, &mut w.country_mut(c).politics.cabinet, &k.id, &id, date);
    }
}
