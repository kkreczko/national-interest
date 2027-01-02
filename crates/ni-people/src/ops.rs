use crate::rules::{Rules, rules};
use crate::{attitude::*, crew, files, hold, intel, leak, make::*, oversight, press, station};
use ni_core::prelude::*;
use ni_tech::theft;
use EntityRef as E;
use Office::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Craft { Domestic, Foreign, Cyber }
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    #[serde(deserialize_with = "id")] pub id: Name, pub months: i32, pub hard: f64,
    pub wrong: f64, pub axes: Views, pub covert: f64, pub capital: f64,
    pub money: f64, pub offices: Vec<Office>,
    pub agency: Option<u8>,
}
pub const KINDS: [&str; 28] = ["plan", "trap", "surveil", "bribe", "threaten", "blackmail", "gather", "vet", "fabricate", "disclose", "intimidate", "kidnap", "assassinate", "recruit", "turn_officer", "sabotage", "cyberattack", "steal_crypto", "steal_tech", "disinformation", "fund_party", "support_coup", "kill_story", "interrogate", "implant", "rouse", "source", "hand_over"];
type Name = &'static str;
fn id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
    let s: String = serde::Deserialize::deserialize(d)?;
    KINDS.into_iter().find(|k| *k == s).ok_or_else(|| serde::de::Error::custom(format!("unknown operation {s}")))
}
pub fn kind(id: &str, rs: &'static Rules) -> Option<&'static Kind> { let rule = &rs.ops; rule.kinds.iter().find(|k| k.id == id) }
pub const DEMANDS: [&str; 5] = ["support", "silence", "information", "resign", "agent"];
pub const METRICS: [&str; 8] = ["nuke_reliability", "nukes", "military", "supplies", "stability", "approval", "gdp", "coup_risk"];
const SABOTAGE: [&str; 6] = ["rail", "road", "power", "pipeline", "port", "plant"];
const SECTORS: [&str; 5] = ["power", "banks", "government", "media", "military"];
const STORIES: [&str; 5] = ["bribe_taken", "affair", "foreign_contacts", "embezzlement", "covered_crime"];

fn choice(id: &str, o: &[&str]) -> ParamDef { param(id, ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() }) }
fn who(id: &str) -> ParamDef { param(id, ParamKind::Entity { kinds: vec!["person".into()] }) }

pub fn actions() -> Vec<ActionDef> {
    let opt = |p: ParamDef| ParamDef { optional: true, ..p };
    let rel = || optional("relative", ParamKind::number("index"));
    let budget = || optional("budget", ParamKind::number("money"));
    let mut v = vec![];
    let mut covert = |id: &str, mut p: Vec<ParamDef>| {
        p.push(optional("insiders", ParamKind::Insiders));
        p.push(optional("versions", ParamKind::Bool));
        v.push(action(&format!("people.{id}"), "people", true, p));
    };
    covert("plan", vec![param("title", ParamKind::Text), param("text", ParamKind::Text), opt(choice("axis", &["econ", "social", "auth", "foreign"])), optional("direction", ParamKind::number("level")), optional("gravity", ParamKind::number("level")), opt(who("target"))]);
    covert("trap", vec![param("text", ParamKind::Text)]);
    covert("surveil", vec![who("person")]);
    covert("bribe", vec![who("person"), param("amount", ParamKind::number("money")), opt(choice("demand", &DEMANDS))]);
    covert("threaten", vec![who("person"), param("text", ParamKind::Text), choice("against", &["person", "relative", "property", "career"]), rel(), opt(choice("demand", &DEMANDS))]);
    covert("blackmail", vec![who("person"), optional("secret", ParamKind::number("index")), optional("text", ParamKind::Text), opt(choice("demand", &DEMANDS))]);
    covert("gather", vec![who("person"), budget()]);
    covert("vet", vec![who("person"), budget()]);
    covert("fabricate", vec![who("person"), choice("story", &STORIES), optional("text", ParamKind::Text), budget()]);
    covert("disclose", vec![who("person"), optional("secret", ParamKind::number("index")), choice("audience", &["public", "family"])]);
    covert("intimidate", vec![who("person"), optional("text", ParamKind::Text), rel(), choice("against", &["person", "relative", "property"])]);
    covert("kidnap", vec![who("person"), rel(), opt(choice("demand", &DEMANDS)), budget()]);
    covert("assassinate", vec![who("person"), rel(), opt(choice("method", &["accident", "suicide", "poison", "shooting", "bomb"])), budget()]);
    covert("recruit", vec![who("person"), budget()]);
    covert("turn_officer", vec![who("person"), budget()]);
    covert("sabotage", vec![param("region", ParamKind::Region), choice("what", &SABOTAGE), budget()]);
    covert("cyberattack", vec![param("country", ParamKind::Country), choice("sector", &SECTORS), budget()]);
    covert("implant", vec![param("country", ParamKind::Country), choice("sector", &hold::HOLES), budget()]);
    covert("source", vec![param("country", ParamKind::Country), choice("place", &station::PLACES), budget()]);
    covert("rouse", vec![param("country", ParamKind::Country), choice("what", &hold::CROWDS), budget()]);
    covert("steal_crypto", vec![param("holder", ParamKind::Entity { kinds: ["country", "person", "firm", "gang"].map(String::from).to_vec() }), optional("coin", ParamKind::Text), budget()]);
    covert("steal_tech", vec![param("country", ParamKind::Country), choice("field", &TECH_FIELDS), budget()]);
    covert("disinformation", vec![param("country", ParamKind::Country), opt(choice("story", &crate::info::book::PLANTABLE)), optional("about", ParamKind::Entity { kinds: ["country", "person", "party", "region"].map(String::from).to_vec() }), opt(choice("metric", &METRICS)), optional("level", ParamKind::number("level")), opt(param("subject", ParamKind::Country)), budget()]);
    covert("fund_party", vec![param("party", ParamKind::Entity { kinds: vec!["party".into()] }), budget()]);
    covert("support_coup", vec![param("country", ParamKind::Country), budget()]);
    covert("kill_story", vec![param("media", ParamKind::Entity { kinds: vec!["media".into()] }), param("story", ParamKind::number("index")), choice("method", &["money", "pressure", "favor"]), optional("amount", ParamKind::number("money"))]);
    covert("interrogate", vec![who("person"), optional("harsh", ParamKind::Bool), optional("op", ParamKind::index("index"))]);
    let mut open = |id: &str, secret: bool, p: Vec<ParamDef>| v.push(action(&format!("people.{id}"), "people", secret, p));
    open("inform", true, vec![param("op", ParamKind::index("index")), who("person"), optional("text", ParamKind::Text)]);
    open("abort", true, vec![param("op", ParamKind::index("index"))]);
    open("arrest", false, vec![who("person"), optional("text", ParamKind::Text)]);
    open("release", false, vec![who("person")]);
    open("reward", false, vec![who("person"), optional("amount", ParamKind::number("money"))]);
    open("punish", false, vec![who("person"), choice("how", &["reprimand", "dismiss"])]);
    open("focus", true, vec![param("country", ParamKind::Country), optional("on", ParamKind::Bool)]);
    v
}

pub struct Plan { pub kind: &'static Kind, pub target: E, pub country: CountryId, pub person: Option<PersonId>, pub relative: Option<usize>, pub budget: f64, pub insiders: Vec<PersonId>, pub required: Vec<PersonId> }

pub fn agency_head(w: &World, c: CountryId, a: u8) -> Option<PersonId> {
    let best = |a: u8| w.people.iter().filter(|p| p.country == c && p.active() && p.employer == Some(E::Agency(c, a))).max_by(|x, y| x.influence.total_cmp(&y.influence).then(y.id.cmp(&x.id))).map(|p| p.id);
    best(a).or_else(|| best(0)).or_else(|| w.country(c).politics.holder(IntelligenceChief).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active())))
}
pub fn required(w: &World, c: CountryId, k: &Kind) -> Vec<PersonId> {
    let mut v: Vec<PersonId> = k.offices.iter().filter_map(|o| w.country(c).politics.holder(*o)).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active())).collect();
    if let Some(p) = k.agency.and_then(|a| agency_head(w, c, a)) { if !v.contains(&p) { v.push(p); } }
    let boss = w.country(c).politics.leader();
    v.retain(|p| *p != boss);
    v
}

pub fn allowed_text(w: &World, person: Option<PersonId>, text: &str) -> Result<(), String> {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    let starts = |list: &[&str], but: &[&str]| words.iter().any(|x| list.iter().any(|s| x.starts_with(s)) && !but.iter().any(|s| x.starts_with(s)));
    if starts(&["gwałt", "gwalt", "zgwałc", "zgwalc", "rape", "raping", "rapist", "molest", "molestow", "sexual", "seksualn"], &["gwałtown", "gwaltown"]) { return Err("the game does not support sexual violence".into()); }
    let minor = person.is_some_and(|p| w.person(p).family.iter().any(|r| !r.adult && r.name.split('|').filter_map(|n| n.split(' ').next()).any(|n| n.len() > 2 && words.contains(&n.to_lowercase().as_str()))));
    let child = starts(&["dzieck", "dzieci", "niemowl", "przedszkol", "child", "baby", "babies", "toddler", "infant"], &["dziecin", "childish"]) || words.iter().any(|x| matches!(*x, "kid" | "kids"));
    if minor || child || t.contains("little girl") || t.contains("little boy") { return Err("children cannot be the target of threats or violence".into()); }
    Ok(())
}

pub fn plan(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Plan, String> {
    let rs = rules(ctx.data);
    let k = cmd.action.strip_prefix("people.").and_then(|k| kind(k, rs)).ok_or_else(|| format!("unknown action {}", cmd.action))?;
    let a = cmd.actor;
    let person = if cmd.params.get("person").is_some_and(|v| !v.is_null()) { Some(cmd.person(w, "person")?) } else { None };
    if matches!(k.id, "threaten" | "blackmail" | "intimidate" | "fabricate" | "kidnap" | "assassinate") { if let Ok(s) = cmd.str("text") { allowed_text(w, person, s)?; } }
    let mut relative = None;
    if let Some(p) = person {
        let x = w.person(p);
        if x.status == LifeStatus::Dead { return Err("this person is dead".into()); }
        if !x.active() && k.id != "interrogate" && !(k.id == "blackmail" && x.status == LifeStatus::Arrested) { return Err("this person cannot be reached".into()); }
        if w.country(a).politics.leader() == p { return Err("you cannot give such an order against the head of your own government".into()); }
        let wants = cmd.str("against").is_ok_and(|s| s == "relative");
        if cmd.num("relative").is_ok() || wants {
            let i = match cmd.num("relative") { Ok(n) => n as usize, Err(_) => x.family.iter().position(|r| r.adult && r.alive).ok_or("this person has no adult relatives")? };
            let r = x.family.get(i).ok_or("there is no such relative")?;
            if !r.adult { return Err("children cannot be the target of threats or violence".into()); }
            if !r.alive { return Err("this person is dead".into()); }
            relative = Some(i);
        }
    }
    let viewer = Viewer { country: Some(a), omniscient: false };
    let gdp = w.country(a).econ.m.gdp.max(1.0);
    let mut budget = cmd.opt_num("budget", k.money * gdp * 1e-6).max(0.0);
    let (target, country) = match k.id {
        "plan" => match cmd.entity("target") { Ok(E::Person(p)) if p.i() < w.people.len() => (E::Person(p), w.person(p).country), _ => (E::Country(a), a) },
        "trap" => (E::Country(a), a),
        "sabotage" => match cmd.entity("region").or_else(|e| cmd.str("region").ok().and_then(|s| ctx.data.find_region(s)).map(E::Region).ok_or(e))? { E::Region(r) if r.i() < w.region_loc.len() => (E::Region(r), w.region_loc[r.i()].0), _ => return Err("unknown region".into()) },
        "cyberattack" | "disinformation" | "support_coup" | "implant" | "rouse" | "source" => { let c = cmd.country(ctx.data, "country")?; (E::Country(c), c) }
        "steal_tech" => {
            let c = cmd.country(ctx.data, "country")?;
            if c == a { return Err("this operation is aimed at another country".into()); }
            let field = cmd.str("field")?;
            if !TECH_FIELDS.contains(&field) { return Err("unknown field".into()); }
            if theft::lead(w, a, c, field) <= 0.0 { return Err("they have no lead over us in this field".into()); }
            budget = cmd.opt_num("budget", theft::usual_cost(w, ctx.data, a)).clamp(0.0, theft::most_cost(w, ctx.data, a));
            (E::Country(c), c)
        }
        "steal_crypto" => {
            let h = cmd.entity("holder").or_else(|e| cmd.country(ctx.data, "holder").map(E::Country).map_err(|_| e))?;
            if h == E::Country(a) { return Err("these are our own funds".into()); }
            if !w.crypto.iter().any(|c| c.holdings.iter().any(|x| x.0 == h && x.1 > 0.0)) { return Err("this entity has no cryptocurrency".into()); }
            (h, match h { E::Person(p) => w.person(p).country, E::Firm(f) => f.country(), E::Gang(g) => w.gangs.get(g.i()).ok_or("unknown group")?.home, E::Country(c) => c, _ => return Err("this entity cannot be robbed".into()) })
        }
        "fund_party" => match cmd.entity("party")? { E::Party(c, i) if w.countries.get(c.i()).is_some_and(|x| x.politics.parties.get(i as usize).is_some_and(|q| q.dissolved.is_none())) => (E::Party(c, i), c), _ => return Err("unknown party".into()) },
        "kill_story" => match cmd.entity("media")? { E::Media(c, i) if w.countries.get(c.i()).is_some_and(|x| x.media.len() > i as usize) => (E::Media(c, i), c), _ => return Err("unknown newsroom".into()) },
        _ => { let p = person.ok_or("choose a person")?; (E::Person(p), w.person(p).country) }
    };
    match k.id {
        "cyberattack" | "support_coup" | "fund_party" | "sabotage" | "disinformation" | "implant" | "rouse" if country == a => return Err("this operation is aimed at another country".into()),
        "recruit" | "turn_officer" | "source" if country == a => return Err("agents are recruited in foreign countries".into()),
        "recruit" | "turn_officer" if person.is_some_and(|p| w.ties.of(E::Person(p)).any(|t| t.kind == TieKind::Agent && t.to == E::Country(a)) || hold::posing(w, a).any(|x| x.0 == p)) => return Err("this person already works for us".into()),
        "turn_officer" if !w.person(person.ok_or("choose a person")?).roles.contains(&Role::Officer) => return Err("this person is not an officer".into()),
        "bribe" => { budget = cmd.num("amount")?; if budget <= 0.0 { return Err("enter an amount".into()); } }
        "blackmail" | "disclose" => { known_secret(w, viewer, person.ok_or("choose a person")?, cmd)?; }
        "kill_story" => {
            let E::Media(c, i) = target else { return Err("unknown newsroom".into()) };
            let m = &w.country(c).media[i as usize];
            let n = cmd.num("story")? as usize;
            if !m.inquiries.get(n).is_some_and(|q| !q.killed && press::knows_inquiry(w, a, c, q, rs)) { return Err("we know of no such investigation".into()); }
            budget = if cmd.str("method")? == "money" { cmd.opt_num("amount", income_unit(w, c) * 60.0) } else { 0.0 };
        }
        "interrogate" if !(country == a || person.is_some_and(|p| w.person(p).status == LifeStatus::Arrested && country == a)) => return Err("only a person within our reach can be questioned".into()),
        "implant" if !hold::HOLES.contains(&cmd.str("sector")?) => return Err("unknown sector".into()),
        "source" if !station::PLACES.contains(&cmd.str("place")?) => return Err("choose an institution".into()),
        "rouse" if !hold::CROWDS.contains(&cmd.str("what")?) => return Err("choose whom to help".into()),
        "support_coup" if w.country(country).politics.regime.democratic() && w.country(country).politics.legitimacy > 0.85 => return Err("nobody there will back a coup".into()),
        _ => {}
    }
    if country != a && k.months > 0 && k.id != "plan" {
        if crew::running(w, a).any(|o| crew::twin(o, k.id, target, &cmd.params)) { return Err("our people are already at work on this".into()); }
        if crew::free(w, ctx.data, a) == 0 { return Err("all our teams abroad are busy".into()); }
    }
    let required = required(w, a, k);
    let mut insiders: Vec<PersonId> = cmd.entities("insiders")?.into_iter().filter_map(|e| if let E::Person(p) = e { Some(p) } else { None }).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active())).collect();
    if insiders.is_empty() { insiders = required.clone(); }
    insiders.sort_unstable();
    insiders.dedup();
    if matches!(k.id, "plan" | "trap") && insiders.is_empty() { return Err("choose whom you are telling".into()); }
    if let Some(p) = person { if insiders.contains(&p) && k.id != "interrogate" { return Err("the target of an operation is never let in on it".into()); } }
    Ok(Plan { kind: k, target, country, person, relative, budget, insiders, required })
}

fn known_secret(w: &World, v: Viewer, p: PersonId, cmd: &Command) -> Result<usize, String> {
    let s = &w.person(p).secrets;
    let ours = |x: &Secret| !x.public && v.country.is_some_and(|c| x.known_by.contains(&E::Country(c)));
    match cmd.num("secret") {
        Ok(n) => s.get(n as usize).filter(|x| ours(x)).map(|_| n as usize).ok_or("we have no such material".into()),
        Err(_) => (0..s.len()).filter(|i| ours(&s[*i])).max_by(|a, b| s[*a].severity.total_cmp(&s[*b].severity)).ok_or("we have no material on this person".into()),
    }
}

pub fn seen_traits(w: &World, v: Viewer, p: PersonId, rs: &'static Rules) -> Traits {
    let rule = &rs.ops;
    let k = clamp01(dossier(w, v, p) * rule.known_full);
    let t = &w.person(p).traits;
    let m = |x: f64| rule.trait_unknown + (x - rule.trait_unknown) * k;
    Traits { ambition: m(t.ambition), courage: m(t.courage), greed: m(t.greed), integrity: m(t.integrity), loyalty: m(t.loyalty), cunning: m(t.cunning), empathy: m(t.empathy), aggression: m(t.aggression), competence: m(t.competence) }
}
pub fn protection(w: &World, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    let x = w.person(p);
    let bought = crate::interest::shop::shield(x, rs);
    let post: f64 = match x.office { Some(HeadOfState | HeadOfGovernment) => rule.guard_post[0], Some(IntelligenceChief | ArmyChief | Defense | Interior) => rule.guard_post[1], Some(_) => rule.guard_post[2], None => 0.0 };
    let rich = clamp01((x.wealth / income_unit(w, x.country) / rule.guard_rich_from).max(1.0).log10() * rule.guard_rich + if x.wealth > income_unit(w, x.country) * rule.guard_wealthy_from { rule.guard_wealthy } else { 0.0 });
    post.max(rich).max(if x.roles.contains(&Role::Officer) { rule.guard_officer } else { rule.guard_other[0] + rule.guard_other[1] * x.influence }) + bought
}
fn margin(w: &World, d: &GameData, a: CountryId, p: &Plan, open: f64) -> f64 {
    let rs = rules(d);
    let rule = &rs.ops;
    let (me, it) = (&w.country(a).services, &w.country(p.country).services);
    let default = (p.kind.money * w.country(a).econ.m.gdp.max(1.0) * 1e-6).max(1e-9);
    let money = if p.kind.money > 0.0 { ((p.budget + default * rule.money_none) / default).log2().clamp(-rule.money_range, rule.money_range) * rule.money } else { 0.0 };
    let guard = p.person.filter(|_| p.relative.is_none()).map_or(0.0, |x| protection(w, x, rs));
    let base = match skill(p, a) {
        Craft::Domestic => rule.at_home[0] + rule.at_home[1] * me.counter + rule.at_home[2] * policy(w, d, a, "police_powers") - guard * rule.at_home[3],
        Craft::Foreign => rule.abroad[0] + rule.abroad[1] * me.foreign + rule.abroad[2] * me.intel.get(p.country.i()).copied().unwrap_or(0.0) as f64 - rule.abroad[3] * hold::covered(w, d, p.country, p.target, it.counter) - guard * rule.abroad[4],
        Craft::Cyber => rule.cyber[0] + rule.cyber[1] * me.cyber - hold::wall(w, d, p.country, rs) * (1.0 - open) - if let E::Person(_) | E::Gang(_) = p.target { -rule.cyber[4] } else { 0.0 },
    };
    base + money - p.kind.hard * (1.0 - open) - rule.disloyal * (1.0 - me.loyalty)
}
fn entry(w: &World, a: CountryId, p: &Plan, params: &Value) -> f64 { if p.kind.id == "cyberattack" { params.get("sector").and_then(Value::as_str).and_then(|s| hold::access(w, a, p.country, s)).map_or(0.0, |x| x.1) } else { 0.0 } }
pub fn means(w: &World, d: &GameData, a: CountryId) -> f64 {
    let all: Vec<f64> = w.country_ids().filter(|x| w.country(*x).full()).map(|x| crew::size(w, d, x)).collect();
    let us = crew::size(w, d, a);
    us / (us + all.iter().sum::<f64>() / all.len().max(1) as f64).max(1e-9)
}
pub fn remote(kind: &str) -> bool { matches!(kind, "cyberattack" | "steal_crypto" | "implant") }
pub fn traced(w: &World, a: CountryId, x: CountryId, k: &Kind, ok: bool, rs: &'static Rules) -> f64 { traced_near(w, a, x, k, ok, 0.0, rs) }
fn traced_near(w: &World, a: CountryId, x: CountryId, k: &Kind, ok: bool, more: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    let s = &w.country(a).services;
    let own = if remote(k.id) { s.cyber } else { s.foreign };
    let t = &w.country(x).services;
    chance(more + rule.trace[0] * t.counter + rule.trace[1] * t.cyber + rule.trace[2] * k.hard + if ok { 0.0 } else { rule.trace[3] } - rule.trace[4] * own - rule.trace_gap, rs)
}
fn skill(p: &Plan, a: CountryId) -> Craft { match p.kind.id { "cyberattack" | "steal_crypto" | "implant" => Craft::Cyber, _ if p.country == a => Craft::Domestic, _ => Craft::Foreign } }
pub fn chance(m: f64, rs: &'static Rules) -> f64 { let rule = &rs.ops; (1.0 / (1.0 + (-rule.chance_slope * m).exp())).clamp(rule.chance_range[0], rule.chance_range[1]) }

pub fn bribe_margin(w: &World, a: CountryId, p: PersonId, t: &Traits, amount: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    let x = w.person(p);
    let unit = income_unit(w, x.country);
    let abroad = x.country != a;
    let amount = if abroad { fx(w, a, x.country, amount) } else { amount };
    let tempt = rule.bribe_tempt[0] * (1.0 + amount / (rule.bribe_tempt[1] * x.wealth + rule.bribe_tempt[2] * unit)).ln() * (rule.bribe_tempt[3] + t.greed);
    let grudge = if abroad { rule.bribe_grudge[0] * x.opinion_of(E::Country(x.country)).max(0.0) - rule.bribe_grudge[1] * x.opinion_of(E::Country(a)) } else { rule.bribe_grudge[2] * (-x.opinion_of(E::Country(a))).max(0.0) };
    tempt - rule.bribe_integrity * t.integrity - grudge - if abroad { rule.bribe_abroad[0] + rule.bribe_abroad[1] * t.loyalty } else { 0.0 }
}
pub fn blackmail_margin(severity: f64, t: &Traits, stress: f64, demand: &str, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    severity - (rule.blackmail_resist[0] * t.courage + rule.blackmail_resist[1] * t.integrity + rule.blackmail_resist[2] * t.aggression - rule.blackmail_resist[3] * stress) - demand_cost(demand, rs)
}
fn demand_cost(d: &str, rs: &'static Rules) -> f64 { let rule = &rs.ops; rule.demand.get(d).copied().unwrap_or(0.0) }
pub fn menace(against: &str, text: &str, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    let base: f64 = match against { "relative" => rule.menace[0], "person" => rule.menace[1], "property" => rule.menace[2], _ => rule.menace[3] };
    let t = text.to_lowercase();
    const HARD: [&str; 26] = ["zabij", "zabić", "zabic", "palc", "spal", "krew", "krwi", "trup", "grób", "grob", "połam", "polam", "utop", "zniknie", "kill", "finger", "burn", "blood", "corpse", "grave", "break your", "drown", "disappear", "bullet", "kula", "nóż"];
    (base + rule.menace_word * HARD.iter().filter(|x| t.contains(*x)).count().min(rule.menace_words) as f64).min(rule.menace_most)
}
pub fn threat_margin(menace: f64, power: f64, t: &Traits, demand: &str, rs: &'static Rules) -> f64 { let rule = &rs.ops; menace * (rule.threat_power[0] + rule.threat_power[1] * power) - (rule.threat_resist[0] * t.courage + rule.threat_resist[1] * t.integrity + rule.threat_resist[2] * t.aggression) - demand_cost(demand, rs) }
pub fn hook(x: &Person, a: CountryId) -> f64 { x.secrets.iter().filter(|s| s.known_by.contains(&E::Country(a)) && !s.public).map(|s| s.severity).fold(0.0, f64::max) }
pub fn recruit_margin(w: &World, a: CountryId, p: PersonId, t: &Traits, amount: f64, rs: &'static Rules) -> f64 {
    let x = w.person(p);
    let mind = Mind { own: x.opinion_of(E::Country(x.country)), us: x.opinion_of(E::Country(a)), wealth: x.wealth, hook: hook(x, a) };
    lean(w, a, x.country, &mind, t, amount, rs).0
}
pub struct Mind { pub own: f64, pub us: f64, pub wealth: f64, pub hook: f64 }
pub fn lean(w: &World, a: CountryId, c: CountryId, x: &Mind, t: &Traits, amount: f64, rs: &'static Rules) -> (f64, f64) {
    let rule = &rs.ops;
    let pull = rule.recruit_pay[0] * (1.0 + fx(w, a, c, amount) / (rule.recruit_pay[1] * x.wealth + rule.recruit_pay[2] * income_unit(w, c))).ln().min(rule.recruit_pay[3]);
    let war = if at_war(w, a, c) { rule.recruit_war[0] * (rule.recruit_war[1] - w.country(c).military.morale) } else { 0.0 };
    (-rule.recruit[0] * x.own + rule.recruit[1] * x.us + pull * (rule.recruit_pay[4] + t.greed) + rule.recruit[2] * x.hook + rule.recruit[3] * t.ambition - rule.recruit[4] * t.loyalty - rule.recruit[5] * t.integrity + war, pull)
}
pub fn margin_abroad(w: &World, d: &GameData, a: CountryId, c: CountryId, guard: f64) -> f64 {
    let rule = &rules(d).ops;
    let (me, it) = (&w.country(a).services, &w.country(c).services);
    let level = hold::covered(w, d, c, E::Country(c), it.counter);
    rule.abroad[0] + rule.abroad[1] * me.foreign + rule.abroad[2] * me.intel.get(c.i()).copied().unwrap_or(0.0) as f64 - rule.abroad[3] * (level + (1.0 - level) * guard) - rule.disloyal * (1.0 - me.loyalty)
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let a = cmd.actor;
    let v = Viewer { country: Some(a), omniscient: false };
    let id = cmd.action.strip_prefix("people.").unwrap_or("");
    let person = |k: &str| cmd.person(w, k);
    let op = || -> Result<&Operation, String> { let i = cmd.num("op")? as usize; w.ops.get(i).filter(|o| o.actor == a).ok_or("there is no such operation".into()) };
    let mut out = Preview::default();
    match id {
        "inform" => { op()?; let p = person("person")?; if !w.person(p).active() { return Err("this person cannot be reached".into()); } return Ok(out); }
        "abort" => { if !matches!(op()?.status, OpStatus::Preparing | OpStatus::Running) { return Err("this operation is over".into()); } return Ok(out); }
        "focus" => { if cmd.country(ctx.data, "country")? == a { return Err("choose a foreign country".into()); } return Ok(out); }
        "arrest" => {
            let p = person("person")?;
            let x = w.person(p);
            if x.country != a || !x.active() { return Err("we cannot arrest this person".into()); }
            if w.country(a).politics.leader() == p { return Err("this is the head of government".into()); }
            let proof = evidence(w, a, p, rs);
            out.cost.capital = rule.arrest_capital[0] + x.influence * rule.arrest_capital[1] * (1.0 - proof) * (rule.arrest_capital[2] + policy(w, ctx.data, a, "judicial_independence"));
            out.success = Some(clamp01(1.0 - court_release(w, ctx.data, a, p)));
            if proof < rule.warn_proof { out.warnings.push("warn.people.no_evidence".into()); }
            affected(w, v, p, -rule.arrest_shown, &mut out, rs);
            return Ok(out);
        }
        "release" => { let p = person("person")?; if w.person(p).status != LifeStatus::Arrested || w.person(p).country != a { return Err("this person is not imprisoned here".into()); } return Ok(out); }
        "reward" => { let p = person("person")?; if !w.person(p).active() { return Err("this person cannot be reached".into()); } out.cost.money = cmd.opt_num("amount", 0.0).max(0.0); out.cost.capital = if out.cost.money > 0.0 { 0.0 } else { rule.favour_capital }; return Ok(out); }
        "punish" => {
            let p = person("person")?;
            if w.person(p).country != a || !w.person(p).active() { return Err("this person does not answer to us".into()); }
            if cmd.str("how")? == "dismiss" && !matches!(w.person(p).employer, Some(E::Agency(..))) { return Err("only an officer can be dismissed here; ministers are removed by the government".into()); }
            out.cost.capital = 1.0;
            return Ok(out);
        }
        _ => {}
    }
    let p = plan(w, ctx, cmd)?;
    let open = entry(w, a, &p, &cmd.params);
    out.cost = Cost { capital: p.kind.capital, covert: p.kind.covert, money: p.budget };
    if p.budget > w.country(a).econ.m.gdp.max(1.0) * rule.budget_most { return Err("this is beyond the operational fund".into()); }
    if matches!(p.kind.id, "recruit" | "turn_officer") && p.person.is_some_and(|x| intel::leads(w, x)) { return Err("a head of state or of government cannot be won as an agent; pressure, money and talks are left".into()); }
    out.required = p.required.clone();
    let demand = cmd.str("demand").unwrap_or("support");
    let seen = p.person.map(|x| seen_traits(w, v, x, rs));
    out.success = match (p.kind.id, &seen, p.person) {
        ("plan" | "trap" | "disclose" | "interrogate", ..) => None,
        ("bribe", Some(t), Some(x)) => Some(chance(bribe_margin(w, a, x, t, p.budget, rs), rs)),
        ("blackmail", Some(t), Some(x)) => Some(chance(blackmail_margin(w.person(x).secrets[known_secret(w, v, x, cmd)?].severity, t, rule.stress_shown, demand, rs), rs)),
        ("threaten", Some(t), Some(_)) => Some(chance(threat_margin(menace(cmd.str("against")?, cmd.str("text")?, rs), power(w, a, p.country, rs), t, demand, rs), rs)),
        ("source", ..) => Some(station::willing(w, ctx.data, a, p.country, cmd.str("place")?, p.budget)),
        ("recruit" | "turn_officer", Some(t), Some(x)) => Some(chance(recruit_margin(w, a, x, t, p.budget, rs) + margin(w, ctx.data, a, &p, open) * rule.recruit_craft, rs)),
        _ => Some(chance(margin(w, ctx.data, a, &p, open), rs)),
    };
    if p.kind.id == "steal_tech" {
        let field = cmd.str("field")?;
        out.effects.insert("gap".into(), (theft::lead(w, a, p.country, field) * 12.0).round());
        out.effects.insert("stolen".into(), (theft::expected(w, ctx.data, a, p.country, field, p.budget) * 12.0).round());
    }
    for r in &p.required { if !p.insiders.contains(r) { out.warnings.push("warn.people.missing_insider".into()); } }
    if p.insiders.iter().any(|x| leak::seems_risky(w, v, *x, rs)) { out.warnings.push("warn.people.risky_insider".into()); }
    if p.insiders.len() > rule.warn_insiders { out.warnings.push("warn.people.many_insiders".into()); }
    if p.country != a && p.kind.wrong > rule.warn_wrong { out.warnings.push("warn.people.diplomatic".into()); }
    if p.person.is_some() && dossier(w, v, p.person.unwrap_or_default()) < rule.warn_known && out.success.is_some() { out.warnings.push("warn.people.little_known".into()); }
    let outside = oversight::outside(w, ctx.data, a, p.kind.id, cmd.flag("harsh"), p.target);
    if outside > 0.0 { out.warnings.push("warn.people.outside_law".into()); }
    if oversight::told(w, ctx.data, a, p.kind.id, p.target, outside).is_some() { out.warnings.push("warn.people.committee".into()); }
    out.warnings.dedup();
    if let Some(x) = p.person { affected(w, v, x, rule.harm_shown.get(p.kind.id).copied().unwrap_or(0.0), &mut out, rs); }
    Ok(out)
}
fn affected(w: &World, v: Viewer, p: PersonId, m: f64, out: &mut Preview, rs: &'static Rules) {
    let rule = &rs.ops;
    if m == 0.0 { return; }
    let direct: Vec<(E, f64, String)> = std::iter::once((E::Person(p), m, "why.people.direct".to_string())).chain(w.ties.dependents(E::Person(p)).filter(|t| tie_known(t, v)).map(|t| (t.from, m * t.strength, format!("why.people.tie_{}", tie_id(t.kind))))).collect();
    for x in direct { if x.1 < -rule.shown_from { out.losers.push(x); } else if x.1 > rule.shown_from { out.winners.push(x); } }
    for l in [&mut out.losers, &mut out.winners] { l.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs())); l.truncate(rule.shown_most); }
}
fn power(w: &World, a: CountryId, there: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.ops; let s = &w.country(a).services; if a == there { rule.power_home[0] + rule.power_home[1] * s.counter } else { s.foreign * rule.power_abroad[0] + rule.power_abroad[1] * s.intel.get(there.i()).copied().unwrap_or(0.0) as f64 } }

pub fn crime(secret: &str) -> bool { !matches!(secret, "affair" | "illness" | "addiction" | "plagiarism") }
pub fn evidence(w: &World, c: CountryId, p: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.ops;
    let x = w.person(p);
    let plot = w.country(c).services.findings.iter().any(|f| f.about == E::Person(p) && f.key == "finding.people.conspirator");
    let spy = intel::spies(w, c).filter(|x| x.0 == p).map(|x| x.1.confidence).fold(0.0, f64::max);
    x.secrets.iter().filter(|s| (s.public || s.known_by.contains(&E::Country(c))) && crime(&s.key)).map(|s| s.severity).fold(if plot { rule.plot_proof.max(spy) } else { spy }, f64::max)
}
fn court_release(w: &World, d: &GameData, c: CountryId, p: PersonId) -> f64 { let rs = rules(d); let rule = &rs.ops; clamp01(policy(w, d, c, "judicial_independence") * rule.court - evidence(w, c, p, rs)) }

pub fn fx(w: &World, from: CountryId, to: CountryId, x: f64) -> f64 { x / w.country(from).econ.m.fx.max(1e-6) * w.country(to).econ.m.fx.max(1e-6) }
fn group_acc(w: &World, c: CountryId, g: GroupKind) -> Option<Acc> { let co = w.country(c); co.regions.iter().find(|r| r.id == co.capital).or(co.regions.first()).map(|r| r.groups[g.i()].acc) }
pub fn give(w: &mut World, from: CountryId, to: CountryId, amount: f64, g: GroupKind, flow: Flow) -> f64 {
    let Some(acc) = group_acc(w, to, g) else { return 0.0 };
    let co = w.country_mut(from);
    let (gov, dealer) = (co.econ.gov, co.econ.fx_dealer);
    if from == to { return co.econ.ledger.pay(gov, acc, amount, flow); }
    let sent = co.econ.ledger.pay(gov, dealer, amount, flow);
    let there = fx(w, from, to, sent);
    let co = w.country_mut(to);
    let dealer = co.econ.fx_dealer;
    co.econ.ledger.pay(dealer, acc, there, flow)
}

pub fn secret_event(w: &mut World, c: CountryId, key: &str, importance: f64, args: Args, entities: &[E]) -> u32 {
    let mut e = Event::new(key, importance).args(args).country(c).secret(vec![c]);
    e.entities = entities.to_vec();
    w.emit(e)
}
pub fn public_event(w: &mut World, countries: &[CountryId], key: &str, importance: f64, args: Args, entities: &[E], cause: Option<CauseId>) -> u32 {
    let mut e = Event::new(key, importance).args(args);
    e.countries = countries.to_vec();
    e.entities = entities.to_vec();
    e.cause = cause;
    w.emit(e)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let a = cmd.actor;
    let date = w.date;
    let id = cmd.action.strip_prefix("people.").unwrap_or("").to_string();
    let done = |w: &mut World, key: &str, args: Args, secret: bool| { let c = w.cause(Some(a), &format!("cause.people.{key}"), args.clone(), secret); Outcome { args, ..Outcome::ok(&format!("result.people.{key}"), c) } };
    match id.as_str() {
        "inform" => {
            let (i, p) = (cmd.num("op")? as usize, cmd.person(w, "person")?);
            let text = cmd.str("text").map(String::from).unwrap_or_default();
            let o = &mut w.ops[i];
            let version = if text.is_empty() { 0 } else { o.versions.push(text); (o.versions.len() - 1) as u8 };
            if !o.insiders.iter().any(|x| x.person == p) { o.insiders.push(Insider { person: p, version, since: date }); }
            return Ok(done(w, "inform", args! {"who" => E::Person(p)}, true));
        }
        "abort" => { w.ops[cmd.num("op")? as usize].status = OpStatus::Aborted; return Ok(done(w, "abort", args! {}, true)); }
        "focus" => {
            let c = cmd.country(ctx.data, "country")?;
            let on = cmd.params.get("on").and_then(Value::as_bool).unwrap_or(true);
            let f = &mut w.country_mut(a).services.focus;
            f.retain(|x| *x != c);
            if on { f.insert(0, c); f.truncate(rule.focus_most); }
            return Ok(done(w, "focus", args! {"country" => E::Country(c)}, true));
        }
        "arrest" => {
            let p = cmd.person(w, "person")?;
            let args = args! {"who" => E::Person(p), "country" => E::Country(a)};
            let cause = w.cause(Some(a), "cause.people.arrest", args.clone(), false);
            arrest(w, p, cause, rs);
            let imp = rule.loud_arrest[0] + rule.loud_arrest[1] * w.person(p).influence;
            public_event(w, &[a], "people.arrested", imp, args.clone(), &[E::Person(p)], Some(cause));
            return Ok(Outcome { args, ..Outcome::ok("result.people.arrest", cause) });
        }
        "release" => {
            let p = cmd.person(w, "person")?;
            w.person_mut(p).status = LifeStatus::Active;
            remember(w.person_mut(p), Memory::new(date, E::Country(a), rule.feel_released, "memory.released"), rs);
            let out = done(w, "release", args! {"who" => E::Person(p)}, false);
            public_event(w, &[a], "people.released", rule.loud_released, args! {"who" => E::Person(p)}, &[E::Person(p)], out.cause);
            refresh(w, p, rs);
            return Ok(out);
        }
        "reward" => {
            let p = cmd.person(w, "person")?;
            let home = w.person(p).country;
            let got = give(w, a, home, cmd.opt_num("amount", 0.0).max(0.0), GroupKind::MiddleClass, Flow::Other);
            let x = w.person(p);
            let gain = if got > 0.0 { (rule.reward[0] * (1.0 + got / (rule.reward[1] * x.wealth + income_unit(w, home))).ln() * (rule.reward[2] + x.traits.greed)).min(rule.reward[3]) } else { rule.favour[0] + rule.favour[1] * x.traits.ambition };
            let x = w.person_mut(p);
            x.wealth += got;
            x.influence = clamp01(x.influence + rule.reward_influence);
            remember(x, Memory::new(date, E::Country(a), gain, "memory.rewarded"), rs);
            refresh(w, p, rs);
            return Ok(done(w, "reward", args! {"who" => E::Person(p)}, true));
        }
        "punish" => {
            let p = cmd.person(w, "person")?;
            let dismiss = cmd.str("how")? == "dismiss";
            let x = w.person_mut(p);
            if dismiss { x.employer = None; x.influence *= rule.dismissed[0]; x.fear = clamp01(x.fear + rule.dismissed[1]); } else { x.fear = clamp01(x.fear + rule.reprimand_fear); }
            remember(x, Memory::new(date, E::Country(a), if dismiss { -rule.feel_dismissed[0] } else { -rule.feel_dismissed[1] }, if dismiss { "memory.dismissed" } else { "memory.reprimanded" }), rs);
            if dismiss { w.ties.cut(E::Person(p), |t| t.kind == TieKind::WorksFor); }
            refresh(w, p, rs);
            return Ok(done(w, "punish", args! {"who" => E::Person(p)}, false));
        }
        _ => {}
    }
    let p = plan(w, ctx, cmd)?;
    if let Some(m) = p.required.iter().find(|r| !p.insiders.contains(r)) { return Err(format!("this cannot be done without {}", w.person(*m).called(&w.settings.lang))); }
    let mut args = args! {"target" => p.target, "kind" => format!("#op.{}", p.kind.id)};
    if let Some(r) = p.relative { args.insert("relative".into(), json!(w.person(p.person.unwrap_or_default()).family[r].name)); }
    args.insert("title".into(), cmd.str("title").map_or_else(|_| json!(format!("#op.{}", p.kind.id)), |t| json!(t)));
    let cause = w.cause(Some(a), &format!("cause.people.{}", p.kind.id), args.clone(), true);
    if !matches!(p.kind.id, "bribe" | "kill_story" | "fund_party") { give(w, a, a, p.budget, GroupKind::PublicServants, Flow::Other); }
    let text = cmd.str("text").unwrap_or_default().to_string();
    let split = cmd.flag("versions") || p.kind.id == "trap";
    let versions: Vec<String> = if split { (0..p.insiders.len()).map(|i| variant(ctx.data, &w.settings.lang, &text, i, date)).collect() } else { vec![text] };
    let oid = OpId(w.ops.len() as u32);
    let mut params = cmd.params.clone();
    if let Some(r) = p.relative { params["relative"] = json!(r); }
    let outside = oversight::outside(w, ctx.data, a, p.kind.id, cmd.flag("harsh"), p.target);
    if let Some(o) = params.as_object_mut() { o.remove("insiders"); o.remove("outside"); if outside > 0.0 { o.insert("outside".into(), json!(outside)); } }
    let member = oversight::told(w, ctx.data, a, p.kind.id, p.target, outside).filter(|x| !p.insiders.contains(x));
    let now = p.kind.months == 0;
    w.ops.push(Operation {
        id: oid, kind: p.kind.id.into(), actor: a, target: p.target, params, status: if now { OpStatus::Running } else { OpStatus::Preparing }, started: date, progress: 0.0, budget: p.budget, cause,
        insiders: p.insiders.iter().enumerate().map(|(i, x)| Insider { person: *x, version: if split { i as u8 } else { 0 }, since: date }).chain(member.map(|x| Insider { person: x, version: 0, since: date })).collect(),
        detected_by: vec![], leak: None, versions, published: None, intercepted: None, case: Default::default(),
    });
    if now { resolve(w, ctx, oid.0 as usize); }
    let o = &w.ops[oid.0 as usize];
    let ok = o.status == OpStatus::Succeeded;
    let key = if !now { "result.people.started".to_string() } else if p.kind.id == "plan" { "result.people.plan".into() } else { format!("opres.{}.{}", p.kind.id, if ok { "ok" } else { "fail" }) };
    Ok(Outcome { cause: Some(cause), key, args, data: json!({"op": oid.0, "succeeded": now.then_some(ok), "note": o.params.get("note")}) })
}
fn variant(d: &GameData, lang: &str, text: &str, i: usize, date: Date) -> String {
    let detail = d.text(lang, &format!("trap.detail.{}", i % 8)).replace("{n}", &(11 + 7 * i).to_string()).replace("{year}", &(date.year() + i as i32 % 2).to_string());
    format!("{text} {detail}").trim().to_string()
}
pub fn arrest(w: &mut World, p: PersonId, cause: CauseId, rs: &'static Rules) {
    let rule = &rs.ops;
    let (date, c) = (w.date, w.person(p).country);
    let x = w.person_mut(p);
    x.status = LifeStatus::Arrested;
    x.office = None;
    x.fear = clamp01(x.fear + rule.arrest_fear);
    x.last_act = Some((date, "arrested".into()));
    remember(x, Memory { cause: Some(cause), ..Memory::new(date, E::Country(c), -rule.feel_arrested, "memory.arrested") }, rs);
    for t in w.ties.dependents(E::Person(p)).map(|t| (t.from, t.strength)).collect::<Vec<_>>() { w.impact(t.0, -rule.arrest_ties * t.1, 0.0, cause); }
    w.country_mut(c).services.pressure.conspirators.retain(|x| *x != p);
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    for i in 0..w.ops.len() {
        if !hold::going(&w.ops[i]) { continue; }
        if w.ops[i].status == OpStatus::Succeeded { hold::month(w, ctx, i); continue; }
        let Some(k) = kind(&w.ops[i].kind, rs) else { continue };
        if let Some(p) = refusal(w, i, rs) {
            let o = &mut w.ops[i];
            o.status = OpStatus::Aborted;
            let (a, t) = (o.actor, o.target);
            secret_event(w, a, "people.op_refused", rule.loud_refused, args! {"who" => E::Person(p), "kind" => format!("#op.{}", k.id), "target" => t}, &[E::Person(p)]);
            continue;
        }
        w.ops[i].status = OpStatus::Running;
        if w.ops[i].case.hold.is_some() { hold::month(w, ctx, i); continue; }
        let open = plan_of(w, i, rs).map_or(0.0, |p| entry(w, w.ops[i].actor, &p, &w.ops[i].params));
        w.ops[i].progress += station::pace(w, ctx.data, &w.ops[i]) / (k.months as f64 * (1.0 - open)).max(1.0);
        intercept(w, ctx, i, k);
        if w.ops[i].progress >= 0.999 && hold::live(&w.ops[i]) { resolve(w, ctx, i); }
    }
    hold::named(w, ctx);
    hold::settle(w, ctx.data);
}
fn refusal(w: &World, i: usize, rs: &'static Rules) -> Option<PersonId> {
    let rule = &rs.ops;
    let o = &w.ops[i];
    if matches!(o.kind.as_str(), "plan" | "trap") { return None; }
    required(w, o.actor, kind(&o.kind, rs)?).into_iter().filter(|p| o.insiders.iter().any(|x| x.person == *p)).find(|p| { let x = w.person(*p); leak::opposition(w, o, *p, rs) - rule.refuse_loyalty * x.traits.loyalty - rule.refuse_opinion[0] * x.opinion_of(E::Country(o.actor)).max(-rule.refuse_opinion[1]) - rule.refuse_fear * x.fear > rule.refuse_from })
}

pub(crate) fn intercept(w: &mut World, ctx: &Ctx, i: usize, k: &Kind) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let a = w.ops[i].actor;
    let def = policy(w, ctx.data, a, "cyber_defense");
    let guard = rule.secrecy[0] * w.country(a).services.counter + rule.secrecy[1] * def;
    let target = target_country(w, w.ops[i].target);
    let mut rng = ctx.rng("people.intercept", i as u64);
    let hunters: Vec<CountryId> = w.country_ids().filter(|c| *c != a && !w.ops[i].detected_by.contains(c) && w.country(*c).services.foreign > rule.hunter_from).collect();
    let (abroad, far) = (target.filter(|t| *t != a), remote(k.id));
    for c in hunters {
        if w.ops[i].detected_by.contains(&c) { continue; }
        let s = &w.country(c).services;
        let reach = s.intel[a.i()] as f64 * rule.hunter[0] + rule.hunter[1] * s.cyber + if s.focus.contains(&a) { rule.hunter[2] } else { 0.0 } + if Some(c) == target { rule.hunter[3] } else { 0.0 };
        if !rng.chance(((reach - guard - rule.hunter_gap) * rule.hunter_chance[0]).clamp(0.0, rule.hunter_chance[1])) { continue; }
        notice(w, ctx.data, i, c);
        let (t, kd) = (w.ops[i].target, format!("#op.{}", k.id));
        intel::finding(w, c, E::Country(a), "finding.people.foreign_op", args! {"kind" => kd.clone(), "target" => t, "actor" => E::Country(a)}, rule.overheard, true, rs);
        if abroad == Some(c) {
            let loud = !far && gravity(&w.ops[i], rs) > rule.publish_from;
            if loud && !w.country(c).played() { w.ops[i].intercepted = Some((c, w.date)); }
            hold::met(w, ctx, i, c, loud, "intercept");
            if !hold::live(&w.ops[i]) { return; }
            continue;
        }
        if let Some(t) = abroad {
            if w.ops[i].detected_by.contains(&t) || !crew::BOUND.iter().any(|k| w.diplomacy.treaty(c, t, *k)) || w.diplomacy.score(c, t) <= w.diplomacy.score(c, a) { continue; }
            notice(w, ctx.data, i, t);
            let args = args! {"actor" => E::Country(a), "target" => w.ops[i].target, "kind" => kd, "by" => E::Country(c)};
            intel::finding(w, t, E::Country(a), "finding.people.foreign_op", args.clone(), rule.overheard, true, rs);
            secret_event(w, t, "people.op_passed_on", rule.loud_uncovered, args, &[E::Country(a), E::Country(c)]);
            let loud = !far && gravity(&w.ops[i], rs) > rule.publish_from;
            if loud && !w.country(t).played() { w.ops[i].intercepted = Some((c, w.date)); }
            hold::met(w, ctx, i, t, loud, "intercept");
            if !hold::live(&w.ops[i]) { return; }
            continue;
        }
        let hostile = w.diplomacy.score(a, c) < rule.hostile;
        if hostile && gravity(&w.ops[i], rs) > rule.publish_from && w.ops[i].published.is_none() { w.ops[i].intercepted = Some((c, w.date)); expose(w, ctx, i, "intercept"); }
    }
}
pub fn target_country(w: &World, t: E) -> Option<CountryId> {
    match t { E::Country(c) | E::Party(c, _) | E::Media(c, _) | E::Agency(c, _) | E::Group(c, _) | E::Industry(c, _) => Some(c), E::Region(r) => w.region_loc.get(r.i()).map(|x| x.0), E::Firm(f) => Some(f.country()), E::Person(p) => w.people.get(p.i()).map(|x| x.country), E::Gang(g) => w.gangs.get(g.i()).map(|x| x.home) }
}

pub fn expose(w: &mut World, ctx: &Ctx, i: usize, route: &str) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    if w.ops[i].published.is_some() { return; }
    let date = w.date;
    let (a, target, cause, kid) = { let o = &mut w.ops[i]; o.published = Some(date); if matches!(o.status, OpStatus::Preparing | OpStatus::Running) { o.status = OpStatus::Aborted; } (o.actor, o.target, o.cause, o.kind.clone()) };
    let wrong = gravity(&w.ops[i], rs);
    if let Some(c) = w.causes.get_mut(cause.i()) { c.secret = false; }
    let tc = target_country(w, target).unwrap_or(a);
    let blame = if tc == a { 1.0 } else if at_war(w, a, tc) { rule.blame_war } else { (rule.blame[0] + w.diplomacy.score(a, tc) / rule.blame[1]).clamp(rule.blame[2], 1.0) };
    for p in w.people.iter_mut().filter(|p| p.status != LifeStatus::Dead) {
        let me = E::Person(p.id);
        for m in p.memories.iter_mut().filter(|m| m.cause == Some(cause) && m.about == me) { m.about = E::Country(a); }
        if p.country == a || p.country == tc {
            let tired: f64 = p.memories.iter().filter(|m| m.key == "memory.scandal" && m.about == E::Country(a)).map(|m| strength(m, date, rs).abs()).sum();
            let e = -wrong * (rule.scandal_feel[0] + rule.scandal_feel[1] * p.traits.integrity) * if p.country == a { rule.scandal_feel[2] * blame } else { 1.0 } / (1.0 + rule.scandal_feel[3] * tired);
            if e < -rule.scandal_least { remember(p, Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), e, "memory.scandal") }, rs); }
        }
    }
    let pr = &mut w.country_mut(a).services.pressure;
    pr.scandal = clamp01(pr.scandal + wrong * rule.scandal_pressure * blame);
    let title = w.ops[i].params.get("title").cloned().unwrap_or_else(|| json!(format!("#op.{kid}")));
    let mut args = args! {"actor" => E::Country(a), "target" => target, "kind" => format!("#op.{kid}"), "route" => format!("#route.{route}")};
    if let Some(E::Country(c)) = (tc != a).then_some(E::Country(tc)) { args.insert("victim".into(), json!(E::Country(c))); }
    args.insert("title".into(), title);
    if let Some((c, _)) = w.ops[i].intercepted { args.insert("by".into(), json!(E::Country(c))); }
    let version = w.ops[i].leak.map_or(0, |l| l.2) as usize;
    args.insert("text".into(), json!(w.ops[i].versions.get(version).cloned().unwrap_or_default()));
    let mut cs = vec![a];
    if tc != a { cs.push(tc); }
    let key = match (kid.as_str(), route) { ("plan" | "trap", "intercept") => "people.plan_intercepted", ("plan" | "trap", _) => "people.plan_leaked", (_, "intercept") => "people.op_intercepted", _ => "people.op_exposed" };
    public_event(w, &cs, key, (rule.loud_exposed[0] + rule.loud_exposed[1] * wrong).min(rule.loud_exposed[2]), args, &[E::Country(a), target], Some(cause));
    let pf = policy(w, ctx.data, a, "press_freedom");
    for g in GroupKind::ALL { w.impact(E::Group(a, g.i() as u8), -rule.scandal_groups * wrong * pf * blame, 0.0, cause); }
    if tc == a { oversight::came_out(w, ctx, i, cause); return; }
    notice(w, ctx.data, i, tc);
    if w.ops[i].params.get("planted").is_none() { w.info.unmasked.push(Unmasked { by: a, against: tc, date, weight: wrong, hands: if remote(&w.ops[i].kind) { 0.0 } else { wrong }, story: 0, cause }); }
}
pub fn gravity(o: &Operation, rs: &'static Rules) -> f64 { let rule = &rs.ops; if o.kind == "plan" { o.params.get("gravity").and_then(Value::as_f64).unwrap_or(rule.gravity_none).clamp(0.0, 1.0) } else { kind(&o.kind, rs).map_or(rule.gravity_none, |k| oversight::weight(k, oversight::breach(o))) } }

fn plan_of(w: &World, i: usize, rs: &'static Rules) -> Option<Plan> {
    let o = &w.ops[i];
    let person = if let E::Person(p) = o.target { Some(p) } else { None };
    Some(Plan { kind: kind(&o.kind, rs)?, target: o.target, country: target_country(w, o.target)?, person, relative: o.params.get("relative").and_then(Value::as_u64).map(|x| x as usize), budget: o.budget, insiders: vec![], required: vec![] })
}

fn resolve(w: &mut World, ctx: &Ctx, i: usize) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let Some(p) = plan_of(w, i, rs) else { w.ops[i].status = OpStatus::Failed; return };
    let (a, cause, date) = (w.ops[i].actor, w.ops[i].cause, w.date);
    let prm = w.ops[i].params.clone();
    let st = |k: &str, d: &str| prm.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    let demand = st("demand", "support");
    let mut rng = ctx.rng("people.op", i as u64);
    let open = entry(w, a, &p, &prm);
    let m = margin(w, ctx.data, a, &p, open);
    let abroad = p.country != a;
    let mut ok = rng.chance(chance(m, rs));
    let kid = p.kind.id;
    if let Some(x) = p.person { if !w.person(x).active() && !matches!(kid, "interrogate" | "blackmail" | "disclose") { w.ops[i].status = OpStatus::Aborted; return; } }
    let me = p.person.map(E::Person);
    let traits = p.person.map(|x| w.person(x).traits).unwrap_or_default();
    let mut backfire = false;
    match (kid, p.person) {
        ("plan" | "trap", _) => ok = true,
        ("surveil", Some(x)) => if ok {
            let s = &mut w.country_mut(a).services;
            s.watched.retain(|y| y.0 != x);
            s.watched.push((x, date.plus(rule.watch_months)));
            intel::learn(w, a, x, rule.learn[0], rs);
        },
        ("bribe", Some(x)) => {
            let mg = bribe_margin(w, a, x, &traits, p.budget, rs);
            ok = mg > 0.0;
            if ok {
                let got = give(w, a, p.country, p.budget, GroupKind::Entrepreneurs, Flow::Bribe);
                crate::interest::purse::bribe(w, ctx.data, x, got);
                comply(w, ctx, a, x, &demand, TieKind::Funds, (rule.bribed_tie[0] + mg).min(rule.bribed_tie[1]), i);
            } else {
                remember(w.person_mut(x), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.feel_bribe[0] - rule.feel_bribe[1] * traits.integrity, "memory.bribe_offer") }, rs);
                backfire = traits.integrity * traits.courage > rule.bribe_speaks;
            }
        }
        ("threaten" | "intimidate", Some(x)) => {
            let against = st("against", "person");
            let mut sev = menace(&against, &st("text", ""), rs);
            if kid == "intimidate" {
                if !ok { w.ops[i].status = OpStatus::Failed; backfire = traits.courage > rule.attack_speaks; } else { sev = (sev + rule.attack_grave).min(1.0); }
                if ok && against == "person" { let y = w.person_mut(x); y.health = (y.health - rule.beaten_health[0]).max(rule.beaten_health[1]); }
                if ok && against == "property" { let y = w.person_mut(x); y.wealth *= rule.arson_left; }
            }
            if kid == "threaten" || ok {
                let mg = threat_margin(sev, power(w, a, p.country, rs), &traits, &demand, rs);
                let y = w.person_mut(x);
                y.fear = clamp01(y.fear + sev * (rule.threat_fear - traits.courage));
                y.stress = clamp01(y.stress + rule.threat_stress * sev);
                remember(y, Memory { cause: Some(cause), ..Memory::new(date, if kid == "threaten" { E::Country(a) } else { E::Person(x) }, -rule.feel_threat[0] - rule.feel_threat[1] * sev, if kid == "threaten" { "memory.threatened" } else { "memory.attacked" }) }, rs);
                ok = mg > 0.0;
                if ok { comply(w, ctx, a, x, &demand, TieKind::Leverage, (rule.threat_tie[0] + mg).min(rule.threat_tie[1]), i); } else { backfire = traits.courage > rule.threat_speaks; }
                if kid == "intimidate" { let c = p.country; public_event(w, &[c], if against == "property" { "people.arson" } else { "people.beaten" }, rule.loud_attack[0] + rule.loud_attack[1] * w.person(x).influence, args! {"who" => E::Person(x)}, &[E::Person(x)], None); }
            }
        }
        ("blackmail", Some(x)) => {
            let v = Viewer { country: Some(a), omniscient: false };
            match known_secret(w, v, x, &Command::new(a, Source::System, "", prm.clone())) {
                Err(_) => ok = false,
                Ok(n) => {
                    let sec = w.person(x).secrets[n].clone();
                    let sev = sec.severity * if sec.fake { rule.fake_worth } else { 1.0 };
                    let mg = blackmail_margin(sev, &traits, w.person(x).stress, &demand, rs);
                    remember(w.person_mut(x), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.feel_blackmail, "memory.blackmailed") }, rs);
                    ok = mg > 0.0;
                    if ok { w.person_mut(x).stress = clamp01(w.person(x).stress + rule.blackmail_stress); comply(w, ctx, a, x, &demand, TieKind::Leverage, (rule.blackmail_tie[0] + mg).min(rule.blackmail_tie[1]), i); }
                    else if traits.courage > rule.defy_from {
                        backfire = true;
                        w.person_mut(x).secrets[n].public = true;
                        let k = sec.key.clone();
                        public_event(w, &[p.country], "people.blackmail_defied", rule.loud_defied[0] + rule.loud_defied[1] * w.person(x).influence, args! {"who" => E::Person(x), "secret" => format!("#secret.{k}"), "actor" => E::Country(a)}, &[E::Person(x), E::Country(a)], None);
                    }
                }
            }
        }
        ("vet", Some(x)) => if ok {
            let mut found = 0;
            for _ in 0..rule.vet_digs { intel::learn(w, a, x, rule.learn[1], rs); if intel::dig(w, a, x, &mut rng, rs) { found += 1; } }
            if crate::interest::risk::audit(w, a, x, rs) > 0.0 { found += 1; }
            if found == 0 { w.ops[i].params["note"] = json!("opres.vet.clean"); }
        },
        ("gather", Some(x)) => if ok { ok = intel::dig(w, a, x, &mut rng, rs); intel::learn(w, a, x, rule.learn[2], rs); if !ok { w.ops[i].params["note"] = json!("opres.gather.clean"); } },
        ("fabricate", Some(x)) => if ok {
            let q = rule.fake_quality[0] + rule.fake_quality[1] * w.country(a).services.foreign.max(w.country(a).services.counter);
            let key = st("story", "bribe_taken");
            let year = date.year() - rule.fake_years - rng.below(rule.fake_span) as i32;
            w.person_mut(x).secrets.push(Secret { key, args: args! {"year" => year, "quality" => q}, severity: rule.fake_severity[0] + rule.fake_severity[1] * q, known_by: vec![E::Country(a)], public: false, fake: true });
        },
        ("disclose", Some(x)) => {
            let v = Viewer { country: Some(a), omniscient: false };
            ok = false;
            if let Ok(n) = known_secret(w, v, x, &Command::new(a, Source::System, "", prm.clone())) {
                ok = true;
                if st("audience", "public") == "family" { family_learns(w, x, n, cause, rs); } else { press::secret_out(w, ctx, x, n, Some(i)); }
            }
        }
        ("kidnap" | "assassinate", Some(x)) => {
            if ok { violence(w, x, p.relative, kid, &st("method", "accident"), cause, a, &demand, rs); } else {
                let y = w.person_mut(x);
                y.fear = clamp01(y.fear + rule.attempt_fear);
                remember(y, Memory { cause: Some(cause), ..Memory::new(date, E::Person(x), -rule.feel_attempt, "memory.attempt") }, rs);
                public_event(w, &[p.country], if kid == "kidnap" { "people.kidnap_failed" } else { "people.attempt_failed" }, rule.loud_attempt[0] + rule.loud_attempt[1] * w.person(x).influence, args! {"who" => E::Person(x)}, &[E::Person(x)], None);
            }
        }
        ("recruit" | "turn_officer", Some(x)) => {
            let mg = recruit_margin(w, a, x, &traits, p.budget, rs) + m * rule.recruit_craft;
            ok = mg > 0.0;
            let bond = (rule.agent_tie[0] + mg.max(0.0)).min(rule.agent_tie[1]);
            let masters: Vec<CountryId> = w.ties.of(E::Person(x)).filter(|t| t.kind == TieKind::Agent).filter_map(|t| if let E::Country(y) = t.to { Some(y) } else { None }).filter(|y| *y != a && *y != p.country).collect();
            for y in masters { caught(w, ctx.data, i, y, rule.report_sure); }
            if kid == "recruit" && traits.loyalty > rule.report_from && hold::told_us(w, i, x) {
                ok = true;
                w.ops[i].status = OpStatus::Succeeded;
                w.ops[i].case.hold = Some(OpHold { depth: bond, since: date, monthly: 0.0, turned: None });
                caught(w, ctx.data, i, p.country, rule.report_sure);
                let loud = p.kind.wrong > rule.caught_publish && t_wants(w, p.country, a, rs);
                hold::met(w, ctx, i, p.country, loud, "victim");
                if !hold::going(&w.ops[i]) { return; }
            } else if ok {
                tie_between(w, E::Person(x), E::Country(a), TieKind::Agent, bond, true, vec![a]);
                intel::learn(w, a, x, rule.learn[3], rs);
                remember(w.person_mut(x), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), rule.feel_recruited, "memory.recruited") }, rs);
                if kid == "turn_officer" && at_war(w, a, p.country) {
                    w.person_mut(x).status = LifeStatus::Exiled;
                    let c = w.cause(Some(a), "cause.people.surrender", args! {"who" => E::Person(x), "country" => E::Country(p.country)}, false);
                    w.impact(E::Agency(p.country, 6), -rule.officer_loss[0] - rule.officer_loss[1] * w.person(x).influence, 0.0, c);
                    public_event(w, &[p.country, a], "people.officer_surrendered", rule.loud_officer, args! {"who" => E::Person(x), "country" => E::Country(p.country), "actor" => E::Country(a)}, &[E::Person(x), E::Agency(p.country, 6)], Some(c));
                }
            } else {
                if traits.loyalty > rule.report_from { caught(w, ctx.data, i, p.country, rule.report_sure); }
                remember(w.person_mut(x), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.feel_offer, "memory.recruit_offer") }, rs);
            }
        }
        ("source", _) => {
            let place = st("place", "ministry");
            ok = rng.chance(station::willing(w, ctx.data, a, p.country, &place, p.budget));
            if ok { hold::begin(w, ctx.data, i); } else if rng.chance(station::reports(ctx.data, &place)) { caught(w, ctx.data, i, p.country, rule.report_sure); }
        }
        ("interrogate", Some(x)) => { leak::interrogate(w, ctx, i, x, prm.get("harsh").and_then(Value::as_bool).unwrap_or(false)); ok = true; }
        ("sabotage", _) => { let E::Region(r) = p.target else { return }; if ok { ok = sabotage(w, a, r, &st("what", "rail"), &mut rng, cause, rs); } }
        ("cyberattack", _) => {
            let used = hold::access(w, a, p.country, &st("sector", "power")).map(|x| x.0);
            let trap = used.is_some_and(|n| w.ops[n].case.hold.as_ref().is_some_and(|h| h.turned.is_some()));
            if let Some(n) = used { w.ops[n].status = if trap { OpStatus::Failed } else { OpStatus::Succeeded }; }
            ok &= !trap;
            if ok { cyberattack(w, ctx, a, p.country, &st("sector", "power"), open, &mut rng, cause); }
        }
        ("implant" | "rouse", _) => if ok { hold::begin(w, ctx.data, i); },
        ("steal_crypto", _) => if ok { ok = steal(w, i, a, &st("coin", ""), &mut rng, cause, rs); },
        ("steal_tech", _) => if ok { theft::send(w, ctx.data, a, p.country, &st("field", ""), p.budget, Some(OpId(i as u32))); },
        ("disinformation", _) => if ok {
            let subject = Command::new(a, Source::System, "", prm.clone()).country(ctx.data, "subject").unwrap_or(a);
            let q = rule.lie[0] + rule.lie[1] * w.country(a).services.foreign - rule.lie[2] * w.country(p.country).services.counter + if w.ties.of(E::Country(a)).any(|t| t.to == E::Country(p.country) && t.kind == TieKind::Influences) { rule.lie[3] } else { 0.0 };
            let (metric, level) = (st("metric", ""), prm.get("level").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 1.0));
            if !metric.is_empty() { intel::finding(w, p.country, E::Country(subject), "finding.people.metric", args! {"metric" => format!("#metric.{metric}"), "id" => metric, "value" => level}, q.clamp(rule.lie_sure[0], rule.lie_sure[1]), false, rs); }
            crate::info::fit(w, ctx.data);
            let about = prm.get("about").and_then(Value::as_str).and_then(|s| s.parse().ok());
            let planted = crate::info::moves::plant(w, ctx, a, p.country, prm.get("story").and_then(Value::as_str), about, p.budget, Some(OpId(i as u32)));
            if let Some(id) = planted { w.ops[i].params["planted"] = json!(id); }
            ok = planted.is_some() || !metric.is_empty();
        },
        ("fund_party", _) => {
            let E::Party(c, n) = p.target else { return };
            let got = give(w, a, c, p.budget, GroupKind::MiddleClass, Flow::Other);
            ok = got > 0.0;
            tie_between(w, p.target, E::Country(a), TieKind::Funds, rule.party_tie, true, vec![a]);
            crate::interest::chest::abroad(w, ctx, c, n, E::Country(a), got);
            if let Some(l) = w.country(c).politics.parties[n as usize].leader { remember(w.person_mut(l), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), rule.feel_funded, "memory.funded") }, rs); }
        }
        ("support_coup", _) => if ok {
            w.country_mut(p.country).services.pressure.backer = Some(a);
            crate::react::recruit_plotters(w, p.country, rule.coup_plotters, Some(a), rs);
            ok = !w.country(p.country).services.pressure.conspirators.is_empty();
        },
        ("kill_story", _) => { let E::Media(c, n) = p.target else { return }; (ok, backfire) = press::kill(w, ctx, a, c, n as usize, prm.get("story").and_then(Value::as_u64).unwrap_or(0) as usize, &st("method", "pressure"), p.budget, i); }
        _ => {}
    }
    if let Some(x) = p.person { files::note(w, ctx.data, a, x, None); }
    let stands = w.ops[i].case.hold.is_some();
    if !stands {
        w.ops[i].status = if ok { OpStatus::Succeeded } else { OpStatus::Failed };
        w.ops[i].progress = 1.0;
    }
    if let Some(x) = p.person { refresh(w, x, rs); }
    if backfire { if let Some(x) = p.person { victim_speaks(w, i, x, rs); } }
    if abroad && !stands && !matches!(kid, "plan" | "trap" | "bribe" | "threaten" | "blackmail" | "recruit" | "turn_officer" | "source") {
        let more = station::exposed(w, ctx.data, a, p.country, kid) + rule.trace[0] * (hold::covered(w, ctx.data, p.country, p.target, w.country(p.country).services.counter) - w.country(p.country).services.counter);
        if rng.chance(traced_near(w, a, p.country, p.kind, ok, more, rs)) { if remote(kid) { hold::trace_later(w, ctx, i, rng.f()); } else { uncover(w, ctx, i, p.country); } }
    }
    if w.ops[i].kind != "plan" && p.kind.months > 0 {
        let note = w.ops[i].params.get("note").and_then(Value::as_str).map(String::from).unwrap_or_else(|| format!("opres.{kid}.{}", if ok { "ok" } else { "fail" }));
        let mut args = args! {"kind" => format!("#op.{kid}"), "target" => p.target, "effect" => format!("#{note}")};
        if let Some(E::Person(x)) = me { if let Some(r) = p.relative.and_then(|r| w.person(x).family.get(r)) { args.insert("relative".into(), json!(r.name)); } }
        if kid != "trap" { secret_event(w, a, if ok { "people.op_success" } else { "people.op_failure" }, rule.loud_report, args, &[p.target]); }
    }
}
fn t_wants(w: &World, victim: CountryId, a: CountryId, rs: &'static Rules) -> bool { let rule = &rs.ops; w.diplomacy.score(victim, a) < rule.friendly }
pub fn uncover(w: &mut World, ctx: &Ctx, i: usize, by: CountryId) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let Some(k) = kind(&w.ops[i].kind, rs) else { return };
    let conf = (rule.caught_sure[0] + rule.caught_sure[1] * w.country(by).services.counter).min(rule.caught_sure[2]);
    caught(w, ctx.data, i, by, conf);
    let loud = k.wrong > rule.caught_publish && t_wants(w, by, w.ops[i].actor, rs);
    hold::met(w, ctx, i, by, loud, "caught");
}
pub(crate) fn notice(w: &mut World, d: &GameData, i: usize, by: CountryId) {
    let ours = target_country(w, w.ops[i].target) == Some(by);
    let date = w.date;
    let o = &mut w.ops[i];
    if o.detected_by.contains(&by) { return; }
    o.detected_by.push(by);
    if ours && o.case.noticed.is_none() { o.case.noticed = Some(date); }
    if o.kind == "steal_tech" && o.target == E::Country(by) {
        let (a, wrong) = (o.actor, gravity(o, rules(d)));
        w.diplomacy.add_score(a, by, -ni_tech::stat(d).r.theft.anger * wrong);
    }
    files::spotted(w, by, i);
}
fn caught(w: &mut World, d: &GameData, i: usize, by: CountryId, conf: f64) {
    let rs = rules(d);
    let rule = &rs.ops;
    if w.ops[i].detected_by.contains(&by) { return; }
    notice(w, d, i, by);
    let (a, t, k) = (w.ops[i].actor, w.ops[i].target, format!("#op.{}", w.ops[i].kind));
    let args = args! {"actor" => E::Country(a), "target" => t, "kind" => k};
    intel::finding(w, by, E::Country(a), "finding.people.foreign_op", args.clone(), conf, true, rs);
    secret_event(w, by, "people.op_uncovered", rule.loud_uncovered, args, &[E::Country(a), t]);
}
fn victim_speaks(w: &mut World, i: usize, x: PersonId, rs: &'static Rules) {
    let rule = &rs.ops;
    w.ops[i].params["victim_spoke"] = json!(true);
    if let Some((c, m, j)) = leak::journalist_for(w, x, rs).or_else(|| leak::any_journalist(w, x, rs)) { let about = E::Country(w.ops[i].actor); press::open(w, c, m, j, about, None, Some(OpId(i as u32)), rule.victim_proof, Some(x), rs); }
}

#[allow(clippy::too_many_arguments)]
pub fn comply(w: &mut World, ctx: &Ctx, a: CountryId, x: PersonId, demand: &str, kind: TieKind, s: f64, op: usize) {
    let rs = rules(ctx.data);
    match demand {
        "resign" => resign(w, x, Some(w.ops[op].cause), true, rs),
        "information" => { let n = intel::tell(w, a, x, rs); files::told(w, ctx.data, a, x); w.ops[op].params["note"] = json!(if n > 0 { "opres.told" } else { "opres.told_nothing" }); }
        "agent" if w.person(x).country != a => tie_between(w, E::Person(x), E::Country(a), TieKind::Agent, s, true, vec![a]),
        _ => {}
    }
    if demand != "resign" { tie_between(w, E::Person(x), E::Country(a), kind, s, true, vec![a]); }
    if demand == "silence" {
        for c in &mut w.countries { for m in &mut c.media { for q in &mut m.inquiries { if q.journalist == x || q.source == Some(x) { q.killed = true; } } } }
    }
}
pub fn resign(w: &mut World, x: PersonId, cause: Option<CauseId>, forced: bool, rs: &'static Rules) {
    let rule = &rs.ops;
    let c = w.person(x).country;
    let office = w.person(x).office;
    let p = w.person_mut(x);
    p.office = None;
    p.influence *= rule.resign_influence;
    let infl = p.influence;
    if office.is_none() { p.status = LifeStatus::Retired; }
    w.country_mut(c).politics.vacate(x);
    let post = office.map_or("#post.none".to_string(), |o| format!("#office.{}", o.id()));
    public_event(w, &[c], if forced { "people.resigned_personal" } else { "people.resigned" }, rule.loud_resigned[0] + rule.loud_resigned[1] * infl, args! {"who" => E::Person(x), "office" => post}, &[E::Person(x)], if forced { None } else { cause });
}

fn family_learns(w: &mut World, x: PersonId, n: usize, cause: CauseId, rs: &'static Rules) {
    let rule = &rs.ops;
    let date = w.date;
    let sev = w.person(x).secrets[n].severity;
    let key = w.person(x).secrets[n].key.clone();
    let p = w.person_mut(x);
    for r in p.family.iter_mut().filter(|r| r.adult) { r.closeness = clamp01(r.closeness - sev * if key == "affair" { rule.family_cold[0] } else { rule.family_cold[1] }); }
    p.stress = clamp01(p.stress + rule.family_stress * sev);
    p.influence = clamp01(p.influence - rule.family_influence * sev);
    remember(p, Memory { cause: Some(cause), ..Memory::new(date, E::Person(x), -rule.feel_family[0] * sev - rule.feel_family[1], "memory.family_told") }, rs);
    let kin: Vec<PersonId> = p.family.iter().filter_map(|r| r.person).collect();
    for k in kin { remember(w.person_mut(k), Memory { cause: Some(cause), args: args! {"who" => E::Person(x)}, ..Memory::new(date, E::Person(x), -rule.feel_kin * sev, "memory.kin_betrayed") }, rs); }
}

#[allow(clippy::too_many_arguments)]
fn violence(w: &mut World, x: PersonId, relative: Option<usize>, kid: &str, method: &str, cause: CauseId, a: CountryId, demand: &str, rs: &'static Rules) {
    let rule = &rs.ops;
    let (date, c, infl) = (w.date, w.person(x).country, w.person(x).influence);
    if let Some(r) = relative {
        let name = w.person(x).family[r].name.clone();
        let kin = w.person(x).family[r].person;
        let p = w.person_mut(x);
        p.stress = clamp01(p.stress + rule.relative_stress);
        p.fear = clamp01(p.fear + rule.relative_fear[0] * (rule.relative_fear[1] - p.traits.courage));
        let key = if kid == "kidnap" { "memory.relative_taken" } else { p.family[r].alive = false; "memory.relative_killed" };
        remember(p, Memory { cause: Some(cause), args: args! {"relative" => name}, ..Memory::new(date, E::Person(x), -1.0, key) }, rs);
        public_event(w, &[c], if kid == "kidnap" { "people.relative_kidnapped" } else { "people.relative_killed" }, rule.loud_relative[0] + rule.loud_relative[1] * infl, args! {"who" => E::Person(x), "relative" => name}, &[E::Person(x)], None);
        if let (Some(k), "assassinate") = (kin, kid) { die(w, k, Some(cause), rs); }
        if kid == "kidnap" { let s = clamp01(rule.hostage_tie[0] - rule.hostage_tie[1] * w.person(x).traits.courage); if demand == "resign" { resign(w, x, None, true, rs); } else { tie_between(w, E::Person(x), E::Country(a), TieKind::Leverage, s, true, vec![a]); } }
        return;
    }
    if kid == "kidnap" {
        let p = w.person_mut(x);
        p.status = LifeStatus::Missing;
        p.office = None;
        p.last_act = Some((date, "missing".into()));
        w.impact(E::Person(x), -rule.vanished_ties, 0.0, cause);
        public_event(w, &[c], "people.disappeared", rule.loud_vanished[0] + rule.loud_vanished[1] * infl, args! {"who" => E::Person(x)}, &[E::Person(x)], None);
    } else {
        let quiet = matches!(method, "accident" | "poison" | "suicide");
        let unlikely = method == "suicide" && w.person(x).stress < rule.suicide_doubt;
        die(w, x, Some(cause), rs);
        public_event(w, &[c], if quiet { "people.died_suddenly" } else { "people.murdered" }, rule.loud_killed[0] + rule.loud_killed[1] * infl, args! {"who" => E::Person(x), "method" => format!("#method.{method}")}, &[E::Person(x)], None);
        if x.i() < w.people.len() && (unlikely || w.person(x).opinion_of(E::Country(c)) < rule.suspect_from) {
            let friends: Vec<PersonId> = w.ties.dependents(E::Person(x)).filter(|t| t.strength > 0.0).filter_map(|t| if let E::Person(q) = t.from { Some(q) } else { None }).collect();
            for q in friends { let y = w.person_mut(q); if y.traits.cunning > rule.suspect_cunning { remember(y, Memory { args: args! {"who" => E::Person(x)}, ..Memory::new(date, E::Country(c), -rule.feel_suspect, "memory.suspects_state") }, rs); } }
        }
    }
}
pub fn die(w: &mut World, x: PersonId, cause: Option<CauseId>, rs: &'static Rules) {
    let rule = &rs.ops;
    if w.person(x).status == LifeStatus::Dead { return; }
    let c = cause.unwrap_or_else(|| w.cause(None, "cause.people.death", args! {"who" => E::Person(x)}, false));
    for (from, s, k) in w.ties.dependents(E::Person(x)).map(|t| (t.from, t.strength, t.kind)).collect::<Vec<_>>() {
        let s = if matches!(k, TieKind::Leverage | TieKind::Owes) { -rule.relief * s } else { s };
        w.impact(from, -s, 0.0, c);
    }
    for r in w.person(x).family.iter().filter_map(|r| r.person).collect::<Vec<_>>() { for k in &mut w.person_mut(r).family { if k.person == Some(x) { k.alive = false; } } }
    let p = w.person_mut(x);
    p.status = LifeStatus::Dead;
    p.office = None;
    p.memories.retain(|m| m.weight.abs() > rule.death_memory);
    let co = p.country;
    w.country_mut(co).services.pressure.conspirators.retain(|y| *y != x);
}

fn sabotage(w: &mut World, a: CountryId, r: RegionId, what: &str, rng: &mut Rng, cause: CauseId, rs: &'static Rules) -> bool {
    let rule = &rs.ops;
    let c = w.region_loc[r.i()].0;
    let hit = rule.sabotage_hit[0] + rule.sabotage_hit[1] * rng.f();
    let modes: &[Mode] = match what { "rail" => &[Mode::Rail], "road" => &[Mode::Road], "power" => &[Mode::Power], "pipeline" => &[Mode::PipelineOil, Mode::PipelineGas], "port" => &[Mode::Sea], _ => &[] };
    if what == "plant" {
        let co = w.country_mut(c);
        let Some(ri) = co.regions.iter().position(|x| x.id == r) else { return false };
        let Some(pl) = co.econ.plants.iter_mut().filter(|p| p.region as usize == ri && p.capacity > 0.0 && p.owner.is_some()).max_by(|a, b| a.capacity.total_cmp(&b.capacity)) else { return false };
        pl.capacity *= 1.0 - hit * rule.plant_lost;
        let (f, ind) = (pl.owner, pl.industry);
        if let Some(f) = f { w.impact(E::Firm(f), -hit, 0.0, cause); }
        public_event(w, &[c], "people.plant_sabotaged", rule.loud_sabotage, args! {"region" => E::Region(r), "industry" => E::Industry(c, ind), "firm" => f.map_or(E::Region(r), E::Firm)}, &[E::Region(r)], None);
        w.events.last_mut().expect("just added").region = Some(r);
        return true;
    }
    let Some(e) = (0..w.network.edges.len()).filter(|i| { let e = &w.network.edges[*i]; (e.a == r.0 || e.b == r.0) && modes.contains(&e.mode) }).max_by(|a, b| { let f = |i: usize| w.network.edges[i].capacity * (rule.line_idle + w.network.edges[i].load); f(*a).total_cmp(&f(*b)) }) else { return false };
    w.strike(Strike { edge: e as u32, hit, kind: Peril::Sabotage, by: Some(E::Country(a)), cause: Some(cause) });
    w.impact(E::Region(r), -rule.sabotage_feel * hit, 0.0, cause);
    public_event(w, &[c], "people.line_sabotaged", rule.loud_sabotage, args! {"region" => E::Region(r), "what" => format!("#sabotage.{what}"), "damage" => (hit * 100.0).round()}, &[E::Region(r)], None);
    w.events.last_mut().expect("just added").region = Some(r);
    true
}

pub fn cyberattack(w: &mut World, ctx: &Ctx, a: CountryId, c: CountryId, sector: &str, open: f64, rng: &mut Rng, cause: CauseId) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let hit = if sector == "power" { rule.cyber_dark * 12.0 / (365.25 * 24.0) } else { rule.cyber_hit[0] + rule.cyber_hit[1] * rng.f() };
    hold::outage(w, ctx.data, c, sector, hold::at(&hold::rules(ctx.data).outage, open + (1.0 - open) * rng.f()));
    match sector {
        "power" => {
            let ids: Vec<u16> = w.country(c).regions.iter().map(|r| r.id.0).collect();
            let mut es: Vec<usize> = (0..w.network.edges.len()).filter(|i| { let e = &w.network.edges[*i]; e.mode == Mode::Power && (ids.contains(&e.a) || ids.contains(&e.b)) }).collect();
            es.sort_by(|x, y| w.network.edges[*y].capacity.total_cmp(&w.network.edges[*x].capacity).then(x.cmp(y)));
            for e in es.into_iter().take(rule.cyber_lines) { w.strike(Strike { edge: e as u32, hit, kind: Peril::Sabotage, by: Some(E::Country(a)), cause: Some(cause) }); }
        }
        "banks" => w.impact(E::Industry(c, ctx.data.industry("finance_ind")), -hit, 0.0, cause),
        "government" => { let i = &mut w.country_mut(a).services.intel[c.i()]; *i = (*i + rule.cyber_state[0] * hit as f32 + rule.cyber_state[1]).min(1.0); if let Some(p) = w.country(c).politics.holder(Interior) { intel::dig(w, a, p, rng, rs); } }
        "media" => { let n = w.country(c).media.len(); for i in 0..n { w.impact(E::Media(c, i as u8), -rule.cyber_media * hit, 0.0, cause); } }
        _ => { w.impact(E::Agency(c, 6), -rule.cyber_army * hit, 0.0, cause); let i = &mut w.country_mut(a).services.intel[c.i()]; *i = (*i + rule.cyber_army_intel * hit as f32).min(1.0); }
    }
    let ev = public_event(w, &[c], "people.cyberattack", rule.loud_cyber, args! {"country" => E::Country(c), "sector" => format!("#sector.{sector}")}, &[E::Country(c)], None);
    let _ = ev;
}

fn steal(w: &mut World, i: usize, a: CountryId, coin: &str, rng: &mut Rng, cause: CauseId, rs: &'static Rules) -> bool {
    let rule = &rs.ops;
    let holder = w.ops[i].target;
    let cyber = w.country(a).services.cyber;
    let has = |c: &Crypto| c.holdings.iter().filter(|h| h.0 == holder).map(|h| h.1).sum::<f64>();
    let Some(n) = (0..w.crypto.len()).filter(|n| (coin.is_empty() || w.crypto[*n].code == coin || w.crypto[*n].name == coin) && has(&w.crypto[*n]) > 0.0).max_by(|x, y| (has(&w.crypto[*x]) * w.crypto[*x].price).total_cmp(&(has(&w.crypto[*y]) * w.crypto[*y].price))) else { return false };
    let take = has(&w.crypto[n]) * (rule.theft[0] + rule.theft[1] * cyber + rule.theft[2] * rng.f()).min(rule.theft[3]);
    let c = &mut w.crypto[n];
    let mut left = take;
    for h in c.holdings.iter_mut().filter(|h| h.0 == holder) { let x = left.min(h.1); h.1 -= x; left -= x; }
    match c.holdings.iter_mut().find(|h| h.0 == E::Country(a)) { Some(h) => h.1 += take, None => c.holdings.push((E::Country(a), take)) }
    let (code, usd) = (c.code.clone(), take * c.price);
    w.ops[i].params["stolen"] = json!({"coin": code, "coins": take, "usd": usd});
    w.impact(holder, -rule.feel_theft, 0.0, cause);
    let home = target_country(w, holder).unwrap_or(a);
    public_event(w, &[home], "people.crypto_theft", rule.loud_theft, args! {"holder" => holder, "coin" => code, "usd" => if usd >= 10.0 { usd.round() } else { (usd * 100.0).round() / 100.0 }}, &[holder], None);
    true
}

pub fn custody(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.ops;
    let now = w.date;
    for i in 0..w.people.len() {
        let p = &w.people[i];
        let since = p.last_act.as_ref().map_or(now, |x| x.0);
        let (id, c) = (p.id, p.country);
        match p.status {
            LifeStatus::Arrested if now.months_since(since) == rule.court_month && court_release(w, ctx.data, c, id) > rule.court_from => {
                w.people[i].status = LifeStatus::Active;
                let pr = &mut w.country_mut(c).services.pressure;
                pr.scandal = clamp01(pr.scandal + rule.court_scandal);
                public_event(w, &[c], "people.court_released", rule.loud_court[0] + rule.loud_court[1] * w.people[i].influence, args! {"who" => E::Person(id), "country" => E::Country(c)}, &[E::Person(id)], None);
            }
            LifeStatus::Arrested if now.months_since(since) >= rule.custody_most => w.people[i].status = LifeStatus::Retired,
            LifeStatus::Missing if now.months_since(since) >= rule.missing_most => {
                let p = &mut w.people[i];
                p.status = LifeStatus::Active;
                p.fear = clamp01(p.fear + rule.returned_fear);
                p.influence *= rule.returned_influence;
                remember(p, Memory::new(now, E::Person(id), -rule.feel_returned, "memory.kidnapped"), rs);
                public_event(w, &[c], "people.returned", rule.loud_returned, args! {"who" => E::Person(id)}, &[E::Person(id)], None);
            }
            _ => {}
        }
    }
}
