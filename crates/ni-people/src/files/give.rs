use super::{trade, *};
use crate::{attitude::{reasons_about, remember}, crew, interest::risk, leak, make::policy, ops::{DEMANDS, chance, crime, expose, public_event, seen_traits}, press};
use ni_core::prelude::*;

pub const WAYS: [&str; 10] = ["court", "press", "leak", "party", "committee", "person", "state", "table", "family", "tribunal"];
const ASKS: [&str; 3] = ["goodwill", "file", "money"];
const ACTION: &str = "people.give_file";
pub const KIND: &str = "hand_over";

pub fn owns(a: &str) -> bool { a == ACTION }
pub fn actions() -> Vec<ActionDef> {
    let choice = |o: &[&str]| ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() };
    let any = |k: &[&str]| ParamKind::Entity { kinds: k.iter().map(|s| s.to_string()).collect() };
    vec![action(ACTION, "people", true, vec![param("file", any(&["person", "country"])), param("way", choice(&WAYS)), optional("to", any(&["person", "party", "media", "country"])), optional("part", choice(&["all", "lawful"])), optional("demand", choice(&DEMANDS)), optional("ask", choice(&ASKS)), optional("insiders", ParamKind::Insiders)])]
}

pub struct Plan { pub file: E, pub way: &'static str, pub to: E, pub person: Option<PersonId>, pub deeds: Vec<Stain>, pub insiders: Vec<PersonId>, pub required: Vec<PersonId>, pub outside: f64 }
impl Plan {
    pub fn proof(&self) -> f64 { together(self.deeds.iter().map(|x| x.proof)) }
    pub fn strongest(&self) -> &Stain { self.deeds.iter().max_by(|a, b| a.severity.total_cmp(&b.severity)).expect("a plan has deeds") }
}
pub fn quiet(way: &str) -> bool { matches!(way, "leak" | "party" | "state") }

fn at_desk(w: &World, c: CountryId, m: u8) -> Option<(CountryId, u8, PersonId)> {
    let j = w.countries.get(c.i())?.media.get(m as usize)?.journalists.iter().copied().filter(|j| w.person(*j).active()).max_by(|a, b| w.person(*a).influence.total_cmp(&w.person(*b).influence).then(b.cmp(a)))?;
    Some((c, m, j))
}
pub fn desk(w: &World, to: E) -> Option<(CountryId, u8, PersonId)> { match to { E::Person(p) => leak::outlet_of(w, p), E::Media(c, m) => at_desk(w, c, m), _ => None } }
pub fn head(w: &World, c: CountryId, i: u8) -> Option<PersonId> { w.country(c).politics.parties.get(i as usize).filter(|q| q.dissolved.is_none())?.leader.filter(|p| w.person(*p).active()) }

fn bound(w: &World, a: CountryId, t: CountryId) -> bool { crew::BOUND.iter().any(|k| w.diplomacy.treaty(a, t, *k)) }

pub fn plan(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Plan, String> {
    let (d, a) = (ctx.data, cmd.actor);
    let rs = book(d);
    let file = cmd.entity("file")?;
    let person = match file { E::Person(p) if p.i() < w.people.len() => Some(p), E::Country(c) if c.i() < w.countries.len() && c != a => None, _ => return Err("there is no file on this subject".into()) };
    let way = cmd.str("way")?;
    let way = WAYS.into_iter().find(|x| *x == way).ok_or("unknown way")?;
    let to = cmd.entity("to").ok();
    let f = folder(w, d, a, file);
    if f.leaves.is_empty() { return Err("there is no file on this subject".into()); }
    let boss = w.country(a).politics.leader();
    let lawful = cmd.str("part").is_ok_and(|x| x == "lawful");
    let ground = match way { "court" | "committee" => (true, true), "tribunal" | "state" | "table" => (way != "table", false), _ => (false, false) };
    let deeds: Vec<Stain> = deeds(w, d, file, &f).into_iter().filter(|x| x.severity > 0.0 && !(lawful && x.breach > 0.0) && (ground.0 || !x.public) && (!ground.1 || crime(&x.key))).collect();
    if deeds.is_empty() { return Err("nothing in this file can be used in this way".into()); }
    let home = person.filter(|p| w.person(*p).country == a);
    if let Some(p) = person { if w.person(p).status == LifeStatus::Dead { return Err("this person is dead".into()); } }
    let to = match way {
        "court" => {
            let p = home.ok_or("our courts do not judge this person")?;
            if p == boss { return Err("this is the head of government".into()); }
            if !matches!(w.person(p).status, LifeStatus::Active | LifeStatus::Retired) { return Err("this person cannot be reached".into()); }
            w.country(a).politics.holder(Office::Justice).filter(|q| *q != p && w.person(*q).active()).map_or(E::Country(a), E::Person)
        }
        "committee" => { home.ok_or("our parliament does not look into this person")?; E::Country(a) }
        "press" => E::Country(a),
        "leak" => {
            let (c, m, j) = match to { Some(e) => desk(w, e).ok_or("choose a newsroom or a journalist")?, None => person.filter(|_| home.is_none()).and_then(|p| outlet(w, p, rs)).or_else(|| leak::any_journalist(w, boss, rs)).ok_or("no newsroom would take this")? };
            if person == Some(j) { return Err("a file is not given to the one it concerns".into()); }
            if matches!(to, Some(E::Person(_))) { E::Person(j) } else { E::Media(c, m) }
        }
        "party" => {
            let (c, i) = match to { Some(E::Party(c, i)) => (c, i), Some(E::Person(q)) if q.i() < w.people.len() => (w.person(q).country, w.person(q).party.ok_or("choose a party")?), _ => return Err("choose a party".into()) };
            let l = head(w, c, i).filter(|_| c == a || person.is_some_and(|p| w.person(p).country == c)).ok_or("this party has nobody to take the file")?;
            if person.is_none() || person == Some(l) || l == boss { return Err("a file is not given to the one it concerns".into()); }
            E::Party(c, i)
        }
        "person" | "family" => { let p = person.ok_or("choose a person")?; if p == boss || !w.person(p).active() { return Err("this person cannot be reached".into()); } E::Person(p) }
        "state" => {
            let t = match to { Some(E::Country(t)) => t, Some(E::Person(q)) if q.i() < w.people.len() => w.person(q).country, _ => return Err("choose a foreign country".into()) };
            if t == a || t.i() >= w.countries.len() || !w.country(t).alive() || file == E::Country(t) { return Err("choose a foreign country".into()); }
            E::Country(t)
        }
        "table" => {
            let t = person.map_or_else(|| ops::target_country(w, file).unwrap_or(a), |p| w.person(p).country);
            if t == a { return Err("this file does not concern a foreign state".into()); }
            if !deeds.iter().any(|x| proof::fear(w, d, t, file, x) > 0.0) { return Err("this state has nothing to fear from this file".into()); }
            if person.is_some_and(|p| !choose::cabinet(w, t).contains(&p)) { return Err("this person does not speak for the government of that state".into()); }
            E::Country(t)
        }
        _ => { let c = person.map_or(file, |p| E::Country(w.person(p).country)); if c == E::Country(a) { return Err("this file does not concern a foreign state".into()); } c }
    };
    let k = ops::kind(KIND, rs).ok_or("unknown way")?;
    let required = if quiet(way) { ops::required(w, a, k).into_iter().filter(|p| Some(*p) != person).collect() } else { vec![] };
    let mut insiders: Vec<PersonId> = cmd.entities("insiders")?.into_iter().filter_map(|e| if let E::Person(p) = e { Some(p) } else { None }).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active()) && Some(*p) != person).collect();
    if insiders.is_empty() { insiders = required.clone(); }
    if quiet(way) { insiders.extend(match to { E::Media(..) | E::Person(_) => desk(w, to).map(|x| x.2), E::Party(c, i) => head(w, c, i), _ => None }); }
    insiders.sort_unstable();
    insiders.dedup();
    let bound = matches!(to, E::Country(t) if t != a && bound(w, a, t));
    let outside = if quiet(way) && !bound { oversight::outside(w, d, a, KIND, false, file) } else { 0.0 };
    Ok(Plan { file, way, to, person, deeds, insiders, required, outside })
}

pub fn uses(w: &World, d: &GameData, t: &Traits, care: f64, l: PersonId, x: PersonId, p: &Plan) -> bool {
    let u = rules(d).uses;
    let apart = w.person(l).party != w.person(x).party;
    -u[0] * care + if apart { u[1] } else { -u[1] } + u[2] * t.ambition * w.person(x).influence - u[3] * t.integrity * p.deeds.iter().map(|x| x.breach).fold(p.outside, f64::max) > 0.0
}
fn case(w: &World, x: PersonId) -> Option<usize> { w.interest.probes.iter().position(|q| q.who == x && q.stage.open()) }
fn sitting(w: &World, c: CountryId, x: PersonId) -> Option<usize> { w.country(c).politics.powers.commissions.iter().position(|q| q.subject == x && q.open()) }
pub fn system<'a>(ctx: &Ctx<'a>, id: &str) -> Result<&'a dyn System, String> { ctx.systems.iter().find(|s| s.id() == id).map(|s| s.as_ref()).ok_or_else(|| "there is nobody to take this".to_string()) }
fn inquiry(p: &Plan, a: CountryId) -> Command { Command::new(a, Source::System, "politics.inquiry_open", json!({"person": p.file, "shown": p.strongest().severity})) }
fn tribunal(p: &Plan, a: CountryId) -> Command { Command::new(a, Source::Player, "nations.evidence", json!({"country": p.to})) }
fn press_on(p: &Plan, x: PersonId, secret: Option<usize>, a: CountryId, cmd: &Command) -> Command {
    let mut v = json!({"person": E::Person(x), "secret": secret});
    for k in ["demand", "insiders"] { if let Some(y) = cmd.params.get(k).filter(|y| !y.is_null()) { v[k] = y.clone(); } }
    if p.way == "family" { v["audience"] = json!("family"); }
    Command::new(a, cmd.source, if p.way == "family" { "people.disclose" } else { "people.blackmail" }, v)
}

fn best(w: &World, ctx: &Ctx, a: CountryId, file: E, way: &str) -> Option<E> {
    let ours = matches!(file, E::Person(p) if w.person(p).country == a);
    let all: Vec<E> = match way {
        "party" => (0..w.country(a).politics.parties.len() as u8).map(|i| E::Party(a, i)).collect(),
        "state" => w.country_ids().filter(|t| *t != a && w.country(*t).alive() && (!ours || bound(w, a, *t))).map(E::Country).collect(),
        _ => return None,
    };
    let gain = |to: E| -> Option<f64> {
        let p = plan(w, ctx, &Command::new(a, Source::Player, ACTION, json!({"file": file, "way": way, "to": to}))).ok()?;
        Some(match to { E::Country(t) => trade::worth(w, t, file, &p.deeds) * trade::trust(w, a, t) * w.country(t).econ.m.gdp / w.country(t).econ.m.fx.max(1e-9), E::Party(c, i) => { let q = &w.country(c).politics.parties[i as usize]; f64::from(q.seats) + q.polls }, _ => 0.0 })
    };
    all.into_iter().filter_map(|t| Some((gain(t)?, t))).max_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1))).map(|x| x.1)
}
pub fn ways(w: &World, ctx: &Ctx, a: CountryId, file: E) -> Vec<Value> {
    WAYS.iter().map(|way| {
        let mut v = json!({"file": file, "way": way});
        if let Some(t) = best(w, ctx, a, file, way) { v["to"] = json!(t); }
        let cmd = Command::new(a, Source::Player, ACTION, v.clone());
        let taker = plan(w, ctx, &cmd).ok().map(|p| p.to).filter(|to| *to != E::Country(a) && *to != file);
        let mut out = json!({"way": way, "params": v, "to": taker, "to_name": taker.map(|e| w.name(ctx.data, e, &w.settings.lang)), "talk": taker.or(Some(file).filter(|_| *way == "person")).and_then(|e| match e { E::Person(p) => Some(p), E::Party(c, i) => head(w, c, i), E::Country(t) => Some(w.country(t).politics.leader()).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active())), E::Media(..) => desk(w, e).map(|x| x.2), _ => None }).map(E::Person)});
        match preview(w, ctx, &cmd) { Ok(p) => out["preview"] = json!(p), Err(e) => out["error"] = json!(e) }
        out
    }).collect()
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let p = plan(w, ctx, cmd)?;
    let (d, a) = (ctx.data, cmd.actor);
    let rs = book(d);
    let rule = rules(d);
    let v = Viewer { country: Some(a), omniscient: false };
    let mut out = Preview { required: p.required.clone(), ..Default::default() };
    let warn = |out: &mut Preview, k: &str| { let k = format!("warn.people.{k}"); if !out.warnings.contains(&k) { out.warnings.push(k); } };
    let top = p.strongest().severity;
    if let Some(x) = p.person { out.losers.push((E::Person(x), -top, "why.people.direct".into())); }
    if let Some(i) = p.person.and_then(|x| w.person(x).party).filter(|_| matches!(p.way, "court" | "press" | "leak" | "committee")) { out.losers.push((E::Party(w.person(p.person.unwrap_or_default()).country, i), -top * w.person(p.person.unwrap_or_default()).influence, "why.people.tie_member".into())); }
    let caught = p.deeds.iter().any(|x| x.breach > 0.0);
    match p.way {
        "court" => {
            let x = p.person.ok_or("choose a person")?;
            if crate::interest::strength(w, d, a) < rs.case.opens && case(w, x).is_none() { return Err("the prosecutors are too weak to take this up".into()); }
            let kept = together(p.deeds.iter().filter(|x| stands(x.severity, x.breach)).map(|x| x.proof));
            out.cost.capital = rule.price * (1.0 - kept);
            out.effects.insert("files_proof".into(), p.proof());
            out.effects.insert("files_kept".into(), kept);
            out.effects.insert("files_months".into(), risk::trial_months(w, a, rs).round());
            if kept < p.proof() { warn(&mut out, "files_thrown"); }
            if p.deeds.iter().any(|y| y.at.is_some_and(|i| w.person(x).secrets[i].fake)) { warn(&mut out, "files_forged"); }
            if case(w, x).is_some() { warn(&mut out, "files_case"); }
        }
        "committee" => {
            let x = p.person.ok_or("choose a person")?;
            if sitting(w, a, x).is_some() { warn(&mut out, "files_sitting"); } else {
                let q = system(ctx, "politics")?.preview(w, ctx, &inquiry(&p, a))?;
                out = Preview { losers: out.losers, ..q };
                out.required.clear();
            }
            out.effects.insert("files_proof".into(), p.proof());
            if caught { warn(&mut out, "files_seen"); }
        }
        "press" => { out.effects.insert("files_scandal".into(), top * p.person.map_or(1.0, |x| w.person(x).influence)); if caught { warn(&mut out, "files_seen"); } }
        "leak" => {
            out.effects.insert("files_scandal".into(), top * p.person.map_or(1.0, |x| w.person(x).influence));
            if p.deeds.iter().any(|y| y.at.is_some_and(|i| p.person.is_some_and(|x| w.person(x).secrets[i].fake))) { warn(&mut out, "files_forged"); }
        }
        "party" => {
            let (E::Party(c, i), Some(x)) = (p.to, p.person) else { return Err("choose a party".into()) };
            let l = head(w, c, i).ok_or("this party has nobody to take the file")?;
            let care = reasons_about(w, v, l, E::Person(x), rs).iter().filter(|r| r.known).map(|r| r.value).sum::<f64>().clamp(-1.0, 1.0);
            warn(&mut out, if uses(w, d, &seen_traits(w, v, l, rs), care, l, x, &p) { "files_used" } else { "files_held" });
            out.winners.push((E::Person(l), rule.grateful * p.proof(), "why.people.files_given".into()));
            if c == a { out.winners.push((p.to, rule.thanks * p.proof(), "why.people.files_given".into())); } else {
                if w.country(c).politics.governing(i) { out.losers.push((E::Country(c), -rule.thanks * p.proof(), "why.people.files_partner".into())); }
                if care > 0.0 { warn(&mut out, "files_warns"); }
            }
        }
        "person" | "family" => {
            let x = p.person.ok_or("choose a person")?;
            let k = ops::kind(if p.way == "family" { "disclose" } else { "blackmail" }, rs).ok_or("unknown way")?;
            out.cost.covert = k.covert;
            out.required = ops::required(w, a, k);
            if p.way == "person" {
                let demand = cmd.str("demand").unwrap_or("support");
                out.success = Some(chance(ops::blackmail_margin(top, &seen_traits(w, v, x, rs), rs.ops.stress_shown, demand, rs), rs));
                warn(&mut out, "files_defy");
            }
            if oversight::outside(w, d, a, k.id, false, p.file) > 0.0 { warn(&mut out, "outside_law"); }
        }
        "state" => {
            let E::Country(t) = p.to else { return Err("choose a foreign country".into()) };
            let worth = trade::worth(w, t, p.file, &p.deeds);
            let own = p.person.is_some_and(|x| w.person(x).country == t);
            if own && proof::risky(w, d, a, t, p.file, &p.deeds) { warn(&mut out, "files_burnt"); }
            if cmd.str("ask").is_ok_and(|x| x == "money") { out.effects.insert("files_money".into(), ops::fx(w, t, a, trade::price(w, d, a, t, worth))); } else if cmd.str("ask").is_ok_and(|x| x == "file") { out.effects.insert("files_fair".into(), trade::trust(w, a, t)); warn(&mut out, "files_trade"); } else { out.effects.insert("files_relations".into(), rule.goodwill * worth); }
            out.winners.push((p.to, worth, "why.people.files_given".into()));
            if p.person.is_some_and(|x| w.person(x).country == a) { warn(&mut out, "files_ours"); }
        }
        "table" => {
            let E::Country(t) = p.to else { return Err("choose a foreign country".into()) };
            let (fear, proud) = (p.deeds.iter().map(|x| proof::fear(w, d, t, p.file, x)).fold(0.0, f64::max), proof::pride(w, d, t));
            out.effects.insert("files_fear".into(), fear);
            out.effects.insert("files_pride".into(), proud);
            out.effects.insert("files_relations".into(), proof::asked(d));
            out.effects.insert("files_stands_for".into(), f64::from(rule.tabled));
            out.winners.push((p.to, fear, "why.proof_on_us".into()));
            out.losers.push((p.to, -proud, "why.proof_pride".into()));
            warn(&mut out, if fear > proud { "files_presses" } else { "files_offends" });
            if proof::risky(w, d, a, t, p.file, &p.deeds) { warn(&mut out, "files_burnt"); }
        }
        _ => { let q = system(ctx, "nations")?.preview(w, ctx, &tribunal(&p, a))?; return Ok(Preview { losers: [out.losers, q.losers].concat(), ..q }); }
    }
    if matches!(p.way, "court" | "press" | "committee" | "state" | "table") && proof::lent(w, a, p.file).is_some_and(|z| E::Country(z) != p.to) { warn(&mut out, "files_lent"); }
    if quiet(p.way) {
        out.cost.covert += ops::kind(KIND, rs).map_or(0.0, |k| k.covert);
        if p.insiders.iter().any(|x| leak::seems_risky(w, v, *x, rs)) { warn(&mut out, "risky_insider"); }
        if p.insiders.len() > rs.ops.warn_insiders { warn(&mut out, "many_insiders"); }
        if p.required.iter().any(|x| !p.insiders.contains(x)) { warn(&mut out, "missing_insider"); }
        if p.outside > 0.0 { warn(&mut out, "outside_law"); }
        warn(&mut out, "files_traced");
    }
    Ok(out)
}

pub fn order(w: &mut World, ctx: &Ctx, a: CountryId, p: &Plan, secrets: &[usize], cause: CauseId) -> OpId {
    let id = OpId(w.ops.len() as u32);
    let date = w.date;
    let mut params = json!({"file": p.file, "way": p.way, "to": p.to, "deeds": secrets, "title": format!("#files.way.{}", p.way)});
    if p.outside > 0.0 { params["outside"] = json!(p.outside); }
    let told = oversight::told(w, ctx.data, a, KIND, p.file, p.outside).filter(|x| !p.insiders.contains(x));
    w.ops.push(Operation {
        id, kind: KIND.into(), actor: a, target: p.file, params, status: OpStatus::Succeeded, started: date, progress: 1.0, budget: 0.0, cause,
        insiders: p.insiders.iter().copied().chain(told).map(|person| Insider { person, version: 0, since: date }).collect(),
        detected_by: vec![], leak: None, versions: vec![String::new()], published: None, intercepted: None, case: Default::default(),
    });
    id
}
fn shown(w: &mut World, x: PersonId, secrets: &[usize], to: E) { for n in secrets { let s = &mut w.person_mut(x).secrets[*n]; if !s.known_by.contains(&to) { s.known_by.push(to); } } }
fn sources(w: &mut World, ctx: &Ctx, p: &Plan, route: &str) {
    let mut v: Vec<usize> = p.deeds.iter().filter(|x| x.breach > 0.0).filter_map(|x| x.by.map(|o| o.0 as usize)).collect();
    v.sort_unstable();
    v.dedup();
    for i in v { expose(w, ctx, i, route); }
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let p = plan(w, ctx, cmd)?;
    let (d, a, date) = (ctx.data, cmd.actor, w.date);
    let rs = book(d);
    let rule = rules(d);
    if let Some(m) = p.required.iter().find(|r| !p.insiders.contains(r)) { return Err(format!("this cannot be done without {}", w.person(*m).called(&w.settings.lang))); }
    let proof = p.proof();
    let each: Vec<usize> = p.person.map(|x| p.deeds.iter().filter_map(|y| lay(w, a, x, y)).collect()).unwrap_or_default();
    let secrets: Vec<usize> = each.iter().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut args = args! {"who" => p.file, "to" => p.to};
    let open = matches!(p.way, "court" | "press" | "committee" | "tribunal");
    let cause = w.cause(Some(a), &format!("cause.people.files_{}", p.way), args.clone(), !open);
    let op = quiet(p.way).then(|| order(w, ctx, a, &p, &secrets, cause));
    let mut key = format!("result.people.files_{}", p.way);
    let mut data = json!({"op": op.map(|o| o.0)});
    match (p.way, p.person) {
        ("court", Some(x)) => {
            if let Some(i) = case(w, x) { if w.interest.probes[i].stage == ProbeStage::Charged { w.interest.probes[i].evidence += rs.case.again * proof; } }
            let id = risk::open(w, ctx, a, x, "files", proof).ok_or("the prosecutors are too weak to take this up")?;
            let papers: Vec<Paper> = p.deeds.iter().zip(&each).map(|(y, n)| Paper { deed: *n as u32, weight: y.proof, breach: y.breach, op: y.by, out: false }).collect();
            if let Some(q) = w.interest.probes.iter_mut().find(|q| q.id == id) { for y in papers { if !q.papers.iter().any(|z| z.deed == y.deed) { q.papers.push(y); } } }
            if let E::Person(_) = p.to { shown(w, x, &secrets, p.to); }
            data["probe"] = json!(id);
        }
        ("press", Some(x)) => {
            for n in &secrets { press::secret_out(w, ctx, x, *n, None); }
            remember(w.person_mut(x), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.wronged * p.strongest().severity, "memory.files_published") }, rs);
            sources(w, ctx, &p, "open");
        }
        ("press", None) => for i in p.deeds.iter().filter_map(|x| x.op) { expose(w, ctx, i, "caught"); },
        ("leak", x) => {
            let (c, m, j) = desk(w, p.to).ok_or("choose a newsroom or a journalist")?;
            let by = p.insiders.iter().copied().find(|q| *q != j);
            match x {
                Some(x) => { shown(w, x, &secrets, E::Person(j)); for n in &secrets { press::open(w, c, m, j, E::Person(x), Some(*n as u16), None, rs.press.handed, by, rs); } }
                None => for i in p.deeds.iter().filter_map(|x| x.op) { let about = E::Country(w.ops[i].actor); press::open(w, c, m, j, about, None, Some(OpId(i as u32)), rs.press.handed, by, rs); },
            }
        }
        ("party", Some(x)) => {
            let E::Party(c, i) = p.to else { return Err("choose a party".into()) };
            let l = head(w, c, i).ok_or("this party has nobody to take the file")?;
            shown(w, x, &secrets, E::Person(l));
            remember(w.person_mut(l), Memory { cause: Some(cause), args: args! {"who" => p.file}, ..Memory::new(date, E::Country(a), rule.grateful * proof, "memory.files_given") }, rs);
            let side = if c == a { 1.0 } else if w.country(c).politics.governing(i) { -1.0 } else { 0.0 };
            let q = &mut w.country_mut(c).politics.parties[i as usize];
            q.relation = (q.relation + side * rule.thanks * proof).clamp(-1.0, 1.0);
            let care = crate::attitude::attitude(w, l, E::Person(x), rs);
            let t = w.person(l).traits;
            if uses(w, d, &t, care, l, x, &p) {
                if let Some((fc, m, j)) = leak::journalist_for(w, l, rs).or_else(|| leak::any_journalist(w, l, rs)) { for n in secrets.iter().filter(|n| !w.person(x).secrets[**n].public).copied().collect::<Vec<_>>() { press::open(w, fc, m, j, E::Person(x), Some(n as u16), None, rs.press.handed, Some(l), rs); } }
                key = "result.people.files_party_used".into();
            } else if c != a && care > 0.0 { if let Some(o) = op { warned(w, ctx, o.0 as usize, l, x, c); } }
            crate::attitude::refresh(w, l, rs);
        }
        ("committee", Some(x)) => {
            if sitting(w, a, x).is_none() {
                let out = system(ctx, "politics")?.apply(w, ctx, &inquiry(&p, a))?;
                if sitting(w, a, x).is_none() { return Ok(out); }
            }
            let i = sitting(w, a, x).ok_or("there is nobody to take this")?;
            let q = &mut w.country_mut(a).politics.powers.commissions[i];
            q.proof = together([q.proof, proof].into_iter());
            q.gravity = q.gravity.max(p.strongest().severity);
            let sits = q.members.clone();
            data["inquiry"] = json!(q.id);
            for m in sits { shown(w, x, &secrets, E::Person(m)); }
            sources(w, ctx, &p, "committee");
        }
        ("person" | "family", Some(x)) => {
            let n = secrets.iter().copied().max_by(|a, b| w.person(x).secrets[*a].severity.total_cmp(&w.person(x).secrets[*b].severity));
            let out = ops::apply(w, ctx, &press_on(&p, x, n, a, cmd))?;
            log(w, a, &p, proof, out.data["op"].as_u64().map(|i| OpId(i as u32)));
            return Ok(out);
        }
        ("state", _) => {
            let E::Country(t) = p.to else { return Err("choose a foreign country".into()) };
            let worth = trade::worth(w, t, p.file, &p.deeds);
            trade::pass(w, ctx, a, t, &p, &each);
            w.diplomacy.shared.push(PassedOn { date, by: a, to: t, file: p.file, worth, op });
            let about = p.person.map_or_else(|| ops::target_country(w, p.file), |x| Some(w.person(x).country));
            if worth > 0.0 && about != Some(t) { w.diplomacy.tabled.retain(|x| !(x.by == a && x.to == t && x.file == p.file)); w.diplomacy.tabled.push(Tabled { by: a, to: t, file: p.file, own: false, weight: worth * trade::trust(w, t, a), pride: 0.0, date, op: p.strongest().op.map(|i| OpId(i as u32)) }); }
            if about == Some(t) { proof::burn(w, ctx, a, t, p.file, &p.deeds); }
            if cmd.str("ask").is_ok_and(|x| x == "money") {
                let sum = trade::price(w, d, a, t, worth);
                let got = trade::pay(w, t, a, sum);
                log(w, a, &p, proof, op);
                if let Some(o) = op { noticed(w, ctx, o.0 as usize, &p); }
                args.insert("n".into(), json!(crate::talk::money(got)));
                return Ok(Outcome { cause: Some(cause), key: "result.people.files_state_money".into(), args, data });
            }
            let back = if cmd.str("ask").is_ok_and(|x| x == "file") { trade::back(w, ctx, t, a, worth * trade::trust(w, a, t)) } else { None };
            w.diplomacy.add_score(a, t, rule.goodwill * (worth - back.map_or(0.0, |x| x.1)).max(0.0));
            if let Some((e, _)) = back { args.insert("back".into(), json!(e)); data["back"] = json!(e); key = "result.people.files_state_back".into(); }
            else if cmd.str("ask").is_ok_and(|x| x == "file") { key = "result.people.files_state_nothing".into(); }
        }
        ("table", _) => {
            let E::Country(t) = p.to else { return Err("choose a foreign country".into()) };
            proof::lay_before(w, ctx, a, t, p.file).ok_or("this state has nothing to fear from this file")?;
            data["burnt"] = json!(proof::burn(w, ctx, a, t, p.file, &p.deeds));
        }
        ("tribunal", _) => { let out = system(ctx, "nations")?.apply(w, ctx, &tribunal(&p, a))?; log(w, a, &p, proof, None); return Ok(out); }
        _ => return Err("nothing in this file can be used in this way".into()),
    }
    if matches!(p.way, "court" | "press" | "committee" | "state" | "table") { proof::breach_of_trust(w, d, a, p.file, if let E::Country(t) = p.to { Some(t).filter(|t| *t != a) } else { None }, proof); }
    log(w, a, &p, proof, op);
    if let Some(o) = op { noticed(w, ctx, o.0 as usize, &p); }
    if let Some(x) = p.person { crate::attitude::refresh(w, x, rs); }
    Ok(Outcome { cause: Some(cause), key, args, data })
}
fn outlet(w: &World, p: PersonId, rs: &'static Book) -> Option<(CountryId, u8, PersonId)> {
    let x = w.person(p);
    let free = w.country(x.country).media.iter().enumerate().filter(|(_, m)| m.independence > rs.leak.outlet_free).map(|(i, m)| (i as u8, m.independence + view_distance(&m.views, &x.views)));
    free.filter_map(|(i, v)| at_desk(w, x.country, i).filter(|d| d.2 != p).map(|d| (v, d))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.1.cmp(&a.1.1))).map(|x| x.1)
}
fn warned(w: &mut World, ctx: &Ctx, op: usize, by: PersonId, about: PersonId, c: CountryId) {
    let rs = book(ctx.data);
    let a = w.ops[op].actor;
    ops::notice(w, ctx.data, op, c);
    let args = args! {"who" => E::Person(by), "about" => E::Person(about), "country" => E::Country(a)};
    crate::intel::finding(w, c, E::Country(a), "finding.people.foreign_op", args! {"actor" => E::Country(a), "target" => E::Person(about), "kind" => format!("#op.{KIND}")}, rs.intel.sure[2], true, rs);
    ops::secret_event(w, c, "people.files_warned", rs.ops.loud_uncovered, args, &[E::Person(by), E::Person(about), E::Country(a)]);
}
fn noticed(w: &mut World, ctx: &Ctx, op: usize, p: &Plan) {
    let rs = book(ctx.data);
    let a = w.ops[op].actor;
    let (Some(t), Some(k)) = (ops::target_country(w, p.file).filter(|t| *t != a), ops::kind(KIND, rs)) else { return };
    ops::intercept(w, ctx, op, k);
    if p.way == "state" || w.ops[op].detected_by.contains(&t) { return; }
    if ctx.rng("people.handed", op as u64).chance(ops::traced(w, a, t, k, true, rs)) { ops::uncover(w, ctx, op, t); }
}
fn log(w: &mut World, a: CountryId, p: &Plan, weight: f64, op: Option<OpId>) {
    let date = w.date;
    let f = w.country_mut(a).services.files.entry(p.file).or_default();
    f.given.push(Given { date, way: p.way.into(), to: p.to, weight, leaves: p.deeds.len() as u32, op });
}

pub fn behind(w: &World, x: PersonId, n: usize) -> Option<usize> { w.ops.iter().rposition(|o| o.kind == KIND && o.target == E::Person(x) && o.published.is_none() && o.params["way"] != "state" && o.params["deeds"].as_array().is_some_and(|v| v.contains(&json!(n)))) }

pub fn hear(w: &mut World, ctx: &Ctx, i: usize) -> f64 {
    let (c, x, papers) = { let q = &w.interest.probes[i]; (q.country, q.who, q.papers.clone()) };
    if papers.is_empty() { return 0.0; }
    let courts = clamp01(policy(w, ctx.data, c, "judicial_independence"));
    let deed = |w: &World, y: &Paper| w.person(x).secrets.get(y.deed as usize).map(|s| (s.severity, s.fake && !s.public && s.args.get("quality").and_then(Value::as_f64).is_some_and(|q| courts > q)));
    let all = together(papers.iter().filter(|y| !y.out).map(|y| y.weight));
    let (mut out, mut forged) = (vec![], vec![]);
    for (n, y) in papers.iter().enumerate().filter(|(_, y)| !y.out) {
        let Some((severity, fake)) = deed(w, y) else { continue };
        if fake { forged.push(n); } else if !stands(severity, y.breach) { out.push(n); }
    }
    for n in out.iter().chain(&forged) { w.interest.probes[i].papers[*n].out = true; }
    let kept = together(w.interest.probes[i].papers.iter().filter(|y| !y.out).map(|y| y.weight));
    w.interest.probes[i].evidence -= all - kept;
    if !out.is_empty() {
        let infl = w.person(x).influence;
        let news = rules(ctx.data).news;
        public_event(w, &[c], "people.files_thrown", news[0] + news[1] * infl, args! {"who" => E::Person(x), "country" => E::Country(c)}, &[E::Person(x)], None);
    }
    for n in &forged { press::forged(w, ctx, x, papers[*n].deed as usize, papers[*n].op.map(|o| o.0 as usize)); }
    let mut by: Vec<usize> = out.iter().filter_map(|n| papers[*n].op.map(|o| o.0 as usize)).collect();
    by.sort_unstable();
    by.dedup();
    for o in by { expose(w, ctx, o, "court"); }
    w.interest.probes[i].papers.iter().filter(|y| !y.out).filter_map(|y| deed(w, y)).map(|y| y.0).fold(0.0, f64::max)
}
