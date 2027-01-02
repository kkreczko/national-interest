use super::{give::{self, head, plan}, *};
use crate::{attitude::remember, press, talk::{Intent, intent, matters}};
use ni_core::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Thing { File(E), Bill(u32), Warning(CountryId, Peal), Figure(String), Study(u32), Report(String) }
fn peal(s: &str) -> Option<Peal> { [Peal::Attack, Peal::Coup, Peal::Unrest].into_iter().find(|k| k.id() == s) }
impl Thing {
    pub fn parse(s: &str) -> Option<Thing> {
        let (kind, rest) = s.split_once(':')?;
        Some(match kind {
            "file" => Thing::File(rest.parse().ok()?),
            "bill" => Thing::Bill(rest.parse().ok()?),
            "warning" => { let (c, k) = rest.rsplit_once(':')?; let E::Country(c) = c.parse().ok()? else { return None }; Thing::Warning(c, peal(k)?) }
            "figure" => Thing::Figure(rest.into()),
            "study" => Thing::Study(rest.parse().ok()?),
            "report" => Thing::Report(rest.into()),
            _ => return None,
        })
    }
    pub fn id(&self) -> String { match self { Thing::File(e) => format!("file:{e}"), Thing::Bill(i) => format!("bill:{i}"), Thing::Warning(c, k) => format!("warning:{}:{}", E::Country(*c), k.id()), Thing::Figure(s) => format!("figure:{s}"), Thing::Study(i) => format!("study:{i}"), Thing::Report(f) => format!("report:{f}") } }
}
fn omen<'a>(w: &'a World, a: CountryId, c: CountryId, k: Peal) -> Option<&'a Omen> { w.diplomacy.warnings.iter().find(|x| x.by == a && x.about == c && x.kind == k) }
fn report_of<'a>(w: &'a World, a: CountryId, field: &str) -> Vec<&'a Errand> {
    let b = &w.country(a).politics.cabinet;
    let last = b.deeds.iter().filter(|x| x.field == field).map(|x| x.date).max();
    let mut v: Vec<&Errand> = b.deeds.iter().filter(|x| x.field == field && Some(x.date) == last).collect();
    let size = |x: &Errand| x.value.values().map(|y| y.abs()).sum::<f64>();
    v.sort_by(|x, y| size(y).total_cmp(&size(x)).then(x.id.cmp(&y.id)));
    v
}
fn did(w: &World, d: &GameData, lang: &str, x: &Errand) -> String { w.render(d, lang, &x.key, &x.args) }
pub fn lies(w: &World, d: &GameData, a: CountryId, x: &Thing) -> bool {
    match x {
        Thing::File(E::Person(p)) if p.i() >= w.people.len() => false,
        Thing::File(e @ (E::Person(_) | E::Country(_))) => !folder(w, d, a, *e).leaves.is_empty(),
        Thing::File(_) => false,
        Thing::Bill(i) => w.country(a).politics.bills.iter().any(|b| b.id == *i),
        Thing::Warning(c, k) => omen(w, a, *c, *k).is_some(),
        Thing::Figure(s) => rules(d).figures.contains(s),
        Thing::Study(i) => w.country(a).politics.cabinet.studies.iter().any(|x| x.id == *i),
        Thing::Report(f) => !report_of(w, a, f).is_empty(),
    }
}
pub fn of(cmd: &Command) -> Vec<Thing> {
    let mut v: Vec<Thing> = vec![];
    for x in cmd.params.get("laid").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter_map(Thing::parse) { if !v.contains(&x) { v.push(x); } }
    v
}
pub fn check(w: &World, d: &GameData, cmd: &Command) -> Result<(), String> {
    let asked = cmd.params.get("laid").and_then(Value::as_array).map_or(0, Vec::len);
    let v = of(cmd);
    if v.len() > rules(d).table { return Err("too much is laid on the table at once".into()); }
    if v.len() < asked && !cmd.params["laid"].as_array().into_iter().flatten().all(|x| x.as_str().is_some_and(|s| Thing::parse(s).is_some())) || v.iter().any(|x| !lies(w, d, cmd.actor, x)) { return Err("there is no such thing to lay on the table".into()); }
    Ok(())
}
pub fn title(w: &World, d: &GameData, lang: &str, a: CountryId, x: &Thing) -> Option<String> {
    Some(match x {
        Thing::File(e) => press::say(w, d, lang, "table.file", &args! {"who" => *e}),
        Thing::Bill(i) => w.country(a).politics.bills.iter().find(|b| b.id == *i)?.title.clone(),
        Thing::Warning(c, k) => { let o = omen(w, a, *c, *k)?; w.render(d, lang, &format!("warning.{}{}", k.id(), if *c == a { "_home" } else { "" }), &args! {"country" => E::Country(*c), "on" => E::Country(o.on), "level" => format!("#warning.band.{}", o.band)}) }
        Thing::Figure(s) => d.text(lang, &format!("concept.{s}")).to_string(),
        Thing::Study(i) => press::say(w, d, lang, "table.study", &args! {"what" => w.country(a).politics.cabinet.studies.iter().find(|x| x.id == *i)?.what.clone()}),
        Thing::Report(f) => press::say(w, d, lang, "table.report", &args! {"field" => format!("#cabinet.field.{f}"), "what" => did(w, d, lang, report_of(w, a, f).first()?)}),
    })
}

fn speaks(w: &World, p: PersonId) -> bool { crate::talk::speaks_for_state(w, p) }
pub fn route(w: &World, a: CountryId, p: PersonId, file: E) -> Option<(&'static str, E)> {
    let (x, me) = (w.person(p), E::Person(p));
    let boss = w.country(a).politics.leader();
    if file == me { return Some(("person", me)); }
    if x.country != a { return if leak_desk(w, p) { Some(("leak", me)) } else if speaks(w, p) { Some((if presses(w, a, x.country, file) { "table" } else { "state" }, E::Country(x.country))) } else { None }; }
    if x.office == Some(Office::Justice) { return Some(("court", me)); }
    if leak_desk(w, p) { return Some(("leak", me)); }
    if x.office == Some(Office::Foreign) && matches!(file, E::Country(_)) { return Some(("tribunal", file)); }
    if w.country(a).politics.powers.commissions.iter().any(|q| E::Person(q.subject) == file && q.open() && q.members.contains(&p)) { return Some(("committee", E::Country(a))); }
    let i = x.party?;
    let l = head(w, a, i).filter(|l| *l != boss)?;
    (l == p || x.office.is_none() && w.person(boss).party != Some(i)).then_some(("party", E::Party(a, i)))
}
fn presses(w: &World, a: CountryId, t: CountryId, file: E) -> bool { file == E::Country(t) || matches!(file, E::Person(q) if w.person(q).country == t && w.diplomacy.score(a, t) < 0.0 && choose::cabinet(w, t).contains(&q)) }
fn leak_desk(w: &World, p: PersonId) -> bool { give::desk(w, E::Person(p)).is_some() }
pub fn handing(w: &World, a: CountryId, p: PersonId, file: E, demand: &str) -> Option<Value> {
    let (way, to) = route(w, a, p, file)?;
    let mut v = json!({"file": file, "way": way, "to": to});
    if way == "person" { v["demand"] = json!(demand); }
    Some(v)
}
pub fn summary(way: &str) -> String { format!("pending.people.give_file.{way}") }

fn minister(w: &World, a: CountryId, p: PersonId, field: &str) -> bool { report_of(w, a, field).iter().any(|x| x.who == Some(p)) }
fn effect(w: &World, a: CountryId, p: PersonId, x: &Thing) -> String {
    match x {
        Thing::File(f) => format!("table.effect.file.{}", route(w, a, p, *f).map_or("none", |r| r.0)),
        Thing::Bill(i) => if matters(w, a, p).iter().any(|m| m.0 == format!("bill:{i}")) { "table.effect.bill.votes" } else { "table.effect.bill.none" }.into(),
        Thing::Warning(c, k) => if !speaks(w, p) || w.person(p).country == a { "table.effect.warning.ours" } else if w.person(p).country == *c { "table.effect.warning.caught" } else if *k == Peal::Attack && omen(w, a, *c, *k).is_some_and(|o| o.on == w.person(p).country) { "table.effect.warning.target" } else { "table.effect.warning.given" }.into(),
        Thing::Figure(_) => "table.effect.figure".into(),
        Thing::Study(_) => "table.effect.study".into(),
        Thing::Report(f) => if minister(w, a, p, f) { "table.effect.report_own" } else { "table.effect.report" }.into(),
    }
}
pub fn offered(w: &World, d: &GameData, lang: &str, a: CountryId, p: PersonId) -> Vec<Value> {
    let mut v: Vec<Thing> = vec![];
    let mut files: Vec<(f64, E)> = all(w, d, a).into_iter().filter(|x| E::Person(w.country(a).politics.leader()) != x.0).map(|(e, f)| (together(deeds(w, d, e, &f).iter().map(|x| x.proof)), e)).filter(|x| x.0 > 0.0 || x.1 == E::Person(p)).collect();
    files.sort_by(|x, y| (y.1 == E::Person(p)).cmp(&(x.1 == E::Person(p))).then(y.0.total_cmp(&x.0)).then(x.1.cmp(&y.1)));
    v.extend(files.into_iter().map(|x| Thing::File(x.1)));
    v.extend(w.country(a).politics.bills.iter().rev().filter(|b| b.stage == BillStage::Debate).map(|b| Thing::Bill(b.id)));
    let mut omens: Vec<&Omen> = w.diplomacy.warnings.iter().filter(|o| o.by == a && o.band > 0).collect();
    omens.sort_by(|x, y| (y.level * y.sure).total_cmp(&(x.level * x.sure)).then(x.about.cmp(&y.about)).then(x.kind.cmp(&y.kind)));
    v.extend(omens.into_iter().map(|o| Thing::Warning(o.about, o.kind)));
    let b = &w.country(a).politics.cabinet;
    v.extend(b.studies.iter().rev().map(|x| Thing::Study(x.id)));
    let mut fields: Vec<&String> = b.deeds.iter().map(|x| &x.field).collect();
    fields.sort_unstable();
    fields.dedup();
    fields.sort_by_key(|f| std::cmp::Reverse(minister(w, a, p, f)));
    v.extend(fields.into_iter().map(|f| Thing::Report(f.clone())));
    v.extend(rules(d).figures.iter().filter(|k| w.country(a).history.contains_key(k.as_str())).map(|k| Thing::Figure(k.clone())));
    v.into_iter().filter_map(|x| Some(json!({"id": x.id(), "kind": x.id().split(':').next(), "title": title(w, d, lang, a, &x)?, "effect": d.text(lang, &effect(w, a, p, &x))}))).collect()
}

pub fn named(w: &World, d: &GameData, a: CountryId, text: &str, before: &[Thing]) -> Option<Thing> {
    let t = text.to_lowercase();
    let hit = |e: E| ["pl", "en"].iter().filter_map(|l| w.name(d, e, l).to_lowercase().split_whitespace().last().map(String::from)).map(|s| { let n = s.chars().count(); s.chars().take(n.saturating_sub(2).max(4)).collect::<String>() }).filter(|s| s.chars().count() > 3 && t.contains(s.as_str())).map(|s| s.chars().count()).max();
    all(w, d, a).into_iter().filter_map(|(e, _)| Some((hit(e)?, e))).max_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1))).map(|x| Thing::File(x.1)).or_else(|| before.iter().rev().find(|x| matches!(x, Thing::File(_)) && lies(w, d, a, x)).cloned())
}

#[derive(Default)]
pub struct Said { pub key: String, pub args: Args, pub change: f64, pub give: Option<(String, Value)> }
pub fn answer(w: &World, ctx: &Ctx, a: CountryId, p: PersonId, x: &Thing, text: &str, told: Option<&Value>) -> Option<Said> {
    let d = ctx.data;
    let rs = book(d);
    let me = w.person(p);
    let say = |key: &str, args: Args| Some(Said { key: key.into(), args, ..Default::default() });
    match x {
        Thing::File(file) => {
            let demand = match intent(text) { Intent::Resign => "resign", Intent::Silence => "silence", Intent::Information => "information", Intent::Agent => "agent", _ => "support" };
            let args = args! {"who" => *file};
            let f = folder(w, d, a, *file);
            let Some(v) = handing(w, a, p, *file, demand) else {
                if me.country != a { return say("talk.file.abroad", args); }
                let list: Vec<Stain> = deeds(w, d, *file, &f).into_iter().filter(|y| crime(&y.key)).collect();
                return say(if list.is_empty() { "talk.file.empty" } else if list.iter().any(|y| stands(y.severity, y.breach)) { "talk.file.clean" } else { "talk.file.dirty" }, args);
            };
            let way = v["way"].as_str()?.to_string();
            let cmd = Command::new(a, Source::Player, "people.give_file", v.clone());
            let Ok(q) = plan(w, ctx, &cmd) else { return say("talk.file.no", args) };
            let Ok(out) = give::preview(w, ctx, &cmd) else { return say("talk.file.weak", args) };
            let mut change = 0.0;
            let warned = |k: &str| out.warnings.iter().any(|z| z == &format!("warn.people.{k}"));
            let how = match way.as_str() {
                "court" => { let kept = out.effects.get("files_kept").copied().unwrap_or(0.0); if kept <= 0.0 { "none" } else if warned("files_thrown") { "part" } else { "good" } }
                "party" => if warned("files_used") { "used" } else { "held" },
                "person" => {
                    let top = q.deeds.iter().map(|y| y.severity).fold(0.0, f64::max);
                    change = rs.talk.said_threat * top;
                    if ops::blackmail_margin(top, &me.traits, me.stress, demand, rs) > 0.0 { "yields" } else { "defies" }
                }
                "table" => if warned("files_presses") { "presses" } else { "offends" },
                _ => "yes",
            };
            Some(Said { key: format!("talk.file.{way}.{how}"), args, change, give: Some((summary(&way), v)) })
        }
        Thing::Bill(i) => {
            let args = args! {"title" => title(w, d, &w.settings.lang, a, x)?};
            let s = crate::talk::stand(w, ctx, a, p, &format!("bill:{i}")).unwrap_or(0.0);
            say(if s > 0.0 { "talk.bill.for" } else if s < 0.0 { "talk.bill.against" } else { "talk.bill.unsure" }, args)
        }
        Thing::Warning(c, k) => {
            let o = omen(w, a, *c, *k)?;
            let args = args! {"country" => E::Country(*c), "on" => E::Country(o.on)};
            let grave = if o.band > 1 { "grave" } else { "calm" };
            if me.country == a || !speaks(w, p) { return say(&format!("talk.warning.{}.{grave}", if *c == a { "home" } else { "ours" }), args); }
            if me.country == *c { return say("talk.warning.caught", args); }
            let new = fresh(w, a, me.country, o) > 0.0;
            say(if !new { "talk.warning.known" } else if o.on == me.country { "talk.warning.target" } else { "talk.warning.given" }, args)
        }
        Thing::Study(_) => {
            let told = told?;
            let good = told["good"].as_f64();
            let args: Args = ["what", "figure", "without", "with"].into_iter().map(|k| (k.to_string(), told[k].clone())).filter(|x| !x.1.is_null()).collect();
            say(match good { None => "talk.study.flat", Some(x) if x < 0.0 => "talk.study.bad", Some(_) => "talk.study.good" }, args)
        }
        Thing::Report(f) => say(if minister(w, a, p, f) { "talk.report.own" } else { "talk.report.other" }, args! {"what" => did(w, d, &w.settings.lang, report_of(w, a, f).first()?)}),
        Thing::Figure(_) => {
            let told = told?;
            let word = |k: &str| told[k].as_str().unwrap_or_default().to_string();
            say(if word("what").is_empty() { "talk.figure.flat" } else { "talk.figure.moved" }, args! {"title" => word("title"), "what" => word("what")})
        }
    }
}

fn fresh(w: &World, a: CountryId, t: CountryId, o: &Omen) -> f64 { (o.sure * trade::trust(w, a, t) - omen(w, t, o.about, o.kind).map_or(0.0, |x| x.sure)).max(0.0) }
fn warn(w: &mut World, d: &GameData, a: CountryId, p: PersonId, c: CountryId, k: Peal) {
    let t = w.person(p).country;
    let Some(o) = omen(w, a, c, k).cloned() else { return };
    if t == a || t == c || !speaks(w, p) { return; }
    let new = fresh(w, a, t, &o);
    if new <= 0.0 { return; }
    let (now, sure) = (w.date, o.sure * trade::trust(w, a, t));
    match w.diplomacy.warnings.iter_mut().find(|x| x.by == t && x.about == c && x.kind == k) {
        Some(x) => { x.level += (o.level - x.level) * (1.0 - x.sure / sure); x.sure = sure; x.on = o.on; x.fresh = o.fresh; }
        None => w.diplomacy.warnings.push(Omen { by: t, sure, band: 0, since: now, ..o.clone() }),
    }
    let rs = book(d);
    let worth = o.level * new * if o.on == t { 1.0 } else { trade::stake(w, t, c) };
    let cause = w.cause(Some(a), "cause.people.warned", args! {"country" => E::Country(c), "to" => E::Country(t)}, true);
    w.diplomacy.add_score(a, t, rules(d).goodwill * worth);
    remember(w.person_mut(p), Memory { cause: Some(cause), ..Memory::new(now, E::Country(a), rules(d).grateful * worth, "memory.warned") }, rs);
}
pub fn settle(w: &mut World, d: &GameData, a: CountryId, p: PersonId, things: &[Thing]) {
    for x in things {
        match x {
            Thing::Warning(c, k) => warn(w, d, a, p, *c, *k),
            Thing::File(file) => {
                let f = folder(w, d, a, *file);
                let list = deeds(w, d, *file, &f);
                let me = E::Person(p);
                if let E::Person(q) = *file { for y in &list { if let Some(n) = lay(w, a, q, y) { let s = &mut w.person_mut(q).secrets[n]; if !s.known_by.contains(&me) { s.known_by.push(me); } } } }
                let date = w.date;
                let f = w.country_mut(a).services.files.entry(*file).or_default();
                if !f.given.iter().any(|g| g.way == "shown" && g.to == me) { f.given.push(Given { date, way: "shown".into(), to: me, weight: together(list.iter().map(|y| y.proof)), leaves: list.len() as u32, op: None }); }
            }
            _ => {}
        }
    }
}
pub fn report(w: &World, ctx: &Ctx, a: CountryId, p: PersonId, x: &Thing) -> Value {
    let (d, lang) = (ctx.data, w.settings.lang.as_str());
    match x {
        Thing::File(e) => {
            let v = view::view(w, d, a, lang, Some(*e));
            let f = &v[0];
            let holds: Vec<Value> = f["leaves"].as_array().into_iter().flatten().map(|l| json!({"what": l["text"], "deed": l["deed"], "how_sure_0_to_1": l["sure"], "how_it_was_got": l["how"], "a_free_court_would_take_it": l["stands"], "already_public": l["public"]})).collect();
            let free = crate::make::policy(w, d, a, "judicial_independence");
            json!({"what_it_is": "a file of the services of the leader's state, which the person has just read", "about": f["name"], "position": f["person"]["position"], "about_the_person_who_reads": *e == E::Person(p), "holds": holds, "courts_of_the_leaders_state_are_free_0_to_1": (free * 100.0).round() / 100.0,
                "what_this_person_can_do_with_it": match route(w, a, p, *e).map(|r| r.0) { Some("court") => "pass it to the prosecutors and open a case", Some("leak") => "write about it", Some("party") => "use it against a rival or keep it", Some("state") => "pass it to the own government", Some("table") => "give way in talks between the two states so that it stays secret, or take offence at the pressure", Some("committee") => "lay it before the committee", Some("tribunal") => "take it to the international court", Some("person") => "yield to what the leader asks, or refuse", _ => "nothing but give advice" }})
        }
        Thing::Warning(c, k) => { let Some(o) = omen(w, a, *c, *k) else { return Value::Null }; json!({"what_it_is": "a warning of the services of the leader's state", "says": title(w, d, lang, a, x), "how_sure_0_to_1": (o.sure * 100.0).round() / 100.0, "about_the_persons_own_state": *c == w.person(p).country, "threatens_the_persons_own_state": o.on == w.person(p).country && *k == Peal::Attack}) }
        Thing::Report(f) => json!({"what_it_is": "a report of a ministry of the leader's state on what it did lately", "ministry": d.text(lang, &format!("cabinet.field.{f}")), "the_person_runs_this_ministry": minister(w, a, p, f), "what_it_did": report_of(w, a, f).into_iter().map(|x| did(w, d, lang, x)).collect::<Vec<_>>()}),
        _ => json!({"title": title(w, d, lang, a, x)}),
    }
}
