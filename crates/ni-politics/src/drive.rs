use crate::{actions::warn, government, rollout::{self, Heads}};
use ni_core::prelude::*;
use EntityRef as E;

pub const IDS: [&str; 7] = ["expedite", "envoy", "rollout_money", "inspect", "replace_staff", "digitize", "entrust"];
const URGENT: usize = 3;
const SEATS: [Office; 8] = [Office::Finance, Office::Interior, Office::Defense, Office::Economy, Office::Health, Office::Education, Office::Energy, Office::Justice];

pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("politics.")) }
pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let law = || param("law", num(0.0, 4e9, "id"));
    let offices = ParamKind::Choice { options: SEATS.iter().map(|o| o.id().to_string()).collect() };
    vec![
        action("politics.expedite", "delivery", false, vec![law(), param("on", ParamKind::Bool)]),
        action("politics.envoy", "delivery", false, vec![law(), optional("person", ParamKind::Entity { kinds: vec!["person".into()] })]),
        action("politics.rollout_money", "delivery", false, vec![law(), param("budget", num(0.00001, 0.005, "gdp"))]),
        action("politics.inspect", "delivery", false, vec![law()]),
        action("politics.replace_staff", "delivery", false, vec![param("office", offices)]),
        action("politics.digitize", "delivery", false, vec![param("budget", num(0.0002, 0.01, "gdp"))]),
        action("politics.entrust", "delivery", false, vec![law(), param("on", ParamKind::Bool)]),
    ]
}
fn target<'a>(w: &'a World, cmd: &Command) -> Result<&'a Rollout, String> {
    let id = cmd.num("law")? as u32;
    w.country(cmd.actor).politics.delivery.list.iter().find(|r| r.law.0 == id).ok_or("this decision is already fully in force or has nothing to implement".into())
}
pub fn heads_of(w: &World, c: CountryId) -> [Option<PersonId>; 8] { let h: Heads = rollout::heads(w); h[c.i()] }
pub fn months_left(r: &Rollout, speed: f64, ceiling: f64) -> f64 {
    let view = Rollout { ceiling, ..Default::default() };
    r.steps.iter().map(|s| { let full = Rollout { work: 1e9, ..view.clone() }.reach(s.need()); ((full * s.need() - r.work) / speed.max(0.01)).max(0.0) }).fold(0.0, f64::max)
}
fn compare(w: &World, data: &GameData, c: CountryId, old: &Rollout, new: &Rollout, out: &mut Preview) {
    let h = heads_of(w, c);
    let (a, b) = (rollout::pace(w, data, c, old, &h), rollout::pace(w, data, c, new, &h));
    out.effects.insert("rollout_months_before".into(), months_left(old, a.0, a.1).round());
    out.effects.insert("rollout_months_after".into(), months_left(new, b.0, b.1).round());
    out.effects.insert("rollout_ceiling".into(), b.1);
}
fn price_audit(co: &Country) -> f64 { 0.000004 * co.econ.m.gdp.max(1.0) }
fn auditor(w: &World, data: &GameData, c: CountryId) -> (Option<PersonId>, f64) {
    let head = heads_of(w, c)[4];
    let free = w.country(c).policy(data.policy("anticorruption"));
    let t = head.map(|p| w.person(p));
    (head, (0.25 + 0.4 * free + 0.35 * t.map_or(0.4, |t| t.traits.integrity * (0.5 + 0.5 * t.skill(Skill::Law)))).clamp(0.1, 1.0))
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let (c, data) = (cmd.actor, ctx.data);
    let co = w.country(c);
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("politics.") {
        "expedite" => {
            let r = target(w, cmd)?;
            let on = cmd.flag("on");
            if on == r.priority { return Err("nothing would change".into()); }
            if on && co.politics.delivery.list.iter().filter(|x| x.priority).count() >= URGENT { return Err("the head of government can personally watch over three matters at most".into()); }
            p.cost.capital = if on { 3.0 } else { 0.0 };
            compare(w, data, c, r, &Rollout { priority: on, ..r.clone() }, &mut p);
        }
        "envoy" => {
            let r = target(w, cmd)?;
            let who = if cmd.params.get("person").is_some_and(|v| !v.is_null() && v.as_str() != Some("")) { Some(cmd.person(w, "person")?) } else { None };
            if let Some(x) = who {
                let z = w.person(x);
                if z.country != c || !z.active() { return Err("this person cannot take the post".into()); }
                if co.politics.government.leader == x || z.office.is_some() { return Err("the commissioner should be someone outside the government who has the time".into()); }
                if co.politics.delivery.list.iter().any(|y| y.envoy == Some(x) && y.law != r.law) { return Err("this person is already running another rollout".into()); }
                p.cost.capital = 4.0;
                if z.traits.integrity < 0.4 { warn(&mut p, "envoy_greedy"); }
                if z.opinion_of(E::Country(c)) < -0.2 { warn(&mut p, "disloyal"); }
                warn(&mut p, "envoy_minister");
            } else if r.envoy.is_none() { return Err("this matter has no commissioner".into()); }
            compare(w, data, c, r, &Rollout { envoy: who, ..r.clone() }, &mut p);
        }
        "rollout_money" => {
            let r = target(w, cmd)?;
            let m = cmd.num("budget")?.clamp(0.00001, 0.005) * co.econ.m.gdp;
            p.cost = Cost { capital: 1.0, money: m, covert: 0.0 };
            compare(w, data, c, r, &Rollout { extra: r.extra + m, ..r.clone() }, &mut p);
            if r.extra > 3.0 * r.cost { warn(&mut p, "money_enough"); }
        }
        "inspect" => {
            let r = target(w, cmd)?;
            if r.audited.is_some_and(|a| w.date.months_since(a) < 6) { return Err("an audit ended recently; a new one would add nothing".into()); }
            let (head, skill) = auditor(w, data, c);
            p.cost = Cost { capital: 3.0, money: price_audit(co), covert: 0.0 };
            p.required.extend(head);
            p.effects.insert("audit_quality".into(), skill);
            if skill < 0.45 { warn(&mut p, "audit_blind"); }
        }
        "replace_staff" => {
            let o = Office::parse(cmd.str("office")?).filter(|o| SEATS.contains(o)).ok_or("unknown ministry")?;
            if co.politics.delivery.wound > 0.16 { return Err("the offices have not yet recovered from the last dismissals".into()); }
            p.cost.capital = 8.0;
            p.losers.push((E::Group(c, GroupKind::PublicServants.i() as u8), -0.25, "why.politics.purge_staff".into()));
            p.effects.insert("state_capacity".into(), -0.045);
            let n = co.politics.delivery.list.iter().filter(|r| r.office == Some(o)).count();
            p.effects.insert("rollouts_affected".into(), n as f64);
            warn(&mut p, "staff_skill");
        }
        "digitize" => {
            let b = cmd.num("budget")?.clamp(0.0002, 0.01);
            p.cost = Cost { capital: 3.0, money: b * co.econ.m.gdp, covert: 0.0 };
            p.effects.insert("state_capacity".into(), gain(w, c, b));
            if rollout::digital(co, w.date) < 0.3 { warn(&mut p, "no_computers"); }
            if co.politics.delivery.built + co.politics.delivery.boost > 0.2 { warn(&mut p, "digital_full"); }
        }
        _ => {
            let r = target(w, cmd)?;
            let on = cmd.flag("on");
            if on == r.local { return Err("nothing would change".into()); }
            if co.regions.len() < 2 { return Err("the country has no regions to entrust this to".into()); }
            p.cost.capital = 2.0;
            compare(w, data, c, r, &Rollout { local: on, ..r.clone() }, &mut p);
            if on { warn(&mut p, "regions_uneven"); }
        }
    }
    Ok(p)
}
fn gain(w: &World, c: CountryId, b: f64) -> f64 {
    let co = w.country(c);
    let d = &co.politics.delivery;
    let room = (0.3 * (0.35 + 0.65 * rollout::digital(co, w.date)) - d.built - d.boost).max(0.0);
    room * (1.0 - (-b / 0.004).exp())
}
fn spend(w: &mut World, c: CountryId, money: f64) {
    let co = w.country_mut(c);
    let gov = co.econ.gov;
    if let Some(to) = co.regions.iter().find(|r| r.id == co.capital).and_then(|r| r.econ.small_acc) { co.econ.ledger.pay(gov, to, money, Flow::Program); }
}
fn done(w: &mut World, c: CountryId, key: &str, a: Args) -> Outcome { let cause = w.cause(Some(c), &format!("cause.politics.{key}"), a.clone(), false); Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null } }
fn remember(w: &mut World, c: CountryId, x: PersonId, weight: f64, key: &str, a: Args, cause: Option<CauseId>) { let m = Memory { cause, args: a, ..Memory::new(w.date, E::Country(c), weight, key) }; w.person_mut(x).memories.push(m); }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let (c, data, date) = (cmd.actor, ctx.data, w.date);
    let home = E::Country(c);
    let check = preview(w, ctx, cmd)?;
    let k = government::weight(w.country(c));
    let kind = cmd.action.trim_start_matches("politics.");
    let r = if matches!(kind, "replace_staff" | "digitize") { None } else { Some(target(w, cmd)?.clone()) };
    let title = r.as_ref().map_or(String::new(), |r| r.title.clone());
    let edit = |w: &mut World, f: &dyn Fn(&mut Rollout)| if let Some(x) = r.as_ref().and_then(|r| w.country_mut(c).politics.delivery.list.iter_mut().find(|x| x.law == r.law)) { f(x) };
    Ok(match kind {
        "expedite" => { let on = cmd.flag("on"); edit(w, &|x| x.priority = on); done(w, c, if on { "expedited" } else { "unexpedited" }, args! {"title" => title}) }
        "envoy" => {
            let who = cmd.params.get("person").filter(|v| !v.is_null() && v.as_str() != Some("")).map(|_| cmd.person(w, "person")).transpose()?;
            edit(w, &|x| x.envoy = who);
            let Some(x) = who else { return Ok(done(w, c, "envoy_gone", args! {"title" => title})) };
            let out = done(w, c, "envoy", args! {"who" => E::Person(x), "title" => title.clone()});
            remember(w, c, x, 0.3, "memory.made_envoy", args! {"title" => title.clone()}, out.cause);
            let boss = government::valid(w, c, w.country(c).politics.holder(r.as_ref().and_then(|r| r.office).unwrap_or(Office::Interior)));
            if let Some(b) = boss { remember(w, c, b, -0.18, "memory.envoy_over_me", args! {"who" => E::Person(x), "title" => title}, out.cause); }
            out
        }
        "rollout_money" => { let m = check.cost.money; edit(w, &|x| x.extra += m); spend(w, c, m); done(w, c, "rollout_money", args! {"title" => title}) }
        "inspect" => {
            let r = r.clone().expect("checked above");
            spend(w, c, check.cost.money);
            let (head, skill) = auditor(w, data, c);
            let budget: f64 = r.steps.iter().filter_map(|s| match s { RollStep::Measure { full: LawOp::Program { budget, .. }, .. } => Some(*budget), _ => None }).sum::<f64>() * w.country(c).econ.m.gdp * date.months_since(r.since).max(1) as f64 / 12.0;
            let boss = government::valid(w, c, r.envoy.or(w.country(c).politics.holder(r.office.unwrap_or(Office::Interior))));
            let friends = match (head, boss) { (Some(h), Some(b)) => w.person(h).opinion_of(E::Person(b)).max(0.0) * (1.0 - w.person(h).traits.integrity), _ => 0.0 };
            let seen = r.stolen * (skill * 1.25 * (1.0 - friends)).min(1.0);
            let share = if budget > 0.0 { (seen / budget).min(1.0) } else { 0.0 };
            edit(w, &|x| { x.audited = Some(date); x.told = x.done; x.gossip = 0.0; });
            let real = (r.done * 100.0).round();
            let mut out = done(w, c, "inspected", args! {"title" => title.clone(), "done" => real, "told" => (r.told * 100.0).round(), "stolen" => json!(seen)});
            out.data = json!({"done": r.done, "told": r.told, "stolen": seen, "share": share});
            if share > 0.06 {
                let who = boss.map_or(home, E::Person);
                let part = 2.0 * share * skill;
                if let Some(b) = boss.filter(|b| w.person(*b).traits.integrity < 0.62) {
                    let x = w.person_mut(b);
                    let known = vec![E::Agency(c, 4), home];
                    if let Some(s) = x.secrets.iter_mut().find(|s| s.key == "embezzlement") { for e in known { if !s.known_by.contains(&e) { s.known_by.push(e); } } }
                    else { x.secrets.push(Secret { key: "embezzlement".into(), args: args! {"year" => date.year()}, severity: (0.45 + part).min(0.95), known_by: known, public: false, fake: false }); }
                }
                let co = w.country_mut(c);
                let s = &mut co.services.pressure.scandal;
                *s = (*s + 0.4 * part).min(1.0);
                w.emit(Event::new("politics.audit_theft", (36.0 + 60.0 * share).min(70.0) * k).country(c).entity(who).cause(out.cause.unwrap_or_default()).args(args! {"country" => home, "who" => who, "title" => title, "share" => (share * 100.0).round(), "stolen" => json!(seen)}));
            } else {
                w.emit(Event::new("politics.audit_report", 26.0 * k).country(c).cause(out.cause.unwrap_or_default()).args(args! {"country" => home, "title" => title, "done" => real, "told" => (r.told * 100.0).round()}).secret(vec![c]));
            }
            out
        }
        "replace_staff" => {
            let o = Office::parse(cmd.str("office")?).unwrap_or(Office::Interior);
            let head = match o { Office::Finance => heads_of(w, c)[4], Office::Interior => heads_of(w, c)[3], Office::Defense => heads_of(w, c)[6], _ => None };
            let out = done(w, c, "staff_replaced", args! {"office" => format!("#office.{}", o.id())});
            let cause = out.cause.unwrap_or_default();
            if let Some(h) = head { w.person_mut(h).employer = None; remember(w, c, h, -0.7, "memory.purged_office", args! {"office" => format!("#office.{}", o.id())}, out.cause); }
            let d = &mut w.country_mut(c).politics.delivery;
            d.wound += 0.045;
            for r in d.list.iter_mut().filter(|r| r.office == Some(o)) { r.touch *= 0.35; }
            w.impact(E::Group(c, GroupKind::PublicServants.i() as u8), -0.25, 0.0, cause);
            w.emit(Event::new("politics.staff_replaced", 38.0 * k).country(c).cause(cause).args(args! {"country" => home, "office" => format!("#office.{}", o.id())}));
            out
        }
        "digitize" => {
            let g = gain(w, c, cmd.num("budget")?.clamp(0.0002, 0.01));
            spend(w, c, check.cost.money);
            w.country_mut(c).politics.delivery.boost += g;
            done(w, c, "digitized", args! {})
        }
        _ => { let on = cmd.flag("on"); edit(w, &|x| x.local = on); done(w, c, if on { "entrusted" } else { "taken_back" }, args! {"title" => title}) }
    })
}

pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let co = w.country(c);
    let d = &co.politics.delivery;
    let mut out = vec![];
    if (w.date.0 + 5 * c.0 as i32) % if co.full() { 6 } else { 12 } != 0 { return out; }
    let cand = |action: &str, params: Value, value: &[(&str, f64)], key: &str, args: Args| Candidate { action: action.into(), params, value: value.iter().map(|(k, v)| (k.to_string(), *v)).collect(), key: key.into(), args };
    let calm = co.econ.m.bond_yield < 0.09 && co.econ.m.reserves > 0.0;
    if calm && gain(w, c, 0.0015) > 0.035 && rollout::digital(co, w.date) > 0.3 { out.push(cand("politics.digitize", json!({"budget": 0.0015}), &[("growth", 0.12 + gain(w, c, 0.0015)), ("stability", 0.1)], "why.ai.slow_state", args! {})); }
    let honest = co.policy(ctx.data.policy("anticorruption"));
    if let Some(r) = d.list.iter().filter(|r| r.theft > 0.12 && r.audited.is_none_or(|a| w.date.months_since(a) > 24)).max_by(|a, b| a.stolen.total_cmp(&b.stolen).then(b.law.0.cmp(&a.law.0))) {
        out.push(cand("politics.inspect", json!({"law": r.law}), &[("wealth", 0.3 * honest), ("stability", 0.2 * honest), ("power", -0.1)], "why.ai.theft", args! {"title" => r.title.clone()}));
    }
    out
}

pub fn view(w: &World, ctx: &Ctx, c: CountryId, sees: bool, knows: bool, lang: &str) -> Value {
    let data = ctx.data;
    let co = w.country(c);
    let d = &co.politics.delivery;
    let able = &w.late().country(c).politics.delivery;
    let t = |k: &str| data.text(lang, k).to_string();
    let person = |p: Option<PersonId>| government::valid(w, c, p).map(|p| json!({"id": p, "name": w.person(p).called(lang)}));
    let band = |x: f64| ["poor", "weak", "fair", "good", "excellent"][match x { x if x < 0.3 => 0, x if x < 0.45 => 1, x if x < 0.62 => 2, x if x < 0.8 => 3, _ => 4 }];
    let mut v = json!({"capacity": able.capacity, "grade": band(able.capacity), "grade_name": t(&format!("delivery.grade.{}", band(able.capacity))), "parts": able.parts.iter().filter(|x| x.1.abs() > 0.002).map(|(k, x)| json!({"id": k, "name": t(&format!("delivery.part.{k}")), "value": x})).collect::<Vec<_>>(), "digital": able.digital, "building": d.boost, "urgent_max": URGENT});
    if !sees { return v; }
    let list: Vec<Value> = d.list.iter().rev().map(|r| {
        let shown = if knows { r.done } else { r.told };
        let fresh = r.audited.is_some_and(|a| w.date.months_since(a) < 6);
        let open = knows || fresh || r.told - r.done < 0.1;
        let ratio = if r.done > 0.0 { shown / r.done } else { 1.0 };
        let steps: Vec<Value> = r.steps.iter().map(|s| {
            let done = (r.reach(s.need()) * ratio).min(1.0);
            match s {
                RollStep::Policy { policy, from, to, .. } => { let p = &data.policies[data.policy(policy).i()]; let now = from + (to - from) * done; json!({"kind": "policy", "id": policy, "name": if lang == "pl" { &p.name_pl } else { &p.name_en }, "from": crate::laws::format_value(data, lang, p, *from), "now": crate::laws::format_value(data, lang, p, now), "to": crate::laws::format_value(data, lang, p, *to), "done": done}) }
                RollStep::Measure { full, .. } => json!({"kind": "measure", "name": crate::laws::describe_ops_for(w, data, Some(c), lang, std::slice::from_ref(full)).join("; "), "done": done}),
                RollStep::Institution { institution, .. } => { let x = data.book.institution(institution); let i = co.institutions.list.get(institution); let t = i.map_or(1.0, |i| i.until.map_or(1.0, |u| (w.date.months_since(i.since) as f64 / u.months_since(i.since).max(1) as f64).clamp(0.0, 1.0))); json!({"kind": "institution", "id": institution, "name": x.map_or(institution.as_str(), |x| if lang == "pl" { &x.name_pl } else { &x.name_en }), "done": t}) }
            }
        }).collect();
        let drags: Vec<Value> = r.drags.iter().filter(|x| open || x.value > 0.0).map(|x| json!({"id": x.key, "name": t(&x.key), "value": x.value, "who": x.who, "who_name": x.who.map(|e| w.name(data, e, lang))})).collect();
        json!({"law": r.law, "title": r.title, "since": r.since, "office": r.office.map(|o| o.id()), "office_name": r.office.map(|o| t(&format!("office.{}", o.id()))), "minister": r.office.and_then(|o| person(co.politics.holder(o))),
            "done": shown, "ceiling": if open { r.ceiling } else { 1.0 }, "months_left": if open { months_left(r, r.speed, r.ceiling).round() } else { ((1.0 - shown) * 8.0).round() }, "stuck": open && r.stuck >= 3, "verified": fresh || knows, "audited": r.audited,
            "priority": r.priority, "local": r.local, "envoy": person(r.envoy), "extra": r.extra, "cost": r.cost, "steps": steps, "drags": drags, "lost": if knows { Some(r.stolen) } else { None }, "programme": r.steps.iter().any(|s| matches!(s, RollStep::Measure { full: LawOp::Program { .. }, .. }))})
    }).collect();
    v["list"] = json!(list);
    v
}
pub fn estimate(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Value {
    let Some(r) = rollout::sketch(w, data, c, ops) else { return Value::Null };
    let (speed, ceiling, drags) = rollout::pace(w, data, c, &r, &heads_of(w, c));
    json!({"months": months_left(&r, speed, ceiling).round(), "ceiling": ceiling, "office": r.office.map(|o| o.id()), "why": drags.iter().find(|d| d.value < 0.0).map(|d| d.key.clone())})
}
