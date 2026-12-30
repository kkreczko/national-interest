use crate::rules::{Rules, rules};
use super::{book::*, facts, moves::{self, Launch, launch}, rise, spread};
use super::view::known;
use crate::{make::*, ops::{self, agency_head}};
use ni_core::prelude::*;
use EntityRef as E;

pub const TOOLS: [&str; 5] = ["platforms", "shutdown", "licence", "arrest", "lift"];
pub const ANSWERS: [&str; 4] = ["facts", "deny", "admit", "blame"];
pub const DEALS: [&str; 3] = ["fund", "warn", "stop"];

pub fn owns(a: &str) -> bool { a.starts_with("people.info_") }

pub fn actions() -> Vec<ActionDef> {
    let first = ["good_times", "enemy_gates", "leader_cult", "victory_near", "peace_now"];
    let own: Vec<&str> = first.into_iter().chain(STORIES.into_iter().filter(|k| !first.contains(k))).collect();
    let fixed = |id: &str, o: &[&str]| param(id, ParamKind::Choice { options: o.iter().map(|x| x.to_string()).collect() });
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let entity = |v: &[&str]| ParamKind::Entity { kinds: v.iter().map(|x| x.to_string()).collect() };
    let story = || param("story", num(0.0, 4e9, "index"));
    let budget = || optional("budget", num(0.0, 1e6, "money"));
    let months = || optional("months", num(1.0, 60.0, "months"));
    let level = || param("level", num(0.0, 1.0, "level"));
    let act = |id: &str, secret: bool, p: Vec<ParamDef>| action(&format!("people.info_{id}"), "people", secret, p);
    vec![
        act("campaign", false, vec![fixed("story", &own), optional("country", ParamKind::Country), optional("subject", entity(&["country", "person", "party", "region"])), budget(), months()]),
        act("rebut", false, vec![story(), fixed("how", &ANSWERS), optional("country", ParamKind::Country)]),
        act("censor", false, vec![fixed("tool", &TOOLS), optional("level", num(0.0, 1.0, "level")), optional("region", ParamKind::Region), optional("media", entity(&["media"])), months()]),
        act("checkers", false, vec![level()]),
        act("trolls", true, vec![level()]),
        act("amplify", true, vec![story(), optional("country", ParamKind::Country), budget(), months()]),
        act("trace", true, vec![story()]),
        act("expose", false, vec![story()]),
        act("outlet", true, vec![param("media", entity(&["media"])), fixed("how", &DEALS), budget()]),
    ]
}

struct Order { story: Option<u32>, country: CountryId, budget: f64, months: i32 }
fn order(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Order, String> {
    let rule = &rules(ctx.data).info_act;
    let a = cmd.actor;
    let gdp = w.country(a).econ.m.gdp.max(1.0);
    let country = if cmd.params.get("country").is_some_and(|v| !v.is_null()) { cmd.country(ctx.data, "country")? } else { a };
    let budget = cmd.opt_num("budget", rule.budget[0] * gdp).max(0.0);
    if budget > gdp * rule.budget[1] { return Err("that is more than the information budget can carry".into()); }
    let story = match cmd.params.get("story") { Some(Value::Number(n)) => Some(n.as_u64().ok_or("unknown story")? as u32), _ => None };
    if let Some(s) = story { if w.info.find(s).is_none() { return Err("this story no longer circulates".into()); } }
    Ok(Order { story, country, budget, months: cmd.opt_num("months", rule.months[0]).clamp(1.0, rule.months[1]) as i32 })
}
fn told(w: &World, a: CountryId, o: &Order, rs: &'static Rules) -> Result<Narrative, String> {
    let rule = &rs.info_act;
    let n = w.info.find(o.story.ok_or("point to a story")?).ok_or("this story no longer circulates")?;
    if n.spot(a).is_none_or(|s| s.reach < rule.told_from) && !w.info.campaigns.iter().any(|c| c.actor == a && c.story == n.id) { return Err("nobody in our country repeats this story".into()); }
    Ok(n.clone())
}
fn outlet(w: &World, cmd: &Command) -> Result<(CountryId, u8), String> { match cmd.entity("media")? { E::Media(c, i) if w.countries.get(c.i()).is_some_and(|x| x.media.len() > i as usize) => Ok((c, i)), _ => Err("unknown newsroom".into()) } }
fn region(w: &World, ctx: &Ctx, cmd: &Command) -> Result<RegionId, String> {
    let r = cmd.entity("region").ok().and_then(|e| if let E::Region(r) = e { Some(r) } else { None }).or_else(|| cmd.str("region").ok().and_then(|s| ctx.data.find_region(s))).or_else(|| cmd.num("region").ok().map(|x| RegionId(x as u16))).ok_or("choose a region")?;
    if w.region_loc.get(r.i()).is_some_and(|x| x.0 == cmd.actor) { Ok(r) } else { Err("this region is not ours".into()) }
}
fn theme(w: &World, ctx: &Ctx, cmd: &Command, h: &facts::Here, k: &Kind, c: CountryId) -> Result<rise::Theme, String> {
    let given = cmd.entity("subject").ok().or_else(|| cmd.country(ctx.data, "subject").ok().map(E::Country));
    if let Some(e) = given { if moves::fits(w, k, e, c) { return Ok(rise::Theme { subject: e, other: None, faith: None }); } if !matches!(k.subject.as_str(), "government" | "elites" | "banks" | "institution" | "faith") { return Err("this story cannot be told about them".into()); } }
    rise::theme(w, ctx.data, k, h, c).ok_or("there is nobody to tell this story about".into())
}
pub fn hand(w: &World, a: CountryId) -> Option<PersonId> { agency_head(w, a, 0).filter(|p| *p != w.country(a).politics.leader()) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let rs = rules(ctx.data);
    let rule = &rs.info_act;
    let a = cmd.actor;
    let d = ctx.data;
    let b = book(d);
    let o = order(w, ctx, cmd)?;
    let mut out = Preview::default();
    let free = policy(w, d, a, "press_freedom");
    let land = w.info.land(a);
    match cmd.action.trim_start_matches("people.info_") {
        "campaign" => {
            let i = b.find(cmd.str("story")?).filter(|i| !b.kinds[*i].tell).ok_or("unknown story")?;
            let k = &b.kinds[i];
            let h = facts::one(w, d, o.country);
            let t = theme(w, ctx, cmd, &h, k, o.country)?;
            if o.country == a && k.side < 0.0 && matches!(k.subject.as_str(), "government" | "leader") { return Err("a government does not campaign against itself".into()); }
            if o.country != a && t.subject == E::Country(a) && k.toward < 0.0 { return Err("we would be telling this story against ourselves".into()); }
            out.cost.money = o.budget;
            out.cost.capital = if o.country == a { rule.capital[0] } else { rule.capital[1] };
            let s = moves::force(w, a, o.country, o.budget, rs);
            let truth = rise::truth(w, k, &h, &t, rs);
            let p = spread::Push { media: s * if o.country == a { rule.push[0] } else { rule.push[1] }, social: s * rule.push[2] };
            let sd = if o.country == a || k.side < 0.0 { k.side } else { 0.0 };
            out.effects.insert("info_reach".into(), spread::forecast(k, &h, sd, whole(&h.facts, &k.when), truth, rule.claim, p, o.months.min(rule.shown_months), rs));
            if truth < rule.warn_truth { out.warnings.push("warn.people.info_groundless".into()); }
            if o.country != a { out.warnings.push("warn.people.info_open".into()); }
            if matches!(k.id.as_str(), "newcomers" | "faith_scapegoat") { out.warnings.push("warn.people.info_scapegoat".into()); }
        }
        "rebut" => {
            let n = told(w, a, &o, rs)?;
            let how = cmd.str("how")?;
            if !ANSWERS.contains(&how) { return Err("unknown reply".into()); }
            if b.kind(&n.kind).tell { return Err("this is already a reply to another story".into()); }
            if how == "blame" && o.country == a { return Err("say which country is to blame".into()); }
            if how != "admit" && n.origin == E::Country(a) { return Err("this is our own story".into()); }
            out.cost.capital = match how { "facts" => rule.answer_capital[0], "deny" => rule.answer_capital[1], "admit" => rule.answer_capital[2], _ => rule.answer_capital[3] };
            if how == "deny" { out.warnings.push("warn.people.info_denial".into()); }
            if how == "blame" { out.warnings.push("warn.people.info_blame".into()); }
            if how == "facts" { let h = facts::one(w, d, a); let e = if n.spot(a).is_some_and(|s| s.lived > rule.answer_grounded) { "warn.people.info_grounded" } else { "warn.people.info_can_rebut" }; out.warnings.push(e.into()); out.effects.insert("trust".into(), rule.answer_trust * h.check); }
        }
        "censor" => {
            let l = cmd.opt_num("level", rule.level).clamp(0.0, 1.0);
            let grip = 1.0 + rule.grip * free;
            match cmd.str("tool")? {
                "platforms" => { out.cost.capital = grip * l * rule.platforms[0]; out.effects.insert("info_digital".into(), -rule.platforms[1] * l * facts::internet(w, d, a)); }
                "shutdown" => { let r = region(w, ctx, cmd)?; let k = w.region(r).pop.total() / w.country(a).population().max(1e-9); out.cost.capital = grip * (rule.shutdown[0] + rule.shutdown[1] * k) * l; out.effects.insert("info_digital".into(), -rule.shutdown[2] * l * k * facts::internet(w, d, a)); }
                "licence" => { let (c, i) = outlet(w, cmd)?; if c != a { return Err("we can only take away licences in our own country".into()); } if land.is_some_and(|l| l.revoked.iter().any(|x| x.0 == i)) { return Err("this newsroom has already lost its licence".into()); } out.cost.capital = rule.licence[0] + rule.licence[1] * free * w.country(a).media[i as usize].reach.min(1.0) * (rule.licence[2] + policy(w, d, a, "judicial_independence")); out.losers.push((E::Media(a, i), rule.licence[3], "why.people.censorship".into())); }
                "arrest" => { let (c, i) = outlet(w, cmd)?; if c != a { return Err("we can only arrest journalists in our own country".into()); } let j = bold(w, a, i).ok_or("this newsroom has no journalists left")?; out.cost.capital = rule.arrest[0] + rule.arrest[1] * free; out.losers.push((E::Person(j), rule.arrest[2], "why.people.censorship".into())); out.losers.push((E::Media(a, i), rule.arrest[3], "why.people.censorship".into())); }
                "lift" => { if land.is_none_or(|l| l.block <= 0.0 && l.shutdowns.is_empty() && l.revoked.is_empty() && l.silenced <= 0.0) { return Err("no restrictions are in force".into()); } return Ok(out); }
                _ => return Err("unknown tool".into()),
            }
            out.effects.insert("trust".into(), -rule.trust_shown[0] * l * (rule.trust_shown[1] + rule.trust_shown[2] * free));
            out.warnings.push("warn.people.info_backlash".into());
            if free > rule.warn_free { out.warnings.push("warn.people.info_reputation".into()); }
        }
        "checkers" | "trolls" => {
            let l = cmd.num("level")?.clamp(0.0, 1.0);
            let trolls = cmd.action.ends_with("trolls");
            let now = land.map_or(0.0, |x| if trolls { x.trolls_goal } else { x.checkers_goal });
            out.cost.money = l * moves::price(w, a, rs) * if trolls { rs.moves.house_cost[0] } else { rs.moves.house_cost[1] };
            if trolls { out.cost.covert = rule.trolls[0] * (l - now).max(0.0) + if l > 0.0 { rule.trolls[1] } else { 0.0 }; out.warnings.push("warn.people.info_trolls".into()); out.required.extend(hand(w, a)); } else { out.cost.capital = rule.checkers * (l - now).max(0.0); }
        }
        "amplify" => {
            let n = w.info.find(o.story.ok_or("point to a story")?).ok_or("this story no longer circulates")?;
            let target = if o.country != a { o.country } else { n.home };
            if target == a { return Err("point to a story that circulates abroad".into()); }
            let s = n.spot(target).ok_or("this story has not reached that country")?;
            let k = b.kind(&n.kind);
            if n.subject == E::Country(a) && k.toward < 0.0 { return Err("we would be telling this story against ourselves".into()); }
            let h = facts::one(w, d, target);
            out.cost.money = o.budget;
            out.cost.covert = rule.amplify;
            let f = moves::force(w, a, target, o.budget, rs);
            out.effects.insert("info_reach".into(), spread::forecast(k, &h, spread::side(k, n, target), s.lived, n.truth, n.claim, spread::Push { media: f * rs.moves.covert[0], social: f * rs.moves.covert[1] }, o.months.min(rule.shown_months), rs).max(s.reach));
            out.effects.insert("info_risk".into(), 1.0 - (1.0 - moves::risk(w, d, a, target, o.budget, h.check, "amplify")).powi(o.months.min(rule.shown_months)));
            out.required.extend(hand(w, a));
        }
        "trace" => {
            let n = told(w, a, &o, rs)?;
            if n.known_to.contains(&a) { return Err("we already know who is behind it".into()); }
            out.cost.covert = rule.trace;
            out.success = Some(clamp01(rule.trace_shown[0] + rule.trace_shown[1] * w.country(a).services.counter));
        }
        "expose" => {
            let n = told(w, a, &o, rs)?;
            if !known(w, Viewer { country: Some(a), omniscient: false }, &n) || !w.info.campaigns.iter().any(|c| c.story == n.id && c.actor != a && c.target == a && c.exposed.is_none() && !matches!(c.mode.as_str(), "open" | "state")) { return Err("we have no proof that a foreign service is behind it".into()); }
            out.cost.capital = 1.0;
            out.warnings.push("warn.people.diplomatic".into());
        }
        "outlet" => {
            let (c, i) = outlet(w, cmd)?;
            let m = &w.country(c).media[i as usize];
            match cmd.str("how")? {
                "fund" => { if o.budget <= 0.0 { return Err("give an amount".into()); } out.cost.money = o.budget; out.cost.covert = if c == a { rule.fund[0] } else { rule.fund[1] }; out.success = Some(ops::chance(offer(w, a, c, m, o.budget, rs), rs)); }
                "warn" => { if c != a { return Err("we can only put pressure on newsrooms in our own country".into()); } out.cost.capital = rule.warn[0] + rule.warn[1] * free; out.success = Some(ops::chance(rule.press[0] - rule.press[1] * m.independence * (rule.press[2] + rule.press[3] * free), rs)); out.warnings.push("warn.people.info_backlash".into()); }
                "stop" => { if !w.ties.of(E::Media(c, i)).any(|t| t.kind == TieKind::Funds && t.to == E::Country(a)) { return Err("we do not pay this newsroom".into()); } }
                _ => return Err("unknown reply".into()),
            }
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(out)
}
fn offer(w: &World, a: CountryId, c: CountryId, m: &MediaOutlet, budget: f64, rs: &'static Rules) -> f64 { let rule = &rs.info_act; rule.offer[0] + rule.offer[1] * (1.0 + ops::fx(w, a, c, budget) / (moves::price(w, c, rs) * (rule.offer[2] + m.reach))).ln() - rule.offer[3] * m.independence - rule.offer[4] * m.quality }
fn bold(w: &World, c: CountryId, i: u8) -> Option<PersonId> { w.country(c).media[i as usize].journalists.iter().copied().filter(|p| w.person(*p).active()).max_by(|x, y| { let f = |p: &PersonId| { let p = w.person(*p); p.traits.courage + p.traits.integrity - p.opinion_of(E::Country(c)) }; f(x).total_cmp(&f(y)).then(y.cmp(x)) }) }

fn statement(w: &mut World, d: &GameData, a: CountryId) {
    let rule = &rules(d).info_act;
    let h = super::facts::one(w, d, a);
    let Some(s) = w.info.list.last_mut().and_then(|n| n.spot_mut(a)) else { return };
    for g in 0..10 { s.belief[g] = rule.statement[0] + rule.statement[1] * h.approval[g] * h.trust; }
    s.reach = (0..10).map(|g| h.size[g] * s.belief[g]).sum();
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.info_act;
    super::fit(w, ctx.data);
    let a = cmd.actor;
    let now = w.date;
    let d = ctx.data;
    let b = book(d);
    let o = order(w, ctx, cmd)?;
    let verb = cmd.action.trim_start_matches("people.info_").to_string();
    let done = |w: &mut World, key: &str, args: Args, secret: bool| { let c = w.cause(Some(a), &format!("cause.people.info_{key}"), args.clone(), secret); Outcome { args, ..Outcome::ok(&format!("result.people.info_{key}"), c) } };
    match verb.as_str() {
        "campaign" => {
            let k = &b.kinds[b.find(cmd.str("story")?).ok_or("unknown story")?];
            let h = facts::one(w, d, o.country);
            let t = theme(w, ctx, cmd, &h, k, o.country)?;
            let truth = rise::truth(w, k, &h, &t, rs);
            let subject = t.subject;
            let id = rise::born(w, rise::Birth { kind: k.id.clone(), home: o.country, theme: t, truth, origin: E::Country(a), hidden: false, claim: rule.claim, event: None, against: None, denial: false }, rs);
            let mode = if o.country == a && policy(w, d, a, "state_media") > rule.state_from { "state" } else { "open" };
            launch(w, ctx, Launch { actor: a, target: o.country, story: id, mode, monthly: o.budget, months: o.months, op: None });
            if o.country == a { w.info.lands[a.i()].told.insert(format!("own.{}", k.id), now); }
            let args = args! {"story" => format!("#story.info.{}", k.id), "country" => E::Country(o.country), "subject" => subject, "actor" => E::Country(a)};
            let out = done(w, "campaign", args.clone(), false);
            ops::public_event(w, &if o.country == a { vec![a] } else { vec![o.country, a] }, "people.info_campaign", if o.country == a { rule.loud_campaign[0] } else { rule.loud_campaign[1] }, args, &[subject], out.cause);
            Ok(Outcome { data: json!({"story": id}), ..out })
        }
        "rebut" => {
            let n = told(w, a, &o, rs)?;
            let how = cmd.str("how")?.to_string();
            let k = b.kind(&n.kind);
            let mut args = rise::args(&n);
            args.insert("how".into(), json!(format!("#choice.info_rebut.how.{how}")));
            match how.as_str() {
                "admit" => {
                    if let Some(s) = w.info.find_mut(n.id).and_then(|n| n.spot_mut(a)) { s.tired.iter_mut().for_each(|x| *x = clamp01(*x + rule.admit[0])); s.belief.iter_mut().for_each(|x| *x *= rule.admit[1]); s.hushed = 0.0; s.leak = 0.0; }
                }
                "blame" => {
                    let real = w.info.campaigns.iter().any(|c| c.actor == o.country && c.target == a && c.story == n.id);
                    let t = rise::Theme { subject: E::Country(o.country), other: None, faith: None };
                    args.insert("subject".into(), json!(E::Country(o.country)));
                    rise::born(w, rise::Birth { kind: "foreign_meddling".into(), home: a, theme: t, truth: if real { rule.blame_truth[0] } else { rule.blame_truth[1] }, origin: E::Country(a), hidden: false, claim: rule.claim, event: None, against: Some(n.id), denial: !real }, rs);
                    statement(w, d, a);
                }
                _ => {
                    let deny = how == "deny";
                    let t = rise::Theme { subject: n.subject, other: n.other, faith: n.faith };
                    let truth = 1.0 - n.truth;
                    rise::born(w, rise::Birth { kind: "rebuttal".into(), home: a, theme: t, truth: if deny { truth } else { truth.max(rule.rebut[0]) }, origin: E::Country(a), hidden: false, claim: if deny { rule.rebut[1] } else { rule.rebut[2] }, event: None, against: Some(n.id), denial: deny && n.truth > rule.rebut[3] }, rs);
                    statement(w, d, a);
                }
            }
            let out = done(w, "rebut", args.clone(), false);
            if let (true, Some(cause)) = (how == "admit" && k.side < 0.0, out.cause) { for g in GroupKind::ALL { w.impact(E::Group(a, g.i() as u8), -rule.admit_groups, 0.0, cause); } }
            ops::public_event(w, &[a], "people.info_rebut", rule.loud_rebut, args, &[n.subject], out.cause);
            Ok(out)
        }
        "censor" => {
            let l = cmd.opt_num("level", rule.level).clamp(0.0, 1.0);
            let tool = cmd.str("tool")?.to_string();
            let mut args = args! {"tool" => format!("#choice.info_censor.tool.{tool}"), "country" => E::Country(a)};
            let mut entity = E::Country(a);
            let mut jailed = None;
            match tool.as_str() {
                "platforms" => { let z = &mut w.info.lands[a.i()]; if z.block <= 0.0 { z.block_since = Some(now); z.bypass = 0.0; } z.block = l; }
                "shutdown" => { let r = region(w, ctx, cmd)?; entity = E::Region(r); let until = now.plus(cmd.opt_num("months", rule.cut_months[0]).clamp(1.0, rule.cut_months[1]) as i32); let z = &mut w.info.lands[a.i()]; z.shutdowns.retain(|s| s.0 != r); z.shutdowns.push((r, l, until)); }
                "licence" => { let (c, i) = outlet(w, cmd)?; entity = E::Media(c, i); w.info.lands[a.i()].revoked.push((i, rule.closed)); }
                "arrest" => { let (c, i) = outlet(w, cmd)?; let j = bold(w, c, i).ok_or("this newsroom has no journalists left")?; entity = E::Person(j); jailed = Some(j); let z = &mut w.info.lands[a.i()]; z.silenced = clamp01(z.silenced + rule.silenced); }
                _ => { let z = &mut w.info.lands[a.i()]; z.block = 0.0; z.block_since = None; z.shutdowns.clear(); z.revoked.clear(); z.silenced = 0.0; }
            }
            w.info.lands[a.i()].censored = (tool != "lift").then_some(now);
            args.insert("subject".into(), json!(entity));
            let out = done(w, if tool == "lift" { "lift" } else { "censor" }, args.clone(), false);
            let free = policy(w, d, a, "press_freedom");
            if let (Some(j), Some(cause)) = (jailed, out.cause) { ops::arrest(w, j, cause, rs); }
            if let (E::Media(..), Some(cause)) = (entity, out.cause) { w.impact(entity, -rule.feel_censored, 0.0, cause); }
            ops::public_event(w, &[a], if tool == "lift" { "people.info_lifted" } else { "people.info_censored" }, if tool == "lift" { rule.loud_censored[0] } else { rule.loud_censored[1] + rule.loud_censored[2] * free }, args, &[entity], out.cause);
            Ok(out)
        }
        "checkers" | "trolls" => {
            let l = cmd.num("level")?.clamp(0.0, 1.0);
            let z = &mut w.info.lands[a.i()];
            if verb == "trolls" { z.trolls_goal = l; if l > 0.0 && z.trolls_trail > rule.troll_trail[0] { z.trolls_trail = rule.troll_trail[1]; } } else { z.checkers_goal = l; }
            let args = args! {"level" => (l * 100.0).round()};
            Ok(done(w, &verb, args, verb == "trolls"))
        }
        "amplify" => {
            let id = o.story.ok_or("point to a story")?;
            let n = w.info.find(id).ok_or("this story no longer circulates")?.clone();
            let target = if o.country != a { o.country } else { n.home };
            launch(w, ctx, Launch { actor: a, target, story: id, mode: "amplify", monthly: o.budget, months: o.months, op: None });
            let mut args = rise::args(&n);
            args.insert("country".into(), json!(E::Country(target)));
            Ok(done(w, "amplify", args, true))
        }
        "trace" => {
            let n = told(w, a, &o, rs)?;
            let skill = rule.trace_skill[0] + rule.trace_skill[1] * w.country(a).services.counter;
            let found: Vec<usize> = (0..w.info.campaigns.len()).filter(|i| { let c = &w.info.campaigns[*i]; c.story == n.id && c.target == a && c.actor != a && c.traced.is_none() && !matches!(c.mode.as_str(), "open" | "state") }).collect();
            let mut hit = false;
            for i in found { w.info.campaigns[i].hazard += skill * rule.trace_step; if w.info.campaigns[i].hazard >= w.info.campaigns[i].limit { moves::trace(w, i, rs); hit = true; } }
            Ok(done(w, if hit { "trace" } else { "trace_none" }, rise::args(&n), true))
        }
        "expose" => {
            let n = told(w, a, &o, rs)?;
            let who = w.info.campaigns.iter().find(|c| c.story == n.id && c.actor != a && c.target == a && c.exposed.is_none() && c.traced.is_some()).map(|c| c.actor).ok_or("we have no proof that a foreign service is behind it")?;
            moves::expose(w, ctx, n.id, who, Some(a));
            let mut args = rise::args(&n);
            args.insert("actor".into(), json!(E::Country(who)));
            Ok(done(w, "expose", args, false))
        }
        "outlet" => {
            let (c, i) = outlet(w, cmd)?;
            let media = E::Media(c, i);
            let how = cmd.str("how")?.to_string();
            let args = args! {"media" => media, "country" => E::Country(c)};
            let m = w.country(c).media[i as usize].clone();
            let mut rng = ctx.rng("people.info.outlet", (c.0 as u64) << 8 | i as u64);
            let ok = match how.as_str() {
                "fund" => { let ok = rng.chance(ops::chance(offer(w, a, c, &m, o.budget, rs), rs)); if ok { ops::give(w, a, c, o.budget, GroupKind::MiddleClass, Flow::Other); w.ties.cut(media, |t| t.kind == TieKind::Funds && t.to == E::Country(a)); w.ties.add(Tie { from: media, to: E::Country(a), kind: TieKind::Funds, strength: rule.fund_tie, since: now, hidden: true, known_to: vec![a] }); } ok }
                "warn" => { let ok = rng.chance(ops::chance(rule.press[0] - rule.press[1] * m.independence * (rule.press[2] + rule.press[3] * policy(w, d, a, "press_freedom")), rs)); if ok { let x = &mut w.country_mut(c).media[i as usize]; x.independence = (x.independence - rule.press_step[0]).max(rule.press_step[1]); } else { ops::public_event(w, &[a], "people.info_pressure_out", rule.loud_pressure, args.clone(), &[media], None); } ok }
                _ => { w.ties.cut(media, |t| t.kind == TieKind::Funds && t.to == E::Country(a)); true }
            };
            Ok(done(w, &format!("outlet_{how}{}", if ok { "" } else { "_no" }), args, how != "warn"))
        }
        _ => Err(format!("unknown action {}", cmd.action)),
    }
}
