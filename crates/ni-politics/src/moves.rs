use crate::{appeal, brand, government, parties::{self, Seed}, support};
use ni_core::prelude::*;
use EntityRef as E;

pub const IDS: [&str; 10] = ["found_party", "merge", "campaign", "programme", "party_leader", "provoke_split", "poach", "register", "rename_party", "legalize"];
pub(crate) const AXES: [&str; 4] = ["econ", "social", "auth", "foreign"];
const OFFERS: [&str; 3] = ["money", "office", "conviction"];

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let party = || ParamKind::Entity { kinds: vec!["party".into()] };
    let person = || ParamKind::Entity { kinds: vec!["person".into()] };
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let issues: Vec<&str> = appeal::ISSUES.iter().map(|x| x.0).collect();
    let groups: Vec<&str> = GroupKind::ALL.iter().map(|g| g.id()).collect();
    vec![
        action("politics.found_party", "parties", false, vec![param("person", person()), param("kind", choice(&parties::KINDS)), optional("issue", choice(&issues)), optional("name", ParamKind::Text), optional("against", party()), optional("secret", ParamKind::Bool), optional("budget", num(0.0, 0.002, "gdp")), optional("insiders", ParamKind::Insiders)]),
        action("politics.merge", "parties", false, vec![param("party", party()), param("form", choice(&["merger", "list"]))]),
        action("politics.campaign", "parties", false, vec![param("topic", choice(&issues)), optional("region", ParamKind::Region), optional("group", choice(&groups)), optional("budget", num(0.0, 0.002, "gdp"))]),
        action("politics.programme", "parties", false, vec![param("axis", choice(&AXES)), param("direction", num(-1.0, 1.0, "direction"))]),
        action("politics.party_leader", "parties", false, vec![param("person", person())]),
        action("politics.rename_party", "parties", false, vec![optional("name", ParamKind::Text)]),
        action("politics.poach", "parties", false, vec![param("person", person()), param("offer", choice(&OFFERS)), optional("budget", num(0.0, 1e7, "money"))]),
        action("politics.provoke_split", "parties", true, vec![param("party", party()), optional("person", person()), param("budget", num(0.0, 0.002, "gdp")), optional("insiders", ParamKind::Insiders)]),
        action("politics.register", "parties", false, vec![param("party", party()), param("decision", choice(&["allow", "refuse", "ban"]))]),
        action("politics.legalize", "parties", false, vec![param("party", party())]),
    ]
}

fn party_of(w: &World, cmd: &Command, k: &str) -> Result<u8, String> {
    match cmd.entity(k)? { E::Party(c, i) if c == cmd.actor && w.country(c).politics.parties.get(i as usize).is_some_and(|q| q.dissolved.is_none()) => Ok(i), _ => Err("this is not an existing party in this country".into()) }
}
fn given(cmd: &Command, k: &str) -> bool { cmd.params.get(k).is_some_and(|v| !v.is_null() && v.as_str() != Some("")) }
fn mine(w: &World, c: CountryId) -> Result<u8, String> { government::lead(&w.country(c).politics).ok_or("the government has no party of its own".into()) }
fn region_of(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Option<RegionId>, String> {
    if !given(cmd, "region") { return Ok(None); }
    let r = match cmd.str("region") { Ok(s) => ctx.data.find_region(s).or(match s.parse() { Ok(E::Region(r)) => Some(r), _ => None }), Err(_) => cmd.num("region").ok().map(|x| RegionId(x as u16)) }.ok_or("unknown region")?;
    if w.region_loc.get(r.i()).is_none_or(|x| x.0 != cmd.actor) { return Err("this region does not belong to the country".into()); }
    Ok(Some(r))
}
fn group_of(cmd: &Command) -> Result<Option<usize>, String> { if !given(cmd, "group") { return Ok(None); } let s = cmd.str("group")?; GroupKind::ALL.iter().position(|g| g.id() == s).map(Some).ok_or("unknown group".into()) }
fn issue_of(cmd: &Command, k: &str) -> Result<Option<String>, String> { if !given(cmd, k) { return Ok(None); } let s = cmd.str(k)?; if appeal::ISSUES.iter().any(|x| x.0 == s) { Ok(Some(s.to_string())) } else { Err("unknown topic".into()) } }
fn insiders(w: &World, cmd: &Command) -> Vec<PersonId> {
    cmd.params.get("insiders").and_then(Value::as_array).into_iter().flatten().filter_map(|v| serde_json::from_value::<PersonId>(v.clone()).ok().or_else(|| match v.as_str().and_then(|s| s.parse().ok()) { Some(E::Person(p)) => Some(p), _ => None }).or_else(|| match serde_json::from_value::<E>(v.clone()) { Ok(E::Person(p)) => Some(p), _ => None })).filter(|p| w.people.get(p.i()).is_some_and(Person::active)).collect()
}
fn chief_of_services(w: &World, c: CountryId) -> Result<PersonId, String> { government::valid(w, c, w.country(c).politics.holder(Office::IntelligenceChief)).ok_or("this cannot be done quietly without an intelligence chief".into()) }
fn budget(w: &World, cmd: &Command, max: f64) -> (f64, f64) { let b = cmd.opt_num("budget", 0.0).clamp(0.0, max); (b, b * w.country(cmd.actor).econ.m.gdp) }
fn spend(w: &mut World, c: CountryId, money: f64, flow: Flow) -> f64 {
    let co = w.country_mut(c);
    let cap = co.regions.iter().position(|r| r.id == co.capital).unwrap_or(0);
    let gov = co.econ.gov;
    match co.regions.get(cap).and_then(|r| r.econ.small_acc) { Some(to) if money > 0.0 => co.econ.ledger.pay(gov, to, money, flow), _ => 0.0 }
}
fn funds(b: f64) -> f64 { (b / 0.0004).sqrt() * 0.2 }
fn ready(p: &Politics, key: &str, date: Date, months: i32) -> Result<(), String> { if p.anchors.get(key).is_some_and(|d| (date.0 as f64 - d) < months as f64) { Err("it is too early for another such move".into()) } else { Ok(()) } }

fn founding(w: &World, c: CountryId, x: PersonId, secret: bool, b: f64) -> f64 {
    let z = w.person(x);
    let t = &z.traits;
    let ours = z.opinion_of(E::Country(c));
    let place = z.party.and_then(|i| w.country(c).politics.parties.get(i as usize)).map_or(0.0, |q| 0.35 * t.loyalty + 0.2 * f64::from(q.leader == Some(x)) - view_distance(&q.views, &z.views));
    0.6 * ours + 0.5 * t.ambition + 0.35 * funds(b) * t.greed.max(0.3) - place - if secret { 0.35 * t.integrity } else { 0.0 } - 0.15
}
fn bought(w: &World, data: &GameData, c: CountryId, x: PersonId, to: u8, offer: &str, money: f64) -> f64 {
    let z = w.person(x);
    let t = &z.traits;
    let co = w.country(c);
    let income = co.econ.m.gdp / co.population().max(1.0);
    parties::temptation(w, data, c, x, to) + 0.25 * z.opinion_of(E::Country(c)) + match offer {
        "money" => (1.0 + money / (15.0 * income + 0.3 * z.wealth).max(1e-9)).ln().min(2.0) * 0.35 * t.greed * (1.3 - t.integrity),
        "office" => 0.12 + 0.3 * t.ambition,
        _ => 0.12 * (1.0 - t.greed),
    }
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let (co, date) = (w.country(c), w.date);
    let pol = &co.politics;
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("politics.") {
        "found_party" => {
            let x = cmd.person(w, "person")?;
            let kind = cmd.str("kind")?;
            if !parties::KINDS.contains(&kind) { return Err("unknown type of party".into()); }
            issue_of(cmd, "issue")?;
            if !parties::room(pol, ctx.data) { return Err("the political scene is already crowded".into()); }
            let z = w.person(x);
            if z.country != c || !z.active() { return Err("this person cannot found a party in this country".into()); }
            if pol.government.leader == x { return Err("the head of government already has a party".into()); }
            if given(cmd, "name") && !brand::allowed(ctx.data, cmd.str("name")?) { return Err("such a party really exists; choose another name".into()); }
            if given(cmd, "against") { party_of(w, cmd, "against")?; }
            let secret = cmd.flag("secret");
            let (b, money) = budget(w, cmd, 0.002);
            p.cost = Cost { capital: if secret { 6.0 } else { 10.0 }, money, covert: if secret { 4.0 } else { 0.0 } };
            p.required = vec![x];
            if secret { p.required.push(chief_of_services(w, c)?); warn(&mut p, "front_leak"); }
            else if b > 0.0 { warn(&mut p, "public_money"); }
            let will = founding(w, c, x, secret, b);
            p.success = Some(if will > 0.0 { 1.0 } else { 0.0 });
            p.effects.insert("will".into(), will);
            if will <= 0.0 { warn(&mut p, "person_refuses"); }
            if z.influence < 0.3 { warn(&mut p, "unknown_founder"); }
            p.effects.insert("polls".into(), start_share(w, ctx, c, x, b));
        }
        "merge" => {
            let (a, b) = (mine(w, c)?, party_of(w, cmd, "party")?);
            let form = cmd.str("form")?;
            if a == b || !pol.parties[b as usize].live() { return Err("this party cannot be merged with".into()); }
            if !["merger", "list"].contains(&form) { return Err("unknown form".into()); }
            if form == "list" && !pol.next_election.is_some_and(|n| (0..=12).contains(&n.months_since(date))) { return Err("a joint list can be drawn up at most a year before the election".into()); }
            if form == "list" && pol.parties[b as usize].list.is_some() { return Err("this party is already on a joint list".into()); }
            let will = parties::affinity(w, ctx.data, c, a, b, form);
            p.cost.capital = if form == "list" { 6.0 } else { 14.0 };
            p.success = Some(if will > 0.0 { 1.0 } else { 0.0 });
            p.effects.insert("will".into(), will);
            if will <= 0.0 { warn(&mut p, "party_refuses"); }
            if form == "merger" { warn(&mut p, "voters_lost"); }
        }
        "campaign" => {
            mine(w, c)?;
            issue_of(cmd, "topic")?.ok_or("choose a topic")?;
            region_of(w, ctx, cmd)?;
            group_of(cmd)?;
            let (b, money) = budget(w, cmd, 0.002);
            p.cost = Cost { capital: 5.0, money, covert: 0.0 };
            p.effects.insert("campaign_strength".into(), force(w, c, b));
            if b > 0.0 { warn(&mut p, "public_money"); p.effects.insert("legitimacy".into(), -tainted(co, ctx.data, b)); }
        }
        "programme" => {
            let i = mine(w, c)?;
            if !AXES.contains(&cmd.str("axis")?) { return Err("unknown axis of views".into()); }
            cmd.num("direction")?;
            ready(pol, "programme", date, 6)?;
            p.cost.capital = 8.0;
            let q = &pol.parties[i as usize];
            p.effects.insert("drift".into(), view_distance(&q.views, &q.core));
            if view_distance(&q.views, &q.core) > 0.05 { warn(&mut p, "core_voters"); }
        }
        "party_leader" => {
            let i = mine(w, c)?;
            let x = cmd.person(w, "person")?;
            if w.person(x).party != Some(i) || !w.person(x).active() { return Err("this person is not in the governing party".into()); }
            if pol.parties[i as usize].leader == Some(x) { return Err("this person already leads the party".into()); }
            p.cost.capital = 12.0;
            p.required = vec![x];
            if let Some(o) = government::valid(w, c, pol.parties[i as usize].leader) { p.losers.push((E::Person(o), -0.5, "why.dismissed".into())); }
        }
        "rename_party" => {
            let i = mine(w, c)?;
            if given(cmd, "name") && !brand::allowed(ctx.data, cmd.str("name")?) { return Err("such a party really exists; choose another name".into()); }
            if pol.parties[i as usize].former.last().is_some_and(|f| date.months_since(f.0) < 24) { return Err("the party changed its name recently".into()); }
            p.cost.capital = 8.0;
        }
        "poach" => {
            let (i, x) = (mine(w, c)?, cmd.person(w, "person")?);
            let z = w.person(x);
            let offer = cmd.str("offer")?;
            if !OFFERS.contains(&offer) { return Err("unknown offer".into()); }
            if z.country != c || !z.active() || !z.roles.contains(&Role::Mp) { return Err("this person does not sit in parliament".into()); }
            if z.party == Some(i) { return Err("this person is already in the governing party".into()); }
            if pol.parties.iter().any(|q| q.dissolved.is_none() && q.leader == Some(x)) { return Err("a party leader will not leave it for a job".into()); }
            let money = if offer == "money" { cmd.opt_num("budget", 0.0).max(0.0) } else { 0.0 };
            let will = bought(w, ctx.data, c, x, i, offer, money);
            p.cost = Cost { capital: if offer == "office" { 9.0 } else { 6.0 }, money, covert: 0.0 };
            p.required = vec![x];
            p.success = Some(if will > 0.0 { 1.0 } else { 0.0 });
            p.effects.insert("will".into(), will);
            if will <= 0.0 { warn(&mut p, "person_refuses"); }
            if offer == "money" { warn(&mut p, "bribe"); }
        }
        "provoke_split" => {
            let i = party_of(w, cmd, "party")?;
            let q = &pol.parties[i as usize];
            if !q.live() || q.seats < 2 { return Err("there is nobody to set at odds in this party".into()); }
            if government::lead(pol) == Some(i) { return Err("you do not split your own party from within".into()); }
            if ready(pol, &format!("wedge/{i}"), date, 6).is_err() { return Err("this party is on its guard; wait a while".into()); }
            let crowd: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.active()).map(|x| x.id).collect();
            let pick = if given(cmd, "person") { Some(cmd.person(w, "person")?) } else { None };
            let f = parties::faction(w, ctx.data, c, i, &crowd, pick).ok_or("there is nobody in this party to lead a split")?;
            if pick.is_some_and(|x| x != f.head) { return Err("this person cannot lead a split in this party".into()); }
            let (b, money) = budget(w, cmd, 0.002);
            p.cost = Cost { capital: 3.0, money, covert: 5.0 };
            p.required = vec![chief_of_services(w, c)?, f.head];
            p.success = Some((q.rift + wedge(w, &f, b)).min(1.0));
            p.effects.insert("tension".into(), wedge(w, &f, b));
            warn(&mut p, "front_leak");
        }
        "register" => {
            let i = party_of(w, cmd, "party")?;
            let q = &pol.parties[i as usize];
            let what = cmd.str("decision")?;
            let free = pol.regime.democratic();
            let share = share_of(pol, i);
            match what {
                "allow" | "refuse" if q.pending.is_none() => return Err("this party is not waiting for registration".into()),
                "allow" => p.cost.capital = if parties::closed(co, ctx.data) { 4.0 } else { 0.0 },
                "refuse" | "ban" => {
                    if what == "ban" && !q.live() { return Err("this party cannot be banned now".into()); }
                    if pol.governing(i) { return Err("a governing party cannot be banned".into()); }
                    if what == "ban" && free && pol.emergency.is_none_or(|e| e < date) { return Err("banning an active party requires a law".into()); }
                    p.cost.capital = (if free { 18.0 } else { 5.0 } + 60.0 * share).round();
                    p.effects.insert("legitimacy".into(), -if free { 0.02 + share * 0.4 } else { share * 0.15 });
                    p.effects.insert("revolt".into(), share * 0.4);
                    warn(&mut p, "ban_anger");
                    warn(&mut p, "underground");
                }
                _ => return Err("unknown decision".into()),
            }
        }
        "legalize" => {
            let i = party_of(w, cmd, "party")?;
            if !pol.parties[i as usize].banned { return Err("this party operates legally".into()); }
            if !parties::room(pol, ctx.data) { return Err("the political scene is already crowded".into()); }
            p.cost.capital = if pol.regime.democratic() { 6.0 } else { 14.0 };
            p.effects.insert("polls".into(), pol.parties[i as usize].cells);
            p.effects.insert("legitimacy".into(), 0.02 + 0.2 * pol.parties[i as usize].cells);
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}
fn warn(p: &mut Preview, k: &str) { p.warnings.push(format!("warn.politics.{k}")); }
fn share_of(p: &Politics, i: u8) -> f64 { p.anchors.get(&format!("launch/{i}")).copied().unwrap_or(p.parties[i as usize].polls) }
fn wedge(w: &World, f: &parties::Faction, b: f64) -> f64 { let t = &w.person(f.head).traits; (0.2 + 0.5 * f.score + 0.6 * funds(b) * (0.4 + t.greed) * (1.2 - t.integrity)).clamp(0.05, 0.8) }
fn force(w: &World, c: CountryId, b: f64) -> f64 {
    let p = &w.country(c).politics;
    let Some(q) = government::lead(p).and_then(|i| p.parties.get(i as usize)) else { return 0.0 };
    let charm = government::valid(w, c, q.leader).map_or(0.4, |x| { let z = w.person(x); 0.4 * z.influence + 0.3 * z.traits.cunning + 0.3 * z.traits.empathy });
    ((0.05 + 0.12 * q.funds.min(0.5) + 0.5 * funds(b)) * (0.5 + charm) * (0.5 + 0.5 * q.organisation)).min(0.35)
}
fn tainted(co: &Country, data: &GameData, b: f64) -> f64 { (b * 25.0 * (0.4 + co.policy(data.policy("press_freedom")))).min(0.05) }
fn start_share(w: &World, ctx: &Ctx, c: CountryId, x: PersonId, b: f64) -> f64 {
    let u = appeal::unmet(w, ctx, c);
    (0.008 + 0.05 * w.person(x).influence + 0.15 * (u.level - 0.5 * u.barrier).max(0.0) + 0.05 * funds(b)).clamp(0.005, 0.12)
}
fn secret_op(w: &mut World, c: CountryId, kind: &str, target: E, crew: Vec<PersonId>, money: f64, cause: CauseId) -> OpId {
    let id = OpId(w.ops.len() as u32);
    let date = w.date;
    let mut seen: Vec<PersonId> = vec![];
    for x in crew { if !seen.contains(&x) { seen.push(x); } }
    w.ops.push(Operation { id, kind: kind.into(), actor: c, target, params: json!({}), insiders: seen.into_iter().map(|person| Insider { person, version: 0, since: date }).collect(), status: OpStatus::Running, started: date, progress: 1.0, budget: money, cause, detected_by: vec![], leak: None, versions: vec![], published: None, intercepted: None, case: Default::default() });
    id
}
fn done(w: &mut World, c: CountryId, key: &str, a: Args) -> Outcome {
    let cause = w.cause(Some(c), "cause.politics", args! {"country" => E::Country(c)}, false);
    Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null }
}
fn remember(w: &mut World, c: CountryId, x: PersonId, weight: f64, key: &str, a: Args) { let m = Memory { args: a, ..Memory::new(w.date, E::Country(c), weight, key) }; w.person_mut(x).memories.push(m); }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let date = w.date;
    let home = E::Country(c);
    let k = government::weight(w.country(c));
    Ok(match cmd.action.trim_start_matches("politics.") {
        "found_party" => {
            let x = cmd.person(w, "person")?;
            let kind = cmd.str("kind")?.to_string();
            let secret = cmd.flag("secret");
            let (b, money) = budget(w, cmd, 0.002);
            if founding(w, c, x, secret, b) <= 0.0 {
                remember(w, c, x, -0.05, "memory.asked_to_found", args! {});
                return Ok(done(w, c, "person_refuses", args! {"who" => E::Person(x)}));
            }
            let share = start_share(w, ctx, c, x, b);
            let u = appeal::unmet(w, ctx, c);
            let against = if given(cmd, "against") { Some(party_of(w, cmd, "against")?) } else { None };
            let gap = against.map_or(u.views, |i| w.country(c).politics.parties[i as usize].views);
            let views = parties::platform(ctx.data, &gap, &w.person(x).views, &kind);
            let issue = issue_of(cmd, "issue")?.map(|i| format!("issue.{i}"));
            let region = if kind == "regional" { w.person(x).region.or(u.region.map(|r| r.0)) } else { None };
            spend(w, c, money, if secret { Flow::Bribe } else { Flow::Other });
            let cause = w.cause(if secret { Some(c) } else { None }, if secret { "cause.front_party" } else { "cause.party_founded" }, args! {"who" => E::Person(x), "country" => home, "group" => E::Group(c, u.groups.first().map_or(0, |g| g.0))}, secret);
            let front = if secret {
                let crew: Vec<PersonId> = [x, chief_of_services(w, c)?].into_iter().chain(insiders(w, cmd)).collect();
                Some(secret_op(w, c, "front_party", against.map_or(home, |i| E::Party(c, i)), crew, money, cause))
            } else { None };
            let i = parties::create(w, ctx, c, &Seed { kind: kind.clone(), views, founder: Some(x), issue: issue.clone(), region, group: u.groups.first().map(|g| g.0), from: vec![], name: if given(cmd, "name") { Some(cmd.str("name")?.to_string()) } else { None }, money: funds(b), front, cause: (!secret).then_some(cause), buzz: 0.3 });
            let me = E::Party(c, i);
            if let Some(o) = front { w.ops[o.i()].target = against.map_or(me, |i| E::Party(c, i)); w.ops[o.i()].params = json!({"party": me}); }
            remember(w, c, x, 0.3, "memory.helped_to_found", args! {"party" => me});
            let p = &mut w.country_mut(c).politics;
            p.parties[i as usize].pending = Some(date.plus(1));
            p.parties[i as usize].relation = if secret { -0.1 } else { 0.25 };
            p.anchors.insert(format!("launch/{i}"), share);
            w.emit(Event::new("politics.party_founded", 48.0 * k).country(c).entity(me).entity(E::Person(x)).args(args! {"country" => home, "party" => me, "who" => E::Person(x), "kind" => format!("#party.kind.{kind}"), "issue" => issue.map_or("#issue.change".to_string(), |x| format!("#{x}"))}));
            let mut o = done(w, c, if secret { "front_founded" } else { "party_founded" }, args! {"party" => me, "who" => E::Person(x)});
            o.cause = Some(cause);
            o.data = json!({"party": me, "op": front});
            o
        }
        "merge" => {
            let (a, b) = (mine(w, c)?, party_of(w, cmd, "party")?);
            let form = cmd.str("form")?.to_string();
            let who = E::Party(c, b);
            if parties::affinity(w, ctx.data, c, a, b, &form) <= 0.0 { return Ok(done(w, c, "party_refuses", args! {"party" => who})); }
            if form == "list" { parties::join_list(w, ctx.data, c, a, b); return Ok(done(w, c, "party_list", args! {"party" => who})); }
            let keep = parties::merge(w, ctx, c, a, b, None);
            done(w, c, "party_merged", args! {"party" => who, "share" => (keep * 100.0).round()})
        }
        "campaign" => {
            let i = mine(w, c)? as usize;
            let topic = issue_of(cmd, "topic")?.ok_or("choose a topic")?;
            let (region, group) = (region_of(w, ctx, cmd)?, group_of(cmd)?);
            let (b, money) = budget(w, cmd, 0.002);
            let f = force(w, c, b);
            spend(w, c, money, Flow::Other);
            let hit = if b > 0.0 { tainted(w.country(c), ctx.data, b) } else { 0.0 };
            let out = done(w, c, "campaign", args! {"topic" => format!("#issue.{topic}")});
            let co = w.country_mut(c);
            if hit > 0.0 { co.politics.legitimacy = (co.politics.legitimacy - hit).max(0.0); co.explain.add("legitimacy", "why.legitimacy.public_money", -hit, out.cause); }
            let q = &mut co.politics.parties[i];
            let v = q.issues.entry(topic.clone()).or_insert(0.2);
            *v = (*v + 0.6 * f).min(1.0);
            match (region, group) {
                (Some(r), _) => match q.local.iter_mut().find(|x| x.0 == r) { Some(x) => x.1 = (x.1 + 1.2 * f).min(0.6), None => q.local.push((r, 1.2 * f)) },
                (None, Some(g)) => q.courted[g] = (q.courted[g] + 1.4 * f).min(0.7),
                (None, None) => { q.buzz = (q.buzz + 0.5 * f).min(0.8); }
            }
            q.funds *= 0.85;
            w.emit(Event::new("politics.campaign", 26.0 * k).country(c).entity(E::Party(c, i as u8)).args(args! {"country" => home, "party" => E::Party(c, i as u8), "topic" => format!("#issue.{topic}")}));
            out
        }
        "programme" => {
            let i = mine(w, c)? as usize;
            let a = AXES.iter().position(|x| Ok(*x) == cmd.str("axis")).ok_or("unknown axis of views")?;
            let d = cmd.num("direction")?.clamp(-1.0, 1.0);
            turn_programme(w, c, i, a, d);
            let me = E::Party(c, i as u8);
            w.emit(Event::new("politics.party_programme", 28.0 * k).country(c).entity(me).args(args! {"country" => home, "party" => me, "direction" => format!("#axis.{}.{}", AXES[a], if d >= 0.0 { "up" } else { "down" })}));
            done(w, c, "programme", args! {"party" => me})
        }
        "party_leader" => {
            let (i, x) = (mine(w, c)?, cmd.person(w, "person")?);
            parties::crown(w, ctx.data, c, i, x, "decision");
            done(w, c, "party_leader", args! {"party" => E::Party(c, i), "who" => E::Person(x)})
        }
        "rename_party" => {
            let i = mine(w, c)?;
            let name = if given(cmd, "name") { Some(cmd.str("name")?.trim().chars().take(60).collect()) } else { None };
            parties::rename(w, ctx, c, i, name);
            done(w, c, "party_renamed", args! {"party" => E::Party(c, i)})
        }
        "poach" => {
            let (i, x) = (mine(w, c)?, cmd.person(w, "person")?);
            let offer = cmd.str("offer")?.to_string();
            let money = if offer == "money" { cmd.opt_num("budget", 0.0).max(0.0) } else { 0.0 };
            if bought(w, ctx.data, c, x, i, &offer, money) <= 0.0 {
                remember(w, c, x, -0.1, "memory.poach_refused", args! {});
                return Ok(done(w, c, "person_refuses", args! {"who" => E::Person(x)}));
            }
            if money > 0.0 {
                let got = spend(w, c, money, Flow::Bribe);
                let cause = w.cause(Some(c), "cause.poach", args! {"who" => E::Person(x), "country" => home}, true);
                let crew: Vec<PersonId> = [Some(x), government::valid(w, c, Some(w.country(c).politics.government.leader))].into_iter().flatten().collect();
                secret_op(w, c, "poach", E::Person(x), crew, got, cause);
                w.person_mut(x).wealth += got;
                w.ties.add(Tie { from: E::Person(x), to: home, kind: TieKind::Funds, strength: 0.5, since: date, hidden: true, known_to: vec![c] });
            }
            remember(w, c, x, if offer == "office" { 0.35 } else { 0.2 }, "memory.poached", args! {});
            parties::cross(w, ctx.data, c, x, i, true);
            if offer == "office" { w.person_mut(x).influence = (w.person(x).influence + 0.05).min(1.0); }
            done(w, c, "poached", args! {"who" => E::Person(x), "party" => E::Party(c, i)})
        }
        "provoke_split" => {
            let i = party_of(w, cmd, "party")?;
            let crowd: Vec<PersonId> = w.people.iter().filter(|x| x.country == c && x.active()).map(|x| x.id).collect();
            let pick = if given(cmd, "person") { Some(cmd.person(w, "person")?) } else { None };
            let f = parties::faction(w, ctx.data, c, i, &crowd, pick).ok_or("there is nobody in this party to lead a split")?;
            let (b, money) = budget(w, cmd, 0.002);
            let push = wedge(w, &f, b);
            spend(w, c, money, Flow::Bribe);
            let who = E::Party(c, i);
            let cause = w.cause(Some(c), "cause.split_party", args! {"party" => who, "country" => home}, true);
            let crew: Vec<PersonId> = [chief_of_services(w, c)?, f.head].into_iter().chain(insiders(w, cmd)).collect();
            let op = secret_op(w, c, "split_party", who, crew, money, cause);
            w.person_mut(f.head).wealth += money * 0.3;
            let p = &mut w.country_mut(c).politics;
            p.anchors.insert(format!("wedge/{i}"), date.0 as f64);
            let q = &mut p.parties[i as usize];
            q.rift += push;
            q.strain += 0.1;
            let ripe = q.rift >= 1.0;
            let new = if ripe { parties::split(w, ctx, c, i, &f, Some(op)) } else { None };
            let mut o = done(w, c, if new.is_some() { "split_done" } else { "split_seeded" }, args! {"party" => who});
            o.cause = Some(cause);
            o.data = json!({"op": op, "party": new.map(|n| E::Party(c, n))});
            o
        }
        "register" => {
            let i = party_of(w, cmd, "party")?;
            let who = E::Party(c, i);
            match cmd.str("decision")? {
                "allow" => { let share = w.country_mut(c).politics.anchors.remove(&format!("launch/{i}")).unwrap_or(0.02); parties::enter(w, ctx, c, i as usize, share); let q = &mut w.country_mut(c).politics.parties[i as usize]; q.relation = (q.relation + 0.1).min(1.0); done(w, c, "party_registered", args! {"party" => who}) }
                "refuse" => { parties::refuse(w, ctx, c, i); done(w, c, "party_refused", args! {"party" => who}) }
                _ => { parties::ban(w, ctx, c, i, true); support::polls(w.country_mut(c)); done(w, c, "party_banned", args! {"party" => who}) }
            }
        }
        "legalize" => {
            let i = party_of(w, cmd, "party")?;
            let gain = 0.02 + 0.2 * w.country(c).politics.parties[i as usize].cells;
            parties::ban(w, ctx, c, i, false);
            let co = w.country_mut(c);
            co.politics.legitimacy = (co.politics.legitimacy + gain).min(1.0);
            co.politics.parties[i as usize].relation += 0.15;
            co.explain.add("legitimacy", "why.legitimacy.legalized", gain, None);
            w.emit(Event::new("politics.party_legal", 40.0 * k).country(c).entity(E::Party(c, i)).args(args! {"country" => home, "party" => E::Party(c, i)}));
            done(w, c, "party_legalized", args! {"party" => E::Party(c, i)})
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    })
}

pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let (co, date) = (w.country(c), w.date);
    let p = &co.politics;
    let mut out = vec![];
    let Some(l) = government::lead(p) else { return out };
    let me = &p.parties[l as usize];
    let free = p.regime.democratic();
    let cand = |action: &str, params: Value, value: &[(&str, f64)], key: &str, args: Args| Candidate { action: action.into(), params, value: value.iter().map(|(k, v)| (k.to_string(), *v)).collect(), key: key.into(), args };
    for (i, q) in p.parties.iter().enumerate().filter(|(_, q)| q.pending.is_some() && q.dissolved.is_none()) {
        if q.origin.kind == "puppet" || free { continue; }
        let threat = share_of(p, i as u8) + 0.5 * p.revolt;
        out.push(cand("politics.register", json!({"party": E::Party(c, i as u8), "decision": if threat > 0.06 { "refuse" } else { "allow" }}), &[("survival", 0.3 + threat), ("prestige", -0.1)], "why.ai.party_threat", args! {"party" => E::Party(c, i as u8)}));
    }
    let slow = (date.0 + c.0 as i32) % if co.full() { 2 } else { 6 } == 0;
    if !slow { return out; }
    let to_vote = p.next_election.map_or(99, |n| n.months_since(date));
    if free && (1..=6).contains(&to_vote) {
        if let Some((k, x)) = co.society.issues.iter().max_by(|a, b| { let f = |z: &(String, f64)| z.1 * (0.3 + appeal::owned(me, &z.0)); f(a).total_cmp(&f(b)).then(b.0.cmp(&a.0)) }) {
            let topic = k.trim_start_matches("issue.");
            let e = support::electorate(co, l as usize);
            let g = (0..10).max_by(|a, b| e[*a].total_cmp(&e[*b]).then(b.cmp(a))).unwrap_or(0);
            out.push(cand("politics.campaign", json!({"topic": topic, "group": GroupKind::ALL[g].id()}), &[("survival", 0.35), ("power", 0.1 + 0.2 * x)], "why.ai.campaign", args! {"topic" => format!("#{k}")}));
        }
        if let Some((s, b)) = (0..p.parties.len() as u8).filter(|b| *b != l && p.parties[*b as usize].live() && p.parties[*b as usize].list.is_none() && p.parties[*b as usize].polls < 0.2).map(|b| (parties::affinity(w, ctx.data, c, l, b, "list"), b)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))) {
            if s > 0.0 && me.list.is_none() { out.push(cand("politics.merge", json!({"party": E::Party(c, b), "form": "list"}), &[("survival", 0.25), ("power", 0.15)], "why.ai.list", args! {"party" => E::Party(c, b)})); }
        }
    }
    let loss = if me.vote > 0.05 { (me.vote - me.polls) / me.vote } else { 0.0 };
    if free && loss > 0.25 && view_distance(&me.views, &me.core) < 0.05 && ready(p, "programme", date, 12).is_ok() {
        let u = appeal::unmet(w, ctx, c);
        let a = (0..4).max_by(|a, b| (u.views[*a] - me.views[*a]).abs().total_cmp(&(u.views[*b] - me.views[*b]).abs()).then(b.cmp(a))).unwrap_or(0);
        out.push(cand("politics.programme", json!({"axis": AXES[a], "direction": (u.views[a] - me.views[a]).signum()}), &[("survival", 0.35 * loss), ("ideology", -0.08)], "why.ai.programme", args! {}));
    }
    if free && p.regime.needs_majority() && p.forming.is_none() && co.full() {
        let (have, need) = (p.coalition_seats(), government::majority(p));
        if have < need + 3 && have + 6 > need {
            let pick = w.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&Role::Mp) && x.party.is_some_and(|i| !p.governing(i)) && !p.parties.iter().any(|q| q.leader == Some(x.id))).map(|x| (bought(w, ctx.data, c, x.id, l, "office", 0.0), x.id)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((s, x)) = pick { if s > 0.0 { out.push(cand("politics.poach", json!({"person": E::Person(x), "offer": "office"}), &[("survival", 0.35), ("stability", 0.2)], "why.ai.majority_slim", args! {"who" => E::Person(x)})); } }
        }
    }
    let rival = (0..p.parties.len() as u8).filter(|i| !p.governing(*i) && p.parties[*i as usize].live() && p.parties[*i as usize].seats > 3).max_by(|a, b| p.parties[*a as usize].polls.total_cmp(&p.parties[*b as usize].polls).then(b.cmp(a)));
    let clean = government::valid(w, c, Some(p.government.leader)).map_or(0.5, |x| w.person(x).traits.integrity);
    if let (Some(r), true) = (rival, co.full() && chief_of_services(w, c).is_ok()) {
        let q = &p.parties[r as usize];
        let fear = (q.polls - me.polls).max(0.0) + 0.3 * (0.4 - p.approval).max(0.0);
        if fear > 0.05 && clean < 0.45 && q.rift > 0.45 && ready(p, &format!("wedge/{r}"), date, 6).is_ok() { out.push(cand("politics.provoke_split", json!({"party": E::Party(c, r), "budget": 0.0001}), &[("survival", 0.3 + fear), ("prestige", -0.2)], "why.ai.wedge", args! {"party" => E::Party(c, r)})); }
    }
    let puppets = p.parties.iter().filter(|q| q.dissolved.is_none() && (q.origin.kind == "puppet" || q.origin.front.is_some())).count();
    if p.regime == Regime::Autocracy && co.full() && p.unmet > 0.6 && puppets == 0 && parties::room(p, ctx.data) {
        let pick = w.people.iter().filter(|x| x.country == c && x.active() && x.office.is_none() && x.id != p.government.leader && x.influence > 0.25 && !p.parties.iter().any(|q| q.leader == Some(x.id))).map(|x| (founding(w, c, x.id, true, 0.0001) + 0.3 * x.influence, x.id)).filter(|x| x.0 > 0.15).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let (Some((_, x)), Ok(_)) = (pick, chief_of_services(w, c)) { out.push(cand("politics.found_party", json!({"person": E::Person(x), "kind": "puppet", "secret": true, "budget": 0.0001}), &[("survival", 0.4), ("stability", 0.15)], "why.ai.puppet", args! {"who" => E::Person(x)})); }
    }
    out
}

pub(crate) fn turn_programme(w: &mut World, c: CountryId, i: usize, a: usize, d: f64) {
    let date = w.date;
    let p = &mut w.country_mut(c).politics;
    p.anchors.insert("programme".into(), date.0 as f64);
    let q = &mut p.parties[i];
    q.views[a] = (q.views[a] + 0.08 * d).clamp(-1.0, 1.0);
    q.strain += 0.04 * d.abs().min(1.0);
    let crew: Vec<(PersonId, f64)> = w.people.iter().filter(|x| x.country == c && x.active() && x.party == Some(i as u8)).map(|x| (x.id, 0.35 * d * (x.views[a] - w.country(c).politics.parties[i].views[a]))).filter(|x| x.1.abs() > 0.03).collect();
    let me = E::Party(c, i as u8);
    for (x, v) in crew { let m = Memory { args: args! {"party" => me}, ..Memory::new(date, me, v.clamp(-0.4, 0.4), "memory.party_programme") }; w.person_mut(x).memories.push(m); }
}
pub(crate) fn programme_free(p: &Politics, date: Date) -> bool { ready(p, "programme", date, 6).is_ok() }
