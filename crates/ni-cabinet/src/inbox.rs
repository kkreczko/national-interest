use crate::{levers, rules::{Rules, rules}, stakes, steer};
use ni_core::{calls::{CLASSES, class_field}, prelude::*};

pub struct Item { pub call: Call, pub press: Press, pub handled: bool, pub advice: Option<Referral> }

pub fn class_of(action: &str) -> &'static str { match action { "nations.reply" => "foreign", "nations.answer" | "nations.follow_through" => "threat", _ => "" } }
pub fn mailed(action: &str) -> bool { matches!(action, "nations.answer" | "nations.reply") }
pub fn rein_on(b: &Cabinet, field: &str, action: &str) -> Rein { if b.left.contains(class_of(action)) { Rein::Run } else { b.rein(field) } }

fn source(m: &Referral) -> Option<String> {
    let n = |k: &str| m.params[k].as_u64();
    match m.action.as_str() { "nations.reply" => n("offer").map(|x| format!("offer:{x}")), "nations.answer" => n("threat").map(|x| format!("threat:{x}")), "nations.follow_through" => n("threat").map(|x| format!("ours:{x}")), _ => None }
}

fn left_out(w: &World, data: &GameData, c: CountryId, m: &Referral) -> Option<(&'static str, Args)> {
    let (goals, rule) = (&w.country(c).ai.goals, rules(data));
    let heavy = |k: &str, v: f64| (goals.get(k).copied().unwrap_or(rule.steer.scale) * v).abs();
    m.missed.iter().map(|(k, v)| (heavy(k, *v), k)).filter(|x| x.0 > rule.view.least).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, k)| (if m.missed[k] > 0.0 { "cabinet.missed.gain" } else { "cabinet.missed.cost" }, args! {"what" => format!("#goalname.{k}")}))
}

fn says(w: &World, data: &GameData, c: CountryId, m: &Referral) -> Vec<(String, Args)> {
    let (co, rule) = (w.country(c), rules(data));
    let share = |x: f64| (x * 1000.0).round() / 10.0;
    let figure = |k: &str| match k {
        "growth" => share(co.econ.m.growth),
        "wealth" => share((co.econ.m.revenue - co.econ.m.spending) / co.econ.m.gdp.max(1e-9)),
        "stability" => share(co.politics.stability),
        "survival" => share(co.politics.approval),
        "security" => share(w.country_ids().filter(|x| *x != c).map(|x| w.diplomacy.threat(c, x)).fold(0.0, f64::max)),
        _ => 0.0,
    };
    let mut all: Vec<(&String, f64)> = m.value.iter().filter(|x| x.0 != "own_interest").map(|(k, v)| (k, if k == "priority" { *v } else { co.ai.goals.get(k).copied().unwrap_or(rule.steer.scale) * v })).collect();
    all.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    if all.first().is_some_and(|x| x.1.abs() > rule.view.least) { all.retain(|x| x.1.abs() > rule.view.least); } else { all.truncate(1); }
    let told = |side: &str, k: &str| (format!("cabinet.says.{side}.{k}"), args! {"n" => figure(k)});
    let because = m.args.get("because").and_then(Value::as_str);
    because.into_iter().chain(all.iter().filter(|x| x.1 > 0.0).map(|x| x.0.as_str()).filter(|k| because != Some(*k))).take(rule.view.said).map(|k| told("for", k)).chain(all.iter().find(|x| x.1 < 0.0).map(|x| told("against", x.0))).filter(|x| data.has_text(&x.0)).collect()
}

#[derive(serde::Deserialize)]
struct Places { pages: std::collections::BTreeMap<String, Vec<String>> }
pub fn place(data: &GameData, action: &str) -> Option<(String, Value)> {
    let all = data.table(|d| d.extra("guide/actions.json").and_then(|v| serde_json::from_value::<Places>(v).ok()).expect("data/guide/actions.json does not say where each order is given"));
    let (panel, tab) = all.pages.iter().find(|x| x.1.iter().any(|a| a == action))?.0.split_once('/')?;
    Some((panel.into(), json!({"tab": tab})))
}

pub fn referrals(w: &World, data: &GameData, c: CountryId) -> Vec<Call> {
    let (co, rule) = (w.country(c), rules(data));
    co.politics.cabinet.open().map(|m| {
        let answer = |yes: bool| Answer::new(if yes { "yes" } else { "no" }, if yes { "reply.agree" } else { "reply.disagree" }, "cabinet.answer", json!({"matter": m.id, "accept": yes}));
        let mut yes = answer(true);
        yes.value = m.value.clone();
        let mut k = Call::new(format!("matter:{}", m.id), "minister", &m.key, m.args.clone(), m.made, m.due).reply(yes).reply(answer(false)).lapses(if m.go { "cabinet.default.go" } else { "cabinet.default.drop" });
        let ops = crate::fields::ops_in(&m.params);
        if !ops.is_empty() {
            k = k.law("", &ops).titled("call.matter.law").see("law", json!({"tab": "policies"}));
            if m.args.contains_key("title") && data.has_text(&m.key) { let mut a = m.args.clone(); a.insert("title".into(), json!("")); k = k.now(&m.key, a); }
        } else if !data.has_text(&m.key) { k = k.titled(&format!("action.{}", m.action)); }
        if ops.is_empty() { k.see.extend(place(data, &m.action)); }
        if let Some(who) = m.who {
            let old = co.politics.cabinet.strain.get(&who).copied().unwrap_or(0.0);
            let new = (old + crate::minds::refusal(rule, w, who)).min(rule.minds.strain_most);
            k = if m.kind != "option" { k.now("call.why.strain", args! {"n" => (100.0 * old).round(), "leaves" => (100.0 * rule.minds.relief).round()}) } else { k.stake("call.stake.minister", args! {"old" => (100.0 * old).round(), "new" => (100.0 * new).round(), "leaves" => (100.0 * rule.minds.relief).round()}) };
        }
        k.who = m.who;
        k.asks = m.who.map(EntityRef::Person);
        k.grave = m.grave;
        k.sole = m.why.iter().any(|x| x == "sole");
        if m.kind == "option" { for (key, a) in says(w, data, c, m) { k = k.because(&key, a); } }
        for x in &m.why { k = k.because(&format!("cabinet.why.{x}"), Args::new()); }
        if let Some((key, a)) = left_out(w, data, c, m) { k = k.because(key, a); }
        if m.kind == "option" { k = k.stake("call.stake.dropped", args! {"n" => rule.steer.again}); }
        k
    }).collect()
}

fn entrusted(b: &Cabinet, k: &Call) -> bool {
    if k.sole { return false; }
    let f = k.field();
    b.left.contains(&k.class) || !f.is_empty() && !k.grave && match k.class.as_str() { "foreign" | "threat" => b.rein(f) != Rein::Mine, _ => b.rein(f) == Rein::Run }
}

pub fn weigh(w: &World, ctx: &Ctx, c: CountryId, source: Source, r: &Answer) -> Result<Preview, String> {
    let mut out: Option<Preview> = None;
    for (action, params) in r.orders() {
        let s = ctx.systems.iter().find(|s| action.split('.').next() == Some(s.id())).ok_or(format!("unknown action {action}"))?;
        let p = s.preview(w, ctx, &Command::new(c, source, action, params.clone()))?;
        out = Some(match out {
            None => p,
            Some(mut all) => {
                all.cost = Cost { capital: all.cost.capital + p.cost.capital, money: all.cost.money + p.cost.money, covert: all.cost.covert + p.cost.covert };
                for x in p.winners { if all.winners.iter().all(|y| y.0 != x.0) { all.winners.push(x); } }
                for x in p.losers { if all.losers.iter().all(|y| y.0 != x.0) { all.losers.push(x); } }
                for x in p.warnings { if !all.warnings.contains(&x) { all.warnings.push(x); } }
                all.required.extend(p.required);
                all.success = all.success.or(p.success);
                for (k, v) in p.effects { all.effects.entry(k).or_insert(v); }
                all
            }
        });
    }
    Ok(out.unwrap_or_default())
}

pub fn lean(w: &World, ctx: &Ctx, c: CountryId, k: &Call, own: bool) -> Option<Answer> {
    let rule = rules(ctx.data);
    let co = w.country(c);
    let b = &co.politics.cabinet;
    let who = steer::holder(w, c, k.field());
    if own && b.rein(k.field()) == Rein::Mine { return None; }
    let mut best: Option<(f64, &Answer)> = None;
    for r in &k.replies {
        let Ok(p) = weigh(w, ctx, c, Source::Algorithm, r) else { continue };
        let heavy = r.orders().any(|(a, x)| { let s = stakes::judge(w, ctx.data, c, who, a, x, &p); s.never || own && s.grave });
        let barred = r.orders().any(|(a, x)| { let keys = levers::of(w, ctx.data, c, a, x); b.pins.iter().any(|q| levers::touches(&keys, &q.lever)) });
        if heavy || barred || p.cost.capital > (co.politics.capital - if own { b.reserve } else { 0.0 }).max(0.0) { continue; }
        let v = ni_core::calls::worth(co, &r.value) - rule.desk.cost * p.cost.capital;
        if best.is_none_or(|y| v > y.0) { best = Some((v, r)); }
    }
    best.map(|x| x.1.clone())
}

pub fn asked(w: &World, ctx: &Ctx, c: CountryId) -> Vec<(String, Value)> {
    let b = &w.country(c).politics.cabinet;
    ctx.calls(w, c).iter().filter(|k| k.situation && !entrusted(b, k)).flat_map(|k| k.replies.iter()).flat_map(|r| r.orders().map(|(a, p)| (a.to_string(), p.clone())).collect::<Vec<_>>()).collect()
}

fn standing(w: &World, ctx: &Ctx, c: CountryId, mut k: Call) -> Option<Call> {
    if !k.situation { return Some(k); }
    let b = &w.country(c).politics.cabinet;
    if entrusted(b, &k) { return None; }
    k.replies.retain(|r| weigh(w, ctx, c, Source::Player, r).is_ok());
    if k.replies.iter().all(|r| r.action.is_empty()) { return None; }
    k.made = b.arisen.get(&k.id).copied().unwrap_or(w.date);
    Some(k)
}
fn until(rule: &Rules, b: &Cabinet, k: &Call) -> Date { k.due.min(k.made.plus(b.pace.clamp(rule.desk.answer[0], rule.desk.answer[1]))).max(k.made) }

pub fn lapsed(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let (rule, b) = (rules(ctx.data), &w.country(c).politics.cabinet);
    ctx.calls(w, c).into_iter().filter(|k| k.situation && b.arisen.contains_key(&k.id) && !b.settled.iter().any(|s| s.call == k.id)).filter_map(|k| standing(w, ctx, c, k)).filter(|k| until(rule, b, k) <= w.date).collect()
}

pub fn open(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Item> {
    let (rule, b) = (rules(ctx.data), &w.country(c).politics.cabinet);
    let all: Vec<Call> = ctx.calls(w, c).into_iter().filter(|k| !b.settled.iter().any(|s| s.call == k.id)).filter_map(|k| standing(w, ctx, c, k)).collect();
    let known: Vec<String> = all.iter().map(|k| k.id.clone()).collect();
    let folded: Vec<(String, Referral)> = b.open().filter_map(|m| source(m).filter(|s| known.contains(s)).map(|s| (s, m.clone()))).collect();
    let soon = w.date.plus(rules(ctx.data).forms.held("pace", "months", b.pace as f64) as i32);
    let mut out: Vec<Item> = all.into_iter().filter(|k| !b.settled.iter().any(|s| s.call == k.id) && !folded.iter().any(|f| k.id == format!("matter:{}", f.1.id))).map(|mut call| {
        if call.situation {
            let lasting = call.lasting();
            let due = until(rule, b, &call).max(w.date);
            if call.who.is_none() && call.asks.is_none() { call.who = steer::holder(w, c, call.field()); }
            if call.see.is_empty() { call.see.extend(call.replies.iter().flat_map(|r| r.orders()).find_map(|(a, _)| place(ctx.data, a))); }
            if call.lapse.is_empty() && !lasting { call.lapse = "lapse.situation.none".into(); }
            let usual = CLASSES.iter().find(|x| x.0 == call.class).map_or(Press::Notice, |x| x.2);
            let press = b.press.get(&call.class).copied().unwrap_or(usual);
            return Item { call: Call { due, ..call }, press, handled: false, advice: None };
        }
        let advice = folded.iter().find(|f| f.0 == call.id).map(|f| f.1.clone());
        if let Some(m) = &advice { call.due = call.due.min(m.due); if m.go { call.lapse = "cabinet.default.go".into(); } }
        let handled = advice.is_none() && entrusted(b, &call);
        let usual = CLASSES.iter().find(|x| x.0 == call.class).map_or(Press::Notice, |x| x.2);
        let press = if handled { Press::Tray } else if let Some(p) = b.press.get(&call.class) { *p } else if call.sole && call.grave && call.due < soon { Press::Stop } else if call.grave { usual.max(Press::Notice) } else { usual };
        Item { call, press, handled, advice }
    }).collect();
    out.sort_by(|a, b| b.press.cmp(&a.press).then(a.call.due.cmp(&b.call.due)).then(a.call.id.cmp(&b.call.id)));
    out
}
pub fn stops(w: &World, ctx: &Ctx, c: CountryId) -> Vec<String> { open(w, ctx, c).into_iter().filter(|x| x.press == Press::Stop).map(|x| x.call.id).collect() }

pub fn find(w: &World, ctx: &Ctx, cmd: &Command) -> Result<(Call, Answer), String> {
    let (id, how) = (cmd.str("call")?, cmd.str("reply")?);
    let k = ctx.calls(w, cmd.actor).into_iter().find(|k| k.id == id).ok_or("this matter is already closed")?;
    let r = k.replies.iter().find(|r| r.id == how).cloned().ok_or("there is no such answer to this matter")?;
    Ok((k, r))
}
pub fn settle(rule: &Rules, b: &mut Cabinet, call: &str, reply: &str, date: Date) {
    b.settled.retain(|s| s.call != call && date.months_since(s.date) < rule.desk.settled);
    b.settled.push(Settled { call: call.into(), reply: reply.into(), date });
}

pub fn clerk(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Command> {
    let rule = rules(ctx.data);
    let co = w.country(me);
    let b = &co.politics.cabinet;
    if b.left.is_empty() && FIELDS.iter().all(|f| b.rein(f.0) != Rein::Run) { return vec![]; }
    let mut purse = (co.politics.capital - b.reserve).max(0.0);
    let mut out = vec![];
    for x in open(w, ctx, me).into_iter().filter(|x| x.handled && !matches!(x.call.class.as_str(), "foreign" | "threat" | "minister")) {
        let field = class_field(&x.call.class);
        let who = steer::holder(w, me, field);
        let mut best: Option<(f64, Command, f64)> = None;
        for r in &x.call.replies {
            let v = ni_core::calls::worth(co, &r.value);
            let (cmd, cost) = if r.action.is_empty() { (Command::new(me, Source::Algorithm, "", Value::Null), 0.0) } else {
                let keys = levers::of(w, ctx.data, me, &r.action, &r.params);
                if b.pins.iter().any(|p| levers::touches(&keys, &p.lever)) { continue; }
                let plain = Command::new(me, Source::Algorithm, &r.action, r.params.clone());
                let Some(Ok(p)) = ctx.systems.iter().find(|s| r.action.split('.').next() == Some(s.id())).map(|s| s.preview(w, ctx, &plain)) else { continue };
                if p.cost.capital > purse { continue; }
                let mut params = r.params.clone();
                let mut args = x.call.args.clone();
                args.insert("answer".into(), json!(format!("#{}", r.key)));
                if let Some(o) = params.as_object_mut() { o.insert("_case".into(), json!({"key": format!("deed.{}", x.call.class), "args": args, "value": r.value, "field": field, "who": who, "cost": p.cost, "levers": keys, "by": "holder"})); }
                (Command::new(me, Source::Algorithm, &r.action, params), p.cost.capital)
            };
            if best.as_ref().is_none_or(|y| v - rule.desk.cost * cost > y.0) { best = Some((v - rule.desk.cost * cost, cmd, cost)); }
        }
        if let Some((_, cmd, cost)) = best.filter(|x| !x.1.action.is_empty()) { purse -= cost; out.push(cmd); }
    }
    out
}
